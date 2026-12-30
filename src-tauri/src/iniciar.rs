//! O nosso menu Iniciar. A janela nasce escondida e fica pronta, porque menu que demora a abrir irrita; os outros painéis nascem na hora.
use std::{fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, OnceLock}, time::{Duration, SystemTime}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::{core::*, Win32::{Foundation::*, Globalization::LOCALE_USER_DEFAULT, System::{Com::*, Variant::VARIANT}, UI::{Shell::*, WindowsAndMessaging::*}}};
use crate::{apps::{self, App}, beirada::{self, Beira, Lado}, config::Guardada, dock, vigia};

pub const NOME: &str = "iniciar";
const LARGURA: f64 = 640.0;
const ALTURA: f64 = 680.0;
const VAO: f64 = 8.0;
static ABERTO: AtomicBool = AtomicBool::new(false);
/// Pediram para abrir antes de a janela ficar pronta.
static PEDIDO: AtomicBool = AtomicBool::new(false);
static PRONTA: AtomicBool = AtomicBool::new(false);
pub fn aberto() -> bool { ABERTO.load(Relaxed) }
/// Abre na tela do dock em que clicaram. Pela tecla, na principal.
static ONDE: AtomicUsize = AtomicUsize::new(0);
pub fn aberto_em(l: Lado) -> bool { aberto() && ONDE.load(Relaxed) == l.qual() }

/// Cria ou fecha a janela de acordo com as configurações. Pode ser chamada à vontade.
pub fn acertar(app: &AppHandle) {
    let quer = app.state::<Guardada>().ler().iniciar.ligado;
    match (quer, app.get_webview_window(NOME)) {
        (true, None) => crate::abrir_painel(app, NOME, NOME, "Iniciar do Vitral", (LARGURA, ALTURA), |j| j.skip_taskbar(true).always_on_top(true).focused(false)),
        (false, Some(j)) => { fechou(); let _ = j.close(); }
        _ => {}
    }
}
/// A tela carregou e está escutando.
pub fn pronta(app: &AppHandle) { PRONTA.store(true, Relaxed); if PEDIDO.swap(false, Relaxed) { abrir(app) } }
/// A janela deixou de existir.
pub fn fechou() { PRONTA.store(false, Relaxed); ABERTO.store(false, Relaxed) }

pub fn alternar(app: &AppHandle, onde: Lado) {
    // O clique veio do dock, e o vigia já ia devolver o teclado para a janela de antes, o que fecharia o menu.
    vigia::adiar_foco(900);
    let mesma = ONDE.swap(onde.qual(), Relaxed) == onde.qual();
    if aberto() && mesma { esconder(app, true) } else if !mesma || !crate::acabou_de_sair(NOME) { abrir(app) }
}
fn abrir(app: &AppHandle) {
    let Some(j) = app.get_webview_window(NOME).filter(|_| PRONTA.load(Relaxed)) else { PEDIDO.store(true, Relaxed); return acertar(app) };
    if let Err(e) = colocar(app, &j) { eprintln!("iniciar: {e}") }
    ABERTO.store(true, Relaxed);
    // A tela zera a busca, lê os recentes e pede para aparecer.
    let _ = app.emit_to(NOME, "iniciar", true);
}
/// `devolver`: o teclado volta para a janela de antes. Quem abriu um app quer ficar nele.
pub fn esconder(app: &AppHandle, devolver: bool) {
    if !ABERTO.swap(false, Relaxed) { return }
    let Some(j) = app.get_webview_window(NOME) else { return };
    let era = j.hwnd().is_ok_and(|h| unsafe { GetForegroundWindow() } == h);
    let _ = j.hide();
    let _ = app.emit_to(NOME, "iniciar", false);
    // Só devolve o teclado se ele ainda era nosso: quem clicou em outro lugar já escolheu.
    if era && devolver { vigia::voltar_foco() }
}

/// Encostado no dock, do lado de dentro da tela. Sem dock, no meio da beirada de baixo.
fn colocar(app: &AppHandle, j: &WebviewWindow) -> tauri::Result<()> {
    let l = Lado::DOCKS[ONDE.load(Relaxed)];
    let (l, Some(m)) = (if beirada::tela(l).is_some() { l } else { Lado::Dock }, beirada::tela(l).or_else(|| beirada::tela(Lado::Dock))) else { return Ok(()) };
    let (c, e) = (app.state::<Guardada>().ler(), m.escala());
    let area = RECT { top: m.toda.top + ((if c.topo.ligada && l == Lado::Dock { beirada::TOPO } else { 12.0 }) * e) as i32, ..m.util };
    let (x, y, alto) = lugar(area, dock::area_do_dock(l), beirada::beira(l, &c), &c.dock.alinhar, e);
    // Primeiro o lugar: numa tela de outra escala, o Windows refaz o tamanho quando ela chega lá.
    j.set_position(PhysicalPosition::new(x, y))?;
    j.set_size(PhysicalSize::new((LARGURA * e).round() as u32, alto as u32))
}
/// Em pixels da tela: esquerda, topo e altura.
fn lugar(area: RECT, dock: Option<RECT>, beira: Beira, alinhar: &str, e: f64) -> (i32, i32, i32) {
    let px = |v: f64| (v * e).round() as i32;
    let (larg, vao) = (px(LARGURA), px(VAO));
    let dentro = |x: i32| x.clamp(area.left + vao, (area.right - vao - larg).max(area.left + vao));
    let (x, base, inicio) = match (dock, beira) {
        (Some(d), Beira::Esquerda) => (d.right + vao, area.bottom - vao, Some(d.top)),
        (Some(d), Beira::Direita) => (d.left - vao - larg, area.bottom - vao, Some(d.top)),
        (Some(d), _) => (match alinhar { "inicio" => d.left, "fim" => d.right - larg, _ => (d.left + d.right - larg) / 2 }, d.top - vao, None),
        (None, _) => ((area.left + area.right - larg) / 2, area.bottom - px(12.0), None),
    };
    let alto = px(ALTURA).min(base - area.top);
    (dentro(x), inicio.map_or(base - alto, |i| i.clamp(area.top, base - alto)), alto)
}

// ---------- o que ele mostra ----------
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Recente { pub id: String, pub nome: String, pub sobre: String }

/// Quem ainda não escolheu começa com os fixados do Iniciar do Windows, na mesma ordem.
pub fn fixados(app: &AppHandle) -> Vec<App> {
    static PADRAO: OnceLock<Vec<App>> = OnceLock::new();
    if let Some(a) = app.state::<Guardada>().ler().iniciar.apps { return a }
    PADRAO.get_or_init(|| Some(do_windows()).filter(|v| !v.is_empty()).unwrap_or_else(|| dock::fixados(app))).clone()
}
/// O arquivo dos fixados é fechado; o comando de exportar do próprio Windows é o jeito oficial de ler.
fn do_windows() -> Vec<App> {
    const SEM_JANELA: u32 = 0x0800_0000;
    let arquivo = std::env::temp_dir().join(format!("vitral-iniciar-{}.json", std::process::id()));
    let _ = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", "Export-StartLayout -Path $env:VITRAL_SAIDA"]).env("VITRAL_SAIDA", &arquivo).creation_flags(SEM_JANELA).status();
    let t = fs::read_to_string(&arquivo).unwrap_or_default();
    let _ = fs::remove_file(&arquivo);
    ler_exportado(&t).into_iter().filter_map(|f| match f { Fixado::Loja(id) => apps::por_id(&id), Fixado::Atalho(p) => apps::do_atalho(&p) }).take(28).collect()
}
#[derive(PartialEq, Debug)]
enum Fixado { Loja(String), Atalho(PathBuf) }
fn ler_exportado(t: &str) -> Vec<Fixado> {
    let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["pinnedList"].as_array().into_iter().flatten().filter_map(|i| {
        if let Some(id) = i["packagedAppId"].as_str().or(i["desktopAppId"].as_str()) { return Some(Fixado::Loja(id.into())) }
        i["desktopAppLink"].as_str().map(|p| Fixado::Atalho(sem_variaveis(p).into()))
    }).collect()
}
/// `%APPDATA%\x` vira o caminho inteiro.
pub fn sem_variaveis(p: &str) -> String {
    p.split('%').enumerate().map(|(n, s)| if n % 2 == 1 { std::env::var(s).unwrap_or_default() } else { s.into() }).collect()
}

/// Os apps instalados há pouco e, depois deles, os arquivos abertos há pouco.
pub fn recentes(maximo: usize) -> Vec<Recente> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut v: Vec<Recente> = novos().into_iter().take(maximo / 2).collect();
    let pasta = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Recent");
    let mut l: Vec<(SystemTime, PathBuf)> = atalhos(&pasta, 0).into_iter().filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
    l.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    for (quando, p) in l.into_iter().take(40) {
        if v.len() >= maximo { break }
        let Some(alvo) = apps::alvo_do_atalho(&p) else { continue };
        // Pasta de rede desligada travaria a leitura; pasta comum já se abre pelo Explorador.
        if alvo.starts_with("\\\\") || !Path::new(&alvo).is_file() { continue }
        let nome = Path::new(&alvo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if v.iter().all(|r| r.nome != nome) { v.push(Recente { id: apps::id_do_arquivo(&alvo), nome, sobre: ha(quando) }) }
    }
    v
}
fn novos() -> Vec<Recente> {
    const SEMANA: Duration = Duration::from_secs(7 * 86400);
    let mut l: Vec<(SystemTime, PathBuf)> = ["APPDATA", "ProgramData"].into_iter().filter_map(|v| std::env::var(v).ok()).flat_map(|r| atalhos(&PathBuf::from(r).join("Microsoft\\Windows\\Start Menu\\Programs"), 3))
        .filter_map(|p| Some((fs::metadata(&p).ok()?.created().ok()?, p))).filter(|(t, _)| t.elapsed().is_ok_and(|e| e < SEMANA)).collect();
    l.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    let mut v: Vec<Recente> = vec![];
    for (_, p) in l.into_iter().take(12) {
        if let Some(a) = apps::do_atalho(&p).filter(|a| !apps::sobra(a)) { if v.iter().all(|r| r.id != a.id) { v.push(Recente { id: a.id, nome: a.nome, sobre: "Instalado há pouco".into() }) } }
    }
    v
}
pub fn atalhos(pasta: &Path, fundo: u32) -> Vec<PathBuf> {
    let mut v = vec![];
    for f in fs::read_dir(pasta).into_iter().flatten().flatten() {
        let p = f.path();
        if p.is_dir() { if fundo > 0 { v.extend(atalhos(&p, fundo - 1)) } } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { v.push(p) }
    }
    v
}
fn ha(t: SystemTime) -> String {
    let m = t.elapsed().unwrap_or_default().as_secs() / 60;
    match m { 0 => "Agora".into(), 1..=59 => format!("Há {m} min"), 60..=1439 => format!("Há {} h", m / 60), 1440..=2879 => "Ontem".into(), _ => format!("Há {} dias", m / 1440) }
}

// ---------- busca de arquivos ----------
/// Pergunta ao índice do Windows, que já sabe onde está cada arquivo. Pasta fora do índice não aparece.
pub fn arquivos(texto: &str) -> Result<Vec<Recente>> {
    // Com a nossa lista do PC inteiro pronta, ela responde na hora e conhece todas as pastas.
    if crate::indice::pronto() { return Ok(crate::indice::procurar(texto, 8).into_iter().filter_map(|c| { let p = Path::new(&c); Some(Recente { nome: p.file_name()?.to_string_lossy().into_owned(), sobre: p.parent()?.to_string_lossy().into_owned(), id: apps::id_do_arquivo(&c) }) }).collect()) }
    let Some(sql) = consulta(texto) else { return Ok(vec![]) };
    let linhas = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let c: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
        chamar(&c, "Open", &["Provider=Search.CollatorDSO;Extended Properties='Application=Windows';".into()])?;
        let r = IDispatch::try_from(&chamar(&c, "Execute", &[sql.as_str().into()])?)?;
        // Sem resultado, o `GetString` devolve erro em vez de texto vazio.
        let t = chamar(&r, "GetString", &[2i32.into(), (-1i32).into(), "\t".into(), "\n".into(), "".into()]).and_then(|v| BSTR::try_from(&v)).map(|b| b.to_string()).unwrap_or_default();
        let _ = chamar(&c, "Close", &[]);
        t
    };
    let comeco = texto.trim().to_lowercase();
    let mut v: Vec<(u8, Recente)> = linhas.lines().filter_map(|l| {
        let caminho = &caminho_do_indice(l)?;
        if de_programador(caminho) { return None }
        let p = Path::new(caminho);
        let nome = p.file_name()?.to_string_lossy().into_owned();
        Some((perto(&nome.to_lowercase(), &comeco), Recente { id: apps::id_do_arquivo(caminho), nome, sobre: p.parent()?.to_string_lossy().into_owned() }))
    }).collect();
    // A ordem do índice é a dos mais novos, e fica entre os que combinam igual.
    v.sort_by_key(|(longe, _)| *longe);
    Ok(v.into_iter().map(|(_, r)| r).take(6).collect())
}
/// O caminho "bonito" do índice vem traduzido ("C:\\Usuários") e não abre. O endereço vem inteiro: "file:C:/Users/...".
fn caminho_do_indice(linha: &str) -> Option<String> { linha.trim_end_matches('\t').strip_prefix("file:").map(|c| c.replace('/', "\\")).filter(|c| !c.is_empty()) }
/// Pastas que ferramentas enchem sozinhas, com milhares de arquivos que ninguém procura pelo nome.
fn de_programador(caminho: &str) -> bool { let c = caminho.to_lowercase(); ["\\node_modules\\", "\\.git\\", "\\packagecache\\", "\\site-packages\\", "\\target\\", "\\__pycache__\\", "\\.venv\\"].iter().any(|p| c.contains(p)) }
/// 0 começa com o texto, 1 tem uma palavra que começa com ele, 2 só contém.
fn perto(nome: &str, texto: &str) -> u8 {
    if nome.starts_with(texto) { 0 } else if nome.match_indices(texto).any(|(i, _)| nome[..i].chars().next_back().is_some_and(|c| !c.is_alphanumeric())) { 1 } else { 2 }
}
/// Cada palavra precisa estar no nome. Aspas e curingas saem, para o texto da pessoa nunca virar parte do comando.
fn consulta(texto: &str) -> Option<String> {
    let palavras: Vec<String> = texto.split_whitespace().map(|p| p.chars().filter(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '(' | ')')).collect::<String>()).filter(|p: &String| !p.is_empty()).take(6).collect();
    if palavras.iter().map(|p| p.chars().count()).sum::<usize>() < 2 { return None }
    let onde: String = palavras.iter().map(|p| format!(" AND System.FileName LIKE '%{p}%'")).collect();
    // Os dados internos dos programas enchem a lista e não interessam a ninguém.
    let dentro = std::env::var("USERPROFILE").ok().filter(|p| !p.contains('\'')).map_or(String::new(), |p| format!(" AND NOT scope='file:{}/AppData'", p.replace('\\', "/")));
    Some(format!("SELECT TOP 150 System.ItemUrl FROM SystemIndex WHERE scope='file:'{dentro}{onde} AND System.FileExtension <> '.lnk' ORDER BY System.DateModified DESC"))
}
unsafe fn chamar(d: &IDispatch, nome: &str, args: &[VARIANT]) -> Result<VARIANT> {
    let (n, mut id) = (HSTRING::from(nome), 0i32);
    d.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(n.as_ptr()), 1, LOCALE_USER_DEFAULT, &mut id)?;
    // O COM recebe os argumentos de trás para a frente.
    let mut a: Vec<VARIANT> = args.iter().rev().cloned().collect();
    let p = DISPPARAMS { rgvarg: a.as_mut_ptr() as _, cArgs: a.len() as u32, ..Default::default() };
    let mut r = VARIANT::default();
    d.Invoke(id, &GUID::zeroed(), LOCALE_USER_DEFAULT, DISPATCH_METHOD, &p, Some(&mut r as *mut _ as _), None, None)?;
    Ok(r)
}

// ---------- ações ----------
pub fn agir(acao: &str, alvo: &str) -> std::result::Result<(), String> {
    let abrir = |verbo: PCWSTR, o_que: &str, com: Option<&str>| unsafe {
        let (o, c) = (HSTRING::from(o_que), com.map(HSTRING::from));
        ShellExecuteW(None, verbo, &o, c.as_ref().map_or(PCWSTR::null(), |c| PCWSTR(c.as_ptr())), None, SW_SHOWNORMAL);
    };
    match acao {
        "abrir" => apps::abrir(alvo),
        "admin" => abrir(w!("runas"), &apps::arquivo_de(alvo).ok_or("Esse app não abre como administrador.")?, None),
        "local" if apps::arquivo_de(alvo).is_some_and(|a| crate::acervo::mostrar(&a)) => {}
        "local" => abrir(w!("open"), "explorer.exe", Some(&format!("/select,\"{}\"", apps::arquivo_de(alvo).ok_or("Não achei o arquivo desse app.")?))),
        "pagina" if pagina_do_windows(alvo) => abrir(w!("open"), alvo, None),
        "arquivos" if crate::indice::pronto() => crate::acervo::abrir_busca(alvo),
        "arquivos" => { crate::acervo::tomar::deixar(); abrir(w!("open"), &format!("search-ms:query={}", url(alvo)), None) }
        "web" => abrir(w!("open"), &format!("https://www.google.com/search?q={}", url(alvo)), None),
        _ => return Err(format!("ação desconhecida: {acao}")),
    }
    Ok(())
}
fn pagina_do_windows(t: &str) -> bool { t.strip_prefix("ms-settings:").is_some_and(|r| r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) }
fn url(t: &str) -> String { t.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[cfg(test)]
mod testes {
    use super::*;
    const TELA: RECT = RECT { left: 0, top: 52, right: 2560, bottom: 1440 };
    #[test]
    fn encosta_no_dock() {
        let d = RECT { left: 1002, top: 1380, right: 1559, bottom: 1432 };
        assert_eq!(lugar(TELA, Some(d), Beira::Baixo, "centro", 1.0), (960, 692, 680));
        assert_eq!(lugar(TELA, Some(d), Beira::Baixo, "inicio", 1.0).0, 1002);
        assert_eq!(lugar(TELA, Some(RECT { left: 8, right: 60, top: 442, bottom: 999 }), Beira::Esquerda, "centro", 1.0), (68, 442, 680));
        assert_eq!(lugar(TELA, Some(RECT { left: 2500, right: 2552, top: 900, bottom: 1428 }), Beira::Direita, "fim", 1.0), (1852, 752, 680));
        assert_eq!(lugar(TELA, None, Beira::Baixo, "centro", 1.0), (960, 748, 680));
        assert_eq!(lugar(RECT { bottom: 600, right: 1024, ..TELA }, None, Beira::Baixo, "centro", 1.0), (192, 52, 536), "tela baixa encolhe");
    }
    #[test]
    fn le_os_fixados_exportados() {
        std::env::set_var("VITRAL_TESTE", "C:\\x");
        let v = ler_exportado("\u{feff}{\"pinnedList\":[{\"desktopAppLink\":\"%VITRAL_TESTE%\\\\a.lnk\"},{\"packagedAppId\":\"P!App\"},{\"outro\":1}]}");
        assert_eq!(v, [Fixado::Atalho("C:\\x\\a.lnk".into()), Fixado::Loja("P!App".into())]);
        assert!(ler_exportado("quebrado").is_empty());
    }
    #[test]
    fn busca_nao_deixa_passar_comando() {
        let c = consulta("rela' OR 1=1 --%").unwrap();
        assert!(c.contains("'%rela%' AND") && !c.contains("rela'") && c.matches('\'').count() % 2 == 0, "{c}");
        assert_eq!(caminho_do_indice("file:C:/Users/a/b.txt\t").unwrap(), "C:\\Users\\a\\b.txt");
        assert_eq!((perto("calc.txt", "calc"), perto("minha calc", "calc"), perto("localcache", "calc"), perto("ação-calc", "calc")), (0, 1, 2, 1));
        assert!(consulta("a").is_none() && consulta("'%").is_none());
        assert!(pagina_do_windows("ms-settings:network-wifi") && !pagina_do_windows("calc.exe") && !pagina_do_windows("ms-settings:x&y"));
        assert_eq!(url("a b&ç"), "a%20b%26%C3%A7");
    }
    #[test]
    fn indice_do_windows_responde() {
        let t = std::time::Instant::now();
        let v = arquivos("config");
        println!("{} em {:?}: {:?}", v.as_ref().map_or(0, |v| v.len()), t.elapsed(), v.as_ref().err());
        assert!(v.is_ok());
        let t = std::time::Instant::now();
        let r = recentes(6);
        println!("{} recentes em {:?}: {:?}", r.len(), t.elapsed(), r.iter().map(|r| r.sobre.as_str()).collect::<Vec<_>>());
    }
}
