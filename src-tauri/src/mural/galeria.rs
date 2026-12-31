//! O que dá para pôr de papel de parede: os vídeos do Wallpaper Engine que a pessoa já baixou, e os das pastas dela. Aqui só se lê.
use std::{fs, path::{Path, PathBuf}};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*}};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Item { pub arquivo: String, pub nome: String, /** De onde vem a imagem: a do autor, ou o próprio vídeo. */ pub mini: String, pub steam: bool, /** Uma cena, que o nosso motor desenha. */ pub cena: bool, /** Uma página da web. */ pub pagina: bool }
#[derive(Serialize, Default, Debug)]
pub struct Galeria { pub itens: Vec<Item>, /** Os da Steam que ainda não tocam aqui. */ pub cenas: usize }

const VIDEOS: [&str; 8] = ["mp4", "m4v", "mov", "webm", "mkv", "wmv", "avi", "mpg"];
pub fn e_video(p: &Path) -> bool { p.extension().is_some_and(|e| VIDEOS.contains(&e.to_string_lossy().to_lowercase().as_str())) }

fn steam() -> Option<PathBuf> {
    let (mut b, mut n) = ([0u16; 512], 1024u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    (r == ERROR_SUCCESS).then(|| PathBuf::from(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])))
}
/// As pastas de jogos, que podem estar em vários discos: linhas `"path"  "D:\\Jogos"`.
fn bibliotecas(texto: &str) -> Vec<PathBuf> { texto.lines().filter_map(|l| { let mut p = l.split('"'); (p.nth(1)? == "path").then_some(())?; Some(PathBuf::from(p.nth(1)?.replace("\\\\", "\\"))) }).collect() }
fn lugares() -> Vec<PathBuf> {
    let Some(s) = steam() else { return vec![] };
    let mut b = fs::read_to_string(s.join("steamapps/libraryfolders.vdf")).map(|t| bibliotecas(&t)).unwrap_or_default();
    if b.is_empty() { b.push(s) }
    b
}
/// Os shaders e texturas que todas as cenas usam, da instalação do Wallpaper Engine.
pub fn comuns() -> Option<PathBuf> { lugares().into_iter().map(|l| l.join("steamapps/common/wallpaper_engine/assets")).find(|d| d.join("shaders").is_dir()) }
fn da_steam(g: &mut Galeria) {
    for l in lugares() {
        for d in [l.join("steamapps/workshop/content/431960"), l.join("steamapps/common/wallpaper_engine/projects/myprojects"), l.join("steamapps/common/wallpaper_engine/projects/defaultprojects")] { for x in fs::read_dir(d).into_iter().flatten().flatten() { um_da_steam(&x.path(), g) } }
    }
}
fn um_da_steam(d: &Path, g: &mut Galeria) {
    let Some(j) = fs::read(d.join("project.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).ok()) else { return };
    let t = |c: &str| j.get(c).and_then(|v| v.as_str()).unwrap_or_default();
    let tipo = t("type").to_lowercase();
    if !matches!(tipo.as_str(), "scene" | "web" | "video") { return }
    // O nome vem do autor: só vale se for um arquivo da própria pasta.
    let dentro = |n: &str| (!n.is_empty() && Path::new(n).components().all(|c| matches!(c, std::path::Component::Normal(_)))).then(|| d.join(n)).filter(|p| p.is_file());
    let (cena, pagina) = (tipo == "scene", tipo == "web");
    let achou = if cena { dentro("scene.pkg").or_else(|| dentro("gifscene.pkg")).or_else(|| dentro(t("file")).filter(|p| super::tocador::e_cena(p))) } else { dentro(t("file")).filter(|p| if pagina { super::pagina::e_pagina(p) } else { e_video(p) }) };
    let Some(a) = achou else { return };
    let texto = |p: &Path| p.to_string_lossy().replace('/', "\\");
    g.itens.push(Item { nome: if t("title").trim().is_empty() { a.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { t("title").trim().chars().take(120).collect() }, mini: dentro(t("preview")).map_or_else(|| texto(&a), |p| texto(&p)), arquivo: texto(&a), steam: true, cena, pagina });
}
pub fn ler(pastas: &[String]) -> Galeria {
    let mut g = Galeria::default();
    da_steam(&mut g);
    // Sem a instalação do Wallpaper Engine faltam peças de que toda cena precisa.
    if g.itens.iter().any(|i| i.cena) && comuns().is_none() { let n = g.itens.len(); g.itens.retain(|i| !i.cena); g.cenas = n - g.itens.len() }
    g.itens.sort_by_key(|i| i.nome.to_lowercase());
    // Das pastas da pessoa, os da própria pasta e os de um nível abaixo.
    let mut meus: Vec<Item> = vec![];
    for p in pastas {
        for x in fs::read_dir(p).into_iter().flatten().flatten().map(|x| x.path()) {
            let v: Vec<PathBuf> = if x.is_dir() { fs::read_dir(&x).into_iter().flatten().flatten().map(|y| y.path()).collect() } else { vec![x] };
            for a in v { if meus.len() < 1000 && a.is_file() && e_video(&a) { let t = a.to_string_lossy().into_owned(); if !meus.iter().any(|m| m.arquivo == t) { meus.push(Item { nome: a.file_stem().unwrap_or_default().to_string_lossy().into_owned(), mini: t.clone(), arquivo: t, steam: false, cena: false, pagina: false }) } } }
        }
    }
    meus.sort_by_key(|i| i.nome.to_lowercase());
    g.itens.splice(0..0, meus);
    g
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn acha_as_bibliotecas() { assert_eq!(bibliotecas("\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n}"), [PathBuf::from("C:\\Program Files (x86)\\Steam")]); }
    #[test] fn le_so_o_que_e_da_pasta() {
        let d = std::env::temp_dir().join(format!("vitral-mural-{}", std::process::id()));
        let faz = |n: &str, j: &str| { fs::create_dir_all(d.join(n)).unwrap(); fs::write(d.join(n).join("project.json"), j).unwrap(); fs::write(d.join(n).join("a b#1.mp4"), b"x").unwrap(); d.join(n) };
        let mut g = Galeria::default();
        um_da_steam(&faz("1", "\u{FEFF}{\"type\":\"Video\",\"file\":\"a b#1.mp4\",\"title\":\" Oi \",\"preview\":\"nao-tem.gif\"}"), &mut g);
        um_da_steam(&faz("2", r#"{"type":"scene","file":"scene.json"}"#), &mut g);
        um_da_steam(&faz("3", r#"{"type":"video","file":"..\\1\\a b#1.mp4"}"#), &mut g);
        um_da_steam(&faz("4", r#"{"type":"video","file":"C:\\Windows\\win.ini"}"#), &mut g);
        um_da_steam(&faz("5", "{quebrado"), &mut g);
        assert!(g.itens.len() == 1 && g.itens[0].nome == "Oi" && g.itens[0].mini == g.itens[0].arquivo, "{g:?}");
        assert_eq!(ler(&[d.to_string_lossy().into_owned()]).itens.iter().filter(|i| !i.steam).count(), 5);
        fs::remove_dir_all(d).unwrap();
    }
    #[test] fn as_de_verdade() { let g = ler(&[]); println!("{} no total, {} cenas sem peças, {} paginas, {:?}", g.itens.len(), g.cenas, g.itens.iter().filter(|i| i.pagina).count(), g.itens.first()); }
}
