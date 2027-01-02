//! O Mural: papel de parede em vídeo, cena ou página da web, um por tela. Aqui se decide o que toca em cada uma; tocar e achar os vídeos ficam ao lado.
mod ajuste;
pub mod galeria;
pub mod riva;
mod opcoes;
mod pagina;
pub mod tocador;

use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Win32::{Foundation::RECT, System::Com::*, UI::Shell::*}};
use crate::{beirada, config::{self, Guardada}, Resposta};
use tocador::{Controle, Pedido};

struct Tocando { pedido: Pedido, k: Arc<Controle>, /** O de antes, na tela até este ter imagem. */ antes: Option<Arc<Controle>>, desde: Instant }
static TOCANDO: Mutex<Vec<Option<Tocando>>> = Mutex::new(vec![]);
static SAINDO: AtomicBool = AtomicBool::new(false);
fn soltar(k: &Controle) { k.parar.store(true, Relaxed) }

fn pedir(c: &config::Mural, a: &str, (area, util): (RECT, RECT), volume: f32) -> Pedido {
    Pedido { arquivo: PathBuf::from(a), area, util, encher: c.encher, quadros: c.quadros, internet: c.internet && pagina::e_pagina(a.as_ref()), opcoes: c.opcoes.get(a).cloned().unwrap_or_default(), volume, ajuste: c.ajustes.get(a).cloned().unwrap_or_default().limitar(), pausar: c.pausar.clone(), solta: false }
}
/// O que cada tela deveria estar mostrando, a principal primeiro.
fn querem(c: &config::Mural) -> Vec<Option<Pedido>> {
    if !c.ligado { return vec![] }
    beirada::ler_telas().iter().enumerate().map(|(i, t)| {
        let a = c.telas.get(i).filter(|a| !a.is_empty())?;
        // O som sai de uma tela só: dois vídeos falando juntos não dá.
        let som = c.som && c.telas.iter().position(|x| !x.is_empty()) == Some(i);
        Some(pedir(c, a, (t.toda, t.util), if som { c.volume } else { 0.0 }))
    }).collect()
}
fn conferir(c: &config::Mural) {
    let (querem, mut v) = (querem(c), TOCANDO.lock().unwrap());
    while v.len() < querem.len() { v.push(None) }
    for (i, lugar) in v.iter_mut().enumerate() {
        let quer = querem.get(i).cloned().flatten();
        if let Some(t) = lugar {
            if t.k.pronto.load(Relaxed) || t.k.acabou.load(Relaxed) { if let Some(a) = t.antes.take() { soltar(&a) } }
            // Acabou sem erro escrito: foi o Explorer que reiniciou. Com erro, só outro vídeo resolve, ou o mesmo daqui a um minuto.
            let caiu = t.k.acabou.load(Relaxed) && (t.k.erro.lock().unwrap().is_empty() || t.desde.elapsed() > Duration::from_secs(60));
            if quer.as_ref() == Some(&t.pedido) && !caiu { continue }
            // Mudou só um ajuste, ou uma opção de página: troca na hora, sem abrir de novo.
            if let Some(q) = quer.as_ref().filter(|q| !caiu && Pedido { ajuste: t.pedido.ajuste.clone(), opcoes: if pagina::e_pagina(&q.arquivo) { t.pedido.opcoes.clone() } else { q.opcoes.clone() }, ..(*q).clone() } == t.pedido) {
                if q.ajuste != t.pedido.ajuste { *t.k.ajuste.lock().unwrap() = Some(q.ajuste.clone()) }
                if q.opcoes != t.pedido.opcoes { *t.k.opcoes.lock().unwrap() = Some(q.opcoes.clone()) }
                t.pedido = q.clone();
                continue
            }
        } else if quer.is_none() { continue }
        let velho = lugar.take().map(|t| { if let Some(a) = t.antes { soltar(&a) } t.k });
        let Some(p) = quer else { if let Some(k) = velho { soltar(&k) } continue };
        let k = Arc::new(Controle::default());
        tocador::tocar(p.clone(), k.clone());
        *lugar = Some(Tocando { pedido: p, k, antes: velho, desde: Instant::now() });
    }
    let ate = v.iter().rposition(|x| x.is_some()).map_or(0, |i| i + 1);
    v.truncate(ate);
}
pub fn iniciar(app: AppHandle) {
    // Abrir a mesma cena de novo não compila os shaders outra vez.
    if let Ok(d) = app.path().app_local_data_dir() { let _ = cena::shader::GUARDADOS.set(d.join("cenas")); let _ = cena::roteiro::LEMBRA.set(d.join("cenas").join("memoria")); let _ = pagina::PASTA.set(d.join("paginas")); }
    thread::spawn(move || while !SAINDO.load(Relaxed) { conferir(&app.state::<Guardada>().ler().mural); thread::sleep(Duration::from_millis(400)) });
}
/// O papel de parede da tela de descanso em cada tela: o escolhido para ela, ou o mesmo da área de trabalho. Mudo, e sem parar.
pub fn descansar(c: &config::Config, local: &std::path::Path) {
    let _ = cena::shader::GUARDADOS.set(local.join("cenas")); let _ = cena::roteiro::LEMBRA.set(local.join("descanso").join("memoria")); let _ = pagina::PASTA.set(local.join("descanso").join("paginas"));
    *TOCANDO.lock().unwrap() = beirada::ler_telas().iter().enumerate().map(|(i, t)| {
        let p = Pedido { solta: true, pausar: "nunca".into(), ..pedir(&c.mural, &do_descanso(c, i)?, (t.toda, t.toda), 0.0) };
        let k = Arc::new(Controle::default());
        tocador::tocar(p.clone(), k.clone());
        Some(Tocando { pedido: p, k, antes: None, desde: Instant::now() })
    }).collect();
}
fn do_descanso(c: &config::Config, i: usize) -> Option<String> {
    let cheio = |a: &&String| !a.is_empty();
    Some(&c.descanso.arquivo).filter(cheio).or_else(|| c.mural.telas.get(i).filter(cheio)).or_else(|| c.mural.telas.iter().find(cheio)).cloned()
}
/// Abre o da tela de descanso fora da vista, espera ele aparecer por inteiro, e guarda uma imagem.
pub fn fotografar(c: &config::Config, em: &std::path::Path) -> Resposta<()> {
    let a = do_descanso(c, 0).ok_or("Escolha um papel de parede primeiro.")?;
    if pagina::e_pagina(a.as_ref()) { return Err("Uma página da web ainda não vira foto. Escolha um vídeo ou uma cena.".into()) }
    let t = beirada::ler_telas().into_iter().next().ok_or("Não achei a tela.")?.toda;
    let longe = RECT { left: -32000, top: -32000, right: -32000 + t.right - t.left, bottom: -32000 + t.bottom - t.top };
    let k = Arc::new(Controle { foto: Mutex::new(Some(em.into())), ..Default::default() });
    tocador::tocar(Pedido { solta: true, pausar: "nunca".into(), ..pedir(&c.mural, &a, (longe, longe), 0.0) }, k.clone());
    let q = Instant::now();
    while !em.is_file() && !k.acabou.load(Relaxed) && q.elapsed() < Duration::from_secs(20) { thread::sleep(Duration::from_millis(50)) }
    // O arquivo nasce antes de estar inteiro.
    soltar(&k);
    while !k.acabou.load(Relaxed) && q.elapsed() < Duration::from_secs(25) { thread::sleep(Duration::from_millis(30)) }
    if em.is_file() { Ok(()) } else { let e = k.erro.lock().unwrap().clone(); Err(if e.is_empty() { "O papel de parede não apareceu a tempo.".into() } else { e }) }
}
/// Abre todas de novo.
fn recomecar() { for t in TOCANDO.lock().unwrap().iter_mut().filter_map(Option::take) { soltar(&t.k); if let Some(a) = t.antes { soltar(&a) } } }
/// Na saída: as janelas somem, e volta o papel de parede do Windows.
pub fn encerrar() {
    SAINDO.store(true, Relaxed);
    let v = std::mem::take(&mut *TOCANDO.lock().unwrap());
    for t in v.iter().flatten() { soltar(&t.k); if let Some(a) = &t.antes { soltar(a) } }
    let q = Instant::now();
    while v.iter().flatten().any(|t| !t.k.acabou.load(Relaxed)) && q.elapsed() < Duration::from_millis(1500) { thread::sleep(Duration::from_millis(20)) }
}

#[derive(Serialize)]
pub struct EstadoDaTela { largura: i32, altura: i32, /** "tocando", "parado", "abrindo" ou "". */ estado: &'static str, erro: String }
#[derive(Serialize)]
pub struct Estado { telas: Vec<EstadoDaTela>, /** O Wallpaper Engine está aberto, desenhando por baixo. */ engine: bool, /** O RivaTuner vai escrever em cima do vídeo. */ riva: bool }
#[tauri::command(async)]
pub fn mural_estado() -> Estado {
    let v = TOCANDO.lock().unwrap();
    let telas = beirada::ler_telas().iter().enumerate().map(|(i, t)| {
        let (estado, erro) = v.get(i).and_then(Option::as_ref).map_or(("", String::new()), |t| (if t.k.acabou.load(Relaxed) { "" } else if t.k.parado.load(Relaxed) { "parado" } else if t.k.pronto.load(Relaxed) { "tocando" } else { "abrindo" }, t.k.erro.lock().unwrap().clone()));
        EstadoDaTela { largura: t.toda.right - t.toda.left, altura: t.toda.bottom - t.toda.top, estado, erro }
    }).collect();
    Estado { telas, engine: crate::pulso::aberto(&["wallpaper32.exe", "wallpaper64.exe"]), riva: riva::falta() }
}
#[tauri::command(async)]
pub fn mural_galeria(app: AppHandle) -> galeria::Galeria { galeria::ler(&app.state::<Guardada>().ler().mural.pastas) }
/// A imagem que representa um papel de parede: a do autor, ou o próprio vídeo.
pub fn miniatura_de(arquivo: &str) -> String { let r = pagina::raiz(std::path::Path::new(arquivo)); da_pasta(arquivo)["preview"].as_str().filter(|n| !n.is_empty() && !n.contains("..")).map(|n| r.join(n)).filter(|p| p.is_file()).map_or_else(|| arquivo.into(), |p| p.to_string_lossy().into_owned()) }
fn da_pasta(arquivo: &str) -> serde_json::Value { opcoes::projeto(pagina::raiz(std::path::Path::new(arquivo))) }
#[tauri::command(async)]
pub fn mural_opcoes(app: AppHandle, arquivo: String) -> Vec<opcoes::Opcao> { opcoes::listar(&da_pasta(&arquivo), app.state::<Guardada>().ler().mural.opcoes.get(&arquivo).unwrap_or(&Default::default())) }
/// Muda uma opção. Sem valor, volta ao do autor; sem nome, voltam todas.
#[tauri::command(async)]
pub fn mural_opcao(app: AppHandle, arquivo: String, nome: String, valor: Option<serde_json::Value>) -> Resposta<()> {
    let mut c = app.state::<Guardada>().ler().mural.opcoes.remove(&arquivo).unwrap_or_default();
    match valor { _ if nome.is_empty() => c.clear(), Some(v) if da_pasta(&arquivo)["general"]["properties"][&nome]["value"] != v => { c.insert(nome, v); } _ => { c.remove(&nome); } }
    let nova = app.state::<Guardada>().trocar(|g| { if c.is_empty() { g.mural.opcoes.remove(&arquivo); } else { g.mural.opcoes.insert(arquivo, c); } }).map_err(crate::texto)?;
    let _ = app.emit("config", nova);
    Ok(())
}
/// Guarda cor, encaixe, velocidade e volume de um arquivo. Sem nada, volta ao padrão.
#[tauri::command(async)]
pub fn mural_ajuste(app: AppHandle, arquivo: String, ajuste: Option<config::Ajuste>) -> Resposta<()> {
    let nova = app.state::<Guardada>().trocar(|g| { let encher = !galeria::e_video(arquivo.as_ref()) || g.mural.encher; g.mural.ajustar(arquivo, ajuste.unwrap_or_default(), encher) }).map_err(crate::texto)?;
    let _ = app.emit("config", nova);
    Ok(())
}
/// A janela do Windows para escolher um vídeo, ou uma pasta deles. Nada quando a pessoa desiste.
#[tauri::command(async)]
pub fn mural_escolher(janela: tauri::WebviewWindow, pasta: bool, qualquer: bool) -> Resposta<Option<String>> {
    let dono = janela.hwnd().map_err(crate::texto)?.0 as isize;
    // Esta janela precisa de uma thread só dela.
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> Result<Option<String>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | if pasta { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST })?;
            if !pasta && !qualquer { d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: w!("Vídeos, cenas e páginas"), pszSpec: w!("*.pkg;*.html;*.htm;*.mp4;*.m4v;*.mov;*.webm;*.mkv;*.wmv;*.avi;*.mpg") }])? }
            if d.Show(Some(windows::Win32::Foundation::HWND(dono as _))).is_err() { return Ok(None) }
            let n = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let t = n.to_string().unwrap_or_default();
            CoTaskMemFree(Some(n.0 as _));
            Ok(Some(t))
        })();
        CoUninitialize();
        r.map_err(|e| e.message())
    }).join().map_err(|_| "A janela de escolher fechou sozinha.".to_string())?
}
#[cfg(test)]
mod testes {
    /// A foto do papel de parede da tela de descanso, sem pôr em lugar nenhum. `CONFIG=...config.json SAIDA=...png cargo test fotografa_de_verdade -- --ignored --nocapture`
    #[test] #[ignore] fn fotografa_de_verdade() {
        unsafe { let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let (c, em) = (crate::config::Guardada::abrir(std::env::var("CONFIG").unwrap().into()).ler(), std::path::PathBuf::from(std::env::var("SAIDA").unwrap()));
        let q = std::time::Instant::now();
        super::fotografar(&c, &em).unwrap();
        eprintln!("{:?}, {} bytes", q.elapsed(), std::fs::metadata(&em).unwrap().len());
    }
    /// Toca de verdade por alguns segundos, na tela principal. `VIDEO=... cargo test toca_de_verdade -- --ignored --nocapture`
    /// `AJUSTE` é o JSON dos ajustes; `AJUSTE2` entra na metade do tempo, com o papel de parede aberto.
    #[test] #[ignore] fn toca_de_verdade() {
        let (video, opcoes) = (std::env::var("VIDEO").unwrap(), std::env::var("OPCOES").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
        let ajuste = |n: &str| std::env::var(n).ok().map(|t| serde_json::from_str::<crate::config::Ajuste>(&t).unwrap());
        let mut c = crate::config::Mural { ligado: true, opcoes: [(video.clone(), opcoes)].into(), ajustes: [(video.clone(), ajuste("AJUSTE").unwrap_or_default())].into(), telas: vec![video.clone()], pausar: std::env::var("PAUSAR").unwrap_or("nunca".into()), ..Default::default() };
        // Sem o Vitral aberto ninguém ouve o som do PC: aqui ele é inventado.
        if std::env::var("SOM").is_ok() { std::thread::spawn(|| for n in 0.. { *crate::onda::AGORA.lock().unwrap() = (0..40).map(|i| ((n as f32 / 5.0 + i as f32 / 4.0).sin() * 0.5 + 0.5) * (1.0 - i as f32 / 60.0)).collect(); std::thread::sleep(std::time::Duration::from_millis(33)) }); }
        let t = std::time::Instant::now();
        super::conferir(&c);
        let k = super::TOCANDO.lock().unwrap()[0].as_ref().unwrap().k.clone();
        while !k.pronto.load(super::Relaxed) && !k.acabou.load(super::Relaxed) && t.elapsed().as_secs() < 15 { std::thread::sleep(std::time::Duration::from_millis(20)) }
        println!("primeiro quadro em {:?}, erro '{}'", t.elapsed(), k.erro.lock().unwrap());
        assert!(k.pronto.load(super::Relaxed));
        let metade = std::time::Duration::from_secs(std::env::var("SEG").ok().and_then(|s| s.parse().ok()).unwrap_or(4)) / 2;
        std::thread::sleep(metade);
        if let Some(a) = ajuste("AJUSTE2") { c.ajustes.insert(video, a); super::conferir(&c); println!("ajuste trocado"); assert!(std::sync::Arc::ptr_eq(&k, &super::TOCANDO.lock().unwrap()[0].as_ref().unwrap().k), "abriu de novo"); }
        std::thread::sleep(metade);
        assert!(!k.acabou.load(super::Relaxed), "{}", k.erro.lock().unwrap());
        super::encerrar();
        assert!(k.acabou.load(super::Relaxed));
    }
}
