//! A borda curva do vidro: o que está atrás dobra perto da beirada, como numa lente.
//! O Windows monta as miniaturas do Alt + Tab com a imagem viva das janelas. Aqui um "olho" por tela captura essa imagem para uma
//! textura nossa, uma vez por quadro em que ela muda, e um shader (`lente.hlsl`) desenha só a faixa da borda de cada peça. O miolo é
//! o vidro de sempre. Captura-se um desenho nosso, não a tela: print e gravação continuam normais, e não há moldura amarela.
//!
//! Já foi feito só com peças do Windows, uma pilha de recortes por borda, e a tela caía de 165 para 27 quadros por segundo: ele remonta
//! a imagem a cada recorte, num núcleo só. O uso da placa não mostrava nada; quem mostra é o ritmo dos quadros (`ritmo`).
//!
//! As funções das miniaturas não têm documentação. Por isso a lente nasce desligada, e antes do primeiro uso em cada versão do
//! Windows uma segunda cópia do Vitral experimenta tudo: se cair, cai só ela, e o vidro continua como sempre foi.
use std::{ffi::c_void, mem::{size_of, transmute}, path::PathBuf, process::Command, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Arc, Condvar, Mutex}, thread::{self, sleep}, time::{Duration, Instant}};
use windows::{
    core::*,
    Foundation::TypedEventHandler,
    Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}},
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::{Fxc::D3DCompile, *}, Direct3D11::*, DirectComposition::IDCompositionDesktopDevice, Dwm::*, Dxgi::{Common::*, *}, Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST}},
        System::{LibraryLoader::*, Registry::*, WinRT::{Composition::ICompositorInterop, Direct3D11::*, *}},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    UI::Composition::*,
};
use windows_numerics::{Vector2, Vector3};

#[interface("22118adf-23f1-4801-bcfa-66cbf48cc51b")]
unsafe trait IFabrica: IUnknown {
    // As três do IInspectable.
    fn iids(&self) -> HRESULT; fn nome(&self) -> HRESULT; fn confianca(&self) -> HRESULT;
    fn criar(&self, placa: *mut c_void, aviso: *mut c_void, qual: *const GUID, sai: *mut *mut c_void) -> HRESULT;
}
type DeUma = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type DeTodas = unsafe extern "system" fn(HWND, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type Mudar = unsafe extern "system" fn(isize, *const HWND, u32, *const HWND, u32, *const RECT, *const SIZE, u32) -> HRESULT;
#[repr(C)]
struct Atributo { qual: u32, dado: *mut c_void, tam: usize }
type PorAtributo = unsafe extern "system" fn(HWND, *mut Atributo) -> BOOL;

/// A placa de vídeo caiu ou trocou: a textura morreu, e é preciso começar de novo.
static QUEBROU: AtomicBool = AtomicBool::new(false);
pub fn quebrou() -> bool { QUEBROU.swap(false, Relaxed) }
static QUADROS: AtomicU32 = AtomicU32::new(0);

/// O que uma imagem mostra. São separadas porque o papel de parede pode mudar a cada quadro, e remontar os programas junto
/// custava um terço dos quadros.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quem {
    /// A área de trabalho, com os ícones.
    Mesa,
    /// Todos os programas abertos: é o que está atrás da ilha, do dock e dos painéis, que ficam por cima de tudo.
    Programas,
    /// Só o que está embaixo desta janela, que é comum, e a pessoa arrasta.
    Atras(isize),
}
/// De qual tela, e o quê.
pub type Qual = (RECT, Quem);

pub struct Lente { pub comp: Compositor, disp: IDCompositionDesktopDevice, fantasma: HWND, de_uma: DeUma, de_todas: DeTodas, mudar: Mudar, placa: ID3D11Device, da_captura: IDirect3DDevice, olhos: Vec<Olho>, folhas: Vec<(Qual, ICompositionSurface)>, pintor: Arc<Pintor> }
// Só a thread principal usa; as outras apenas guardam.
unsafe impl Send for Lente {}

impl Lente {
    /// Na thread principal, que já tem a fila do Compositor.
    pub fn nova() -> Result<Self> {
        unsafe {
            let (dwm, user) = (LoadLibraryW(w!("dwmapi.dll"))?, LoadLibraryW(w!("user32.dll"))?);
            let achar = |m, n: PCSTR| GetProcAddress(m, n).ok_or_else(|| Error::from(ERROR_PROC_NOT_FOUND));
            let (de_uma, de_todas, mudar): (DeUma, DeTodas, Mudar) = (transmute(achar(dwm, PCSTR(147 as _))?), transmute(achar(dwm, PCSTR(163 as _))?), transmute(achar(dwm, PCSTR(164 as _))?));
            let por: PorAtributo = transmute(achar(user, s!("SetWindowCompositionAttribute"))?);
            let comp = compositor()?;
            let (mut placa, mut mao) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut placa), None, Some(&mut mao))?;
            let (placa, mao) = (placa.ok_or_else(Error::empty)?, mao.ok_or_else(Error::empty)?);
            // Cada olho entrega os quadros numa thread do Windows.
            let _ = placa.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let da_captura = CreateDirect3D11DeviceFromDXGIDevice(&placa.cast::<IDXGIDevice>()?)?.cast()?;
            // O Windows só entrega todas as janelas juntas para uma que não apareça em miniatura nenhuma: esta é vazia e invisível.
            let fantasma = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!("Vitral lente"), WS_POPUP, 0, 0, 0, 0, None, None, None, None)?;
            let mut sim = 1i32;
            DwmSetWindowAttribute(fantasma, DWMWA_CLOAK, &sim as *const _ as _, 4)?;
            por(fantasma, &mut Atributo { qual: 13, dado: &mut sim as *mut _ as _, tam: 4 }).ok()?;
            let _ = ShowWindow(fantasma, SW_SHOWNOACTIVATE);
            let pintor = Pintor::novo(&placa, mao)?;
            Ok(Self { disp: comp.cast()?, comp, fantasma, de_uma, de_todas, mudar, placa, da_captura, olhos: vec![], folhas: vec![], pintor })
        }
    }
    /// Este compositor não grava sozinho, como o comum.
    pub fn gravar(&self) { unsafe { if let Err(e) = self.disp.Commit() { eprintln!("lente: {e}") } } }

    pub fn fonte(&self, h: HWND, quem: Quem) -> Result<Fonte> {
        let onde = self.comp.CreatePropertySet()?;
        onde.InsertVector2(h!("p"), Vector2::default())?;
        let mut f = Fonte { h, onde, lugar: RECT::default(), qual: (RECT::default(), quem) };
        self.acompanhar(&mut f)?;
        Ok(f)
    }
    /// A janela andou? Diz se ela foi para outra tela, e aí os recortes precisam da imagem de lá.
    pub fn acompanhar(&self, f: &mut Fonte) -> Result<bool> {
        unsafe {
            let mut r = RECT::default();
            // O desenho começa no miolo da janela, que numa comum pode não ser o canto dela.
            GetClientRect(f.h, &mut r)?;
            let mut p = POINT::default();
            let _ = ClientToScreen(f.h, &mut p);
            (r.left, r.top, r.right, r.bottom) = (p.x, p.y, r.right + p.x, r.bottom + p.y);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(MonitorFromWindow(f.h, MONITOR_DEFAULTTONEAREST), &mut m).ok()?;
            if r == f.lugar && m.rcMonitor == f.qual.0 { return Ok(false) }
            if !f.propria() { f.onde.InsertVector2(h!("p"), Vector2 { X: (r.left - m.rcMonitor.left) as f32, Y: (r.top - m.rcMonitor.top) as f32 })?; }
            f.lugar = r;
            Ok(std::mem::replace(&mut f.qual.0, m.rcMonitor) != m.rcMonitor)
        }
    }
    fn olho(&mut self, qual: Qual) -> Result<&mut Olho> {
        if let Some(i) = self.olhos.iter().position(|o| o.qual == qual) { return Ok(&mut self.olhos[i]) }
        unsafe {
            let (l, a) = ((qual.0.right - qual.0.left) as u32, (qual.0.bottom - qual.0.top) as u32);
            let caixa = self.comp.CreateContainerVisual()?;
            caixa.SetSize(Vector2 { X: l as f32, Y: a as f32 })?;
            let janelas = if qual.1 != Quem::Mesa {
                let (mut v, mut t) = (std::ptr::null_mut(), 0isize);
                (self.de_todas)(self.fantasma, self.disp.as_raw(), &mut v, &mut t).ok()?;
                let v = Viva { visual: IUnknown::from_raw(v).cast()?, t };
                v.visual.SetSize(Vector2 { X: l as f32, Y: a as f32 })?;
                caixa.Children()?.InsertAtTop(&v.visual)?;
                Some(v)
            } else { None };
            self.olhos.push(Olho { qual, caixa, janelas, fundo: None, mesa: Default::default(), foras: None, vivo: None });
            Ok(self.olhos.last_mut().unwrap())
        }
    }
    /// Onde as bordas de uma tela são desenhadas: as dos widgets numa folha, as do que fica por cima de tudo em outra, e uma para cada janela comum.
    fn folha(&mut self, qual: Qual) -> Result<ICompositionSurface> {
        if let Some((_, f)) = self.folhas.iter().find(|f| f.0 == qual) { return Ok(f.clone()) }
        unsafe {
            let fabrica: IDXGIFactory2 = self.placa.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let troca = fabrica.CreateSwapChainForComposition(&self.placa, &DXGI_SWAP_CHAIN_DESC1 {
                Width: (qual.0.right - qual.0.left) as u32, Height: (qual.0.bottom - qual.0.top) as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
            }, None)?;
            let f = self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&troca)?;
            self.pintor.mexer(|e| e.folhas.push(Folha { qual, troca, pecas: vec![], suja: false, antes: None }));
            self.folhas.push((qual, f.clone()));
            Ok(f)
        }
    }
    /// Quem está à vista em cada folha. Mudou, desenha de novo.
    pub fn pintar(&self, pecas: Vec<(Qual, Borda)>) {
        self.pintor.mexer(|e| for f in &mut e.folhas {
            let novas: Vec<Borda> = pecas.iter().filter(|(q, _)| *q == f.qual).map(|(_, b)| *b).collect();
            if novas != f.pecas { f.pecas = novas; f.suja = true }
        });
    }
    /// `usam` são as imagens de que alguém à vista precisa agora, `existem` as de todas as janelas, e `foras` quem não pode aparecer
    /// nelas. Os outros olhos fecham, menos quando `descansar` é falso: aí eles esperam, porque quem saiu pode estar voltando.
    pub fn olhar(&mut self, usam: &[Qual], existem: &[Qual], foras: &[HWND], descansar: bool, refazer: bool) -> Result<()> {
        if descansar {
            self.olhos.retain(|o| existem.contains(&o.qual));
            self.folhas.retain(|f| existem.contains(&f.0));
            self.pintor.mexer(|e| { e.folhas.retain(|f| existem.contains(&f.qual)); e.vistas.retain(|(q, _)| existem.contains(q)); });
        }
        for q in usam { self.olho(*q)?; }
        let mut acordar = vec![];
        for i in 0..self.olhos.len() {
            if !usam.contains(&self.olhos[i].qual) { if descansar { self.olhos[i].fechar() } continue }
            let mut o = self.olhos.swap_remove(i);
            let r = self.montar(&mut o, foras, refazer);
            if o.vivo.is_none() { acordar.push(o.qual) }
            self.olhos.push(o);
            let n = self.olhos.len();
            self.olhos.swap(i, n - 1);
            r?;
        }
        self.gravar();
        OLHANDO.store(self.olhos.iter().any(|o| o.qual.1 != Quem::Mesa && (o.vivo.is_some() || acordar.contains(&o.qual))), Relaxed);
        for q in acordar { let (p, da) = (self.pintor.clone(), self.da_captura.clone()); self.olho(q)?.abrir(p, &da)? }
        Ok(())
    }
    /// O que o olho vê: a área de trabalho, que pode ter reaberto com o Explorer, e os programas.
    fn montar(&self, o: &mut Olho, foras: &[HWND], refazer: bool) -> Result<()> {
        unsafe {
            let (tela, mesa) = (o.qual.0, FindWindowW(w!("Progman"), None).unwrap_or_default());
            let mut m = RECT::default();
            if !mesa.is_invalid() { GetWindowRect(mesa, &mut m)?; }
            if let Some(j) = &o.janelas {
                let mut fora = foras.to_vec();
                if let Quem::Atras(h) = o.qual.1 { fora.extend(ate(HWND(h as _)).into_iter().filter(|h| !foras.contains(h))) }
                fora.push(self.fantasma);
                // É um retrato de quais janelas há e onde estão: com o olho fechado ou alguma delas mexendo, só pedindo de novo.
                if refazer || o.vivo.is_none() || o.foras.as_ref() != Some(&fora) {
                    (self.mudar)(j.t, std::ptr::null(), 0, fora.as_ptr(), fora.len() as u32, &tela, &SIZE { cx: tela.right - tela.left, cy: tela.bottom - tela.top }, 1).ok()?;
                    o.foras = Some(fora);
                }
            }
            if o.qual.1 != Quem::Mesa || (mesa, m) == o.mesa { return Ok(()) }
            // Mudar o recorte desta depois de pronta não tem efeito, então ela vem inteira e quem anda é a imagem.
            let inteira = RECT { left: 0, top: 0, right: m.right - m.left, bottom: m.bottom - m.top };
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: inteira, rcSource: inteira, opacity: 255, fVisible: true.into(), fSourceClientAreaOnly: false.into(),
            };
            if let Some(v) = o.fundo.take() { o.caixa.Children()?.Remove(&v.visual)?; }
            if !mesa.is_invalid() {
                let (mut v, mut t) = (std::ptr::null_mut(), 0isize);
                (self.de_uma)(self.fantasma, mesa, 2, &p, self.disp.as_raw(), &mut v, &mut t).ok()?;
                let v = Viva { visual: IUnknown::from_raw(v).cast()?, t };
                v.visual.SetSize(Vector2 { X: inteira.right as f32, Y: inteira.bottom as f32 })?;
                v.visual.SetOffset(Vector3 { X: (m.left - tela.left) as f32, Y: (m.top - tela.top) as f32, Z: 0.0 })?;
                o.caixa.Children()?.InsertAtBottom(&v.visual)?;
                o.fundo = Some(v);
            }
            o.mesa = (mesa, m);
            Ok(())
        }
    }

    /// A folha por cima de uma peça, recortada igual a ela. `guia` é a peça, e a folha segue o lugar dela mesmo no meio da animação.
    pub fn vestir(&mut self, f: &Fonte, guia: &SpriteVisual, forma: Option<&CompositionRoundedRectangleGeometry>) -> Result<SpriteVisual> {
        let folha = self.folha(f.qual)?;
        let c = &self.comp;
        let seguir = |de: &CompositionObject, qual: &HSTRING, conta: &HSTRING| -> Result<()> {
            let e = c.CreateExpressionAnimationWithExpression(conta)?;
            e.SetReferenceParameter(h!("v"), guia)?; e.SetReferenceParameter(h!("l"), &f.onde)?;
            de.StartAnimation(qual, &e)
        };
        let s = c.CreateSpriteVisual()?;
        let p = c.CreateSurfaceBrushWithSurface(&folha)?;
        p.SetStretch(CompositionStretch::None)?; p.SetHorizontalAlignmentRatio(0.0)?; p.SetVerticalAlignmentRatio(0.0)?;
        s.SetBrush(&p)?;
        let Some(forma) = forma else {
            // A janela inteira, com os cantos do Windows.
            s.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            return Ok(s);
        };
        seguir(&s.cast()?, h!("Size"), h!("v.Size"))?;
        seguir(&s.cast()?, h!("Offset"), h!("v.Offset"))?;
        // A folha é a tela toda: a peça mostra o pedaço que está no lugar dela.
        seguir(&p.cast()?, h!("Offset"), h!("Vector2(-v.Offset.X - l.p.X, -v.Offset.Y - l.p.Y)"))?;
        s.SetClip(&c.CreateGeometricClipWithGeometry(forma)?)?;
        Ok(s)
    }
}
impl Drop for Lente { fn drop(&mut self) { self.olhos.clear(); self.pintor.mexer(|e| e.fim = true); unsafe { let _ = DestroyWindow(self.fantasma); } } }

// ---------- o desenho ----------
/// Uma peça na tela: esquerda, topo, largura, altura e raio do canto, em pixels contados do canto da tela.
pub type Lugar = [f32; 5];
/// O caminho de uma peça, o mesmo que o Windows faz com ela.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Anda { pub de: Lugar, pub ate: Lugar, pub comeco: Instant, pub dura: Duration }
impl Anda {
    pub fn parada(l: Lugar) -> Self { Self { de: l, ate: l, comeco: Instant::now(), dura: Duration::ZERO } }
    pub fn chegou(&self, agora: Instant) -> bool { agora.saturating_duration_since(self.comeco) >= self.dura }
    pub fn em(&self, agora: Instant) -> Lugar {
        if self.chegou(agora) { return self.ate }
        let t = curva(agora.saturating_duration_since(self.comeco).as_secs_f32() / self.dura.as_secs_f32());
        std::array::from_fn(|i| self.de[i] + (self.ate[i] - self.de[i]) * t)
    }
}
/// A do CSS e a do Compositor: cubic-bezier(.32, .72, 0, 1).
pub fn curva(x: f32) -> f32 {
    let b = |a: f32, c: f32, t: f32| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * c * t * t * (1.0 - t) + t * t * t;
    let (mut de, mut ate) = (0.0f32, 1.0f32);
    for _ in 0..18 { let m = (de + ate) / 2.0; if b(0.32, 0.0, m) < x { de = m } else { ate = m } }
    b(0.72, 1.0, (de + ate) / 2.0)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Borda { pub anda: Anda, pub faixa: f32, /** Da folha para a tela. Só não é zero na folha própria de uma janela, que começa no canto dela. */ pub canto: (f32, f32) }

struct Vista { textura: ID3D11Texture2D, leitura: ID3D11ShaderResourceView }
/// `antes` é onde o último desenho pôs alguma coisa. Nada é porque ainda não houve um: o primeiro o Windows só aceita inteiro.
#[derive(Clone)]
struct Folha { qual: Qual, troca: IDXGISwapChain1, pecas: Vec<Borda>, suja: bool, antes: Option<Vec<RECT>> }
#[derive(Default)]
struct Estado { vistas: Vec<(Qual, Vista)>, folhas: Vec<Folha>, fim: bool }
struct Pintor { placa: ID3D11Device, mao: ID3D11DeviceContext, vs: ID3D11VertexShader, ps: ID3D11PixelShader, conta: ID3D11Buffer, liso: ID3D11SamplerState, estado: Mutex<Estado>, sino: Condvar }
// A placa está protegida para várias threads, e o resto só se mexe com a trava.
unsafe impl Send for Pintor {}
unsafe impl Sync for Pintor {}

fn compilar(entrada: PCSTR, modelo: PCSTR) -> Result<ID3DBlob> {
    let fonte = include_str!("lente.hlsl");
    let (mut pronto, mut erro) = (None, None);
    unsafe {
        D3DCompile(fonte.as_ptr() as _, fonte.len(), None, None, None, entrada, modelo, 0, 0, &mut pronto, Some(&mut erro)).inspect_err(|_| {
            if let Some(e) = &erro { eprintln!("lente: {}", String::from_utf8_lossy(std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize()))) }
        })?;
    }
    pronto.ok_or_else(Error::empty)
}

impl Pintor {
    fn novo(placa: &ID3D11Device, mao: ID3D11DeviceContext) -> Result<Arc<Self>> {
        unsafe {
            let (v, p) = (compilar(s!("vs"), s!("vs_5_0"))?, compilar(s!("ps"), s!("ps_5_0"))?);
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
            let (mut vs, mut ps, mut conta, mut liso) = (None, None, None, None);
            placa.CreateVertexShader(bytes(&v), None, Some(&mut vs))?;
            placa.CreatePixelShader(bytes(&p), None, Some(&mut ps))?;
            placa.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 48, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut conta))?;
            let c = D3D11_TEXTURE_ADDRESS_CLAMP;
            placa.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT, AddressU: c, AddressV: c, AddressW: c, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut liso))?;
            let eu = Arc::new(Self { placa: placa.clone(), mao, vs: vs.ok_or_else(Error::empty)?, ps: ps.ok_or_else(Error::empty)?, conta: conta.ok_or_else(Error::empty)?, liso: liso.ok_or_else(Error::empty)?, estado: Mutex::default(), sino: Condvar::new() });
            let p = eu.clone();
            thread::spawn(move || p.trabalhar());
            Ok(eu)
        }
    }
    fn mexer(&self, f: impl FnOnce(&mut Estado)) { f(&mut self.estado.lock().unwrap()); self.sino.notify_one(); }

    /// Chegou uma imagem nova: fica com uma cópia, e suja as folhas que a usam.
    fn chegou(&self, qual: Qual, de: &ID3D11Texture2D) -> Result<()> {
        let mut e = self.estado.lock().unwrap();
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            de.GetDesc(&mut d);
            if !e.vistas.iter().any(|(q, _)| *q == qual) {
                let (mut t, mut l) = (None, None);
                self.placa.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: d.Width, Height: d.Height, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() }, None, Some(&mut t))?;
                let t = t.ok_or_else(Error::empty)?;
                self.placa.CreateShaderResourceView(&t, None, Some(&mut l))?;
                e.vistas.push((qual, Vista { textura: t, leitura: l.ok_or_else(Error::empty)? }));
            }
            let v = e.vistas.iter().find(|(q, _)| *q == qual).unwrap();
            self.mao.CopyResource(&v.1.textura, de);
        }
        // A da área de trabalho aparece em todas as folhas da tela; as outras, só na delas.
        for f in &mut e.folhas { if f.qual.0 == qual.0 && (qual.1 == Quem::Mesa || f.qual.1 == qual.1) && !f.pecas.is_empty() { f.suja = true } }
        drop(e);
        self.sino.notify_one();
        Ok(())
    }

    /// Desenha sem segurar a trava: com um app direto no monitor o Windows demora a recolher o desenho, e quem quisesse mudar uma
    /// peça nessa hora, que é a thread principal, pararia junto com o Vitral inteiro.
    fn trabalhar(&self) {
        loop {
            let agora;
            let (vistas, mut vez) = {
                let mut e = self.estado.lock().unwrap();
                while !e.fim && !e.folhas.iter().any(|f| f.suja) { e = self.sino.wait(e).unwrap() }
                if e.fim { return }
                agora = Instant::now();
                let vez: Vec<Folha> = e.folhas.iter_mut().filter(|f| f.suja).map(|f| { f.suja = f.pecas.iter().any(|p| !p.anda.chegou(agora)); f.clone() }).collect();
                (e.vistas.iter().map(|(q, v)| (*q, v.leitura.clone())).collect::<Vec<_>>(), vez)
            };
            let (andando, mut ocupado) = (vez.iter().any(|f| f.suja), false);
            for f in &mut vez {
                let ficou = match unsafe { self.desenhar(f, &vistas, agora) } { Ok(sim) => sim, Err(e) => { eprintln!("lente: {e}"); true } };
                ocupado |= !ficou;
                let mut e = self.estado.lock().unwrap();
                // Enquanto desenhava, a folha pode ter ido embora ou dado lugar a outra.
                if let Some(d) = e.folhas.iter_mut().find(|d| d.troca == f.troca) { d.antes = f.antes.take(); d.suja |= !ficou }
            }
            // Ainda com os desenhos anteriores na fila: tenta de novo daqui a pouco, já com o que houver de mais novo.
            if ocupado { sleep(Duration::from_millis(8)) }
            // No meio de uma animação, um desenho por quadro da tela.
            else if andando { unsafe { let _ = DwmFlush(); } }
        }
    }
    /// Falso se o Windows ainda não tem onde pôr mais um.
    unsafe fn desenhar(&self, f: &mut Folha, vistas: &[(Qual, ID3D11ShaderResourceView)], agora: Instant) -> Result<bool> {
        let c = &self.mao;
        let (l, a) = ((f.qual.0.right - f.qual.0.left) as f32, (f.qual.0.bottom - f.qual.0.top) as f32);
        let ver = |quem: Quem| vistas.iter().find(|(q, _)| *q == (f.qual.0, quem)).map(|(_, v)| v.clone());
        let Some(mesa) = ver(Quem::Mesa) else { return Ok(true) };
        let programas = if f.qual.1 != Quem::Mesa { ver(f.qual.1) } else { None };
        let mut alvo = None;
        self.placa.CreateRenderTargetView(&f.troca.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut alvo))?;
        c.ClearRenderTargetView(alvo.as_ref().ok_or_else(Error::empty)?, &[0.0; 4]);
        c.OMSetRenderTargets(Some(&[alvo]), None);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: l, Height: a, MaxDepth: 1.0, ..Default::default() }]));
        c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        c.VSSetShader(&self.vs, None); c.PSSetShader(&self.ps, None);
        c.VSSetConstantBuffers(0, Some(&[Some(self.conta.clone())])); c.PSSetConstantBuffers(0, Some(&[Some(self.conta.clone())]));
        c.PSSetSamplers(0, Some(&[Some(self.liso.clone())]));
        c.PSSetShaderResources(0, Some(&[Some(mesa), programas.clone()]));
        let mut aqui = vec![];
        for p in &f.pecas {
            let [x, y, w, h, r] = p.anda.em(agora);
            let c4 = RECT { left: x.floor().max(0.0) as i32, top: y.floor().max(0.0) as i32, right: (x + w).ceil().min(l) as i32, bottom: (y + h).ceil().min(a) as i32 };
            if c4.right <= c4.left || c4.bottom <= c4.top { continue }
            aqui.push(c4);
            let conta: [f32; 12] = [l, a, p.canto.0, p.canto.1, x, y, w, h, r, p.faixa, p.faixa * DESVIO, if programas.is_some() { 1.0 } else { 0.0 }];
            c.UpdateSubresource(&self.conta, 0, None, conta.as_ptr() as _, 0, 0);
            c.Draw(4, 0);
        }
        c.OMSetRenderTargets(None, None);
        // O Windows só refaz o que mudou: onde as peças estão, e de onde acabaram de sair.
        let mut mudou: Vec<RECT> = f.antes.as_ref().map(|a| aqui.iter().chain(a).copied().collect()).unwrap_or_default();
        mudou.dedup();
        let r = f.troca.Present1(0, DXGI_PRESENT_DO_NOT_WAIT, &DXGI_PRESENT_PARAMETERS { DirtyRectsCount: mudou.len() as u32, pDirtyRects: if mudou.is_empty() { std::ptr::null_mut() } else { mudou.as_mut_ptr() }, ..Default::default() });
        if r == DXGI_ERROR_WAS_STILL_DRAWING { return Ok(false) }
        if r == DXGI_ERROR_DEVICE_REMOVED || r == DXGI_ERROR_DEVICE_RESET { QUEBROU.store(true, Relaxed) }
        // Recusado, o próximo vai inteiro.
        f.antes = r.is_ok().then_some(aqui);
        r.ok()?;
        QUADROS.fetch_add(1, Relaxed);
        Ok(true)
    }
}

/// Um compositor que aceita as imagens vivas. Não grava sozinho, como o comum.
unsafe fn compositor() -> Result<Compositor> {
    let mut bruto = std::ptr::null_mut();
    factory::<Compositor, IFabrica>()?.criar(std::ptr::null_mut(), std::ptr::null_mut(), &Compositor::IID, &mut bruto).ok()?;
    Ok(Compositor::from_raw(bruto))
}
/// O que é preciso para desenhar com imagens vivas de janelas. Numa thread com a fila do Compositor.
pub struct Oficina { pub comp: Compositor, pub disp: IDCompositionDesktopDevice, de_uma: DeUma, placa: std::cell::OnceCell<ID3D11Device> }
impl Oficina {
    pub fn nova() -> Result<Self> {
        unsafe {
            let de_uma: DeUma = transmute(GetProcAddress(LoadLibraryW(w!("dwmapi.dll"))?, PCSTR(147 as _)).ok_or_else(|| Error::from(ERROR_PROC_NOT_FOUND))?);
            let comp = compositor()?;
            Ok(Self { disp: comp.cast()?, comp, de_uma, placa: Default::default() })
        }
    }
    /// Um desenho pronto, quadrado, em vermelho, verde, azul e opacidade, para servir de pincel.
    pub fn desenho(&self, px: &[u8], lado: u32) -> Result<CompositionSurfaceBrush> {
        unsafe {
            if self.placa.get().is_none() {
                let mut d = None;
                D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
                let _ = self.placa.set(d.ok_or_else(Error::empty)?);
            }
            let d = self.placa.get().ok_or_else(Error::empty)?;
            let troca = d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent::<IDXGIFactory2>()?.CreateSwapChainForComposition(d, &DXGI_SWAP_CHAIN_DESC1 {
                Width: lado, Height: lado, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
            }, None)?;
            let v: Vec<u8> = px.chunks_exact(4).flat_map(|p| { let c = |x: u8| (x as u32 * p[3] as u32 / 255) as u8; [c(p[2]), c(p[1]), c(p[0]), p[3]] }).collect();
            if v.len() != (lado * lado * 4) as usize { return Err(Error::from(E_INVALIDARG)) }
            d.GetImmediateContext()?.UpdateSubresource(&troca.GetBuffer::<ID3D11Texture2D>(0)?, 0, None, v.as_ptr() as _, lado * 4, 0);
            troca.Present(0, DXGI_PRESENT(0)).ok()?;
            self.comp.CreateSurfaceBrushWithSurface(&self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&troca)?)
        }
    }
    pub fn gravar(&self) { unsafe { if let Err(e) = self.disp.Commit() { eprintln!("oficina: {e}") } } }
    /// A imagem de uma janela, sem a borda invisível. `onde` recebe o tamanho dela e diz o lugar: esquerda, topo, largura e altura.
    /// A minimizada mostra o último quadro, que o Windows guarda.
    pub fn viva(&self, dona: HWND, h: HWND, onde: impl Fn((f32, f32)) -> [f32; 4]) -> Result<Viva> {
        unsafe {
            let f = crate::alternador::miolo(dona, h).ok_or_else(|| Error::from(ERROR_NOT_FOUND))?;
            self.viva_de(dona, h, f, onde(((f.right - f.left) as f32, (f.bottom - f.top) as f32)))
        }
    }
    /// O mesmo, com o pedaço da janela já escolhido.
    pub fn viva_de(&self, dona: HWND, h: HWND, f: RECT, [x, y, l, a]: [f32; 4]) -> Result<Viva> {
        unsafe {
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: 0, top: 0, right: l.round() as i32, bottom: a.round() as i32 }, rcSource: f, opacity: 255, fVisible: true.into(), fSourceClientAreaOnly: false.into(),
            };
            let (mut v, mut t) = (std::ptr::null_mut(), 0isize);
            (self.de_uma)(dona, h, 2, &p, self.disp.as_raw(), &mut v, &mut t).ok()?;
            let v = Viva { visual: IUnknown::from_raw(v).cast()?, t };
            v.visual.SetSize(Vector2 { X: l, Y: a })?;
            v.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            Ok(v)
        }
    }
}
/// Uma imagem viva do Windows.
pub struct Viva { pub visual: Visual, t: isize }
impl Drop for Viva { fn drop(&mut self) { unsafe { let _ = DwmUnregisterThumbnail(self.t); } } }
/// Uma tela vista por trás do vidro, guardada numa textura a cada quadro em que muda.
struct Olho { qual: Qual, caixa: ContainerVisual, janelas: Option<Viva>, fundo: Option<Viva>, mesa: (HWND, RECT), foras: Option<Vec<HWND>>, vivo: Option<(GraphicsCaptureSession, Direct3D11CaptureFramePool)> }
impl Olho {
    /// O desenho já precisa estar gravado: é ele que será capturado.
    fn abrir(&mut self, pintor: Arc<Pintor>, da_captura: &IDirect3DDevice) -> Result<()> {
        let item = GraphicsCaptureItem::CreateFromVisual(&self.caixa)?;
        let bacia = Direct3D11CaptureFramePool::CreateFreeThreaded(da_captura, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        let sessao = bacia.CreateCaptureSession(&item)?;
        let qual = self.qual;
        bacia.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |b, _| {
            let Some(b) = b.as_ref() else { return Ok(()) };
            let novo = b.TryGetNextFrame()?;
            let de: ID3D11Texture2D = unsafe { novo.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
            pintor.chegou(qual, &de)?;
            novo.Close()
        }))?;
        // Num Windows mais antigo estas duas não existem, e não fazem falta: o que se captura é um desenho nosso.
        let _ = sessao.SetIsBorderRequired(false); let _ = sessao.SetIsCursorCaptureEnabled(false);
        // Os programas são o caro de montar: 60 vezes por segundo. Com 30, trocar de janela deixava a borda visivelmente atrasada. Só existe do 24H2 em diante.
        let _ = sessao.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: if qual.1 != Quem::Mesa { 160_000 } else { 110_000 } });
        sessao.StartCapture()?;
        self.vivo = Some((sessao, bacia));
        Ok(())
    }
    fn fechar(&mut self) { if let Some((s, b)) = self.vivo.take() { let _ = s.Close(); let _ = b.Close(); } }
}
impl Drop for Olho { fn drop(&mut self) { self.fechar() } }

/// Onde uma janela de vidro está, e qual imagem ela usa.
pub struct Fonte { h: HWND, onde: CompositionPropertySet, lugar: RECT, qual: Qual }
unsafe impl Send for Fonte {}
impl Fonte {
    pub fn janela(&self) -> HWND { self.h }
    /// De baixo para cima. Os widgets ficam atrás dos programas, então só veem a área de trabalho.
    pub fn quais(&self) -> Vec<Qual> { let (t, q) = self.qual; if q == Quem::Mesa { vec![self.qual] } else { vec![(t, Quem::Mesa), (t, q)] } }
    /// Fica por cima de tudo. Uma dessas não aparece na outra, senão as duas se olhariam sem fim.
    pub fn por_cima(&self) -> bool { self.qual.1 == Quem::Programas }
    /// Atrás de todos os programas, como os widgets.
    pub fn da_mesa(&self) -> bool { self.qual.1 == Quem::Mesa }
    /// Tem uma folha só dela, contada do canto dela: arrastando, o desenho não sai do lugar.
    pub fn propria(&self) -> bool { matches!(self.qual.1, Quem::Atras(_)) }
    pub fn folha(&self) -> Qual { self.qual }
    /// Da janela para a tela.
    pub fn canto(&self) -> (f32, f32) { ((self.lugar.left - self.qual.0.left) as f32, (self.lugar.top - self.qual.0.top) as f32) }
    pub fn tamanho(&self) -> (f32, f32) { ((self.lugar.right - self.lugar.left) as f32, (self.lugar.bottom - self.lugar.top) as f32) }
}

// ---------- quem está em cima de quem ----------
fn de_cima_para_baixo() -> Vec<HWND> {
    unsafe extern "system" fn uma(h: HWND, v: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(v.0 as *mut Vec<HWND>)).push(h) } true.into() }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(uma), LPARAM(&mut v as *mut _ as isize)); }
    v
}
/// A janela e todas as que estão por cima dela.
fn ate(h: HWND) -> Vec<HWND> { let mut v = de_cima_para_baixo(); let n = v.iter().position(|x| *x == h).map_or(0, |i| i + 1); v.truncate(n); if n == 0 { v.push(h) } v }
/// Outra janela, sem nada de transparente, cobre esta inteira?
pub fn tampada(h: HWND) -> bool {
    let caixa = |h: HWND| { let mut r = RECT::default(); unsafe { GetWindowRect(h, &mut r) }.ok().map(|_| r) };
    let Some(r) = caixa(h) else { return true };
    ate(h).into_iter().filter(|x| *x != h).any(|x| unsafe {
        let mut escondida = 0u32;
        let _ = DwmGetWindowAttribute(x, DWMWA_CLOAKED, &mut escondida as *mut _ as _, 4);
        let estilo = GetWindowLongPtrW(x, GWL_EXSTYLE) as u32;
        escondida == 0 && estilo & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOREDIRECTIONBITMAP.0) == 0 && !IsIconic(x).as_bool()
            && caixa(x).is_some_and(|c| c.left <= r.left && c.top <= r.top && c.right >= r.right && c.bottom >= r.bottom)
    })
}

/// Tem algum olho aberto nos programas?
static OLHANDO: AtomicBool = AtomicBool::new(false);
static MEXERAM: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn aviso(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, filho: i32, _: u32, _: u32) {
    if objeto == OBJID_WINDOW.0 && filho == 0 && (h == GetDesktopWindow() || GetAncestor(h, GA_ROOT) == h) { MEXERAM.store(true, Relaxed) }
}
/// Chama `refazer` quando uma janela abre, fecha, anda ou troca de ordem, no máximo 60 vezes por segundo, que é o passo do olho.
/// Sem ninguém olhando, só quer saber quem veio para a frente.
pub fn escutar(ligada: impl Fn() -> bool, refazer: impl Fn()) {
    unsafe {
        let ouvir = |de: u32, ate: u32| SetWinEventHook(de, ate, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT);
        let (mut frente, mut resto): (Option<HWINEVENTHOOK>, Vec<HWINEVENTHOOK>) = (None, vec![]);
        loop {
            let sim = ligada();
            match (sim, frente) { (true, None) => frente = Some(ouvir(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND)), (false, Some(g)) => { let _ = UnhookWinEvent(g); frente = None } _ => {} }
            let olhando = sim && OLHANDO.load(Relaxed);
            if olhando && resto.is_empty() {
                resto = [(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_REORDER), (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)].map(|(a, b)| ouvir(a, b)).to_vec();
            } else if !olhando { for g in resto.drain(..) { let _ = UnhookWinEvent(g); } }
            // Os avisos chegam pela fila desta thread.
            MsgWaitForMultipleObjects(None, false, if sim { 500 } else { 2000 }, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            if MEXERAM.swap(false, Relaxed) { refazer(); sleep(Duration::from_millis(16)) }
        }
    }
}

/// Quantos milésimos de segundo a tela leva entre um quadro e outro, no meio das vezes.
pub fn ritmo(tempo: Duration) -> f64 {
    let (mut v, t, mut antes) = (vec![], Instant::now(), None);
    while t.elapsed() < tempo {
        if unsafe { DwmFlush() }.is_err() { return 0.0 }
        let agora = Instant::now();
        if let Some(a) = antes.replace(agora) { v.push((agora - a).as_secs_f64() * 1000.0) }
    }
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}
/// A tela engasgou? Um quadro a mais de vez em quando é normal; o meio subir assim, não.
pub fn pesou(antes: f64, depois: f64) -> bool { antes > 0.0 && depois > antes * 1.4 && depois > antes + 2.0 }

/// Largura da beirada que dobra, em pixels do CSS. Peça baixa, como a ilha fechada, leva uma mais estreita.
pub fn faixa(altura: f32) -> f32 { (altura * 0.36).clamp(4.0, 20.0) }
/// Quanto a beirada puxa, em larguras da faixa.
const DESVIO: f32 = 1.5;

// ---------- a experiência ----------
const PROVA: &str = "--provar-lente";
pub fn sou_prova() -> bool {
    if !std::env::args().any(|a| a == PROVA) { return false }
    std::process::exit(if provar().is_ok() { 0 } else { 1 })
}
fn provar() -> Result<()> {
    unsafe {
        let _fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 0, 0, 200, 60, None, None, None, None)?;
        let mut l = Lente::nova()?;
        let f = l.fonte(h, Quem::Programas)?;
        let (guia, forma) = (l.comp.CreateSpriteVisual()?, l.comp.CreateRoundedRectangleGeometry()?);
        guia.SetSize(Vector2 { X: 200.0, Y: 60.0 })?;
        l.vestir(&f, &guia, Some(&forma))?;
        l.pintar(vec![(f.qual, Borda { anda: Anda::parada([0.0, 0.0, 200.0, 60.0, 20.0]), faixa: 20.0, canto: (0.0, 0.0) })]);
        l.olhar(&f.quais(), &f.quais(), &[h], false, false)?;
        // Só vale se a imagem chegar.
        let t = Instant::now();
        while QUADROS.load(Relaxed) == 0 && t.elapsed() < Duration::from_secs(3) {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            sleep(Duration::from_millis(10));
        }
        if QUADROS.load(Relaxed) == 0 { Err(Error::from(ERROR_TIMEOUT)) } else { Ok(()) }
    }
}
/// A versão do Windows até a última atualização: cada uma pode mudar essas funções.
fn do_windows() -> String {
    let (chave, mut texto, mut n, mut rev, mut m) = (w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), [0u16; 32], 64u32, 0u32, 4u32);
    unsafe {
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, chave, w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(texto.as_mut_ptr() as _), Some(&mut n));
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, chave, w!("UBR"), RRF_RT_REG_DWORD, None, Some(&mut rev as *mut _ as _), Some(&mut m));
    }
    format!("{}.{rev} {}", String::from_utf16_lossy(&texto).trim_end_matches('\0'), env!("CARGO_PKG_VERSION"))
}
fn caderno() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("dev.vitral.app").join("lente.txt")) }
/// Serve neste Windows? Lembra a resposta até ele ou o Vitral mudarem de versão.
pub fn serve() -> bool {
    static VEZ: Mutex<()> = Mutex::new(());
    let _vez = VEZ.lock().unwrap();
    let agora = do_windows();
    let lido = caderno().and_then(|c| std::fs::read_to_string(c).ok()).unwrap_or_default();
    if let Some((v, r)) = lido.trim().rsplit_once(' ') { if v == agora { return r == "sim" } }
    let sim = experimentar();
    if let Some(c) = caderno() { let _ = std::fs::write(c, format!("{agora} {}", if sim { "sim" } else { "nao" })); }
    sim
}
fn experimentar() -> bool {
    let Ok(mut p) = std::env::current_exe().and_then(|e| Command::new(e).arg(PROVA).spawn()) else { return false };
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(8) { match p.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) => sleep(Duration::from_millis(20)), Err(_) => break } }
    let _ = p.kill();
    false
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn sabe_quando_pesou() { assert!(pesou(6.1, 36.0) && pesou(16.7, 25.0) && !pesou(6.1, 7.9) && !pesou(16.7, 17.5) && !pesou(0.0, 40.0)) }
    #[test] fn a_faixa_cabe_na_peca() { for a in [12.0, 36.0, 60.0, 900.0] { assert!(faixa(a) * 2.0 < a) } }
    #[test] fn a_peca_anda_como_o_css() {
        assert!(curva(0.0) < 0.001 && curva(1.0) > 0.999 && (0..20).all(|i| curva(i as f32 / 20.0) < curva((i + 1) as f32 / 20.0)));
        let a = Anda { de: [0.0, -40.0, 100.0, 36.0, 18.0], ate: [0.0, 8.0, 100.0, 36.0, 18.0], comeco: Instant::now(), dura: Duration::from_millis(400) };
        let meio = a.em(a.comeco + Duration::from_millis(200));
        assert!(meio[1] > -40.0 && meio[1] < 8.0 && meio[2] == 100.0);
        assert!(a.em(a.comeco + Duration::from_secs(1)) == a.ate && a.chegou(a.comeco + Duration::from_millis(400)));
    }
    unsafe extern "system" fn vermelha(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        use windows::Win32::Graphics::Gdi::*;
        if m == WM_PAINT { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(h, &mut p); let b = CreateSolidBrush(COLORREF(0x0000FF)); FillRect(dc, &p.rcPaint, b); let _ = DeleteObject(b.into()); let _ = EndPaint(h, &p); return LRESULT(0) }
        DefWindowProcW(h, m, w, l)
    }
    fn girar(t: Duration) { let c = Instant::now(); while c.elapsed() < t { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } sleep(Duration::from_millis(5)); } }
    /// A cor que o olho dos programas vê num ponto da tela: azul, verde, vermelho, alfa.
    fn cor(l: &Lente, qual: Qual, x: i32, y: i32) -> [u8; 4] {
        unsafe {
            let e = l.pintor.estado.lock().unwrap();
            let Some((_, v)) = e.vistas.iter().find(|(q, _)| *q == qual) else { return [0; 4] };
            let mut t = None;
            l.placa.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: 1, Height: 1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() }, None, Some(&mut t)).unwrap();
            let t = t.unwrap();
            l.pintor.mao.CopySubresourceRegion(&t, 0, 0, 0, 0, &v.textura, 0, Some(&D3D11_BOX { left: x as u32, top: y as u32, front: 0, right: x as u32 + 1, bottom: y as u32 + 1, back: 1 }));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            l.pintor.mao.Map(&t, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
            let c = *(m.pData as *const [u8; 4]);
            l.pintor.mao.Unmap(&t, 0);
            c
        }
    }
    /// O que está atrás da borda tem que aparecer nela, aberto antes ou depois, e em ordem. Mostra uma janela vermelha por uns segundos.
    #[test] #[ignore] fn a_borda_ve_os_programas() {
        unsafe {
            let _fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA }).unwrap();
            let m = GetModuleHandleW(None).unwrap();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(vermelha), hInstance: m.into(), lpszClassName: w!("VitralVermelha"), ..Default::default() });
            let abrir = |x: i32| { let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, w!("VitralVermelha"), None, WS_POPUP, x, 300, 200, 150, None, None, Some(m.into()), None).unwrap(); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); h };
            let eu = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 300, 300, 200, 60, None, None, None, None).unwrap();
            let antes = abrir(300);
            girar(Duration::from_millis(300));
            let mut l = Lente::nova().unwrap();
            let f = l.fonte(eu, Quem::Programas).unwrap();
            let olhar = |l: &mut Lente| l.olhar(&f.quais(), &f.quais(), &[eu], false, MEXERAM.swap(false, Relaxed)).unwrap();
            olhar(&mut l); girar(Duration::from_millis(600));
            let q = (f.qual.0, Quem::Programas);
            let ouve = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT);
            let v1 = cor(&l, q, 400, 375); println!("aberta antes: {v1:?}");
            let depois = abrir(700); girar(Duration::from_millis(200)); olhar(&mut l); girar(Duration::from_millis(400));
            let v2 = cor(&l, q, 800, 375); println!("aberta depois: {v2:?}");
            let _ = SetWindowPos(antes, None, 1100, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); girar(Duration::from_millis(200)); olhar(&mut l); girar(Duration::from_millis(400));
            let (v3, v4) = (cor(&l, q, 1200, 375), cor(&l, q, 400, 375)); println!("andou: {v3:?}, lugar de antes: {v4:?}");
            // A de baixo é vista por quem está entre as duas; a de cima, não.
            let _ = SetWindowPos(depois, None, 1100, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = SetWindowPos(antes, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
            let _ = UnhookWinEvent(ouve);
            let a = l.fonte(antes, Quem::Atras(antes.0 as isize)).unwrap();
            let acima = ate(depois); println!("acima da de baixo: a outra {}, ela mesma {}", acima.contains(&antes), acima.contains(&depois));
            let ordem = acima.contains(&antes) && !ate(antes).contains(&depois);
            l.olhar(&a.quais(), &a.quais(), &[], false, true).unwrap(); girar(Duration::from_millis(500));
            let v5 = cor(&l, (a.qual.0, a.qual.1), 1200, 375);
            let _ = SetWindowPos(depois, None, 700, 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            l.olhar(&a.quais(), &a.quais(), &[], false, true).unwrap(); girar(Duration::from_millis(500));
            let v6 = cor(&l, (a.qual.0, a.qual.1), 1200, 375); println!("atrás: {v5:?}, sem nada atrás: {v6:?}, tampada {}", tampada(antes));
            for h in [antes, depois, eu] { let _ = DestroyWindow(h); }
            let vermelho = |c: [u8; 4]| c == [0, 0, 255, 255];
            assert!(vermelho(v1) && vermelho(v2) && vermelho(v3) && !vermelho(v4) && ordem && vermelho(v5) && !vermelho(v6));
        }
    }
    /// Com um app direto no monitor, o Windows para de montar a tela e ninguém recolhe os nossos desenhos. Aqui a folha não está em
    /// lugar nenhum, que dá no mesmo: desenhar não pode ficar esperando, senão o Vitral inteiro congela junto.
    #[test] #[ignore] fn desenhar_nao_espera_o_windows() {
        unsafe {
            let _fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA }).unwrap();
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 0, 0, 200, 60, None, None, None, None).unwrap();
            let mut l = Lente::nova().unwrap();
            let f = l.fonte(h, Quem::Programas).unwrap();
            l.folha(f.folha()).unwrap();
            l.olhar(&f.quais(), &f.quais(), &[h], false, false).unwrap();
            girar(Duration::from_millis(400));
            let (mut pior, mut soma, n) = (Duration::ZERO, Duration::ZERO, 60u32);
            for i in 0..n {
                let t = Instant::now();
                // Como a thread principal faz a cada mudança.
                l.pintar(vec![(f.folha(), Borda { anda: Anda::parada([i as f32, 0.0, 200.0, 60.0, 20.0]), faixa: 20.0, canto: (0.0, 0.0) })]);
                let d = t.elapsed(); soma += d; pior = pior.max(d);
                sleep(Duration::from_millis(8));
            }
            println!("a principal esperou: meio {:?}, pior {pior:?}", soma / n);
            assert!(pior < Duration::from_millis(12));
        }
    }
    /// No Windows de verdade: `cargo test lente -- --ignored`.
    #[test] #[ignore] fn este_windows_aceita() { println!("{}", do_windows()); provar().unwrap() }
}
