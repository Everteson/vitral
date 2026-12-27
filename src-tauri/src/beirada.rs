//! Janelas presas na beirada da tela principal: a barra de cima e o dock.
//! Aqui se cria, mostra, corrige o lugar e reserva o espaço delas. O que cada uma tem dentro fica em `topo.rs` e `dock.rs`.
use std::sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*}};
use crate::{bandeja, config::{Config, Guardada}, vigia};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lado { Topo, Dock }
use Lado::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beira { Cima, Baixo, Esquerda, Direita }

/// Altura da janela da barra de cima, em pixels lógicos: vão de 8, grupo de 36 e vão de 8. Igual à conta de `src/topo/Topo.vue`.
pub const TOPO: f64 = 52.0;
/// Espessura da janela do dock. Sobra lugar para a dica e o menu, que abrem do lado de dentro dele. Igual à conta de `src/dock/Dock.vue`.
const DOCK: f64 = 420.0;

impl Lado {
    pub const TODOS: [Lado; 2] = [Topo, Dock];
    fn nome(self) -> &'static str { match self { Topo => "topo", Dock => "dock" } }
    pub fn de(nome: &str) -> Option<Lado> { Self::TODOS.into_iter().find(|l| l.nome() == nome) }
    /// Quanto as janelas maximizadas cedem quando ela é fixa.
    fn reserva(self) -> f64 { match self { Topo => 48.0, Dock => 64.0 } }
    /// Está ligada? É fixa?
    fn opcoes(self, c: &Config) -> (bool, bool) { match self { Topo => (c.topo.ligada, c.topo.fixa), Dock => (c.dock.ligado || c.bandeja.ligada, c.dock.ligado && c.dock.modo == "fixo" && c.dock.reservar) } }
}

/// Com o dock desligado sobra a bandeja, que fica embaixo.
pub fn beira(l: Lado, c: &Config) -> Beira {
    match (l, c.dock.lado.as_str()) { (Topo, _) => Beira::Cima, (Dock, "esquerda") if c.dock.ligado => Beira::Esquerda, (Dock, "direita") if c.dock.ligado => Beira::Direita, _ => Beira::Baixo }
}

static JANELAS: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];
pub fn janela(l: Lado) -> Option<HWND> { Some(JANELAS[l as usize].load(Relaxed)).filter(|h| *h != 0).map(|h| HWND(h as _)) }
pub fn janelas() -> impl Iterator<Item = HWND> { Lado::TODOS.into_iter().filter_map(janela) }
pub fn fechou(l: Lado) { JANELAS[l as usize].store(0, Relaxed) }

/// Cria ou fecha as duas de acordo com as configurações. Pode ser chamada à vontade.
pub fn acertar(app: &AppHandle) {
    let c = app.state::<Guardada>().ler();
    for l in Lado::TODOS {
        match (l.opcoes(&c).0, app.get_webview_window(l.nome())) {
            (true, None) => {
                let Ok(Some(m)) = app.primary_monitor() else { continue };
                let largura = m.size().width as f64 / m.scale_factor();
                let (titulo, tamanho) = match l { Topo => ("Barra do Vitral", (largura, TOPO)), Dock => ("Dock do Vitral", (largura, DOCK)) };
                crate::abrir_painel(app, l.nome(), l.nome(), titulo, tamanho, |j| j.position(0.0, 0.0).always_on_top(true).skip_taskbar(true).focused(false));
            }
            (false, Some(j)) => { reservar(l, None); fechou(l); let _ = j.close(); }
            _ => {}
        }
    }
    conferir(app);
}

/// A tela já desenhou. Aparece sem tirar o foco de ninguém; em tela cheia, o vigia mostra depois.
pub fn mostrar(l: Lado, j: &WebviewWindow) -> tauri::Result<()> {
    let h = j.hwnd()?;
    JANELAS[l as usize].store(h.0 as isize, Relaxed);
    conferir(j.app_handle());
    if !vigia::coberta() { unsafe { let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE); } }
    Ok(())
}

/// De tempo em tempo: acompanha a resolução da tela e a barra do Windows, e refaz a reserva se o Explorer reiniciou.
pub fn conferir(app: &AppHandle) {
    let c = app.state::<Guardada>().ler();
    for l in Lado::TODOS {
        let b = beira(l, &c);
        reservar(l, (l.opcoes(&c) == (true, true)).then_some(b));
        // Barra que oculta sozinha não conta no espaço livre, mas sobe na frente do dock.
        if let Some(h) = janela(l) { unsafe { colocar(l, h, b, c.windows.barra_tarefas == "ocultar") } }
    }
}

pub unsafe fn tela(h: HWND) -> MONITORINFO {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut i);
    i
}

unsafe fn colocar(l: Lado, h: HWND, beira: Beira, oculta: bool) {
    let (m, mut r) = (tela(h), RECT::default());
    if GetWindowRect(h, &mut r).is_err() { return }
    let t = m.rcMonitor;
    // Fixo, ele fica dentro do espaço que reservou. Senão, encosta na barra do Windows.
    let nosso = RESERVADO[l as usize].lock().unwrap().map(|a| a.area);
    let grosso = (DOCK * GetDpiForWindow(h) as f64 / 96.0).round() as i32;
    let mut b = RECT::default();
    let fim = nosso.filter(|_| beira == Beira::Baixo).unwrap_or(m.rcWork).bottom;
    let fim = match bandeja::barra_real() { Some(w) if oculta && GetWindowRect(w, &mut b).is_ok() => fim.min(t.bottom - (b.bottom - b.top)), _ => fim };
    let livre = nosso.unwrap_or(m.rcWork);
    let certo = match beira {
        Beira::Cima => RECT { bottom: t.top + r.bottom - r.top, ..t },
        Beira::Baixo => RECT { top: fim - grosso, bottom: fim, ..t },
        Beira::Esquerda => RECT { left: livre.left, right: livre.left + grosso, top: t.top, bottom: fim },
        Beira::Direita => RECT { left: livre.right - grosso, right: livre.right, top: t.top, bottom: fim },
    };
    if r != certo { let _ = SetWindowPos(h, None, certo.left, certo.top, certo.right - certo.left, certo.bottom - certo.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
}

/// Quem reservou, em qual Explorer, em que beirada, em que tela e o que o Windows deu. Se um dos quatro primeiros mudar, a reserva é refeita.
#[derive(Clone, Copy)]
struct Reservado { dono: isize, explorer: isize, beira: Beira, tela: RECT, area: RECT }
static RESERVADO: [Mutex<Option<Reservado>>; 2] = [Mutex::new(None), Mutex::new(None)];

/// Pede ao Windows para as janelas maximizadas não cobrirem esta beirada, do mesmo jeito que a barra de tarefas faz.
pub fn reservar(l: Lado, quer: Option<Beira>) {
    let mut atual = RESERVADO[l as usize].lock().unwrap();
    unsafe {
        let explorer = bandeja::barra_real().map_or(0, |h| h.0 as isize);
        let novo = quer.and_then(|b| janela(l).map(|h| (h, b, tela(h).rcMonitor)));
        // Explorer reiniciando: espera ele voltar.
        if explorer == 0 || atual.map(|a| (a.dono, a.explorer, a.beira, a.tela)) == novo.map(|(h, b, t)| (h.0 as isize, explorer, b, t)) { return }
        let dados = |h: HWND, b: Beira, rc: RECT| APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: WM_APP + 77, rc, lParam: LPARAM(0),
            uEdge: match b { Beira::Cima => ABE_TOP, Beira::Baixo => ABE_BOTTOM, Beira::Esquerda => ABE_LEFT, Beira::Direita => ABE_RIGHT },
        };
        bandeja::direto(|| {
            if let Some(a) = atual.take() { SHAppBarMessage(ABM_REMOVE, &mut dados(HWND(a.dono as _), a.beira, a.area)); }
            if let Some((h, b, t)) = novo {
                let grosso = (l.reserva() * GetDpiForWindow(h) as f64 / 96.0).round() as i32;
                let mut d = dados(h, b, t);
                SHAppBarMessage(ABM_NEW, &mut d);
                // Ali já pode morar a barra do Windows; a resposta diz onde termina o que sobrou.
                SHAppBarMessage(ABM_QUERYPOS, &mut d);
                match b {
                    Beira::Cima => d.rc.bottom = d.rc.top + grosso,
                    Beira::Baixo => d.rc.top = d.rc.bottom - grosso,
                    Beira::Esquerda => d.rc.right = d.rc.left + grosso,
                    Beira::Direita => d.rc.left = d.rc.right - grosso,
                }
                SHAppBarMessage(ABM_SETPOS, &mut d);
                *atual = Some(Reservado { dono: h.0 as isize, explorer, beira: b, tela: t, area: d.rc });
            }
        });
    }
}
/// O Vitral vai fechar: devolve tudo.
pub fn devolver() { for l in Lado::TODOS { reservar(l, None) } }
