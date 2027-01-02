//! Minimizar e voltar com a janela escorrendo até o ícone dela no dock, ou se desfazendo em blocos no tema de pixels.
//! O Windows deixa desligar a animação dele numa janela só. A nossa usa a última imagem dela, que ele guarda, numa janela transparente
//! que só existe na tela enquanto algo escorre. Parado, custa uma olhada na janela da frente quatro vezes por segundo.
use std::{collections::HashMap, sync::{mpsc, Mutex, OnceLock}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}}, UI::Composition::{Desktop::DesktopWindowTarget, *}, Win32::{Foundation::*, Graphics::{Direct3D::{Fxc::D3DCompile, *}, Direct3D11::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, WinRT::{Composition::*, Direct3D11::*, *}}, UI::{Accessibility::*, WindowsAndMessaging::*}}};
use windows_numerics::{Vector2, Vector3};
use crate::{config::Guardada, dock, lente::{self, Oficina, Viva}, rolo, vigia};

enum Pedido { Minimizar(isize), Trazer(isize) }
static FILA: OnceLock<(mpsc::Sender<Pedido>, u32)> = OnceLock::new();
/// As janelas em que calamos a animação do Windows, para devolver na saída.
static CALADAS: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Ligado, e com este Windows deixando.
static LIGADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
use std::sync::atomic::Ordering::Relaxed;

const IDA: Duration = Duration::from_millis(650);
const VOLTA: Duration = Duration::from_millis(500);

/// Falso se não é com ele, e aí quem pediu faz do jeito comum.
fn mandar(p: Pedido) -> bool { LIGADO.load(Relaxed) && FILA.get().is_some_and(|(f, t)| f.send(p).is_ok() && unsafe { PostThreadMessageW(*t, WM_NULL, WPARAM(0), LPARAM(0)) }.is_ok()) }
pub fn minimizar(h: HWND) -> bool { serve(h) && mandar(Pedido::Minimizar(h.0 as isize)) }
pub fn trazer(h: HWND) -> bool { mandar(Pedido::Trazer(h.0 as isize)) }
/// Na saída, cada janela volta a ter a animação do Windows.
pub fn devolver() { for h in CALADAS.lock().unwrap().drain(..) { calar(HWND(h as _), false) } }
fn calar(h: HWND, sim: bool) { let v = sim as i32; unsafe { let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &v as *const _ as _, 4); } }

fn tela_de(r: &RECT) -> RECT { unsafe { let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut m); m.rcMonitor } }
/// A janela como se vê, e ela inteira, com a borda invisível.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Onde { vista: RECT, toda: RECT }
fn onde(h: HWND) -> Option<Onde> {
    unsafe {
        if IsIconic(h).as_bool() { return None }
        let (mut vista, mut toda) = (RECT::default(), RECT::default());
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vista as *mut _ as _, size_of::<RECT>() as u32).ok()?;
        GetWindowRect(h, &mut toda).ok()?;
        (vista.right > vista.left && vista.bottom > vista.top).then_some(Onde { vista, toda })
    }
}
/// Uma que já estava na barra quando o Vitral abriu: para onde o Windows diz que ela volta.
fn guardada(h: HWND) -> Option<Onde> {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(h, &mut p).ok()?;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST), &mut m);
        let r = if p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 { m.rcWork } else { let (x, y) = (m.rcWork.left - m.rcMonitor.left, m.rcWork.top - m.rcMonitor.top); let n = p.rcNormalPosition; RECT { left: n.left + x, top: n.top + y, right: n.right + x, bottom: n.bottom + y } };
        (r.right > r.left && r.bottom > r.top).then_some(Onde { vista: r, toda: r })
    }
}
/// Uma janela de programa, que não está em tela cheia. Um jogo não pode ter nada por cima dele.
fn serve(h: HWND) -> bool {
    let Some(o) = onde(h) else { return true };
    let t = tela_de(&o.vista);
    let cheia = o.vista.left <= t.left && o.vista.top <= t.top && o.vista.right >= t.right && o.vista.bottom >= t.bottom;
    !(cheia && !unsafe { IsZoomed(h) }.as_bool())
}

/// O alvo está sempre embaixo nas contas do desenho. Com o dock de lado, os eixos trocam.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lado { Baixo, Direita, Esquerda }
fn lado(tela: &RECT, icone: [f32; 2]) -> Lado {
    let (x, y, l, a) = (icone[0] - tela.left as f32, icone[1] - tela.top as f32, (tela.right - tela.left) as f32, (tela.bottom - tela.top) as f32);
    let (baixo, direita, esquerda) = (a - y, l - x, x);
    if baixo <= direita && baixo <= esquerda { Lado::Baixo } else if direita < esquerda { Lado::Direita } else { Lado::Esquerda }
}
/// Da tela para as contas: a janela (esquerda, topo, largura, altura) e o ícone.
fn virar(l: Lado, tela: &RECT, r: &RECT, i: [f32; 2]) -> ([f32; 4], [f32; 2]) {
    let (x, y, w, h) = ((r.left - tela.left) as f32, (r.top - tela.top) as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let (ix, iy, larg) = (i[0] - tela.left as f32, i[1] - tela.top as f32, (tela.right - tela.left) as f32);
    match l { Lado::Baixo => ([x, y, w, h], [ix, iy]), Lado::Direita => ([y, x, h, w], [iy, ix]), Lado::Esquerda => ([y, larg - x - w, h, w], [iy, larg - ix]) }
}

// ---------- a janela transparente ----------
thread_local! { static SUMIU: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(vec![]) }; }
unsafe extern "system" fn aviso(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, filho: i32, _: u32, _: u32) { if objeto == OBJID_WINDOW.0 && filho == 0 { SUMIU.with(|s| s.borrow_mut().push(h.0 as isize)) } }

pub fn iniciar(app: AppHandle) {
    thread::spawn(move || unsafe {
        let (tx, rx) = mpsc::channel();
        let quer = || app.state::<Guardada>().ler().windows.liquido;
        while !quer() { thread::sleep(Duration::from_secs(1)) }
        if !lente::serve() { return }
        let mut p = match Pia::nova() { Ok(p) => p, Err(e) => return eprintln!("liquido: {e}") };
        let _ = FILA.set((tx, windows::Win32::System::Threading::GetCurrentThreadId()));
        SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZESTART, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT);
        let (mut olhou, mut onde_estava): (Option<Instant>, HashMap<isize, Onde>) = (None, HashMap::new());
        loop {
            // Até chegar um aviso do Windows, um pedido, ou a hora de olhar a janela da frente.
            MsgWaitForMultipleObjects(None, false, 250, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            if olhou.is_none_or(|o| o.elapsed() > Duration::from_millis(250)) {
                olhou = Some(Instant::now());
                let sim = quer();
                if LIGADO.swap(sim, Relaxed) && !sim { devolver() }
                let h = GetForegroundWindow();
                if let (true, true, Some(o)) = (sim, dock::e_de_programa(h.0 as i64), onde(h)) {
                    onde_estava.insert(h.0 as isize, o);
                    let mut c = CALADAS.lock().unwrap();
                    let (tem, pode) = (c.iter().position(|x| *x == h.0 as isize), serve(h));
                    match (tem, pode) { (None, true) => { calar(h, true); c.push(h.0 as isize) } (Some(i), false) => { calar(h, false); c.swap_remove(i); } _ => {} }
                }
                if onde_estava.len() > 200 { onde_estava.retain(|h, _| IsWindow(Some(HWND(*h as _))).as_bool()); CALADAS.lock().unwrap().retain(|h| IsWindow(Some(HWND(*h as _))).as_bool()) }
            }
            // O botão da própria janela: o Windows já a tirou, e a nossa imagem entra no lugar. Várias de uma vez é o "mostrar a área de trabalho".
            let foram: Vec<isize> = SUMIU.with(|s| s.borrow_mut().drain(..).collect());
            let pedido = rx.try_recv().ok().or_else(|| foram.first().filter(|h| foram.len() == 1 && CALADAS.lock().unwrap().contains(h)).map(|h| Pedido::Minimizar(*h)));
            let Some(pedido) = pedido else { continue };
            let (h, ida) = match pedido { Pedido::Minimizar(h) => (HWND(h as _), true), Pedido::Trazer(h) => (HWND(h as _), false) };
            let comum = || { if ida { let _ = ShowWindowAsync(h, SW_MINIMIZE); } else { dock::trazer(h) } };
            if !LIGADO.load(Relaxed) { comum(); continue }
            if let Some(o) = onde(h) { onde_estava.insert(h.0 as isize, o); }
            let Some(o) = onde_estava.get(&(h.0 as isize)).copied().or_else(|| guardada(h)) else { comum(); continue };
            // Com um jogo ou vídeo em tela cheia ali, nada nosso passa por cima.
            if vigia::tomado(&o.vista) { comum(); continue }
            { let mut c = CALADAS.lock().unwrap(); if !c.contains(&(h.0 as isize)) { calar(h, true); c.push(h.0 as isize) } }
            if let Err(e) = p.escorrer(h, o, ida) { eprintln!("liquido: {e}"); comum() }
            p.guardar();
            if ida { let _ = app.emit("dock-bate", h.0 as i64); }
            // O que chegou enquanto escorria é desta mesma janela, ou já passou da hora.
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            SUMIU.with(|s| s.borrow_mut().retain(|x| *x != h.0 as isize));
        }
    });
}

struct Pia { o: Oficina, h: HWND, _alvo: DesktopWindowTarget, raiz: ContainerVisual, placa: ID3D11Device, mao: ID3D11DeviceContext, da_captura: IDirect3DDevice, vs: ID3D11VertexShader, ps: ID3D11PixelShader, conta: ID3D11Buffer, liso: ID3D11SamplerState }
/// A última imagem de uma janela, chegando a uma textura nossa.
struct Foto { _viva: Viva, _caixa: ContainerVisual, sessao: GraphicsCaptureSession, bacia: Direct3D11CaptureFramePool, pronta: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)> }
impl Drop for Foto { fn drop(&mut self) { let _ = self.sessao.Close(); let _ = self.bacia.Close(); } }
impl Foto {
    unsafe fn chegou(&mut self, p: &Pia) -> Result<bool> {
        while let Ok(q) = self.bacia.TryGetNextFrame() {
            let de: ID3D11Texture2D = q.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            if self.pronta.is_none() {
                let (mut d, mut t, mut l) = (D3D11_TEXTURE2D_DESC::default(), None, None);
                de.GetDesc(&mut d);
                p.placa.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: d.Width, Height: d.Height, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() }, None, Some(&mut t))?;
                let t = t.ok_or_else(Error::empty)?;
                p.placa.CreateShaderResourceView(&t, None, Some(&mut l))?;
                self.pronta = Some((t, l.ok_or_else(Error::empty)?));
            }
            if let Some((t, _)) = &self.pronta { p.mao.CopyResource(t, &de) }
            q.Close()?;
        }
        Ok(self.pronta.is_some())
    }
}
impl Pia {
    unsafe fn nova() -> Result<Self> {
        let fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        std::mem::forget(fila);
        unsafe extern "system" fn nada(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
        let (eu, classe) = (GetModuleHandleW(None)?, w!("VitralLiquido"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(nada), hInstance: eu.into(), lpszClassName: classe, ..Default::default() });
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, classe, w!("Vitral liquido"), WS_POPUP, 0, 0, 1, 1, None, None, Some(eu.into()), None)?;
        crate::rolo::nao_e_jogo(h);
        SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
        let o = Oficina::nova()?;
        let alvo = o.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, true)?;
        let raiz = o.comp.CreateContainerVisual()?;
        alvo.SetRoot(&raiz)?;
        o.gravar();
        let (mut placa, mut mao) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut placa), None, Some(&mut mao))?;
        let (placa, mao) = (placa.ok_or_else(Error::empty)?, mao.ok_or_else(Error::empty)?);
        let _ = placa.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let da_captura = CreateDirect3D11DeviceFromDXGIDevice(&placa.cast::<IDXGIDevice>()?)?.cast()?;
        let (v, p) = (compilar(s!("vs"), s!("vs_5_0"))?, compilar(s!("ps"), s!("ps_5_0"))?);
        let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
        let (mut vs, mut ps, mut conta, mut liso) = (None, None, None, None);
        placa.CreateVertexShader(bytes(&v), None, Some(&mut vs))?;
        placa.CreatePixelShader(bytes(&p), None, Some(&mut ps))?;
        placa.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 64, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut conta))?;
        let c = D3D11_TEXTURE_ADDRESS_CLAMP;
        placa.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT, AddressU: c, AddressV: c, AddressW: c, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut liso))?;
        let falta = Error::empty;
        Ok(Self { o, h, _alvo: alvo, raiz, placa, mao, da_captura, vs: vs.ok_or_else(falta)?, ps: ps.ok_or_else(falta)?, conta: conta.ok_or_else(falta)?, liso: liso.ok_or_else(falta)? })
    }
    /// Uma imagem viva só da parte que se vê, no tamanho de verdade.
    unsafe fn imagem(&self, h: HWND, o: &Onde) -> Result<Viva> {
        let (v, t) = (o.vista, o.toda);
        let mut fonte = RECT { left: v.left - t.left, top: v.top - t.top, right: v.right - t.left, bottom: v.bottom - t.top };
        // Uma guardada pode ter outro tamanho: aí vale o que o Windows tem dela.
        if IsIconic(h).as_bool() && o.vista == o.toda { if let Some(r) = crate::alternador::miolo(self.h, h) { fonte = r } }
        self.o.viva_de(self.h, h, fonte, [0.0, 0.0, (v.right - v.left) as f32, (v.bottom - v.top) as f32])
    }
    unsafe fn fotografar(&self, h: HWND, o: &Onde) -> Result<Foto> {
        let viva = self.imagem(h, o)?;
        let caixa = self.o.comp.CreateContainerVisual()?;
        caixa.SetSize(Vector2 { X: (o.vista.right - o.vista.left) as f32, Y: (o.vista.bottom - o.vista.top) as f32 })?;
        caixa.Children()?.InsertAtTop(&viva.visual)?;
        self.o.gravar();
        let item = GraphicsCaptureItem::CreateFromVisual(&caixa)?;
        let bacia = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.da_captura, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        let sessao = bacia.CreateCaptureSession(&item)?;
        let _ = sessao.SetIsBorderRequired(false); let _ = sessao.SetIsCursorCaptureEnabled(false);
        sessao.StartCapture()?;
        Ok(Foto { _viva: viva, _caixa: caixa, sessao, bacia, pronta: None })
    }
    unsafe fn escorrer(&mut self, h: HWND, o: Onde, ida: bool) -> Result<()> {
        let (r, tela, cara) = (o.vista, tela_de(&o.vista), rolo::cara_de_agora());
        let (l, a) = (tela.right - tela.left, tela.bottom - tela.top);
        // Sem dock nesta tela, ela sai pela beirada de baixo.
        let (ix, iy, lado_i) = dock::lugar_do_icone(h.0 as i64, &tela).unwrap_or(((r.left + r.right) as f32 / 2.0, tela.bottom as f32 + 40.0, 46.0));
        let de = lado(&tela, [ix, iy]);
        let (caixa, alvo) = virar(de, &tela, &r, [ix, iy]);
        SetWindowPos(self.h, Some(HWND_TOPMOST), tela.left, tela.top, l, a, SWP_NOACTIVATE)?;
        // Minimizando, uma imagem parada segura o lugar dela até a nossa estar pronta.
        let parada = if ida {
            let v = self.imagem(h, &o)?;
            v.visual.SetOffset(Vector3 { X: (r.left - tela.left) as f32, Y: (r.top - tela.top) as f32, Z: 0.0 })?;
            self.raiz.Children()?.InsertAtTop(&v.visual)?;
            self.o.gravar();
            let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE);
            Some(v)
        } else { None };
        let mut foto = self.fotografar(h, &o)?;
        let (q, mut par) = (Instant::now(), false);
        while !foto.chegou(self)? {
            if q.elapsed() > Duration::from_millis(250) { return Err(Error::new(E_FAIL, "a imagem não chegou")) }
            // A janela na barra não muda mais, e o Windows só entrega um quadro quando algo muda.
            par = !par;
            foto._viva.visual.SetOpacity(if par { 0.999 } else { 1.0 })?;
            self.o.gravar();
            let _ = DwmFlush();
        }
        foto._viva.visual.SetOpacity(1.0)?;
        self.o.gravar();
        let troca = self.placa.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent::<IDXGIFactory2>()?.CreateSwapChainForComposition(&self.placa, &DXGI_SWAP_CHAIN_DESC1 {
            Width: l as u32, Height: a as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
        }, None)?;
        let folha = self.o.comp.CreateSpriteVisual()?;
        folha.SetSize(Vector2 { X: l as f32, Y: a as f32 })?;
        folha.SetBrush(&self.o.comp.CreateSurfaceBrushWithSurface(&self.o.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&troca)?)?)?;
        let pixel = cara.degraus > 0;
        let desenhar = |t: f32, s: f32, foto: &Foto| -> Result<()> {
            let t = if pixel { (t * 13.0).round() / 13.0 } else { t };
            let cor = |i: usize| cara.verso[i] as f32 / 255.0;
            self.desenhar(&troca, (l as f32, a as f32), &[l as f32, a as f32, t, s, caixa[0], caixa[1], caixa[2], caixa[3], alvo[0], alvo[1], lado_i, if pixel { 1.0 } else { 0.0 }, cor(0), cor(1), cor(2), de as u8 as f32], foto)
        };
        desenhar(if ida { 0.0 } else { 1.0 }, 0.0, &foto)?;
        self.raiz.Children()?.InsertAtTop(&folha)?;
        self.o.gravar();
        if !ida { let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE); }
        // A imagem parada só sai quando a desenhada já está na tela.
        let _ = DwmFlush(); let _ = DwmFlush();
        if let Some(v) = &parada { self.raiz.Children()?.Remove(&v.visual)?; self.o.gravar(); }
        if ida && !IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_MINIMIZE); }
        let (c, dura) = (Instant::now(), if ida { IDA } else { VOLTA });
        loop {
            let p = (c.elapsed().as_secs_f32() / dura.as_secs_f32()).min(1.0);
            foto.chegou(self)?;
            desenhar(if ida { p } else { 1.0 - p }, c.elapsed().as_secs_f32(), &foto)?;
            if p >= 1.0 { break }
            let _ = DwmFlush();
        }
        if !ida {
            dock::trazer(h);
            // A de verdade aparece por baixo, no mesmo lugar, e só então a nossa sai.
            let q = Instant::now();
            while IsIconic(h).as_bool() && q.elapsed() < Duration::from_millis(400) { thread::sleep(Duration::from_millis(4)) }
            for _ in 0..6 { let _ = DwmFlush(); }
        }
        Ok(())
    }
    /// Some da tela e solta as imagens.
    unsafe fn guardar(&self) { let _ = ShowWindow(self.h, SW_HIDE); if let Ok(c) = self.raiz.Children() { let _ = c.RemoveAll(); } self.o.gravar(); }
    unsafe fn desenhar(&self, troca: &IDXGISwapChain1, (l, a): (f32, f32), conta: &[f32; 16], foto: &Foto) -> Result<()> {
        let Some((_, leitura)) = &foto.pronta else { return Ok(()) };
        let (c, mut alvo) = (&self.mao, None);
        self.placa.CreateRenderTargetView(&troca.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut alvo))?;
        c.ClearRenderTargetView(alvo.as_ref().ok_or_else(Error::empty)?, &[0.0; 4]);
        c.OMSetRenderTargets(Some(&[alvo]), None);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: l, Height: a, MaxDepth: 1.0, ..Default::default() }]));
        c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c.UpdateSubresource(&self.conta, 0, None, conta.as_ptr() as _, 0, 0);
        c.VSSetShader(&self.vs, None); c.PSSetShader(&self.ps, None);
        c.PSSetConstantBuffers(0, Some(&[Some(self.conta.clone())]));
        c.PSSetSamplers(0, Some(&[Some(self.liso.clone())]));
        c.PSSetShaderResources(0, Some(&[Some(leitura.clone())]));
        c.Draw(3, 0);
        c.OMSetRenderTargets(None, None);
        troca.Present(0, DXGI_PRESENT(0)).ok()
    }
}
fn compilar(entrada: PCSTR, modelo: PCSTR) -> Result<ID3DBlob> {
    let (fonte, mut pronto, mut erro) = (include_str!("liquido.hlsl"), None, None);
    unsafe {
        D3DCompile(fonte.as_ptr() as _, fonte.len(), None, None, None, entrada, modelo, 0, 0, &mut pronto, Some(&mut erro)).inspect_err(|_| {
            if let Some(e) = &erro { eprintln!("liquido: {}", String::from_utf8_lossy(std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize()))) }
        })?;
    }
    pronto.ok_or_else(Error::empty)
}

#[cfg(test)]
mod testes {
    use super::*;
    const TELA: RECT = RECT { left: 100, top: 0, right: 2020, bottom: 1080 };
    /// Abre o Mapa de Caracteres, escorre ele e traz de volta, na segunda tela se houver. `SO=ida` ou `SO=volta` espera o sinal para a foto.
    #[test] #[ignore] fn escorre_de_verdade() {
        unsafe {
            let mut f = std::process::Command::new("charmap.exe").spawn().unwrap();
            thread::sleep(Duration::from_millis(1500));
            let h = FindWindowW(None, w!("Mapa de Caracteres")).unwrap();
            let x = if GetSystemMetrics(SM_CMONITORS) > 1 { GetSystemMetrics(SM_CXSCREEN) + 600 } else { 600 };
            SetWindowPos(h, None, x, 200, 0, 0, SWP_NOSIZE | SWP_NOZORDER).unwrap();
            thread::sleep(Duration::from_millis(500));
            let mut p = Pia::nova().unwrap();
            let o = onde(h).unwrap();
            calar(h, true);
            println!("pronto");
            for ida in [true, false] { let t = Instant::now(); let r = p.escorrer(h, o, ida); println!("ida {ida}: {r:?} em {:?}, na barra {}", t.elapsed(), IsIconic(h).as_bool()); p.guardar(); thread::sleep(Duration::from_millis(600)); }
            let _ = f.kill();
        }
    }
    #[test] fn o_desenho_compila() { compilar(s!("vs"), s!("vs_5_0")).unwrap(); compilar(s!("ps"), s!("ps_5_0")).unwrap(); }
    #[test] fn sabe_de_que_lado_esta_o_dock() { assert_eq!((lado(&TELA, [1000.0, 1040.0]), lado(&TELA, [130.0, 500.0]), lado(&TELA, [1990.0, 500.0]), lado(&TELA, [1000.0, 1120.0])), (Lado::Baixo, Lado::Esquerda, Lado::Direita, Lado::Baixo)) }
    #[test] fn nas_contas_o_icone_fica_sempre_embaixo_da_janela() {
        let r = RECT { left: 600, top: 200, right: 1400, bottom: 800 };
        for i in [[1000.0, 1040.0], [130.0, 500.0], [1990.0, 500.0]] { let (j, a) = virar(lado(&TELA, i), &TELA, &r, i); assert!(a[1] > j[1] + j[3], "{i:?}: {j:?} {a:?}"); assert!((j[2] * j[3] - 480_000.0).abs() < 1.0) }
    }
}
