//! Os arquivos recentes e as tarefas de cada app, os mesmos que a barra do Windows mostra no botão direito. Só lê: quem escreve essas listas é o Windows e o próprio app.
//! Os recentes vêm do Windows (`IApplicationDocumentLists`). O que o app escreve, como as pastas do VS Code e a "Nova janela anônima" do navegador, fica num arquivo
//! com o nome tirado de uma conta sobre o nome do app. O formato foi estudado no RustyFiles (MIT) e reescrito aqui.
use std::{path::{Path, PathBuf}, sync::Mutex};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::{E_FAIL, PROPERTYKEY}, System::Com::*, UI::{Shell::{Common::IObjectArray, PropertiesSystem::IPropertyStore, *}, WindowsAndMessaging::*}}};
use crate::{acervo, apps, vigia, Resposta};

#[derive(Clone, PartialEq, Debug, Default)]
struct Alvo { arquivo: String, com: String, onde: String, /** É um documento, e quem abre é o app do menu. */ documento: bool }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Linha { pub nome: String, pub sobre: String, /** O ícone, do jeito que a tela pede. Vazio para tarefa. */ pub icone: String, pub tarefa: bool }
/// O que está na tela agora: ela só devolve a posição, e nunca um comando.
static MOSTRADAS: Mutex<(String, Vec<Alvo>)> = Mutex::new((String::new(), vec![]));
const TITULO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
const RECENTES: usize = 6;
const TAREFAS: usize = 3;

pub fn ler(id: &str) -> Resposta<Vec<Linha>> {
    let id2 = id.to_string();
    let v = acervo::numa_sta(move || unsafe { juntar(&id2) })?;
    let (l, a) = v.into_iter().unzip();
    *MOSTRADAS.lock().unwrap() = (id.into(), a);
    Ok(l)
}
unsafe fn juntar(id: &str) -> Vec<(Linha, Alvo)> {
    let nomes = nomes_de(id);
    let mut v: Vec<(Linha, Alvo)> = nomes.iter().find_map(|n| recentes(n).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    let (dele, tarefas) = nomes.iter().find_map(|n| std::fs::read(arquivo_de(n)?).ok()).map(|b| do_app(&b)).unwrap_or_default();
    // Quem escreve a própria lista (VS Code, navegador) sabe melhor do que o Windows o que é recente ali.
    if !dele.is_empty() { v = dele }
    let mut vistos = std::collections::HashSet::new();
    v.retain(|(_, a)| vistos.insert((a.arquivo.to_lowercase(), a.com.clone())));
    v.truncate(RECENTES);
    v.extend(tarefas.into_iter().take(TAREFAS));
    v
}
/// O app pode estar anotado pelo nome dele no Windows ou pelo caminho do programa.
fn nomes_de(id: &str) -> Vec<String> {
    let mut v = vec![];
    match id.strip_prefix("exe:") { Some(e) => { v.extend(pela_pasta(e)); v.push(e.into()) } None => { v.push(id.into()); if let Some(a) = apps::arquivo_de(id) { v.extend(pela_pasta(&a)); v.push(a) } } }
    v.dedup();
    v
}
/// `C:\Windows\notepad.exe` vira `{F38BF404-…}\notepad.exe`, que é como o Windows anota programa comum.
fn pela_pasta(exe: &str) -> Option<String> {
    [(FOLDERID_ProgramFilesX64, "{6D809377-6AF0-444B-8957-A3773F02200E}"), (FOLDERID_ProgramFilesX86, "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"), (FOLDERID_System, "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"), (FOLDERID_Windows, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}")]
        .iter().find_map(|(f, g)| { let p = acervo::texto(unsafe { SHGetKnownFolderPath(f, KF_FLAG_DEFAULT, None) })?; let r = exe.get(p.len()..)?; (exe.get(..p.len())?.eq_ignore_ascii_case(&p) && r.starts_with('\\')).then(|| format!("{g}{r}")) })
}

// ---------- recentes, pelo Windows ----------
unsafe fn recentes(app: &str) -> Result<Vec<(Linha, Alvo)>> {
    let l: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
    l.SetAppID(&HSTRING::from(app))?;
    let v: IObjectArray = l.GetList(ADLT_RECENT, RECENTES as u32 * 2)?;
    Ok((0..v.GetCount()?).filter_map(|i| {
        if let Ok(s) = v.GetAt::<IShellItem>(i) {
            let c = acervo::texto(s.GetDisplayName(SIGDN_FILESYSPATH))?;
            let p = Path::new(&c);
            // Rede e pendrive podem demorar para responder; na dúvida, mostra.
            if existe_aqui(&c) == Some(false) { return None }
            let pasta = p.is_dir();
            return Some((Linha { nome: p.file_name().map_or(c.clone(), |n| n.to_string_lossy().into_owned()), sobre: c.clone(), icone: icone_de(&c, pasta), tarefa: false }, Alvo { arquivo: c, documento: true, ..Default::default() }))
        }
        v.GetAt::<IShellLinkW>(i).ok().and_then(|l| do_atalho(&l, false))
    }).collect())
}
fn existe_aqui(c: &str) -> Option<bool> { let d = c.get(..3).filter(|d| d.ends_with(":\\"))?; (unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&HSTRING::from(d)) } == 3).then(|| Path::new(c).exists()) }
fn icone_de(c: &str, pasta: bool) -> String { if pasta { "tipo:pasta".into() } else { Path::new(c).extension().map_or("tipo:".into(), |e| format!("tipo:.{}", e.to_string_lossy().to_lowercase())) } }

// ---------- o que o app escreveu ----------
fn arquivo_de(app: &str) -> Option<PathBuf> { Some(Path::new(&std::env::var("APPDATA").ok()?).join("Microsoft\\Windows\\Recent\\CustomDestinations").join(format!("{:x}.customDestinations-ms", conta(app)))) }
/// CRC de 64 bits do nome em maiúsculas, como o Windows faz.
fn conta(app: &str) -> u64 {
    let mut c = u64::MAX;
    for b in app.to_uppercase().encode_utf16().flat_map(|u| u.to_le_bytes()) { c ^= b as u64; for _ in 0..8 { c = if c & 1 != 0 { c >> 1 ^ 0x92C6_4265_D321_39A4 } else { c >> 1 } } }
    c
}
const ATALHO: [u8; 16] = [0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const RODAPE: [u8; 4] = 0xBABF_FBABu32.to_le_bytes();
/// As categorias do app e as tarefas dele, cada atalho ainda em bytes.
fn partir(b: &[u8]) -> (Vec<&[u8]>, Vec<&[u8]>) {
    let (mut dele, mut tarefas, mut i) = (vec![], vec![], 12usize);
    let n = |i: usize, t: usize| b.get(i..i + t).map(|x| x.iter().rev().fold(0u32, |a, c| a << 8 | *c as u32) as usize);
    let quantas = n(4, 4).unwrap_or(0).min(20);
    for _ in 0..quantas {
        let Some(tipo) = n(i, 4) else { break };
        i += 4;
        let para = match tipo { 0 => { let Some(l) = n(i, 2) else { break }; i += 2 + l * 2; &mut dele } 1 => { i += 8; continue } 2 => &mut tarefas, _ => break };
        let Some(q) = n(i, 4) else { break };
        i += 4;
        for _ in 0..q.min(100) {
            if b.get(i..i + 16) != Some(&ATALHO[..]) { return (dele, tarefas) }
            let de = i + 16;
            // O tamanho escrito no atalho não é de confiança: ele vai até o começo do próximo ou o fim da categoria.
            let Some(ate) = (de + 20..b.len().saturating_sub(3)).find(|p| b[*p..].starts_with(&ATALHO) && b.get(p + 16..p + 20) == Some(&[0x4C, 0, 0, 0]) || b[*p..].starts_with(&RODAPE) && (p + 4 >= b.len() || matches!(b.get(p + 4..p + 8), Some([0..=2, 0, 0, 0])))) else { return (dele, tarefas) };
            para.push(&b[de..ate]);
            i = ate;
        }
        if !b[i.min(b.len())..].starts_with(&RODAPE) { break }
        i += 4;
    }
    (dele, tarefas)
}
type Lista = Vec<(Linha, Alvo)>;
fn do_app(b: &[u8]) -> (Lista, Lista) {
    let ler = |v: Vec<&[u8]>, tarefa| v.into_iter().take(20).filter_map(|x| unsafe { let s = SHCreateMemStream(Some(x))?; let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistStream>().ok()?.Load(&s).ok()?; do_atalho(&l, tarefa) }).collect();
    let (d, t) = partir(b);
    (ler(d, false), ler(t, true))
}
unsafe fn do_atalho(l: &IShellLinkW, tarefa: bool) -> Option<(Linha, Alvo)> {
    let le = |f: &dyn Fn(&mut [u16]) -> Result<()>| { let mut b = vec![0u16; 2048]; f(&mut b).ok()?; let n = b.iter().position(|c| *c == 0).unwrap_or(b.len()); Some(String::from_utf16_lossy(&b[..n])).filter(|t| !t.is_empty()) };
    let arquivo = le(&|b| l.GetPath(b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)).map(|a| crate::iniciar::sem_variaveis(&a))?;
    let (com, onde) = (le(&|b| l.GetArguments(b)).unwrap_or_default(), le(&|b| l.GetWorkingDirectory(b)).unwrap_or_default());
    let titulo = l.cast::<IPropertyStore>().and_then(|p| p.GetValue(&TITULO)).map(|v| v.to_string()).ok().filter(|t| !t.is_empty() && !t.starts_with('@'));
    // Sem nome não dá para mostrar. Separador também cai aqui.
    let nome = titulo.or_else(|| le(&|b| l.GetDescription(b)).filter(|t| !t.starts_with('@')))?;
    let sobre = le(&|b| l.GetDescription(b)).filter(|t| !t.starts_with('@') && *t != nome).unwrap_or_default();
    Some((Linha { nome, sobre, icone: if tarefa { String::new() } else { icone_do_recente(&com) }, tarefa }, Alvo { arquivo, com, onde, documento: false }))
}
/// O VS Code guarda "--folder-uri" ou "--file-uri" no pedido.
fn icone_do_recente(com: &str) -> String { if com.contains("--folder-uri") { "tipo:pasta".into() } else { String::new() } }

// ---------- abrir ----------
pub fn abrir(id: &str, qual: usize) -> Resposta<()> {
    let a = { let m = MOSTRADAS.lock().unwrap(); if m.0 != id { return Err("Essa lista mudou. Abra o menu de novo.".into()) } m.1.get(qual).cloned().ok_or("Esse item não existe mais.")? };
    vigia::adiar_foco(900);
    if a.documento && Path::new(&a.arquivo).is_dir() && acervo::assumir(&format!("exe:{}", a.arquivo)) { return Ok(()) }
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    if !a.documento { return executar(&a.arquivo, &a.com, &a.onde) }
    if existe_aqui(&a.arquivo) == Some(false) { return Err("Esse arquivo não existe mais.".into()) }
    // O documento abre no app do menu, que pode não ser o de sempre para aquele tipo.
    match id.strip_prefix("exe:").map(str::to_string).or_else(|| apps::arquivo_de(id)).filter(|e| e.to_lowercase().ends_with(".exe") && !e.to_lowercase().ends_with("\\explorer.exe")) {
        Some(e) => executar(&e, &format!("\"{}\"", a.arquivo), ""),
        None => na_loja(id, &a.arquivo).or_else(|_| executar(&a.arquivo, "", "")),
    }
}
/// App da loja não tem um .exe para chamar. Procura ele na lista do "Abrir com" daquele tipo de arquivo.
fn na_loja(id: &str, arquivo: &str) -> Resposta<()> {
    let (id, arquivo) = (id.to_string(), arquivo.to_string());
    let Some(tipo) = Path::new(&arquivo).extension().map(|e| format!(".{}", e.to_string_lossy())) else { return Err("sem tipo".into()) };
    acervo::numa_sta(move || unsafe {
        let todos = SHAssocEnumHandlers(&HSTRING::from(&tipo), ASSOC_FILTER_NONE)?;
        loop {
            let (mut um, mut n) = ([None], 0);
            todos.Next(&mut um, Some(&mut n))?;
            let Some(h) = um[0].take() else { return Err(E_FAIL.into()) };
            let dele = h.cast::<IObjectWithAppUserModelID>().ok().and_then(|a| acervo::texto(a.GetAppID()));
            if !dele.is_some_and(|d| d.eq_ignore_ascii_case(&id)) { continue }
            let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(&arquivo), None)?;
            return h.Invoke(&i.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)?)
        }
    })?.map_err(|e: Error| e.message())
}
fn executar(arquivo: &str, com: &str, onde: &str) -> Resposta<()> {
    let r = unsafe { ShellExecuteW(None, PCWSTR::null(), &HSTRING::from(arquivo), &HSTRING::from(com), &HSTRING::from(onde), SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err("O Windows não conseguiu abrir.".into()) }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn categoria(tipo: u32, nome: &str, l: &[&[u8]]) -> Vec<u8> { let mut v = tipo.to_le_bytes().to_vec(); if tipo == 0 { let n: Vec<u16> = nome.encode_utf16().collect(); v.extend((n.len() as u16).to_le_bytes()); v.extend(n.iter().flat_map(|c| c.to_le_bytes())) } v.extend((l.len() as u32).to_le_bytes()); for x in l { v.extend(ATALHO); v.extend([0x4C, 0, 0, 0]); v.extend(*x) } v.extend(RODAPE); v }
    #[test] fn separa_o_que_o_app_escreveu() {
        let mut b = [2u32, 3, 0].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>(); let cheio = [7u8; 40]; b.extend(categoria(0, "Pastas", &[&cheio, &[8u8; 30]])); b.extend(1u32.to_le_bytes()); b.extend(2u32.to_le_bytes()); b.extend(RODAPE); b.extend(categoria(2, "", &[&[9u8; 25]]));
        let (d, t) = partir(&b); assert_eq!(d.iter().map(|x| (x.len(), x[4])).collect::<Vec<_>>(), [(44, 7), (34, 8)]); assert_eq!(t.iter().map(|x| (x.len(), x[4])).collect::<Vec<_>>(), [(29, 9)]);
        for n in 0..b.len() { partir(&b[..n]); } partir(&[0xff; 64]);
    }
    /// Contas publicadas: o Explorer e o Bloco de Notas antigo de 64 bits.
    #[test] fn nome_do_arquivo_da_lista() { assert_eq!(format!("{:x}", conta("Microsoft.Windows.Explorer")), "f01b4d95cf55d32a"); assert_eq!(format!("{:x}", conta("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\notepad.exe")), "9b9cdc69c1c24e2b"); }
    /// Abre o Paint com a imagem de VITRAL_IMAGEM: é o caminho dos apps da loja.
    #[test] #[ignore] fn abre_com_o_da_loja() { if let Ok(i) = std::env::var("VITRAL_IMAGEM") { assert_eq!(na_loja("Microsoft.Paint_8wekyb3d8bbwe!App", &i), Ok(())); } }
    /// Só lê e só conta: quantos apps fixados ou instalados têm lista neste PC.
    #[test] #[ignore] fn quantos_tem_lista() { let v = apps::instalados_para_teste(); let com: Vec<(String, usize, usize)> = v.iter().filter_map(|a| { let l = ler(&a.id).ok()?; (!l.is_empty()).then(|| (a.nome.clone(), l.iter().filter(|x| !x.tarefa).count(), l.iter().filter(|x| x.tarefa).count())) }).collect(); eprintln!("{} apps, {} com lista: {com:?}", v.len(), com.len()); assert!(com.len() > 2); }
}
