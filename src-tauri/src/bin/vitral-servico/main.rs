//! O serviço de administrador do Pulso. Mora em Program Files, onde só um administrador escreve, e atende uma conta só: a que instalou.
//! Não abre programa, não escreve arquivo, e nada entra aqui além do que está em `acordo.rs`. Sem ninguém ligado, ele fecha.
#![windows_subsystem = "windows"]
#[path = "../../pulso/acordo.rs"] mod acordo;
#[path = "../../pulso/cru.rs"] #[allow(dead_code)] mod cru;
#[path = "../../pulso/mexer.rs"] #[allow(dead_code)] mod mexer;
mod cano;
mod gerente;
mod kernel;
mod quadros;
mod rastro;

use std::{sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, OnceLock}, thread, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::Services::*}};

static ALCA: AtomicIsize = AtomicIsize::new(0);
static PARAR: AtomicBool = AtomicBool::new(false);
static CHEGADA: OnceLock<Instant> = OnceLock::new();

fn dizer(estado: SERVICE_STATUS_CURRENT_STATE) {
    let s = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: estado, dwControlsAccepted: if estado == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 }, dwWaitHint: 3000, ..Default::default() };
    unsafe { let _ = SetServiceStatus(SERVICE_STATUS_HANDLE(ALCA.load(SeqCst) as _), &s); }
}
unsafe extern "system" fn ordem(o: u32, _: u32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> u32 {
    match o { SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => { dizer(SERVICE_STOP_PENDING); PARAR.store(true, SeqCst); 0 } SERVICE_CONTROL_INTERROGATE => 0, _ => ERROR_CALL_NOT_IMPLEMENTED.0 }
}
unsafe extern "system" fn comecar(_: u32, _: *mut PWSTR) {
    let Ok(h) = RegisterServiceCtrlHandlerExW(&HSTRING::from(acordo::NOME), Some(ordem), None) else { return };
    ALCA.store(h.0 as isize, SeqCst);
    dizer(SERVICE_START_PENDING);
    let _ = CHEGADA.set(Instant::now());
    if cano::abrir().is_ok() {
        dizer(SERVICE_RUNNING);
        // Sem ninguém há meio minuto, ele sai. Quem abre de novo é o Pulso.
        let mut sozinho = Instant::now();
        while !PARAR.load(SeqCst) && sozinho.elapsed() < Duration::from_secs(30) { thread::sleep(Duration::from_millis(250)); rastro::conferir(); quadros::conferir(); if cano::ligados() > 0 { sozinho = Instant::now() } }
        rastro::desligar();
        quadros::desligar();
    }
    dizer(SERVICE_STOPPED);
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some(acordo::GERENTE) { return gerente::abrir() }
    let mut nome: Vec<u16> = acordo::NOME.encode_utf16().chain([0]).collect();
    let t = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(nome.as_mut_ptr()), lpServiceProc: Some(comecar) }, SERVICE_TABLE_ENTRYW::default()];
    // Aberto com dois cliques, não há quem o chame, e ele só termina.
    unsafe { let _ = StartServiceCtrlDispatcherW(t.as_ptr()); }
}
