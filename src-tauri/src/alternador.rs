//! O nosso Alt + Tab. O gancho de `atalhos.rs` avisa das teclas; aqui fica a lista, a escolha e as miniaturas, que o Windows desenha
//! ao vivo dentro da nossa janela (DWM), sem captura de tela.
use std::{sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex}, thread, time::Duration};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use crate::{config::Guardada, dock, vigia};

pub const NOME: &str = "alternar";
/// Toque rápido troca de janela sem mostrar nada.
const DEMORA: Duration = Duration::from_millis(110);

/// `proporcao` é a largura dividida pela altura.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Opcao { pub h: i64, pub titulo: String, pub app: String, pub nome: String, pub minimizada: bool, pub proporcao: f64 }
#[derive(Default)]
struct Estado { lista: Vec<Opcao>, atual: usize, vez: u32, aberta: bool }
static ESTADO: Mutex<Estado> = Mutex::new(Estado { lista: vec![], atual: 0, vez: 0, aberta: false });
static MINIATURAS: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// A tela já arrumou a vez de número tal, e pode aparecer.
static ARRUMADA: AtomicIsize = AtomicIsize::new(-1);

pub fn acertar(app: &AppHandle) {
    match (app.state::<Guardada>().ler().windows.alt_tab, app.get_webview_window(NOME)) {
        (true, None) => crate::abrir_painel(app, NOME, NOME, "Janelas do Vitral", (1200.0, 700.0), |j| j.skip_taskbar(true).always_on_top(true).focused(false)),
        (false, Some(j)) => { let _ = j.close(); }
        _ => {}
    }
}

/// Alt + Tab, ou com Shift para voltar.
pub fn andar(app: &AppHandle, volta: bool) {
    let mut e = ESTADO.lock().unwrap();
    if e.aberta { let n = e.lista.len(); e.atual = passo(e.atual, n, volta); let a = e.atual; drop(e); let _ = app.emit_to(NOME, "alternar-atual", a); return }
    let lista = unsafe { listar(app) };
    if lista.is_empty() { return }
    // Quem está na frente é o primeiro; na área de trabalho, ninguém está.
    let na_frente = lista[0].h == unsafe { GetForegroundWindow() }.0 as i64;
    *e = Estado { atual: if volta { lista.len() - 1 } else if na_frente { 1.min(lista.len() - 1) } else { 0 }, vez: e.vez.wrapping_add(1), aberta: true, lista };
    // O app de antes viu o Alt descer e não vai ver o Tab. Sem outra tecla no meio, soltar o Alt abriria o menu dele.
    crate::atalhos::disfarcar();
    let (vez, pacote) = (e.vez, (e.lista.clone(), e.atual, e.vez));
    drop(e);
    if let Some(j) = app.get_webview_window(NOME) { if let Err(e) = colocar(app, &j) { eprintln!("alternar: {e}") } }
    let _ = app.emit_to(NOME, "alternar", pacote);
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(DEMORA);
        let minha = || { let e = ESTADO.lock().unwrap(); e.aberta && e.vez == vez };
        for _ in 0..60 { if !minha() || ARRUMADA.load(Relaxed) == vez as isize { break } thread::sleep(Duration::from_millis(10)) }
        if minha() { if let Some(h) = app.get_webview_window(NOME).and_then(|j| j.hwnd().ok()) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS); } } }
        // Se a subida do Alt se perder, a tela não pode ficar aberta para sempre.
        while minha() { if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 { escolher(&app, None); break } thread::sleep(Duration::from_millis(60)) }
    });
}
fn passo(atual: usize, n: usize, volta: bool) -> usize { if n == 0 { 0 } else if volta { (atual + n - 1) % n } else { (atual + 1) % n } }
/// O mouse ou as setas apontaram outra.
pub fn ir(app: &AppHandle, i: usize) {
    let mut e = ESTADO.lock().unwrap();
    if !e.aberta || i >= e.lista.len() || e.atual == i { return }
    e.atual = i;
    drop(e);
    let _ = app.emit_to(NOME, "alternar-atual", i);
}
/// Soltou o Alt, ou clicou numa.
pub fn escolher(app: &AppHandle, i: Option<usize>) {
    let alvo = { let mut e = ESTADO.lock().unwrap(); if !e.aberta { return } e.aberta = false; let i = i.unwrap_or(e.atual); e.lista.get(i).map(|o| o.h) };
    if let Some(h) = alvo { vigia::adiar_foco(900); unsafe { dock::trazer(HWND(h as isize as _)) } }
    esconder(app);
}
pub fn cancelar(app: &AppHandle) { { let mut e = ESTADO.lock().unwrap(); if !e.aberta { return } e.aberta = false } esconder(app) }
fn esconder(app: &AppHandle) {
    // Direto no Windows, como para mostrar: o Tauri não sabe que ela apareceu e ignoraria o `hide`.
    if let Some(h) = app.get_webview_window(NOME).and_then(|j| j.hwnd().ok()) { unsafe { let _ = ShowWindowAsync(h, SW_HIDE); } }
    soltar_miniaturas();
    let _ = app.emit_to(NOME, "alternar", (Vec::<Opcao>::new(), 0, 0));
}

fn colocar(app: &AppHandle, j: &WebviewWindow) -> tauri::Result<()> {
    let Some(m) = app.primary_monitor()? else { return Ok(()) };
    let (p, t) = (m.position(), m.size());
    let (l, a) = (t.width * 9 / 10, t.height * 8 / 10);
    j.set_size(PhysicalSize::new(l, a))?;
    j.set_position(PhysicalPosition::new(p.x + (t.width - l) as i32 / 2, p.y + (t.height - a) as i32 / 2))
}

/// As janelas da barra, da usada há pouco para a usada há mais tempo.
unsafe fn listar(app: &AppHandle) -> Vec<Opcao> {
    let ordem = vigia::recentes();
    let mut v = dock::abertas_com_app();
    v.sort_by_key(|(b, _)| ordem.iter().position(|h| *h == b.h).unwrap_or(usize::MAX));
    v.into_iter().map(|(b, app_da)| {
        let h = HWND(b.h as _);
        let (l, a) = if b.minimizada { guardada(app, h).unwrap_or((16.0, 10.0)) } else { let r = visivel(h).unwrap_or(b.area); ((r.right - r.left).max(1) as f64, (r.bottom - r.top).max(1) as f64) };
        Opcao { h: b.h as i64, titulo: b.titulo, app: app_da.id, nome: app_da.nome, minimizada: b.minimizada, proporcao: (l / a).clamp(0.5, 2.4) }
    }).collect()
}
/// O Windows guarda o último quadro da janela minimizada. O tamanho dele, já que a janela em si vira um toco fora da tela.
unsafe fn guardada(app: &AppHandle, h: HWND) -> Option<(f64, f64)> {
    quadro(app.get_webview_window(NOME)?.hwnd().ok()?, h)
}
unsafe fn quadro(dona: HWND, h: HWND) -> Option<(f64, f64)> {
    let t = DwmRegisterThumbnail(dona, h).ok()?;
    let r = DwmQueryThumbnailSourceSize(t);
    let _ = DwmUnregisterThumbnail(t);
    r.ok().filter(|s| s.cx > 200 && s.cy > 60).map(|s| (s.cx as f64, s.cy as f64))
}
/// Largura dividida pela altura da imagem de uma janela, para quem vai desenhar em `dona`.
pub unsafe fn proporcao(dona: HWND, h: HWND) -> f64 {
    let (l, a) = if IsIconic(h).as_bool() { quadro(dona, h).unwrap_or((16.0, 10.0)) } else { visivel(h).map_or((16.0, 10.0), |r| ((r.right - r.left).max(1) as f64, (r.bottom - r.top).max(1) as f64)) };
    (l / a).clamp(0.4, 3.0)
}
/// A janela sem a borda invisível que o Windows põe em volta para dar onde pegar com o mouse.
unsafe fn visivel(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()?;
    Some(r)
}

// ---------- miniaturas ----------
#[derive(Deserialize, Clone, Copy)]
pub struct Lugar { pub h: i64, x: f64, y: f64, w: f64, a: f64 }
fn soltar_miniaturas() { soltar(&mut MINIATURAS.lock().unwrap()) }
pub fn soltar(v: &mut Vec<isize>) { for t in v.drain(..) { unsafe { let _ = DwmUnregisterThumbnail(t); } } }
/// A tela arrumou os cartões e diz onde vai cada imagem.
pub fn miniaturas(j: &WebviewWindow, vez: u32, lugares: Vec<Lugar>) -> std::result::Result<(), String> {
    let (dona, e) = (j.hwnd().map_err(|e| e.to_string())?, j.scale_factor().map_err(|e| e.to_string())?);
    let conhecidas: Vec<i64> = { let s = ESTADO.lock().unwrap(); if !s.aberta || s.vez != vez { return Ok(()) } s.lista.iter().map(|o| o.h).collect() };
    soltar_miniaturas();
    let v = unsafe { desenhar(dona, e, lugares.into_iter().filter(|l| conhecidas.contains(&l.h))) };
    MINIATURAS.lock().unwrap().extend(v);
    ARRUMADA.store(vez as isize, Relaxed);
    Ok(())
}
/// Pede ao Windows a imagem ao vivo de cada janela, por cima da nossa. Quem recebe os números é que solta depois.
pub unsafe fn desenhar(dona: HWND, e: f64, lugares: impl Iterator<Item = Lugar>) -> Vec<isize> {
    let mut v = vec![];
    for l in lugares {
        {
            let fonte = HWND(l.h as isize as _);
            let Ok(t) = DwmRegisterThumbnail(dona, fonte) else { continue };
            let mut p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY, opacity: 255, fVisible: true.into(), fSourceClientAreaOnly: false.into(),
                rcDestination: RECT { left: (l.x * e).round() as i32, top: (l.y * e).round() as i32, right: ((l.x + l.w) * e).round() as i32, bottom: ((l.y + l.a) * e).round() as i32 }, ..Default::default()
            };
            let mut w = RECT::default();
            if let (false, Some(r), Ok(())) = (IsIconic(fonte).as_bool(), visivel(fonte), GetWindowRect(fonte, &mut w)) { p.dwFlags |= DWM_TNP_RECTSOURCE; p.rcSource = RECT { left: r.left - w.left, top: r.top - w.top, right: r.right - w.left, bottom: r.bottom - w.top }; }
            let _ = DwmUpdateThumbnailProperties(t, &p);
            v.push(t);
        }
    }
    v
}

#[cfg(test)]
mod testes {
    #[test]
    fn anda_em_roda() {
        let p = super::passo;
        assert_eq!((p(0, 3, false), p(2, 3, false), p(0, 3, true), p(0, 1, false), p(0, 0, true)), (1, 0, 2, 0, 0));
    }
}
