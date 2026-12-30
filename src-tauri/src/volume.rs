//! Volume geral e escolha da saída de som. Veio do Mixi.
// A interface IPolicyConfig precisa dos nomes do Windows (PascalCase).
#![allow(non_snake_case)]
use std::ffi::c_void;
use serde::Serialize;
use windows::{core::*, Win32::{
    Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Foundation::PROPERTYKEY,
    Media::Audio::{Endpoints::IAudioEndpointVolume, *}, System::Com::*,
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
pub fn mudar(v: f32) -> Result<()> { unsafe { controle()?.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()) } }
pub fn mudo(m: bool) -> Result<()> { unsafe { controle()?.SetMute(m, std::ptr::null()) } }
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
