//! Volume geral e escolha da saída de som. Veio do Mixi.
// A interface IPolicyConfig precisa dos nomes do Windows (PascalCase).
#![allow(non_snake_case)]
use std::ffi::c_void;
use serde::Serialize;
use windows::{core::*, Win32::{
    Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Foundation::PROPERTYKEY,
    Media::Audio::{Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl}, *}, System::Com::*,
}};

// O Windows não tem API pública para trocar a saída padrão. EarTrumpet, SoundSwitch e outros usam esta interface
// interna, igual do Windows 7 ao 11. A ordem dos métodos importa.
#[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows_core::IUnknown {
    fn GetMixFormat(&self, id: PCWSTR, format: *mut *mut c_void) -> HRESULT;
    fn GetDeviceFormat(&self, id: PCWSTR, default: i32, format: *mut *mut c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, id: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, id: PCWSTR, endpoint: *mut c_void, mix: *mut c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, id: PCWSTR, default: i32, def: *mut i64, min: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, id: PCWSTR, period: *mut i64) -> HRESULT;
    fn GetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
    fn SetShareMode(&self, id: PCWSTR, mode: *mut c_void) -> HRESULT;
    fn GetPropertyValue(&self, id: PCWSTR, key: *const c_void, value: *mut c_void) -> HRESULT;
    fn SetPropertyValue(&self, id: PCWSTR, key: *const c_void, value: *mut c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
}
const POLITICA: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const FORMATO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

#[derive(Serialize, Debug)]
pub struct Saida { pub id: String, pub nome: String, pub tipo: &'static str, pub atual: bool }
#[derive(Serialize, Debug)]
pub struct Som { pub volume: f32, pub mudo: bool, pub saidas: Vec<Saida> }

fn lista() -> Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}
fn controle() -> Result<IAudioEndpointVolume> { unsafe { lista()?.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None) } }

pub unsafe fn id_de(d: &IMMDevice) -> Result<String> {
    let p = d.GetId()?;
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    Ok(s)
}

/// O nome do ícone.
pub unsafe fn tipo(dados: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore) -> &'static str { match dados.GetValue(&FORMATO).ok().and_then(|v| u32::try_from(&v).ok()) { Some(3 | 5) => "fone", Some(7 | 9) => "monitor", _ => "volume" } }

pub fn ler() -> Result<Som> {
    unsafe {
        let en = lista()?;
        let padrao = en.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| id_de(&d)).unwrap_or_default();
        let todas = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut saidas = vec![];
        for i in 0..todas.GetCount()? {
            let d = todas.Item(i)?;
            let (id, dados) = (id_de(&d)?, d.OpenPropertyStore(STGM_READ)?);
            let tipo = tipo(&dados);
            let nome = dados.GetValue(&PKEY_Device_FriendlyName).map(|v| v.to_string()).unwrap_or_else(|_| "Saída de som".into());
            saidas.push(Saida { atual: id == padrao, id, nome, tipo });
        }
        saidas.sort_by_key(|s| s.nome.to_lowercase());
        let c = controle()?;
        Ok(Som { volume: c.GetMasterVolumeLevelScalar()?, mudo: c.GetMute()?.as_bool(), saidas })
    }
}
/// Só volume e mudo, sem listar as saídas.
pub fn nivel() -> Result<(f32, bool)> { unsafe { let c = controle()?; Ok((c.GetMasterVolumeLevelScalar()?, c.GetMute()?.as_bool())) } }
/// Assina o que nós mesmos mudamos: a ilha não precisa contar o que a pessoa fez num painel nosso.
const NOSSA: GUID = GUID::from_u128(0x5669_7472_616c_4d75_8a11_0c6f_52d0_9e31);
pub fn mudar(v: f32) -> Result<()> { unsafe { controle()?.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), &NOSSA) } }
pub fn mudo(m: bool) -> Result<()> { unsafe { controle()?.SetMute(m, &NOSSA) } }

/// O Windows chama quando alguém de fora mexe no volume.
#[implement(IAudioEndpointVolumeCallback)]
struct Ouvido(std::sync::mpsc::Sender<(f32, bool)>);
impl IAudioEndpointVolumeCallback_Impl for Ouvido_Impl {
    fn OnNotify(&self, n: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(n) = unsafe { n.as_ref() } { if n.guidEventContext != NOSSA { let _ = self.0.send((n.fMasterVolume, n.bMuted.as_bool())); } }
        Ok(())
    }
}
/// Avisa quando o volume da saída em uso muda por fora: teclado sem o nosso gancho, barra do Windows ou outro programa.
/// Trocar de saída não é mudar o volume, então só passa a ouvir a nova.
pub fn vigiar(fala: impl Fn(f32, bool) + Send + 'static) {
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let ouvido: IAudioEndpointVolumeCallback = Ouvido(tx).into();
        let mut em: Option<(String, IAudioEndpointVolume)> = None;
        let mut antes = nivel().ok();
        loop {
            let d = lista().and_then(|l| unsafe { l.GetDefaultAudioEndpoint(eRender, eConsole) });
            let id = d.as_ref().ok().and_then(|d| unsafe { id_de(d) }.ok());
            if em.as_ref().map(|e| &e.0) != id.as_ref() {
                if let Some((_, v)) = em.take() { let _ = unsafe { v.UnregisterControlChangeNotify(&ouvido) }; }
                if let (Ok(d), Some(id)) = (d, id) { unsafe { if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) { if v.RegisterControlChangeNotify(&ouvido).is_ok() { em = Some((id, v)) } } } }
                antes = nivel().ok();
            }
            // Arrastar um controle manda dezenas de avisos: vale o último.
            let Ok(mut novo) = rx.recv_timeout(std::time::Duration::from_secs(2)) else { continue };
            while let Ok(n) = rx.try_recv() { novo = n }
            if mudou(antes, novo) { fala(novo.0, novo.1) }
            antes = Some(novo);
        }
    });
}
/// Alguns programas mandam o mesmo valor de novo; isso não é novidade.
fn mudou(antes: Option<(f32, bool)>, novo: (f32, bool)) -> bool { antes.is_none_or(|a| (a.0 - novo.0).abs() > 0.004 || a.1 != novo.1) }
/// A tecla de volume: de 2 em 2, como no Windows, e aumentar tira do mudo. Devolve como ficou.
pub fn tecla(qual: i8) -> Result<(f32, bool)> {
    let (v, m) = nivel()?;
    match qual { 0 => { mudo(!m)?; Ok((v, !m)) } _ => { let novo = ((v * 50.0).round() + qual.signum() as f32).clamp(0.0, 50.0) / 50.0; mudar(novo)?; if m && qual > 0 { mudo(false)? } Ok((novo, m && qual < 0)) } }
}
/// Rolagem e botão do meio em cima do ícone da barra, como no Windows.
pub fn passo(p: f32) -> Result<()> { mudar(unsafe { controle()?.GetMasterVolumeLevelScalar()? } + p) }
pub fn alternar_mudo() -> Result<()> { mudo(unsafe { !controle()?.GetMute()?.as_bool() }) }

// ---------- microfone ----------
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Microfone { pub nome: String, pub mudo: bool, pub em_uso: bool }

/// O microfone padrão, ou nada se o PC não tem um.
pub fn microfone() -> Option<Microfone> {
    unsafe {
        let d = lista().ok()?.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        let nome = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
        let mudo = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).and_then(|v| v.GetMute()).ok()?.as_bool();
        Some(Microfone { nome, mudo, em_uso: gravando(&d).unwrap_or(false) })
    }
}
/// Algum programa está escutando agora?
unsafe fn gravando(d: &IMMDevice) -> Result<bool> {
    let l = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
    for i in 0..l.GetCount()? { if l.GetSession(i)?.GetState()? == AudioSessionStateActive { return Ok(true) } }
    Ok(false)
}
/// Vale para o padrão e para o de chamadas, que podem ser aparelhos diferentes.
pub fn mudar_microfone(mudo: bool) -> Result<()> {
    let en = lista()?;
    for papel in [eConsole, eCommunications] { unsafe { en.GetDefaultAudioEndpoint(eCapture, papel)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?.SetMute(mudo, std::ptr::null())? } }
    Ok(())
}

pub fn usar(id: &str) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let p: IPolicyConfig = CoCreateInstance(&POLITICA, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        for papel in [eConsole, eMultimedia, eCommunications] { p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), papel).ok()? }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::mudou;
    #[test] fn so_conta_o_que_mudou() {
        assert!(mudou(None, (0.5, false)) && mudou(Some((0.5, false)), (0.52, false)) && mudou(Some((0.5, false)), (0.5, true)));
        assert!(!mudou(Some((0.5, false)), (0.501, false)));
    }
}
