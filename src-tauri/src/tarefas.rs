//! A barra de tarefas do Windows: normal, ocultando sozinha ou escondida de vez.
//! Escondida, ela precisa voltar aconteça o que acontecer. Por isso uma segunda cópia do Vitral, sem janela nenhuma, só
//! espera a primeira terminar, de qualquer jeito, e devolve a barra.
use std::{process::Command, sync::atomic::{AtomicBool, Ordering::Relaxed}, thread, time::Duration};
use tauri::{AppHandle, Manager};
use windows::{core::*, Win32::{Foundation::*, System::Threading::*, UI::{Shell::*, WindowsAndMessaging::*}}};
use crate::{bandeja, config::Guardada, partida};

const GUARDA: &str = "--devolver-barra=";
static ESCONDER: AtomicBool = AtomicBool::new(false);
static TEM_GUARDA: AtomicBool = AtomicBool::new(false);
/// O Windows já tinha mostrado a barra quando a escondemos na abertura?
static VISTA: AtomicBool = AtomicBool::new(false);
static ASSUMIU: AtomicBool = AtomicBool::new(false);
pub fn ja_vista() -> bool { VISTA.load(Relaxed) }

fn estado() -> u32 { let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() }; unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 } }
fn mudar_estado(e: u32) {
    let Some(h) = bandeja::barra_real() else { return };
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, lParam: LPARAM(e as isize), ..Default::default() };
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d); }
}
/// A principal e a de cada monitor a mais.
fn todas() -> Vec<HWND> {
    let mut v: Vec<HWND> = bandeja::barra_real().into_iter().collect();
    let mut h = HWND::default();
    while let Some(n) = unsafe { FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), w!("Shell_SecondaryTrayWnd"), None) }.ok().filter(|h| !h.is_invalid()) { v.push(n); h = n }
    v
}
fn mostrar(sim: bool) { for h in todas() { unsafe { if IsWindowVisible(h).as_bool() != sim { let _ = ShowWindow(h, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE }); } } } }

/// Deixa a barra como as configurações pedem. Na primeira mudança guarda como ela estava, para devolver igual.
pub fn acertar(app: &AppHandle) {
    let cfg = app.state::<Guardada>();
    let w = cfg.ler().windows;
    let modo = w.barra_tarefas.as_str();
    let mexe = matches!(modo, "ocultar" | "esconder");
    if mexe && w.barra_antes.is_none() { let _ = cfg.mudar(serde_json::json!({ "windows": { "barraAntes": estado() } })); }
    let antes = cfg.ler().windows.barra_antes;
    if modo == "esconder" { guardar(antes.unwrap_or(0)) }
    ESCONDER.store(modo == "esconder", Relaxed);
    if mexe {
        if estado() & ABS_AUTOHIDE == 0 { mudar_estado(estado() | ABS_AUTOHIDE) }
        mostrar(modo != "esconder");
    } else if let Some(e) = antes {
        mostrar(true);
        mudar_estado(e);
        let _ = cfg.mudar(serde_json::json!({ "windows": { "barraAntes": null } }));
    }
}
/// No login, a barra some assim que o Explorer a mostra, em vez de esperar as nossas telas ficarem prontas. A guarda vem antes.
pub fn esconder_cedo() {
    let Some(c) = std::env::var_os("APPDATA").map(|p| std::path::Path::new(&p).join("dev.vitral.app").join("config.json")) else { return };
    let w = Guardada::abrir(c).ler().windows;
    let ("esconder", Some(antes)) = (w.barra_tarefas.as_str(), w.barra_antes) else { return };
    guardar(antes);
    thread::spawn(|| {
        let t = std::time::Instant::now();
        while !ASSUMIU.load(Relaxed) && t.elapsed() < Duration::from_secs(90) {
            // Sem esperar resposta: o Explorer ainda está subindo e pode demorar a atender.
            for h in todas() { unsafe { if IsWindowVisible(h).as_bool() { VISTA.store(true, Relaxed); let _ = ShowWindowAsync(h, SW_HIDE); } } }
            thread::sleep(Duration::from_millis(30));
        }
    });
}
/// O Windows traz a barra de volta quando o Iniciar abre ou chega aviso.
pub fn vigiar(app: AppHandle) {
    thread::spawn(move || {
        acertar(&app);
        ASSUMIU.store(true, Relaxed);
        loop { thread::sleep(Duration::from_millis(if ESCONDER.load(Relaxed) { 150 } else { 600 })); if ESCONDER.load(Relaxed) { mostrar(false) } }
    });
}
/// Ao fechar. A escolha continua salva para a próxima vez.
pub fn devolver(app: &AppHandle) {
    ESCONDER.store(false, Relaxed);
    if let Some(e) = app.state::<Guardada>().ler().windows.barra_antes { mostrar(true); mudar_estado(e) }
}

fn guardar(antes: u32) {
    if TEM_GUARDA.swap(true, Relaxed) { return }
    if let Err(e) = std::env::current_exe().and_then(|exe| Command::new(exe).arg(format!("{GUARDA}{},{antes}", std::process::id())).spawn()) { eprintln!("barra: {e}"); TEM_GUARDA.store(false, Relaxed) }
}
/// É a cópia que só espera? Então espera, devolve e termina.
pub fn sou_guarda() -> bool {
    let Some((pid, antes)) = std::env::args().find_map(|a| ler(a.strip_prefix(GUARDA)?)) else { return false };
    partida::marcar_guarda();
    unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(p, INFINITE); let _ = CloseHandle(p); } }
    crate::acervo::tomar::resgatar();
    // Se o Vitral está se reabrindo, ele esconde de novo em seguida.
    for _ in 0..20 { mostrar(true); mudar_estado(antes); thread::sleep(Duration::from_millis(50)); if todas().iter().all(|h| unsafe { IsWindowVisible(*h) }.as_bool()) && estado() == antes { break } }
    true
}
fn ler(t: &str) -> Option<(u32, u32)> { let (a, b) = t.split_once(',')?; Some((a.parse().ok()?, b.parse().ok()?)) }

#[cfg(test)]
mod testes {
    #[test]
    fn le_o_recado_do_guarda() {
        assert_eq!(super::ler("1234,2"), Some((1234, 2)));
        assert!(super::ler("1234").is_none() && super::ler("x,1").is_none());
    }
}
