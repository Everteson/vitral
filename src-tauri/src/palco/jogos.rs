//! Os jogos instalados, contados pelas próprias lojas nos arquivos que elas deixam no PC. Nada é pedido à internet, e nenhuma conta é usada.
use std::{collections::HashMap, fs, path::{Path, PathBuf}};
use serde::Serialize;
use serde_json::Value;
use windows::{core::{w, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}};
use crate::{acervo::visto, apps};

/// O que a tela recebe. As imagens são endereços que só valem dentro do Vitral.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Jogo {
    pub id: String, pub nome: String, pub loja: &'static str,
    /// O app de onde sai o ícone, quando não há capa.
    pub icone: String,
    pub capa: Option<String>, pub fundo: Option<String>, pub logo: Option<String>, pub deitada: Option<String>,
    pub minutos: Option<u64>, /** Segundos desde 1970. */ pub ultima: Option<u64>,
    pub pasta: String,
    /// Não foi feito para controle.
    pub mouse: bool,
    #[serde(skip)] abrir: Abrir,
}
#[derive(Clone, PartialEq, Debug)]
enum Abrir { Endereco(String), Programa(String, String), App(String) }
impl Default for Abrir { fn default() -> Self { Abrir::App(String::new()) } }

impl Jogo {
    pub fn abrir(&self) -> Result<(), String> {
        let (o, com) = match &self.abrir { Abrir::App(id) => { apps::abrir(id); return Ok(()) } Abrir::Endereco(e) => (e.as_str(), ""), Abrir::Programa(p, a) => (p.as_str(), a.as_str()) };
        let onde = Path::new(o).parent().filter(|_| !com.is_empty() || Path::new(o).is_absolute()).map(|p| HSTRING::from(p.as_os_str()));
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(o), &HSTRING::from(com), onde.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())), SW_SHOWNORMAL) };
        if r.0 as isize > 32 { Ok(()) } else { Err(format!("O Windows não abriu {}.", self.nome)) }
    }
}

/// Todos, sem repetir, do jogado agora para o esquecido. `usos` é o que o próprio Palco abriu, para as lojas que não contam.
pub fn todos(usos: &std::collections::BTreeMap<String, u64>) -> Vec<Jogo> {
    let mut v: Vec<Jogo> = [steam(), riot(), epic(), gog(), xbox()].concat();
    for j in &mut v { j.ultima = j.ultima.max(usos.get(&j.id).copied()).filter(|t| *t > 0) }
    v.sort_by(|a, b| b.ultima.cmp(&a.ultima).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    v
}

// ---------- registro ----------
fn texto(raiz: HKEY, chave: &str, nome: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 600], 1200u32);
    (unsafe { RegGetValueW(raiz, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) } == ERROR_SUCCESS)
        .then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
}
fn filhas(raiz: HKEY, chave: &str) -> Vec<String> {
    let (mut h, mut v) = (HKEY::default(), vec![]);
    unsafe {
        if RegOpenKeyExW(raiz, &HSTRING::from(chave), None, KEY_READ, &mut h) != ERROR_SUCCESS { return v }
        loop {
            let (mut b, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(h, v.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS { break }
            v.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(h);
    }
    v
}

// ---------- Steam ----------
/// O formato de texto da Valve: nomes e valores entre aspas, com grupos entre chaves.
#[derive(PartialEq, Debug)]
enum Vdf { Texto(String), Grupo(Vec<(String, Vdf)>) }
impl Vdf {
    fn ler(t: &str) -> Vdf { Vdf::Grupo(Self::grupo(&mut t.chars(), 0)) }
    fn palavra(c: &mut std::str::Chars) -> Option<Option<String>> {
        loop {
            match c.next()? {
                '"' => { let mut s = String::new(); while let Some(x) = c.next() { match x { '\\' => s.extend(c.next().map(|e| match e { 'n' => '\n', 't' => '\t', e => e })), '"' => break, x => s.push(x) } } return Some(Some(s)) }
                '{' => return Some(None),
                '}' => return None,
                '/' => while c.next().is_some_and(|x| x != '\n') {},
                _ => {}
            }
        }
    }
    fn grupo(c: &mut std::str::Chars, fundo: u32) -> Vec<(String, Vdf)> {
        let mut v = vec![];
        while let Some(Some(nome)) = Self::palavra(c) {
            match Self::palavra(c) { Some(Some(s)) => v.push((nome, Vdf::Texto(s))), Some(None) if fundo < 40 => v.push((nome, Vdf::Grupo(Self::grupo(c, fundo + 1)))), _ => break }
        }
        v
    }
    fn em(&self, nome: &str) -> Option<&Vdf> { match self { Vdf::Grupo(v) => v.iter().find(|(n, _)| n.eq_ignore_ascii_case(nome)).map(|(_, x)| x), _ => None } }
    fn desce(&self, nomes: &[&str]) -> Option<&Vdf> { nomes.iter().try_fold(self, |v, n| v.em(n)) }
    fn dizer(&self, nome: &str) -> Option<&str> { match self.em(nome)? { Vdf::Texto(s) => Some(s), _ => None } }
    fn grupos(&self) -> impl Iterator<Item = (&str, &Vdf)> { match self { Vdf::Grupo(v) => v.as_slice(), _ => &[] }.iter().map(|(n, x)| (n.as_str(), x)) }
}
fn vdf(p: PathBuf) -> Option<Vdf> { fs::read(p).ok().map(|b| Vdf::ler(&String::from_utf8_lossy(&b))) }

/// Peças da Steam que aparecem como jogo sem ser um.
fn e_peca(id: &str, nome: &str) -> bool { matches!(id, "228980" | "431960" | "250820" | "1070560" | "1391110" | "1628350") || ["Proton ", "Steam Linux Runtime", "Steamworks"].iter().any(|c| nome.starts_with(c)) }

fn steam() -> Vec<Jogo> {
    let Some(raiz) = texto(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").map(PathBuf::from) else { return vec![] };
    let tempos = tempos_da_steam(&raiz);
    let Some(l) = vdf(raiz.join("steamapps/libraryfolders.vdf")) else { return vec![] };
    let mut v: Vec<Jogo> = vec![];
    for pasta in l.grupos().next().into_iter().flat_map(|(_, g)| g.grupos()).filter_map(|(_, g)| g.dizer("path")).map(|p| Path::new(p).join("steamapps")) {
        for f in fs::read_dir(&pasta).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("appmanifest_")) && p.extension().is_some_and(|e| e == "acf")) {
            let Some(a) = vdf(f) else { continue };
            let Some(a) = a.em("AppState") else { continue };
            let (Some(id), Some(nome)) = (a.dizer("appid"), a.dizer("name")) else { continue };
            // O quarto sinal do estado quer dizer instalado. Sem ele, ainda está baixando.
            if e_peca(id, nome) || a.dizer("StateFlags").and_then(|s| s.parse::<u32>().ok()).is_some_and(|s| s & 4 == 0) || v.iter().any(|j| j.id == format!("steam:{id}")) { continue }
            let figuras = figuras_da_steam(&raiz.join("appcache/librarycache").join(id));
            let figura = |nomes: &[&str]| nomes.iter().find_map(|n| figuras.get(*n)).map(|p| visto::endereco(p));
            let (minutos, ultima) = tempos.get(id).copied().unwrap_or_default();
            v.push(Jogo {
                id: format!("steam:{id}"), nome: nome.into(), loja: "Steam", capa: figura(&["library_600x900.jpg"]), fundo: figura(&["library_hero.jpg"]), logo: figura(&["logo.png"]), deitada: figura(&["library_header.jpg", "header.jpg"]),
                minutos: Some(minutos).filter(|m| *m > 0), ultima: Some(ultima).filter(|t| *t > 0), pasta: a.dizer("installdir").map(|d| pasta.join("common").join(d).to_string_lossy().into_owned()).unwrap_or_default(),
                abrir: Abrir::Endereco(format!("steam://rungameid/{id}")), ..Default::default()
            });
        }
    }
    v
}
/// As imagens que a Steam já baixou, soltas ou uma pasta adentro, conforme a idade do jogo.
fn figuras_da_steam(p: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    for f in fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()) {
        for f in if f.is_dir() { fs::read_dir(&f).into_iter().flatten().flatten().map(|f| f.path()).collect() } else { vec![f] } { if let Some(n) = f.file_name() { m.entry(n.to_string_lossy().to_lowercase()).or_insert(f.clone()); } }
    }
    m
}
/// Minutos jogados e a última vez. Com mais de uma conta no PC, vale a que mais jogou.
fn tempos_da_steam(raiz: &Path) -> HashMap<String, (u64, u64)> {
    let mut m: HashMap<String, (u64, u64)> = HashMap::new();
    for c in fs::read_dir(raiz.join("userdata")).into_iter().flatten().flatten() {
        let Some(t) = vdf(c.path().join("config/localconfig.vdf")) else { continue };
        for (id, g) in t.desce(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]).into_iter().flat_map(|a| a.grupos()) {
            let n = |q| g.dizer(q).and_then(|s| s.parse().ok()).unwrap_or(0);
            let e = m.entry(id.into()).or_default();
            *e = (e.0.max(n("Playtime")), e.1.max(n("LastPlayed")));
        }
    }
    m
}

// ---------- Riot ----------
fn riot() -> Vec<Jogo> {
    let raiz = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("Riot Games");
    let Some(cliente) = json(&raiz.join("RiotClientInstalls.json")).and_then(|j| ["rc_default", "rc_live"].iter().find_map(|k| j[*k].as_str().filter(|p| Path::new(p).exists()).map(String::from))) else { return vec![] };
    [("league_of_legends", "League of Legends", r"LeagueClient.exe"), ("valorant", "VALORANT", r"live\VALORANT.exe"), ("lion", "2XKO", "")].into_iter().filter_map(|(id, nome, exe)| {
        let t = fs::read_to_string(raiz.join("Metadata").join(format!("{id}.live")).join(format!("{id}.live.product_settings.yaml"))).ok()?;
        let pasta = t.lines().find_map(|l| l.trim().strip_prefix("product_install_full_path:")).map(|p| p.trim().trim_matches('"').replace('/', "\\")).filter(|p| Path::new(p).is_dir())?;
        let exe = Path::new(&pasta).join(exe);
        Some(Jogo { id: format!("riot:{id}"), nome: nome.into(), loja: "Riot", icone: apps::id_do_arquivo(&exe.to_string_lossy()), pasta, mouse: id != "lion", abrir: Abrir::Programa(cliente.replace('/', "\\"), format!("--launch-product={id} --launch-patchline=live")), ..Default::default() })
    }).collect()
}
fn json(p: &Path) -> Option<Value> { serde_json::from_slice(&fs::read(p).ok()?).ok() }

// ---------- Epic ----------
fn epic() -> Vec<Jogo> {
    let p = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    fs::read_dir(p).into_iter().flatten().flatten().filter_map(|f| da_epic(&json(&f.path())?)).collect()
}
fn da_epic(j: &Value) -> Option<Jogo> {
    let t = |k: &str| j[k].as_str().unwrap_or_default().to_string();
    // Expansões e ferramentas vêm na mesma pasta.
    if !j["AppCategories"].as_array()?.iter().any(|c| c == "games") || t("MainGameAppName") != t("AppName") && !t("MainGameAppName").is_empty() { return None }
    let (app, pasta) = (t("AppName"), t("InstallLocation").replace('/', "\\"));
    let exe = Path::new(&pasta).join(t("LaunchExecutable").replace('/', "\\"));
    Some(Jogo { id: format!("epic:{app}"), nome: t("DisplayName"), loja: "Epic", icone: apps::id_do_arquivo(&exe.to_string_lossy()), pasta, abrir: Abrir::Endereco(format!("com.epicgames.launcher://apps/{}%3A{}%3A{app}?action=launch&silent=true", t("CatalogNamespace"), t("CatalogItemId"))), ..Default::default() })
}

// ---------- GOG ----------
fn gog() -> Vec<Jogo> {
    const C: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    filhas(HKEY_LOCAL_MACHINE, C).into_iter().filter_map(|id| {
        let t = |n| texto(HKEY_LOCAL_MACHINE, &format!(r"{C}\{id}"), n);
        let (nome, exe) = (t("gameName")?, t("exe").filter(|e| Path::new(e).exists())?);
        // Expansão diz de quem depende.
        if t("dependsOn").is_some() { return None }
        Some(Jogo { id: format!("gog:{id}"), nome, loja: "GOG", icone: apps::id_do_arquivo(&exe), pasta: t("path").unwrap_or_default(), abrir: Abrir::Programa(exe, t("launchParam").unwrap_or_default()), ..Default::default() })
    }).collect()
}

// ---------- Xbox ----------
fn xbox() -> Vec<Jogo> {
    ('C'..='Z').map(|d| PathBuf::from(format!(r"{d}:\XboxGames"))).filter(|p| p.is_dir()).flat_map(|p| fs::read_dir(p).into_iter().flatten().flatten()).filter_map(|f| {
        let pasta = f.path().join("Content");
        let t = fs::read_to_string(pasta.join("MicrosoftGame.config")).ok()?;
        let nome = f.file_name().to_string_lossy().into_owned();
        let app = apps::da_loja(&format!("{}_", atributo(&t, "Identity", "Name")?)).or_else(|| apps::por_comeco(&nome))?;
        let figura = |k| atributo(&t, "ShellVisuals", k).map(|q| pasta.join(q)).filter(|q| q.exists()).map(|q| visto::endereco(&q));
        Some(Jogo { id: format!("xbox:{}", app.id), nome, loja: "Xbox", icone: app.id.clone(), fundo: figura("SplashScreenImage"), pasta: pasta.to_string_lossy().into_owned(), abrir: Abrir::App(app.id), ..Default::default() })
    }).collect()
}
/// `<Peca Nome="valor">` num XML simples.
fn atributo(t: &str, peca: &str, nome: &str) -> Option<String> {
    let i = t.find(&format!("<{peca}"))?;
    let p = &t[i..i + t[i..].find('>')?];
    let k = p.find(&format!(" {nome}=\"")).or_else(|| p.find(&format!("\n{nome}=\"")))? + nome.len() + 3;
    Some(p[k..k + p[k..].find('"')?].into())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn le_o_texto_da_valve() {
        let v = Vdf::ler("\"Raiz\"\n{\n\t// nota\n\t\"path\"\t\"D:\\\\Jogos\"\n\t\"apps\" { \"10\" { \"Playtime\" \"95\" } \"20\" { } }\n\t\"fim\" \"1\"\n}");
        assert_eq!((v.desce(&["raiz", "APPS", "10"]).unwrap().dizer("playtime"), v.em("Raiz").unwrap().dizer("path"), v.em("Raiz").unwrap().dizer("fim")), (Some("95"), Some(r"D:\Jogos"), Some("1")));
        // Cortado no meio, entrega o que deu para ler.
        assert!(Vdf::ler("\"a\" { \"b\" \"1").em("a").is_some() && Vdf::ler("}}{{\"").em("a").is_none());
    }
    #[test]
    fn so_jogo_da_epic() {
        let j = |c: &str, dono: &str| serde_json::json!({ "AppName": "Abc", "MainGameAppName": dono, "DisplayName": "Um Jogo", "AppCategories": ["public", c], "InstallLocation": "D:/Jogos/Um", "LaunchExecutable": "Um.exe", "CatalogNamespace": "n", "CatalogItemId": "i" });
        assert_eq!(da_epic(&j("games", "Abc")).map(|j| (j.nome, j.abrir)), Some(("Um Jogo".into(), Abrir::Endereco("com.epicgames.launcher://apps/n%3Ai%3AAbc?action=launch&silent=true".into()))));
        assert!(da_epic(&j("addons", "Abc")).is_none() && da_epic(&j("games", "Outro")).is_none());
    }
    #[test]
    fn acha_o_atributo() { assert_eq!((atributo("<Game><Identity Name=\"Um.Dois\" Version=\"1\"/>", "Identity", "Name"), atributo("<Identity Version=\"1\"/>", "Identity", "Name")), (Some("Um.Dois".into()), None)); }
    #[test] #[ignore] fn os_deste_pc() { let t = std::time::Instant::now(); for j in todos(&Default::default()) { println!("{} | {} | {:?} min | ultima {:?} | capa {} fundo {} logo {} | {}", j.loja, j.nome, j.minutos, j.ultima, j.capa.is_some(), j.fundo.is_some(), j.logo.is_some(), j.pasta) } println!("{:?}", t.elapsed()); }
}
