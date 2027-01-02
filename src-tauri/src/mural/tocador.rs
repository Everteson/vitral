//! Um vídeo ou uma cena atrás dos ícones da área de trabalho.
//! Cada tela tem a sua thread: a janela dela mora dentro de uma do Explorer, e quem demora a responder ali trava a área de trabalho.
use std::{ffi::c_void, path::PathBuf, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*}, Media::MediaFoundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Power::*, StationsAndDesktops::*, SystemServices::GUID_CONSOLE_DISPLAY_STATE, Threading::*}, UI::{Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON}, Shell::SHCreateMemStream, WindowsAndMessaging::*}}};
use windows_core::implement;
use super::ajuste::{cor_neutra, encaixar, modo, voltar, Copia, Modo};
use crate::config::Ajuste;

#[derive(Clone, PartialEq, Debug)]
pub struct Pedido { pub arquivo: PathBuf, /** Na tela toda, em pixels de verdade. */ pub area: RECT, pub util: RECT, /** Corta as sobras para encher a tela. */ pub encher: bool, /** Quadros por segundo, no máximo. */ pub quadros: u32, /** De 0 a 1. Zero nem abre o som. */ pub volume: f32, /** A página da web pode falar com a internet. */ pub internet: bool, /** O que a pessoa mudou nas opções do autor. */ pub opcoes: super::opcoes::Escolhas, /** Cor, encaixe, velocidade e volume deste arquivo. */ pub ajuste: Ajuste, /** "janela", "cheia" ou "nunca". */ pub pausar: String, /** Numa janela só dele, por cima de tudo, e não atrás dos ícones: a tela de descanso. */ pub solta: bool }
#[derive(Default)]
pub struct Controle { pub parar: AtomicBool, /** Já desenhou o primeiro quadro. */ pub pronto: AtomicBool, pub parado: AtomicBool, pub acabou: AtomicBool, /** Pede uma foto do que está tocando, neste arquivo. */ pub foto: Mutex<Option<PathBuf>>, pub erro: Mutex<String>, /** Opções novas, para uma página que já está aberta. */ pub opcoes: Mutex<Option<super::opcoes::Escolhas>>, pub ajuste: Mutex<Option<Ajuste>> }

const NADA: u32 = u32::MAX;
#[implement(IMFMediaEngineNotify)]
struct Ouvido(Arc<AtomicU32>);
impl IMFMediaEngineNotify_Impl for Ouvido_Impl {
    fn EventNotify(&self, e: u32, _: usize, codigo: u32) -> Result<()> { if e == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { self.0.store(codigo, Relaxed) } Ok(()) }
}

static APAGADA: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn mensagem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // A tela apagou por falta de uso: não há para quem tocar.
        WM_POWERBROADCAST if w.0 == PBT_POWERSETTINGCHANGE as usize && l.0 != 0 => { let p = &*(l.0 as *const POWERBROADCAST_SETTING); if p.PowerSetting == GUID_CONSOLE_DISPLAY_STATE { APAGADA.store(p.Data[0] == 0, Relaxed) } LRESULT(1) }
        // Os cliques são dos ícones.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        // Só a da tela de descanso fica embaixo do mouse, e lá ele não aparece.
        WM_SETCURSOR => { SetCursor(None); LRESULT(1) }
        _ => DefWindowProcW(h, m, w, l),
    }
}
/// A janela do Windows que fica entre o papel de parede e os ícones. No 24H2 em diante ela mora dentro do Progman; antes, ao lado de quem tem os ícones.
unsafe fn lugar() -> Result<HWND> {
    let p = FindWindowW(w!("Progman"), None)?;
    let dentro = || FindWindowExW(Some(p), None, w!("WorkerW"), None).ok().filter(|h| !h.is_invalid());
    if let Some(h) = dentro() { return Ok(h) }
    // O mesmo pedido que o Windows faz para trocar o papel de parede com animação. Ele cria a janela.
    let _ = SendMessageTimeoutW(p, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
    if let Some(h) = dentro() { return Ok(h) }
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL {
        if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok_and(|x| !x.is_invalid()) { if let Ok(x) = FindWindowExW(None, Some(h), w!("WorkerW"), None) { *(l.0 as *mut isize) = x.0 as isize; return FALSE } }
        TRUE
    }
    let mut achou = 0isize;
    let _ = EnumWindows(Some(uma), LPARAM(&mut achou as *mut _ as isize));
    if achou != 0 { Ok(HWND(achou as _)) } else { Err(Error::new(E_FAIL, "O Windows não abriu lugar atrás dos ícones.")) }
}
pub(super) struct Janela(pub(super) HWND);
impl Drop for Janela { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.0); } } }
pub(super) unsafe fn janela(p: &Pedido) -> Result<Janela> {
    const CLASSE: PCWSTR = w!("VitralMural");
    let eu = GetModuleHandleW(None)?;
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensagem), hInstance: eu.into(), lpszClassName: CLASSE, ..Default::default() });
    if p.solta {
        let h = Janela(CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASSE, w!("Mural"), WS_POPUP, p.area.left, p.area.top, p.area.right - p.area.left, p.area.bottom - p.area.top, None, None, Some(eu.into()), None)?);
        let _ = RegisterPowerSettingNotification(HANDLE(h.0 .0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        return Ok(h)
    }
    let pai = lugar()?;
    let mut canto = [POINT { x: p.area.left, y: p.area.top }];
    MapWindowPoints(None, Some(pai), &mut canto);
    let h = Janela(CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, CLASSE, w!("Mural"), WS_CHILD, canto[0].x, canto[0].y, p.area.right - p.area.left, p.area.bottom - p.area.top, Some(pai), None, Some(eu.into()), None)?);
    let _ = RegisterPowerSettingNotification(HANDLE(h.0 .0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
    Ok(h)
}

/// O mouse está na área de trabalho, e não numa janela por cima dela?
pub(super) unsafe fn na_area(o: POINT) -> bool {
    let mut n = [0u16; 32];
    let t = GetClassNameW(GetAncestor(WindowFromPoint(o), GA_ROOT), &mut n) as usize;
    matches!(String::from_utf16_lossy(&n[..t]).as_str(), "Progman" | "WorkerW")
}

// ---------- quando parar ----------
/// A hora de parar. A tela de descanso só para com a tela apagada.
pub(super) unsafe fn hora_de_parar(p: &Pedido) -> bool { if p.solta { APAGADA.load(Relaxed) } else { a_toa() || p.pausar != "nunca" && tampada(p.area, p.util, p.pausar == "cheia") } }
/// Como ela aparece: a da tela de descanso já tem o lugar certo na pilha, embaixo da hora.
pub(super) fn surgir(p: &Pedido) -> SET_WINDOW_POS_FLAGS { SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | if p.solta { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) } }
/// Bloqueado, a área de trabalho é outra. Na economia de bateria, também não.
pub unsafe fn a_toa() -> bool {
    if APAGADA.load(Relaxed) { return true }
    let mut s = SYSTEM_POWER_STATUS::default();
    if GetSystemPowerStatus(&mut s).is_ok() && s.SystemStatusFlag == 1 { return true }
    match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) { Ok(d) => { let _ = CloseDesktop(d); false } Err(_) => true }
}
fn cobre(r: RECT, t: RECT) -> bool { r.left <= t.left && r.top <= t.top && r.right >= t.right && r.bottom >= t.bottom }
/// Tem uma janela tampando esta tela? `so_cheia` ignora a maximizada comum.
pub unsafe fn tampada(area: RECT, util: RECT, so_cheia: bool) -> bool {
    struct Procura { area: RECT, util: RECT, so_cheia: bool, achou: bool }
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL {
        let q = &mut *(l.0 as *mut Procura);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return TRUE }
        let (ex, estilo) = (WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32), WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32));
        // Camadas por cima de tudo, como a de um gravador, deixam ver o que está atrás.
        if (ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)).0 != 0 { return TRUE }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() { return TRUE }
        let maximizada = IsZoomed(h).as_bool();
        let tampa = cobre(r, q.area) && !(q.so_cheia && maximizada && estilo.contains(WS_THICKFRAME)) || !q.so_cheia && maximizada && cobre(r, q.util);
        if !tampa { return TRUE }
        let (mut c, mut nome) = (0u32, [0u16; 64]);
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut c_void, 4);
        let n = GetClassNameW(h, &mut nome) as usize;
        if c != 0 || matches!(String::from_utf16_lossy(&nome[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow") { return TRUE }
        q.achou = true;
        FALSE
    }
    let mut q = Procura { area, util, so_cheia, achou: false };
    let _ = EnumWindows(Some(uma), LPARAM(&mut q as *mut _ as isize));
    q.achou
}

// ---------- desenhar ----------
/// Que pedaço do vídeo aparece (de 0 a 1), e onde na janela.
fn enquadrar((vl, va): (u32, u32), (l, a): (i32, i32), encher: bool) -> (MFVideoNormalizedRect, RECT) {
    let (v, t) = (vl.max(1) as f32 / va.max(1) as f32, l.max(1) as f32 / a.max(1) as f32);
    let tudo = MFVideoNormalizedRect { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
    let janela = RECT { left: 0, top: 0, right: l, bottom: a };
    if encher {
        // O que sobra sai igual dos dois lados.
        if v > t { let s = (1.0 - t / v) / 2.0; (MFVideoNormalizedRect { left: s, right: 1.0 - s, ..tudo }, janela) } else { let s = (1.0 - v / t) / 2.0; (MFVideoNormalizedRect { top: s, bottom: 1.0 - s, ..tudo }, janela) }
    } else if v > t { let h = (l as f32 / v).round() as i32; let y = (a - h) / 2; (tudo, RECT { top: y, bottom: y + h, ..janela }) } else { let w = (a as f32 * v).round() as i32; let x = (l - w) / 2; (tudo, RECT { left: x, right: x + w, ..janela }) }
}
fn motivo(codigo: u32) -> String {
    match codigo { x if x == MF_E_TOPO_CODEC_NOT_FOUND.0 as u32 || x == MF_E_UNSUPPORTED_BYTESTREAM_TYPE.0 as u32 || x == MF_E_INVALIDMEDIATYPE.0 as u32 => "O Windows não tem o decodificador deste vídeo.".into(), x => format!("Não deu para tocar este vídeo: {}", HRESULT(x as i32).message()) }
}
pub fn tocar(p: Pedido, k: Arc<Controle>) {
    std::thread::spawn(move || {
        let r = unsafe {
            // O navegador das páginas só aceita uma thread com vez marcada.
            let pagina = super::pagina::e_pagina(&p.arquivo);
            let _ = CoInitializeEx(None, if pagina { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED });
            let r = MFStartup(MF_VERSION, MFSTARTUP_FULL).and_then(|_| {
                // Uma cena quebrada para só ela: quem cuida das telas precisa saber que acabou.
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if pagina { super::pagina::rodar(&p, &k) } else { rodar(&p, &k) })).unwrap_or_else(|_| Err(Error::new(E_FAIL, "Esta cena quebrou no meio. Escolha outra.")));
                let _ = MFShutdown();
                r
            });
            CoUninitialize();
            r
        };
        // Sem recado é a janela que o Explorer levou: quem cuida abre outra na hora.
        if let Err(e) = r { let mut t = k.erro.lock().unwrap(); if e.code() != E_ABORT { *t = if e.code() == E_FAIL { e.message() } else { motivo(e.code().0 as u32) } } }
        k.acabou.store(true, Relaxed);
    });
}
struct Cronometro(HANDLE);
impl Drop for Cronometro { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
/// O passo dos quadros.
pub(super) struct Ritmo { relogio: Cronometro, passo: Duration, proximo: Instant }
impl Ritmo {
    pub(super) unsafe fn novo(quadros: u32) -> Result<Self> { Ok(Self { relogio: Cronometro(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?), passo: Duration::from_secs_f64(1.0 / quadros.clamp(5, 120) as f64), proximo: Instant::now() }) }
    /// Dorme até o próximo quadro, cuidando das mensagens que chegarem.
    pub(super) unsafe fn esperar(&mut self, parado: bool) -> Result<()> {
        self.proximo += if parado { Duration::from_millis(500) } else { self.passo };
        let agora = Instant::now();
        if self.proximo < agora { self.proximo = agora }
        let falta = -((self.proximo - agora).as_nanos() as i64 / 100).max(1);
        SetWaitableTimer(self.relogio.0, &falta, 0, None, None, false)?;
        while MsgWaitForMultipleObjects(Some(&[self.relogio.0]), false, 1000, QS_ALLINPUT).0 == WAIT_OBJECT_0.0 + 1 { let mut x = MSG::default(); while PeekMessageW(&mut x, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&x); DispatchMessageW(&x); } }
        Ok(())
    }
}
/// O que está passando: um vídeo, que o Windows decodifica, ou uma cena, que o nosso motor desenha.
enum Fita { Video { m: Motor, erro: Arc<AtomicU32> }, Cena { c: Box<cena::cena::Cena>, sons: Vec<Som>, /** Apertou o botão na área de trabalho e ainda não soltou. */ apertado: bool, antes: Instant, ouve: Option<String>, mouse: [f32; 2], /** Até que mudança da música ela já sabe, e a capa que viu. */ musica: (u64, Option<String>) } }
/// Um som da cena: o volume que o autor deu, a camada dele, e se está tocando ou espera um roteiro mandar.
struct Som { m: Motor, volume: f32, camada: usize, toca: bool }
/// Um tocador do Windows. Ao soltar, ele fecha antes de a placa ir embora.
struct Motor(IMFMediaEngine);
impl Drop for Motor { fn drop(&mut self) { unsafe { let _ = self.0.Shutdown(); } } }
impl Drop for Fita { fn drop(&mut self) { if let Fita::Cena { ouve: Some(n), .. } = self { crate::onda::ligar(n, false) } } }

/// `volume` zero abre mudo de vez; `ganho` é o do arquivo, que muda com ele aberto.
unsafe fn motor(d: Option<&ID3D11Device>, volume: f32, ganho: f32, velocidade: f64, arquivo: &IMFByteStream, nome: &str) -> Result<(Motor, Arc<AtomicU32>)> {
    let erro = Arc::new(AtomicU32::new(NADA));
    let ouvido: IMFMediaEngineNotify = Ouvido(erro.clone()).into();
    let mut at = None;
    MFCreateAttributes(&mut at, 3)?;
    let at = at.ok_or(E_FAIL)?;
    at.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ouvido)?;
    let mut marcas = if volume <= 0.0 { MF_MEDIA_ENGINE_FORCEMUTE.0 as u32 } else { 0 };
    if let Some(d) = d {
        let (mut ficha, mut gerente) = (0u32, None);
        MFCreateDXGIDeviceManager(&mut ficha, &mut gerente)?;
        let gerente = gerente.ok_or(E_FAIL)?;
        gerente.ResetDevice(d, ficha)?;
        at.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gerente)?;
        at.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
    } else { marcas |= MF_MEDIA_ENGINE_AUDIOONLY.0 as u32 }
    let oficina: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
    let m = Motor(oficina.CreateInstance(marcas, &at)?);
    m.0.SetLoop(true)?;
    if volume > 0.0 { m.0.SetVolume((volume.min(1.0) * ganho) as f64)? }
    // Antes de abrir o arquivo: é a velocidade de partida que volta a cada abertura.
    if velocidade != 1.0 { m.0.SetDefaultPlaybackRate(velocidade)?; m.0.SetPlaybackRate(velocidade)? }
    m.0.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(arquivo, &BSTR::from(nome))?;
    m.0.Play()?;
    Ok((m, erro))
}
pub fn e_cena(p: &std::path::Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pkg") || e.eq_ignore_ascii_case("json")) }
impl Fita {
    unsafe fn abrir(d: &ID3D11Device, c: &ID3D11DeviceContext, p: &Pedido, l: i32, a: i32) -> Result<Self> {
        // Aberto por aqui, o nome pode ter qualquer letra: `#` e `%` num endereço cortariam.
        let nome = HSTRING::from(p.arquivo.as_os_str());
        if !e_cena(&p.arquivo) {
            let arquivo = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &nome)?;
            let (m, erro) = motor(Some(d), p.volume, p.ajuste.volume / 100.0, p.ajuste.velocidade as f64 / 100.0, &arquivo, &nome.to_string())?;
            return Ok(Self::Video { m, erro });
        }
        let falha = |t: &str| Error::new(E_FAIL, t);
        let comuns = super::galeria::comuns().ok_or_else(|| falha("Para as cenas, o Wallpaper Engine precisa estar instalado. Aberto, não precisa."))?;
        let mut cena = cena::cena::Cena::abrir(d, c, p.arquivo.parent().unwrap_or(&p.arquivo), &comuns, &super::opcoes::para_cena(p.arquivo.parent().unwrap_or(&p.arquivo), &p.opcoes), l as u32, a as u32).map_err(|e| falha(&e))?;
        for x in cena.avisos.drain(..) { eprintln!("mural: {x}") }
        let mut sons = vec![];
        let quantos = if p.volume > 0.0 { 8 } else { 0 };
        let (tocam, esperam): (Vec<_>, Vec<_>) = (cena.sons.drain(..).take(quantos).collect(), cena.sons_calados.drain(..).take(quantos).collect());
        for (s, toca) in tocam.into_iter().map(|s| (s, true)).chain(esperam.into_iter().map(|s| (s, false))) {
            let r = SHCreateMemStream(Some(&s.dados)).ok_or(E_FAIL.into()).and_then(|x| MFCreateMFByteStreamOnStream(&x)).and_then(|b| motor(None, p.volume * s.volume, p.ajuste.volume / 100.0, 1.0, &b, s.arquivos.first().map_or("som.mp3", |n| n)));
            if let Ok((m, _)) = r { if !s.repete { let _ = m.0.SetLoop(false); } if !toca { let _ = m.0.Pause(); } sons.push(Som { m, volume: s.volume, camada: s.camada, toca }) }
        }
        let ouve = cena.ouve().then(|| format!("mural-{}-{}", p.area.left, p.area.top));
        if let Some(n) = &ouve { crate::onda::ligar(n, true) }
        Ok(Self::Cena { c: Box::new(cena), sons, apertado: false, antes: Instant::now(), ouve, mouse: [0.5; 2], musica: (u64::MAX, None) })
    }
    /// Os que estão tocando, ou estariam se nada estivesse pausado.
    fn motores(&self) -> Vec<&Motor> { match self { Self::Video { m, .. } => vec![m], Self::Cena { sons, .. } => sons.iter().filter(|s| s.toca).map(|s| &s.m).collect() } }
    /// O que muda num tocador já aberto. A velocidade da cena é no passo do tempo dela, a cada quadro.
    unsafe fn ajustar(&self, a: &Ajuste, volume: f32) -> Result<()> {
        let ganho = |do_autor: f32| ((volume * do_autor).min(1.0) * a.volume / 100.0) as f64;
        match self {
            Self::Video { m, .. } => { let v = a.velocidade as f64 / 100.0; if volume > 0.0 { m.0.SetVolume(ganho(1.0))? } m.0.SetDefaultPlaybackRate(v)?; m.0.SetPlaybackRate(v)? }
            Self::Cena { sons, .. } => for s in sons { s.m.0.SetVolume(ganho(s.volume))? }
        }
        Ok(())
    }
    unsafe fn pausar(&mut self, sim: bool) -> Result<()> {
        for m in self.motores() { if sim { m.0.Pause()? } else { m.0.Play()? } }
        if let Self::Cena { c, antes, ouve, .. } = self { *antes = Instant::now(); c.dormir(sim); if let Some(n) = ouve { crate::onda::ligar(n, !sim) } }
        Ok(())
    }
    /// Desenha o próximo quadro, se já for hora dele. `de_novo` redesenha o mesmo, porque um ajuste mudou.
    unsafe fn quadro(&mut self, d: &ID3D11Device, c: &ID3D11DeviceContext, quadro: &IDXGISwapChain1, p: &Pedido, (l, a): (i32, i32), cp: &mut Copia, parado: bool, de_novo: bool) -> Result<bool> {
        match self {
            Self::Video { m, erro } => {
                let e = erro.load(Relaxed);
                if e != NADA { return Err(HRESULT(e as i32).into()) }
                let (m, mut t) = (&m.0, 0i64);
                // O motor diz se já é hora de um quadro novo. O retorno pronto da biblioteca não separa o "ainda não".
                if (Interface::vtable(m).OnVideoStreamTick)(Interface::as_raw(m), &mut t) != S_OK && !de_novo { return Ok(false) }
                let (mut vl, mut va) = (0, 0);
                m.GetNativeVideoSize(Some(&mut vl), Some(&mut va))?;
                let tela: ID3D11Texture2D = quadro.GetBuffer(0)?;
                let preto = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
                let como = modo(&cp.a, p.encher);
                // Cobrir e ajustar sem mais nada o Windows faz direto na janela.
                if cor_neutra(&cp.a) && !cp.a.inverter && matches!(como, Modo::Cobrir | Modo::Ajustar) {
                    let encher = como == Modo::Cobrir;
                    let (de, para) = enquadrar((vl, va), (l, a), encher);
                    if !encher { let mut v = None; d.CreateRenderTargetView(&tela, None, Some(&mut v))?; if let Some(v) = v { c.ClearRenderTargetView(&v, &[0.0, 0.0, 0.0, 1.0]) } }
                    m.TransferVideoFrame(&tela, Some(&de), &para, Some(&preto))?;
                } else {
                    let meio = cp.meio(d, (vl, va))?;
                    m.TransferVideoFrame(&meio, None, &RECT { left: 0, top: 0, right: vl as i32, bottom: va as i32 }, Some(&preto))?;
                    let onde = encaixar(&cp.a, p.encher, (vl, va), (l, a));
                    cp.desenhar(d, c, &meio, &tela, onde)?;
                }
            }
            Self::Cena { c: cena, sons, apertado, antes, ouve, mouse, musica } => {
                // A cena já sai do tamanho da janela; o encaixe é da imagem pronta.
                let onde = encaixar(&cp.a, true, (l as u32, a as u32), (l, a));
                let mut o = POINT::default();
                // Com o mouse em outra tela, a cena fica olhando para onde ele saiu.
                if GetCursorPos(&mut o).is_ok() && o.x >= p.area.left && o.x < p.area.right && o.y >= p.area.top && o.y < p.area.bottom { *mouse = voltar(onde, cp.a.inverter, ((o.x - p.area.left) as f32, (o.y - p.area.top) as f32)) }
                let dt = antes.elapsed().as_secs_f32().min(0.1) * (cp.a.velocidade / 100.0);
                *antes = Instant::now();
                // A nossa onda tem 40 faixas, e as cenas esperam 64 de cada lado.
                let som = if ouve.is_some() { let o = crate::onda::AGORA.lock().unwrap(); if o.is_empty() { vec![] } else { let um: Vec<f32> = (0..64).map(|i| o[i * o.len() / 64]).collect(); [um.clone(), um].concat() } } else { vec![] };
                if cena.quer_musica() {
                    let t = crate::musica::TOCA.lock().unwrap();
                    if t.0 != musica.0 {
                        let (n, m, capa) = (t.0, t.1.clone(), (t.2 != musica.1 || musica.0 == u64::MAX).then(|| t.2.clone()));
                        drop(t);
                        let s = |ms: i64| ms as f32 / 1000.0;
                        cena.tocando(&cena::cena::Midia { estado: if m.tocando { 1 } else if m.titulo.is_empty() { 0 } else { 2 }, posicao: s(m.posicao), duracao: s(m.duracao), titulo: m.titulo, artista: m.artista, album: m.album, capa: capa.as_ref().map(|c| c.as_deref().and_then(crate::musica::bytes)) });
                        musica.0 = n; if let Some(c) = capa { musica.1 = c }
                    }
                }
                if cena.quer_cliques() {
                    // O clique vale também para o ícone que estiver ali: são duas coisas atrás do mesmo mouse.
                    let baixo = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
                    *apertado = baixo && (*apertado || na_area(o) && o.x >= p.area.left && o.x < p.area.right && o.y >= p.area.top && o.y < p.area.bottom);
                    cena.botao(*apertado);
                }
                if !parado { cena.andar(&cena::cena::Agora { dt, mouse: *mouse, som })?; }
                for (camada, toca) in cena.toques.drain(..) { for s in sons.iter_mut().filter(|s| s.camada == camada) { s.toca = toca; if toca { let _ = s.m.0.SetCurrentTime(0.0); let _ = s.m.0.Play(); } else { let _ = s.m.0.Pause(); } } }
                // Só abre o que a própria pessoa escolheu nas opções, e só depois de um clique dela.
                for n in cena.abrir_atalhos.drain(..).take(1) { if let Some(a) = p.opcoes.get(&n).and_then(|v| v.as_str()).filter(|a| super::opcoes::abre(a)) { let id = format!("exe:{a}"); std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); crate::apps::abrir(&id) }); } }
                let tela: ID3D11Texture2D = quadro.GetBuffer(0)?;
                if cor_neutra(&cp.a) && !cp.a.inverter && onde == [0.0, 0.0, l as f32, a as f32] { c.CopyResource(&tela, cena.textura()) } else { cp.desenhar(d, c, cena.textura(), &tela, onde)? }
            }
        }
        Ok(true)
    }
}
/// Guarda o que está na tela numa imagem.
unsafe fn fotografar(d: &ID3D11Device, c: &ID3D11DeviceContext, t: &ID3D11Texture2D, rgb: bool, em: &std::path::Path) -> Result<()> {
    let (mut f, mut copia, mut m) = (D3D11_TEXTURE2D_DESC::default(), None, D3D11_MAPPED_SUBRESOURCE::default());
    t.GetDesc(&mut f);
    d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, MiscFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..f }, None, Some(&mut copia))?;
    let copia = copia.ok_or(E_FAIL)?;
    c.CopyResource(&copia, t);
    c.Map(&copia, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
    let (l, a) = (f.Width as usize, f.Height as usize);
    let mut px = Vec::with_capacity(l * a * 4);
    for y in 0..a { for p in std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), l * 4).chunks_exact(4) { px.extend(if rgb { [p[0], p[1], p[2], 255] } else { [p[2], p[1], p[0], 255] }) } }
    c.Unmap(&copia, 0);
    crate::copiados::imagem::em_png(&crate::copiados::imagem::Imagem { l, a, px }).and_then(|b| std::fs::write(em, b).ok()).ok_or_else(|| Error::new(E_FAIL, "Não deu para guardar a foto."))
}
unsafe fn rodar(p: &Pedido, k: &Controle) -> Result<()> {
    if !p.arquivo.is_file() { return Err(Error::new(E_FAIL, "O arquivo não existe mais.")) }
    let (l, a) = (p.area.right - p.area.left, p.area.bottom - p.area.top);
    let j = janela(p)?;
    let (mut d, mut c) = (None, None);
    // Qualquer placa com DirectX 11 serve, também a que vem no processador. Sem nenhuma, o Windows desenha pelo processador.
    let mut placa = |tipo, marcas| D3D11CreateDevice(None, tipo, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | marcas, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c));
    placa(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT).or_else(|_| placa(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_FLAG(0))).or_else(|_| placa(D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)))?;
    let (d, c): (ID3D11Device, ID3D11DeviceContext) = (d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?);
    let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    let fabrica: IDXGIFactory2 = d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
    let quadro = fabrica.CreateSwapChainForHwnd(&d, j.0, &DXGI_SWAP_CHAIN_DESC1 { Width: l as u32, Height: a as u32, Format: if e_cena(&p.arquivo) { DXGI_FORMAT_R8G8B8A8_UNORM } else { DXGI_FORMAT_B8G8R8A8_UNORM }, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, ..Default::default() }, None, None)?;
    let _ = fabrica.MakeWindowAssociation(j.0, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
    let mut fita = Fita::abrir(&d, &c, p, l, a)?;
    let (mut cp, mut de_novo) = (Copia { a: p.ajuste.clone(), ..Default::default() }, false);

    let mut ritmo = Ritmo::novo(p.quadros)?;
    let (mut olhou, mut parado, mut mostrou, comeco) = (Instant::now() - Duration::from_secs(9), false, false, Instant::now());
    while !k.parar.load(Relaxed) {
        // O Explorer reiniciou e levou a nossa junto: quem cuida abre outra.
        if !IsWindow(Some(j.0)).as_bool() { std::mem::forget(j); return Err(Error::new(E_ABORT, "")) }
        if !mostrou && comeco.elapsed() > Duration::from_secs(15) { return Err(Error::new(E_FAIL, "Este vídeo não abriu a tempo.")) }
        if olhou.elapsed() > Duration::from_millis(500) {
            olhou = Instant::now();
            // O primeiro quadro aparece sempre: melhor a imagem parada que o fundo preto.
            let agora = mostrou && hora_de_parar(p);
            if agora != parado { parado = agora; k.parado.store(parado, Relaxed); fita.pausar(parado)?; if !parado { ritmo.proximo = Instant::now() } }
        }
        if let Some(novo) = k.ajuste.lock().unwrap().take() { fita.ajustar(&novo, p.volume)?; cp.a = novo; de_novo = mostrou; }
        if (!parado || de_novo) && fita.quadro(&d, &c, &quadro, p, (l, a), &mut cp, parado, std::mem::take(&mut de_novo))? {
            // Uns segundos depois de abrir, que é quando a maioria já apareceu por inteiro.
            if mostrou && comeco.elapsed() > Duration::from_millis(2500) { if let Some(a) = k.foto.lock().unwrap().take() { fotografar(&d, &c, &quadro.GetBuffer(0)?, e_cena(&p.arquivo), &a)? } }
            quadro.Present(0, DXGI_PRESENT(0)).ok()?;
            if !mostrou { mostrou = true; SetWindowPos(j.0, Some(HWND_TOP), 0, 0, 0, 0, surgir(p))?; k.pronto.store(true, Relaxed) }
        }
        ritmo.esperar(parado)?;
    }
    Ok(())
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn enquadra_sem_esticar() {
        let r = |x: MFVideoNormalizedRect| [x.left, x.top, x.right, x.bottom].map(|v| (v * 1000.0).round() as i32);
        // Mesma forma: tudo aparece.
        let (de, para) = enquadrar((1920, 1080), (2560, 1440), true);
        assert_eq!((r(de), para.right, para.bottom), ([0, 0, 1000, 1000], 2560, 1440));
        // Em pé numa tela deitada: enchendo, corta em cima e embaixo; cabendo, sobra dos lados.
        assert_eq!(r(enquadrar((1080, 1920), (1920, 1080), true).0), [0, 342, 1000, 658]);
        let (de, para) = enquadrar((1080, 1920), (1920, 1080), false);
        assert_eq!((r(de), para.left, para.right, para.top, para.bottom), ([0, 0, 1000, 1000], 656, 1264, 0, 1080));
        assert_eq!(r(enquadrar((3440, 1440), (1920, 1080), true).0), [128, 0, 872, 1000]);
        enquadrar((0, 0), (0, 0), true);
    }
}
