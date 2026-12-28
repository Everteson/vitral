//! Os dois lugares que não são pasta de verdade: a Lixeira e a Rede.
//! Na Lixeira cada coisa são dois arquivos: `$Rxxxx` é ela mesma, e `$Ixxxx` diz de onde veio, quando e o tamanho.
use std::path::{Path, PathBuf};
use windows::{core::*, Win32::{Foundation::*, Security::{Authorization::ConvertSidToStringSidW, *}, Storage::FileSystem::*, System::Threading::*, UI::Shell::*}};
use super::{casca, obra::{self, Falha}, pasta::{self, Item}};
use crate::Resposta;

pub const LIXEIRA: &str = "lixeira:";
pub const REDE: &str = "rede:";

fn quem_sou() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        let (mut b, mut n) = (vec![0u64; 32], 0u32);
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n);
        let _ = CloseHandle(t);
        r?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
        let v = s.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        Ok(v)
    }
}
/// A ficha: versão, tamanho, quando foi apagado e o caminho de antes.
fn ficha(b: &[u8]) -> Option<(u64, u64, Vec<u16>)> {
    let n = |i: usize| b.get(i..i + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap()));
    let nome = match n(0)? { 1 => b.get(24..)?, 2 => { let l = u32::from_le_bytes(b.get(24..28)?.try_into().unwrap()) as usize; b.get(28..28 + l.checked_mul(2)?)? } _ => return None };
    let nome: Vec<u16> = nome.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    (!nome.is_empty()).then_some((n(8)?, n(16)?, nome))
}
/// O nome de cada um é o caminho de antes, um zero e onde ele está agora: dois com o mesmo nome continuam sendo dois.
fn da_pasta(p: &Path) -> Vec<Item> {
    let Ok(v) = pasta::varrer(&p.to_string_lossy(), |_| true) else { return vec![] };
    let nome = |i: &Item| String::from_utf16_lossy(&i.nome);
    let coisas: std::collections::HashMap<String, u32> = v.iter().filter_map(|i| Some((nome(i).strip_prefix("$R")?.to_string(), i.atr))).collect();
    v.iter().filter_map(|i| {
        let n = nome(i);
        let r = n.strip_prefix("$I")?;
        let atr = *coisas.get(r)?;
        let (tam, data, de) = ficha(&std::fs::read(p.join(&n)).ok()?)?;
        let agora: Vec<u16> = p.join(format!("$R{r}")).to_string_lossy().encode_utf16().collect();
        // Oculto e ponto de ligação não interessam aqui; pasta interessa.
        Some(Item { nome: de.into_iter().chain([0]).chain(agora).collect(), tam, data, atr: if atr & FILE_ATTRIBUTE_DIRECTORY.0 != 0 { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 }, tag: 0 })
    }).collect()
}
pub fn lixeira() -> Resposta<Vec<Item>> {
    let eu = quem_sou().map_err(|e| e.message())?;
    let discos = unsafe { GetLogicalDrives() };
    Ok((0..26u8).filter(|n| discos & 1 << n != 0).map(|n| format!("{}:\\", (b'A' + n) as char)).filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) } == 3).flat_map(|d| da_pasta(&Path::new(&d).join("$Recycle.Bin").join(&eu))).collect())
}
/// Só o que está mesmo na Lixeira desta pessoa: a tela manda caminhos, e estes comandos apagam de vez.
fn e_da_lixeira(p: &Path, eu: &str) -> bool { let v: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect(); v.len() == 5 && v[2].eq_ignore_ascii_case("$Recycle.Bin") && v[3].eq_ignore_ascii_case(eu) && v[4].starts_with("$R") }
fn conferir(v: &[String]) -> Resposta<Vec<PathBuf>> { let eu = quem_sou().map_err(|e| e.message())?; let v: Vec<PathBuf> = v.iter().map(PathBuf::from).collect(); if v.iter().all(|p| e_da_lixeira(p, &eu)) { Ok(v) } else { Err("Isso não está na Lixeira.".into()) } }
fn ficha_de(p: &Path) -> PathBuf { p.with_file_name(p.file_name().unwrap_or_default().to_string_lossy().replacen("$R", "$I", 1)) }
/// Cada um volta para onde estava. Se o lugar já tem outro com o nome, este ganha um número.
pub fn voltar(v: &[String]) -> Resposta<(Vec<PathBuf>, Vec<Falha>)> {
    let mut falhas = vec![];
    let pares = conferir(v)?.into_iter().filter_map(|p| match std::fs::read(ficha_de(&p)).ok().and_then(|b| ficha(&b)) {
        Some((_, _, n)) => { let de = PathBuf::from(String::from_utf16_lossy(&n)); Some((if obra::atributos(&de).is_some() { obra::nome_livre(&de, false, p.is_dir()) } else { de }, p)) }
        None => { falhas.push(Falha::nova(&p, "Não achei de onde ele veio.")); None }
    }).collect();
    let (voltaram, f) = casca::restaurar(&pares);
    falhas.extend(f);
    Ok((voltaram, falhas))
}
pub fn apagar(v: &[String], c: &obra::Controle) -> Resposta<Vec<Falha>> {
    let v = conferir(v)?;
    let falhas = obra::apagar(&v, c);
    for p in v.iter().filter(|p| obra::atributos(p).is_none()) { let _ = std::fs::remove_file(ficha_de(p)); }
    unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_FLUSHNOWAIT, None, None) }
    Ok(falhas)
}
/// Quem pergunta antes é a tela.
pub fn esvaziar() -> Resposta<()> { unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }.map_err(|e| e.message()) }

// ---------- rede ----------
/// "\\PC", sem a pasta: também não é pasta, e quem sabe o que ele compartilha é o Windows.
pub fn e_computador(c: &str) -> bool { c.strip_prefix("\\\\").is_some_and(|r| { let r = r.trim_end_matches('\\'); !r.is_empty() && !r.contains('\\') && r != "?" && r != "." }) }
pub fn rede(c: &str) -> Resposta<Vec<Item>> {
    let onde = if c == REDE { "shell:NetworkPlacesFolder".to_string() } else { c.trim_end_matches('\\').to_string() };
    casca::numa_sta(move || unsafe {
        let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(onde.as_str()), None)?;
        let e: IEnumShellItems = i.BindToHandler(None, &BHID_EnumItems)?;
        let mut v = vec![];
        loop {
            let mut um = [None];
            if e.Next(&mut um, None).is_err() { break }
            let [Some(x)] = um else { break };
            // Só o que dá para abrir como pasta: roteador e impressora também aparecem ali.
            let Some(p) = casca::texto(x.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).filter(|p| p.starts_with("\\\\")) else { continue };
            let nome = p.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default();
            if !nome.is_empty() { v.push(Item { nome: nome.encode_utf16().collect(), tam: 0, data: 0, atr: FILE_ATTRIBUTE_DIRECTORY.0, tag: 0 }) }
        }
        Ok::<_, Error>(v)
    })?.map_err(|e| pasta::motivo(&e))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_a_ficha() {
        let nome: Vec<u16> = "C:\\x\\ação.txt\0".encode_utf16().collect(); let bytes: Vec<u8> = nome.iter().flat_map(|c| c.to_le_bytes()).collect(); let certo = "C:\\x\\ação.txt".encode_utf16().collect::<Vec<_>>();
        let cabeca = |v: u64| [v.to_le_bytes(), 77u64.to_le_bytes(), 5u64.to_le_bytes()].concat(); let mut dois = cabeca(2); dois.extend((nome.len() as u32).to_le_bytes()); dois.extend(&bytes); assert_eq!(ficha(&dois), Some((77, 5, certo.clone())));
        let mut um = cabeca(1); um.extend(&bytes); um.resize(24 + 520, 0); assert_eq!(ficha(&um), Some((77, 5, certo))); assert_eq!(ficha(&dois[..30]), None); assert_eq!(ficha(b""), None); let mut mentira = cabeca(2); mentira.extend(u32::MAX.to_le_bytes()); assert_eq!(ficha(&mentira), None);
    }
    #[test] fn so_mexe_no_que_e_da_lixeira() { let eu = quem_sou().unwrap(); assert!(eu.starts_with("S-1-5-")); let c = |t: &str| e_da_lixeira(Path::new(t), &eu); assert!(c(&format!("C:\\$Recycle.Bin\\{eu}\\$RABC.txt"))); for t in ["C:\\Windows".into(), format!("C:\\$Recycle.Bin\\{eu}"), format!("C:\\$Recycle.Bin\\{eu}\\$IABC.txt"), "C:\\$Recycle.Bin\\S-1-5-18\\$RABC.txt".into(), format!("C:\\$Recycle.Bin\\{eu}\\$RABC\\dentro"), format!("C:\\$Recycle.Bin\\{eu}\\..\\$RABC")] { assert!(!c(&t), "{t}") } }
    /// Manda dois arquivos de teste para a Lixeira de verdade, traz um de volta e apaga o outro. O resto dela não é tocado.
    #[test] fn vai_volta_e_apaga() {
        // A Lixeira guarda o caminho por extenso, e a pasta temporária pode vir encurtada (`RUNNER~1`).
        let base = std::fs::canonicalize(std::env::temp_dir()).unwrap(); let p = PathBuf::from(base.to_string_lossy().trim_start_matches("\\\\?\\")).join(format!("vitral-lixo-{}", std::process::id())); std::fs::create_dir_all(p.join("pasta")).unwrap(); let (a, b) = (p.join("pasta\\volta.txt"), p.join("some.txt")); std::fs::write(&a, "volto").unwrap(); std::fs::write(&b, "sumo").unwrap(); let nosso = |v: &[Item]| -> Vec<(String, String)> { v.iter().filter_map(|i| { let t = String::from_utf16_lossy(&i.nome); let (de, la) = t.split_once('\0')?; Path::new(de).starts_with(&p).then(|| (de.to_string(), la.to_string())) }).collect() };
        let dele = || -> Vec<String> { let mut v: Vec<String> = lixeira().unwrap().iter().map(|i| String::from_utf16_lossy(&i.nome)).filter(|n| !n.contains("vitral-")).collect(); v.sort(); v }; let antes = dele(); let (foram, f) = casca::lixeira(vec![a.clone(), b.clone()]); assert_eq!((foram.len(), f.len()), (2, 0)); let v = nosso(&lixeira().unwrap()); assert_eq!(v.len(), 2, "{v:?}"); let la = |x: &Path| v.iter().find(|(d, _)| Path::new(d) == x).unwrap().1.clone();
        std::fs::remove_dir_all(p.join("pasta")).unwrap(); let (v1, f) = voltar(&[la(&a)]).unwrap(); assert_eq!((v1, f.len()), (vec![a.clone()], 0)); assert_eq!(std::fs::read_to_string(&a).unwrap(), "volto"); assert!(apagar(&[la(&b)], &Default::default()).unwrap().is_empty()); assert!(nosso(&lixeira().unwrap()).is_empty()); assert!(dele() == antes); assert!(!ficha_de(Path::new(&la(&b))).exists()); assert!(apagar(&[p.to_string_lossy().into_owned()], &Default::default()).is_err() && a.exists()); std::fs::remove_dir_all(&p).unwrap();
    }
    #[test] fn computador_da_rede() { for (t, sim) in [("\\\\PC", true), ("\\\\PC\\", true), ("\\\\PC\\fotos", false), ("C:\\x", false), ("\\\\?\\C:", false), ("\\\\", false)] { assert_eq!(e_computador(t), sim, "{t}") } }
}
