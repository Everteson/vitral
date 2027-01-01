//! O lado de cá do serviço de administrador: instalar, tirar, chamar e pedir. Desligado de fábrica, e tudo no Pulso funciona sem ele.
use std::{fs::{self, File}, io::{BufRead, BufReader, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::{Com::CoTaskMemFree, Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe}, Registry::*, Services::*, Threading::*}, UI::Shell::*}};
use crate::Resposta;
use super::acordo::*;

const ARQUIVO: &str = "vitral-servico.exe";

/// `C:\Program Files\Vitral`, perguntado ao Windows. Uma variável de ambiente qualquer programa troca.
fn pasta() -> Result<PathBuf> { unsafe { let p = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None)?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); Ok(PathBuf::from(s).join("Vitral")) } }
struct Porta(SC_HANDLE);
impl Drop for Porta { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }
fn gerente(poder: u32) -> Result<Porta> { unsafe { OpenSCManagerW(None, None, poder).map(Porta) } }
fn servico(poder: u32) -> Result<Porta> { let g = gerente(SC_MANAGER_CONNECT)?; unsafe { OpenServiceW(g.0, &HSTRING::from(NOME), poder).map(Porta) } }

// ---------- na cópia aprovada ----------
/// O número da conta desta pessoa.
fn conta() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        let (mut b, mut n) = ([0u64; 32], 0u32);
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n);
        let _ = CloseHandle(t);
        r?;
        let mut p = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut p)?;
        let s = p.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(p.0 as _)));
        Ok(s)
    }
}
fn e_conta(t: &str) -> bool { t.starts_with("S-1-") && t.len() < 120 && t[4..].bytes().all(|c| c.is_ascii_digit() || c == b'-') }
fn parar(s: &Porta) {
    unsafe {
        let mut e = SERVICE_STATUS::default();
        let _ = ControlService(s.0, SERVICE_CONTROL_STOP, &mut e);
        for _ in 0..100 { if QueryServiceStatus(s.0, &mut e).is_err() || e.dwCurrentState == SERVICE_STOPPED { break } std::thread::sleep(Duration::from_millis(100)) }
    }
}
/// `dono` é a conta que pediu: quem aprova pode ser outra.
pub fn instalar(dono: &str) -> Resposta<()> {
    if !e_conta(dono) { return Err("conta estranha".into()) }
    let eu = std::env::current_exe().map_err(crate::texto)?;
    // Lido uma vez só: o que foi lido é o que vai ser gravado.
    let programa = fs::read(eu.with_file_name(ARQUIVO)).map_err(|e| format!("O arquivo do serviço não veio na instalação: {e}"))?;
    let pasta = pasta().map_err(|e| e.message())?;
    fs::create_dir_all(&pasta).map_err(crate::texto)?;
    let (alvo, novo) = (pasta.join(ARQUIVO), pasta.join("vitral-servico.novo"));
    fs::write(&novo, &programa).map_err(crate::texto)?;
    if let Ok(s) = servico(SERVICE_STOP | SERVICE_QUERY_STATUS) { parar(&s) }
    // Troca de uma vez: ou fica o novo inteiro, ou o antigo.
    let (de, para) = (HSTRING::from(novo.as_os_str()), HSTRING::from(alvo.as_os_str()));
    let mut r = Ok(());
    for _ in 0..20 { r = unsafe { MoveFileExW(&de, &para, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }; if r.is_ok() { break } std::thread::sleep(Duration::from_millis(150)) }
    if let Err(e) = r { let _ = fs::remove_file(&novo); return Err(e.message()) }
    registrar(&alvo, dono).map_err(|e| e.message())
}
fn registrar(alvo: &Path, dono: &str) -> Result<()> {
    unsafe {
        let g = gerente(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
        let (linha, titulo) = (HSTRING::from(format!("\"{}\"", alvo.display())), h!("Vitral Pulso"));
        let s = match CreateServiceW(g.0, &HSTRING::from(NOME), titulo, SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, &linha, None, None, None, None, None) {
            Ok(s) => Porta(s),
            Err(e) if WIN32_ERROR::from_error(&e) == Some(ERROR_SERVICE_EXISTS) => { let s = Porta(OpenServiceW(g.0, &HSTRING::from(NOME), SERVICE_ALL_ACCESS)?); ChangeServiceConfigW(s.0, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, &linha, None, None, None, w!("LocalSystem"), None, titulo)?; s }
            Err(e) => return Err(e),
        };
        let mut sobre: Vec<u16> = "Mede rede, disco e temperatura para o Pulso, do Vitral, e encerra programas de administrador quando você pede. Só roda com o Pulso aberto.".encode_utf16().chain([0]).collect();
        ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, Some(&SERVICE_DESCRIPTIONW { lpDescription: PWSTR(sobre.as_mut_ptr()) } as *const _ as _))?;
        // Só os poderes de que ele precisa: olhar os outros processos e ouvir os eventos do Windows.
        let mut poderes: Vec<u16> = "SeDebugPrivilege\0SeSystemProfilePrivilege\0SeChangeNotifyPrivilege\0\0".encode_utf16().collect();
        ChangeServiceConfig2W(s.0, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, Some(&SERVICE_REQUIRED_PRIVILEGES_INFOW { pmszRequiredPrivileges: PWSTR(poderes.as_mut_ptr()) } as *const _ as _))?;
        // O dono pode ver e chamar. Parar, mudar e apagar continuam só de administrador.
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)(A;;CCLCSWRPLORC;;;{dono})")), SDDL_REVISION_1, &mut d, None)?;
        let r = SetServiceObjectSecurity(s.0, DACL_SECURITY_INFORMATION, d);
        let _ = LocalFree(Some(HLOCAL(d.0)));
        r?;
        let t = HSTRING::from(dono);
        RegSetKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("SYSTEM\\CurrentControlSet\\Services\\{NOME}\\Parameters")), w!("Dono"), REG_SZ.0, Some(t.as_ptr() as _), (t.len() as u32 + 1) * 2).ok()
    }
}
// ---------- no lugar do Gerenciador do Windows ----------
/// Aqui o Windows olha antes de abrir o `taskmgr`: se houver um programa anotado, abre ele no lugar.
const TROCA: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
fn no_gerente(raiz: HKEY, chave: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    let r = unsafe { RegGetValueW(raiz, &HSTRING::from(chave), w!("Debugger"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    let t = (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))?;
    (!t.trim().is_empty()).then_some(t)
}
fn nossa_linha() -> Option<String> { Some(format!("\"{}\" {GERENTE}", pasta().ok()?.join(ARQUIVO).display())) }
fn e_nossa_linha(l: &str) -> bool { nossa_linha().is_some_and(|n| n.eq_ignore_ascii_case(l.trim())) }
/// Nunca mexe no que outro programa pôs ali.
fn trocar_em(raiz: HKEY, chave: &str, sim: bool) -> Resposta<()> {
    let nossa = nossa_linha().ok_or("Não achei a pasta de programas.")?;
    let c = HSTRING::from(chave);
    match no_gerente(raiz, chave) { Some(l) if !e_nossa_linha(&l) => return if sim { Err(DE_OUTRO.into()) } else { Ok(()) }, Some(_) if sim => return Ok(()), None if !sim => return Ok(()), _ => {} }
    unsafe {
        if sim { let t = HSTRING::from(nossa); return RegSetKeyValueW(raiz, &c, w!("Debugger"), REG_SZ.0, Some(t.as_ptr() as _), (t.len() as u32 + 1) * 2).ok().map_err(|e| e.message()) }
        RegDeleteKeyValueW(raiz, &c, w!("Debugger")).ok().map_err(|e| e.message())?;
        // A chave sai junto, se não sobrou nada dentro dela.
        let (mut k, mut chaves, mut valores) = (HKEY::default(), 1u32, 1u32);
        if RegOpenKeyExW(raiz, &c, None, KEY_READ, &mut k) == ERROR_SUCCESS {
            let _ = RegQueryInfoKeyW(k, None, None, None, Some(&mut chaves), None, None, Some(&mut valores), None, None, None, None);
            let _ = RegCloseKey(k);
            if chaves == 0 && valores == 0 { let _ = RegDeleteKeyW(raiz, &c); }
        }
    }
    Ok(())
}
const DE_OUTRO: &str = "Outro programa já abre no lugar do Gerenciador do Windows. Desligue isso nele primeiro.";
/// Na cópia aprovada. O arquivo de lá tem de ser o desta versão: um de antes não saberia atender, e o `Ctrl + Alt + Del` ficaria sem gerenciador nenhum.
fn trocar(sim: bool, dono: &str) -> Resposta<()> {
    if sim {
        if no_gerente(HKEY_LOCAL_MACHINE, TROCA).is_some_and(|l| !e_nossa_linha(&l)) { return Err(DE_OUTRO.into()) }
        let nosso = fs::read(std::env::current_exe().map_err(crate::texto)?.with_file_name(ARQUIVO)).map_err(crate::texto)?;
        if fs::read(pasta().map_err(|e| e.message())?.join(ARQUIVO)).ok() != Some(nosso) { instalar(dono)? }
    }
    trocar_em(HKEY_LOCAL_MACHINE, TROCA, sim)
}
/// Mostra a tela de aprovação do Windows.
pub fn no_lugar_do_windows(sim: bool) -> Resposta<()> {
    if !instalado() { return Err("Ligue o modo administrador primeiro.".into()) }
    let c = conta().map_err(|e| e.message())?;
    calado(|| match super::agir::como_admin(&format!("{CHAVE} gerente {} {c}", if sim { "sim" } else { "nao" }))? { 0 => Ok(()), 2 => Err(DE_OUTRO.into()), _ => Err("Não deu para trocar.".into()) })
}
/// Espera o aviso de que o Windows pediu o gerenciador, abre o Pulso, e conta quando a janela aparece.
pub fn esperar_o_gerente(abrir: impl Fn() + Send + 'static, apareceu: impl Fn() -> bool + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let (Ok(a), Ok(b)) = (CreateEventW(None, false, false, ABRIR_PULSO), CreateEventW(None, false, false, PULSO_ABRIU)) else { return };
        while WaitForSingleObject(a, INFINITE) == WAIT_OBJECT_0 {
            let _ = ResetEvent(b); abrir();
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(6) { if apareceu() { let _ = SetEvent(b); break } std::thread::sleep(Duration::from_millis(50)) }
        }
    });
}

pub fn tirar() -> Resposta<()> {
    // Antes do arquivo: com ele fora e a troca no lugar, o Windows não abriria gerenciador nenhum.
    trocar_em(HKEY_LOCAL_MACHINE, TROCA, false)?;
    if let Ok(s) = servico(SERVICE_STOP | SERVICE_QUERY_STATUS | DELETE.0) { parar(&s); unsafe { DeleteService(s.0) }.map_err(|e| e.message())? }
    let pasta = pasta().map_err(|e| e.message())?;
    // Só o que é nosso. A pasta sai se ficar vazia.
    for n in [ARQUIVO, "vitral-servico.novo"] { for _ in 0..20 { match fs::remove_file(pasta.join(n)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(150)), _ => break } } }
    let _ = fs::remove_dir(pasta);
    Ok(())
}
pub const CHAVE: &str = "--pulso-servico";
/// Na cópia aprovada, ou na desinstalação.
pub fn ajudar(a: &[String]) -> i32 { match a { [_, o, dono] if o == "instalar" => instalar(dono).is_err() as i32, [_, o] if o == "tirar" => tirar().is_err() as i32, [_, o, sim, dono] if o == "gerente" => match trocar(sim == "sim", dono) { Ok(()) => 0, Err(e) if e == DE_OUTRO => 2, Err(_) => 1 }, _ => 1 } }

// ---------- no Vitral ----------
#[derive(Serialize, Default, Debug, Clone)]
pub struct Estado { pub instalado: bool, /** Instalado, mas de outra versão do Vitral. */ pub velho: bool, pub respondendo: bool, /** O driver dos sensores está no PC. */ pub driver: bool, /** Quem abre no lugar do Gerenciador do Windows: "nosso", o programa que já está lá, ou nada. */ pub gerente: String }
pub fn instalado() -> bool { servico(SERVICE_QUERY_STATUS).is_ok() }
fn driver() -> bool { gerente(SC_MANAGER_CONNECT).is_ok_and(|g| unsafe { OpenServiceW(g.0, w!("PawnIO"), SERVICE_QUERY_STATUS).map(Porta) }.is_ok()) }
pub fn estado() -> Estado { let i = instalado(); let v = if i { pedir(&Pedido::Ola) } else { None }; if let Some(Volta::Versao(v)) = v { DELE.store(v, SeqCst) } Estado { instalado: i, velho: i && matches!(v, Some(Volta::Versao(v)) if v != VERSAO), respondendo: matches!(v, Some(Volta::Versao(VERSAO))), driver: driver(), gerente: match no_gerente(HKEY_LOCAL_MACHINE, TROCA) { Some(l) if e_nossa_linha(&l) => "nosso".into(), l => l.unwrap_or_default() } } }
pub fn ligar() -> Resposta<()> {
    let c = conta().map_err(|e| e.message())?;
    calado(|| if super::agir::como_admin(&format!("{CHAVE} instalar {c}"))? == 0 { Ok(()) } else { Err("Não deu para instalar o serviço.".into()) })
}
/// Enquanto ele é trocado ou tirado, ninguém daqui o chama: uma leitura no meio o abriria de novo.
static MEXENDO: AtomicBool = AtomicBool::new(false);
fn calado(f: impl FnOnce() -> Resposta<()>) -> Resposta<()> { MEXENDO.store(true, SeqCst); largar(); let r = f(); largar(); *SEM.lock().unwrap() = None; DELE.store(0, SeqCst); MEXENDO.store(false, SeqCst); r }
pub fn desligar() -> Resposta<()> { calado(|| if super::agir::como_admin(&format!("{CHAVE} tirar"))? == 0 { Ok(()) } else { Err("Não deu para tirar o serviço.".into()) }) }

struct Conversa { sai: File, entra: BufReader<File> }
static CONVERSA: Mutex<(Option<Conversa>, Option<Instant>)> = Mutex::new((None, None));
/// Fechou o Pulso: sem ninguém ligado, o serviço sai sozinho.
pub fn largar() { *CONVERSA.lock().unwrap() = (None, None) }
fn rodando() -> Option<u32> { let s = servico(SERVICE_QUERY_STATUS).ok()?; let (mut b, mut n) = ([0u8; size_of::<SERVICE_STATUS_PROCESS>()], 0u32); unsafe { QueryServiceStatusEx(s.0, SC_STATUS_PROCESS_INFO, Some(&mut b), &mut n).ok()?; Some(std::ptr::read_unaligned(b.as_ptr() as *const SERVICE_STATUS_PROCESS).dwProcessId) } }
/// O que ele mediu, sem nunca fazer a tela esperar: se ainda não há conversa, ela começa ao lado e a próxima leitura já traz.
pub fn medida() -> Option<Medida> { if !super::aberta() || !pronta() { return None } medir(&Pedido::Medir) }
fn pronta() -> bool {
    let Ok(g) = CONVERSA.try_lock() else { return false };
    if g.0.is_none() && g.1.is_none_or(|q| q.elapsed() > Duration::from_secs(10)) { std::thread::spawn(apresentar); }
    g.0.is_some()
}
fn apresentar() -> bool { let v = match pedir(&Pedido::Ola) { Some(Volta::Versao(v)) => v, _ => 0 }; DELE.store(v, SeqCst); v >= SERVE }
/// A versão do serviço que está atendendo. Um de antes encerra a conversa quando não entende o pedido.
static DELE: AtomicU32 = AtomicU32::new(0);
fn novo() -> bool { DELE.load(SeqCst) >= SERVE }
pub fn pedir_se_novo(p: &Pedido) -> Option<Volta> { if novo() || apresentar() { pedir(p) } else { None } }
static ULTIMA: Mutex<Option<(Instant, Sensores)>> = Mutex::new(None);
/// Graus e watts do processador.
pub type Sensores = (Option<f32>, Option<f32>);
fn medir(p: &Pedido) -> Option<Medida> { match pedir(p)? { Volta::Medida(m) => { if m.graus.or(m.watts).is_some() { *ULTIMA.lock().unwrap() = Some((Instant::now(), (m.graus, m.watts))) } Some(m) } _ => None } }
/// Este PC não tem o sensor, ou o serviço é de antes: não adianta manter ele aberto perguntando.
static SEM: Mutex<Option<Instant>> = Mutex::new(None);
/// Para o histórico e a dashboard. Com o Pulso fechado, só se a pessoa deixou.
pub fn sensores(fechado: bool) -> Sensores {
    if let Some((q, s)) = *ULTIMA.lock().unwrap() { if q.elapsed() < Duration::from_millis(1200) { return s } }
    if !(fechado || super::aberta()) || SEM.lock().unwrap().is_some_and(|q| q.elapsed() < Duration::from_secs(300)) || !pronta() { return (None, None) }
    let s = if novo() { medir(&Pedido::Sensores).map(|m| (m.graus, m.watts)) } else if DELE.load(SeqCst) == 0 { return (None, None) } else { None };
    if s.is_none_or(|(g, w)| g.or(w).is_none()) { *SEM.lock().unwrap() = Some(Instant::now()) }
    s.unwrap_or_default()
}
/// Os quadros por segundo de um programa, sem fazer ninguém esperar, ou por que não dá para saber.
pub fn quadros(pid: u32) -> (Option<f32>, Option<&'static str>) {
    if !pronta() { return (None, if instalado() { None } else { Some("sem") }) }
    match DELE.load(SeqCst) { 0 => (None, None), v if v < super::acordo::CONTA_QUADROS => (None, Some("velho")), _ => (match pedir(&Pedido::Quadros { pid }) { Some(Volta::Quadros(q)) => q, _ => None }, None) }
}
/// Ninguém pede nada há um tempo: larga, e o serviço sai sozinho.
pub fn faxina() { if super::aberta() { return } let parada = |q: &Option<Instant>| q.is_none_or(|q| q.elapsed() > Duration::from_secs(20)); if let Ok(mut g) = CONVERSA.try_lock() { if parada(&USADA.lock().unwrap()) { g.0 = None } } }
/// A última resposta que chegou.
static USADA: Mutex<Option<Instant>> = Mutex::new(None);
fn conversar() -> Option<Conversa> {
    let abrir = || fs::OpenOptions::new().access_mode(0x12019B).security_qos_flags(SECURITY_IDENTIFICATION.0).open(CANO);
    let f = match abrir() {
        Ok(f) => f,
        Err(_) => {
            let s = servico(SERVICE_START | SERVICE_QUERY_STATUS).ok()?;
            unsafe { let _ = StartServiceW(s.0, None); }
            (0..30).find_map(|_| { std::thread::sleep(Duration::from_millis(100)); abrir().ok() })?
        }
    };
    // Quem atende tem de ser o serviço que o Windows registrou com o nosso nome. Registrar pede administrador.
    let mut quem = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(f.as_raw_handle()), &mut quem) }.ok()?;
    if quem == 0 || rodando()? != quem { return None }
    Some(Conversa { entra: BufReader::with_capacity(64 << 10, f.try_clone().ok()?), sai: f })
}
/// Um serviço que parou de responder não pode levar a tela junto. A resposta chega inteira, de uma vez.
fn respondeu(f: &File, segundos: u64) -> bool { let (t, mut n) = (Instant::now(), 0u32); while unsafe { PeekNamedPipe(HANDLE(f.as_raw_handle()), None, 0, None, Some(&mut n), None) }.is_ok() { if n > 0 { return true } if t.elapsed() > Duration::from_secs(segundos) { return false } std::thread::sleep(Duration::from_millis(2)) } false }
/// Nada, quando o serviço não está instalado ou não respondeu.
pub fn pedir(p: &Pedido) -> Option<Volta> {
    if MEXENDO.load(SeqCst) { return None }
    let mut g = CONVERSA.lock().unwrap();
    for nova in [false, true] {
        if g.0.is_none() {
            // Falhou há pouco: não fica batendo na porta a cada segundo.
            if g.1.is_some_and(|q| q.elapsed() < Duration::from_secs(10)) { return None }
            g.0 = conversar();
            if g.0.is_none() { g.1 = Some(Instant::now()); return None }
        } else if nova { return None }
        let c = g.0.as_mut()?;
        let mut linha = serde_json::to_vec(p).ok()?;
        linha.push(b'\n');
        let mut volta = String::new();
        if c.sai.write_all(&linha).is_ok() && respondeu(&c.sai, if matches!(p, Pedido::Encerrar { .. } | Pedido::Preso { .. }) { 10 } else { 3 }) && c.entra.read_line(&mut volta).is_ok_and(|n| n > 0) { if let Ok(v) = serde_json::from_str(&volta) { *USADA.lock().unwrap() = Some(Instant::now()); return Some(v) } }
        // A conversa caiu. Pedido que muda alguma coisa não se repete às cegas.
        g.0 = None;
        if !matches!(p, Pedido::Ola | Pedido::Medir | Pedido::Sensores | Pedido::Quadros { .. } | Pedido::Preso { .. }) { return None }
    }
    None
}
#[cfg(test)]
mod testes {
    use super::*;
    /// Numa chave de mentira, na conta da pessoa: a de verdade só com a aprovação dela.
    #[test] fn a_troca_respeita_quem_ja_esta() {
        let k = "Software\\VitralTeste\\taskmgr.exe"; let ler = || no_gerente(HKEY_CURRENT_USER, k);
        let limpa = || unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, w!("Software\\VitralTeste")); };
        limpa(); trocar_em(HKEY_CURRENT_USER, k, false).unwrap(); assert!(ler().is_none());
        trocar_em(HKEY_CURRENT_USER, k, true).unwrap(); assert!(e_nossa_linha(&ler().unwrap()));
        trocar_em(HKEY_CURRENT_USER, k, false).unwrap(); assert!(ler().is_none());
        let outro = HSTRING::from("\"C:\\outro\\programa.exe\""); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(k), w!("Debugger"), REG_SZ.0, Some(outro.as_ptr() as _), (outro.len() as u32 + 1) * 2).ok().unwrap(); }
        assert!(trocar_em(HKEY_CURRENT_USER, k, true).is_err() && trocar_em(HKEY_CURRENT_USER, k, false).is_ok() && ler().unwrap().contains("outro")); limpa();
    }
    /// Como o histórico faz, com a janela fechada. Precisa do serviço instalado. `cargo test de_fechado -- --ignored --nocapture`
    #[test] #[ignore] fn sensores_de_fechado() { let v: Vec<_> = (0..5).map(|_| { super::faxina(); let s = super::sensores(true); std::thread::sleep(std::time::Duration::from_secs(5)); s }).collect(); println!("{v:?}"); assert!(v[1..].iter().all(|s| s.0.is_some())); }
    /// Com o serviço instalado e o jogo de mentira compilado. `cargo test quadros_de_verdade -- --ignored --nocapture`
    #[test] #[ignore] fn quadros_de_verdade() {
        let (e, d) = (std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("examples/tela_cheia.exe"), std::env::temp_dir().join("vitral-tela-cheia.txt"));
        let mut j = std::process::Command::new(e).args(["8", d.to_str().unwrap(), "12", "sem"]).spawn().unwrap();
        let v: Vec<_> = (0..7).map(|_| { std::thread::sleep(std::time::Duration::from_secs(1)); super::quadros(j.id()) }).collect();
        let _ = j.wait(); println!("{v:?}"); println!("{}", std::fs::read_to_string(&d).unwrap()); let _ = std::fs::remove_file(d);
        assert!(v.last().unwrap().0.is_some_and(|q| q > 20.0));
    }
    #[test] fn a_conta_e_so_numero() { assert!(super::e_conta(&super::conta().unwrap()) && !super::e_conta("S-1-5)(A;;GA;;;WD") && !super::e_conta("")); }
}
