//! Uma textura que é um vídeo: o Windows decodifica por conta própria, e cada quadro novo cai na textura.
use std::{cell::Cell, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D11::*, Dxgi::Common::*}, Media::MediaFoundation::*, UI::Shell::SHCreateMemStream}};
use windows_core::implement;

#[implement(IMFMediaEngineNotify)]
struct Ouvido(Arc<AtomicBool>);
impl IMFMediaEngineNotify_Impl for Ouvido_Impl { fn EventNotify(&self, e: u32, _: usize, _: u32) -> Result<()> { if e == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 { self.0.store(true, Relaxed) } Ok(()) } }

pub struct Filme { m: IMFMediaEngine, falhou: Arc<AtomicBool>, t: ID3D11Texture2D, pub vista: ID3D11ShaderResourceView, l: u32, a: u32, /** O roteiro quer ele tocando? */ toca: Cell<bool>, dormindo: Cell<bool> }
impl Drop for Filme { fn drop(&mut self) { unsafe { let _ = self.m.Shutdown(); let _ = MFShutdown(); } } }
impl Filme {
    pub fn abrir(d: &ID3D11Device, dados: &[u8], l: u32, a: u32) -> Result<Self> { unsafe {
        if dados.is_empty() || l == 0 || a == 0 || l > 8192 || a > 8192 { return Err(E_INVALIDARG.into()) }
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        Self::montar(d, dados, l, a).inspect_err(|_| { let _ = MFShutdown(); })
    } }
    unsafe fn montar(d: &ID3D11Device, dados: &[u8], l: u32, a: u32) -> Result<Self> {
        let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let (mut t, mut vista) = (None, None);
        d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: l, Height: a, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, ..Default::default() }, None, Some(&mut t))?;
        let t = t.ok_or(E_FAIL)?;
        d.CreateShaderResourceView(&t, None, Some(&mut vista))?;
        let falhou = Arc::new(AtomicBool::new(false));
        let ouvido: IMFMediaEngineNotify = Ouvido(falhou.clone()).into();
        let (mut at, mut ficha, mut gerente) = (None, 0u32, None);
        MFCreateAttributes(&mut at, 3)?; let at = at.ok_or(E_FAIL)?;
        MFCreateDXGIDeviceManager(&mut ficha, &mut gerente)?; let gerente = gerente.ok_or(E_FAIL)?;
        gerente.ResetDevice(d, ficha)?;
        at.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ouvido)?;
        at.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gerente)?;
        at.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let fabrica: IMFMediaEngineClassFactory = windows::Win32::System::Com::CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER)?;
        // O som de um vídeo dentro de uma cena não toca.
        let m = fabrica.CreateInstance(MF_MEDIA_ENGINE_FORCEMUTE.0 as u32, &at)?;
        let s = SHCreateMemStream(Some(dados)).ok_or(E_OUTOFMEMORY)?;
        m.SetLoop(true)?;
        m.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(&MFCreateMFByteStreamOnStream(&s)?, &BSTR::from("filme.mp4"))?;
        m.Play()?;
        Ok(Self { m, falhou, t, vista: vista.ok_or(E_FAIL)?, l, a, toca: Cell::new(true), dormindo: Cell::new(false) })
    }
    /// Põe na textura o quadro da vez, se já for hora de outro.
    pub fn andar(&self) { unsafe {
        let mut t = 0i64;
        if self.falhou.load(Relaxed) || (Interface::vtable(&self.m).OnVideoStreamTick)(Interface::as_raw(&self.m), &mut t) != S_OK { return }
        let _ = self.m.TransferVideoFrame(&self.t, None, &RECT { left: 0, top: 0, right: self.l as i32, bottom: self.a as i32 }, Some(&MFARGB { rgbAlpha: 255, ..Default::default() }));
    } }
    fn acertar(&self) { unsafe { let _ = if self.toca.get() && !self.dormindo.get() { self.m.Play() } else { self.m.Pause() }; } }
    /// O papel de parede inteiro parou, ou voltou.
    pub fn dormir(&self, sim: bool) { self.dormindo.set(sim); self.acertar() }
    /// Uma ordem de um roteiro.
    pub fn mandar(&self, ordem: &str, n: f64) { unsafe {
        match ordem { "toca" => { self.toca.set(true); self.acertar() } "para" => { self.toca.set(false); self.acertar() } "vai" => { let _ = self.m.SetCurrentTime(n.max(0.0)); } "ritmo" => { let _ = self.m.SetPlaybackRate(n.clamp(0.0, 16.0)); } _ => {} }
    } }
    /// Onde está, quanto dura (em segundos), e se está tocando.
    pub fn agora(&self) -> (f64, f64, bool) { unsafe { let d = self.m.GetDuration(); (self.m.GetCurrentTime(), if d.is_finite() { d } else { 0.0 }, !self.m.IsPaused().as_bool()) } }
}
