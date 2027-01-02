//! O nosso Alt + Tab. O gancho de `atalhos.rs` avisa das teclas; aqui fica a lista, a escolha e as miniaturas, que o Windows desenha
//! ao vivo dentro da nossa janela (DWM), sem captura de tela.
use std::{sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex}, thread, time::Duration};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use crate::{config::Guardada, dock, rolo, vigia};

pub const NOME: &str = "alternar";
/// Toque rápido troca de janela sem mostrar nada.
const DEMORA: Duration = Duration::from_millis(110);

/// `proporcao` é a largura dividida pela altura.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Opcao { pub h: i64, pub titulo: String, pub app: String, pub nome: String, pub minimizada: bool, pub proporcao: f64 }
#[derive(Default)]
struct Estado { lista: Vec<Opcao>, atual: usize, vez: u32, aberta: bool, /** Esta vez é no rolo (`rolo.rs`). */ rolo: bool }
static ESTADO: Mutex<Estado> = Mutex::new(Estado { lista: vec![], atual: 0, vez: 0, aberta: false, rolo: false });
static MINIATURAS: Mutex<Vec<Viva>> = Mutex::new(vec![]);
/// A tela já arrumou a vez de número tal, e pode aparecer.
static ARRUMADA: AtomicIsize = AtomicIsize::new(-1);

pub fn acertar(app: &AppHandle) {
    let w = app.state::<Guardada>().ler().windows;
    if w.alt_tab && w.alt_tab_jeito == "rolo" && !rolo::pronto() { thread::spawn(rolo::preparar); }
    match (w.alt_tab, app.get_webview_window(NOME)) {
        (true, None) => crate::abrir_painel(app, NOME, NOME, "Janelas do Vitral", (1200.0, 700.0), |j| j.skip_taskbar(true).always_on_top(true).focused(false)),
        (false, Some(j)) => { let _ = j.close(); }
        _ => {}
    }
}

/// Alt + Tab, ou com Shift para voltar.
pub fn andar(app: &AppHandle, volta: bool) {
    let mut e = ESTADO.lock().unwrap();
    if e.aberta { let n = e.lista.len(); e.atual = passo(e.atual, n, volta); let a = e.atual; if e.rolo { rolo::passo(if volta { -1 } else { 1 }) } drop(e); let _ = app.emit_to(NOME, "alternar-atual", a); return }
    let lista = unsafe { listar(app) };
    if lista.is_empty() { return }
    // Quem está na frente é o primeiro; na área de trabalho, ninguém está.
    let na_frente = lista[0].h == unsafe { GetForegroundWindow() }.0 as i64;
    *e = Estado { atual: if volta { lista.len() - 1 } else if na_frente { 1.min(lista.len() - 1) } else { 0 }, vez: e.vez.wrapping_add(1), aberta: true, rolo: rolo::pronto() && app.state::<Guardada>().ler().windows.alt_tab_jeito == "rolo", lista };
    // O app de antes viu o Alt descer e não vai ver o Tab. Sem outra tecla no meio, soltar o Alt abriria o menu dele.
    crate::atalhos::disfarcar();
    let (vez, no_rolo, atual, pacote) = (e.vez, e.rolo, e.atual, (e.lista.clone(), e.atual, e.vez, e.rolo));
    let janelas: Vec<(isize, String)> = e.lista.iter().map(|o| (o.h as isize, o.app.clone())).collect();
    drop(e);
    if let Some(j) = app.get_webview_window(NOME) {
        match colocar(app, &j, no_rolo) { Ok(Some((tela, escala))) if no_rolo => rolo::abrir(janelas, atual, tela, escala), Ok(_) => {} Err(e) => eprintln!("alternar: {e}") }
    }
    let _ = app.emit_to(NOME, "alternar", pacote);
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(DEMORA);
        let minha = || { let e = ESTADO.lock().unwrap(); e.aberta && e.vez == vez };
        for _ in 0..60 { if !minha() || ARRUMADA.load(Relaxed) == vez as isize { break } thread::sleep(Duration::from_millis(10)) }
        if minha() { if let Some(h) = app.get_webview_window(NOME).and_then(|j| j.hwnd().ok()) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS); } } }
        // Com o estado na mão: se soltarem o Alt agora, o fechar vem depois do mostrar, e nunca antes.
        { let e = ESTADO.lock().unwrap(); if no_rolo && e.aberta && e.vez == vez { rolo::mostrar() } }
        // Se a subida do Alt se perder, a tela não pode ficar aberta para sempre.
        while minha() { if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 { escolher(&app, None); break } thread::sleep(Duration::from_millis(60)) }
    });
}
fn passo(atual: usize, n: usize, volta: bool) -> usize { if n == 0 { 0 } else if volta { (atual + n - 1) % n } else { (atual + 1) % n } }
/// O mouse ou as setas apontaram outra.
pub fn ir(app: &AppHandle, i: usize) {
    let mut e = ESTADO.lock().unwrap();
    if !e.aberta || i >= e.lista.len() || e.atual == i { return }
    if e.rolo { rolo::passo(rolo::caminho(e.atual, i, e.lista.len())) }
    e.atual = i;
    drop(e);
    let _ = app.emit_to(NOME, "alternar-atual", i);
}
/// Clicou no rolo, neste ponto da tela dele: no da frente, abre; em outro, ele vem para a frente.
pub fn tocar(app: &AppHandle, x: f32, y: f32) {
    let Some(d) = rolo::tocar([x, y]) else { return };
    if d == 0 { return escolher(app, None) }
    let mut e = ESTADO.lock().unwrap();
    if !e.aberta || !e.rolo || e.lista.is_empty() { return }
    e.atual = (e.atual as i32 + d).rem_euclid(e.lista.len() as i32) as usize;
    rolo::passo(d);
    let a = e.atual;
    drop(e);
    let _ = app.emit_to(NOME, "alternar-atual", a);
}
pub fn no_rolo() -> bool { ESTADO.lock().unwrap().rolo }
/// A tela do rolo já se arrumou.
pub fn arrumada(vez: u32) { ARRUMADA.store(vez as isize, Relaxed) }
/// Soltou o Alt, ou clicou numa.
pub fn escolher(app: &AppHandle, i: Option<usize>) {
    let alvo = { let mut e = ESTADO.lock().unwrap(); if !e.aberta { return } e.aberta = false; let i = i.unwrap_or(e.atual); e.lista.get(i).map(|o| o.h) };
    if let Some(h) = alvo { vigia::adiar_foco(900); unsafe { dock::trazer_vivo(HWND(h as isize as _)) } }
    esconder(app);
}
pub fn cancelar(app: &AppHandle) { { let mut e = ESTADO.lock().unwrap(); if !e.aberta { return } e.aberta = false } esconder(app) }
fn esconder(app: &AppHandle) {
    // Direto no Windows, como para mostrar: o Tauri não sabe que ela apareceu e ignoraria o `hide`.
    if let Some(h) = app.get_webview_window(NOME).and_then(|j| j.hwnd().ok()) { unsafe { let _ = ShowWindowAsync(h, SW_HIDE); } }
    soltar_miniaturas();
    rolo::fechar();
    let _ = app.emit_to(NOME, "alternar", (Vec::<Opcao>::new(), 0, 0, false));
}

/// O rolo toma a tela toda, porque escurece o que está atrás. Devolve ela, e quantos pixels tem um do CSS.
fn colocar(app: &AppHandle, j: &WebviewWindow, toda: bool) -> tauri::Result<Option<(RECT, f32)>> {
    let Some(m) = app.primary_monitor()? else { return Ok(None) };
    let (p, t) = (m.position(), m.size());
    let tela = RECT { left: p.x, top: p.y, right: p.x + t.width as i32, bottom: p.y + t.height as i32 };
    if toda { if let Ok(h) = j.hwnd() { unsafe { rolo::nao_e_jogo(windows::Win32::Foundation::HWND(h.0)) } } j.set_size(*t)?; j.set_position(*p)?; return Ok(Some((tela, m.scale_factor() as f32))) }
    let (l, a) = (t.width * 9 / 10, t.height * 8 / 10);
    j.set_size(PhysicalSize::new(l, a))?;
    j.set_position(PhysicalPosition::new(p.x + (t.width - l) as i32 / 2, p.y + (t.height - a) as i32 / 2))?;
    Ok(Some((tela, m.scale_factor() as f32)))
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
/// A imagem de uma janela desenhada pelo Windows por cima da nossa. Ao soltar, ela some.
pub struct Viva { t: isize, l: Lugar, /** O pedaço da janela que aparece, sem a borda invisível. */ fonte: RECT }
impl Drop for Viva { fn drop(&mut self) { unsafe { let _ = DwmUnregisterThumbnail(self.t); } } }
impl Viva {
    /// `caixa` é onde está, agora, o balão que ainda anda, e onde ele vai parar. A imagem vai junto, e o que passa da beirada não aparece.
    pub fn por(&self, e: f64, caixa: Option<([f64; 4], [f64; 2])>) {
        let (l, s) = (self.l, self.fonte);
        let (mut r, mut f) = ([l.x, l.y, l.x + l.w, l.y + l.a], [s.left as f64, s.top as f64, s.right as f64, s.bottom as f64]);
        if let Some(([x, y, w, a], [fx, fy])) = caixa {
            let (inteira, fonte) = ([r[0] + x - fx, r[1] + y - fy, r[2] + x - fx, r[3] + y - fy], f);
            r = [inteira[0].max(x), inteira[1].max(y), inteira[2].min(x + w), inteira[3].min(y + a)];
            for i in 0..4 { let (o, q) = (i % 2, i % 2 + 2); f[i] = fonte[o] + (r[i] - inteira[o]) / (inteira[q] - inteira[o]).max(1.0) * (fonte[q] - fonte[o]) }
        }
        let inteiro = |v: [f64; 4], e: f64| RECT { left: (v[0] * e).round() as i32, top: (v[1] * e).round() as i32, right: (v[2] * e).round() as i32, bottom: (v[3] * e).round() as i32 };
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY | DWM_TNP_RECTSOURCE, opacity: 255, fVisible: (r[2] - r[0] >= 1.0 && r[3] - r[1] >= 1.0).into(), fSourceClientAreaOnly: false.into(),
            rcDestination: inteiro(r, e), rcSource: inteiro(f, 1.0),
        };
        unsafe { let _ = DwmUpdateThumbnailProperties(self.t, &p); }
    }
}
fn soltar_miniaturas() { MINIATURAS.lock().unwrap().clear() }
/// A tela arrumou os cartões e diz onde vai cada imagem.
pub fn miniaturas(j: &WebviewWindow, vez: u32, lugares: Vec<Lugar>) -> std::result::Result<(), String> {
    let (dona, e) = (j.hwnd().map_err(|e| e.to_string())?, j.scale_factor().map_err(|e| e.to_string())?);
    let conhecidas: Vec<i64> = { let s = ESTADO.lock().unwrap(); if !s.aberta || s.vez != vez { return Ok(()) } s.lista.iter().map(|o| o.h).collect() };
    soltar_miniaturas();
    let v = unsafe { desenhar(dona, e, lugares.into_iter().filter(|l| conhecidas.contains(&l.h)), None) };
    MINIATURAS.lock().unwrap().extend(v);
    ARRUMADA.store(vez as isize, Relaxed);
    Ok(())
}
/// O pedaço da imagem `t` que é a janela de verdade, sem a borda invisível.
unsafe fn pedaco(t: isize, h: HWND) -> Option<RECT> {
    let mut w = RECT::default();
    if let (false, Some(r), Ok(())) = (IsIconic(h).as_bool(), visivel(h), GetWindowRect(h, &mut w)) { return Some(RECT { left: r.left - w.left, top: r.top - w.top, right: r.right - w.left, bottom: r.bottom - w.top }) }
    let s = DwmQueryThumbnailSourceSize(t).ok().filter(|s| s.cx > 0 && s.cy > 0)?;
    Some(RECT { left: 0, top: 0, right: s.cx, bottom: s.cy })
}
pub unsafe fn miolo(dona: HWND, h: HWND) -> Option<RECT> { let t = DwmRegisterThumbnail(dona, h).ok()?; let r = pedaco(t, h); let _ = DwmUnregisterThumbnail(t); r.filter(|r| r.right > r.left && r.bottom > r.top) }
/// Pede ao Windows a imagem ao vivo de cada janela, por cima da nossa.
pub unsafe fn desenhar(dona: HWND, e: f64, lugares: impl Iterator<Item = Lugar>, caixa: Option<([f64; 4], [f64; 2])>) -> Vec<Viva> {
    lugares.filter_map(|l| {
        let fonte = HWND(l.h as isize as _);
        let t = DwmRegisterThumbnail(dona, fonte).ok()?;
        let mut v = Viva { t, l, fonte: RECT::default() };
        v.fonte = pedaco(t, fonte)?;
        v.por(e, caixa);
        Some(v)
    }).collect()
}

#[cfg(test)]
mod testes {
    #[test]
    fn anda_em_roda() {
        let p = super::passo;
        assert_eq!((p(0, 3, false), p(2, 3, false), p(0, 3, true), p(0, 1, false), p(0, 0, true)), (1, 0, 2, 0, 0));
    }
}
