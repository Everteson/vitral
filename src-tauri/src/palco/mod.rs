//! O Palco: o PC pelo controle. Uma tela cheia com jogos, apps e o que se faria com o mouse, e um painel que o botão Xbox abre por
//! cima de qualquer programa. Desligado, nem o controle é lido.
pub mod controle;
pub mod jogos;
pub mod medir;
mod rato;
use std::{sync::{atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed}, Mutex}, thread::{self, sleep}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::{core::w, Win32::{Foundation::*, Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY}, System::Registry::*, UI::{Input::KeyboardAndMouse::{VK_MENU, VK_RETURN}, Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN}, WindowsAndMessaging::*}}};
use crate::{apps, beirada, config::Guardada, dock, vigia, Resposta};
use controle::{Cru, Leitor};

pub const NOME: &str = "palco";
static JANELA: AtomicIsize = AtomicIsize::new(0);
/// Só o painel, por cima do que está aberto.
static PAINEL: AtomicBool = AtomicBool::new(false);
static MOUSE: AtomicBool = AtomicBool::new(false);
/// O jogo de baixo era dono da tela inteira quando o painel abriu.
static EXCLUSIVO: AtomicBool = AtomicBool::new(false);
/// Quem estava na frente quando o painel abriu.
static FRENTE: AtomicIsize = AtomicIsize::new(0);
/// O lugar do controle que está ligado, ou -1.
static QUAL: AtomicI32 = AtomicI32::new(-1);
static JOGOS: Mutex<Vec<jogos::Jogo>> = Mutex::new(vec![]);

pub fn e_janela(h: HWND) -> bool { let j = JANELA.load(Relaxed); j != 0 && j == h.0 as isize }
fn janela() -> Option<HWND> { Some(JANELA.load(Relaxed)).filter(|h| *h != 0).map(|h| HWND(h as _)) }
fn a_vista() -> bool { janela().is_some_and(|h| unsafe { IsWindowVisible(h) }.as_bool()) }
fn na_frente() -> bool { a_vista() && e_janela(unsafe { GetForegroundWindow() }) }
/// O jogo é dono da tela inteira? O Windows o tira de lá quando qualquer janela aparece por cima, até sem foco: conferido com
/// `examples/tela_cheia.rs`. Não há como evitar sem entrar no jogo; dá para devolver a tela cheia quando o painel fecha.
pub fn exclusiva() -> bool { unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
/// Espera o jogo voltar sozinho, que muitos voltam. Quem ficou em janela recebe Alt + Enter, o atalho de tela cheia do DirectX.
fn devolver_cheia(f: isize) {
    thread::spawn(move || unsafe {
        let f = HWND(f as _);
        for _ in 0..8 { sleep(Duration::from_millis(100)); if exclusiva() { return } }
        // Saiu do jogo, ou chamou o painel de novo, nesse meio tempo.
        if GetForegroundWindow() == f && !a_vista() && !cobre_a_tela(f) { dock::teclar(&[VK_MENU, VK_RETURN]) }
    });
}
unsafe fn cobre_a_tela(h: HWND) -> bool {
    let (mut r, m) = (RECT::default(), MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY).0 as isize);
    GetWindowRect(h, &mut r).is_ok() && beirada::ler_telas().iter().any(|t| t.id == m && r.left <= t.toda.left && r.top <= t.toda.top && r.right >= t.toda.right && r.bottom >= t.toda.bottom) && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Estado { painel: bool, ligado: bool, bateria: Option<u8>, mouse: bool, /** O jogo de baixo saiu da tela cheia exclusiva para o painel aparecer. */ exclusivo: bool, /** O programa de baixo do painel. */ frente: Option<(isize, String)> }
fn estado() -> Estado {
    let (q, f) = (QUAL.load(Relaxed), HWND(FRENTE.load(Relaxed) as _));
    let mut t = [0u16; 200];
    let frente = (unsafe { IsWindow(Some(f)) }.as_bool()).then(|| unsafe { GetWindowTextW(f, &mut t) }).filter(|n| *n > 0).map(|n| (f.0 as isize, String::from_utf16_lossy(&t[..n as usize])));
    Estado { painel: PAINEL.load(Relaxed), ligado: q >= 0, bateria: u32::try_from(q).ok().and_then(controle::bateria), mouse: MOUSE.load(Relaxed), exclusivo: EXCLUSIVO.load(Relaxed), frente }
}
fn contar(app: &AppHandle) { let _ = app.emit_to(NOME, "palco", estado()); }

// ---------- a janela ----------
pub fn abrir(app: &AppHandle, painel: bool) {
    let f = unsafe { GetForegroundWindow() };
    if !e_janela(f) { FRENTE.store(f.0 as isize, Relaxed) }
    PAINEL.store(painel, Relaxed);
    // Do painel aberto para ele mesmo, vale o que era antes.
    if !e_janela(f) { EXCLUSIVO.store(painel && exclusiva(), Relaxed) }
    if app.get_webview_window(NOME).is_some() { contar(app); mostrar(app); return }
    crate::abrir_painel(app, NOME, NOME, "Palco do Vitral", (1280.0, 720.0), |j| j.focused(true));
}
/// A tela escolhida, ou a do programa que está aberto embaixo do painel. Chamado também quando a página fica pronta.
fn mostrar(app: &AppHandle) {
    let Some(h) = janela() else { return };
    let (telas, painel) = (beirada::ler_telas(), PAINEL.load(Relaxed));
    let m = unsafe { MonitorFromWindow(HWND(FRENTE.load(Relaxed) as _), MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
    let qual = app.state::<Guardada>().ler().palco.tela;
    let Some(t) = (if painel { telas.iter().find(|t| t.id == m) } else { telas.get(qual) }).or(telas.first()).map(|t| t.toda) else { return };
    unsafe {
        // Por cima de tudo só como painel: inteiro, o jogo que ele abre precisa ficar na frente dele.
        let _ = SetWindowPos(h, Some(if painel { HWND_TOPMOST } else { HWND_NOTOPMOST }), t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_SHOWWINDOW);
        vigia::adiar_foco(1500);
        dock::trazer(h);
    }
}
fn esconder(app: &AppHandle) {
    let Some(h) = janela() else { return };
    let painel = PAINEL.swap(false, Relaxed);
    unsafe {
        let _ = ShowWindowAsync(h, SW_HIDE);
        let f = HWND(FRENTE.load(Relaxed) as _);
        if painel && IsWindowVisible(f).as_bool() { vigia::adiar_foco(800); dock::trazer(f); if EXCLUSIVO.swap(false, Relaxed) { devolver_cheia(f.0 as isize) } }
    }
    contar(app);
}
pub fn fechou() { JANELA.store(0, Relaxed); PAINEL.store(false, Relaxed); }

// ---------- quem olha o controle ----------
/// Sem controle, procura de segundo em segundo. Com ele, só corre quando alguém está usando: fora do Palco basta o botão Xbox.
pub fn iniciar(app: AppHandle) {
    thread::spawn(move || {
        let (mut leitor, mut rato, mut primeira, mut sumiu, mut antes) = (Leitor::default(), rato::Rato::default(), true, None::<Instant>, Instant::now());
        loop {
            let c = app.state::<Guardada>().ler().palco;
            if !c.ligado {
                if QUAL.swap(-1, Relaxed) >= 0 || janela().is_some() { rato.soltar(); MOUSE.store(false, Relaxed); if let Some(j) = app.get_webview_window(NOME) { let _ = j.close(); } }
                (primeira, sumiu) = (true, None);
                sleep(Duration::from_secs(2));
                continue;
            }
            let lido = u32::try_from(QUAL.load(Relaxed)).ok().and_then(controle::ler);
            let Some(cru) = lido else {
                if QUAL.swap(-1, Relaxed) >= 0 { rato.soltar(); sumiu = Some(Instant::now()); contar(&app) }
                if let Some(i) = (0..controle::LUGARES).find(|i| controle::ler(*i).is_some()) {
                    QUAL.store(i as i32, Relaxed);
                    (leitor, sumiu, antes) = (Leitor::default(), None, Instant::now());
                    // O que já estava apertado ao ligar, como o próprio botão Xbox, não é um pedido.
                    if let Some(c) = controle::ler(i) { leitor.ler(&c, Instant::now()); }
                    if c.vibrar && !primeira { controle::vibrar(i) }
                    contar(&app);
                    // Já ligado quando o Vitral abriu, ou no meio de um jogo: a pessoa não acabou de chamar.
                    if c.abrir && !primeira && !a_vista() && !vigia::alguma_cheia() { abrir(&app, false) }
                    primeira = false;
                    continue;
                }
                primeira = false;
                // Muito controle desliga sozinho parado. Só fecha se o Palco está na frente: por baixo de um filme ou jogo, espera ele voltar.
                if sumiu.is_some_and(|t| t.elapsed() > Duration::from_secs(10)) { sumiu = None; if c.fechar && na_frente() { esconder(&app) } }
                sleep(Duration::from_millis(1000));
                continue;
            };
            let (agora, aqui) = (Instant::now(), na_frente());
            let apertos = leitor.ler(&cru, agora);
            if aqui { for b in &apertos { let _ = app.emit_to(NOME, "palco-botao", b); } }
            else if apertos.contains(&"guia") && c.botao {
                rato.soltar();
                // O vigia leva um instante para notar quem acabou de tomar a tela; aqui se pergunta na hora.
                let f = unsafe { GetForegroundWindow() };
                abrir(&app, a_vista() || MOUSE.load(Relaxed) || vigia::alguma_cheia() || exclusiva() || (!unsafe { vigia::sem_opiniao(f) } && unsafe { cobre_a_tela(f) }));
            } else if MOUSE.load(Relaxed) { rato.andar(&cru, agora - antes, &apertos) }
            if aqui { rato.soltar() }
            antes = agora;
            sleep(Duration::from_millis(if aqui || MOUSE.load(Relaxed) { 8 } else { 45 }));
        }
    });
}

// ---------- o botão Xbox ----------
const BARRA: windows::core::PCWSTR = w!(r"Software\Microsoft\GameBar");
/// Não havia nada escrito antes de nós.
const NADA: u32 = 99;
fn gravar_botao(chave: windows::core::PCWSTR, v: u32) -> WIN32_ERROR { unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, chave, w!("UseNexusForGameBarEnabled"), REG_DWORD.0, Some(&v as *const _ as _), 4) } }
/// Desliga, e diz como estava.
fn tomar_botao(chave: windows::core::PCWSTR) -> (WIN32_ERROR, Option<u32>) {
    let (mut v, mut n) = (0u32, 4u32);
    let havia = unsafe { RegGetValueW(HKEY_CURRENT_USER, chave, w!("UseNexusForGameBarEnabled"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) } == ERROR_SUCCESS;
    (gravar_botao(chave, 0), Some(if havia { v } else { NADA }))
}
fn devolver_botao(chave: windows::core::PCWSTR, antes: Option<u32>) -> WIN32_ERROR {
    if antes == Some(NADA) { unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, chave, w!("UseNexusForGameBarEnabled")) } } else { gravar_botao(chave, antes.unwrap_or(1)) }
}
/// O desinstalador pede, para a barra de jogos do Windows voltar a ter o botão. O Vitral já está fechado.
pub fn desinstalou() {
    let Some(p) = std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("dev.vitral.app").join("config.json")).filter(|p| p.is_file()) else { return };
    let g = Guardada::abrir(p);
    crate::descanso::desinstalou(&g);
    let antes = g.ler().palco.barra_antes;
    if antes.is_some() && devolver_botao(BARRA, antes) == ERROR_SUCCESS { let _ = g.trocar(|c| c.palco.barra_antes = None); }
}
/// O Windows usa o botão Xbox para a barra de jogos dele. Com o Palco, ele fica com um dono só, e volta quando a opção é desligada.
pub fn acertar(app: &AppHandle) {
    let g = app.state::<Guardada>();
    let c = g.ler().palco;
    let quer = c.ligado && c.botao;
    if quer == c.barra_antes.is_some() { return }
    let feito = if quer { tomar_botao(BARRA) } else { (devolver_botao(BARRA, c.barra_antes), None) };
    if feito.0 != ERROR_SUCCESS { eprintln!("botão Xbox: {:?}", feito.0); if quer { return } }
    if let Err(e) = g.mudar(serde_json::json!({ "palco": { "barraAntes": feito.1 } })) { eprintln!("palco: {e}") }
}

// ---------- o que a tela pede ----------
fn agora() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// Lembra quando foi aberto, para o "Continuar". Guarda só os últimos.
fn usou(app: &AppHandle, id: &str) {
    let g = app.state::<Guardada>();
    let mut usos = g.ler().palco.usos;
    usos.insert(id.into(), agora());
    while usos.len() > 40 { let Some(k) = usos.iter().min_by_key(|(_, t)| **t).map(|(k, _)| k.clone()) else { break }; usos.remove(&k); }
    // Um mapa vindo da tela se junta ao que havia; este troca inteiro.
    if let Err(e) = g.trocar(|c| c.palco.usos = usos) { eprintln!("palco: {e}") }
}
#[tauri::command(async)]
pub fn palco_abrir(app: AppHandle) { abrir(&app, false) }
#[tauri::command(async)]
pub fn palco_pronto(janela: WebviewWindow) -> Resposta<Estado> {
    if janela.label() != NOME { return Err("só o Palco".into()) }
    JANELA.store(janela.hwnd().map_err(crate::texto)?.0 as isize, Relaxed);
    Ok(estado())
}
/// A página já desenhou o primeiro quadro.
#[tauri::command(async)]
pub fn palco_mostrar(app: AppHandle) { mostrar(&app); contar(&app) }
#[tauri::command(async)]
pub fn palco_esconder(app: AppHandle) { esconder(&app) }
/// O que o painel mostra do programa de baixo.
#[tauri::command(async)]
pub fn palco_medidas() -> medir::Medidas { medir::ler(HWND(FRENTE.load(Relaxed) as _)) }
/// Começa a gravar a tela do jogo, sem barra nem moldura, ou termina e salva.
#[tauri::command(async)]
pub fn palco_gravar(app: AppHandle) -> Resposta<()> {
    use crate::captura::gravar;
    if gravar::aberta() { return gravar::gravacao_agir(app, "parar".into()) }
    let m = unsafe { MonitorFromWindow(HWND(FRENTE.load(Relaxed) as _), MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
    let telas = beirada::ler_telas();
    let t = *telas.iter().find(|t| t.id == m).or(telas.first()).ok_or("Não achei a tela do jogo.")?;
    gravar::preparar_quieta(&app, t);
    gravar::gravacao_agir(app, "iniciar".into())
}
/// Do painel para a tela inteira.
#[tauri::command(async)]
pub fn palco_inteiro(app: AppHandle) { PAINEL.store(false, Relaxed); mostrar(&app); contar(&app) }
#[tauri::command(async)]
pub fn palco_mouse(app: AppHandle, sim: bool) { MOUSE.store(sim, Relaxed); contar(&app) }
#[tauri::command(async)]
pub fn palco_jogos(app: AppHandle) -> Vec<jogos::Jogo> { let v = jogos::todos(&app.state::<Guardada>().ler().palco.usos); *JOGOS.lock().unwrap() = v.clone(); v }
/// Um jogo da lista, ou qualquer app pelo nome que o Windows dá a ele. `mouse` liga o modo mouse para quem não entende controle.
#[tauri::command(async)]
pub fn palco_jogar(app: AppHandle, id: String, mouse: bool) -> Resposta<()> {
    let j = JOGOS.lock().unwrap().iter().find(|j| j.id == id).cloned();
    MOUSE.store(mouse, Relaxed);
    vigia::adiar_foco(4000);
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    match &j { Some(j) => j.abrir()?, None => apps::abrir(&id) }
    usou(&app, &id);
    contar(&app);
    Ok(())
}
/// Pede para o programa fechar, como o X dele. Ele ainda pode perguntar se quer salvar.
#[tauri::command(async)]
pub fn palco_fechar_programa(app: AppHandle) {
    let f = HWND(FRENTE.load(Relaxed) as _);
    unsafe { if IsWindow(Some(f)).as_bool() && !e_janela(f) { let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    FRENTE.store(0, Relaxed); PAINEL.store(false, Relaxed);
    mostrar(&app); contar(&app);
}
/// Troca para outra janela aberta.
#[tauri::command(async)]
pub fn palco_ir(app: AppHandle, h: isize) { PAINEL.store(true, Relaxed); EXCLUSIVO.store(false, Relaxed); FRENTE.store(h, Relaxed); esconder(&app) }
/// Só nos testes: um controle de mentira no primeiro lugar.
#[tauri::command(async)]
pub fn palco_fingir(cru: Option<Cru>, sumir: Option<bool>) -> Resposta<()> { if !controle::em_teste() { return Err("só nos testes".into()) } controle::SUMIDO.store(sumir == Some(true), Relaxed); *controle::FINGIDO.lock().unwrap() = cru; Ok(()) }

#[cfg(test)]
mod testes {
    use super::*;
    /// Numa chave de mentira: a de verdade é a do Windows da pessoa.
    #[test] fn o_botao_volta_como_estava() {
        const K: windows::core::PCWSTR = w!(r"Software\VitralTestePalco");
        let ler = || { let (mut v, mut n) = (0u32, 4u32); (unsafe { RegGetValueW(HKEY_CURRENT_USER, K, w!("UseNexusForGameBarEnabled"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) } == ERROR_SUCCESS).then_some(v) };
        let limpa = || unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, K); };
        limpa();
        let (_, antes) = tomar_botao(K); assert_eq!((antes, ler()), (Some(NADA), Some(0)));
        let _ = devolver_botao(K, antes); assert_eq!(ler(), None);
        let _ = gravar_botao(K, 1); let (_, antes) = tomar_botao(K); assert_eq!((antes, ler()), (Some(1), Some(0)));
        let _ = devolver_botao(K, antes); assert_eq!(ler(), Some(1));
        limpa();
    }
}
