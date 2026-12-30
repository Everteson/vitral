//! Encerrar, suspender e mudar a prioridade, com as travas. O serviço de administrador usa este mesmo arquivo, e confere tudo de novo por conta própria.
//! Encerrar não tem volta: antes, confere se o número ainda é do mesmo programa.
use std::ffi::c_void;
use serde::{Deserialize, Serialize};
use windows::{core::*, Win32::{Foundation::*, System::Threading::*}};
use super::cru::*;

#[link(name = "ntdll")]
extern "system" { fn NtSuspendProcess(h: *mut c_void) -> i32; fn NtResumeProcess(h: *mut c_void) -> i32; }

/// Sem eles o Windows cai na hora.
const DO_WINDOWS: [&str; 14] = ["system", "registry", "secure system", "memory compression", "vmmem", "csrss.exe", "smss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "dwm.exe", "fontdrvhost.exe"];
/// Mexer neles, ou nos jogos que eles olham, pode dar bloqueio na conta.
const ANTITRAPACA: [&str; 12] = ["vgc.exe", "vgtray.exe", "vgm.exe", "league of legends.exe", "valorant-win64-shipping.exe", "cod.exe", "codhq.exe", "easyanticheat.exe", "easyanticheat_eos.exe", "beservice.exe", "faceitservice.exe", "cs2.exe"];
/// Por que não dá para mexer neste, se não dá.
pub fn proibido(nome: &str, exe: Option<&str>) -> bool {
    let (n, w) = (nome.to_lowercase(), std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase());
    // Um vírus pode ter o nome de um do Windows, mas não a pasta. Sem saber a pasta, fica a dúvida a favor do Windows.
    DO_WINDOWS.contains(&n.as_str()) && exe.is_none_or(|e| e.to_lowercase().starts_with(&w))
}

pub struct Alca(pub HANDLE);
impl Drop for Alca { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
pub const SUMIU: &str = "Esse processo já tinha fechado.";
/// Abre com o poder pedido, e só entrega se ainda for o mesmo processo.
pub fn abrir(pid: u32, criado: i64, poder: PROCESS_ACCESS_RIGHTS) -> std::result::Result<Alca, WIN32_ERROR> {
    unsafe {
        let h = Alca(OpenProcess(poder | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(|e| WIN32_ERROR::from_error(&e).unwrap_or(ERROR_ACCESS_DENIED))?);
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        GetProcessTimes(h.0, a, b, c, d).map_err(|_| ERROR_ACCESS_DENIED)?;
        if milesimos((t[0].dwHighDateTime as i64) << 32 | t[0].dwLowDateTime as i64) != criado { return Err(ERROR_INVALID_PARAMETER) }
        Ok(h)
    }
}
pub fn critico(h: &Alca) -> bool { let mut c = BOOL::default(); unsafe { IsProcessCritical(h.0, &mut c) }.is_ok() && c.as_bool() }

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Fim { pub feitos: usize, /** Só com administrador. */ pub negados: Vec<(u32, i64)>, pub falhas: Vec<String> }
fn encerrar_um(p: &Lido) -> std::result::Result<bool, String> {
    if proibido(&p.nome, exe_de(p.pid).as_deref()) { return Err(format!("{} é do Windows, e sem ele o PC cai.", p.nome)) }
    match abrir(p.pid, p.criado, PROCESS_TERMINATE) {
        Ok(h) if critico(&h) => Err(format!("{} é do Windows, e sem ele o PC cai.", p.nome)),
        Ok(h) => unsafe { TerminateProcess(h.0, 1) }.map(|_| true).map_err(|e| format!("{}: {}", p.nome, e.message())),
        Err(ERROR_ACCESS_DENIED) => Ok(false),
        // Já fechou, talvez levado pelo pai.
        Err(_) => Ok(true),
    }
}
/// A nossa própria família: sair do Vitral tem o jeito certo, que devolve o que ele mudou no Windows. E quem executa isto, porque o serviço suspenso não responderia mais.
pub fn nossa(vivos: &[Lido], vitral: u32) -> Vec<u32> {
    let eu = vivos.iter().find(|p| p.pid == vitral).map_or(0, |p| p.criado);
    com_filhos(vivos, vitral, eu).into_iter().filter(|(p, _)| vivos.iter().any(|v| v.pid == *p && matches!(v.nome.to_lowercase().as_str(), "vitral.exe" | "msedgewebview2.exe"))).map(|(p, _)| p).chain([std::process::id()]).collect()
}
/// `vitral` é o número da cópia aberta, para ela nunca se encerrar.
pub fn encerrar(alvos: &[(u32, i64)], filhos: bool, vitral: u32) -> Fim {
    let vivos = todos();
    let mut v: Vec<(u32, i64)> = alvos.iter().flat_map(|(p, c)| if filhos { com_filhos(&vivos, *p, *c) } else { vec![(*p, *c)] }).collect();
    // Pai primeiro: senão ele abre o filho de novo.
    v.sort_by_key(|x| x.1); v.dedup();
    let (nossos, mut f) = (nossa(&vivos, vitral), Fim::default());
    for (pid, criado) in v {
        let Some(p) = vivos.iter().find(|p| p.pid == pid && p.criado == criado) else { f.feitos += 1; continue };
        if nossos.contains(&pid) { let t = "Este é o próprio Vitral. Para fechar, use Sair do Vitral, na bandeja.".to_string(); if !f.falhas.contains(&t) { f.falhas.push(t) } continue }
        match encerrar_um(p) { Ok(true) => f.feitos += 1, Ok(false) => f.negados.push((pid, criado)), Err(e) => f.falhas.push(e) }
    }
    f
}
// ---------- parar, prioridade e eficiência ----------
/// O que se responde quando só um administrador consegue.
pub const NEGADO: &str = "Esse programa é de administrador. Com o modo administrador ligado, nas configurações do Pulso, dá para mexer nele.";
/// O programa por trás deste número, se dá para mexer nele.
fn mexivel(pid: u32, criado: i64, vitral: u32) -> std::result::Result<Alca, String> {
    let vivos = todos();
    let p = vivos.iter().find(|p| p.pid == pid && p.criado == criado).ok_or(SUMIU)?;
    if proibido(&p.nome, exe_de(pid).as_deref()) { return Err(format!("{} é do Windows. Mexer nele trava o PC.", p.nome)) }
    if ANTITRAPACA.contains(&p.nome.to_lowercase().as_str()) { return Err("Jogo com antitrapaça: mexer nele pode dar bloqueio na conta.".into()) }
    if nossa(&vivos, vitral).contains(&pid) { return Err("Este é o próprio Vitral.".into()) }
    let h = abrir(pid, criado, PROCESS_SUSPEND_RESUME | PROCESS_SET_INFORMATION).map_err(|e| if e == ERROR_ACCESS_DENIED { NEGADO.to_string() } else { SUMIU.into() })?;
    if critico(&h) { return Err(format!("{} é do Windows. Mexer nele trava o PC.", p.nome)) }
    Ok(h)
}
pub fn suspender(pid: u32, criado: i64, sim: bool, vitral: u32) -> std::result::Result<(), String> {
    let h = mexivel(pid, criado, vitral)?;
    if unsafe { if sim { NtSuspendProcess(h.0 .0) } else { NtResumeProcess(h.0 .0) } } < 0 { Err("O Windows não deixou.".into()) } else { Ok(()) }
}
pub const PRIORIDADES: [(&str, PROCESS_CREATION_FLAGS); 5] = [("alta", HIGH_PRIORITY_CLASS), ("acima", ABOVE_NORMAL_PRIORITY_CLASS), ("normal", NORMAL_PRIORITY_CLASS), ("abaixo", BELOW_NORMAL_PRIORITY_CLASS), ("baixa", IDLE_PRIORITY_CLASS)];
pub fn prioridade(pid: u32, criado: i64, qual: &str, vitral: u32) -> std::result::Result<(), String> {
    let c = PRIORIDADES.iter().find(|p| p.0 == qual).ok_or("prioridade desconhecida")?.1;
    let h = mexivel(pid, criado, vitral)?;
    unsafe { SetPriorityClass(h.0, c) }.map_err(|e| e.message())
}
/// O "modo de eficiência" do Windows: o processador vai devagar com ele, e ele fica por último na fila.
pub fn eficiencia(pid: u32, criado: i64, sim: bool, vitral: u32) -> std::result::Result<(), String> {
    let h = mexivel(pid, criado, vitral)?;
    let e = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: if sim { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 }, StateMask: if sim { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 } };
    unsafe { SetProcessInformation(h.0, ProcessPowerThrottling, &e as *const _ as _, size_of_val(&e) as u32).and_then(|_| SetPriorityClass(h.0, if sim { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS })) }.map_err(|e| e.message())
}
