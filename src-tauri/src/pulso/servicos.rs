//! Os serviços do Windows. Ver é de graça; ligar e parar passa pela tela de aprovação.
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, System::Services::*}};
use crate::Resposta;

#[derive(Serialize, Clone, Debug)]
pub struct Servico { pub id: String, pub nome: String, pub sobre: String, /** 0 é parado. */ pub pid: u32, /** "rodando", "parado" ou "mudando". */ pub estado: &'static str, /** "automatico", "atraso", "manual", "desligado" ou nada. */ pub inicio: &'static str, /** Aceita ser parado agora. */ pub para: bool }

struct Porta(SC_HANDLE);
impl Drop for Porta { fn drop(&mut self) { unsafe { let _ = CloseServiceHandle(self.0); } } }

unsafe fn config2<T: Copy>(s: &Porta, qual: SERVICE_CONFIG, ler: impl FnOnce(&T) -> String) -> String {
    let mut b = vec![0u64; 1024];
    let mut n = 0;
    let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, 8192);
    if QueryServiceConfig2W(s.0, qual, Some(bytes), &mut n).is_ok() { ler(&*(b.as_ptr() as *const T)) } else { String::new() }
}
/// O começo e a explicação quase nunca mudam, e perguntar abre um por um.
type Ficha = (&'static str, String);
static FICHAS: std::sync::Mutex<Option<(std::time::Instant, std::collections::HashMap<String, Ficha>)>> = std::sync::Mutex::new(None);
unsafe fn ficha(g: &Porta, id: PCWSTR) -> Ficha {
    let Ok(s) = OpenServiceW(g.0, id, SERVICE_QUERY_CONFIG) else { return ("", String::new()) };
    let s = Porta(s);
    let (mut b, mut n) = (vec![0u64; 1024], 0);
    let c = b.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW;
    let inicio = if QueryServiceConfigW(s.0, Some(c), 8192, &mut n).is_ok() { match (*c).dwStartType { SERVICE_AUTO_START => "automatico", SERVICE_DEMAND_START => "manual", SERVICE_DISABLED => "desligado", _ => "" } } else { "" };
    let atraso = inicio == "automatico" && !config2::<SERVICE_DELAYED_AUTO_START_INFO>(&s, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, |a| if a.fDelayedAutostart.as_bool() { "1".into() } else { String::new() }).is_empty();
    (if atraso { "atraso" } else { inicio }, config2::<SERVICE_DESCRIPTIONW>(&s, SERVICE_CONFIG_DESCRIPTION, |d| if d.lpDescription.is_null() { String::new() } else { d.lpDescription.to_string().unwrap_or_default() }))
}
pub fn ler() -> Vec<Servico> {
    unsafe {
        let Ok(g) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return vec![] };
        let g = Porta(g);
        let (mut falta, mut n) = (0u32, 0u32);
        let _ = EnumServicesStatusExW(g.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, None, &mut falta, &mut n, None, None);
        let mut b = vec![0u64; falta as usize / 8 + 2048];
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
        if EnumServicesStatusExW(g.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut falta, &mut n, None, None).is_err() { return vec![] }
        let mut f = FICHAS.lock().unwrap();
        if f.as_ref().is_some_and(|f| f.0.elapsed().as_secs() > 60) { *f = None }
        let f = &mut f.get_or_insert_with(|| (std::time::Instant::now(), Default::default())).1;
        let mut v: Vec<Servico> = std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize).iter().map(|s| {
            let (id, p) = (s.lpServiceName.to_string().unwrap_or_default(), &s.ServiceStatusProcess);
            let (inicio, sobre) = f.entry(id.clone()).or_insert_with(|| ficha(&g, PCWSTR(s.lpServiceName.0))).clone();
            Servico { nome: s.lpDisplayName.to_string().unwrap_or_default(), id, sobre, pid: p.dwProcessId, inicio, para: p.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0, estado: match p.dwCurrentState { SERVICE_RUNNING => "rodando", SERVICE_STOPPED => "parado", _ => "mudando" } }
        }).collect();
        v.sort_by_key(|s| s.nome.to_lowercase());
        v
    }
}
/// Só com administrador: roda na cópia aprovada.
pub fn mexer(id: &str, acao: &str) -> Resposta<()> {
    unsafe {
        let g = Porta(OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(|e| e.message())?);
        let s = Porta(OpenServiceW(g.0, &HSTRING::from(id), SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS).map_err(|e| e.message())?);
        let mut e = SERVICE_STATUS::default();
        let mut esperar = |quer: SERVICE_STATUS_CURRENT_STATE| { for _ in 0..100 { if QueryServiceStatus(s.0, &mut e).is_ok() && e.dwCurrentState == quer { return Ok(()) } std::thread::sleep(std::time::Duration::from_millis(100)) } Err("O serviço não respondeu a tempo.".to_string()) };
        if matches!(acao, "parar" | "reiniciar") {
            let mut x = SERVICE_STATUS::default();
            match ControlService(s.0, SERVICE_CONTROL_STOP, &mut x) { Err(e) if WIN32_ERROR::from_error(&e) != Some(ERROR_SERVICE_NOT_ACTIVE) => return Err(e.message()), _ => {} }
            esperar(SERVICE_STOPPED)?;
        }
        if matches!(acao, "iniciar" | "reiniciar") {
            match StartServiceW(s.0, None) { Err(e) if WIN32_ERROR::from_error(&e) != Some(ERROR_SERVICE_ALREADY_RUNNING) => return Err(e.message()), _ => {} }
            esperar(SERVICE_RUNNING)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod testes {
    #[test] fn le_os_servicos() {
        let v = super::ler();
        let a = v.iter().find(|s| s.id == "Audiosrv").expect("o áudio do Windows");
        assert!(v.len() > 100 && !a.sobre.is_empty() && a.inicio == "automatico" && (a.estado == "rodando") == (a.pid > 0), "{a:?}");
    }
}
