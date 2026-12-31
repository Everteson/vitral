//! O painel de energia: modo do Windows, tempo da tela, manter acordado e desligar mais tarde.
use std::{ffi::c_void, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, OnceLock}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::AppHandle;
use windows::{core::*, Win32::{Foundation::*, System::{LibraryLoader::*, Power::*}}};
use crate::{mixer, pulso, sistema, Resposta};

const EQUILIBRADO: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
const VIDEO: (GUID, GUID) = (GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99), GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e));
const SONO: (GUID, GUID) = (GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20), GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da));
/// Os três modos das Configurações do Windows. Só valem no plano Equilibrado.
const MODOS: [(&str, GUID); 3] = [("economia", GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a)), ("equilibrado", GUID::zeroed()), ("desempenho", GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238))];

#[derive(Serialize, Debug)]
pub struct Plano { pub id: String, pub nome: String, pub atual: bool }
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Bateria { pub nivel: u8, pub carregando: bool, /** Segundos que faltam, quando o Windows sabe. */ pub faltam: Option<u32> }
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    pub bateria: Option<Bateria>,
    /// Vazio quando o plano não tem modos.
    pub modo: &'static str, pub planos: Vec<Plano>,
    /// Em segundos; zero é nunca. Vale para a fonte de agora: tomada ou bateria.
    pub tela: Option<u32>, pub sono: Option<u32>,
    pub acordado: bool, /** Milésimos que faltam; nulo é até a pessoa desligar. */ pub acordado_falta: Option<u64>,
    pub agendado: Option<&'static str>, pub agendado_falta: Option<u64>,
    pub cpu: Option<f32>, pub placa: Option<f32>,
}

fn id(g: &GUID) -> String { format!("{g:?}").to_lowercase() }
fn ativo() -> Option<GUID> {
    unsafe {
        let mut p: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p) != ERROR_SUCCESS || p.is_null() { return None }
        let g = *p; let _ = LocalFree(Some(HLOCAL(p as *mut c_void))); Some(g)
    }
}
fn planos(agora: Option<GUID>) -> Vec<Plano> {
    let mut v = vec![];
    for i in 0..32 {
        let (mut g, mut n) = (GUID::zeroed(), size_of::<GUID>() as u32);
        if unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut GUID as *mut u8), &mut n) } != ERROR_SUCCESS { break }
        let (mut nome, mut n) = ([0u8; 512], 512u32);
        if unsafe { PowerReadFriendlyName(None, Some(&g), None, None, Some(nome.as_mut_ptr()), &mut n) } != ERROR_SUCCESS { continue }
        let t: Vec<u16> = nome[..(n as usize).min(512)].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        v.push(Plano { id: id(&g), nome: String::from_utf16_lossy(&t), atual: Some(g) == agora });
    }
    v
}

// O Windows não documenta a troca do modo, mas é o que a tela dele e a dos fabricantes chamam. Sem ela, o painel só não mostra os modos.
type Ler = unsafe extern "system" fn(*mut GUID) -> u32;
type Por = unsafe extern "system" fn(GUID) -> u32;
fn do_modo() -> Option<(Ler, Por)> {
    static F: OnceLock<Option<(Ler, Por)>> = OnceLock::new();
    *F.get_or_init(|| unsafe {
        let b = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        Some((std::mem::transmute::<unsafe extern "system" fn() -> isize, Ler>(GetProcAddress(b, s!("PowerGetEffectiveOverlayScheme"))?), std::mem::transmute::<unsafe extern "system" fn() -> isize, Por>(GetProcAddress(b, s!("PowerSetActiveOverlayScheme"))?)))
    })
}
fn modo(plano: Option<GUID>) -> &'static str {
    if plano != Some(EQUILIBRADO) { return "" }
    let Some((ler, _)) = do_modo() else { return "" };
    let mut g = GUID::zeroed();
    if unsafe { ler(&mut g) } != 0 { return "" }
    MODOS.iter().find(|m| m.1 == g).map_or("equilibrado", |m| m.0)
}
fn na_bateria() -> bool { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0 }
fn tempo(plano: &GUID, (grupo, qual): &(GUID, GUID), bateria: bool) -> Option<u32> {
    let mut v = 0;
    let r = unsafe { if bateria { WIN32_ERROR(PowerReadDCValueIndex(None, Some(plano), Some(grupo), Some(qual), &mut v)) } else { PowerReadACValueIndex(None, Some(plano), Some(grupo), Some(qual), &mut v) } };
    (r == ERROR_SUCCESS).then_some(v)
}
fn por_tempo((grupo, qual): &(GUID, GUID), segundos: u32) -> Resposta<()> {
    let plano = ativo().ok_or("O Windows não disse qual é o plano.")?;
    let r = unsafe { if na_bateria() { WIN32_ERROR(PowerWriteDCValueIndex(None, &plano, Some(grupo), Some(qual), segundos)) } else { PowerWriteACValueIndex(None, &plano, Some(grupo), Some(qual), segundos) } };
    // Só vale depois de escolher o plano de novo.
    let r = if r == ERROR_SUCCESS { unsafe { PowerSetActiveScheme(None, Some(&plano)) } } else { r };
    if r == ERROR_SUCCESS { Ok(()) } else { Err(Error::from(r).message()) }
}
fn bateria() -> Option<Bateria> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryFlag != 255 && s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some(Bateria { nivel: s.BatteryLifePercent, carregando: s.ACLineStatus == 1, faltam: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime) })
}

// ---------- manter acordado ----------
/// Ligado, e até quando. Sem fim é até a pessoa desligar ou o Vitral sair.
static ACORDADO: Mutex<Option<Option<Instant>>> = Mutex::new(None);
fn acordar(minutos: Option<u32>) {
    *ACORDADO.lock().unwrap() = Some(minutos.map(|m| Instant::now() + Duration::from_secs(m as u64 * 60)));
    static VIVA: AtomicBool = AtomicBool::new(false);
    if VIVA.swap(true, Relaxed) { return }
    // O pedido vale enquanto esta thread viver, então ela fica só segurando.
    thread::spawn(|| {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        loop {
            let mut a = ACORDADO.lock().unwrap();
            if a.is_none_or(|ate| ate.is_some_and(|t| t <= Instant::now())) {
                *a = None; unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
                VIVA.store(false, Relaxed); return;
            }
            drop(a); thread::sleep(Duration::from_millis(500));
        }
    });
}

// ---------- desligar mais tarde ----------
/// O que fazer e quando. Mora no Vitral: fechou o Vitral, o pedido some.
static AGENDADO: Mutex<Option<(&'static str, Instant)>> = Mutex::new(None);
fn agendar(app: &AppHandle, acao: &'static str, minutos: u32) {
    let quando = Instant::now() + Duration::from_secs(minutos as u64 * 60);
    *AGENDADO.lock().unwrap() = Some((acao, quando));
    let app = app.clone();
    thread::spawn(move || {
        let vale = || AGENDADO.lock().unwrap().is_some_and(|a| a.1 == quando);
        let nome = if acao == "suspender" { "Suspende" } else { "Desliga" };
        for (falta, texto) in [(300, "em 5 minutos"), (60, "em 1 minuto"), (10, "em 10 segundos")] {
            if minutos as u64 * 60 <= falta { continue }
            let aviso = quando - Duration::from_secs(falta);
            while Instant::now() < aviso { if !vale() { return } thread::sleep(Duration::from_millis(500)) }
            if !vale() { return }
            mixer::avisar(&app, "energia", nome, None, texto);
        }
        while Instant::now() < quando { if !vale() { return } thread::sleep(Duration::from_millis(200)) }
        let mut a = AGENDADO.lock().unwrap();
        if a.is_none_or(|a| a.1 != quando) { return }
        *a = None; drop(a);
        // O PC dormiu e passou da hora: desligar ao acordar seria um susto.
        if quando.elapsed() < Duration::from_secs(30) { let _ = sistema::energia(acao); }
    });
}
fn falta(t: Instant) -> u64 { t.saturating_duration_since(Instant::now()).as_millis() as u64 }

#[tauri::command(async)]
pub fn plano_ler(g: tauri::State<crate::config::Guardada>) -> Estado {
    let agora = ativo(); let b = na_bateria();
    let (acordado, agendado) = (*ACORDADO.lock().unwrap(), *AGENDADO.lock().unwrap());
    Estado {
        bateria: bateria(), modo: modo(agora), planos: planos(agora),
        tela: agora.and_then(|p| tempo(&p, &VIDEO, b)), sono: agora.and_then(|p| tempo(&p, &SONO, b)),
        acordado: acordado.is_some(), acordado_falta: acordado.flatten().map(falta),
        agendado: agendado.map(|a| a.0), agendado_falta: agendado.map(|a| falta(a.1)),
        cpu: if g.ler().pulso.sensores { pulso::servico::sensores(true).1 } else { None }, placa: pulso::maquina::watts_da_placa(),
    }
}
/// `valor` é o modo, o plano, os segundos ou os minutos, conforme o que está mudando.
#[tauri::command(async)]
pub fn plano_mudar(app: AppHandle, qual: String, valor: String) -> Resposta<()> {
    let numero = || valor.parse::<u32>().map_err(|_| format!("tempo estranho: {valor}"));
    match qual.as_str() {
        "modo" => {
            let g = MODOS.iter().find(|m| m.0 == valor).ok_or("modo desconhecido")?.1;
            let (_, por) = do_modo().ok_or("Este Windows não deixa trocar o modo por aqui.")?;
            match unsafe { por(g) } { 0 => Ok(()), e => Err(Error::from(WIN32_ERROR(e)).message()) }
        }
        "plano" => {
            let p = (0..32).map_while(|i| { let (mut g, mut n) = (GUID::zeroed(), size_of::<GUID>() as u32); (unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut GUID as *mut u8), &mut n) } == ERROR_SUCCESS).then_some(g) }).find(|g| id(g) == valor).ok_or("esse plano não existe mais")?;
            let r = unsafe { PowerSetActiveScheme(None, Some(&p)) }; if r == ERROR_SUCCESS { Ok(()) } else { Err(Error::from(r).message()) }
        }
        "tela" => por_tempo(&VIDEO, numero()?), "sono" => por_tempo(&SONO, numero()?),
        "acordado" => { match valor.as_str() { "nao" => *ACORDADO.lock().unwrap() = None, "sempre" => acordar(None), _ => acordar(Some(numero()?.clamp(1, 1440))) } Ok(()) }
        "desligar" | "suspender" => { if valor == "nao" { *AGENDADO.lock().unwrap() = None } else { agendar(&app, if qual == "suspender" { "suspender" } else { "desligar" }, numero()?.clamp(1, 1440)) } Ok(()) }
        _ => Err(format!("não sei mudar: {qual}")),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_o_windows() {
        let a = ativo().expect("todo Windows tem um plano"); let p = planos(Some(a));
        assert!(p.iter().filter(|p| p.atual).count() == 1 && p.iter().all(|p| !p.nome.is_empty() && p.id.len() == 36), "{p:?}");
        assert!(tempo(&a, &VIDEO, false).is_some() && tempo(&a, &SONO, false).is_some());
        assert!(modo(Some(GUID::zeroed())).is_empty()); println!("{:?} {p:?} tela {:?} sono {:?}", modo(Some(a)), tempo(&a, &VIDEO, false), tempo(&a, &SONO, false));
    }
    #[test] fn fica_acordado_so_enquanto_pedem() {
        acordar(Some(1)); assert!(ACORDADO.lock().unwrap().is_some());
        *ACORDADO.lock().unwrap() = None; thread::sleep(Duration::from_millis(700));
        acordar(None); assert!(ACORDADO.lock().unwrap().is_some_and(|a| a.is_none())); *ACORDADO.lock().unwrap() = None;
    }
}
