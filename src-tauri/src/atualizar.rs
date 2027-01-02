//! Versão nova: pergunta ao GitHub se saiu, conta na ilha uma vez só, e instala quando a pessoa manda.
//! O instalador só roda se for deste repositório e se os bytes baterem com a conta (SHA-256) que o GitHub publica dele. Nada vai junto na pergunta além da versão do Vitral.
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex}, thread, time::Duration};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::HSTRING, Foundation::Uri, Security::Cryptography::CryptographicBuffer, Web::Http::HttpClient, Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE}};
use crate::{avisos::Aviso, config::Guardada, copiados, vigia, Resposta};

const AQUI: &str = env!("CARGO_PKG_VERSION");
const PERGUNTA: &str = "https://api.github.com/repos/Everteson/vitral/releases/latest";
const DAQUI: &str = "https://github.com/Everteson/vitral/releases/";
/// O número do nosso recado na ilha: abaixo dos da captura, e longe dos do Windows.
pub const RECADO: u32 = 0xEFFF_FFFF;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Nova { pub versao: String, pub notas: String, #[serde(skip)] arquivo: String, #[serde(skip)] conta: String, #[serde(skip)] tamanho: u64 }
#[derive(Clone, Default, Serialize)]
pub struct Estado { aqui: &'static str, nova: Option<Nova>, /** "olhando", "baixando" ou nada. */ fazendo: &'static str, erro: String, /** Já perguntou desde que abriu? */ olhou: bool, /** O portátil não tem o que instalar por cima. */ instalado: bool }
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
static OCUPADO: AtomicBool = AtomicBool::new(false);
fn mudar(app: &AppHandle, f: impl FnOnce(&mut Estado)) { let e = { let mut e = ESTADO.lock().unwrap(); let e = e.get_or_insert_with(inicial); f(e); e.clone() }; let _ = app.emit("atualizar", e); }
fn inicial() -> Estado { Estado { aqui: AQUI, instalado: instalado(), ..Default::default() } }
fn instalado() -> bool { std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("uninstall.exe").is_file())).unwrap_or(false) }

/// Compara por número: 0.10 vem depois de 0.9.
fn partes(v: &str) -> Option<[u32; 3]> { let mut p = v.trim_start_matches('v').split('.').map(|n| n.parse().ok()); let r = [p.next()??, p.next()??, p.next()??]; p.next().is_none().then_some(r) }
/// O que o GitHub respondeu, se for mais novo do que este. Sem o instalador ou sem a conta dele, não serve.
fn escolher(j: &Value, aqui: &str) -> Option<Nova> {
    if j["draft"] == true || j["prerelease"] == true { return None }
    let versao = j["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if partes(&versao)? <= partes(aqui)? { return None }
    let a = j["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n == format!("Vitral_{versao}_x64-setup.exe")))?;
    let (arquivo, conta) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase());
    if !arquivo.starts_with(DAQUI) || conta.len() != 64 { return None }
    Some(Nova { versao, notas: j["body"].as_str().unwrap_or_default().into(), arquivo: arquivo.into(), conta, tamanho: a["size"].as_u64()? })
}
fn cliente() -> windows::core::Result<HttpClient> { let c = HttpClient::new()?; c.DefaultRequestHeaders()?.UserAgent()?.ParseAdd(&HSTRING::from(format!("Vitral/{AQUI}")))?; Ok(c) }
fn sem_rede(_: windows::core::Error) -> String { "Não consegui falar com o GitHub. Veja se a internet está funcionando.".into() }
fn perguntar(aqui: &str) -> Resposta<Option<Nova>> {
    let r = (|| cliente()?.GetStringAsync(&Uri::CreateUri(&PERGUNTA.into())?)?.join())().map_err(sem_rede)?;
    let j: Value = serde_json::from_str(&r.to_string()).map_err(|_| "O GitHub respondeu algo que não entendi. Tente mais tarde.")?;
    Ok(escolher(&j, aqui))
}
fn conta_de(b: &[u8]) -> String { let mut r = [0u8; 32]; if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut r) }.is_err() { return String::new() } r.iter().map(|b| format!("{b:02x}")).collect() }
/// Baixa para a memória, confere e só então grava, numa pasta nova.
fn baixar(n: &Nova) -> Resposta<PathBuf> {
    let b = (|| -> windows::core::Result<Vec<u8>> { let b = cliente()?.GetBufferAsync(&Uri::CreateUri(&n.arquivo.as_str().into())?)?.join()?; let mut v = windows::core::Array::new(); CryptographicBuffer::CopyToByteArray(&b, &mut v)?; Ok(v.to_vec()) })().map_err(sem_rede)?;
    if b.len() as u64 != n.tamanho || conta_de(&b) != n.conta { return Err("O instalador chegou diferente do que o GitHub publicou, então não foi aberto. Tente de novo.".into()) }
    let pasta = std::env::temp_dir().join(format!("Vitral-{}-{}", n.versao, copiados::agora()));
    std::fs::create_dir(&pasta).map_err(|e| e.to_string())?;
    let a = pasta.join(format!("Vitral_{}_x64-setup.exe", n.versao));
    std::fs::write(&a, b).map_err(|e| e.to_string())?;
    Ok(a)
}

/// Uma coisa de cada vez.
fn sozinho<T>(f: impl FnOnce() -> Resposta<T>) -> Resposta<T> { if OCUPADO.swap(true, SeqCst) { return Err("Já estou cuidando disso.".into()) } let r = f(); OCUPADO.store(false, SeqCst); r }
fn olhar(app: &AppHandle) -> Resposta<Option<Nova>> {
    sozinho(|| {
        mudar(app, |e| { e.fazendo = "olhando"; e.erro.clear() });
        let r = perguntar(AQUI);
        mudar(app, |e| { e.fazendo = ""; match &r { Ok(n) => { e.nova = n.clone(); e.olhou = true } Err(x) => e.erro = x.clone() } });
        r
    })
}
fn instalar(app: &AppHandle) -> Resposta<()> {
    let n = ESTADO.lock().unwrap().as_ref().and_then(|e| e.nova.clone()).ok_or("Não há versão nova.")?;
    if !instalado() { return pagina() }
    sozinho(|| {
        mudar(app, |e| { e.fazendo = "baixando"; e.erro.clear() });
        // Só a barra de progresso, sem perguntas. É o instalador que pede para o Vitral sair, com calma, e que abre o novo.
        let r = baixar(&n).and_then(|a| std::process::Command::new(a).args(["/P", "/R", "/UPDATE"]).spawn().map(|_| ()).map_err(|e| format!("O instalador não abriu: {e}")));
        mudar(app, |e| { e.fazendo = ""; if let Err(x) = &r { e.erro = x.clone() } });
        r
    })
}
fn pagina() -> Resposta<()> { use windows::{core::w, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}; unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(format!("{DAQUI}latest")), None, None, SW_SHOWNORMAL); } Ok(()) }

fn recado(app: &AppHandle, titulo: String, texto: &str, acoes: Vec<String>) {
    let _ = app.emit_to("ilha", "recado", Aviso { id: RECADO, app: "Vitral".into(), app_id: String::new(), icone: None, titulo, texto: texto.into(), quando: copiados::agora(), acoes, campo: None, espera: false, importante: false, ..Default::default() });
}
/// Clicaram no recado da ilha. `botao` vazio é o recado em si.
pub fn do_recado(app: &AppHandle, botao: Option<usize>) -> Resposta<()> {
    if botao == Some(0) { if let Err(e) = instalar(app) { recado(app, "Não deu para atualizar".into(), &e, vec![]) } return Ok(()) }
    crate::abrir_config_em(app, "atualizar"); Ok(())
}
pub fn vigiar(app: AppHandle) {
    if cfg!(debug_assertions) { return }
    // O PC acabou de ligar: a internet e a pessoa têm mais o que fazer.
    thread::spawn(move || { thread::sleep(Duration::from_secs(120)); loop {
        if app.state::<Guardada>().ler().atualizar.avisar { if let Ok(Some(n)) = olhar(&app) { avisar(&app, &n) } }
        thread::sleep(Duration::from_secs(8 * 3600));
    } });
}
/// Uma vez por versão. Com jogo na tela ou no não perturbe, espera.
fn avisar(app: &AppHandle, n: &Nova) {
    loop {
        let c = app.state::<Guardada>().ler();
        if !c.atualizar.avisar || c.atualizar.vista == n.versao { return }
        if !vigia::coberta() && !c.ilha.silencio { break }
        thread::sleep(Duration::from_secs(30));
    }
    recado(app, format!("Saiu o Vitral {}", n.versao), "Leva uns segundos e mantém as suas configurações.", vec!["Atualizar".into(), "O que mudou".into()]);
    let _ = app.state::<Guardada>().mudar(json!({ "atualizar": { "vista": n.versao } }));
}

#[tauri::command]
pub fn atualizar_ler() -> Estado { ESTADO.lock().unwrap().get_or_insert_with(inicial).clone() }
#[tauri::command(async)]
pub fn atualizar_olhar(app: AppHandle) { let _ = olhar(&app); }
#[tauri::command(async)]
pub fn atualizar_instalar(app: AppHandle) { let _ = instalar(&app); }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_o_mais_novo() {
        let j = |tag: &str, url: &str, conta: &str| json!({ "tag_name": tag, "body": "oi", "assets": [{ "name": "Vitral_portatil.exe" }, { "name": format!("Vitral_{}_x64-setup.exe", tag.trim_start_matches('v')), "browser_download_url": url, "digest": conta, "size": 9 }] });
        let (bom, conta) = (format!("{DAQUI}download/x.exe"), format!("sha256:{}", "a".repeat(64)));
        assert_eq!(escolher(&j("v0.10.0", &bom, &conta), "0.9.0").unwrap().versao, "0.10.0");
        for (tag, url, c, por) in [("v0.9.0", bom.as_str(), conta.as_str(), "igual"), ("v0.8.9", &bom, &conta, "mais velho"), ("teste", &bom, &conta, "sem número"), ("v1.0.0", "https://outro.com/x.exe", &conta, "de outro lugar"), ("v1.0.0", &bom, "", "sem a conta")] { assert_eq!(escolher(&j(tag, url, c), "0.9.0"), None, "{por}") }
        let mut r = j("v1.0.0", &bom, &conta); r["prerelease"] = true.into(); assert_eq!(escolher(&r, "0.9.0"), None);
    }
    #[test] fn a_conta_confere() { assert_eq!(conta_de(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") }
    /// Baixa a última de verdade e confere, sem abrir. `cargo test atualizar -- --ignored --nocapture`
    #[test] #[ignore] fn a_de_verdade() {
        let mut n = perguntar("0.0.1").unwrap().unwrap(); let a = baixar(&n).unwrap(); println!("{} {} bytes, conferida", n.versao, std::fs::metadata(&a).unwrap().len());
        std::fs::remove_dir_all(a.parent().unwrap()).unwrap(); n.conta = "0".repeat(64); assert!(baixar(&n).unwrap_err().contains("diferente"));
    }
}
