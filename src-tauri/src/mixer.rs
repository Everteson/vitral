//! O Mixi dentro do Vitral: o volume de cada app, para onde o som dele vai, os modos, e abaixar a música quando alguém fala.
//! O motor veio do Mixi (github.com/Everteson/mixi, MIT). Os objetos de áudio nascem e morrem em cada chamada, porque não andam entre threads.
#![allow(non_snake_case, non_camel_case_types)]
use std::{collections::{HashMap, HashSet}, ffi::c_void, path::Path, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Win32::{
    Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Foundation::{CloseHandle, LPARAM, S_OK, WPARAM}, Media::Audio::{Endpoints::{IAudioEndpointVolume, IAudioMeterInformation}, *},
    System::{Com::*, Diagnostics::ToolHelp::*, Threading::*, WinRT::RoGetActivationFactory},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::{DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PostThreadMessageW, MSG, WM_HOTKEY, WM_QUIT}},
}};
use crate::{apps::{self, App}, config::Guardada, dock, volume, Resposta};

pub const SISTEMA: &str = "__system";

// ---------- o que a tela vê ----------
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Linha { /** O programa: as várias abas do Chrome são uma linha só. */ pub chave: String, /** Para o ícone. */ pub app: String, pub nome: String, pub volume: f32, pub mudo: bool, /** De 0 a 1, o quanto está saindo agora. */ pub nivel: f32, /** A saída escolhida só para ele. Nada é seguir a do Windows. */ pub mandado: Option<String> }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Saida { pub id: String, pub nome: String, pub tipo: String, pub atual: bool, pub volume: f32, pub mudo: bool, pub nivel: f32, pub apps: Vec<Linha> }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Mic { pub nome: String, pub volume: f32, pub mudo: bool, pub nivel: f32 }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Estado { /** Todas as ligadas, a do Windows primeiro. */ pub saidas: Vec<Saida>, pub mic: Option<Mic> }

// ---------- preferências ----------
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct NoModo { pub chave: String, pub nome: String, pub volume: f32, pub mudo: bool }
/// Um modo da pessoa: os volumes exatos de quando ela guardou.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Modo { pub id: String, pub nome: String, /** Nada é não mexer no geral. */ pub volume: Option<f32>, pub apps: Vec<NoModo> }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Abaixar { pub ligado: bool, /** Para quanto desce, contando o que ela tinha. */ pub nivel: f32, /** "musica", "navegador" (os dois) ou "tudo". */ pub oque: String }
impl Default for Abaixar { fn default() -> Self { Self { ligado: false, nivel: 0.3, oque: "musica".into() } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Regra { pub app: String, pub nome: String, pub modo: String }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Regras { pub ligado: bool, /** Fechou o app, voltam os volumes de antes. */ pub voltar: bool, pub lista: Vec<Regra> }
impl Default for Regras { fn default() -> Self { Self { ligado: false, voltar: true, lista: vec![] } } }
/// Quem escuta o som do PC (LEDs, papel de parede, filtro de microfone) ouve com o volume da própria sessão: abaixar faz parar de reagir.
pub fn protegidos() -> Vec<App> {
    [("halo-studio", "Halo Studio"), ("wallpaper32", "Wallpaper Engine (32)"), ("wallpaper64", "Wallpaper Engine"), ("nvidia broadcast", "NVIDIA Broadcast"), ("signalrgb", "SignalRGB"), ("openrgb", "OpenRGB"), ("obs64", "OBS"), ("voicemeeter", "Voicemeeter"), ("voicemeeterpro", "Voicemeeter Banana"), ("voicemeeter8x64", "Voicemeeter Potato"), ("audiorelay", "AudioRelay"), ("equalizerapo", "Equalizer APO"), ("lghub", "Logitech G HUB"), ("icue", "iCUE")]
        .into_iter().map(|(id, nome)| App { id: id.into(), nome: nome.into() }).collect()
}

const MUSICA: &[&str] = &["spotify", "deezer", "tidal", "vlc", "foobar2000", "aimp", "musicbee", "itunes", "applemusic", "amazon music", "youtube music desktop app"];
const CONVERSA: &[&str] = &["discord", "discordptb", "discordcanary", "ms-teams", "teams", "zoom", "slack", "whatsapp", "whatsapp.root", "telegram", "skype"];
const NAVEGADOR: &[&str] = &["chrome", "msedge", "firefox", "opera", "opera_gx", "brave", "vivaldi", "arc"];
/// Música, conversa, navegador, o resto e os sons do Windows, nesta ordem.
fn tipo(chave: &str) -> usize { if chave == SISTEMA { 4 } else if MUSICA.contains(&chave) { 0 } else if CONVERSA.contains(&chave) { 1 } else if NAVEGADOR.contains(&chave) { 2 } else { 3 } }
struct Pronto { id: &'static str, geral: f32, volumes: [f32; 5], mudos: &'static [usize] }
const PRONTOS: [Pronto; 4] = [
    Pronto { id: "jogo", geral: 0.85, volumes: [0.30, 0.70, 0.10, 0.90, 0.35], mudos: &[] },
    Pronto { id: "foco", geral: 0.60, volumes: [0.45, 0.20, 0.60, 0.30, 0.30], mudos: &[3, 4] },
    Pronto { id: "chamada", geral: 0.75, volumes: [0.12, 0.95, 0.20, 0.25, 0.30], mudos: &[] },
    Pronto { id: "soninho", geral: 0.30, volumes: [0.40, 0.15, 0.25, 0.20, 0.20], mudos: &[4] },
];

// ---------- sessões ----------
struct Sessao { chave: String, pid: u32, saida: String, exe: Option<String>, volume: ISimpleAudioVolume, medidor: Option<IAudioMeterInformation> }
impl Sessao { fn nivel(&self) -> f32 { self.medidor.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.0) } }

fn lista() -> Result<IMMDeviceEnumerator> { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
fn exe_de(pid: u32) -> Option<String> {
    if pid == 0 { return None }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
fn chave_de(exe: &str) -> String { let c = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default(); if c == "steamwebhelper" { "steam".into() } else { c } }
/// Pai e nome de cada processo aberto.
fn processos() -> HashMap<u32, (u32, String)> {
    let mut v = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut tem = Process32FirstW(s, &mut e).is_ok();
        while tem { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len()); v.insert(e.th32ProcessID, (e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase())); tem = Process32NextW(s, &mut e).is_ok(); }
        let _ = CloseHandle(s);
    }
    v
}
/// O WebView2 toca em nome de outro app: quem interessa é quem abriu ele.
fn dono(pid: u32, exe: String) -> String {
    const NAV: &str = "msedgewebview2.exe";
    if !exe.to_lowercase().ends_with(NAV) { return exe }
    static DONOS: Mutex<Option<HashMap<u32, (Instant, String)>>> = Mutex::new(None);
    if let Some((t, e)) = DONOS.lock().unwrap().get_or_insert_default().get(&pid) { if t.elapsed() < Duration::from_secs(30) { return e.clone() } }
    let (p, mut n) = (processos(), pid);
    for _ in 0..6 { match p.get(&n) { Some((pai, nome)) if nome == NAV => n = *pai, _ => break } }
    let e = exe_de(n).unwrap_or(exe);
    let mut d = DONOS.lock().unwrap();
    let d = d.get_or_insert_default();
    d.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(30));
    d.insert(pid, (Instant::now(), e.clone()));
    e
}
unsafe fn da_saida(d: &IMMDevice, com_sistema: bool, v: &mut Vec<Sessao>) -> Result<()> {
    let saida = volume::id_de(d)?;
    let l = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
    for i in 0..l.GetCount()? {
        let Ok(c) = l.GetSession(i) else { continue };
        if c.GetState().unwrap_or(AudioSessionStateExpired) == AudioSessionStateExpired { continue }
        let (Ok(c2), Ok(volume)) = (c.cast::<IAudioSessionControl2>(), c.cast::<ISimpleAudioVolume>()) else { continue };
        let medidor = c.cast::<IAudioMeterInformation>().ok();
        if c2.IsSystemSoundsSession() == S_OK { if com_sistema { v.push(Sessao { chave: SISTEMA.into(), pid: 0, saida: saida.clone(), exe: None, volume, medidor }) } continue }
        let pid = c2.GetProcessId().unwrap_or(0);
        let Some(exe) = exe_de(pid).map(|e| dono(pid, e)) else { continue };
        v.push(Sessao { chave: chave_de(&exe), pid, saida: saida.clone(), exe: Some(exe), volume, medidor });
    }
    Ok(())
}
unsafe fn ligadas(en: &IMMDeviceEnumerator) -> Result<Vec<IMMDevice>> { let c = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?; Ok((0..c.GetCount()?).filter_map(|i| c.Item(i).ok()).collect()) }
/// De todas as saídas: um app mandado para o fone só aparece na do fone. Os sons do Windows vêm só da padrão.
fn sessoes() -> Result<Vec<Sessao>> {
    unsafe {
        let en = lista()?;
        let padrao = en.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| volume::id_de(&d)).unwrap_or_default();
        let mut v = vec![];
        for d in ligadas(&en)? { let sua = volume::id_de(&d).is_ok_and(|i| i == padrao); let _ = da_saida(&d, sua, &mut v); }
        Ok(v)
    }
}

/// Nome e tipo da saída, e nome do programa: não mudam, e a tela lê várias vezes por segundo.
static APARELHOS: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);
static NOMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
unsafe fn aparelho(d: &IMMDevice, id: &str) -> (String, String) {
    if let Some(a) = APARELHOS.lock().unwrap().get_or_insert_default().get(id) { return a.clone() }
    let dados = d.OpenPropertyStore(STGM_READ);
    let nome = dados.as_ref().ok().and_then(|p| p.GetValue(&PKEY_Device_FriendlyName).ok()).map(|v| v.to_string()).unwrap_or_else(|| "Saída de som".into());
    let a = (nome, dados.map_or("volume", |p| volume::tipo(&p)).to_string());
    APARELHOS.lock().unwrap().get_or_insert_default().insert(id.into(), a.clone());
    a
}
fn nome_do(exe: &str) -> String {
    if let Some(n) = NOMES.lock().unwrap().get_or_insert_default().get(exe) { return n.clone() }
    let n = match chave_de(exe).as_str() { "chrome" => "Chrome".into(), "msedge" => "Edge".into(), "discord" | "discordptb" | "discordcanary" => "Discord".into(), "steam" => "Steam".into(), "vlc" => "VLC".into(), "obs64" => "OBS".into(), "wallpaper32" | "wallpaper64" => "Wallpaper Engine".into(), _ => apps::por_alvo(exe).unwrap_or_else(|| apps::do_arquivo(exe)).nome };
    NOMES.lock().unwrap().get_or_insert_default().insert(exe.into(), n.clone());
    n
}

#[tauri::command(async)]
pub fn mixer_ler() -> Resposta<Estado> { ler().map_err(crate::texto) }
fn ler() -> Result<Estado> {
    unsafe {
        let en = lista()?;
        let padrao = en.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| volume::id_de(&d)).unwrap_or_default();
        let mut saidas = vec![];
        for d in ligadas(&en)? {
            let Ok(id) = volume::id_de(&d) else { continue };
            let (nome, tipo) = aparelho(&d, &id);
            let Ok(c) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { continue };
            let mut v = vec![];
            let _ = da_saida(&d, id == padrao, &mut v);
            let mut apps: Vec<Linha> = vec![];
            for s in v {
                let nivel = s.nivel();
                if let Some(l) = apps.iter_mut().find(|l| l.chave == s.chave) { l.nivel = l.nivel.max(nivel); continue }
                apps.push(Linha {
                    app: s.exe.as_ref().map_or(String::new(), |e| apps::por_alvo(e).map_or_else(|| apps::id_do_arquivo(e), |a| a.id)), nome: s.exe.as_ref().map_or("Sons do Windows".into(), |e| nome_do(e)),
                    volume: s.volume.GetMasterVolume().unwrap_or(1.0), mudo: s.volume.GetMute().is_ok_and(|m| m.as_bool()), nivel, mandado: mandado(s.pid), chave: s.chave,
                });
            }
            apps.sort_by_key(|l| (l.chave == SISTEMA, l.nome.to_lowercase()));
            saidas.push(Saida { atual: id == padrao, nome, tipo, volume: c.GetMasterVolumeLevelScalar().unwrap_or(0.0), mudo: c.GetMute().is_ok_and(|m| m.as_bool()), nivel: d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).and_then(|m| m.GetPeakValue()).unwrap_or(0.0), apps, id });
        }
        saidas.sort_by_key(|s| (!s.atual, s.nome.to_lowercase()));
        let mic = en.GetDefaultAudioEndpoint(eCapture, eConsole).ok().and_then(|d| {
            let c = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            Some(Mic { nome: aparelho(&d, &volume::id_de(&d).ok()?).0, volume: c.GetMasterVolumeLevelScalar().ok()?, mudo: c.GetMute().ok()?.as_bool(), nivel: d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).and_then(|m| m.GetPeakValue()).unwrap_or(0.0) })
        });
        Ok(Estado { saidas, mic })
    }
}

// ---------- mexer ----------
#[derive(Deserialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Ordem {
    App { chave: String, /** Só nesta saída. */ saida: Option<String>, volume: Option<f32>, mudo: Option<bool> },
    Saida { id: String, volume: Option<f32>, mudo: Option<bool> },
    /// Passa a ser a do Windows.
    Usar { id: String },
    /// Só este app vai para ela. Nada é voltar a seguir a do Windows.
    Mandar { chave: String, saida: Option<String> },
    Microfone { volume: Option<f32>, mudo: Option<bool> },
    Modo { id: String },
    /// Guarda os volumes de agora com este nome.
    Guardar { nome: String },
}
#[tauri::command(async)]
pub fn mixer_mudar(app: AppHandle, ordem: Ordem) -> Resposta<()> {
    match ordem {
        Ordem::App { chave, saida, volume, mudo } => do_app(&chave, saida.as_deref(), volume, mudo).map(|_| ()),
        Ordem::Saida { id, volume, mudo } => na_saida(&id, volume, mudo),
        Ordem::Usar { id } => volume::usar(&id),
        Ordem::Mandar { chave, saida } => return mandar(&chave, saida.as_deref()),
        Ordem::Microfone { volume, mudo } => no_microfone(volume, mudo),
        Ordem::Modo { id } => return aplicar(&app, &id),
        Ordem::Guardar { nome } => return guardar(&app, &nome),
    }.map_err(crate::texto)
}
/// Quantas sessões ele tinha. Nenhuma quer dizer que o app não está usando o som.
fn do_app(chave: &str, saida: Option<&str>, volume: Option<f32>, mudo: Option<bool>) -> Result<usize> {
    let mut n = 0;
    for s in sessoes()?.into_iter().filter(|s| s.chave == chave && saida.is_none_or(|d| s.saida == d)) { mexer(&s, volume, mudo)?; n += 1 }
    Ok(n)
}
fn mexer(s: &Sessao, volume: Option<f32>, mudo: Option<bool>) -> Result<()> { unsafe { if let Some(v) = volume { s.volume.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null())? } if let Some(m) = mudo { s.volume.SetMute(m, std::ptr::null())? } } Ok(()) }
fn na_saida(id: &str, volume: Option<f32>, mudo: Option<bool>) -> Result<()> {
    unsafe {
        let c = lista()?.GetDevice(&HSTRING::from(id))?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?;
        if let Some(v) = volume { c.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null())? }
        if let Some(m) = mudo { c.SetMute(m, std::ptr::null())? }
    }
    Ok(())
}
fn no_microfone(volume: Option<f32>, mudo: Option<bool>) -> Result<()> {
    if let Some(m) = mudo { volume::mudar_microfone(m)? }
    if let Some(v) = volume { let en = lista()?; for papel in [eConsole, eCommunications] { unsafe { en.GetDefaultAudioEndpoint(eCapture, papel)?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null())? } } }
    Ok(())
}
fn e_protegido(c: &crate::config::Som, chave: &str) -> bool { c.protegidos.iter().any(|p| p.id == chave) }
/// Um modo pronto acerta cada app pelo tipo dele; o da pessoa volta os volumes que ela guardou, e não mexe em mais ninguém.
fn aplicar(app: &AppHandle, id: &str) -> Resposta<()> {
    let c = app.state::<Guardada>().ler().som;
    let v = sessoes().map_err(crate::texto)?;
    let livres = v.iter().filter(|s| !e_protegido(&c, &s.chave));
    if let Some(m) = PRONTOS.iter().find(|m| m.id == id) {
        volume::mudo(false).and_then(|_| volume::mudar(m.geral)).map_err(crate::texto)?;
        for s in livres { let t = tipo(&s.chave); let _ = mexer(s, Some(m.volumes[t]), Some(m.mudos.contains(&t))); }
    } else {
        let m = c.modos.iter().find(|m| m.id == id).ok_or("Esse modo não existe mais.")?;
        if let Some(g) = m.volume { volume::mudo(false).and_then(|_| volume::mudar(g)).map_err(crate::texto)? }
        for s in livres { if let Some(a) = m.apps.iter().find(|a| a.chave == s.chave) { let _ = mexer(s, Some(a.volume), Some(a.mudo)); } }
    }
    Ok(())
}
fn guardar(app: &AppHandle, nome: &str) -> Resposta<()> {
    let nome: String = nome.trim().chars().take(24).collect();
    if nome.is_empty() { return Err("Dê um nome para o modo.".into()) }
    let e = ler().map_err(crate::texto)?;
    let cfg = app.state::<Guardada>();
    let c = cfg.ler().som;
    let mut apps: Vec<NoModo> = vec![];
    for l in e.saidas.iter().flat_map(|s| &s.apps) { if !e_protegido(&c, &l.chave) && !apps.iter().any(|a| a.chave == l.chave) { apps.push(NoModo { chave: l.chave.clone(), nome: l.nome.clone(), volume: l.volume, mudo: l.mudo }) } }
    let mut modos = c.modos;
    let novo = Modo { id: format!("meu-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())), volume: e.saidas.iter().find(|s| s.atual).map(|s| s.volume), apps, nome };
    // O mesmo nome de novo é regravar.
    match modos.iter_mut().find(|m| m.nome.eq_ignore_ascii_case(&novo.nome)) { Some(m) => *m = Modo { id: m.id.clone(), ..novo }, None => modos.push(novo) }
    let nova = cfg.mudar(serde_json::json!({ "som": { "modos": modos } })).map_err(crate::texto)?;
    app.emit("config", nova).map_err(crate::texto)
}

// ---------- para onde vai o som de um app ----------
// Sem caminho público. É a mesma peça interna que as Configurações do Windows e o EarTrumpet usam; a ordem das funções importa.
#[windows_core::interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IDestinos: windows_core::IUnknown {
    fn GetIids(&self, n: *mut u32, v: *mut *mut GUID) -> HRESULT;
    fn GetRuntimeClassName(&self, nome: *mut *mut c_void) -> HRESULT;
    fn GetTrustLevel(&self, n: *mut i32) -> HRESULT;
    fn n1(&self) -> HRESULT; fn n2(&self) -> HRESULT; fn n3(&self) -> HRESULT; fn n4(&self) -> HRESULT; fn n5(&self) -> HRESULT; fn n6(&self) -> HRESULT; fn n7(&self) -> HRESULT; fn n8(&self) -> HRESULT; fn n9(&self) -> HRESULT; fn n10(&self) -> HRESULT;
    fn n11(&self) -> HRESULT; fn n12(&self) -> HRESULT; fn n13(&self) -> HRESULT; fn n14(&self) -> HRESULT; fn n15(&self) -> HRESULT; fn n16(&self) -> HRESULT; fn n17(&self) -> HRESULT; fn n18(&self) -> HRESULT; fn n19(&self) -> HRESULT;
    fn SetPersistedDefaultAudioEndpoint(&self, pid: u32, fluxo: EDataFlow, papel: ERole, aparelho: *mut c_void) -> HRESULT;
    fn GetPersistedDefaultAudioEndpoint(&self, pid: u32, fluxo: EDataFlow, papel: ERole, aparelho: *mut *mut c_void) -> HRESULT;
}
const ANTES: &str = r"\\?\SWD#MMDEVAPI#";
const DEPOIS: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
fn destinos() -> Result<IDestinos> { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); RoGetActivationFactory(h!("Windows.Media.Internal.AudioPolicyConfig")) } }
/// Quase nunca muda, então vale por 2 segundos.
static MANDADOS: Mutex<Option<(Instant, HashMap<u32, Option<String>>)>> = Mutex::new(None);
fn mandado(pid: u32) -> Option<String> {
    if pid == 0 { return None }
    let mut m = MANDADOS.lock().unwrap();
    if m.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(2)) { *m = Some((Instant::now(), HashMap::new())) }
    let v = &mut m.as_mut()?.1;
    v.entry(pid).or_insert_with(|| unsafe {
        let mut p: *mut c_void = std::ptr::null_mut();
        if destinos().ok()?.GetPersistedDefaultAudioEndpoint(pid, eRender, eMultimedia, &mut p).is_err() || p.is_null() { return None }
        // O texto é nosso: virando HSTRING ele se solta sozinho.
        let t = std::mem::transmute::<*mut c_void, HSTRING>(p).to_string();
        Some(t.strip_prefix(ANTES).unwrap_or(&t).strip_suffix(DEPOIS).unwrap_or(&t).to_string()).filter(|i| !i.is_empty())
    }).clone()
}
fn mandar(chave: &str, saida: Option<&str>) -> Resposta<()> {
    let pids: HashSet<u32> = sessoes().map_err(crate::texto)?.into_iter().filter(|s| s.chave == chave && s.pid != 0).map(|s| s.pid).collect();
    if pids.is_empty() { return Err("Esse app não está usando o som agora.".into()) }
    let d = destinos().map_err(crate::texto)?;
    let caminho = saida.map(|i| HSTRING::from(format!("{ANTES}{i}{DEPOIS}")));
    for pid in pids { for papel in [eConsole, eMultimedia] { unsafe { d.SetPersistedDefaultAudioEndpoint(pid, eRender, papel, caminho.as_ref().map_or(std::ptr::null_mut(), |h| std::mem::transmute_copy(h))).ok().map_err(crate::texto)? } } }
    *MANDADOS.lock().unwrap() = None;
    Ok(())
}

// ---------- sozinho: abaixar a música e trocar de modo ----------
/// Acima disso, alguém está falando.
const VOZ: f32 = 0.02;
const SEGURA: Duration = Duration::from_millis(1500);
struct Baixado { antes: f32, posto: f32 }
/// Fora da thread, para dar para devolver tudo ao sair.
static BAIXADOS: Mutex<Option<HashMap<String, Baixado>>> = Mutex::new(None);
/// O próximo volume, ou nada se a pessoa mexeu no meio: aí vale o dela. Desce rápido e volta devagar, para não dar tranco.
fn passo(b: &Baixado, agora: f32, baixar: bool, nivel: f32) -> Option<f32> {
    if (agora - b.posto).abs() > 0.02 { return None }
    let alvo = if baixar { b.antes * nivel.clamp(0.0, 1.0) } else { b.antes };
    Some(if (alvo - b.posto).abs() < 0.01 { alvo } else { b.posto + (alvo - b.posto) * if baixar { 0.55 } else { 0.25 } })
}
fn abaixar(c: &crate::config::Som, v: &[Sessao], falou: &mut Option<Instant>) {
    let a = &c.abaixar;
    if a.ligado && v.iter().any(|s| tipo(&s.chave) == 1 && s.nivel() > VOZ) { *falou = Some(Instant::now()) }
    let baixar = a.ligado && falou.is_some_and(|t| t.elapsed() < SEGURA);
    let mut por: HashMap<&str, Vec<&Sessao>> = HashMap::new();
    for s in v { let t = tipo(&s.chave); if (match a.oque.as_str() { "tudo" => t != 1 && t != 4, "navegador" => t == 0 || t == 2, _ => t == 0 }) && !e_protegido(c, &s.chave) { por.entry(&s.chave).or_default().push(s) } }
    let mut b = BAIXADOS.lock().unwrap();
    let b = b.get_or_insert_default();
    b.retain(|k, _| por.contains_key(k.as_str()));
    for (chave, l) in por {
        let Ok(agora) = (unsafe { l[0].volume.GetMasterVolume() }) else { continue };
        if !b.contains_key(chave) { if !baixar { continue } b.insert(chave.into(), Baixado { antes: agora, posto: agora }); }
        let m = b.get_mut(chave).unwrap();
        match passo(m, agora, baixar, a.nivel) {
            None => { b.remove(chave); }
            Some(novo) => {
                if (novo - m.posto).abs() > f32::EPSILON { for s in &l { let _ = mexer(s, Some(novo), None); } m.posto = novo }
                if !baixar && (m.posto - m.antes).abs() < 0.005 { b.remove(chave); }
            }
        }
    }
}
/// Quem estava abaixado volta. Ao sair, ou ao desligar.
pub fn devolver() { let v: Vec<_> = BAIXADOS.lock().unwrap().get_or_insert_default().drain().collect(); for (k, b) in v { let _ = do_app(&k, None, Some(b.antes), None); } }

/// Os volumes de antes de um modo automático, e a regra que mudou.
struct Antes { regra: String, geral: Option<(f32, bool)>, apps: Vec<(String, f32, bool)> }
fn retrato(regra: &str) -> Option<Antes> { Some(Antes { regra: regra.into(), geral: volume::nivel().ok(), apps: sessoes().ok()?.iter().map(|s| unsafe { (s.chave.clone(), s.volume.GetMasterVolume().unwrap_or(1.0), s.volume.GetMute().is_ok_and(|m| m.as_bool())) }).collect() }) }
fn voltar(a: Antes) {
    if let Some((v, m)) = a.geral { let _ = volume::mudar(v).and_then(|_| volume::mudo(m)); }
    for (chave, v, m) in a.apps { let _ = do_app(&chave, None, Some(v), Some(m)); }
}
/// O que mudou desde a última olhada: quem abriu e quem fechou, só dos que têm regra. Na primeira ninguém "abriu", já estavam lá.
fn trocas(antes: Option<&HashSet<String>>, agora: &HashSet<String>) -> (Vec<String>, Vec<String>) { let Some(a) = antes else { return (vec![], vec![]) }; (agora.difference(a).cloned().collect(), a.difference(agora).cloned().collect()) }

pub fn iniciar(app: AppHandle) {
    acertar(&app);
    let da_ilha = app.clone();
    volume::vigiar(move |v, m| if da_ilha.state::<Guardada>().ler().ilha.volume { mostrar_volume(&da_ilha, v, m) });
    thread::spawn(move || {
        let (mut v, mut falou, mut olhou): (Vec<Sessao>, Option<Instant>, Option<Instant>) = (vec![], None, None);
        let (mut abertos, mut guardado): (Option<HashSet<String>>, Option<Antes>) = (None, None);
        loop {
            let c = app.state::<Guardada>().ler().som;
            let mexendo = c.abaixar.ligado || BAIXADOS.lock().unwrap().as_ref().is_some_and(|b| !b.is_empty());
            if olhou.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
                olhou = Some(Instant::now());
                v = if mexendo { sessoes().unwrap_or_default() } else { vec![] };
                if c.regras.ligado && !c.regras.lista.is_empty() {
                    let agora: HashSet<String> = dock::abertas_com_app().into_iter().map(|(_, a)| a.id).filter(|a| c.regras.lista.iter().any(|r| r.app == *a)).collect();
                    let (abriu, fechou) = trocas(abertos.as_ref(), &agora);
                    if guardado.as_ref().is_some_and(|g| fechou.contains(&g.regra)) { let g = guardado.take().unwrap(); if c.regras.voltar { voltar(g) } }
                    if let Some(r) = c.regras.lista.iter().find(|r| abriu.contains(&r.app)) {
                        if guardado.is_none() { guardado = retrato(&r.app) }
                        if aplicar(&app, &r.modo).is_ok() { avisar(&app, "volume", &nome_do_modo(&c, &r.modo), None, &format!("{} abriu", r.nome)) }
                    }
                    abertos = Some(agora);
                } else { abertos = None; guardado = None }
            }
            if mexendo { abaixar(&c, &v, &mut falou) }
            thread::sleep(Duration::from_millis(if mexendo { 100 } else { 1000 }));
        }
    });
}
fn nome_do_modo(c: &crate::config::Som, id: &str) -> String { format!("Modo {}", match id { "jogo" => "Jogo", "foco" => "Foco", "chamada" => "Chamada", "soninho" => "Soninho", _ => c.modos.iter().find(|m| m.id == id).map_or("", |m| m.nome.as_str()) }) }

// ---------- atalhos ----------
/// O que a ilha mostra por um instante. Sem `valor` é só o texto.
#[derive(Serialize, Clone)]
struct Medidor<'a> { icone: &'a str, nome: &'a str, valor: Option<f32>, texto: &'a str }
pub fn avisar(app: &AppHandle, icone: &str, nome: &str, valor: Option<f32>, texto: &str) { let _ = app.emit_to("ilha", "medidor", Medidor { icone, nome, valor, texto }); }
/// O volume geral na ilha.
fn mostrar_volume(app: &AppHandle, v: f32, mudo: bool) { avisar(app, if mudo || v < 0.005 { "mudo" } else { "volume" }, "Volume", Some(if mudo { 0.0 } else { v }), "") }
/// Tecla do teclado: 1 aumenta, -1 diminui e 0 cala.
pub fn tecla_de_volume(app: &AppHandle, qual: i8) { if let Ok((v, m)) = volume::tecla(qual) { mostrar_volume(app, v, m) } }
static OUVINTE: Mutex<Option<u32>> = Mutex::new(None);
/// Outro programa já usa a combinação.
static OCUPADAS: AtomicBool = AtomicBool::new(false);
const TECLAS: [(VIRTUAL_KEY, bool); 5] = [(VIRTUAL_KEY(b'M' as u16), false), (VK_PRIOR, true), (VK_NEXT, true), (VIRTUAL_KEY(b'O' as u16), false), (VIRTUAL_KEY(b'V' as u16), false)];
#[tauri::command]
pub fn mixer_ocupadas() -> bool { OCUPADAS.load(Relaxed) }
pub fn acertar(app: &AppHandle) {
    let c = app.state::<Guardada>().ler().som;
    if !c.abaixar.ligado { devolver() }
    let mut o = OUVINTE.lock().unwrap();
    match (c.atalhos, *o) {
        (true, None) => {
            let (tx, rx) = std::sync::mpsc::channel();
            let app = app.clone();
            thread::spawn(move || unsafe {
                let mut faltou = false;
                for (i, (k, repete)) in TECLAS.into_iter().enumerate() { faltou |= RegisterHotKey(None, i as i32, MOD_CONTROL | MOD_ALT | if repete { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT }, k.0 as u32).is_err() }
                OCUPADAS.store(faltou, Relaxed);
                let _ = tx.send(GetCurrentThreadId());
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_HOTKEY { apertou(&app, m.wParam.0) } else { DispatchMessageW(&m); } }
                for i in 0..TECLAS.len() { let _ = UnregisterHotKey(None, i as i32); }
                OCUPADAS.store(false, Relaxed);
            });
            *o = rx.recv().ok();
        }
        (false, Some(t)) => { unsafe { let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)); } *o = None }
        _ => {}
    }
}
/// De 5 em 5, parando nos múltiplos de 5.
fn degrau(v: f32, sobe: bool) -> f32 { (((v + if sobe { 0.05 } else { -0.05 }) * 20.0).round() / 20.0).clamp(0.0, 1.0) }
fn apertou(app: &AppHandle, qual: usize) {
    match qual {
        0 => match volume::microfone() { Some(m) => { if volume::mudar_microfone(!m.mudo).is_ok() { avisar(app, if m.mudo { "mic" } else { "micMudo" }, "Microfone", None, if m.mudo { "ligado" } else { "mudo" }) } } None => avisar(app, "micMudo", "Microfone", None, "nenhum ligado") },
        1 | 2 => {
            let sobe = qual == 1;
            let na_frente = unsafe { let mut p = 0; GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut p)); exe_de(p).map(|e| dono(p, e)) };
            let v = na_frente.and_then(|e| { let c = chave_de(&e); Some((nome_do(&e), sessoes().ok()?.into_iter().filter(|s| s.chave == c).collect::<Vec<_>>())) }).filter(|(_, v)| !v.is_empty());
            match v {
                Some((nome, v)) => { let novo = degrau(unsafe { v[0].volume.GetMasterVolume() }.unwrap_or(1.0), sobe); for s in &v { let _ = mexer(s, Some(novo), sobe.then_some(false)); } avisar(app, "volume", &nome, Some(novo), "") }
                // Sem som na tela, vale o geral.
                None => if let Ok((v, _)) = volume::nivel() { let novo = degrau(v, sobe); let _ = volume::mudar(novo); if sobe { let _ = volume::mudo(false); } avisar(app, "volume", "Volume geral", Some(novo), "") },
            }
        }
        3 => if let Ok(s) = volume::ler() { let n = s.saidas.iter().position(|x| x.atual).unwrap_or(0); match s.saidas.get((n + 1) % s.saidas.len().max(1)).filter(|_| s.saidas.len() > 1) { Some(x) => if volume::usar(&x.id).is_ok() { avisar(app, x.tipo, &x.nome, None, "") }, None => avisar(app, "volume", "Só existe esta saída", None, "") } },
        _ => crate::alternar(app, crate::Painel::Mixer, true),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn chaves_e_tipos() { assert_eq!((chave_de(r"C:\a\Spotify.exe").as_str(), chave_de(r"C:\Steam\steamwebhelper.exe").as_str(), tipo("spotify"), tipo("discord"), tipo("chrome"), tipo("valorant"), tipo(SISTEMA)), ("spotify", "steam", 0, 1, 2, 3, 4)); assert_eq!((degrau(0.52, true), degrau(0.0, false), degrau(0.98, true)), (0.55, 0.0, 1.0)); }
    #[test] fn abaixa_e_volta() {
        let mut b = Baixado { antes: 0.8, posto: 0.8 }; for _ in 0..12 { b.posto = passo(&b, b.posto, true, 0.3).unwrap() } assert!((b.posto - 0.24).abs() < 0.011, "{}", b.posto); for _ in 0..30 { b.posto = passo(&b, b.posto, false, 0.3).unwrap() } assert!((b.posto - 0.8).abs() < 0.005, "{}", b.posto);
        assert_eq!(passo(&b, 0.5, true, 0.3), None, "a pessoa mexeu: vale o dela");
    }
    #[test] fn so_conta_quem_abriu_depois() { let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<HashSet<_>>(); assert_eq!(trocas(None, &s(&["a"])), (vec![], vec![])); assert_eq!(trocas(Some(&s(&["a"])), &s(&["b"])), (vec!["b".to_string()], vec!["a".to_string()])); }
    #[test] fn enxerga_os_processos() { let p = processos(); let eu = p.get(&std::process::id()).expect("o próprio teste"); assert!(p.contains_key(&eu.0) || eu.0 != 0); assert_eq!(exe_de(std::process::id()).map(|e| chave_de(&e)), std::env::current_exe().ok().map(|e| chave_de(&e.to_string_lossy()))); }
    /// Só lê o som de agora.
    #[test] #[ignore] fn estado_de_agora() { let e = ler().unwrap(); for s in &e.saidas { eprintln!("{} {} {:.2} {:?}", if s.atual { "*" } else { " " }, s.nome, s.volume, s.apps.iter().map(|a| format!("{} [{}] {:.2} {:?}", a.nome, a.chave, a.volume, a.mandado)).collect::<Vec<_>>()); } eprintln!("{:?}", e.mic); }
}
