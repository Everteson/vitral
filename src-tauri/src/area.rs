//! O menu do botão direito da área de trabalho, no tema. O que ele oferece vem do próprio Windows, e quem executa também é ele:
//! aqui só se desenha, então "Desfazer Excluir", os tipos de "Novo" e o que outros programas põem ali funcionam como sempre.
//! O clique é segurado por um gancho que só existe com o mouse em cima da área de trabalho. Em cima de um ícone, ou com Shift, o menu é o do Windows.
use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering::SeqCst}, mpsc, Mutex, OnceLock}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, Variant::VARIANT}, UI::{Accessibility::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};
use crate::{beirada, config::Guardada, vigia};

pub const NOME: &str = "area";
/// O menu e o que abre ao lado dele.
const LARGO: f64 = 280.0;
const VAO: f64 = 6.0;
const LARGURA: f64 = LARGO * 2.0 + VAO;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Linha { pub id: u32, pub nome: String, pub tecla: String, pub sub: Vec<Linha>, /** "certo", "ponto" ou nada. */ pub marca: &'static str, pub apagada: bool, /** Um traço antes dela. */ pub separa: bool, /** O nome de um ícone nosso, ou o endereço de um de fora. */ pub icone: String, #[serde(skip)] verbo: String }
#[derive(Serialize, Clone)]
struct Mostra { linhas: Vec<Linha>, /** Onde o mouse está, na janela, em pixels do CSS. */ x: f64, y: f64, /** O menu fica à direita do mouse? E o que abre ao lado, à direita do menu? */ direita: bool, ao_lado: bool }
/// O nosso lugar na lista: não são números do Windows.
const PAPEL: u32 = 0x1_0001;
const DO_WINDOWS: u32 = 0x1_0002;
const WIDGETS: u32 = 0x1_0003;

// ---------- a janela ----------
static ABERTO: AtomicBool = AtomicBool::new(false);
static PRONTA: AtomicBool = AtomicBool::new(false);
static JANELA: AtomicIsize = AtomicIsize::new(0);
pub fn aberto() -> bool { ABERTO.load(SeqCst) }
fn quer(app: &AppHandle) -> bool { app.state::<Guardada>().ler().windows.menu_area }
pub fn acertar(app: &AppHandle) {
    match (quer(app), app.get_webview_window(NOME)) {
        (true, None) => crate::abrir_painel(app, NOME, NOME, "Menu da área de trabalho", (LARGURA, 600.0), |j| j.skip_taskbar(true).always_on_top(true).focused(false)),
        (false, Some(j)) => { fechou(); let _ = j.close(); }
        _ => {}
    }
}
pub fn fechou() { PRONTA.store(false, SeqCst); ABERTO.store(false, SeqCst); JANELA.store(0, SeqCst) }
pub fn esconder(app: &AppHandle) {
    if !ABERTO.swap(false, SeqCst) { return }
    if let Some(j) = app.get_webview_window(NOME) { let _ = j.hide(); }
    let _ = app.emit_to(NOME, "area", Option::<Mostra>::None);
    if let Some(s) = SESSAO.lock().unwrap().take() { let _ = s.send(0); }
}
/// `(ponto, tela útil, escala)` em pixels de verdade: o canto da janela, onde o mouse fica nela, e para que lado cada parte abre.
fn lugar(p: POINT, t: RECT, e: f64) -> (i32, (f64, f64), bool, bool) {
    let px = |v: f64| (v * e).round() as i32;
    let cabe = |de: i32, quanto: f64| de + px(quanto + 8.0) <= t.right;
    let direita = cabe(p.x, LARGO) || p.x - px(LARGO) < t.left;
    let menu = if direita { p.x } else { p.x - px(LARGO) };
    let ao_lado = cabe(menu, LARGURA);
    let x = if ao_lado { menu } else { menu - px(LARGO + VAO) };
    (x, ((p.x - x) as f64 / e, (p.y - t.top) as f64 / e), direita, ao_lado)
}

// ---------- o que o Windows oferece ----------
unsafe fn vista() -> Result<IShellView> {
    let j: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut h = 0;
    let d = j.FindWindowSW(&VARIANT::default(), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
    d.cast::<IServiceProvider>()?.QueryService::<IShellBrowser>(&SID_STopLevelBrowser)?.QueryActiveShellView()
}
struct Popup(HMENU);
impl Drop for Popup { fn drop(&mut self) { unsafe { let _ = DestroyMenu(self.0); } } }
unsafe fn abrir_menu(m: &IContextMenu) -> Result<Popup> { let p = Popup(CreatePopupMenu()?); m.QueryContextMenu(p.0, 0, 1, 0x7fff, CMF_NORMAL).ok()?; Ok(p) }
/// O texto do Windows marca com `&` a letra do atalho, e separa a tecla com uma tabulação.
fn texto(t: &str) -> (String, String) {
    let (n, k) = t.split_once('\t').unwrap_or((t, ""));
    let mut s = String::new(); let mut c = n.chars();
    while let Some(x) = c.next() { if x == '&' { if let Some(y) = c.next() { s.push(y) } } else { s.push(x) } }
    // Em japonês e chinês a letra vem no fim, entre parênteses.
    let s = s.trim(); let s = s.strip_suffix(')').and_then(|r| r.rsplit_once('(')).filter(|(a, b)| b.chars().count() == 1 && b.is_ascii() && !a.is_ascii()).map_or(s, |(a, _)| a.trim());
    (s.to_string(), k.trim().to_string())
}
unsafe fn ler(m: &IContextMenu, menu: HMENU, verbos: bool, fundo: usize) -> Vec<Linha> {
    let (mut v, mut separa) = (vec![], false);
    for i in 0..GetMenuItemCount(Some(menu)).clamp(0, 200) {
        let mut t = [0u16; 400];
        let mut x = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING, dwTypeData: PWSTR(t.as_mut_ptr()), cch: 399, ..Default::default() };
        if GetMenuItemInfoW(menu, i as u32, true, &mut x).is_err() { continue }
        if x.fType.contains(MFT_SEPARATOR) { separa = !v.is_empty(); continue }
        let (nome, tecla) = texto(&String::from_utf16_lossy(&t[..(x.cch as usize).min(399)]));
        if nome.is_empty() { continue }
        let sub = if x.hSubMenu.is_invalid() || fundo > 2 { vec![] } else {
            // Os submenus só se enchem quando alguém avisa que vai abrir.
            if let Ok(c) = m.cast::<IContextMenu3>() { let _ = c.HandleMenuMsg2(WM_INITMENUPOPUP, WPARAM(x.hSubMenu.0 as usize), LPARAM(i as isize), None); } else if let Ok(c) = m.cast::<IContextMenu2>() { let _ = c.HandleMenuMsg(WM_INITMENUPOPUP, WPARAM(x.hSubMenu.0 as usize), LPARAM(i as isize)); }
            ler(m, x.hSubMenu, verbos, fundo + 1)
        };
        if !x.hSubMenu.is_invalid() && sub.is_empty() { continue }
        let verbo = if verbos && sub.is_empty() && x.wID > 0 { let mut b = [0u16; 128]; m.GetCommandString((x.wID - 1) as usize, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), 128).ok().map(|_| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])).unwrap_or_default() } else { String::new() };
        v.push(Linha { id: x.wID, nome, tecla, sub, marca: if !x.fState.contains(MFS_CHECKED) { "" } else if x.fType.contains(MFT_RADIOCHECK) { "ponto" } else { "certo" }, apagada: x.fState.0 & 3 != 0, separa, icone: String::new(), verbo });
        separa = false;
    }
    v
}
/// O menu da área de trabalho não conta o verbo de cada linha. Uma cópia dele, feita por nós, conta: o que liga os dois é o texto.
static VERBOS: Mutex<Option<(Instant, HashMap<String, String>)>> = Mutex::new(None);
fn aprender() {
    if VERBOS.lock().unwrap().as_ref().is_some_and(|v| v.0.elapsed() < Duration::from_secs(600)) { return }
    let r = || -> Result<Vec<Linha>> { unsafe { let i: IShellItem = SHGetKnownFolderItem(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?; let m: IContextMenu = i.BindToHandler(None, &BHID_SFViewObject)?; let p = abrir_menu(&m)?; Ok(ler(&m, p.0, true, 0)) } };
    fn junta(v: Vec<Linha>, m: &mut HashMap<String, String>) { for l in v { if !l.verbo.is_empty() { m.insert(l.nome, l.verbo); } junta(l.sub, m) } }
    let mut m = HashMap::new(); junta(r().unwrap_or_default(), &mut m);
    *VERBOS.lock().unwrap() = Some((Instant::now(), m));
}
/// O ícone que um programa registrou para a linha dele.
fn icone_do_registro(verbo: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 600], 1200u32);
    let r = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(format!("Directory\\Background\\shell\\{verbo}")), w!("Icon"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    if r != ERROR_SUCCESS { return None }
    let t = String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]);
    let t = t.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(t.as_str(), |x| x.0).trim().trim_matches('"').to_string();
    std::path::Path::new(&t).is_file().then(|| format!("exe:{t}"))
}
/// Põe tudo em ordem: em cima o de todo dia, e o que os programas acrescentaram fica junto, em "Mais opções". Nada some.
fn arrumar(todas: Vec<Linha>, verbos: &HashMap<String, String>, mais: &str) -> Vec<Linha> {
    let verbo = |l: &Linha| verbos.get(&l.nome).map_or("", String::as_str).to_string();
    let (mut ver, mut editar, mut novo, mut tela, mut terminal, mut resto) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut grupo = 0;
    for mut l in todas {
        if l.separa { grupo += 1 }
        l.separa = false;
        let v = verbo(&l);
        if l.sub.iter().any(|s| verbo(s).eq_ignore_ascii_case("newfolder")) {
            for s in &mut l.sub { let v = verbo(s); s.icone = match v.to_ascii_lowercase().as_str() { "newfolder" => "pasta".into(), "newlink" => "tipo:lnk".into(), x => x.strip_prefix('.').filter(|e| !e.is_empty()).map_or(String::new(), |e| format!("tipo:{e}")) } }
            l.icone = "mais".into(); novo.push(l)
        } else if v.eq_ignore_ascii_case("display") { l.icone = "monitor".into(); tela.push(l) }
        else if v.eq_ignore_ascii_case("personalize") { l.icone = "aparencia".into(); tela.push(l) }
        else if !l.tecla.is_empty() && v.is_empty() && l.sub.is_empty() { l.icone = if l.tecla.ends_with('Y') { "refazer" } else { "desfazer" }.into(); editar.push(l) }
        else if l.nome.contains("Terminal") { l.icone = "terminal".into(); terminal.push(l) }
        else if grupo == 0 && v.is_empty() { l.icone = if l.sub.is_empty() { "reiniciar" } else if l.sub.iter().any(|s| s.marca == "ponto") && ver.is_empty() { "grade" } else { "lista" }.into(); ver.push(l) }
        // Colar e colar atalho. Sem nada copiado, só ocupariam lugar.
        else if grupo == 1 && v.is_empty() && l.sub.is_empty() { if !l.apagada { l.icone = "colar".into(); editar.push(l) } }
        else { l.icone = icone_do_registro(&v).unwrap_or_else(|| if v.is_empty() { String::new() } else { "app".into() }); resto.push(l) }
    }
    tela.insert(0, Linha { id: PAPEL, nome: "Papel de parede".into(), icone: "filmadora".into(), ..Default::default() });
    tela.insert(1, Linha { id: WIDGETS, nome: "Widgets".into(), icone: "painel".into(), ..Default::default() });
    resto.push(Linha { id: DO_WINDOWS, nome: "Menu do Windows".into(), icone: "janelas".into(), separa: !resto.is_empty(), ..Default::default() });
    let mais = vec![Linha { nome: mais.into(), icone: "reticencias".into(), sub: resto, ..Default::default() }];
    editar.extend(novo); terminal.extend(mais);
    let mut r: Vec<Linha> = vec![];
    for g in [ver, editar, tela, terminal] { for (i, mut l) in g.into_iter().enumerate() { l.separa = i == 0 && !r.is_empty(); r.push(l) } }
    r
}

// ---------- um clique, do começo ao fim ----------
/// Espera a escolha: o número da linha, ou zero para desistir.
static SESSAO: Mutex<Option<mpsc::Sender<u32>>> = Mutex::new(None);
/// O aperto que seguramos: 0 nada, 1 sem saber o que há embaixo, 2 idem e já soltou, 3 é a área vazia e falta soltar.
static APERTO: AtomicU8 = AtomicU8::new(0);
const NOSSO: usize = 0x5669_7473;
fn apertar(evento: MOUSE_EVENT_FLAGS) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: evento, dwExtraInfo: NOSSO, ..Default::default() } } }; unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } }
/// Era de um ícone, ou não deu para montar o menu: devolve o clique, e o Windows segue como se nada tivesse acontecido.
fn devolver() {
    apertar(MOUSEEVENTF_RIGHTDOWN);
    if APERTO.compare_exchange(1, 0, SeqCst, SeqCst).is_err() && APERTO.swap(0, SeqCst) != 0 { apertar(MOUSEEVENTF_RIGHTUP) }
}
/// Tem um ícone neste ponto?
unsafe fn num_icone(p: POINT) -> bool {
    let (mut a, mut v) = (None, VARIANT::default());
    if AccessibleObjectFromPoint(p, &mut a, &mut v).is_err() { return true }
    let Some(a) = a else { return true };
    a.get_accRole(&v).ok().and_then(|r| i32::try_from(&r).ok()).is_none_or(|r| r as u32 != ROLE_SYSTEM_LIST && r as u32 != ROLE_SYSTEM_CLIENT && r as u32 != ROLE_SYSTEM_WINDOW)
}
fn atender(app: AppHandle, p: POINT) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    if !PRONTA.load(SeqCst) || unsafe { num_icone(p) } { return devolver() }
    let feito = || -> Result<(IContextMenu, Popup, Vec<Linha>, IShellView)> { unsafe {
        let v = vista()?; let m: IContextMenu = v.GetItemObject(SVGIO_BACKGROUND)?; let menu = abrir_menu(&m)?;
        aprender();
        let l = ler(&m, menu.0, false, 0);
        if l.is_empty() { return Err(E_FAIL.into()) }
        let l = arrumar(l, &VERBOS.lock().unwrap().as_ref().map(|v| v.1.clone()).unwrap_or_default(), "Mais opções");
        Ok((m, menu, l, v))
    } };
    let (m, _menu, linhas, v) = match feito() { Ok(x) => x, Err(e) => { eprintln!("menu da área de trabalho: {e}"); return devolver() } };
    // O menu aparece ao soltar o botão, como no Windows. Segurar muito tempo é desistir.
    let t = Instant::now();
    if APERTO.compare_exchange(1, 3, SeqCst, SeqCst).is_ok() { while APERTO.load(SeqCst) == 3 && t.elapsed() < Duration::from_secs(5) { thread::sleep(Duration::from_millis(4)) } }
    APERTO.store(0, SeqCst);
    let _ = unsafe { v.SelectItem(std::ptr::null(), SVSI_DESELECTOTHERS.0 as u32) };
    let (tx, rx) = mpsc::channel();
    let Some(j) = app.get_webview_window(NOME) else { return };
    let tela = beirada::da_vez(p); let (u, e) = (tela.util, tela.escala());
    let (x, (dx, dy), direita, ao_lado) = lugar(p, u, e);
    vigia::adiar_foco(900);
    let _ = j.set_position(PhysicalPosition::new(x, u.top)).and_then(|_| j.set_size(PhysicalSize::new((LARGURA * e).round() as u32, (u.bottom - u.top).max(1) as u32)));
    if let Ok(h) = j.hwnd() { JANELA.store(h.0 as isize, SeqCst) }
    *SESSAO.lock().unwrap() = Some(tx);
    ABERTO.store(true, SeqCst);
    let _ = app.emit_to(NOME, "area", Some(Mostra { linhas, x: dx, y: dy, direita, ao_lado }));
    let qual = rx.recv().unwrap_or(0);
    unsafe { match qual {
        0 => {}
        PAPEL => crate::abrir_config_em(&app, "mural"),
        WIDGETS => crate::abrir_config_em(&app, "widgets"),
        DO_WINDOWS => { let (p, l) = (p, icones()); if let Some((d, l)) = l { let _ = SetForegroundWindow(GetAncestor(d, GA_ROOT)); let _ = PostMessageW(Some(d), WM_CONTEXTMENU, WPARAM(l.0 as usize), LPARAM(((p.y as i16 as u16 as u32) << 16 | p.x as i16 as u16 as u32) as i32 as isize)); } }
        id => {
            let d = icones().map(|x| x.0).unwrap_or_default();
            // Pasta nova já entra em renomear: o teclado tem de estar na área de trabalho.
            if !d.is_invalid() { let _ = SetForegroundWindow(GetAncestor(d, GA_ROOT)); }
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let i = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: CMIC_MASK_PTINVOKE, hwnd: d, lpVerb: PCSTR((id - 1) as usize as _), nShow: SW_SHOWNORMAL.0, ptInvoke: p, ..Default::default() };
            if let Err(e) = m.InvokeCommand(&i as *const _ as _) { if WIN32_ERROR::from_error(&e) != Some(ERROR_CANCELLED) { eprintln!("menu da área de trabalho: {e}") } }
        }
    } }
}
/// Quem desenha os ícones: a vista e a lista dentro dela.
pub unsafe fn icones() -> Option<(HWND, HWND)> {
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL { if let Ok(d) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) { if !d.is_invalid() { *(l.0 as *mut isize) = d.0 as isize; return FALSE } } TRUE }
    let mut d = 0isize; let _ = EnumWindows(Some(uma), LPARAM(&mut d as *mut _ as isize));
    let d = HWND(d as _); if d.is_invalid() { return None }
    Some((d, FindWindowExW(Some(d), None, w!("SysListView32"), None).unwrap_or(d)))
}

// ---------- o gancho ----------
static FILA: OnceLock<mpsc::Sender<Pedido>> = OnceLock::new();
enum Pedido { Apertou(POINT), Fechar }
unsafe fn na_area(p: POINT) -> bool {
    let mut n = [0u16; 32];
    let t = GetClassNameW(GetAncestor(WindowFromPoint(p), GA_ROOT), &mut n) as usize;
    matches!(String::from_utf16_lossy(&n[..t]).as_str(), "Progman" | "WorkerW")
}
unsafe extern "system" fn mouse(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 && w.0 as u32 != WM_MOUSEMOVE {
        let i = &*(l.0 as *const MSLLHOOKSTRUCT);
        let falar = |p| if let Some(f) = FILA.get() { let _ = f.send(p); };
        match w.0 as u32 {
            _ if i.dwExtraInfo == NOSSO => {}
            WM_RBUTTONDOWN if na_area(i.pt) && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 => {
                // Outro clique com o menu aberto troca ele de lugar.
                if ABERTO.load(SeqCst) { falar(Pedido::Fechar) }
                if APERTO.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() { falar(Pedido::Apertou(i.pt)) }
                return LRESULT(1);
            }
            WM_RBUTTONUP => {
                if APERTO.compare_exchange(1, 2, SeqCst, SeqCst).is_ok() || APERTO.compare_exchange(3, 0, SeqCst, SeqCst).is_ok() || APERTO.load(SeqCst) == 2 { return LRESULT(1) }
            }
            WM_LBUTTONDOWN | WM_MBUTTONDOWN if ABERTO.load(SeqCst) && na_area(i.pt) => falar(Pedido::Fechar),
            _ => {}
        }
    }
    CallNextHookEx(None, n, w, l)
}
pub fn iniciar(app: AppHandle) {
    let (tx, rx) = mpsc::channel(); let _ = FILA.set(tx);
    let de = app.clone();
    // Quem trabalha é outra thread: o Windows desliga, sem avisar, o gancho que demora.
    thread::spawn(move || for p in rx { match p { Pedido::Fechar => esconder(&de), Pedido::Apertou(p) => { let a = de.clone(); thread::spawn(move || atender(a, p)); } } });
    thread::spawn(move || unsafe {
        let modulo = GetModuleHandleW(None).map(HINSTANCE::from).ok();
        let mut gancho: Option<(HHOOK, Instant)> = None;
        SetTimer(None, 0, 100, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message != WM_TIMER { continue }
            let mut p = POINT::default();
            // Quem trocou os botões do mouse fica com o do Windows: aqui o gancho vê os dois ao contrário.
            let sim = quer(&app) && GetSystemMetrics(SM_SWAPBUTTON) == 0 && !vigia::coberta() && GetCursorPos(&mut p).is_ok() && na_area(p) || APERTO.load(SeqCst) != 0;
            if let Some((g, desde)) = gancho { if !sim || desde.elapsed() > Duration::from_secs(60) && APERTO.load(SeqCst) == 0 { let _ = UnhookWindowsHookEx(g); gancho = None } }
            if sim && gancho.is_none() { gancho = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), modulo, 0).ok().map(|g| (g, Instant::now())) }
        }
    });
    // Já deixa os nomes aprendidos, para o primeiro clique não esperar.
    thread::spawn(|| { thread::sleep(Duration::from_secs(8)); unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } aprender() });
}
#[tauri::command]
pub fn area_pronta() { PRONTA.store(true, SeqCst) }
#[tauri::command(async)]
pub fn area_escolher(app: AppHandle, id: u32) { let s = SESSAO.lock().unwrap().take(); esconder(&app); if let Some(s) = s { let _ = s.send(id); } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_texto_do_windows() {
        assert_eq!(texto("&Desfazer Excluir\tCtrl+Z"), ("Desfazer Excluir".into(), "Ctrl+Z".into()));
        assert_eq!(texto("Salvar && sair").0, "Salvar & sair"); assert_eq!(texto("表示(&V)").0, "表示"); assert_eq!(texto("Copiar (2)").0, "Copiar (2)");
    }
    #[test] fn sempre_dentro_da_tela() {
        let t = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        // No meio, na beira e no canto: o menu e o lado dele cabem sempre.
        for (px, direita, ao_lado) in [(600, true, true), (1500, true, false), (1900, false, false)] {
            let (x, (dx, _), d, l) = lugar(POINT { x: px, y: 300 }, t, 1.0); assert_eq!((d, l), (direita, ao_lado), "{px}");
            assert!(x >= 0 && x + LARGURA as i32 <= 1920 && (dx + x as f64 - px as f64).abs() < 1.0, "{px} {x}");
        }
    }
    #[test] fn arruma_sem_perder_nada() {
        let l = |id, nome: &str, separa| Linha { id, nome: nome.into(), separa, ..Default::default() };
        let v: HashMap<String, String> = [("Pasta", "NewFolder"), ("Texto", ".txt"), ("Tela", "Display"), ("Git", "git_gui")].map(|(a, b)| (a.into(), b.into())).into();
        let todas = vec![Linha { sub: vec![Linha { marca: "ponto", ..l(1, "Médios", false) }], ..l(0, "Exibir", false) }, l(4, "Atualizar", false), Linha { apagada: true, ..l(3, "Colar", true) }, Linha { tecla: "Ctrl+Z".into(), ..l(2, "Desfazer", false) }, l(8, "Git", false), Linha { sub: vec![l(21, "Pasta", false), l(30, "Texto", false)], ..l(0, "Novo", true) }, l(91, "Tela", true)];
        let r = arrumar(todas, &v, "Mais opções");
        assert_eq!(r.iter().map(|l| l.nome.as_str()).collect::<Vec<_>>(), ["Exibir", "Atualizar", "Desfazer", "Novo", "Papel de parede", "Widgets", "Tela", "Mais opções"]);
        assert_eq!(r.iter().map(|l| l.icone.as_str()).collect::<Vec<_>>(), ["grade", "reiniciar", "desfazer", "mais", "filmadora", "painel", "monitor", "reticencias"]);
        assert_eq!((r[3].sub[1].icone.as_str(), r[7].sub[0].id, r[2].separa, r[1].separa), ("tipo:txt", 8, true, false));
    }
    /// Lê o menu de verdade, sem escolher nada. `cargo test area -- --ignored --nocapture`
    #[test] #[ignore] fn o_de_verdade() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); aprender(); let t = Instant::now(); let v = vista().unwrap(); let m: IContextMenu = v.GetItemObject(SVGIO_BACKGROUND).unwrap(); let p = abrir_menu(&m).unwrap(); let l = ler(&m, p.0, false, 0);
        println!("{:?}", t.elapsed()); for l in arrumar(l, &VERBOS.lock().unwrap().as_ref().unwrap().1, "Mais opções") { println!("{}{} [{}] {}", if l.separa { "---\n" } else { "" }, l.nome, l.icone, l.sub.iter().map(|s| format!("{}{}<{}>", s.nome, s.marca, s.icone)).collect::<Vec<_>>().join(" | ")) }
        let mut p = POINT::default(); let _ = GetCursorPos(&mut p); println!("mouse na área {} ícone {}", na_area(p), num_icone(p));
    } }
}
