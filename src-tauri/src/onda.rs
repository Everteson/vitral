//! Onda do áudio que está saindo do PC (loopback do WASAPI), em faixas de frequência.
//! Só captura enquanto a ilha está aberta e tocando. Nada é gravado: o som vira 40 números e é descartado.
use std::{collections::BTreeSet, f32::consts::PI, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter};
use windows::{core::*, Win32::{Media::Audio::{Endpoints::IAudioMeterInformation, *}, System::Com::*}};

pub const FAIXAS: usize = 40;
const N: usize = 2048;
/// Abaixo disto é silêncio.
const PISO: f32 = 0.00005;
static LIGADA: AtomicBool = AtomicBool::new(false);

/// A última onda, para quem não é tela: o Mural.
pub static AGORA: Mutex<Vec<f32>> = Mutex::new(vec![]);
/// Quem está mostrando a onda agora: a ilha, o dashboard ou os dois.
static QUEM: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub fn ligar(janela: &str, v: bool) {
    let mut q = QUEM.lock().unwrap();
    if v { q.insert(janela.into()); } else { q.remove(janela); }
    LIGADA.store(!q.is_empty(), Relaxed);
}

pub fn iniciar(app: AppHandle) {
    thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        loop {
            if LIGADA.load(Relaxed) {
                if let Err(e) = unsafe { capturar(&app) } { eprintln!("onda: {e}"); thread::sleep(Duration::from_secs(1)) }
            }
            thread::sleep(Duration::from_millis(150));
        }
    });
}

/// A saída que está tocando agora. O Windows deixa cada app usar uma saída, então a padrão pode estar muda.
unsafe fn saida_com_som(en: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> {
    let mut melhor: Option<(f32, IMMDevice)> = None;
    let lista = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    for i in 0..lista.GetCount()? {
        let d = lista.Item(i)?;
        let pico = d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).and_then(|m| m.GetPeakValue()).unwrap_or(0.0);
        if pico > PISO && melhor.as_ref().is_none_or(|(p, _)| pico > *p) { melhor = Some((pico, d)) }
    }
    let d = match melhor { Some((_, d)) => d, None => en.GetDefaultAudioEndpoint(eRender, eConsole)? };
    let p = d.GetId()?;
    let id = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    Ok((d, id))
}

unsafe fn capturar(app: &AppHandle) -> Result<()> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let (saida, id) = saida_com_som(&en)?;
    let cliente: IAudioClient = saida.Activate(CLSCTX_ALL, None)?;
    let formato = cliente.GetMixFormat()?;
    let (canais, taxa, bits) = ((*formato).nChannels as usize, (*formato).nSamplesPerSec as f32, (*formato).wBitsPerSample);
    let r = cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, formato, None);
    CoTaskMemFree(Some(formato as _));
    r?;
    if bits != 32 || canais == 0 { LIGADA.store(false, Relaxed); return Ok(()) }
    let captura: IAudioCaptureClient = cliente.GetService()?;
    cliente.Start()?;
    let mut anel = vec![0f32; N];
    let mut confere = Instant::now();
    let mut ultimo_som = Instant::now();
    let mut nivel = 0f32;
    while LIGADA.load(Relaxed) {
        thread::sleep(Duration::from_millis(33));
        let mut chegou = false;
        while captura.GetNextPacketSize()? > 0 {
            let (mut dados, mut quadros, mut marcas) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
            captura.GetBuffer(&mut dados, &mut quadros, &mut marcas, None, None)?;
            let q = quadros as usize;
            if marcas & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                anel.extend(std::iter::repeat_n(0.0, q));
            } else {
                let s = std::slice::from_raw_parts(dados as *const f32, q * canais);
                anel.extend(s.chunks_exact(canais).map(|c| c.iter().sum::<f32>() / canais as f32));
            }
            captura.ReleaseBuffer(quadros)?;
            chegou = true;
        }
        if anel.len() > N { anel.drain(..anel.len() - N); }
        if !chegou { anel.fill(0.0) }
        let pico = anel.iter().fold(0f32, |m, v| m.max(v.abs()));
        if pico > PISO { ultimo_som = Instant::now() }
        // Acompanha o volume: sobe na hora e desce pela metade em uns 5 s, para a onda aparecer igual com som baixo.
        nivel = pico.max(nivel * 0.995);
        let f = faixas(&nivelar(&anel, nivel), taxa);
        *AGORA.lock().unwrap() = f.iter().map(|v| *v as f32 / 255.0).collect();
        let _ = app.emit("onda", f);
        // Ficou mudo aqui? O som pode ter mudado de saída (fone, caixa, TV).
        if ultimo_som.elapsed() > Duration::from_millis(800) && confere.elapsed() > Duration::from_millis(800) {
            confere = Instant::now();
            if saida_com_som(&en)?.1 != id { break }
        }
    }
    cliente.Stop()
}

fn nivelar(som: &[f32], nivel: f32) -> Vec<f32> {
    let ganho = if nivel > PISO { 0.5 / nivel } else { 0.0 };
    som.iter().map(|v| v * ganho).collect()
}

/// 40 faixas de 0 a 255, em escala logarítmica de 50 Hz a 12 kHz.
fn faixas(som: &[f32], taxa: f32) -> Vec<u8> {
    let mut re: Vec<f32> = som.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    let hz = |i: usize| 50.0 * (12_000f32 / 50.0).powf(i as f32 / FAIXAS as f32);
    (0..FAIXAS).map(|i| {
        let a = ((hz(i) * N as f32 / taxa) as usize).clamp(1, N / 2 - 1);
        let b = ((hz(i + 1) * N as f32 / taxa) as usize).clamp(a + 1, N / 2);
        let pico = (a..b).map(|k| re[k].hypot(im[k])).fold(0f32, f32::max) * 4.0 / N as f32;
        // Agudo tem menos energia; o reforço deixa a onda equilibrada.
        let db = 20.0 * pico.max(1e-6).log10() + i as f32 * 0.55;
        (((db + 62.0) / 56.0).clamp(0.0, 1.0) * 255.0) as u8
    }).collect()
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1 }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j) }
    }
    let mut passo = 2;
    while passo <= n {
        let ang = -2.0 * PI / passo as f32;
        for i in (0..n).step_by(passo) {
            for k in 0..passo / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (i + k, i + k + passo / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr; im[a] += ti;
            }
        }
        passo <<= 1;
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn silencio_da_zero() { assert!(faixas(&vec![0.0; N], 48_000.0).iter().all(|v| *v == 0)) }
    #[test]
    fn som_baixo_desenha_igual_ao_alto() {
        let tom = |a: f32| -> Vec<f32> { (0..N).map(|i| a * (2.0 * PI * 440.0 * i as f32 / 48_000.0).sin()).collect() };
        let (alto, baixo) = (faixas(&nivelar(&tom(0.8), 0.8), 48_000.0), faixas(&nivelar(&tom(0.003), 0.003), 48_000.0));
        assert!(alto.iter().zip(&baixo).all(|(a, b)| a.abs_diff(*b) <= 1));
        assert!(nivelar(&tom(0.00001), 0.00001).iter().all(|v| *v == 0.0));
    }
    #[test]
    fn tom_acende_a_faixa_certa() {
        let tom: Vec<f32> = (0..N).map(|i| 0.5 * (2.0 * PI * 1000.0 * i as f32 / 48_000.0).sin()).collect();
        let f = faixas(&tom, 48_000.0);
        let maior = f.iter().enumerate().max_by_key(|(_, v)| **v).unwrap().0;
        let certa = ((1000f32 / 50.0).ln() / (12_000f32 / 50.0).ln() * FAIXAS as f32) as usize;
        assert!(maior.abs_diff(certa) <= 1, "faixa {maior}, esperada {certa}");
    }
}
