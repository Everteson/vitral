//! Fechar, encerrar, parar e mudar a prioridade. Encerrar não tem volta: antes, confere se o número ainda é do mesmo programa.
use std::{ffi::c_void, path::Path};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};
use crate::{dock, Resposta};
use super::{mexer::*, processos::{self, exe_de}};

#[link(name = "ntdll")]
extern "system" { fn NtQueryInformationProcess(h: *mut c_void, classe: u32, b: *mut c_void, n: u32, usado: *mut u32) -> i32; }

/// Pede para as janelas fecharem, como o X delas. O programa ainda pode perguntar se é para salvar.
pub fn fechar(pids: &[u32]) -> usize {
    let mut n = 0;
    for (pid, h, _) in dock::janelas_e_donos() { if pids.contains(&pid) && unsafe { PostMessageW(Some(HWND(h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() { n += 1 } }
    n
}

// ---------- com administrador ----------
const CHAVE: &str = "--encerrar";
const SERVICO: &str = "--servico";
const AO_LIGAR: &str = "--ao-ligar";
/// Uma cópia nossa, aberta como administrador só para isto, e que sai em seguida.
pub fn sou_ajudante() -> bool {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some(CHAVE) => { let f = encerrar(&a.get(1).map(|t| ler_alvos(t)).unwrap_or_default(), false, a.get(2).and_then(|p| p.parse().ok()).unwrap_or(0)); std::process::exit((f.negados.len() + f.falhas.len()).min(250) as i32) }
        Some(SERVICO) => std::process::exit(if let [_, acao, id] = a.as_slice() { super::servicos::mexer(id, acao).is_err() as i32 } else { 1 }),
        Some(AO_LIGAR) => std::process::exit(if let [_, sim, id] = a.as_slice() { super::aoligar::mudar(id, sim == "sim").is_err() as i32 } else { 1 }),
        Some(super::servico::CHAVE) => std::process::exit(super::servico::ajudar(&a)),
        Some(crate::mural::riva::CHAVE) => std::process::exit(crate::mural::riva::escrever().is_err() as i32),
        _ => false,
    }
}
fn ler_alvos(t: &str) -> Vec<(u32, i64)> { t.split(',').filter_map(|p| p.split_once(':')).filter_map(|(p, c)| Some((p.parse().ok()?, c.parse().ok()?))).collect() }
/// Devolve quantos continuaram abertos.
pub fn encerrar_como_admin(alvos: &[(u32, i64)]) -> Resposta<u32> { como_admin(&format!("{CHAVE} {} {}", alvos.iter().map(|(p, c)| format!("{p}:{c}")).collect::<Vec<_>>().join(","), std::process::id())) }
pub fn servico_como_admin(id: &str, acao: &str) -> Resposta<()> {
    if id.contains(['"', '\\']) { return Err("Nome de serviço estranho.".into()) }
    if como_admin(&format!("{SERVICO} {acao} \"{id}\""))? == 0 { Ok(()) } else { Err("O Windows não deixou: outro serviço pode depender dele, ou ele é protegido.".into()) }
}
pub fn ao_ligar_como_admin(id: &str, sim: bool) -> Resposta<()> {
    // Aspas abririam outro argumento, e a barra no fim engoliria as nossas.
    if id.contains('"') || id.ends_with('\\') { return Err("O nome desse item tem letras que não dá para passar adiante. Mude pelo Windows.".into()) }
    if como_admin(&format!("{AO_LIGAR} {} \"{id}\"", if sim { "sim" } else { "nao" }))? == 0 { Ok(()) } else { Err("O Windows não deixou mudar esse.".into()) }
}
/// É aqui que o Windows mostra a tela de aprovação. Devolve o que a cópia respondeu ao sair.
pub fn como_admin(com: &str) -> Resposta<u32> {
    let eu = HSTRING::from(std::env::current_exe().map_err(crate::texto)?.as_os_str());
    let com = HSTRING::from(com);
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: w!("runas"), lpFile: PCWSTR(eu.as_ptr()), lpParameters: PCWSTR(com.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        ShellExecuteExW(&mut i).map_err(|e| if WIN32_ERROR::from_error(&e) == Some(ERROR_CANCELLED) { "Não foi aprovado. Nada mudou.".to_string() } else { e.message() })?;
        let h = Alca(i.hProcess);
        if WaitForSingleObject(h.0, 30_000) != WAIT_OBJECT_0 { return Err("O Windows não respondeu.".into()) }
        let mut c = 0u32;
        GetExitCodeProcess(h.0, &mut c).map_err(crate::texto)?;
        Ok(c)
    }
}

// ---------- detalhes ----------
#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Detalhes { pub exe: String, pub linha: String, pub empresa: String, pub versao: String, pub prioridade: String, pub eficiente: bool, /** Sem administrador dá para encerrar? */ pub posso: bool, pub do_windows: bool }
pub fn detalhes(pid: u32, criado: i64) -> Resposta<Detalhes> {
    let vivos = processos::todos();
    let p = vivos.iter().find(|p| p.pid == pid && p.criado == criado).ok_or(SUMIU)?;
    let exe = exe_de(pid);
    let mut d = Detalhes { do_windows: proibido(&p.nome, exe.as_deref()), posso: abrir(pid, criado, PROCESS_TERMINATE).is_ok(), ..Default::default() };
    if let Ok(h) = abrir(pid, criado, PROCESS_QUERY_LIMITED_INFORMATION) {
        unsafe {
            d.do_windows |= critico(&h);
            let c = GetPriorityClass(h.0);
            d.prioridade = PRIORIDADES.iter().find(|p| p.1 .0 == c).map_or("", |p| p.0).into();
            let mut e = PROCESS_POWER_THROTTLING_STATE { Version: 1, ..Default::default() };
            d.eficiente = GetProcessInformation(h.0, ProcessPowerThrottling, &mut e as *mut _ as _, size_of_val(&e) as u32).is_ok() && e.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0 && c == IDLE_PRIORITY_CLASS.0;
            // Um texto do Windows: tamanho, e o endereço dele dentro deste mesmo pedaço.
            let (mut b, mut n) = (vec![0u64; 8 << 10], 0u32);
            if NtQueryInformationProcess(h.0 .0, 60, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n) >= 0 && n >= 16 {
                let (tam, onde) = (*(b.as_ptr() as *const u16) as usize / 2, *(b.as_ptr().add(1)) as *const u16);
                if !onde.is_null() && tam * 2 + 16 <= n as usize { d.linha = String::from_utf16_lossy(std::slice::from_raw_parts(onde, tam)) }
            }
        }
    }
    if let Some(e) = exe { (d.empresa, d.versao) = do_arquivo(Path::new(&e)); d.exe = e }
    Ok(d)
}
/// Empresa e versão, escritas no próprio programa.
fn do_arquivo(p: &Path) -> (String, String) {
    unsafe {
        let nome = HSTRING::from(p.as_os_str());
        let n = GetFileVersionInfoSizeW(&nome, None);
        if n == 0 { return Default::default() }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(&nome, None, n, b.as_mut_ptr() as _).is_err() { return Default::default() }
        let (mut q, mut t) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut q, &mut t).as_bool() || t < 4 { return Default::default() }
        let lingua = format!("{:04x}{:04x}", *(q as *const u16), *(q as *const u16).add(1));
        let ler = |campo: &str| { let (mut q, mut t) = (std::ptr::null_mut(), 0u32); if VerQueryValueW(b.as_ptr() as _, &HSTRING::from(format!("\\StringFileInfo\\{lingua}\\{campo}")), &mut q, &mut t).as_bool() && t > 1 { String::from_utf16_lossy(std::slice::from_raw_parts(q as *const u16, t as usize - 1)).trim_end_matches('\0').trim().to_string() } else { String::new() } };
        (ler("CompanyName"), ler("ProductVersion"))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::process::{Child, Command, Stdio};
    /// Um processo nosso, para mexer sem encostar em nenhum da pessoa.
    fn cobaia() -> (Child, u32, i64) {
        let c = Command::new("powershell").args(["-NoProfile", "-Command", "$p = Start-Process ping -ArgumentList '-n 60 127.0.0.1' -PassThru -WindowStyle Hidden; Start-Sleep 60"]).stdout(Stdio::null()).spawn().unwrap();
        let id = c.id();
        for _ in 0..300 { std::thread::sleep(std::time::Duration::from_millis(100)); if processos::todos().iter().any(|p| p.pai == id && p.nome.eq_ignore_ascii_case("ping.exe")) { break } }
        let criado = processos::todos().iter().find(|p| p.pid == id).unwrap().criado;
        (c, id, criado)
    }
    #[test] fn para_muda_e_encerra_com_o_filho() {
        let (mut c, pid, criado) = cobaia();
        let filho = processos::todos().into_iter().find(|p| p.pai == pid && p.nome.eq_ignore_ascii_case("ping.exe")).expect("o ping");
        let achar = || processos::todos().into_iter().find(|p| p.pid == pid && p.criado == criado);
        suspender(pid, criado, true, std::process::id()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(200)); let parado = achar().unwrap().suspenso;
        suspender(pid, criado, false, std::process::id()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(200)); let voltou = !achar().unwrap().suspenso;
        prioridade(pid, criado, "abaixo", std::process::id()).unwrap(); let d = detalhes(pid, criado).unwrap();
        eficiencia(pid, criado, true, std::process::id()).unwrap(); let e = detalhes(pid, criado).unwrap().eficiente; eficiencia(pid, criado, false, std::process::id()).unwrap(); let n = detalhes(pid, criado).unwrap();
        // Com a hora errada, é outro processo: não encosta.
        let errado = encerrar(&[(pid, criado - 5000)], false, std::process::id()); let vivo = achar().is_some();
        let f = encerrar(&[(pid, criado)], true, std::process::id());
        let _ = c.wait(); std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(parado && voltou && vivo && errado.negados.is_empty(), "{parado} {voltou} {vivo}");
        assert!(d.prioridade == "abaixo" && d.posso && !d.do_windows && d.linha.contains("ping") && d.exe.to_lowercase().ends_with("powershell.exe") && d.empresa.contains("Microsoft"), "{d:?}");
        assert!(e && !n.eficiente && n.prioridade == "normal");
        assert!(f.feitos >= 2 && f.falhas.is_empty() && achar().is_none() && !processos::todos().iter().any(|p| p.pid == filho.pid && p.criado == filho.criado), "{f:?}");
    }
    #[test] fn os_do_windows_e_os_nossos_ficam() {
        assert!(proibido("csrss.exe", None) && proibido("CSRSS.exe", Some(r"C:\Windows\System32\csrss.exe")) && !proibido("csrss.exe", Some(r"C:\Temp\csrss.exe")) && !proibido("notepad.exe", None));
        let vivos = processos::todos();
        assert!(nossa(&vivos, std::process::id()).is_empty() || nossa(&vivos, std::process::id()).iter().all(|p| *p == std::process::id()));
        assert_eq!(ler_alvos("12:345,x:1,7:8"), [(12, 345), (7, 8)]);
    }
}
