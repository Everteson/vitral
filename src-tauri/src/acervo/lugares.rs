//! O que fica na lateral e na página inicial: as pastas da pessoa e os discos.
use std::{path::Path, time::{Duration, Instant}};
use serde::Serialize;
use windows::{core::*, Win32::{Storage::FileSystem::*, System::{Com::*, Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS}, WindowsProgramming::*}, UI::Shell::*}};
use super::{inicio, pasta};
use crate::Resposta;

/// `tipo` é "fixa", "frequente", "nuvem", "disco", "solto" (pendrive), "cd" ou "rede". Só disco tem tamanho.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Lugar { pub caminho: String, pub nome: String, pub tipo: &'static str, pub total: f64, pub livre: f64 }

/// As pastas são as do acesso rápido do Windows. Se ele não responder, ficam as da pessoa.
pub fn ler() -> Vec<Lugar> {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None); }
    let lugar = |caminho, nome, tipo| Lugar { caminho, nome, tipo, total: 0.0, livre: 0.0 };
    let mut v: Vec<Lugar> = inicio::pastas().into_iter().map(|p| lugar(p.caminho, p.nome, if p.fixa { "fixa" } else { "frequente" })).collect();
    if v.is_empty() { v = da_pessoa().into_iter().map(|c| lugar(c.clone(), nome(&c), "fixa")).collect() }
    if let Some(c) = std::env::var("OneDrive").ok().filter(|c| Path::new(c).is_dir()) { v.push(lugar(c.clone(), nome(&c), "nuvem")) }
    v.extend(discos());
    v
}
fn da_pessoa() -> Vec<String> {
    [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos].iter().filter_map(|f| unsafe {
        let p = SHGetKnownFolderPath(f, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }).filter(|p| Path::new(p).is_dir()).collect()
}
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Ramo { caminho: String, nome: String, /** Tem pasta dentro? */ abre: bool }
/// As pastas de dentro, para a árvore da lateral. Saber se cada uma abre custa uma olhada no disco: passou do tempo, a resposta é sim.
pub fn ramos(caminho: &str, ocultos: bool) -> Resposta<Vec<Ramo>> {
    let v = pasta::ordenar(pasta::listar(caminho, ocultos)?.into_iter().filter(|i| i.pasta()).collect(), pasta::Ordem::de("nome"), false);
    let t = Instant::now();
    Ok(v.into_iter().map(|i| {
        let nome = String::from_utf16_lossy(&i.nome);
        let c = Path::new(caminho).join(&nome).to_string_lossy().into_owned();
        Ramo { abre: t.elapsed() > Duration::from_millis(250) || pasta::tem_pasta(&c, ocultos), nome, caminho: c }
    }).collect())
}
/// Como o Windows mostra: "Área de Trabalho", e não "Desktop".
pub fn nome(caminho: &str) -> String {
    let resto = || Path::new(caminho).file_name().map_or(caminho.to_string(), |n| n.to_string_lossy().into_owned());
    // Perguntar por um lugar na rede que sumiu travaria a tela por um minuto.
    if caminho.starts_with("\\\\") { return resto() }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(caminho), None).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).ok().filter(|s| !s.is_empty()).unwrap_or_else(resto)
    }
}
fn discos() -> Vec<Lugar> {
    let quais = unsafe { GetLogicalDrives() };
    (0..26u32).filter(|n| quais >> n & 1 == 1).filter_map(|n| {
        let raiz = format!("{}:\\", (b'A' + n as u8) as char);
        let h = HSTRING::from(&raiz);
        let tipo = match unsafe { GetDriveTypeW(&h) } { DRIVE_FIXED | DRIVE_RAMDISK => "disco", DRIVE_REMOVABLE => "solto", DRIVE_CDROM => "cd", DRIVE_REMOTE => "rede", _ => return None };
        let (mut total, mut livre) = (0u64, 0u64);
        // Leitor de cartão sem cartão não aparece, igual no Windows.
        if tipo != "rede" && unsafe { GetDiskFreeSpaceExW(&h, Some(&mut livre), Some(&mut total), None) }.is_err() { return None }
        let nome = if tipo == "rede" { format!("Rede ({}:)", &raiz[..1]) } else { nome(&raiz) };
        Some(Lugar { caminho: raiz, nome, tipo, total: total as f64, livre: livre as f64 })
    }).collect()
}

#[cfg(test)]
fn numa<T: Send + 'static>(f: fn() -> T) -> T { super::casca::numa_sta(f).unwrap() }
#[cfg(test)]
mod testes {
    #[test]
    fn acha_as_pastas_e_o_disco_do_windows() {
        let v = super::numa(super::ler);
        let c = v.iter().find(|l| l.caminho == "C:\\").unwrap();
        assert!(c.tipo == "disco" && c.total > c.livre && c.livre > 0.0 && c.nome.contains("C:"), "{c:?}");
        assert!(v.iter().filter(|l| l.tipo == "fixa").count() >= 3 && v.iter().all(|l| !l.nome.is_empty()));
        let r = super::ramos("C:\\", false).unwrap();
        assert!(r.iter().any(|r| r.caminho == "C:\\Windows" && r.abre), "{r:?}");
    }
}
