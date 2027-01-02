//! A tela de descanso: o papel de parede do Mural tocando, a hora e uns cartões, e depois a senha do Windows.
//! É uma proteção de tela de verdade. Quem a abre é o Windows, que já tranca o PC por baixo dela, e quem pede a senha também é ele:
//! a tela da senha não é nossa nem dá para ser. Roda em outro processo, porque fica numa área de trabalho separada.
use std::{path::PathBuf, sync::atomic::{AtomicBool, Ordering::Relaxed}, thread, time::{Duration, Instant}};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use windows::{core::*, Storage::StorageFile, System::UserProfile::LockScreen, Win32::{Foundation::*, Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH}, Storage::FileSystem::GetShortPathNameW, System::{LibraryLoader::GetModuleHandleW, Registry::*, Shutdown::LockWorkStation, Threading::CreateEventW}, UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*}}};
use crate::{agendas, apps, beirada, config::{self, Guardada}, moldura, mural, musica, notas, onda, vidro::Vidro, Resposta};

pub const NOME: &str = "descanso";
/// Só para ver como fica: não tranca.
const VER: &str = "--descanso";

/// O que o Windows manda uma proteção de tela fazer: `/s` mostra, `/p` é a miniatura dele, e `/c` as opções.
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Pedido { Mostrar, Ver, Nada }
fn ler(a: &str) -> Option<Pedido> { match a.to_lowercase().as_str() { "/s" | "-s" => Some(Pedido::Mostrar), VER => Some(Pedido::Ver), a if a == "/p" || a == "/c" || a.starts_with("/p:") || a.starts_with("/c:") => Some(Pedido::Nada), _ => None } }
/// Este processo é o da tela de descanso? Aí ele faz só isso.
pub fn sou() -> bool {
    let Some(p) = std::env::args().nth(1).and_then(|a| ler(&a)) else { return false };
    if p != Pedido::Nada { rodar(p == Pedido::Mostrar) }
    true
}

// ---------- a tela ----------
/// A senha é pedida ao sair?
static TRANCA: AtomicBool = AtomicBool::new(false);
fn sair(app: &AppHandle) {
    // O Windows dá uns segundos de folga antes de trancar de verdade. Quem clicou em Bloquear não quer folga.
    if TRANCA.load(Relaxed) { if let Err(e) = unsafe { LockWorkStation() } { eprintln!("descanso: {e}") } }
    app.exit(0);
}
fn rodar(de_verdade: bool) {
    let unica = unsafe { let e = CreateEventW(None, false, false, w!("VitralDescanso")); if GetLastError() == ERROR_ALREADY_EXISTS { return } e };
    crate::montar().setup(move |app| {
        let (pasta, local) = (app.path().app_config_dir()?, app.path().app_local_data_dir()?);
        app.manage(Guardada::abrir(pasta.join("config.json")));
        let c = app.state::<Guardada>().ler();
        TRANCA.store(de_verdade && c.descanso.senha, Relaxed);
        apps::guardar_icones_em(pasta.join("icones"));
        app.manage(notas::Notas::abrir(pasta.join("notas.json")));
        agendas::so_ler(pasta.join("agendas"));
        app.manage(Vidro::novo()?);
        musica::iniciar(app.handle().clone());
        onda::iniciar(app.handle().clone());
        let telas = beirada::ler_telas();
        for t in &telas { unsafe { fundo(t.toda)? } }
        mural::descansar(&c, &local);
        let Some(t) = telas.first() else { return Ok(()) };
        // Outro navegador: o do Vitral está na área de trabalho de sempre, e um não enxerga o outro.
        let j = WebviewWindowBuilder::new(app, NOME, WebviewUrl::App("index.html#descanso".into())).title("Descanso do Vitral").data_directory(local.join("descanso"))
            .transparent(true).decorations(false).shadow(false).resizable(false).maximizable(false).skip_taskbar(true).always_on_top(true).visible(false).build()?;
        j.set_position(PhysicalPosition::new(t.toda.left, t.toda.top))?;
        j.set_size(PhysicalSize::new((t.toda.right - t.toda.left) as u32, (t.toda.bottom - t.toda.top) as u32))?;
        moldura::tirar(HWND(j.hwnd()?.0), moldura::Modo::Comum);
        app.state::<Vidro>().anexar(NOME, j.hwnd()?.0, true)?;
        let app = app.handle().clone();
        thread::spawn(move || { esperar_gente(); sair(&app) });
        Ok(())
    }).build(crate::contexto()).expect("a tela de descanso não abriu").run(|_, e| if let tauri::RunEvent::Exit = e { mural::encerrar() });
    drop(unica);
}
/// Preto em cada tela, até o papel de parede ter imagem, e onde ele não chega.
unsafe fn fundo(r: RECT) -> Result<()> {
    unsafe extern "system" fn nada(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { if m == WM_SETCURSOR { SetCursor(None); return LRESULT(1) } DefWindowProcW(h, m, w, l) }
    let (eu, classe) = (GetModuleHandleW(None)?, w!("VitralDescanso"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(nada), hInstance: eu.into(), lpszClassName: classe, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
    let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, classe, w!("Vitral"), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(eu.into()), None)?;
    let _ = ShowWindow(h, SW_SHOW);
    Ok(())
}
/// As teclas de volume e de música não acordam a tela.
fn acorda(k: i32) -> bool { !(0xA6..=0xB7).contains(&k) }
/// Volta quando alguém mexe no mouse ou aperta alguma coisa.
fn esperar_gente() {
    let apertada = || unsafe { (1..255).any(|k| acorda(k) && GetAsyncKeyState(k) < 0) };
    let onde = || unsafe { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); p };
    // Quem chamou ainda está soltando o botão ou a tecla.
    thread::sleep(Duration::from_millis(900));
    let t = Instant::now();
    while apertada() && t.elapsed() < Duration::from_secs(5) { thread::sleep(Duration::from_millis(30)) }
    let base = onde();
    loop {
        thread::sleep(Duration::from_millis(30));
        let p = onde();
        // Um esbarrão na mesa não conta.
        if (p.x - base.x).abs() + (p.y - base.y).abs() > 16 || apertada() { return }
    }
}

// ---------- no Windows ----------
/// Como estava a proteção de tela da pessoa, para devolver.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Antes { pub arquivo: Option<String>, pub ativa: bool, pub segundos: u32, pub senha: bool }
const MESA: PCWSTR = w!("Control Panel\\Desktop");
const ARQUIVO: PCWSTR = w!("SCRNSAVE.EXE");
fn arquivo() -> Option<String> {
    let (mut b, mut n) = ([0u16; 600], 1200u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, MESA, ARQUIVO, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|t| !t.is_empty())
}
fn por_arquivo(a: Option<&str>) -> Result<()> {
    unsafe {
        let Some(a) = a else { let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, MESA, ARQUIVO); return if r == ERROR_FILE_NOT_FOUND { Ok(()) } else { r.ok() } };
        let t = HSTRING::from(a);
        RegSetKeyValueW(HKEY_CURRENT_USER, MESA, ARQUIVO, REG_SZ.0, Some(t.as_ptr() as _), (t.len() as u32 + 1) * 2).ok()
    }
}
fn perguntar(qual: SYSTEM_PARAMETERS_INFO_ACTION) -> u32 { let mut v = 0u32; unsafe { let _ = SystemParametersInfoW(qual, 0, Some(&mut v as *mut _ as _), Default::default()); } v }
fn pedir(qual: SYSTEM_PARAMETERS_INFO_ACTION, v: u32) -> Result<()> { unsafe { SystemParametersInfoW(qual, v, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) } }
fn como_esta() -> Antes { Antes { arquivo: arquivo(), ativa: perguntar(SPI_GETSCREENSAVEACTIVE) != 0, segundos: perguntar(SPI_GETSCREENSAVETIMEOUT), senha: perguntar(SPI_GETSCREENSAVESECURE) != 0 } }
fn por(a: &Antes) -> Result<()> {
    por_arquivo(a.arquivo.as_deref())?;
    pedir(SPI_SETSCREENSAVETIMEOUT, a.segundos)?;
    pedir(SPI_SETSCREENSAVESECURE, a.senha as u32)?;
    pedir(SPI_SETSCREENSAVEACTIVE, a.ativa as u32)
}
/// O caminho curto: o Windows chama este arquivo sem aspas, e um nome de usuário com espaço o cortaria.
fn nosso() -> Option<String> {
    let e = std::env::current_exe().ok()?;
    let (longo, mut b) = (HSTRING::from(e.as_os_str()), [0u16; 600]);
    let n = unsafe { GetShortPathNameW(&longo, Some(&mut b)) } as usize;
    Some(if n > 0 && n < b.len() { String::from_utf16_lossy(&b[..n]) } else { longo.to_string() })
}
fn nossa(c: &config::Descanso) -> Option<Antes> { Some(Antes { arquivo: nosso(), ativa: true, segundos: c.minutos.clamp(1, 240) * 60, senha: c.senha }) }
/// Deixa a proteção de tela do Windows como a pessoa pediu: a nossa, ou a de antes.
pub fn acertar(app: &AppHandle) {
    let g = app.state::<Guardada>();
    let c = g.ler().descanso;
    let feito = match (c.ligado, &c.antes) {
        (true, antes) => {
            let Some(quero) = nossa(&c) else { return };
            let agora = como_esta();
            if agora == quero { return }
            if antes.is_none() { if let Ok(n) = g.trocar(|x| x.descanso.antes = Some(agora)) { let _ = app.emit("config", n); } }
            por(&quero)
        }
        (false, Some(a)) => { let r = por(a); if r.is_ok() { if let Ok(n) = g.trocar(|x| x.descanso.antes = None) { let _ = app.emit("config", n); } } r }
        (false, None) => return,
    };
    if let Err(e) = feito { eprintln!("descanso: {e}") }
}
/// O Vitral vai embora: volta a proteção de tela de antes.
pub fn desinstalou(g: &Guardada) { if let Some(a) = g.ler().descanso.antes { if por(&a).is_ok() { let _ = g.trocar(|c| { c.descanso.antes = None; c.descanso.ligado = false }); } } }

/// Bloquear passando pela tela de descanso. Falso se não é para passar por ela, ou se o Windows não a abriu.
pub fn bloquear(app: &AppHandle) -> bool {
    let c = app.state::<Guardada>().ler().descanso;
    if !c.ligado || !c.senha { return false }
    unsafe {
        let Ok(mesa) = FindWindowW(w!("Progman"), None) else { return false };
        // SC_SCREENSAVE: abre a proteção de tela agora.
        let _ = SendMessageTimeoutW(mesa, WM_SYSCOMMAND, WPARAM(0xF140), LPARAM(0), SMTO_ABORTIFHUNG, 1500, None);
    }
    for _ in 0..30 { if perguntar(SPI_GETSCREENSAVERRUNNING) != 0 { return true } thread::sleep(Duration::from_millis(50)) }
    false
}
/// Mostra como fica, sem trancar.
#[tauri::command(async)]
pub fn descanso_ver() -> Resposta<()> { std::process::Command::new(std::env::current_exe().map_err(crate::texto)?).arg(VER).spawn().map(|_| ()).map_err(crate::texto) }

/// A foto do papel de parede, parada, atrás da senha: lá o Windows só aceita imagem. Troca a que a pessoa tinha.
#[tauri::command(async)]
pub fn descanso_foto(app: AppHandle) -> Resposta<()> {
    let c = app.state::<Guardada>().ler();
    let pasta: PathBuf = app.path().app_local_data_dir().map_err(crate::texto)?;
    // O Windows não relê um arquivo com o mesmo nome.
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (guarda, nova) = (pasta.join("bloqueio"), pasta.join("bloqueio").join(format!("{n}.png")));
    std::fs::create_dir_all(&guarda).map_err(crate::texto)?;
    mural::fotografar(&c, &nova)?;
    let feito = StorageFile::GetFileFromPathAsync(&HSTRING::from(nova.as_os_str())).and_then(|a| a.join()).and_then(|f| LockScreen::SetImageFileAsync(&f)).and_then(|a| a.join());
    feito.map_err(|e| format!("O Windows não aceitou a foto: {}", e.message()))?;
    for f in std::fs::read_dir(&guarda).into_iter().flatten().flatten() { if f.path() != nova { let _ = std::fs::remove_file(f.path()); } }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn entende_o_windows() {
        assert_eq!(["/s", "/S", "-s", "/p", "/p:1234", "/c:99", "--descanso", "--sair", "C:\\pasta", "/sair"].map(ler), [Some(Pedido::Mostrar), Some(Pedido::Mostrar), Some(Pedido::Mostrar), Some(Pedido::Nada), Some(Pedido::Nada), Some(Pedido::Nada), Some(Pedido::Ver), None, None, None]);
    }
    #[test] fn volume_nao_acorda() { assert!(!acorda(0xAF) && !acorda(0xB3) && acorda(0x0D) && acorda(1) && acorda(0x20)) }
    #[test] fn o_caminho_nao_tem_espaco() { assert!(!nosso().unwrap().contains(' ')) }
}
