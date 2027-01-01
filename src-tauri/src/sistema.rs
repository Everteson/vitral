//! Uso do PC, perfil do Windows e energia.
use std::{os::windows::process::CommandExt, process::Command, sync::Mutex, thread, time::{Duration, Instant}};
use serde::Serialize;
use windows::{core::*, System::{KnownUserProperties, User, UserPictureSize, UserType, UserAuthenticationStatus}, Win32::{Foundation::FILETIME, Storage::FileSystem::*, System::{Power::SetSuspendState, Shutdown::LockWorkStation, SystemInformation::*, Threading::GetSystemTimes}}};
use crate::musica::ler_imagem;

#[derive(Serialize, Debug)]
pub struct Medida { pub nome: String, pub uso: f32, /** Só do processador, com o modo administrador do Pulso. */ pub graus: Option<f32> }

/// Ocioso e total acumulados desde que o PC ligou; o uso é a diferença entre duas leituras.
static ANTES: Mutex<Option<(Instant, u64, u64)>> = Mutex::new(None);
fn tempos() -> Option<(u64, u64)> {
    let (mut o, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut o), Some(&mut k), Some(&mut u)) }.ok()?;
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    // O tempo de kernel já inclui o ocioso.
    Some((n(o), n(k) + n(u)))
}
fn cpu() -> Option<f32> {
    let mut antes = ANTES.lock().unwrap();
    if antes.is_none_or(|(t, ..)| t.elapsed() > Duration::from_secs(5)) {
        let (o, t) = tempos()?;
        *antes = Some((Instant::now(), o, t));
        thread::sleep(Duration::from_millis(120));
    }
    let ((_, o0, t0), (o, t)) = (antes.take()?, tempos()?);
    *antes = Some((Instant::now(), o, t));
    let total = t.saturating_sub(t0);
    (total > 0).then(|| 1.0 - o.saturating_sub(o0) as f32 / total as f32)
}

/// De 0 a 1.
pub fn ler_processador() -> Option<f32> { cpu().map(|u| u.clamp(0.0, 1.0)) }
pub fn ler(graus: Option<f32>) -> Vec<Medida> {
    let mut v = vec![];
    if let Some(uso) = cpu() { v.push(Medida { nome: "CPU".into(), uso: uso.clamp(0.0, 1.0), graus }) }
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { v.push(Medida { nome: "RAM".into(), uso: m.dwMemoryLoad as f32 / 100.0, graus: None }) }
    let letras = unsafe { GetLogicalDrives() };
    for i in (0..26).filter(|i| letras >> i & 1 == 1) {
        let raiz = HSTRING::from(format!("{}:\\", (b'A' + i as u8) as char));
        const FIXO: u32 = 3;
        let (mut livre, mut total) = (0u64, 0u64);
        if unsafe { GetDriveTypeW(&raiz) } == FIXO && unsafe { GetDiskFreeSpaceExW(&raiz, None, Some(&mut total), Some(&mut livre)) }.is_ok() && total > 0 {
            v.push(Medida { nome: format!("{}:", (b'A' + i as u8) as char), uso: 1.0 - livre as f32 / total as f32, graus: None });
        }
    }
    v
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Perfil { pub nome: String, pub foto: Option<String>, pub ligado_ms: u64 }

/// Nome e foto da conta do Windows. Só para a tela: não são gravados nem enviados.
pub fn perfil() -> Perfil {
    let conta = User::FindAllAsyncByTypeAndStatus(UserType::LocalUser, UserAuthenticationStatus::LocallyAuthenticated).and_then(|a| a.join()).and_then(|l| l.GetAt(0)).ok();
    let prop = |c: &User, p: Result<HSTRING>| c.GetPropertyAsync(&p?)?.join()?.cast::<windows::Foundation::IPropertyValue>()?.GetString();
    let nome = conta.as_ref().and_then(|c| [KnownUserProperties::FirstName(), KnownUserProperties::DisplayName()].into_iter().find_map(|p| prop(c, p).ok().map(|s| s.to_string()).filter(|s| !s.trim().is_empty())));
    let foto = conta.and_then(|c| c.GetPictureAsync(UserPictureSize::Size208x208).and_then(|a| a.join()).and_then(|r| ler_imagem(&r)).ok());
    Perfil { nome: nome.or_else(|| std::env::var("USERNAME").ok()).unwrap_or_default(), foto, ligado_ms: unsafe { GetTickCount64() } }
}

/// Sem forçar: quem tiver trabalho aberto ainda é perguntado pelo próprio programa.
pub fn energia(acao: &str) -> std::result::Result<(), String> {
    const SEM_JANELA: u32 = 0x0800_0000;
    let desligar = |modo: &str| Command::new("shutdown").args([modo, "/t", "0"]).creation_flags(SEM_JANELA).spawn().map(|_| ()).map_err(|e| e.to_string());
    match acao {
        "bloquear" => unsafe { LockWorkStation() }.map_err(|e| e.message()),
        "suspender" => { unsafe { let _ = SetSuspendState(false, false, false); } Ok(()) }
        "reiniciar" => desligar("/r"),
        "desligar" => desligar("/s"),
        _ => Err(format!("ação desconhecida: {acao}")),
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn leituras_fazem_sentido() {
        let v = super::ler(None);
        assert!(v.iter().any(|m| m.nome == "RAM") && v.iter().any(|m| m.nome == "C:"));
        assert!(v.iter().all(|m| (0.0..=1.0).contains(&m.uso)), "{v:?}");
        assert!(super::energia("explodir").is_err());
    }
}
