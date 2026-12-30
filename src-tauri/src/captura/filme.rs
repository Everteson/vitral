//! A gravação em si: a placa de vídeo entrega cada quadro da tela, o som vem do Windows, e tudo vira um MP4 (H.264 e AAC). Nenhum quadro passa pela memória comum.
use std::{collections::VecDeque, path::{Path, PathBuf}, sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}, thread, time::Duration};
use windows::{core::*, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}}, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, IDXGIDevice}, Gdi::HMONITOR}, Media::{Audio::*, MediaFoundation::*}, System::{Com::*, Performance::*, WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop}}}};
use crate::copiados::imagem::Imagem;

pub const TAXA: i64 = 48000;
/// O som é escrito com este atraso, para dar tempo de cada fonte entregar o dela.
const FOLGA: i64 = TAXA / 10;
/// Um segundo, na conta do Windows (centenas de nanossegundos).
const SEGUNDO: i64 = 10_000_000;

/// O que a barra muda no meio da gravação.
#[derive(Default)]
pub struct Controle { pub parar: AtomicBool, pub pausada: AtomicBool, pub som: AtomicBool, pub mic: AtomicBool, /** Quanto já foi gravado, sem as pausas. */ pub tempo: AtomicI64, /** O microfone pedido não abriu. */ pub sem_mic: AtomicBool }
pub struct Pedido { pub tela: isize, /** A partir do canto da tela, já em número par. */ pub area: RECT, pub quadros: u32, pub arquivo: PathBuf }

fn agora() -> i64 { let (mut n, mut f) = (0, 0); unsafe { let _ = QueryPerformanceCounter(&mut n); let _ = QueryPerformanceFrequency(&mut f); } (n as i128 * SEGUNDO as i128 / f.max(1) as i128) as i64 }
/// O H.264 só aceita medida par, e a placa de vídeo recusa o que for pequeno demais.
pub fn area_boa(a: RECT, l: i32, t: i32) -> RECT {
    const MINIMO: i32 = 160;
    let lado = |de: i32, ate: i32, max: i32| { let n = ((ate - de).max(MINIMO) & !1).min(max & !1); let de = de.clamp(0, (max - n).max(0)); (de, de + n) };
    let ((e, d), (c, b)) = (lado(a.left, a.right, l), lado(a.top, a.bottom, t));
    RECT { left: e, top: c, right: d, bottom: b }
}
/// Bits por segundo: perto de 8 milhões em 1080p a 30 quadros.
fn peso(l: u32, a: u32, quadros: u32) -> u32 { (l as f64 * a as f64 * quadros as f64 * if quadros > 30 { 0.095 } else { 0.13 }).clamp(2e6, 45e6) as u32 }

// ---------- som ----------
/// Uma fonte de som. A fila começa sempre na próxima amostra a escrever.
struct Fonte { cliente: IAudioClient, captura: IAudioCaptureClient, fila: VecDeque<[f32; 2]> }
impl Fonte {
    /// O que sai do PC, ou o microfone. O Windows converte para 48 mil, estéreo.
    unsafe fn abrir(do_pc: bool) -> Result<Self> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let cliente: IAudioClient = en.GetDefaultAudioEndpoint(if do_pc { eRender } else { eCapture }, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: TAXA as u32, nAvgBytesPerSec: TAXA as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if do_pc { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 }, SEGUNDO, 0, &f, None)?;
        let captura = cliente.GetService()?;
        cliente.Start()?;
        Ok(Self { cliente, captura, fila: VecDeque::new() })
    }
    /// Traz o que chegou. `zero` é a hora do começo, já com as pausas; `escrito` é a próxima amostra do arquivo. Pausada, joga fora.
    unsafe fn trazer(&mut self, zero: i64, escrito: i64, vale: bool) -> Result<()> {
        while self.captura.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut m, mut hora) = (std::ptr::null_mut::<u8>(), 0u32, 0u32, 0u64);
            self.captura.GetBuffer(&mut p, &mut n, &mut m, None, Some(&mut hora))?;
            if vale {
                let onde = if m & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 { escrito + self.fila.len() as i64 } else { (hora as i64 - zero) * TAXA / SEGUNDO };
                if m & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() { encaixar(&mut self.fila, escrito, onde, std::iter::repeat_n([0.0; 2], n as usize)) }
                else { encaixar(&mut self.fila, escrito, onde, std::slice::from_raw_parts(p as *const [f32; 2], n as usize).iter().copied()) }
            }
            self.captura.ReleaseBuffer(n)?;
        }
        Ok(())
    }
}
impl Drop for Fonte { fn drop(&mut self) { let _ = unsafe { self.cliente.Stop() }; } }
/// Põe o pacote no lugar dele no tempo. O PC em silêncio não manda nada, e esse vazio precisa virar silêncio de verdade.
fn encaixar(fila: &mut VecDeque<[f32; 2]>, escrito: i64, onde: i64, v: impl Iterator<Item = [f32; 2]>) {
    let dif = onde - (escrito + fila.len() as i64);
    // Os relógios nunca batem certinho; diferença pequena não se mexe, para não estalar.
    let folga = if fila.is_empty() { TAXA / 100 } else { TAXA / 20 };
    if dif > folga { fila.extend(std::iter::repeat_n([0.0; 2], dif.min(TAXA * 2) as usize)) }
    fila.extend(v.skip(if dif < -folga { -dif as usize } else { 0 }));
}
/// Soma as fontes. Quem não tem o bastante entra com silêncio.
fn somar(fontes: &mut [&mut VecDeque<[f32; 2]>], n: usize) -> Vec<i16> {
    let mut v = Vec::with_capacity(n * 2);
    for _ in 0..n { let s = fontes.iter_mut().filter_map(|f| f.pop_front()).fold([0f32; 2], |a, b| [a[0] + b[0], a[1] + b[1]]); v.extend(s.map(|x| (x.clamp(-1.0, 1.0) * 32767.0) as i16)) }
    v
}

// ---------- arquivo ----------
fn par(a: u32, b: u32) -> u64 { (a as u64) << 32 | b as u64 }
struct Arquivo { fita: IMFSinkWriter, video: u32, audio: u32, amostras: IMFVideoSampleAllocatorEx, _placa: IMFDXGIDeviceManager }
impl Arquivo {
    unsafe fn criar(d: &ID3D11Device, onde: &Path, l: u32, a: u32, quadros: u32, na_placa: bool) -> Result<Self> {
        let (mut senha, mut placa) = (0, None);
        MFCreateDXGIDeviceManager(&mut senha, &mut placa)?;
        let placa = placa.ok_or(E_FAIL)?;
        placa.ResetDevice(d, senha)?;
        let mut o = None;
        MFCreateAttributes(&mut o, 4)?;
        let o = o.ok_or(E_FAIL)?;
        o.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &placa)?;
        o.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, na_placa as u32)?;
        o.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        let fita = MFCreateSinkWriterFromURL(&HSTRING::from(onde.as_os_str()), None, &o)?;
        let imagem = |tipo: &GUID| -> Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, tipo)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT64(&MF_MT_FRAME_SIZE, par(l, a))?; t.SetUINT64(&MF_MT_FRAME_RATE, par(quadros, 1))?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1))?; Ok(t) };
        let sai = imagem(&MFVideoFormat_H264)?;
        sai.SetUINT32(&MF_MT_AVG_BITRATE, peso(l, a, quadros))?;
        sai.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        // Sem dizer a tabela de cores, cada programa adivinha uma, e o vídeo sai lavado.
        sai.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        sai.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        sai.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        sai.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        let video = fita.AddStream(&sai)?;
        let entra = imagem(&MFVideoFormat_ARGB32)?;
        entra.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as u32)?;
        fita.SetInputMediaType(video, &entra, None)?;
        let som = |tipo: &GUID, bytes: u32| -> Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; t.SetGUID(&MF_MT_SUBTYPE, tipo)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?; t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, TAXA as u32)?; t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?; t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?; Ok(t) };
        let audio = fita.AddStream(&som(&MFAudioFormat_AAC, 24000)?)?;
        let cru = som(&MFAudioFormat_PCM, TAXA as u32 * 4)?;
        cru.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        fita.SetInputMediaType(audio, &cru, None)?;
        let mut p = std::ptr::null_mut();
        MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut p)?;
        let amostras = IMFVideoSampleAllocatorEx::from_raw(p);
        amostras.SetDirectXManager(&placa)?;
        let mut o = None;
        MFCreateAttributes(&mut o, 2)?;
        let o = o.ok_or(E_FAIL)?;
        o.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
        o.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
        amostras.InitializeSampleAllocatorEx(4, 16, &o, &entra)?;
        fita.BeginWriting()?;
        Ok(Self { fita, video, audio, amostras, _placa: placa })
    }
    unsafe fn quadro(&self, c: &ID3D11DeviceContext, t: &ID3D11Texture2D, quando: i64, dura: i64) -> Result<()> {
        // Tudo ocupado: o codificador está atrasado, e este quadro fica sem.
        let s = match self.amostras.AllocateSample() { Ok(s) => s, Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(()), Err(e) => return Err(e) };
        let b = s.GetBufferByIndex(0)?;
        let g: IMFDXGIBuffer = b.cast()?;
        let mut alvo = std::ptr::null_mut();
        g.GetResource(&ID3D11Texture2D::IID, &mut alvo)?;
        let alvo = ID3D11Texture2D::from_raw(alvo);
        c.CopySubresourceRegion(&alvo, g.GetSubresourceIndex()?, 0, 0, 0, t, 0, None);
        b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
        s.SetSampleTime(quando)?;
        s.SetSampleDuration(dura)?;
        self.fita.WriteSample(self.video, &s)
    }
    unsafe fn som(&self, v: &[i16], de: i64) -> Result<()> {
        let (b, s, t) = (MFCreateMemoryBuffer(v.len() as u32 * 2)?, MFCreateSample()?, v.len() as i64 / 2);
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(v.as_ptr() as *const u8, p, v.len() * 2);
        b.Unlock()?;
        b.SetCurrentLength(v.len() as u32 * 2)?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(de * SEGUNDO / TAXA)?;
        s.SetSampleDuration(t * SEGUNDO / TAXA)?;
        self.fita.WriteSample(self.audio, &s)
    }
}

// ---------- tela ----------
struct Tela { quadros: Direct3D11CaptureFramePool, sessao: GraphicsCaptureSession, tamanho: windows::Graphics::SizeInt32, parada: ID3D11Texture2D, area: RECT }
impl Tela {
    unsafe fn abrir(d: &ID3D11Device, tela: isize, area: RECT) -> Result<Self> {
        let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(HMONITOR(tela as _))?;
        let dele: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
        let tamanho = item.Size()?;
        let quadros = Direct3D11CaptureFramePool::CreateFreeThreaded(&dele, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, tamanho)?;
        let sessao = quadros.CreateCaptureSession(&item)?;
        sessao.SetIsCursorCaptureEnabled(true)?;
        // A moldura amarela do Windows; a nossa já mostra o que está sendo gravado.
        let _ = sessao.SetIsBorderRequired(false);
        let t = D3D11_TEXTURE2D_DESC { Width: (area.right - area.left) as u32, Height: (area.bottom - area.top) as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
        let mut parada = None;
        d.CreateTexture2D(&t, None, Some(&mut parada))?;
        sessao.StartCapture()?;
        Ok(Self { quadros, sessao, tamanho, parada: parada.ok_or(E_FAIL)?, area })
    }
    /// O quadro mais novo, se veio algum. Tela parada não manda nada, e vale o de antes. Erro quando a tela mudou de tamanho.
    unsafe fn trazer(&self, c: &ID3D11DeviceContext) -> Result<bool> {
        let mut novo = None;
        while let Ok(f) = self.quadros.TryGetNextFrame() { novo = Some(f) }
        let Some(f) = novo else { return Ok(false) };
        if f.ContentSize()? != self.tamanho { return Err(Error::new(E_ABORT, "A tela mudou de tamanho.")) }
        let t: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
        let r = self.area;
        c.CopySubresourceRegion(&self.parada, 0, 0, 0, 0, &t, 0, Some(&D3D11_BOX { left: r.left as u32, top: r.top as u32, front: 0, right: r.right as u32, bottom: r.bottom as u32, back: 1 }));
        Ok(true)
    }
    /// O que está na tela agora, para a imagem pequena do aviso.
    unsafe fn foto(&self, d: &ID3D11Device, c: &ID3D11DeviceContext) -> Option<Imagem> {
        let (mut t, mut m) = (D3D11_TEXTURE2D_DESC::default(), None);
        self.parada.GetDesc(&mut t);
        (t.Usage, t.BindFlags, t.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
        d.CreateTexture2D(&t, None, Some(&mut m)).ok()?;
        let (m, mut p) = (m?, D3D11_MAPPED_SUBRESOURCE::default());
        c.CopyResource(&m, &self.parada);
        c.Map(&m, 0, D3D11_MAP_READ, 0, Some(&mut p)).ok()?;
        let (l, a) = (t.Width as usize, t.Height as usize);
        let mut px = Vec::with_capacity(l * a * 4);
        for y in 0..a { px.extend_from_slice(std::slice::from_raw_parts((p.pData as *const u8).add(y * p.RowPitch as usize), l * 4)) }
        c.Unmap(&m, 0);
        for q in px.chunks_exact_mut(4) { q.swap(0, 2); q[3] = 255 }
        Some(Imagem { l, a, px })
    }
}
impl Drop for Tela { fn drop(&mut self) { let _ = self.sessao.Close(); let _ = self.quadros.Close(); } }

/// Grava até `parar`. Devolve o primeiro quadro. Um erro no meio fecha o arquivo com o que já tinha: melhor meio vídeo que nenhum.
pub fn gravar(p: &Pedido, k: &Controle, comecou: impl FnOnce()) -> Result<(Option<Imagem>, Option<String>)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let r = tudo(p, k, comecou);
        let _ = MFShutdown();
        r
    }
}
unsafe fn tudo(p: &Pedido, k: &Controle, comecou: impl FnOnce()) -> Result<(Option<Imagem>, Option<String>)> {
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
    let (d, c) = (d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?);
    let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    let tela = Tela::abrir(&d, p.tela, p.area)?;
    let (l, a) = ((p.area.right - p.area.left) as u32, (p.area.bottom - p.area.top) as u32);
    // Placa sem codificador, ou que recusa este tamanho: vai pelo processador.
    let fita = Arquivo::criar(&d, &p.arquivo, l, a, p.quadros, true).or_else(|_| Arquivo::criar(&d, &p.arquivo, l, a, p.quadros, false))?;
    let espera = agora();
    while !tela.trazer(&c)? { if agora() - espera > 3 * SEGUNDO { return Err(Error::new(E_FAIL, "A tela não mandou imagem.")) } thread::sleep(Duration::from_millis(5)) }
    let foto = tela.foto(&d, &c);
    let (mut pc, mut mic): (Option<Fonte>, Option<Fonte>) = (None, None);
    let (mut proxima_pc, mut proxima_mic) = (0, 0);
    let mut zero = agora();
    let (mut pausa, mut quadro, mut escrito): (Option<i64>, i64, i64) = (None, -1, 0);
    let dura = SEGUNDO / p.quadros as i64;
    comecou();
    let fim = loop {
        let acabou = k.parar.load(Relaxed);
        let ja = agora();
        // Pausar anda o começo para a frente: o vídeo não vê a parada.
        match (k.pausada.load(Relaxed) && !acabou, pausa) { (true, None) => pausa = Some(ja), (false, Some(de)) => { zero += ja - de; pausa = None } _ => {} }
        let t = pausa.unwrap_or(ja) - zero;
        k.tempo.store(t / 10_000, Relaxed);
        let passo = (|| -> Result<()> {
            tela.trazer(&c)?;
            if pausa.is_none() {
                let q = t / dura;
                if q > quadro { fita.quadro(&c, &tela.parada, q * dura, dura)?; quadro = q }
            }
            for (f, quer, do_pc, proxima) in [(&mut pc, &k.som, true, &mut proxima_pc), (&mut mic, &k.mic, false, &mut proxima_mic)] {
                if !quer.load(Relaxed) { *f = None; if !do_pc { k.sem_mic.store(false, Relaxed) } continue }
                // Trocou de fone no meio: tenta a nova saída de meio em meio segundo.
                if f.is_none() && ja >= *proxima { *f = Fonte::abrir(do_pc).ok(); *proxima = ja + SEGUNDO / 2; if !do_pc { k.sem_mic.store(f.is_none(), Relaxed) } }
                if f.as_mut().is_some_and(|x| x.trazer(zero, escrito, pausa.is_none()).is_err()) { *f = None }
            }
            let ate = t * TAXA / SEGUNDO - if acabou { 0 } else { FOLGA };
            // De blocos de 1024 em diante, que é como o AAC trabalha.
            if ate - escrito >= if acabou { 1 } else { 1024 } {
                let n = ate - escrito;
                let v = somar(&mut [&mut pc, &mut mic].into_iter().filter_map(|f| f.as_mut().map(|f| &mut f.fila)).collect::<Vec<_>>(), n as usize);
                fita.som(&v, escrito)?;
                escrito = ate;
            }
            Ok(())
        })();
        if let Err(e) = passo { break Some(e.message()) }
        if acabou { break None }
        let falta = if pausa.is_some() { 30_000 } else { ((quadro + 1) * dura - (agora() - zero)) / 10 };
        thread::sleep(Duration::from_micros(falta.clamp(500, 30_000) as u64));
    };
    drop(tela);
    fita.fita.Finalize()?;
    Ok((foto, fim))
}

#[cfg(test)]
mod testes {
    use super::*;
    fn r(a: i32, b: i32, c: i32, d: i32) -> RECT { RECT { left: a, top: b, right: c, bottom: d } }
    #[test] fn area_sempre_par_e_dentro() { assert_eq!(area_boa(r(10, 11, 811, 612), 2560, 1440), r(10, 11, 810, 611)); assert_eq!(area_boa(r(2550, 1430, 2560, 1440), 2560, 1440), r(2400, 1280, 2560, 1440)); assert_eq!(area_boa(r(0, 0, 1367, 769), 1367, 769), r(0, 0, 1366, 768)); }
    #[test] fn som_no_lugar_do_tempo() {
        let um = |n: usize| std::iter::repeat_n([1.0f32; 2], n); let mut f = VecDeque::new(); encaixar(&mut f, 0, 100, um(480)); assert_eq!(f.len(), 480, "diferença pequena não se mexe");
        encaixar(&mut f, 0, 480 + 9600, um(480)); assert_eq!(f.len(), 480 + 9600 + 480); assert_eq!((f[480], f[480 + 9600]), ([0.0; 2], [1.0; 2]), "o vazio vira silêncio"); let mut f = VecDeque::new(); encaixar(&mut f, 48000, 45000, um(4000)); assert_eq!(f.len(), 1000, "atrasado perde o começo");
        let (mut a, mut b): (VecDeque<_>, VecDeque<_>) = (um(3).collect(), [[0.5, -0.5]].into()); assert_eq!(somar(&mut [&mut a, &mut b], 4), [32767, 16383, 32767, 32767, 32767, 32767, 0, 0]);
    }
}
