//! O que abre junto com o Windows. Desligar é do jeito do Windows: nada é apagado, e o Gerenciador dele mostra igual.
use std::path::{Path, PathBuf};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Registry::*, SystemInformation::GetSystemTimeAsFileTime, TaskScheduler::*, Variant::VARIANT}}};
use crate::{apps, Resposta};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item { pub id: String, pub nome: String, pub comando: String, pub exe: String, /** Quando o ícone não vem do arquivo. */ pub app: String, pub ligado: bool, /** "registro", "pasta", "tarefa" ou "loja". */ pub origem: &'static str, /** Vale para todas as contas. */ pub do_pc: bool, /** Só administrador muda. */ pub admin: bool, /** O programa não está mais lá. */ pub sumiu: bool }

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APROVADOS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
/// Letra do id, raiz, onde fica a lista e onde fica o ligado ou desligado.
const LUGARES: [(&str, HKEY, &str, &str); 3] = [("u", HKEY_CURRENT_USER, RUN, "Run"), ("p", HKEY_LOCAL_MACHINE, RUN, "Run"), ("q", HKEY_LOCAL_MACHINE, RUN32, "Run32")];

fn textos(raiz: HKEY, chave: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(raiz, &HSTRING::from(chave), None, KEY_READ | KEY_WOW64_64KEY, &mut h) != ERROR_SUCCESS { return v }
        for i in 0.. {
            let (mut n, mut nt, mut b, mut bt, mut tipo) = ([0u16; 512], 512u32, vec![0u16; 4096], 8192u32, 0u32);
            let r = RegEnumValueW(h, i, Some(PWSTR(n.as_mut_ptr())), &mut nt, None, Some(&mut tipo), Some(b.as_mut_ptr() as _), Some(&mut bt));
            if r == ERROR_NO_MORE_ITEMS || i > 500 { break }
            if r != ERROR_SUCCESS || !(tipo == REG_SZ.0 || tipo == REG_EXPAND_SZ.0) { continue }
            v.push((String::from_utf16_lossy(&n[..nt as usize]), String::from_utf16_lossy(&b[..bt as usize / 2]).trim_end_matches('\0').to_string()));
        }
        let _ = RegCloseKey(h);
    }
    v
}
/// 12 bytes: o primeiro par é ligado, ímpar é desligado, e o resto é quando desligaram. Sem nada escrito, está ligado.
fn ligado(raiz: HKEY, onde: &str, nome: &str) -> bool {
    let (mut b, mut n) = ([0u8; 32], 32u32);
    unsafe { RegGetValueW(raiz, &HSTRING::from(format!("{APROVADOS}\\{onde}")), &HSTRING::from(nome), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) != ERROR_SUCCESS || n == 0 || b[0] & 1 == 0 }
}
fn por(raiz: HKEY, onde: &str, nome: &str, sim: bool) -> Resposta<()> {
    let mut b = [0u8; 12];
    b[0] = if sim { 2 } else { 3 };
    if !sim { let t = unsafe { GetSystemTimeAsFileTime() }; b[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes()); b[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes()) }
    match unsafe { RegSetKeyValueW(raiz, &HSTRING::from(format!("{APROVADOS}\\{onde}")), &HSTRING::from(nome), REG_BINARY.0, Some(b.as_ptr() as _), 12) } { ERROR_SUCCESS => Ok(()), ERROR_ACCESS_DENIED => Err(SO_ADMIN.into()), e => Err(e.to_hresult().message()) }
}
/// O programa de dentro de um comando: `"C:\a b\c.exe" -x` ou `C:\a b\c.exe -x`.
fn programa(comando: &str) -> String {
    let c = crate::iniciar::sem_variaveis(comando.trim());
    if let Some(r) = c.strip_prefix('"') { return r.split('"').next().unwrap_or("").into() }
    let m = c.to_lowercase();
    m.find(".exe").map_or_else(|| c.split(' ').next().unwrap_or("").to_string(), |i| c[..i + 4].to_string())
}
fn pastas() -> Vec<(&'static str, HKEY, PathBuf)> {
    let p = |v: &str| std::env::var_os(v).map(|b| PathBuf::from(b).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup"));
    [("a", HKEY_CURRENT_USER, p("APPDATA")), ("b", HKEY_LOCAL_MACHINE, p("ProgramData"))].into_iter().filter_map(|(l, r, c)| Some((l, r, c?))).collect()
}
pub fn ler() -> Vec<Item> {
    let mut v = vec![];
    for (letra, raiz, chave, onde) in LUGARES {
        for (nome, comando) in textos(raiz, chave) {
            let exe = programa(&comando);
            let bonito = if Path::new(&exe).is_file() { apps::do_arquivo(&exe).nome } else { nome.clone() };
            v.push(Item { id: format!("{letra}:{nome}"), sumiu: exe.contains(":\\") && !Path::new(&exe).exists(), ligado: ligado(raiz, onde, &nome), do_pc: raiz == HKEY_LOCAL_MACHINE, admin: raiz == HKEY_LOCAL_MACHINE, origem: "registro", app: String::new(), nome: if bonito.is_empty() { nome } else { bonito }, comando, exe });
        }
    }
    for (letra, raiz, pasta) in pastas() {
        for f in std::fs::read_dir(&pasta).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().is_some_and(|n| !n.eq_ignore_ascii_case("desktop.ini"))) {
            let nome = f.file_name().unwrap().to_string_lossy().into_owned();
            let alvo = apps::alvo_do_atalho(&f).unwrap_or_else(|| f.to_string_lossy().into_owned());
            v.push(Item { id: format!("{letra}:{nome}"), ligado: ligado(raiz, "StartupFolder", &nome), do_pc: raiz == HKEY_LOCAL_MACHINE, admin: raiz == HKEY_LOCAL_MACHINE, origem: "pasta", app: String::new(), sumiu: alvo.contains(":\\") && !Path::new(&alvo).exists(), nome: f.file_stem().unwrap().to_string_lossy().into_owned(), comando: f.to_string_lossy().into_owned(), exe: alvo });
        }
    }
    // A do Vitral é o outro caminho do item dele no registro, que já está na lista e manda nos dois.
    let nossa = format!("t:\\{}", crate::partida::nome_da_tarefa());
    v.extend(tarefas().unwrap_or_default().into_iter().filter(|i| i.id != nossa));
    v.extend(da_loja());
    v.sort_by_key(|i| i.nome.to_lowercase());
    v
}
// ---------- tarefas agendadas ----------
/// É por aqui que abrem os que precisam de administrador, como o RivaTuner. As do próprio Windows, que são dezenas, ficam de fora.
fn agenda() -> Result<ITaskService> { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?; let n = VARIANT::default(); s.Connect(&n, &n, &n, &n)?; Ok(s) } }
fn tarefas() -> Result<Vec<Item>> {
    unsafe fn andar(p: &ITaskFolder, v: &mut Vec<Item>) -> Result<()> {
        // Com as escondidas também.
        let l = p.GetTasks(1)?;
        for i in 1..=l.Count()? { if let Some(x) = l.get_Item(&VARIANT::from(i)).ok().and_then(|t| uma(&t).ok().flatten()) { v.push(x) } }
        let d = p.GetFolders(0)?;
        for i in 1..=d.Count()? { if let Ok(f) = d.get_Item(&VARIANT::from(i)) { if f.Path().is_ok_and(|c| c.to_string() != "\\Microsoft\\Windows") { let _ = andar(&f, v); } } }
        Ok(())
    }
    unsafe fn uma(t: &IRegisteredTask) -> Result<Option<Item>> {
        let d = t.Definition()?;
        let g = d.Triggers()?;
        let mut n = 0;
        g.Count(&mut n)?;
        let mut comeca = false;
        for i in 1..=n { let mut tipo = TASK_TRIGGER_TYPE2::default(); if g.get_Item(i).and_then(|x| x.Type(&mut tipo)).is_ok() && (tipo == TASK_TRIGGER_LOGON || tipo == TASK_TRIGGER_BOOT) { comeca = true } }
        if !comeca { return Ok(None) }
        let (caminho, nome) = (t.Path()?.to_string(), t.Name()?.to_string());
        let (mut exe, mut com) = (BSTR::new(), BSTR::new());
        if let Ok(a) = d.Actions().and_then(|a| a.get_Item(1)).and_then(|a| a.cast::<IExecAction>()) { let _ = a.Path(&mut exe); let _ = a.Arguments(&mut com); }
        let p = d.Principal()?;
        let mut nivel = TASK_RUNLEVEL_TYPE::default();
        let mut quem = BSTR::new();
        let _ = p.RunLevel(&mut nivel); let _ = p.UserId(&mut quem);
        let programa = crate::iniciar::sem_variaveis(exe.to_string().trim().trim_matches('"'));
        let bonito = if Path::new(&programa).is_file() { apps::do_arquivo(&programa).nome } else { nome.clone() };
        // Várias tarefas usam o mesmo programa: o nome dela é que diz qual é qual.
        let nome = if caminho.starts_with("\\Microsoft\\") || bonito.is_empty() { nome } else { bonito };
        let minha = quem.to_string().rsplit('\\').next().is_some_and(|q| std::env::var("USERNAME").is_ok_and(|u| u.eq_ignore_ascii_case(q)));
        Ok(Some(Item { id: format!("t:{caminho}"), nome, comando: format!("{exe} {com}").trim().to_string(), sumiu: programa.contains(":\\") && !Path::new(&programa).exists(), exe: programa, app: String::new(), ligado: t.Enabled()?.as_bool(), origem: "tarefa", do_pc: !minha, admin: !minha || nivel == TASK_RUNLEVEL_HIGHEST }))
    }
    let mut v = vec![];
    unsafe { andar(&agenda()?.GetFolder(&BSTR::from("\\"))?, &mut v)? }
    Ok(v)
}
unsafe fn mudar_tarefa(caminho: &str, sim: bool) -> Resposta<()> {
    agenda().and_then(|s| s.GetFolder(&BSTR::from("\\"))).and_then(|p| p.GetTask(&BSTR::from(caminho))).and_then(|t| t.SetEnabled(VARIANT_BOOL::from(sim))).map_err(|e| if e.code() == E_ACCESSDENIED { SO_ADMIN.into() } else { e.message() })
}

// ---------- apps da loja ----------
const DA_LOJA: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";
fn chaves(chave: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(chave), None, KEY_READ, &mut h) != ERROR_SUCCESS { return v }
        for i in 0..4000 { let (mut n, mut t) = ([0u16; 256], 256u32); if RegEnumKeyExW(h, i, Some(PWSTR(n.as_mut_ptr())), &mut t, None, None, None, None) != ERROR_SUCCESS { break } v.push(String::from_utf16_lossy(&n[..t as usize])) }
        let _ = RegCloseKey(h);
    }
    v
}
/// 2 é ligado, 1 é desligado pela pessoa, 0 é como o app veio, e 3 e 4 são da empresa que administra o PC.
fn estado_da_loja(chave: &str) -> Option<u32> { let (mut e, mut n) = (0u32, 4u32); (unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{DA_LOJA}\\{chave}")), w!("State"), RRF_RT_REG_DWORD, None, Some(&mut e as *mut _ as _), Some(&mut n)) } == ERROR_SUCCESS).then_some(e) }
fn da_loja() -> Vec<Item> {
    let mut v = vec![];
    for p in chaves(DA_LOJA) {
        for t in chaves(&format!("{DA_LOJA}\\{p}")) {
            let Some(e) = estado_da_loja(&format!("{p}\\{t}")) else { continue };
            // Sem app na lista do Iniciar, o pacote já foi desinstalado ou é peça escondida do Windows.
            let Some(a) = apps::da_loja(&p) else { continue };
            v.push(Item { id: format!("l:{p}\\{t}"), nome: a.nome, comando: format!("App da loja, {p}"), exe: String::new(), app: a.id, ligado: matches!(e, 2 | 4), origem: "loja", do_pc: false, admin: false, sumiu: false });
        }
    }
    v
}
fn mudar_da_loja(chave: &str, sim: bool) -> Resposta<()> {
    if estado_da_loja(chave).is_some_and(|e| e > 2) { return Err("A empresa que administra este PC é quem decide este.".into()) }
    let e = if sim { 2u32 } else { 1 };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{DA_LOJA}\\{chave}")), w!("State"), REG_DWORD.0, Some(&e as *const _ as _), 4) }.ok().map_err(|e| e.message())
}

/// O que `mudar` responde quando só um administrador consegue.
pub const SO_ADMIN: &str = "Esse só um administrador muda.";
pub fn mudar(id: &str, sim: bool) -> Resposta<()> {
    // Só o que existe na lista: a tela não escreve em qualquer lugar do registro.
    let i = ler().into_iter().find(|i| i.id == id).ok_or("Esse item não está mais na lista.")?;
    let (letra, nome) = i.id.split_once(':').ok_or("item desconhecido")?;
    if letra == "t" { return unsafe { mudar_tarefa(nome, sim) } }
    if letra == "l" { return mudar_da_loja(nome, sim) }
    if let Some((_, raiz, _, onde)) = LUGARES.iter().find(|l| l.0 == letra) { return por(*raiz, onde, nome, sim) }
    por(if letra == "a" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }, "StartupFolder", nome, sim)
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn acha_o_programa_no_comando() {
        assert_eq!(programa("\"C:\\a b\\c.exe\" -x \"y\""), "C:\\a b\\c.exe");
        assert_eq!(programa("C:\\Program Files\\x\\Y.EXE --min"), "C:\\Program Files\\x\\Y.EXE");
    }
    #[test] fn tarefas_e_loja() {
        let (t, l) = (tarefas().unwrap(), da_loja());
        for i in t.iter().chain(&l) { println!("{} | {} | {} | ligado {} admin {} | {}", i.origem, i.nome, i.id, i.ligado, i.admin, i.exe) }
        assert!(t.iter().all(|i| i.id.starts_with("t:\\") && !i.id.starts_with("t:\\Microsoft\\Windows\\")) && l.iter().all(|i| !i.app.is_empty()));
    }
    #[test] fn liga_e_desliga_um_nosso() {
        // O nome é só deste teste, e sai no fim.
        let n = format!("VitralTeste{}", std::process::id());
        assert!(ligado(HKEY_CURRENT_USER, "Run", &n));
        por(HKEY_CURRENT_USER, "Run", &n, false).unwrap(); let d = ligado(HKEY_CURRENT_USER, "Run", &n);
        por(HKEY_CURRENT_USER, "Run", &n, true).unwrap(); let l = ligado(HKEY_CURRENT_USER, "Run", &n);
        unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{APROVADOS}\\Run")), &HSTRING::from(&n)); }
        assert!(!d && l && mudar("u:nao-existe-mesmo", false).is_err());
    }
}
