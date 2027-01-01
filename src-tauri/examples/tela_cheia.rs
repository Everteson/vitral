//! Um "jogo" de mentira em tela cheia exclusiva, para conferir o que aparece por cima sem tirar ele de lá.
//! `cargo run --example tela_cheia -- <segundos> <arquivo>` escreve, a cada mudança, se ainda é dono da tela e se tem o foco.
use std::{fs::File, io::Write, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Direct3D12::*, Dxgi::{Common::*, *}}, System::LibraryLoader::GetModuleHandleW, UI::{Shell::SHQueryUserNotificationState, WindowsAndMessaging::*}}};

static CHEGOU: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // O que faz um jogo sair da tela: perder a vez, encolher ou mudar de tamanho.
    if matches!(m, WM_ACTIVATEAPP | WM_ACTIVATE | WM_KILLFOCUS | WM_SIZE | WM_DISPLAYCHANGE | WM_SYSCOMMAND | WM_STYLECHANGED) { CHEGOU.lock().unwrap().push(format!("{m:x} {:x}", w.0)) }
    if m == WM_DESTROY { PostQuitMessage(0) } DefWindowProcW(h, m, w, l) }
unsafe fn nome(h: HWND) -> String { let (mut c, mut t) = ([0u16; 60], [0u16; 60]); let (a, b) = (GetClassNameW(h, &mut c) as usize, GetWindowTextW(h, &mut t) as usize); format!("[{} {}]", String::from_utf16_lossy(&c[..a]), String::from_utf16_lossy(&t[..b])) }
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let (dura, mut diz) = (Duration::from_secs(a[1].parse().unwrap()), File::create(&a[2]).unwrap());
    unsafe {
        let i = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(janela), hInstance: i.into(), lpszClassName: w!("JogoDeProva"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        // "sem": janela sem bordas do tamanho da tela, como os jogos novos.
        let sem = a.get(4).is_some_and(|x| x == "sem");
        let (estilo, lugar) = if sem { (WS_POPUP, (0, 0, 2560, 1440)) } else { (WS_OVERLAPPEDWINDOW, (200, 200, 1280, 720)) };
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("JogoDeProva"), w!("Jogo de prova"), estilo | WS_VISIBLE, lugar.0, lugar.1, lugar.2, lugar.3, None, None, Some(i.into()), None)?;
        let _ = SetForegroundWindow(h);
        let troca = DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH;
        // Com "12" no fim, como os jogos de DirectX 12. Ele só entrega os quadros, sem desenhar nada.
        let (s, onze): (IDXGISwapChain, _) = if a.get(3).is_some_and(|x| x == "12") {
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut dev)?;
            let fila: ID3D12CommandQueue = dev.unwrap().CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
            let d = DXGI_SWAP_CHAIN_DESC1 { Width: 2560, Height: 1440, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 3, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, Flags: troca.0 as u32, ..Default::default() };
            (CreateDXGIFactory1::<IDXGIFactory2>()?.CreateSwapChainForHwnd(&fila, h, &d, None, None)?.cast()?, None)
        } else {
            let d = DXGI_SWAP_CHAIN_DESC { BufferDesc: DXGI_MODE_DESC { Width: 2560, Height: 1440, Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() }, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, OutputWindow: h, Windowed: true.into(), SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, Flags: troca.0 as u32 };
            let (mut s, mut dev, mut ctx) = (None, None, None);
            D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&d), Some(&mut s), Some(&mut dev), None, Some(&mut ctx))?;
            (s.unwrap(), dev.zip(ctx))
        };
        if !sem { s.SetFullscreenState(true, None)? }
        s.ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, troca)?;
        let (t, mut antes, mut n, mut lote) = (Instant::now(), String::new(), 0u32, Instant::now());
        while t.elapsed() < dura {
            let mut g = MSG::default();
            while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() { if g.message == WM_QUIT { return Ok(()) } DispatchMessageW(&g); }
            if let Some((dev, ctx)) = &onze {
                let b: ID3D11Texture2D = s.GetBuffer(0)?;
                let mut v = None;
                dev.CreateRenderTargetView(&b, None, Some(&mut v))?;
                ctx.ClearRenderTargetView(v.as_ref().unwrap(), &[0.1, 0.15 + 0.1 * (t.elapsed().as_secs_f32() * 2.0).sin(), 0.25, 1.0]);
            }
            let r = s.Present(1, DXGI_PRESENT(0));
            n += 1;
            // Mudou de tamanho: sem refazer as folhas, nada mais é entregue.
            if r.is_err() { if let Some((_, c)) = &onze { c.ClearState(); c.Flush() } let _ = s.ResizeBuffers(0, 0, 0, DXGI_FORMAT_UNKNOWN, troca); }
            let mut cheia = BOOL::default();
            let _ = s.GetFullscreenState(Some(&mut cheia), None);
            let agora = format!("dono da tela {} foco {} frente {} estado {} entrega {:x}", cheia.as_bool(), GetForegroundWindow() == h, nome(GetForegroundWindow()), SHQueryUserNotificationState()?.0, r.0);
            for m in CHEGOU.lock().unwrap().drain(..) { writeln!(diz, "{:5} ms   mensagem {m}", t.elapsed().as_millis()).unwrap() }
            if agora != antes { writeln!(diz, "{:5} ms {agora}", t.elapsed().as_millis()).unwrap(); antes = agora }
            if lote.elapsed() > Duration::from_secs(2) { writeln!(diz, "{:5} ms {:.0} quadros por segundo", t.elapsed().as_millis(), n as f32 / lote.elapsed().as_secs_f32()).unwrap(); (n, lote) = (0, Instant::now()) }
        }
        let _ = s.SetFullscreenState(false, None);
        DestroyWindow(h)
    }
}
