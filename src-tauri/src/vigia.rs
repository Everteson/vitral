//! Olha o mouse e a tela cheia, para a ilha saber quando aparecer.
//! Lê a posição do cursor em vez de instalar um gancho de mouse, que antitrapaça de jogo estranha.
use std::{sync::{atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::{Foundation::*, Graphics::{Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}, Gdi::*}, System::SystemInformation::GetTickCount64, UI::{Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN}, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON}, WindowsAndMessaging::*}};
use crate::{beirada::{self, Lado}, config::Guardada, onda, vidro::Vidro};

static COBERTA: AtomicBool = AtomicBool::new(false);
/// Tem jogo ou vídeo em tela cheia na tela principal?
pub fn coberta() -> bool { COBERTA.load(Relaxed) }

/// Em cada tela, quem está em tela cheia nela. Clicar na outra tela não tira o jogo dali: o dock de lá continua escondido.
static CHEIAS: Mutex<Vec<(isize, isize)>> = Mutex::new(vec![]);
/// O dock desta tela tem que sumir?
pub fn tapada(l: Lado) -> bool { if l == Lado::Topo { return coberta() } beirada::tela(l).is_some_and(|t| CHEIAS.lock().unwrap().iter().any(|c| c.0 == t.id)) }
/// A tela em que esta janela está tem alguém em tela cheia?
pub fn tomada(h: HWND) -> bool { let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }.0 as isize; CHEIAS.lock().unwrap().iter().any(|c| c.0 == m) }
/// O mesmo, pelo lugar de uma janela que pode já estar na barra.
pub fn tomado(r: &RECT) -> bool { let m = unsafe { MonitorFromRect(r, MONITOR_DEFAULTTONEAREST) }.0 as isize; CHEIAS.lock().unwrap().iter().any(|c| c.0 == m) }
/// Alguma tela tem jogo ou vídeo em tela cheia?
pub fn alguma_cheia() -> bool { !CHEIAS.lock().unwrap().is_empty() }
/// Em tela cheia, a pessoa pediu para o mouse na beirada ainda chamar o dock e a ilha?
pub fn chama_na_cheia(app: &AppHandle) -> bool { app.state::<Guardada>().ler().windows.tela_cheia == "mouse" }
/// Jogo que esconde o mouse está usando ele para mirar, e no que é dono da placa de vídeo nada nosso apareceria.
pub fn pode_chamar() -> bool {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        GetCursorInfo(&mut c).is_ok() && c.flags.0 & CURSOR_SHOWING.0 != 0 && SHQueryUserNotificationState().is_ok_and(|s| s != QUNS_RUNNING_D3D_FULL_SCREEN)
    }
}
/// Mostra por cima de tudo sem tomar o foco: o app em tela cheia continua sendo o da vez.
pub fn trazer_por_cima(h: HWND) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS); } }
/// Dock, ilha e painéis, que não têm moldura. O foco neles não quer dizer que a pessoa saiu do app em tela cheia.
unsafe fn nossa_solta(f: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(f, Some(&mut pid));
    // O Palco toma a tela toda, como um jogo: dock e ilha somem com ele.
    pid == std::process::id() && !crate::palco::e_janela(f) && !WINDOW_STYLE(GetWindowLongPtrW(f, GWL_STYLE) as u32).contains(WS_THICKFRAME)
}
unsafe fn ver_cheias(ilha: HWND) {
    let f = GetForegroundWindow();
    let mut v = CHEIAS.lock().unwrap();
    let m = MonitorFromWindow(f, MONITOR_DEFAULTTONULL);
    // Clique no nosso dock, no Iniciar ou na área de trabalho não diz nada sobre quem está na frente.
    if !f.is_invalid() && !m.is_invalid() && f != ilha && !nossa_solta(f) && !sem_opiniao(f) {
        v.retain(|c| c.0 != m.0 as isize);
        if ocupa(f, m) { v.push((m.0 as isize, f.0 as isize)) }
    }
    v.retain(|(m, h)| a_vista(HWND(*h as _)) && MonitorFromWindow(HWND(*h as _), MONITOR_DEFAULTTONULL).0 as isize == *m && ocupa(HWND(*h as _), HMONITOR(*m as _)));
}

const FOLGA: i32 = 14;
const PASSO: Duration = Duration::from_millis(80);
/// Olhadas seguidas com o mouse na beirada para a ilha aparecer. No canto de uma janela maximizada, onde fica o X dela, o dobro.
const PARADO: u32 = 3;
/// A ilha espera 0,7 s e leva meio segundo para sair. Em tela cheia, só depois disso a janela dela se esconde.
const SAINDO: Duration = Duration::from_millis(1400);

pub fn iniciar(app: AppHandle, ilha: isize) {
    thread::spawn(move || {
        let (mut coberta, mut perto, mut seguidas, mut volta) = (false, false, 0u32, 0u32);
        let mut focos = [HWND::default(); 2];
        let mut saiu: Option<Instant> = None;
        let mut tapadas = Lado::DOCKS.map(|l| (l, false));
        loop {
            thread::sleep(PASSO);
            // A tela congelada da captura cobre tudo, mas não é um jogo: ninguém se esconde por causa dela.
            if crate::captura::aberta() { continue }
            let h = HWND(ilha as _);
            if volta % 12 == 0 {
                let cheia = unsafe { tela_cheia(h, coberta) };
                if cheia != coberta {
                    coberta = cheia;
                    COBERTA.store(cheia, Relaxed);
                    saiu = None;
                    if cheia {
                        onda::ligar("ilha", false);
                        if perto { (perto, seguidas) = (false, 0); let _ = app.emit("perto", false); }
                    }
                    // Voltar com SHOWNOACTIVATE não rouba o foco de ninguém.
                    for j in std::iter::once(h).chain(beirada::janela(Lado::Topo)) { unsafe { let _ = ShowWindowAsync(j, if cheia { SW_HIDE } else { SW_SHOWNOACTIVATE }); } }
                }
                beirada::conferir(&app);
                unsafe { ver_cheias(h) };
                for (l, antes) in &mut tapadas {
                    let agora = tapada(*l);
                    if agora != *antes { *antes = agora; if let Some(j) = beirada::janela(*l) { unsafe { let _ = ShowWindowAsync(j, if agora { SW_HIDE } else { SW_SHOWNOACTIVATE }); } } }
                }
            }
            volta = volta.wrapping_add(1);
            unsafe { devolver_foco(h, &mut focos) };
            let v = app.state::<Vidro>();
            // A barra que aparece com a ilha fica enquanto o mouse anda por ela, ou com um painel dela aberto.
            let chama = !coberta || chama_na_cheia(&app);
            // Em tela cheia a janela está escondida: o lugar em que a ilha ficaria não conta, só a beirada.
            let meio = chama && unsafe { mouse_na_zona(h, if coberta && !perto { None } else { v.area("ilha") }) };
            let canto = if meio || perto || !chama { None } else { unsafe { mouse_no_canto(&app) } };
            let dentro = chama && (meio || canto.is_some() || perto && (coberta || !app.state::<Guardada>().ler().topo.fixa) && (unsafe { mouse_na_barra(v.area("topo")) } || crate::painel_de_cima(&app)));
            seguidas = if dentro { seguidas + 1 } else { 0 };
            // Para entrar, o mouse precisa parar ali um instante; só passar pelo topo não conta.
            let agora = if perto { dentro } else { seguidas >= canto.unwrap_or(PARADO) && (!coberta || pode_chamar()) };
            let as_duas = || std::iter::once(h).chain(beirada::janela(Lado::Topo));
            if agora != perto {
                perto = agora;
                if coberta { saiu = (!perto).then(Instant::now); if perto { as_duas().for_each(trazer_por_cima) } }
                let _ = app.emit("perto", perto);
            }
            if coberta && saiu.is_some_and(|t| t.elapsed() > SAINDO) { saiu = None; for j in as_duas() { unsafe { let _ = ShowWindowAsync(j, SW_HIDE); } } }
        }
    });
}

static ULTIMO: AtomicIsize = AtomicIsize::new(0);
/// A janela em que a pessoa estava antes de clicar em nós.
pub fn ultimo() -> isize { ULTIMO.load(Relaxed) }
/// A pessoa está respondendo um aviso na ilha: o teclado é dela até terminar.
pub static ESCREVENDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ADIADO: AtomicU64 = AtomicU64::new(0);
/// Por um instante o foco não volta sozinho: o clique foi justamente para trocar de janela.
pub fn adiar_foco(ms: u64) { ADIADO.store(unsafe { GetTickCount64() } + ms, Relaxed) }

/// O navegador embutido toma o foco quando clicam na ilha, na barra ou no dock, mesmo com a janela pedindo para não ativar.
/// Soltou o botão, o teclado volta para onde a pessoa estava. Guarda dois lugares porque o último pode ser um painel que fechou.
unsafe fn devolver_foco(ilha: HWND, focos: &mut [HWND; 2]) {
    let f = GetForegroundWindow();
    if f.is_invalid() || do_sistema(f) { return }
    if f != ilha && !beirada::janelas().any(|b| b == f) {
        if focos[0] != f {
            let mut pid = 0;
            GetWindowThreadProcessId(f, Some(&mut pid));
            if pid != std::process::id() || crate::acervo::e_janela(f) || crate::pulso::e_janela(f) {
                ANTES.store(f.0 as isize, Relaxed);
                let mut r = RECENTES.lock().unwrap();
                r.retain(|h| *h != f.0 as isize);
                r.insert(0, f.0 as isize);
                r.truncate(60);
            }
            *focos = [f, focos[0]]; ULTIMO.store(f.0 as isize, Relaxed)
        }
        return;
    }
    if f == ilha && ESCREVENDO.load(Relaxed) { return }
    if GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetTickCount64() < ADIADO.load(Relaxed) { return }
    if let Some(a) = focos.iter().find(|a| a_vista(**a)) { let _ = SetForegroundWindow(*a); }
}

/// Iniciar, busca e painéis do próprio Windows. Escondidos eles continuam "visíveis", e dar o foco a um deles o abre.
pub unsafe fn do_sistema(h: HWND) -> bool {
    let mut nome = [0u16; 64];
    let n = GetClassNameW(h, &mut nome) as usize;
    matches!(String::from_utf16_lossy(&nome[..n]).as_str(), "Windows.UI.Core.CoreWindow" | "ControlCenterWindow" | "XamlExplorerHostIslandWindow")
}
/// O nosso menu fechou: o teclado volta para a janela de antes dele.
pub fn voltar_foco() { let h = HWND(ANTES.load(Relaxed) as _); unsafe { if a_vista(h) { let _ = SetForegroundWindow(h); } } }
/// Dar o foco a uma janela de outra área de trabalho virtual levaria a pessoa para lá.
unsafe fn a_vista(h: HWND) -> bool {
    let mut coberta = 0u32;
    !h.is_invalid() && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && (DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut coberta as *mut _ as _, 4).is_err() || coberta == 0)
}
static ANTES: AtomicIsize = AtomicIsize::new(0);
static RECENTES: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Da usada agora para a usada há mais tempo.
pub fn recentes() -> Vec<isize> { RECENTES.lock().unwrap().clone() }

unsafe fn mouse_na_zona(h: HWND, area: Option<[i32; 4]>) -> bool {
    let (mut p, mut r) = (POINT::default(), RECT::default());
    if GetCursorPos(&mut p).is_err() || GetWindowRect(h, &mut r).is_err() { return false }
    let arrastando = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
    na_zona(p.x - r.left, p.y - r.top, r.right - r.left, area, arrastando)
}

/// Qualquer ponto da faixa do topo, de uma ponta à outra da tela.
unsafe fn mouse_na_barra(area: Option<[i32; 4]>) -> bool {
    let (mut p, mut r) = (POINT::default(), RECT::default());
    let (Some(h), Some([_, _, _, b])) = (beirada::janela(Lado::Topo), area) else { return false };
    if GetCursorPos(&mut p).is_err() || GetWindowRect(h, &mut r).is_err() { return false }
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y <= r.top + b.max(0) + FOLGA
}

/// Um dos cantos de cima, onde a barra tem os grupos. Devolve quantas olhadas seguidas são precisas.
unsafe fn mouse_no_canto(app: &AppHandle) -> Option<u32> {
    let h = beirada::janela(Lado::Topo)?;
    let (mut p, mut r) = (POINT::default(), RECT::default());
    GetCursorPos(&mut p).ok()?;
    GetWindowRect(h, &mut r).ok()?;
    if !no_canto(p.x - r.left, p.y - r.top, r.right - r.left, GetDpiForWindow(h) as i32) || GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 { return None }
    if app.state::<Guardada>().ler().topo.fixa { return None }
    Some(if IsZoomed(GetAncestor(WindowFromPoint(p), GA_ROOT)).as_bool() { PARADO * 2 } else { PARADO })
}
fn no_canto(x: i32, y: i32, largura: i32, dpi: i32) -> bool {
    let lado = 250 * dpi / 96;
    (0..=1).contains(&y) && ((0..lado).contains(&x) || (largura - lado..largura).contains(&x))
}

/// Coordenadas dentro da janela. Recolhida, vale só a beirada do topo, no meio da tela.
fn na_zona(x: i32, y: i32, largura: i32, area: Option<[i32; 4]>, arrastando: bool) -> bool {
    match area {
        Some([e, _, d, b]) if b > 0 => y >= 0 && y <= b + FOLGA && x >= e - FOLGA && x <= d + FOLGA,
        // Arrastar uma janela até o topo é o encaixe do Windows, não um pedido de música.
        _ => !arrastando && (0..=1).contains(&y) && (x - largura / 2).abs() <= largura / 3,
    }
}

/// Alguma janela ocupa o monitor inteiro da ilha (jogo, vídeo)?
unsafe fn tela_cheia(ilha: HWND, antes: bool) -> bool {
    let f = GetForegroundWindow();
    if f.is_invalid() || sem_opiniao(f) { return false }
    if f == ilha || nossa_solta(f) { return antes && tomada(ilha) }
    let m = MonitorFromWindow(ilha, MONITOR_DEFAULTTOPRIMARY);
    MonitorFromWindow(f, MONITOR_DEFAULTTONULL) == m && ocupa(f, m)
}
/// Área de trabalho e painéis do Windows ocupam a tela inteira sem ser tela cheia.
pub unsafe fn sem_opiniao(f: HWND) -> bool {
    let mut nome = [0u16; 64];
    let n = GetClassNameW(f, &mut nome) as usize;
    matches!(String::from_utf16_lossy(&nome[..n]).as_str(), "Progman" | "WorkerW" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow")
}
unsafe fn ocupa(f: HWND, m: HMONITOR) -> bool {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut r = RECT::default();
    if !GetMonitorInfoW(m, &mut info).as_bool() || GetWindowRect(f, &mut r).is_err() { return false }
    let t = info.rcMonitor;
    let estilo = WINDOW_STYLE(GetWindowLongPtrW(f, GWL_STYLE) as u32);
    r.left <= t.left && r.top <= t.top && r.right >= t.right && r.bottom >= t.bottom && !so_maximizada(IsZoomed(f).as_bool(), estilo)
}
/// Sem a barra do Windows, a janela maximizada também cobre o monitor inteiro. Ela continua com moldura; jogo e vídeo em tela cheia, não.
fn so_maximizada(maximizada: bool, estilo: WINDOW_STYLE) -> bool { maximizada && estilo.contains(WS_THICKFRAME) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn maximizada_nao_e_tela_cheia() {
        assert!(so_maximizada(true, WS_OVERLAPPEDWINDOW) && !so_maximizada(true, WS_POPUP) && !so_maximizada(false, WS_OVERLAPPEDWINDOW));
    }
    #[test]
    fn cantos_so_na_beirada_do_topo() {
        assert!(no_canto(0, 0, 2560, 96) && no_canto(2559, 1, 2560, 96) && no_canto(400, 0, 2560, 192));
        assert!(!no_canto(400, 0, 2560, 96) && !no_canto(0, 2, 2560, 96) && !no_canto(2560, 0, 2560, 96) && !no_canto(-1, 0, 2560, 96));
    }
    #[test]
    fn recolhida_so_responde_na_beirada_do_topo() {
        let fora = Some([100, -44, 380, -8]);
        assert!(na_zona(240, 0, 480, fora, false) && na_zona(240, 0, 480, None, false));
        assert!(!na_zona(240, 5, 480, fora, false), "abaixo da beirada");
        assert!(!na_zona(20, 0, 480, fora, false), "longe do meio");
        assert!(!na_zona(240, 0, 480, fora, true), "arrastando uma janela");
        assert!(!na_zona(240, -3, 480, fora, false), "no monitor de cima");
    }
    #[test]
    fn visivel_responde_no_cartao_e_no_vao_ate_o_topo() {
        let mini = Some([100, 8, 380, 44]);
        assert!(na_zona(240, 0, 480, mini, false) && na_zona(240, 50, 480, mini, true) && na_zona(90, 20, 480, mini, false));
        assert!(!na_zona(240, 70, 480, mini, false) && !na_zona(20, 20, 480, mini, false));
    }
}
