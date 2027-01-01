//! Quadros por segundo, placa de vídeo e processador, para o painel e para o contador no canto do jogo.
use std::{sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, thread::{self, sleep}, time::Duration};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::{Foundation::HWND, Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY}, System::Threading::GetCurrentProcessId, UI::WindowsAndMessaging::*};
use crate::{beirada, config::Guardada, pulso::{maquina, servico}, sistema, vigia};

pub const NOME: &str = "contador";
const TAMANHO: (f64, f64) = (420.0, 40.0);

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Medidas { fps: Option<f32>, /** Por que não há quadros: "sem" o serviço, ou ele é "velho". */ falta: Option<&'static str>, /** De 0 a 1. */ placa: Option<f32>, graus_placa: Option<f32>, processador: Option<f32>, graus_processador: Option<f32> }
pub fn dono(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)) }; p }
pub fn ler(h: HWND) -> Medidas {
    let (pid, placa, p) = (dono(h), maquina::placa_agora(), sistema::ler_processador());
    let (fps, falta) = if pid == 0 || pid == unsafe { GetCurrentProcessId() } { (None, None) } else { servico::quadros(pid) };
    Medidas { fps, falta, placa: placa.map(|p| p.0), graus_placa: placa.and_then(|p| p.1), processador: p, graus_processador: servico::sensores(true).0 }
}

static JANELA: AtomicIsize = AtomicIsize::new(0);
static RODANDO: AtomicBool = AtomicBool::new(false);
pub fn fechou() { JANELA.store(0, Relaxed) }
/// O contador só existe com a opção ligada, e só aparece com alguém em tela cheia na frente. Na exclusiva não: tiraria o jogo dela.
pub fn acertar(app: &AppHandle) {
    let quer = |a: &AppHandle| { let c = a.state::<Guardada>().ler().palco; c.ligado && c.fps };
    if !quer(app) || RODANDO.swap(true, Relaxed) { return }
    let app = app.clone();
    thread::spawn(move || {
        while quer(&app) {
            let f = unsafe { GetForegroundWindow() };
            let h = HWND(JANELA.load(Relaxed) as _);
            if vigia::alguma_cheia() && !super::exclusiva() && !f.is_invalid() && dono(f) != unsafe { GetCurrentProcessId() } {
                if app.get_webview_window(NOME).is_none() { crate::abrir_painel(&app, NOME, NOME, "Contador do Vitral", TAMANHO, |j| j.skip_taskbar(true).always_on_top(true).focused(false)); }
                else if !h.is_invalid() { let _ = app.emit_to(NOME, "contador", ler(f)); por(h, f); }
            } else if !h.is_invalid() { unsafe { let _ = ShowWindowAsync(h, SW_HIDE); } }
            sleep(Duration::from_millis(1000));
        }
        if let Some(j) = app.get_webview_window(NOME) { let _ = j.close(); }
        RODANDO.store(false, Relaxed);
    });
}
/// No canto de cima da tela do jogo, sem tirar o foco dele.
fn por(h: HWND, jogo: HWND) {
    let m = unsafe { MonitorFromWindow(jogo, MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
    let Some(t) = beirada::ler_telas().into_iter().find(|t| t.id == m) else { return };
    let e = t.escala();
    unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), t.toda.left + (14.0 * e) as i32, t.toda.top + (12.0 * e) as i32, (TAMANHO.0 * e) as i32, (TAMANHO.1 * e) as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS); }
}
/// A página ficou pronta. O clique passa por ela e cai no jogo.
#[tauri::command(async)]
pub fn contador_pronto(janela: tauri::WebviewWindow) -> crate::Resposta<()> {
    if janela.label() != NOME { return Err("só o contador".into()) }
    janela.set_ignore_cursor_events(true).map_err(crate::texto)?;
    JANELA.store(janela.hwnd().map_err(crate::texto)?.0 as isize, Relaxed);
    Ok(())
}
