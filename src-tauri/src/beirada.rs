//! Janelas presas na beirada das telas: a barra de cima, só na principal, e um dock em cada uma.
//! Aqui se cria, mostra, corrige o lugar e reserva o espaço delas. O que cada uma tem dentro fica em `topo.rs` e `dock.rs`.
use std::sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}, Shell::*, WindowsAndMessaging::*}};
use crate::{bandeja, config::{Config, Guardada}, vigia};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lado { Topo, Dock, /** O dock de cada tela que não é a principal. */ Outro(u8) }
use Lado::*;
const QUANTOS: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beira { Cima, Baixo, Esquerda, Direita }

/// Altura da janela da barra de cima, em pixels lógicos: vão de 8, grupo de 36 e vão de 8. Igual à conta de `src/topo/Topo.vue`.
pub const TOPO: f64 = 52.0;
/// Espessura da janela do dock. Sobra lugar para a dica e o menu, que abrem do lado de dentro dele. Igual à conta de `src/dock/Dock.vue`.
const DOCK: f64 = 540.0;

impl Lado {
    pub const TODOS: [Lado; QUANTOS] = [Topo, Dock, Outro(0), Outro(1), Outro(2)];
    pub const DOCKS: [Lado; QUANTOS - 1] = [Dock, Outro(0), Outro(1), Outro(2)];
    fn n(self) -> usize { match self { Topo => 0, Dock => 1, Outro(k) => 2 + k as usize } }
    /// A posição entre os docks.
    pub fn qual(self) -> usize { self.n().saturating_sub(1) }
    pub fn nome(self) -> &'static str { ["topo", "dock", "dock-2", "dock-3", "dock-4"][self.n()] }
    pub fn de(nome: &str) -> Option<Lado> { Self::TODOS.into_iter().find(|l| l.nome() == nome) }
    /// Quanto as janelas maximizadas cedem quando ela é fixa.
    fn reserva(self) -> f64 { match self { Topo => 48.0, _ => 64.0 } }
    /// Está ligada? É fixa?
    fn opcoes(self, c: &Config) -> (bool, bool) { match self { Topo => (c.topo.ligada, c.topo.fixa), _ => {
        // A bandeja mora só na principal: nas outras, sem dock não sobra nada.
        let ligado = if self == Dock { c.dock.ligado || c.bandeja.ligada } else { c.dock.ligado && c.dock.todas && tela(self).is_some() };
        (ligado, ligado && c.dock.ligado && c.dock.modo == "fixo" && c.dock.reservar)
    } } }
}

/// Com o dock desligado sobra a bandeja, que fica embaixo.
pub fn beira(l: Lado, c: &Config) -> Beira {
    match (l, c.dock.lado.as_str()) { (Topo, _) => Beira::Cima, (_, "esquerda") if c.dock.ligado => Beira::Esquerda, (_, "direita") if c.dock.ligado => Beira::Direita, _ => Beira::Baixo }
}

/// As telas ligadas: a principal e depois as outras, da esquerda para a direita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tela { pub id: isize, pub toda: RECT, pub util: RECT, pub dpi: u32 }
impl Tela { pub fn escala(&self) -> f64 { self.dpi as f64 / 96.0 } }
static TELAS: Mutex<Vec<Tela>> = Mutex::new(vec![]);
pub fn ler_telas() -> Vec<Tela> {
    unsafe extern "system" fn uma(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        if GetMonitorInfoW(m, &mut i).as_bool() { (*(l.0 as *mut Vec<(bool, Tela)>)).push((i.dwFlags & MONITORINFOF_PRIMARY != 0, Tela { id: m.0 as isize, toda: i.rcMonitor, util: i.rcWork, dpi: x })) }
        TRUE
    }
    let mut v: Vec<(bool, Tela)> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(uma), LPARAM(&mut v as *mut _ as isize)); }
    em_ordem(v)
}
fn em_ordem(mut v: Vec<(bool, Tela)>) -> Vec<Tela> { v.sort_by_key(|(p, t)| (!p, t.toda.left, t.toda.top)); v.into_iter().map(|x| x.1).collect() }
/// Lê as telas de novo. Ligaram ou tiraram uma?
fn reler_telas() -> bool { let v = ler_telas(); if v.is_empty() { return false } let mut t = TELAS.lock().unwrap(); let mudou = t.len() != v.len(); *t = v; mudou }
/// A tela em que ela mora.
pub fn tela(l: Lado) -> Option<Tela> { let t = TELAS.lock().unwrap(); t.get(match l { Topo | Dock => 0, Outro(k) => 1 + k as usize }).copied() }

/// A tela em que este ponto está, ou a principal.
pub fn da_vez(p: POINT) -> Tela { let t = ler_telas(); t.iter().find(|t| p.x >= t.toda.left && p.x < t.toda.right && p.y >= t.toda.top && p.y < t.toda.bottom).or(t.first()).copied().unwrap_or(Tela { id: 0, toda: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, util: RECT { left: 0, top: 0, right: 1920, bottom: 1040 }, dpi: 96 }) }
static JANELAS: [AtomicIsize; QUANTOS] = [const { AtomicIsize::new(0) }; QUANTOS];
pub fn janela(l: Lado) -> Option<HWND> { Some(JANELAS[l.n()].load(Relaxed)).filter(|h| *h != 0).map(|h| HWND(h as _)) }
pub fn janelas() -> impl Iterator<Item = HWND> { Lado::TODOS.into_iter().filter_map(janela) }
pub fn fechou(l: Lado) { JANELAS[l.n()].store(0, Relaxed) }

/// Cria ou fecha cada uma de acordo com as configurações e as telas. Pode ser chamada à vontade.
pub fn acertar(app: &AppHandle) {
    reler_telas();
    arrumar(app);
}
fn arrumar(app: &AppHandle) {
    let c = app.state::<Guardada>().ler();
    for l in Lado::TODOS {
        match (l.opcoes(&c).0, app.get_webview_window(l.nome())) {
            (true, None) => {
                let Some(m) = tela(l) else { continue };
                let (e, x, y) = (m.escala(), m.toda.left as f64, m.toda.top as f64);
                let largura = (m.toda.right - m.toda.left) as f64 / e;
                let (titulo, tamanho) = match l { Topo => ("Barra do Vitral", (largura, TOPO)), _ => ("Dock do Vitral", (largura, DOCK)) };
                crate::abrir_painel(app, l.nome(), l.nome(), titulo, tamanho, move |j| j.position(x / e, y / e).always_on_top(true).skip_taskbar(true).focused(false));
            }
            (false, Some(j)) => { reservar(l, None); fechou(l); let _ = j.close(); }
            _ => {}
        }
    }
    colocar_todas(app);
}

/// A tela já desenhou. Aparece sem tirar o foco de ninguém; em tela cheia, o vigia mostra depois.
pub fn mostrar(l: Lado, j: &WebviewWindow) -> tauri::Result<()> {
    let h = j.hwnd()?;
    JANELAS[l.n()].store(h.0 as isize, Relaxed);
    colocar_todas(j.app_handle());
    if !vigia::tapada(l) { unsafe { let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE); } }
    Ok(())
}

/// De tempo em tempo: acompanha as telas e a barra do Windows, e refaz a reserva se o Explorer reiniciou.
pub fn conferir(app: &AppHandle) { if reler_telas() { arrumar(app) } else { colocar_todas(app) } }
fn colocar_todas(app: &AppHandle) {
    let c = app.state::<Guardada>().ler();
    for l in Lado::TODOS {
        let b = beira(l, &c);
        reservar(l, (l.opcoes(&c) == (true, true)).then_some(b));
        // Barra que oculta sozinha não conta no espaço livre, mas sobe na frente do dock.
        if let Some(h) = janela(l) { unsafe { colocar(l, h, b, c.windows.barra_tarefas == "ocultar") } }
    }
}

unsafe fn colocar(l: Lado, h: HWND, beira: Beira, oculta: bool) {
    let (Some(m), mut r) = (tela(l), RECT::default()) else { return };
    if GetWindowRect(h, &mut r).is_err() { return }
    let t = m.toda;
    // Fixo, ele fica dentro do espaço que reservou. Senão, encosta na barra do Windows.
    let nosso = RESERVADO[l.n()].lock().unwrap().map(|a| a.area);
    let grosso = (DOCK * m.escala()).round() as i32;
    let mut b = RECT::default();
    let fim = nosso.filter(|_| beira == Beira::Baixo).unwrap_or(m.util).bottom;
    let fim = match bandeja::barra_real() { Some(w) if oculta && GetWindowRect(w, &mut b).is_ok() => fim.min(t.bottom - (b.bottom - b.top)), _ => fim };
    let livre = nosso.unwrap_or(m.util);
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
static RESERVADO: [Mutex<Option<Reservado>>; QUANTOS] = [const { Mutex::new(None) }; QUANTOS];

/// Pede ao Windows para as janelas maximizadas não cobrirem esta beirada, do mesmo jeito que a barra de tarefas faz.
pub fn reservar(l: Lado, quer: Option<Beira>) {
    let mut atual = RESERVADO[l.n()].lock().unwrap();
    unsafe {
        let explorer = bandeja::barra_real().map_or(0, |h| h.0 as isize);
        let novo = quer.and_then(|b| janela(l).zip(tela(l)).map(|(h, t)| (h, b, t.toda)));
        // Explorer reiniciando: espera ele voltar.
        if explorer == 0 || atual.map(|a| (a.dono, a.explorer, a.beira, a.tela)) == novo.map(|(h, b, t)| (h.0 as isize, explorer, b, t)) { return }
        let dados = |h: HWND, b: Beira, rc: RECT| APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: WM_APP + 77, rc, lParam: LPARAM(0),
            uEdge: match b { Beira::Cima => ABE_TOP, Beira::Baixo => ABE_BOTTOM, Beira::Esquerda => ABE_LEFT, Beira::Direita => ABE_RIGHT },
        };
        bandeja::direto(|| {
            if let Some(a) = atual.take() { SHAppBarMessage(ABM_REMOVE, &mut dados(HWND(a.dono as _), a.beira, a.area)); }
            if let Some((h, b, t)) = novo {
                let grosso = (l.reserva() * tela(l).map_or(1.0, |t| t.escala())).round() as i32;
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

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn a_principal_vem_primeiro() {
        let t = |id, left| Tela { id, toda: RECT { left, top: 0, right: left + 1920, bottom: 1080 }, util: RECT::default(), dpi: 96 };
        assert_eq!(em_ordem(vec![(false, t(3, 1920)), (true, t(1, 0)), (false, t(2, -1920))]).iter().map(|t| t.id).collect::<Vec<_>>(), [1, 2, 3]);
    }
    #[test] fn cada_uma_no_seu_lugar() { for (n, l) in Lado::TODOS.into_iter().enumerate() { assert_eq!((l.n(), Lado::de(l.nome())), (n, Some(l))) } assert_eq!(Lado::DOCKS.map(|l| l.qual()), [0, 1, 2, 3]); assert_eq!(Lado::de("dock-9"), None); }
}
