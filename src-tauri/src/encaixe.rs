//! Encaixe de janelas: cada tela tem a sua divisão. Arrastar com Shift mostra as partes, Win + Z ou parar o mouse no maximizar abre a escolha, e cada app pode voltar sozinho para onde ficou.
use std::{collections::HashMap, sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex, OnceLock}, thread, time::Duration};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use crate::{beirada::{self, Tela}, config::Guardada, dock, notas, vigia, Resposta};

pub const PARTES: &str = "encaixe";
pub const ESCOLHA: &str = "arrumar";
static APP: OnceLock<AppHandle> = OnceLock::new();

// ---------- as divisões ----------
/// Uma parte da tela. Cortada, ela vira duas: "v" põe uma do lado da outra, "h" uma em cima da outra.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Parte { pub corte: String, /** Onde corta, de 0 a 1. */ pub em: f64, pub partes: Vec<Parte> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Divisao { pub nome: String, pub parte: Parte }
fn inteira() -> Parte { Parte::default() }
fn corte(c: &str, em: f64, a: Parte, b: Parte) -> Parte { Parte { corte: c.into(), em, partes: vec![a, b] } }
pub fn padrao() -> Vec<Divisao> {
    let d = |nome: &str, parte| Divisao { nome: nome.into(), parte };
    vec![
        d("Metades", corte("v", 0.5, inteira(), inteira())),
        d("Principal e lado", corte("v", 0.65, inteira(), inteira())),
        d("Principal e dois", corte("v", 0.6, inteira(), corte("h", 0.5, inteira(), inteira()))),
        d("Três colunas", corte("v", 1.0 / 3.0, inteira(), corte("v", 0.5, inteira(), inteira()))),
        d("Centro largo", corte("v", 0.25, inteira(), corte("v", 2.0 / 3.0, inteira(), inteira()))),
        d("Quatro", corte("v", 0.5, corte("h", 0.5, inteira(), inteira()), corte("h", 0.5, inteira(), inteira()))),
    ]
}
/// Esquerda, topo, largura e altura de cada uma, de 0 a 1, na ordem em que a árvore anda.
pub fn partes(p: &Parte) -> Vec<[f64; 4]> {
    fn anda(p: &Parte, [x, y, l, a]: [f64; 4], fundo: u32, v: &mut Vec<[f64; 4]>) {
        let em = p.em.clamp(0.1, 0.9);
        match (p.corte.as_str(), p.partes.as_slice()) {
            ("v", [b, c]) if fundo < 5 => { anda(b, [x, y, l * em, a], fundo + 1, v); anda(c, [x + l * em, y, l * (1.0 - em), a], fundo + 1, v) }
            ("h", [b, c]) if fundo < 5 => { anda(b, [x, y, l, a * em], fundo + 1, v); anda(c, [x, y + a * em, l, a * (1.0 - em)], fundo + 1, v) }
            _ => v.push([x, y, l, a]),
        }
    }
    let mut v = vec![];
    anda(p, [0.0, 0.0, 1.0, 1.0], 0, &mut v);
    v
}
/// Na tela de verdade, com o vão entre elas e na beirada. As contas vão pelas beiradas, para duas vizinhas nunca deixarem um risco.
fn em_pixels([x, y, l, a]: [f64; 4], util: RECT, vao: i32) -> RECT {
    let (tl, ta) = ((util.right - util.left - vao) as f64, (util.bottom - util.top - vao) as f64);
    let (px, py) = (|v: f64| util.left + vao + (tl * v).round() as i32, |v: f64| util.top + vao + (ta * v).round() as i32);
    RECT { left: px(x), top: py(y), right: px(x + l) - vao, bottom: py(y + a) - vao }
}
/// Qual está embaixo do mouse. No vão entre duas, a mais perto.
fn embaixo(v: &[RECT], p: POINT) -> Option<usize> {
    let longe = |r: &RECT| { let (dx, dy) = ((r.left - p.x).max(p.x - r.right).max(0) as i64, (r.top - p.y).max(p.y - r.bottom).max(0) as i64); dx * dx + dy * dy };
    v.iter().enumerate().min_by_key(|(_, r)| longe(r)).map(|(i, _)| i)
}
struct NaTela { tela: Tela, qual: usize, areas: Vec<RECT> }
/// A divisão desta tela, já em pixels.
fn da_tela(app: &AppHandle, p: POINT) -> Option<NaTela> {
    let c = app.state::<Guardada>().ler().encaixe;
    let tela = beirada::da_vez(p);
    let n = beirada::ler_telas().iter().position(|t| t.id == tela.id)?;
    let qual = c.telas.get(n).copied().unwrap_or(0).min(c.divisoes.len().checked_sub(1)?);
    let vao = (c.vao as f64 * tela.escala()).round() as i32;
    Some(NaTela { areas: partes(&c.divisoes[qual].parte).into_iter().map(|a| em_pixels(a, tela.util, vao)).collect(), tela, qual })
}

// ---------- mover ----------
/// Janela comum, que a pessoa pode esticar.
unsafe fn serve(h: HWND) -> bool {
    let (e, ex) = (WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32), WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32));
    IsWindowVisible(h).as_bool() && e.contains(WS_THICKFRAME) && !e.contains(WS_CHILD) && !ex.contains(WS_EX_TOOLWINDOW) && !ex.contains(WS_EX_NOACTIVATE) && !vigia::do_sistema(h)
}
unsafe fn a_vista(h: HWND) -> RECT { let mut r = RECT::default(); if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() { let _ = GetWindowRect(h, &mut r); } r }
/// Põe a parte visível da janela exatamente em `r`. A borda invisível que o Windows deixa em volta passa para fora.
unsafe fn por(h: HWND, r: RECT) -> bool {
    if IsZoomed(h).as_bool() || IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
    // Numa tela de outra escala a borda muda de tamanho quando ela chega lá, então mede e acerta de novo.
    for _ in 0..3 {
        let (mut w, v) = (RECT::default(), a_vista(h));
        if GetWindowRect(h, &mut w).is_err() { return false }
        if v == r { return true }
        let (e, t, d, b) = (v.left - w.left, v.top - w.top, w.right - v.right, w.bottom - v.bottom);
        if SetWindowPos(h, None, r.left - e, r.top - t, r.right - r.left + e + d, r.bottom - r.top + t + b, SWP_NOZORDER | SWP_NOACTIVATE).is_err() { return false }
    }
    true
}
/// As que nós encaixamos: onde ficou, e o tamanho que ela tinha antes.
static ENCAIXADAS: Mutex<Option<HashMap<isize, (RECT, i32, i32)>>> = Mutex::new(None);
unsafe fn encaixar(app: &AppHandle, h: HWND, t: &NaTela, n: usize) {
    let Some(r) = t.areas.get(n).copied() else { return };
    let antes = a_vista(h);
    if !por(h, r) { return }
    { let mut e = ENCAIXADAS.lock().unwrap(); let e = e.get_or_insert_default(); e.retain(|j, _| IsWindow(Some(HWND(*j as _))).as_bool()); let tam = e.get(&(h.0 as isize)).map_or((antes.right - antes.left, antes.bottom - antes.top), |x| (x.1, x.2)); e.insert(h.0 as isize, (r, tam.0, tam.1)); }
    lembrar(app, h, t, n);
}

// ---------- arrastar com Shift ----------
static ARRASTANDO: AtomicIsize = AtomicIsize::new(0);
static OUVINTE: Mutex<Option<u32>> = Mutex::new(None);
pub fn iniciar(app: AppHandle) { let _ = APP.set(app.clone()); let _ = LUGARES.set(Mutex::new(app.path().app_config_dir().ok().and_then(|p| std::fs::read(p.join("lugares.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())); acertar(&app) }
/// Liga e desliga conforme as configurações. Pode ser chamada à vontade.
pub fn acertar(app: &AppHandle) {
    let c = app.state::<Guardada>().ler().encaixe;
    match (c.ligado && c.arrastar, app.get_webview_window(PARTES)) {
        (true, None) => crate::abrir_painel(app, PARTES, PARTES, "Encaixe do Vitral", (800.0, 600.0), |j| j.skip_taskbar(true).focused(false).focusable(false)),
        (false, Some(j)) => { let _ = j.close(); }
        _ => {}
    }
    if c.ligado && c.maximizar { olhar_maximizar(app.clone()) } else { OLHANDO.store(0, Relaxed) }
    let mut o = OUVINTE.lock().unwrap();
    match (c.ligado && (c.arrastar || c.lembrar), *o) {
        (true, None) => {
            let (tx, rx) = std::sync::mpsc::channel();
            thread::spawn(move || unsafe {
                let _ = tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
                let g = [SetWinEventHook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, None, Some(arrastou), 0, 0, WINEVENT_OUTOFCONTEXT), SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(nasceu), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)];
                // O que já estava aberto não é janela nova.
                for b in dock::abertas_simples() { VISTAS.lock().unwrap().get_or_insert_default().insert(b); }
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
                for g in g { let _ = UnhookWinEvent(g); }
            });
            *o = rx.recv().ok();
        }
        (false, Some(t)) => { unsafe { let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)); } *o = None }
        _ => {}
    }
}
unsafe extern "system" fn arrastou(_: HWINEVENTHOOK, evento: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto != OBJID_WINDOW.0 { return }
    if evento == EVENT_SYSTEM_MOVESIZEEND { ARRASTANDO.store(0, Relaxed); return }
    let Some(app) = APP.get() else { return };
    if !app.state::<Guardada>().ler().encaixe.arrastar || !serve(h) { return }
    ARRASTANDO.store(h.0 as isize, Relaxed);
    let j = h.0 as isize;
    thread::spawn(move || acompanhar(HWND(j as _)));
}
/// Do começo ao fim de um arrasto. Sem Shift não mostra nada, e a janela segue o caminho dela.
unsafe fn acompanhar(h: HWND) {
    let Some(app) = APP.get() else { return };
    let comeco = a_vista(h);
    let tam = |r: RECT| (r.right - r.left, r.bottom - r.top);
    let (mut mostra, mut mudou): (Option<(isize, usize)>, bool) = (None, false);
    let mut ultimo: Option<(NaTela, usize)> = None;
    while ARRASTANDO.load(Relaxed) == h.0 as isize {
        thread::sleep(Duration::from_millis(16));
        // Encaixada por nós, ela muda de tamanho sozinha ao sair; as outras, se mudou, é a pessoa esticando a borda.
        if !mudou && tam(a_vista(h)) != tam(comeco) && !IsZoomed(h).as_bool() && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 { mudou = true }
        let shift = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0;
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let novo = if shift && !mudou { da_tela(app, p).and_then(|t| embaixo(&t.areas, p).map(|n| (t, n))) } else { None };
        let agora = novo.as_ref().map(|(t, n)| (t.tela.id, *n));
        if agora != mostra {
            match &novo { Some((t, n)) => mostrar(app, h, t, *n, mostra.map(|m| m.0) != Some(t.tela.id)), None => esconder(app) }
            mostra = agora;
        }
        if let Some(n) = novo { ultimo = Some(n) } else if !shift { ultimo = None }
    }
    esconder(app);
    if let Some((t, n)) = ultimo { thread::sleep(Duration::from_millis(30)); encaixar(app, h, &t, n); return }
    // Saiu do encaixe: volta ao tamanho que tinha, embaixo do mouse.
    let fim = a_vista(h);
    let guardada = ENCAIXADAS.lock().unwrap().get_or_insert_default().remove(&(h.0 as isize));
    if let Some((r, l, a)) = guardada { if tam(fim) == tam(r) && (fim.left, fim.top) != (r.left, r.top) && !IsZoomed(h).as_bool() {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let parte = (p.x - fim.left) as f64 / (fim.right - fim.left).max(1) as f64;
        let x = p.x - (l as f64 * parte) as i32;
        por(h, RECT { left: x, top: fim.top, right: x + l, bottom: fim.top + a });
    } }
}
#[derive(Serialize, Clone)]
struct Mostra { areas: Vec<[f64; 4]>, atual: usize }
/// Embaixo da janela que está sendo levada, para ela continuar à vista.
unsafe fn mostrar(app: &AppHandle, levada: HWND, t: &NaTela, atual: usize, outra: bool) {
    let Some(h) = app.get_webview_window(PARTES).and_then(|j| j.hwnd().ok()) else { return };
    let (u, e) = (t.tela.util, t.tela.escala());
    let _ = app.emit_to(PARTES, "encaixe", Mostra { areas: t.areas.iter().map(|r| [(r.left - u.left) as f64 / e, (r.top - u.top) as f64 / e, (r.right - r.left) as f64 / e, (r.bottom - r.top) as f64 / e]).collect(), atual });
    if outra { let _ = SetWindowPos(h, Some(levada), u.left, u.top, u.right - u.left, u.bottom - u.top, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE); let _ = SetWindowPos(h, Some(levada), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS); }
}
unsafe fn esconder(app: &AppHandle) { if let Some(h) = app.get_webview_window(PARTES).and_then(|j| j.hwnd().ok()) { if IsWindowVisible(h).as_bool() { let _ = ShowWindowAsync(h, SW_HIDE); let _ = app.emit_to(PARTES, "encaixe", Mostra { areas: vec![], atual: 0 }); } } }

// ---------- parar no maximizar ----------
/// O menu de divisões do Windows é do Explorer: uma janelinha com o desenho, e outra, que não se vê, que recebe os cliques. As duas somem assim que nascem.
/// A chave dele no registro só valeria depois de reiniciar o Explorer.
unsafe fn calar_o_do_windows(p: POINT) {
    use windows::core::w;
    let mut do_explorer = 0;
    GetWindowThreadProcessId(GetShellWindow(), Some(&mut do_explorer));
    for (classe, nome) in [(w!("Xaml_WindowedPopupClass"), w!("PopupHost")), (w!("XamlExplorerHostIslandWindow"), windows::core::PCWSTR::null())] {
        let mut h = HWND::default();
        while let Ok(n) = FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), classe, nome) {
            if n.is_invalid() { break }
            h = n;
            let mut dele = 0;
            GetWindowThreadProcessId(n, Some(&mut dele));
            if dele != do_explorer || !IsWindowVisible(n).as_bool() { continue }
            // O Alt + Tab e a Visão de Tarefas usam a mesma classe, mas do tamanho da tela.
            let mut r = RECT::default();
            let _ = GetWindowRect(n, &mut r);
            if parece_o_menu(r, p) { let _ = ShowWindowAsync(n, SW_HIDE); }
        }
    }
}
fn parece_o_menu(r: RECT, p: POINT) -> bool { r.right - r.left <= 1100 && r.bottom - r.top <= 800 && (r.right == r.left || (p.x > r.left - 700 && p.x < r.right + 700 && p.y > r.top - 700 && p.y < r.bottom + 700)) }
/// O mouse está no botão de maximizar desta janela? Quem responde é ela, como faz para o Windows.
unsafe fn no_maximizar(p: POINT) -> Option<HWND> {
    let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
    if h.is_invalid() || !serve(h) || WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32) & WS_MAXIMIZEBOX == WINDOW_STYLE(0) { return None }
    // Só perto do alto dela: perguntar custa, e o botão nunca está no meio.
    let r = a_vista(h);
    if p.y < r.top - 2 || p.y > r.top + 64 || p.x < r.right - 260 || p.x > r.right { return None }
    let mut v = 0usize;
    let ponto = LPARAM(((p.y as i16 as u16 as isize) << 16) | p.x as i16 as u16 as isize);
    (SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), ponto, SMTO_ABORTIFHUNG, 60, Some(&mut v)).0 != 0 && v as u32 == HTMAXBUTTON).then_some(h)
}
static OLHANDO: AtomicIsize = AtomicIsize::new(0);
/// Fica de olho no mouse. Parado não custa nada: só pergunta a uma janela quando ele chegou perto do canto dela.
fn olhar_maximizar(app: AppHandle) {
    if OLHANDO.swap(1, Relaxed) != 0 { return }
    thread::spawn(move || unsafe {
        let (mut em, mut desde, mut feito, mut antes) = (0isize, std::time::Instant::now(), false, POINT::default());
        while OLHANDO.load(Relaxed) != 0 {
            // Com o mouse no botão, o do Windows pode nascer a qualquer momento.
            if em == 0 { thread::sleep(Duration::from_millis(70)) } else { for _ in 0..7 { thread::sleep(Duration::from_millis(10)); calar_o_do_windows(antes) } }
            let mut p = POINT::default();
            if GetCursorPos(&mut p).is_err() { continue }
            // Clicou: a pessoa quer maximizar, e não escolher.
            if GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 { feito = em != 0; continue }
            if p == antes && (em == 0 || feito) { continue }
            antes = p;
            let h = if vigia::coberta() { None } else { no_maximizar(p) }.map_or(0, |h| h.0 as isize);
            if h != em { (em, desde, feito) = (h, std::time::Instant::now(), false) }
            if em != 0 && !feito && desde.elapsed() > Duration::from_millis(380) { feito = true; abrir_no_botao(&app, HWND(em as _), p) }
        }
    });
}
/// Quem abriu foi o mouse: a escolha não pega o teclado, e some quando ele vai embora.
static PELO_MOUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn pelo_mouse() -> bool { PELO_MOUSE.load(Relaxed) }
pub fn mostrar_escolha(h: HWND) -> Resposta<()> { unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) }.map_err(crate::texto) }
unsafe fn abrir_no_botao(app: &AppHandle, h: HWND, p: POINT) {
    if app.get_webview_window(ESCOLHA).is_some() { return }
    PARA.store(h.0 as isize, Relaxed);
    PELO_MOUSE.store(true, Relaxed);
    let (t, (l, a)) = (beirada::da_vez(p), tamanho(app));
    let (e, r) = (t.escala(), a_vista(h));
    let (lp, ap) = ((l * e) as i32, (a * e) as i32);
    let x = (p.x - lp / 2).clamp(t.util.left + 8, (t.util.right - lp - 8).max(t.util.left + 8));
    let baixo = r.top.max(t.util.top) + (40.0 * e) as i32;
    let y = if baixo + ap <= t.util.bottom { baixo } else { (r.top - ap - 6).max(t.util.top) };
    let dela = RECT { left: x, top: y, right: x + lp, bottom: y + ap };
    crate::abrir_painel(app, ESCOLHA, ESCOLHA, "Encaixe do Vitral", (l, a), move |j| j.skip_taskbar(true).always_on_top(true).focused(false).focusable(false).position(x as f64 / e, y as f64 / e));
    let (app, h) = (app.clone(), h.0 as isize);
    thread::spawn(move || {
        let (mut fora, comeco) = (0, std::time::Instant::now());
        // Ela leva um instante para nascer.
        while app.get_webview_window(ESCOLHA).is_none() { if comeco.elapsed() > Duration::from_secs(4) { PELO_MOUSE.store(false, Relaxed); return } thread::sleep(Duration::from_millis(40)) }
        while app.get_webview_window(ESCOLHA).is_some() {
            thread::sleep(Duration::from_millis(60));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            calar_o_do_windows(p);
            let (dentro, m) = (|r: RECT, m: i32| p.x >= r.left - m && p.x < r.right + m && p.y >= r.top - m && p.y < r.bottom + m, (14.0 * e) as i32);
            // Entre o botão e a escolha tem um vão, e passar por ele não pode fechar.
            let caminho = RECT { left: dela.left, top: dela.top.min(r.top), right: dela.right, bottom: dela.bottom.max(r.top) };
            let fica = dentro(dela, m) || dentro(caminho, 0) && fora < 6 || no_maximizar(p).is_some_and(|b| b.0 as isize == h);
            fora = if fica && dentro(dela, m) { 0 } else if fica { fora + 1 } else { fora + 3 };
            if no_maximizar(p).is_some_and(|b| b.0 as isize == h) { fora = 0 }
            if fora > 9 || !IsWindow(Some(HWND(h as _))).as_bool() { if let Some(j) = app.get_webview_window(ESCOLHA) { let _ = j.close(); } break }
        }
        PELO_MOUSE.store(false, Relaxed);
    });
}
fn tamanho(app: &AppHandle) -> (f64, f64) { let n = app.state::<Guardada>().ler().encaixe.divisoes.len(); (520.0, 118.0 + (n.div_ceil(3).max(1) as f64) * 112.0) }

// ---------- Win + Z ----------
static PARA: AtomicIsize = AtomicIsize::new(0);
pub fn abrir_escolha(app: &AppHandle) {
    if let Some(j) = app.get_webview_window(ESCOLHA) { let _ = j.close(); return }
    let h = unsafe { GetForegroundWindow() };
    PARA.store(if unsafe { serve(h) } { h.0 as isize } else { 0 }, Relaxed);
    let r = unsafe { a_vista(h) };
    let mut p = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
    if PARA.load(Relaxed) == 0 { unsafe { let _ = GetCursorPos(&mut p); } }
    let (t, (l, a)) = (beirada::da_vez(p), tamanho(app));
    let e = t.escala();
    let (x, y) = ((t.util.left + t.util.right) as f64 / 2.0 / e - l / 2.0, (t.util.top + t.util.bottom) as f64 / 2.0 / e - a / 2.0);
    vigia::adiar_foco(900);
    crate::abrir_painel(app, ESCOLHA, ESCOLHA, "Encaixe do Vitral", (l, a), move |j| j.skip_taskbar(true).always_on_top(true).position(x, y));
}
unsafe fn centro(h: isize) -> POINT { if h == 0 { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); return p } let r = a_vista(HWND(h as _)); POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 } }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Escolha { /** O título de quem vai ser movida. Vazio quando não tem janela na frente. */ janela: String, app: String, divisoes: Vec<(String, Vec<[f64; 4]>)>, /** A desta tela. */ atual: usize, proporcao: f64, guardada: usize }
#[tauri::command(async)]
pub fn encaixe_escolha(app: AppHandle) -> Escolha {
    let (h, c) = (PARA.load(Relaxed), app.state::<Guardada>().ler().encaixe);
    let t = da_tela(&app, unsafe { centro(h) });
    let quem = dock::abertas_com_app().into_iter().find(|(b, _)| b.h == h);
    Escolha { janela: quem.as_ref().map_or(String::new(), |q| q.0.titulo.clone()), app: quem.map_or(String::new(), |q| q.1.id), divisoes: c.divisoes.iter().map(|d| (d.nome.clone(), partes(&d.parte))).collect(), atual: t.as_ref().map_or(0, |t| t.qual), proporcao: t.map_or(1.6, |t| (t.tela.util.right - t.tela.util.left) as f64 / (t.tela.util.bottom - t.tela.util.top).max(1) as f64), guardada: lugares(|l| l.arrumacao.len()) }
}
/// Escolheu uma divisão: ela passa a ser a desta tela. Com `parte`, a janela vai para lá.
#[tauri::command(async)]
pub fn encaixe_usar(app: AppHandle, divisao: usize, parte: Option<usize>) -> Resposta<()> {
    let h = PARA.load(Relaxed);
    let p = unsafe { centro(h) };
    let telas = beirada::ler_telas();
    let n = telas.iter().position(|t| t.id == beirada::da_vez(p).id).unwrap_or(0);
    let mut v = app.state::<Guardada>().ler().encaixe.telas;
    if v.len() <= n { v.resize(n + 1, 0) }
    if v[n] != divisao { v[n] = divisao; let nova = app.state::<Guardada>().mudar(serde_json::json!({ "encaixe": { "telas": v } })).map_err(crate::texto)?; let _ = app.emit("config", nova); }
    let Some(parte) = parte else { return Ok(()) };
    if let Some(j) = app.get_webview_window(ESCOLHA) { let _ = j.close(); }
    if h == 0 { return Ok(()) }
    unsafe { if let Some(t) = da_tela(&app, p) { encaixar(&app, HWND(h as _), &t, parte); vigia::adiar_foco(900); dock::trazer(HWND(h as _)) } }
    Ok(())
}

// ---------- lembrar ----------
/// Onde cada app ficou, e a arrumação que a pessoa guardou.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Lugares { /** Pelo app: a tela, a divisão e a parte. */ apps: HashMap<String, (usize, usize, usize)>, arrumacao: Vec<Guardado> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Guardado { app: String, titulo: String, area: [i32; 4], maximizada: bool }
static LUGARES: OnceLock<Mutex<Lugares>> = OnceLock::new();
fn lugares<T: Default>(f: impl FnOnce(&mut Lugares) -> T) -> T { LUGARES.get().map(|l| f(&mut l.lock().unwrap())).unwrap_or_default() }
fn salvar(app: &AppHandle) { if let (Some(l), Ok(p)) = (LUGARES.get(), app.path().app_config_dir()) { let l = l.lock().unwrap().clone(); if let Err(e) = notas::gravar(&p.join("lugares.json"), &l) { eprintln!("encaixe: {e}") } } }
fn app_de(h: HWND) -> Option<String> { dock::abertas_com_app().into_iter().find(|(b, _)| b.h == h.0 as isize).map(|(_, a)| a.id) }
fn lembrar(app: &AppHandle, h: HWND, t: &NaTela, parte: usize) {
    let Some(id) = app_de(h) else { return };
    let n = beirada::ler_telas().iter().position(|x| x.id == t.tela.id).unwrap_or(0);
    lugares(|l| { l.apps.insert(id, (n, t.qual, parte)); });
    salvar(app);
}
static VISTAS: Mutex<Option<std::collections::HashSet<isize>>> = Mutex::new(None);
unsafe extern "system" fn nasceu(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, filho: i32, _: u32, _: u32) {
    if objeto != OBJID_WINDOW.0 || filho != 0 || !serve(h) || GetWindow(h, GW_OWNER).is_ok_and(|d| !d.is_invalid()) { return }
    let Some(app) = APP.get() else { return };
    { let mut v = VISTAS.lock().unwrap(); let v = v.get_or_insert_default(); if v.len() > 4000 { v.retain(|j| IsWindow(Some(HWND(*j as _))).as_bool()) } if !v.insert(h.0 as isize) { return } }
    if !app.state::<Guardada>().ler().encaixe.lembrar || lugares(|l| l.apps.is_empty()) { return }
    let j = h.0 as isize;
    thread::spawn(move || {
        // Quase todo app se põe no lugar dele logo depois de aparecer. A nossa vez é depois.
        thread::sleep(Duration::from_millis(250));
        levar_ao_lugar(HWND(j as _));
    });
}
fn levar_ao_lugar(h: HWND) {
    let Some(app) = APP.get() else { return };
    if unsafe { !IsWindow(Some(h)).as_bool() || IsZoomed(h).as_bool() || IsIconic(h).as_bool() } || vigia::coberta() { return }
    let Some((tela, divisao, parte)) = app_de(h).and_then(|id| lugares(|l| l.apps.get(&id).copied())) else { return };
    let (c, telas) = (app.state::<Guardada>().ler().encaixe, beirada::ler_telas());
    // Tela desligada, ou divisão apagada: deixa como veio.
    let (Some(t), Some(d)) = (telas.get(tela), c.divisoes.get(divisao)) else { return };
    let areas: Vec<RECT> = partes(&d.parte).into_iter().map(|a| em_pixels(a, t.util, (c.vao as f64 * t.escala()).round() as i32)).collect();
    let Some(r) = areas.get(parte).copied() else { return };
    // Outra janela do mesmo app já está lá: a segunda abre onde o app quiser.
    let eu = app_de(h);
    if dock::abertas_com_app().iter().any(|(b, a)| b.h != h.0 as isize && !b.minimizada && Some(&a.id) == eu.as_ref() && unsafe { a_vista(HWND(b.h as _)) } == r) { return }
    unsafe { let antes = a_vista(h); if por(h, r) { ENCAIXADAS.lock().unwrap().get_or_insert_default().insert(h.0 as isize, (r, antes.right - antes.left, antes.bottom - antes.top)); } }
}
/// Guarda onde está cada janela, da frente para trás.
#[tauri::command(async)]
pub fn encaixe_guardar(app: AppHandle) -> usize {
    let v: Vec<Guardado> = dock::abertas_com_app().into_iter().filter(|(b, _)| !b.minimizada && unsafe { serve(HWND(b.h as _)) }).map(|(b, a)| { let h = HWND(b.h as _); let (r, z) = unsafe { (a_vista(h), IsZoomed(h).as_bool()) }; Guardado { app: a.id, titulo: b.titulo, area: [r.left, r.top, r.right, r.bottom], maximizada: z } }).collect();
    let n = v.len();
    lugares(|l| l.arrumacao = v);
    salvar(&app);
    n
}
/// Quem estava guardado com quem está aberto: primeiro pelo app e pelo título, depois só pelo app.
fn casar(guardados: &[Guardado], abertas: &[(isize, String, String)]) -> Vec<(isize, usize)> {
    let (mut v, mut usadas, mut feitos) = (vec![], std::collections::HashSet::new(), std::collections::HashSet::new());
    for com_titulo in [true, false] { for (i, g) in guardados.iter().enumerate() {
        if feitos.contains(&i) { continue }
        if let Some((h, ..)) = abertas.iter().find(|(h, a, t)| !usadas.contains(h) && *a == g.app && (!com_titulo || *t == g.titulo)) { usadas.insert(*h); feitos.insert(i); v.push((*h, i)) }
    } }
    v
}
#[tauri::command(async)]
pub fn encaixe_voltar(app: AppHandle) -> usize {
    if let Some(j) = app.get_webview_window(ESCOLHA) { let _ = j.close(); }
    let g = lugares(|l| l.arrumacao.clone());
    let abertas: Vec<(isize, String, String)> = dock::abertas_com_app().into_iter().filter(|(b, _)| unsafe { serve(HWND(b.h as _)) }).map(|(b, a)| (b.h, a.id, b.titulo)).collect();
    let mut pares = casar(&g, &abertas);
    // De trás para a frente, para a que estava na frente terminar na frente.
    pares.sort_by_key(|(_, i)| std::cmp::Reverse(*i));
    for (h, i) in &pares { unsafe {
        let (h, x) = (HWND(*h as _), &g[*i]);
        let r = RECT { left: x.area[0], top: x.area[1], right: x.area[2], bottom: x.area[3] };
        if !x.maximizada { por(h, r); }
        else if !IsZoomed(h).as_bool() || a_vista(h) != r {
            // Vai para a tela certa com o tamanho que ela já tinha, para ele continuar lá quando a pessoa restaurar.
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let v = a_vista(h);
            let (l, a) = ((v.right - v.left).min(r.right - r.left), (v.bottom - v.top).min(r.bottom - r.top));
            let (e, c) = ((r.left + r.right - l) / 2, (r.top + r.bottom - a) / 2);
            por(h, RECT { left: e, top: c, right: e + l, bottom: c + a });
            let _ = ShowWindowAsync(h, SW_MAXIMIZE);
        }
        let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    } }
    pares.len()
}
#[cfg(test)]
mod testes {
    use super::*;
    fn r(l: i32, t: i32, d: i32, b: i32) -> RECT { RECT { left: l, top: t, right: d, bottom: b } }
    #[test] fn so_o_menu_some() {
        let r = |l, t, x, b| RECT { left: l, top: t, right: x, bottom: b };
        let p = POINT { x: 2064, y: 515 };
        assert!(parece_o_menu(r(1900, 530, 2244, 774), p) && parece_o_menu(r(0, 0, 0, 0), p));
        assert!(!parece_o_menu(r(0, 0, 2560, 1440), p) && !parece_o_menu(r(100, 100, 444, 344), p));
    }
    #[test] fn divide_sem_sobra_nem_risco() {
        let u = r(2560, 0, 4480, 1040); for d in padrao() { let v = partes(&d.parte); assert!((v.iter().map(|x| x[2] * x[3]).sum::<f64>() - 1.0).abs() < 1e-9, "{}", d.nome); let p: Vec<RECT> = v.iter().map(|a| em_pixels(*a, u, 0)).collect(); assert_eq!(p.iter().map(|x| (x.right - x.left) as i64 * (x.bottom - x.top) as i64).sum::<i64>(), 1920 * 1040, "{}", d.nome); }
        let v: Vec<RECT> = partes(&padrao()[0].parte).into_iter().map(|a| em_pixels(a, u, 10)).collect(); assert_eq!(v, [r(2570, 10, 3515, 1030), r(3525, 10, 4470, 1030)]);
        assert_eq!(partes(&padrao()[2].parte).len(), 3); assert_eq!(partes(&Parte { corte: "v".into(), em: 0.5, partes: vec![] }), [[0.0, 0.0, 1.0, 1.0]], "corte sem as duas partes não vale"); assert_eq!(partes(&corte("v", 9.0, inteira(), inteira()))[0][2], 0.9);
    }
    #[test] fn a_de_baixo_do_mouse() { let v = [r(0, 0, 100, 100), r(110, 0, 200, 100)]; let e = |x, y| embaixo(&v, POINT { x, y }); assert_eq!((e(50, 50), e(103, 50), e(108, 50), e(500, -20), embaixo(&[], POINT::default())), (Some(0), Some(0), Some(1), Some(1), None)); }
    #[test] fn casa_pelo_titulo_antes() {
        let g = |a: &str, t: &str| Guardado { app: a.into(), titulo: t.into(), area: [0; 4], maximizada: false }; let ab = |h, a: &str, t: &str| (h, a.to_string(), t.to_string());
        assert_eq!(casar(&[g("chrome", "A"), g("chrome", "B"), g("code", "x"), g("sumiu", "")], &[ab(1, "chrome", "B"), ab(2, "chrome", "Z"), ab(3, "code", "outro"), ab(4, "novo", "")]), [(1, 1), (2, 0), (3, 2)]);
    }
}
