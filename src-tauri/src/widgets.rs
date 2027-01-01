//! Os widgets da área de trabalho: uma janela transparente para cada tela que tem algum, logo acima dos ícones e embaixo de todos os programas.
//! Só os cartões existem para o mouse; no resto, o clique chega nos ícones. Sem widget na tela, não há janela nenhuma.
use std::{sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, thread, time::Duration};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
use crate::{area, beirada, config::{Config, Guardada}, mural::tocador};

const NOMES: [&str; 4] = ["widgets", "widgets-2", "widgets-3", "widgets-4"];
static JANELAS: [AtomicIsize; 4] = [const { AtomicIsize::new(0) }; 4];
/// Dá para ver esta agora? Coberta por uma janela, ela para de trabalhar.
static VISTAS: [AtomicBool; 4] = [const { AtomicBool::new(true) }; 4];
pub fn qual(nome: &str) -> Option<usize> { NOMES.iter().position(|n| *n == nome) }
fn quer(c: &Config, i: usize) -> bool { c.widgets.ligado && c.widgets.lista.iter().any(|w| w.tela == i) }

pub fn acertar(app: &AppHandle) {
    let (c, telas) = (app.state::<Guardada>().ler(), beirada::ler_telas());
    for (i, nome) in NOMES.into_iter().enumerate() {
        match (telas.get(i).filter(|_| quer(&c, i)), app.get_webview_window(nome)) {
            (Some(t), None) => {
                let (e, u) = (t.escala(), t.util);
                crate::abrir_painel(app, nome, nome, "Widgets do Vitral", ((u.right - u.left) as f64 / e, (u.bottom - u.top) as f64 / e), move |j| j.position(u.left as f64 / e, u.top as f64 / e).skip_taskbar(true).focused(false));
            }
            (None, Some(j)) => { fechou(i); let _ = j.close(); }
            _ => {}
        }
    }
}
/// Com um programa por cima de tudo, a janela dos widgets não está à vista. Vale sim para qualquer outra.
pub fn a_vista(nome: &str) -> bool { qual(nome).is_none_or(|i| VISTAS[i].load(Relaxed)) }
pub fn fechou(i: usize) { JANELAS[i].store(0, Relaxed); VISTAS[i].store(true, Relaxed) }
/// Já desenhou: aparece no lugar dela, sem tirar o foco de ninguém.
pub fn mostrar(i: usize, j: &WebviewWindow) -> tauri::Result<()> {
    let h = j.hwnd()?;
    if let Some(t) = beirada::ler_telas().get(i) { unsafe { colocar(h, t.util); if let Some(r) = raiz() { assentar(h, r) } } }
    JANELAS[i].store(h.0 as isize, Relaxed);
    unsafe { let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE); }
    Ok(())
}
unsafe fn colocar(h: HWND, u: RECT) {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r).is_ok() && r != u { let _ = SetWindowPos(h, None, u.left, u.top, u.right - u.left, u.bottom - u.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
}
/// A janela que tem os ícones.
fn raiz() -> Option<HWND> { unsafe { area::icones().map(|(d, _)| GetAncestor(d, GA_ROOT)).filter(|h| !h.is_invalid()) } }
/// Logo acima dos ícones, sempre: abrir um programa não a traz junto, e no Win + D, que sobe a área de trabalho, ela sobe também.
unsafe fn assentar(h: HWND, raiz: HWND) {
    let nossa = |x: HWND| JANELAS.iter().any(|j| j.load(Relaxed) == x.0 as isize);
    let mut b = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
    for _ in 0..400 { if b.is_invalid() || b == raiz || IsWindowVisible(b).as_bool() && !nossa(b) { break } b = GetWindow(b, GW_HWNDNEXT).unwrap_or_default() }
    if b == raiz { return }
    let mut a = GetWindow(raiz, GW_HWNDPREV).unwrap_or_default();
    if a == h { return }
    // Só há janelas "sempre visíveis" acima: o lugar dela é a mais alta das comuns.
    if a.is_invalid() || GetWindowLongPtrW(a, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 { a = HWND_TOP }
    let _ = SetWindowPos(h, Some(a), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
}
pub fn vigiar(app: AppHandle) {
    thread::spawn(move || {
        let mut volta = 0u32; let mut pai = None;
        loop {
            thread::sleep(Duration::from_millis(120));
            if JANELAS.iter().all(|j| j.load(Relaxed) == 0) { continue }
            if volta % 16 == 0 { pai = raiz() }
            let telas = if volta % 4 == 0 { beirada::ler_telas() } else { vec![] };
            for (i, j) in JANELAS.iter().enumerate() {
                let h = HWND(j.load(Relaxed) as _);
                if h.is_invalid() { continue }
                unsafe {
                    if !IsWindow(Some(h)).as_bool() { continue }
                    if let Some(r) = pai { assentar(h, r) }
                    if let Some(t) = telas.get(i) {
                        colocar(h, t.util);
                        let vista = !tocador::a_toa() && !tocador::tampada(t.toda, t.util, false);
                        if VISTAS[i].swap(vista, Relaxed) != vista { let _ = app.emit_to(NOMES[i], "widgets-vistos", vista); }
                    }
                }
            }
            volta = volta.wrapping_add(1);
        }
    });
}

#[derive(Serialize)]
pub struct Tela { largura: f64, altura: f64 }
/// O espaço livre de cada tela, em pixels do CSS, a principal primeiro.
#[tauri::command(async)]
pub fn widgets_telas() -> Vec<Tela> { beirada::ler_telas().iter().take(NOMES.len()).map(|t| Tela { largura: (t.util.right - t.util.left) as f64 / t.escala(), altura: (t.util.bottom - t.util.top) as f64 / t.escala() }).collect() }
#[tauri::command]
pub fn widgets_vistos(janela: WebviewWindow) -> bool { qual(janela.label()).is_none_or(|i| VISTAS[i].load(Relaxed)) }
/// Em que tela o mouse está, e onde nela: para o widget que foi solto fora da dele.
#[tauri::command]
pub fn widgets_mouse() -> Option<(usize, f64, f64)> {
    let mut p = POINT::default(); unsafe { GetCursorPos(&mut p) }.ok()?;
    beirada::ler_telas().iter().take(NOMES.len()).position(|t| p.x >= t.toda.left && p.x < t.toda.right && p.y >= t.toda.top && p.y < t.toda.bottom).and_then(|i| { let t = beirada::ler_telas().get(i).copied()?; Some((i, (p.x - t.util.left) as f64 / t.escala(), (p.y - t.util.top) as f64 / t.escala())) })
}
