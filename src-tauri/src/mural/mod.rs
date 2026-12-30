//! O Mural: papel de parede em vídeo ou cena, um por tela. Aqui se decide o que toca em cada uma; tocar e achar os vídeos ficam ao lado.
pub mod galeria;
pub mod riva;
mod tocador;

use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::{core::*, Win32::{System::Com::*, UI::Shell::*}};
use crate::{beirada, config::{self, Guardada}, Resposta};
use tocador::{Controle, Pedido};

struct Tocando { pedido: Pedido, k: Arc<Controle>, /** O de antes, na tela até este ter imagem. */ antes: Option<Arc<Controle>>, desde: Instant }
static TOCANDO: Mutex<Vec<Option<Tocando>>> = Mutex::new(vec![]);
static SAINDO: AtomicBool = AtomicBool::new(false);
fn soltar(k: &Controle) { k.parar.store(true, Relaxed) }

/// O que cada tela deveria estar mostrando, a principal primeiro.
fn querem(c: &config::Mural) -> Vec<Option<Pedido>> {
    if !c.ligado { return vec![] }
    beirada::ler_telas().iter().enumerate().map(|(i, t)| {
        let a = c.telas.get(i).filter(|a| !a.is_empty())?;
        // O som sai de uma tela só: dois vídeos falando juntos não dá.
        let som = c.som && c.telas.iter().position(|x| !x.is_empty()) == Some(i);
        Some(Pedido { arquivo: PathBuf::from(a), area: t.toda, util: t.util, encher: c.encher, quadros: c.quadros, volume: if som { c.volume } else { 0.0 }, pausar: c.pausar.clone() })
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
    if let Ok(d) = app.path().app_local_data_dir() { let _ = cena::shader::GUARDADOS.set(d.join("cenas")); }
    thread::spawn(move || while !SAINDO.load(Relaxed) { conferir(&app.state::<Guardada>().ler().mural); thread::sleep(Duration::from_millis(400)) });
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
/// A janela do Windows para escolher um vídeo, ou uma pasta deles. Nada quando a pessoa desiste.
#[tauri::command(async)]
pub fn mural_escolher(janela: tauri::WebviewWindow, pasta: bool) -> Resposta<Option<String>> {
    let dono = janela.hwnd().map_err(crate::texto)?.0 as isize;
    // Esta janela precisa de uma thread só dela.
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> Result<Option<String>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | if pasta { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST })?;
            if !pasta { d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: w!("Vídeos e cenas"), pszSpec: w!("*.pkg;*.mp4;*.m4v;*.mov;*.webm;*.mkv;*.wmv;*.avi;*.mpg") }])? }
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
    /// Toca de verdade por alguns segundos, na tela principal. `VIDEO=... cargo test toca_de_verdade -- --ignored --nocapture`
    #[test] #[ignore] fn toca_de_verdade() {
        let c = crate::config::Mural { ligado: true, telas: vec![std::env::var("VIDEO").unwrap()], pausar: "nunca".into(), ..Default::default() };
        let t = std::time::Instant::now();
        super::conferir(&c);
        let k = super::TOCANDO.lock().unwrap()[0].as_ref().unwrap().k.clone();
        while !k.pronto.load(super::Relaxed) && !k.acabou.load(super::Relaxed) && t.elapsed().as_secs() < 15 { std::thread::sleep(std::time::Duration::from_millis(20)) }
        println!("primeiro quadro em {:?}, erro '{}'", t.elapsed(), k.erro.lock().unwrap());
        assert!(k.pronto.load(super::Relaxed));
        std::thread::sleep(std::time::Duration::from_secs(std::env::var("SEG").ok().and_then(|s| s.parse().ok()).unwrap_or(4)));
        assert!(!k.acabou.load(super::Relaxed), "{}", k.erro.lock().unwrap());
        super::encerrar();
        assert!(k.acabou.load(super::Relaxed));
    }
}
