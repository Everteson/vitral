//! O acesso rápido e os recentes são os do próprio Windows, lidos e escritos nele: o que é fixado ou aberto aqui aparece lá, e o contrário.
//! Pasta muito usada entra sozinha na lista, porque quem conta é o Windows.
use std::path::Path;
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::PROPERTYKEY, System::{Com::*, SystemServices::{SFGAO_FOLDER, SFGAO_STREAM}}, UI::Shell::{PropertiesSystem::PSGetPropertyKeyFromName, *}}};
use super::{obra, casca::{caminho, item, numa_sta, texto, verbo}};
use crate::Resposta;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Pasta { pub caminho: String, pub nome: String, pub fixa: bool }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Recente { caminho: String, nome: String, quando: f64, pasta: bool }
const FREQUENTES: PCWSTR = w!("shell:::{3936E9E4-D92C-4EEE-A85A-BC16D5EA0819}");
const TUDO: PCWSTR = w!("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}");
const ACESSO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac), pid: 16 };

fn cada(onde: PCWSTR, mut f: impl FnMut(IShellItem2)) -> Result<()> {
    unsafe {
        let e: IEnumShellItems = SHCreateItemFromParsingName::<_, _, IShellItem>(onde, None)?.BindToHandler(None, &BHID_EnumItems)?;
        loop { let mut v = [None]; if e.Next(&mut v, None).is_err() { return Ok(()) } let Some(i) = v[0].take() else { return Ok(()) }; if let Ok(i) = i.cast() { f(i) } }
    }
}
fn nome(i: &IShellItem2) -> String { unsafe { texto(i.GetDisplayName(SIGDN_NORMALDISPLAY)) }.unwrap_or_default() }
pub fn pastas() -> Vec<Pasta> {
    let mut v = vec![];
    let mut fixa = PROPERTYKEY::default();
    if let Err(e) = unsafe { PSGetPropertyKeyFromName(w!("System.Home.IsPinned"), &mut fixa) } { eprintln!("acesso rápido: {e}") }
    if let Err(e) = cada(FREQUENTES, |i| if let Some(c) = i.cast().ok().as_ref().and_then(caminho) { v.push(Pasta { nome: nome(&i), caminho: c, fixa: unsafe { i.GetBool(&fixa) }.is_ok_and(|b| b.as_bool()) }) }) { eprintln!("acesso rápido: {e}") }
    v
}
pub fn recentes() -> Vec<Recente> {
    let mut v: Vec<Recente> = vec![];
    if let Err(e) = cada(TUDO, |i| {
        let Some(c) = i.cast().ok().as_ref().and_then(caminho) else { return };
        let pasta = unsafe { i.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.is_ok_and(|a| a & SFGAO_FOLDER == SFGAO_FOLDER && a & SFGAO_STREAM != SFGAO_STREAM);
        // O que já foi apagado não interessa. Na rede não pergunta, porque pode demorar um minuto.
        if pasta || !c.starts_with("\\\\") && obra::atributos(Path::new(&c)).is_none() { return }
        let t = unsafe { i.GetFileTime(&ACESSO) }.map(|t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).unwrap_or(0);
        v.push(Recente { nome: Path::new(&c).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| nome(&i)), caminho: c, quando: (t as f64 / 1e4) - 11_644_473_600_000.0, pasta: false });
    }) { eprintln!("recentes: {e}") }
    v.sort_by(|a, b| b.quando.total_cmp(&a.quando));
    v
}
/// Fixa ou solta do acesso rápido do Windows.
pub fn fixar(c: String, sim: bool) -> Resposta<()> {
    numa_sta(move || {
        if sim { return verbo(&item(Path::new(&c)).map_err(|e| e.message())?, "pintohome").map_err(|e| e.message()) }
        // Só o item da própria lista sabe sair dela.
        let mut r = Ok(());
        cada(FREQUENTES, |i| if let Ok(i) = i.cast::<IShellItem>() { if caminho(&i).is_some_and(|x| x.eq_ignore_ascii_case(&c)) { r = verbo(&i, "unpinfromhome").map_err(|e| e.message()) } }).map_err(|e| e.message())?;
        r
    })?
}
/// Tira um arquivo dos recentes do Windows. O arquivo mesmo fica onde está.
pub fn esquecer(c: String) -> Resposta<()> {
    numa_sta(move || {
        let mut r = Err("Esse já não está nos recentes.".to_string());
        cada(TUDO, |i| if r.is_err() { if let Ok(i) = i.cast::<IShellItem>() { if caminho(&i).is_some_and(|x| x.eq_ignore_ascii_case(&c)) { r = verbo(&i, "remove").map_err(|e| e.message()) } } }).map_err(|e| e.message())?;
        r
    })?
}
/// Conta para o Windows que a pessoa abriu isto. Vale para os recentes, as pastas frequentes e o botão direito dos programas no dock.
pub fn abriu(c: &str, pasta: bool) {
    let c = c.to_string();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if pasta {
            // As pastas frequentes são as que o Explorer anota: vai com o nome dele.
            if let Ok(i) = item(Path::new(&c)) { SHAddToRecentDocs(SHARD_APPIDINFO.0 as u32, Some(&SHARDAPPIDINFO { psi: std::mem::ManuallyDrop::new(Some(i)), pszAppID: w!("Microsoft.Windows.Explorer") } as *const _ as _)) }
        } else { SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(HSTRING::from(&c).as_ptr() as _)) }
        CoUninitialize();
    });
}

#[cfg(test)]
mod testes {
    // Escreve nas listas de verdade do Windows, e limpa no fim: só roda quando pedem (`cargo test listas_do_windows -- --ignored`).
    #[test] #[ignore] fn listas_do_windows() {
        let espera = |f: &dyn Fn() -> bool| { for _ in 0..30 { if f() { return true } std::thread::sleep(std::time::Duration::from_millis(150)) } false };
        let p = std::env::current_dir().unwrap().join("target").join("vitral-listas"); std::fs::create_dir_all(&p).unwrap(); let f = p.join("vitral-visto.txt"); std::fs::write(&f, "x").unwrap(); let (p, f) = (p.to_str().unwrap().to_string(), f.to_str().unwrap().to_string());
        let recente = || super::numa_sta(super::recentes).unwrap().iter().any(|r| r.nome == "vitral-visto.txt"); let fixa = || super::numa_sta(super::pastas).unwrap().iter().find(|l| l.nome == "vitral-listas").map(|l| l.fixa);
        let antes = super::numa_sta(super::pastas).unwrap();
        super::abriu(&f, false); assert!(espera(&recente), "não entrou nos recentes"); super::esquecer(f.clone()).unwrap(); assert!(espera(&|| !recente()), "não saiu dos recentes"); assert!(std::path::Path::new(&f).exists(), "o arquivo sumiu");
        super::fixar(p.clone(), true).unwrap(); let fixou = espera(&|| fixa() == Some(true)); let r = super::fixar(p.clone(), false); let soltou = espera(&|| fixa().is_none()); assert!(fixou && soltou, "fixou {fixou} soltou {soltou} {r:?}"); assert!(std::path::Path::new(&f).exists());
        assert_eq!(antes, super::numa_sta(super::pastas).unwrap()); std::fs::remove_dir_all(&p).unwrap();
    }
    // Só lê: a lista é a de verdade.
    #[test] fn le_o_acesso_rapido() { let (p, r) = super::numa_sta(|| (super::pastas(), super::recentes())).unwrap(); assert!(p.iter().any(|p| p.fixa), "{p:?}"); assert!(p.iter().all(|p| !p.nome.is_empty() && p.caminho.contains(':'))); assert!(r.windows(2).all(|w| w[0].quando >= w[1].quando)); eprintln!("{} pastas, {} fixas, {} recentes", p.len(), p.iter().filter(|p| p.fixa).count(), r.len()) }
}
