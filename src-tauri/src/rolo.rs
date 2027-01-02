//! O Alt + Tab em rolo: as janelas coladas lado a lado numa fita fechada, como um filme, que gira até a próxima.
//! As imagens são as vivas do Windows, as mesmas da borda curva (`lente.rs`), deitadas em 3D dentro de uma janela só nossa, que fica
//! por cima da tela do `alternador.rs` e deixa o clique passar para ela. Só trabalha enquanto algo anda.
use std::{collections::{HashMap, VecDeque}, f32::consts::PI, sync::{Mutex, OnceLock}, thread, time::Instant};
use serde::Deserialize;
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, System::{LibraryLoader::GetModuleHandleW, Threading::*, WinRT::{Composition::ICompositorDesktopInterop, *}}, UI::WindowsAndMessaging::*}, UI::{Color, Composition::{Desktop::DesktopWindowTarget, *}}};
use windows_numerics::{Matrix4x4, Vector2, Vector3};
use crate::lente::{self, Oficina, Viva};

/// Vem da tela, que é quem conhece o tema. As cores são vermelho, verde, azul e opacidade, de 0 a 255; as medidas, pixels do CSS.
#[derive(Deserialize, Clone, Debug)]
pub struct Cara { pub ligado: [u8; 4], pub verso: [u8; 4], pub raio: f32, /** O tema de pixels anda aos saltos. */ pub degraus: u32 }

// ---------- a forma ----------
/// A fita vista de cima e de frente. Tudo em pixels da tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forma { pub voltas: usize, pub larg: f32, pub alt: f32, raio: f32, meio: [f32; 2], olho: [f32; 2], longe: f32 }
type Ponto = [f32; 2];
impl Forma {
    /// Poucas janelas se repetem, para a fita ficar sempre fechada e todas aparecerem de frente.
    pub fn nova(n: usize, (l, a): (f32, f32)) -> Self {
        let n = n.max(1);
        let voltas = n * 10usize.div_ceil(n);
        let (tg, forma) = ((PI / voltas as f32).tan(), (l / a).clamp(1.2, 1.9));
        let larg = (2.0 * l * 0.43 * tg).min(a * 0.4 * forma).min(l * 0.34);
        Self { voltas, larg, alt: larg / forma, raio: larg / 2.0 / tg * 1.03, meio: [l * 0.5, a * 0.44], olho: [l * 0.5, a * 0.42], longe: l * 0.9 }
    }
    /// Quantos lugares o quadro `i` está longe da frente, para o lado mais perto.
    pub fn falta(&self, i: usize, pos: f32) -> f32 { let v = self.voltas as f32; (i as f32 - pos + v / 2.0).rem_euclid(v) - v / 2.0 }
    /// Do quadro, contado do canto dele, para a tela: três colunas (x, y, 1), já com a profundidade.
    fn conta(&self, d: f32) -> [[f32; 3]; 3] {
        let (perto, g) = ((1.0 - d.abs()).max(0.0), d * 2.0 * PI / self.voltas as f32);
        let (e, z, (sg, cg), (si, ci)) = (1.0 + 0.1 * perto, self.raio + self.larg * 0.16 * perto, g.sin_cos(), (-13f32).to_radians().sin_cos());
        // Um ponto do quadro, com o centro dele no zero: sai homogêneo, e por isso serve também para as direções.
        let leva = |x: f32, y: f32, um: f32| {
            let (x, y, z) = (x * e, y * e, z * um);
            let (x, z) = (x * cg + z * sg, z * cg - x * sg);
            let (y, z) = (y * ci - z * si, y * si + z * ci - self.raio * um);
            let w = um - z / self.longe;
            [x + (self.meio[0] - self.olho[0]) * um + self.olho[0] * w, y + (self.meio[1] - self.olho[1]) * um + self.olho[1] * w, w]
        };
        [leva(1.0, 0.0, 0.0), leva(0.0, 1.0, 0.0), leva(-self.larg / 2.0, -self.alt / 2.0, 1.0)]
    }
    fn matriz(&self, d: f32) -> Matrix4x4 {
        let [x, y, o] = self.conta(d);
        Matrix4x4 { M11: x[0], M12: x[1], M13: 0.0, M14: x[2], M21: y[0], M22: y[1], M23: 0.0, M24: y[2], M31: 0.0, M32: 0.0, M33: 1.0, M34: 0.0, M41: o[0], M42: o[1], M43: 0.0, M44: o[2] }
    }
    pub fn cantos(&self, d: f32) -> [Ponto; 4] {
        let [x, y, o] = self.conta(d);
        [(0.0, 0.0), (self.larg, 0.0), (self.larg, self.alt), (0.0, self.alt)].map(|(a, b)| { let p: [f32; 3] = std::array::from_fn(|i| x[i] * a + y[i] * b + o[i]); [p[0] / p[2], p[1] / p[2]] })
    }
    /// Mostra a frente, ou o verso?
    pub fn de_frente(&self, d: f32) -> bool { let c = self.cantos(d); (0..4).map(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); a[0] * b[1] - b[0] * a[1] }).sum::<f32>() > 0.0 }
    /// De trás para a frente: os de verso, do fundo para os lados, e depois os de frente, com o escolhido por último.
    pub fn ordem(&self, pos: f32, alvo: f32) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.voltas).collect();
        let peso = |i: usize| { let d = self.falta(i, pos); (self.de_frente(d), self.falta(i, alvo).abs() < 0.5, -(d.abs() * 1000.0) as i32) };
        v.sort_by_key(|i| peso(*i));
        v
    }
    /// Que quadro está neste ponto da tela.
    pub fn em(&self, pos: f32, [x, y]: Ponto) -> Option<usize> {
        self.ordem(pos, pos.round()).into_iter().rev().find(|i| {
            let c = self.cantos(self.falta(*i, pos));
            let lado = |i: usize| { let (a, b) = (c[i], c[(i + 1) % 4]); (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) };
            (0..4).all(|i| lado(i) >= 0.0) || (0..4).all(|i| lado(i) <= 0.0)
        })
    }
}

// ---------- quem manda ----------
enum Ordem { /** As janelas na ordem do Alt + Tab, com o app de cada uma, e em qual começa. */ Abrir { janelas: Vec<(isize, String)>, atual: usize, tela: RECT, escala: f32 }, Mostrar, Passo(i32), Fechar }
struct Fila { ordens: Mutex<VecDeque<Ordem>>, sino: isize }
static FILA: OnceLock<Option<Fila>> = OnceLock::new();
/// O lugar de cada um, para saber onde o clique caiu.
static VISTA: Mutex<Option<(Forma, f32, RECT)>> = Mutex::new(None);

fn mandar(o: Ordem) { if let Some(Some(f)) = FILA.get() { f.ordens.lock().unwrap().push_back(o); unsafe { let _ = SetEvent(HANDLE(f.sino as _)); } } }
/// Serve neste Windows? Da primeira vez prepara tudo, e pode demorar: chame fora da thread principal.
pub fn preparar() -> bool {
    FILA.get_or_init(|| {
        if !lente::serve() { return None }
        let sino = unsafe { CreateEventW(None, false, false, None) }.ok()?.0 as isize;
        let (diz, ouve) = std::sync::mpsc::channel();
        thread::spawn(move || unsafe {
            match Palco::novo() { Ok(mut p) => { let _ = diz.send(true); p.rodar(HANDLE(sino as _)) } Err(e) => { eprintln!("rolo: {e}"); let _ = diz.send(false); } }
        });
        ouve.recv().ok().filter(|s| *s).map(|_| Fila { ordens: Mutex::default(), sino })
    }).is_some()
}
pub fn pronto() -> bool { matches!(FILA.get(), Some(Some(_))) }
/// A última que a tela mandou. O líquido (`liquido.rs`) usa as mesmas cores.
static CARA: Mutex<Cara> = Mutex::new(Cara { ligado: [255, 255, 255, 255], verso: [143, 132, 216, 217], raio: 12.0, degraus: 0 });
pub fn cara_de_agora() -> Cara { CARA.lock().unwrap().clone() }
pub fn cara(c: Cara) { *CARA.lock().unwrap() = c }
pub fn abrir(janelas: Vec<(isize, String)>, atual: usize, tela: RECT, escala: f32) { mandar(Ordem::Abrir { janelas, atual, tela, escala }) }
pub fn mostrar() { mandar(Ordem::Mostrar) }
pub fn passo(n: i32) { if n != 0 { mandar(Ordem::Passo(n)) } }
pub fn fechar() { *VISTA.lock().unwrap() = None; mandar(Ordem::Fechar) }
/// Quantos passos até o quadro deste ponto da tela. Zero é o da frente.
pub fn tocar(p: Ponto) -> Option<i32> {
    let (f, alvo, t) = (*VISTA.lock().unwrap())?;
    f.em(alvo, [p[0] - t.left as f32, p[1] - t.top as f32]).map(|i| f.falta(i, alvo).round() as i32)
}
/// O caminho mais curto de uma janela até outra, andando em roda.
pub fn caminho(de: usize, ate: usize, n: usize) -> i32 { let (n, d) = (n.max(1) as i32, ate as i32 - de as i32); let d = d.rem_euclid(n); if d > n / 2 { d - n } else { d } }

// ---------- o desenho ----------
struct Quadro { todo: ContainerVisual, moldura: SpriteVisual, vira: ContainerVisual, sombra: SpriteVisual, tinta: SpriteVisual, /** O ícone do app, no verso. */ selo: SpriteVisual, _viva: Option<Viva> }
struct Palco { o: Oficina, h: HWND, _alvo: DesktopWindowTarget, raiz: ContainerVisual, cara: Cara, icones: HashMap<String, Option<CompositionSurfaceBrush>>, quadros: Vec<Quadro>, forma: Forma, escala: f32, tela: RECT, pos: f32, vel: f32, alvo: f32, luz: f32, quer: f32, fila: Vec<usize> }

const fn cor(c: [u8; 4]) -> Color { Color { A: c[3], R: c[0], G: c[1], B: c[2] } }
impl Palco {
    unsafe fn novo() -> Result<Self> {
        let fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        std::mem::forget(fila);
        unsafe extern "system" fn nada(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
        let (eu, classe) = (GetModuleHandleW(None)?, w!("VitralRolo"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(nada), hInstance: eu.into(), lpszClassName: classe, ..Default::default() });
        // Em camada e transparente: o clique vai para a tela que está embaixo.
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, classe, w!("Vitral rolo"), WS_POPUP, 0, 0, 1, 1, None, None, Some(eu.into()), None)?;
        nao_e_jogo(h);
        SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
        let o = Oficina::nova()?;
        let alvo = o.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, true)?;
        let raiz = o.comp.CreateContainerVisual()?;
        alvo.SetRoot(&raiz)?;
        raiz.SetOpacity(0.0)?;
        o.gravar();
        Ok(Self { o, h, _alvo: alvo, raiz, cara: cara_de_agora(), icones: HashMap::new(), quadros: vec![], forma: Forma::nova(1, (1920.0, 1080.0)), escala: 1.0, tela: RECT::default(), pos: 0.0, vel: 0.0, alvo: 0.0, luz: 0.0, quer: 0.0, fila: vec![] })
    }
    unsafe fn rodar(&mut self, sino: HANDLE) {
        let mut antes = Instant::now();
        loop {
            let anda = self.andando();
            if !anda { MsgWaitForMultipleObjects(Some(&[sino]), false, INFINITE, QS_ALLINPUT); antes = Instant::now() }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            loop {
                let Some(Some(f)) = FILA.get() else { break };
                let Some(o) = f.ordens.lock().unwrap().pop_front() else { break };
                if let Err(e) = self.fazer(o) { eprintln!("rolo: {e}") }
            }
            let dt = antes.elapsed().as_secs_f32().min(0.05);
            antes = Instant::now();
            // A tela que escurece o fundo aparece quase junto, por outra thread, e pode chegar depois e cobrir o rolo.
            if self.quer > 0.0 && self.luz < 1.0 { let _ = self.subir(); }
            if self.andando() { self.andar(dt); if let Err(e) = self.por() { eprintln!("rolo: {e}") } self.o.gravar(); let _ = DwmFlush(); }
            // Apagou: some na hora. Aberta e invisível, o Windows diria a todo app que há um jogo em tela cheia, e o Discord nem avisa.
            if anda && !self.andando() { self.parou() }
        }
    }
    fn andando(&self) -> bool { self.luz != self.quer || self.luz > 0.0 && (self.pos != self.alvo || self.vel != 0.0) }
    /// Uma mola firme, a mesma do desenho aprovado.
    fn andar(&mut self, dt: f32) {
        for _ in 0..4 { let t = dt / 4.0; self.vel += ((self.alvo - self.pos) * 150.0 - self.vel * 21.0) * t; self.pos += self.vel * t }
        if (self.alvo - self.pos).abs() < 0.0008 && self.vel.abs() < 0.01 { (self.pos, self.vel) = (self.alvo, 0.0) }
        let passo = dt / 0.13;
        self.luz = if self.quer > self.luz { (self.luz + passo).min(self.quer) } else { (self.luz - passo).max(self.quer) };
    }
    unsafe fn subir(&self) -> Result<()> { SetWindowPos(self.h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) }
    unsafe fn parou(&mut self) {
        if self.luz > 0.0 || self.quer > 0.0 { return }
        let _ = ShowWindow(self.h, SW_HIDE);
        // Solta as imagens: cada uma faz o Windows guardar o desenho daquela janela.
        if let Ok(c) = self.raiz.Children() { let _ = c.RemoveAll(); }
        self.quadros.clear();
        self.o.gravar();
    }
    unsafe fn fazer(&mut self, o: Ordem) -> Result<()> {
        match o {
            Ordem::Abrir { janelas, atual, tela, escala } => {
                self.raiz.Children()?.RemoveAll()?;
                self.quadros.clear(); self.fila.clear();
                self.cara = cara_de_agora();
                (self.tela, self.escala) = (tela, escala);
                let (l, a) = (tela.right - tela.left, tela.bottom - tela.top);
                self.forma = Forma::nova(janelas.len(), (l as f32, a as f32));
                (self.alvo, self.pos, self.vel, self.luz, self.quer) = (atual as f32, atual as f32, 0.0, 0.0, 0.0);
                for i in 0..self.forma.voltas { let (h, app) = &janelas[i % janelas.len()]; let q = self.quadro(HWND(*h as _), app)?; self.quadros.push(q) }
                SetWindowPos(self.h, None, tela.left, tela.top, l, a, SWP_NOACTIVATE | SWP_NOZORDER)?;
                self.anotar();
                self.por()?;
                self.o.gravar();
                Ok(())
            }
            Ordem::Mostrar => { self.quer = 1.0; self.subir() }
            Ordem::Passo(n) => { self.alvo += n as f32; self.anotar(); if self.quer > 0.0 { self.subir()? } Ok(()) }
            Ordem::Fechar => { self.quer = 0.0; if self.luz == 0.0 { self.parou() } Ok(()) }
        }
    }
    fn anotar(&self) { *VISTA.lock().unwrap() = Some((self.forma, self.alvo, self.tela)) }
    unsafe fn quadro(&mut self, h: HWND, app: &str) -> Result<Quadro> {
        if !self.icones.contains_key(app) { let p = crate::apps::icone_em_pontos(app).and_then(|(px, l)| self.o.desenho(&px, l).map_err(|e| eprintln!("rolo: {e}")).ok()); self.icones.insert(app.into(), p); }
        let (c, f, e) = (&self.o.comp, self.forma, self.escala);
        let tam = Vector2 { X: f.larg, Y: f.alt };
        let liso = |cor: Color| -> Result<SpriteVisual> { let s = c.CreateSpriteVisual()?; s.SetBrush(&c.CreateColorBrushWithColor(cor)?)?; Ok(s) };
        let canto = |v: &Visual, t: Vector2, r: f32| -> Result<()> { let g = c.CreateRoundedRectangleGeometry()?; g.SetSize(t)?; g.SetCornerRadius(Vector2 { X: r, Y: r })?; v.SetSize(t)?; v.SetClip(&c.CreateGeometricClipWithGeometry(&g)?) };
        let (todo, miolo, vira, r) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?, self.cara.raio * e);
        todo.SetSize(tam)?;
        let (moldura, fio) = (liso(cor(self.cara.ligado))?, 3.0 * e);
        canto(&moldura.cast()?, Vector2 { X: tam.X + fio * 2.0, Y: tam.Y + fio * 2.0 }, if r > 0.0 { r + fio } else { 0.0 })?;
        moldura.SetOffset(Vector3 { X: -fio, Y: -fio, Z: 0.0 })?;
        canto(&miolo.cast()?, tam, r)?;
        let (fundo, sombra, tinta) = (liso(Color { A: 255, R: 23, G: 22, B: 29 })?, liso(Color { A: 255, R: 10, G: 7, B: 18 })?, liso(cor([self.cara.verso[0], self.cara.verso[1], self.cara.verso[2], 255]))?);
        for s in [&fundo, &sombra, &tinta] { s.SetSize(tam)?; }
        vira.SetSize(tam)?;
        vira.SetCenterPoint(Vector3 { X: tam.X / 2.0, Y: 0.0, Z: 0.0 })?;
        // Cabe inteira, no meio. Uma janela estreita deixa o fundo aparecer dos lados.
        let viva = self.o.viva(self.h, h, |(l, a)| { let e = (f.larg / l).min(f.alt / a); let (l, a) = (l * e, a * e); [(f.larg - l) / 2.0, (f.alt - a) / 2.0, l, a] }).map_err(|e| eprintln!("rolo: {e}")).ok();
        if let Some(v) = &viva { vira.Children()?.InsertAtTop(&v.visual)?; }
        let m = miolo.Children()?;
        for v in [&fundo.cast::<Visual>()?, &vira.cast()?, &sombra.cast()?, &tinta.cast()?] { m.InsertAtTop(v)?; }
        let (selo, lado) = (c.CreateSpriteVisual()?, (f.alt * 0.34).min(64.0 * e));
        if let Some(Some(p)) = self.icones.get(app) { selo.SetBrush(p)?; }
        selo.SetSize(Vector2 { X: lado, Y: lado })?;
        selo.SetOffset(Vector3 { X: (tam.X - lado) / 2.0, Y: (tam.Y - lado) / 2.0, Z: 0.0 })?;
        selo.SetCenterPoint(Vector3 { X: lado / 2.0, Y: 0.0, Z: 0.0 })?;
        todo.Children()?.InsertAtTop(&moldura)?;
        todo.Children()?.InsertAtTop(&miolo)?;
        todo.Children()?.InsertAtTop(&selo)?;
        Ok(Quadro { todo, moldura, vira, sombra, tinta, selo, _viva: viva })
    }
    /// Põe cada quadro no lugar desta hora.
    fn por(&mut self) -> Result<()> {
        let d = self.cara.degraus as f32;
        let pos = if d > 0.0 { (self.pos * d).round() / d } else { self.pos };
        for (i, q) in self.quadros.iter().enumerate() {
            let falta = self.forma.falta(i, pos);
            let (frente, perto) = (self.forma.de_frente(falta), (1.0 - falta.abs()).max(0.0));
            q.todo.SetTransformMatrix(self.forma.matriz(falta))?;
            q.moldura.SetOpacity(if frente { 0.22 + 0.78 * perto } else { 0.3 })?;
            q.sombra.SetOpacity(if frente { 0.5 * (falta.abs() / 2.2).min(1.0) } else { 0.0 })?;
            q.tinta.SetOpacity(if frente { 0.0 } else { self.cara.verso[3] as f32 / 255.0 * 0.66 })?;
            q.selo.SetOpacity(if frente { 0.0 } else { 1.0 })?;
            // Por trás a imagem sairia espelhada, e não daria para ler.
            let lado = Vector3 { X: if frente { 1.0 } else { -1.0 }, Y: 1.0, Z: 1.0 };
            q.vira.SetScale(lado)?; q.selo.SetScale(lado)?;
        }
        let fila = self.forma.ordem(pos, self.alvo);
        if fila != self.fila { let c = self.raiz.Children()?; c.RemoveAll()?; for i in &fila { c.InsertAtTop(&self.quadros[*i].todo)?; } self.fila = fila }
        // Nasce um pouco menor e cresce até o lugar.
        let (t, [x, y]) = (1.0 - (1.0 - self.luz).powi(3), self.forma.meio);
        self.raiz.SetCenterPoint(Vector3 { X: x, Y: y, Z: 0.0 })?;
        let e = 0.95 + 0.05 * t;
        self.raiz.SetScale(Vector3 { X: e, Y: e, Z: 1.0 })?;
        self.raiz.SetOpacity(t)
    }
}

/// Uma janela nossa do tamanho da tela não é um jogo: sem isto, enquanto ela aparece o Windows segura os avisos dos outros apps.
pub unsafe fn nao_e_jogo(h: HWND) { let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _))); }

#[cfg(test)]
mod testes {
    use super::*;
    use std::time::Duration;
    const TELA: (f32, f32) = (2560.0, 1440.0);
    #[test] fn a_fita_fecha_com_qualquer_numero_de_janelas() {
        for (n, v) in [(1, 10), (2, 10), (3, 12), (7, 14), (10, 10), (11, 11), (23, 23)] { let f = Forma::nova(n, TELA); assert_eq!(f.voltas, v); assert!(f.voltas % n == 0 && f.larg > 100.0, "{n}: {f:?}") }
    }
    #[test] fn o_da_frente_fica_no_meio_e_dentro_da_tela() {
        for n in [1, 3, 7, 14, 30] {
            let f = Forma::nova(n, TELA);
            let c = f.cantos(0.0);
            assert!(((c[0][0] + c[1][0]) / 2.0 - 1280.0).abs() < 1.0 && f.de_frente(0.0) && !f.de_frente(f.voltas as f32 / 2.0), "{n}");
            for i in 0..f.voltas { for [x, y] in f.cantos(f.falta(i, 0.0)) { assert!(x > 0.0 && x < 2560.0 && y > 0.0 && y < 1300.0, "{n} janelas, quadro {i}: {x} {y}") } }
        }
    }
    #[test] fn a_matriz_leva_para_os_mesmos_cantos() {
        let f = Forma::nova(7, TELA);
        for d in [0.0, 1.5, -3.0, 6.0] { let (m, c) = (f.matriz(d), f.cantos(d)); let w = f.larg * m.M14 + m.M44; assert!(((f.larg * m.M11 + m.M41) / w - c[1][0]).abs() < 0.1 && ((f.larg * m.M12 + m.M42) / w - c[1][1]).abs() < 0.1) }
    }
    #[test] fn o_clique_acha_o_quadro() {
        let f = Forma::nova(7, TELA);
        let meio = |d: f32| { let c = f.cantos(d); [c.iter().map(|p| p[0]).sum::<f32>() / 4.0, c.iter().map(|p| p[1]).sum::<f32>() / 4.0] };
        assert_eq!((f.em(0.0, meio(0.0)), f.em(3.0, meio(0.0)), f.em(0.0, [5.0, 5.0])), (Some(0), Some(3), None));
        assert_eq!(f.falta(f.em(0.0, meio(2.0)).unwrap(), 0.0), 2.0);
        assert_eq!(f.falta(f.em(0.0, meio(7.0)).unwrap(), 0.0).abs(), 7.0, "os de trás também");
    }
    #[test] fn o_escolhido_por_cima_e_o_fundo_por_baixo() { let f = Forma::nova(7, TELA); let o = f.ordem(0.4, 1.0); assert_eq!(*o.last().unwrap(), 1); assert!(!f.de_frente(f.falta(o[0], 0.4))) }
    #[test] fn vai_pelo_lado_mais_curto() { assert_eq!((caminho(0, 1, 5), caminho(0, 4, 5), caminho(4, 0, 5), caminho(2, 2, 5), caminho(0, 1, 2), caminho(0, 0, 1)), (1, -1, 1, 0, 1, 0)) }
    /// Mostra o rolo de verdade por uns segundos, com as janelas abertas agora, e dá um passo.
    #[test] #[ignore] fn gira_de_verdade() {
        unsafe {
            let mut p = Palco::novo().unwrap();
            let v: Vec<(isize, String)> = crate::dock::abertas_com_app().into_iter().map(|(b, a)| (b.h as isize, a.id)).collect();
            let (l, a) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            println!("{} janelas em {l}x{a}", v.len());
            let t = Instant::now();
            p.fazer(Ordem::Abrir { janelas: v, atual: 1, tela: RECT { left: 0, top: 0, right: l, bottom: a }, escala: 1.0 }).unwrap();
            println!("montou em {:?}: {:?}", t.elapsed(), p.forma);
            p.fazer(Ordem::Mostrar).unwrap();
            let (c, mut antes, mut deu, mut conta, mut pior) = (Instant::now(), Instant::now(), false, 0, 0.0f32);
            while c.elapsed() < Duration::from_secs(6) {
                if !deu && c.elapsed() > Duration::from_millis(2500) { p.fazer(Ordem::Passo(1)).unwrap(); deu = true }
                let dt = antes.elapsed().as_secs_f32(); antes = Instant::now();
                if p.andando() { if deu { conta += 1; pior = pior.max(dt) } p.andar(dt.min(0.05)); p.por().unwrap(); p.o.gravar() }
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                let _ = DwmFlush();
            }
            println!("no passo: {conta} quadros, o mais demorado {:.1} ms", pior * 1000.0);
        }
    }
}
