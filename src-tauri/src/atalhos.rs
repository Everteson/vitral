//! Win + A abre o nosso painel rápido, Win + N a agenda, Win + W o dashboard, Win + E o Acervo, Win + V os copiados, Win + Z o encaixe, Win + Shift + S a captura, Win + Shift + R a gravação, e Win sozinho, Win + S e Win + Q o Iniciar. E o Alt + Tab, e o Ctrl + G nas janelas de abrir e salvar.
//! O Windows já é dono delas, e o `Win + A` fica preso no ShellHost, que nem reiniciando o Explorer solta.
//! Por isso um gancho de teclado: ele olha só estas combinações, não guarda tecla nenhuma, e sai de cena
//! em tela cheia, para não dividir o teclado com jogo.
use std::{sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc, OnceLock}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Registry::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};
use crate::{alternador, config::Guardada, iniciar as menu, vigia, Painel};

/// Tecla sem uso, apertada por nós: sem ela, soltar o Win sozinho abriria o menu Iniciar.
const NADA: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
#[derive(Clone, Copy)]
enum Pedido { Abrir(Painel), Copiados, Encaixe, Captura, Gravar, Pulso, SairDaCaptura, Arquivos, Saltar, Menu, Buscar, Janela { volta: bool }, Seta(i32, i32), Escolher, Desistir, Volume(i8) }
/// O que a letra faz junto com o Win, se a pessoa ligou.
fn da_letra(vk: u32, letras: bool, menu: bool, arquivos: bool, copiados: bool, encaixe: bool) -> Option<Pedido> {
    match char::from_u32(vk)? {
        'A' if letras => Some(Pedido::Abrir(Painel::Rapido)),
        'N' if letras => Some(Pedido::Abrir(Painel::Agenda)),
        'W' if letras => Some(Pedido::Abrir(Painel::Dash)),
        'E' if arquivos => Some(Pedido::Arquivos),
        'V' if copiados => Some(Pedido::Copiados),
        'Z' if encaixe => Some(Pedido::Encaixe),
        // As duas abrem a pesquisa do Windows, e no nosso a busca fica no Iniciar.
        'S' | 'Q' if menu => Some(Pedido::Buscar),
        _ => None,
    }
}
static FILA: OnceLock<mpsc::Sender<Pedido>> = OnceLock::new();
static LETRAS: AtomicBool = AtomicBool::new(false);
static MENU: AtomicBool = AtomicBool::new(false);
static ALT_TAB: AtomicBool = AtomicBool::new(false);
static ARQUIVOS: AtomicBool = AtomicBool::new(false);
static COPIADOS: AtomicBool = AtomicBool::new(false);
static ENCAIXE: AtomicBool = AtomicBool::new(false);
static CAPTURA: AtomicBool = AtomicBool::new(false);
static GRAVAR: AtomicBool = AtomicBool::new(false);
static PRINT: AtomicBool = AtomicBool::new(false);
static PULSO: AtomicBool = AtomicBool::new(false);
static SALTAR: AtomicBool = AtomicBool::new(false);
static VOLUME: AtomicBool = AtomicBool::new(false);
/// Alt apertado e o nosso Alt + Tab em andamento.
static TROCANDO: AtomicBool = AtomicBool::new(false);
/// O Win desceu e nenhuma outra tecla veio depois.
static SOZINHO: AtomicBool = AtomicBool::new(false);
/// Assina as teclas que nós mesmos apertamos, para o gancho deixar passar.
const NOSSA: usize = 0x5669_7472;
/// A tecla que engolimos ao descer; a subida dela também não pode vazar.
static ENGOLIDA: AtomicU32 = AtomicU32::new(0);

pub fn iniciar(app: AppHandle) {
    devolver_registro(&app);
    let (tx, rx) = mpsc::channel();
    let _ = FILA.set(tx);
    // Quem abre o painel é outra thread: o Windows desliga, sem avisar, o gancho que demora a responder.
    let app2 = app.clone();
    thread::spawn(move || for pedido in rx {
        match pedido {
            Pedido::Abrir(painel) => { apertar(NADA); unsafe { fechar_o_do_windows(); } crate::alternar(&app2, painel, true) }
            Pedido::Copiados => { apertar(NADA); unsafe { fechar_o_do_windows(); } crate::copiados::alternar(&app2) }
            Pedido::Encaixe => { apertar(NADA); unsafe { fechar_o_do_windows(); } crate::encaixe::abrir_escolha(&app2) }
            Pedido::Captura => { apertar(NADA); crate::captura::abrir(&app2) }
            Pedido::Gravar => { apertar(NADA); crate::captura::gravar_agora(&app2) }
            Pedido::Pulso => crate::pulso::abrir(),
            Pedido::Volume(q) => crate::mixer::tecla_de_volume(&app2, q),
            Pedido::SairDaCaptura => crate::captura::sair(&app2, false),
            Pedido::Arquivos => { apertar(NADA); crate::acervo::abrir_inicio() }
            Pedido::Saltar => crate::acervo::saltar::saltar(),
            Pedido::Janela { volta } => alternador::andar(&app2, volta),
            Pedido::Seta(x, y) => { let _ = app2.emit_to(alternador::NOME, "alternar-seta", (x, y)); }
            Pedido::Escolher => alternador::escolher(&app2, None),
            Pedido::Desistir => alternador::cancelar(&app2),
            Pedido::Buscar => { apertar(NADA); unsafe { fechar_o_do_windows(); } menu::alternar(&app2, crate::beirada::Lado::Dock) }
            // O gancho segurou a subida do Win. Ela vai agora, depois de uma tecla sem uso, e assim o Iniciar do Windows não abre.
            // Com o Iniciar do Windows aberto, o Win só fecha ele.
            Pedido::Menu => { mandar(&[(NADA, true), (NADA, false), (VK_LWIN, false)]); if unsafe { !fechar_o_do_windows() } { menu::alternar(&app2, crate::beirada::Lado::Dock) } }
        }
    });
    thread::spawn(move || unsafe {
        let modulo = GetModuleHandleW(None).map(HINSTANCE::from).ok();
        let mut gancho: Option<(HHOOK, Instant)> = None;
        SetTimer(None, 0, 400, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message != WM_TIMER { continue }
            let c = app.state::<Guardada>().ler();
            LETRAS.store(c.windows.atalhos, Relaxed);
            MENU.store(c.iniciar.ligado && c.iniciar.tecla, Relaxed);
            ALT_TAB.store(c.windows.alt_tab, Relaxed);
            ARQUIVOS.store(c.acervo.no_lugar, Relaxed);
            COPIADOS.store(c.copiados.ligado && c.copiados.tecla, Relaxed);
            ENCAIXE.store(c.encaixe.ligado && c.encaixe.tecla, Relaxed);
            CAPTURA.store(c.captura.ligada && c.captura.tecla, Relaxed);
            GRAVAR.store(c.captura.ligada && c.captura.gravar, Relaxed);
            PRINT.store(c.captura.ligada && c.captura.print, Relaxed);
            PULSO.store(c.pulso.tecla, Relaxed);
            SALTAR.store(c.acervo.no_lugar && c.acervo.saltar, Relaxed);
            VOLUME.store(c.ilha.volume, Relaxed);
            crate::acervo::tomar::ligar(c.acervo.no_lugar && c.acervo.tomar);
            let quer = (c.ilha.volume || c.pulso.tecla || c.encaixe.ligado && c.encaixe.tecla || c.captura.ligada && (c.captura.tecla || c.captura.print || c.captura.gravar) || c.copiados.ligado && c.copiados.tecla || c.acervo.no_lugar || c.windows.atalhos || c.windows.alt_tab || c.iniciar.ligado && c.iniciar.tecla) && !vigia::coberta();
            // Refaz de minuto em minuto, para o caso de o Windows ter desligado numa hora de PC travado.
            if let Some((g, desde)) = gancho {
                if !quer || (desde.elapsed() > Duration::from_secs(60) && ENGOLIDA.load(Relaxed) == 0) { let _ = UnhookWindowsHookEx(g); gancho = None; ENGOLIDA.store(0, Relaxed) }
            }
            if quer && gancho.is_none() { gancho = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tecla), modulo, 0).ok().map(|g| (g, Instant::now())) }
        }
    });
}

/// Ctrl + V, por nós.
pub fn colar() { mandar(&[(VK_CONTROL, true), (VIRTUAL_KEY(b'V' as u16), true), (VIRTUAL_KEY(b'V' as u16), false), (VK_CONTROL, false)]) }
/// Aperta uma tecla que não faz nada.
pub fn disfarcar() { apertar(NADA) }
fn apertar(k: VIRTUAL_KEY) { mandar(&[(k, true), (k, false)]) }
fn mandar(teclas: &[(VIRTUAL_KEY, bool)]) {
    let v: Vec<INPUT> = teclas.iter().map(|(k, desce)| {
        let mut f = if *desce { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
        if *k == VK_LWIN { f |= KEYEVENTF_EXTENDEDKEY }
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: f, dwExtraInfo: NOSSA, ..Default::default() } } }
    }).collect();
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) };
}

/// Com o Iniciar ou o painel rápido do Windows aberto, o nosso não consegue vir para a frente. Esc fecha o dele, depois que o Win solta. Diz se tinha um.
unsafe fn fechar_o_do_windows() -> bool {
    if !vigia::do_sistema(GetForegroundWindow()) { return false }
    for _ in 0..60 {
        if GetAsyncKeyState(VK_LWIN.0 as i32) >= 0 && GetAsyncKeyState(VK_RWIN.0 as i32) >= 0 { break }
        thread::sleep(Duration::from_millis(10));
    }
    apertar(VK_ESCAPE);
    thread::sleep(Duration::from_millis(150));
    true
}

/// Roda a cada tecla do PC, então só compara e sai; o trabalho fica para a fila.
unsafe extern "system" fn tecla(codigo: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if codigo >= 0 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        let (vk, descendo) = (k.vkCode, matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN));
        if k.dwExtraInfo == NOSSA { return CallNextHookEx(None, codigo, wp, lp) }
        // As teclas de volume mudam aqui e aparecem na ilha: o balão do Windows não precisa vir. Segurar o mudo não fica piscando.
        if VOLUME.load(Relaxed) { if let Some(q) = de_volume(vk) {
            if !descendo { if q == 0 { ENGOLIDA.store(0, Relaxed) } return LRESULT(1) }
            if q != 0 || ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(Pedido::Volume(q)); } }
            return LRESULT(1);
        } }
        if ALT_TAB.load(Relaxed) && trocar_janela(vk, descendo) { return LRESULT(1) }
        if vk == VK_LWIN.0 as u32 {
            // Segurar repete a descida; só a primeira, com a tecla ainda solta, começa a conta.
            if descendo { if GetAsyncKeyState(VK_LWIN.0 as i32) >= 0 { SOZINHO.store(!com_outra(), Relaxed) } }
            else if SOZINHO.swap(false, Relaxed) && MENU.load(Relaxed) { if let Some(f) = FILA.get() { if f.send(Pedido::Menu).is_ok() { return LRESULT(1) } } }
        } else if descendo { SOZINHO.store(false, Relaxed) }
        // Ctrl + G, e só com uma janela de abrir ou salvar na frente. Em qualquer outra, a tecla segue para o programa.
        if vk == 'G' as u32 && SALTAR.load(Relaxed) {
            if descendo && apertada(VK_CONTROL) && !apertada(VK_MENU) && !apertada(VK_SHIFT) && !apertada(VK_LWIN) && crate::acervo::saltar::na_frente() {
                if ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(Pedido::Saltar); } }
                return LRESULT(1);
            }
            if !descendo && ENGOLIDA.load(Relaxed) == vk { ENGOLIDA.store(0, Relaxed); return LRESULT(1) }
        }
        // Ctrl + Shift + Esc. Com Alt ou Win junto, continua do Windows.
        if vk == VK_ESCAPE.0 as u32 && (PULSO.load(Relaxed) && descendo && apertada(VK_CONTROL) && apertada(VK_SHIFT) && !apertada(VK_MENU) && !apertada(VK_LWIN) || !descendo && ENGOLIDA.load(Relaxed) == vk) {
            if !descendo { ENGOLIDA.store(0, Relaxed) } else if ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(Pedido::Pulso); } }
            return LRESULT(1);
        }
        if vk == VK_ESCAPE.0 as u32 && descendo && crate::captura::sem_teclado() { if let Some(f) = FILA.get() { let _ = f.send(Pedido::SairDaCaptura); } return LRESULT(1) }
        // Win + Shift + S, ou Print Screen sozinho. Com Alt ou Win, o Print Screen continua do Windows.
        let win = apertada(VK_LWIN) || apertada(VK_RWIN);
        if vk == 'S' as u32 && CAPTURA.load(Relaxed) && win && apertada(VK_SHIFT) && !apertada(VK_CONTROL) && !apertada(VK_MENU) || vk == VK_SNAPSHOT.0 as u32 && PRINT.load(Relaxed) && !win && !com_outra() || (vk == 'S' as u32 || vk == VK_SNAPSHOT.0 as u32) && !descendo && ENGOLIDA.load(Relaxed) == vk {
            if !descendo { ENGOLIDA.store(0, Relaxed) } else if ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(Pedido::Captura); } }
            return LRESULT(1);
        }
        if vk == 'R' as u32 && (GRAVAR.load(Relaxed) && win && apertada(VK_SHIFT) && !apertada(VK_CONTROL) && !apertada(VK_MENU) || !descendo && ENGOLIDA.load(Relaxed) == vk) {
            if !descendo { ENGOLIDA.store(0, Relaxed) } else if ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(Pedido::Gravar); } }
            return LRESULT(1);
        }
        if let Some(pedido) = da_letra(vk, LETRAS.load(Relaxed), MENU.load(Relaxed), ARQUIVOS.load(Relaxed), COPIADOS.load(Relaxed), ENCAIXE.load(Relaxed)) {
            if descendo && so_win() {
                // Segurar a tecla repete; só a primeira vez conta.
                if ENGOLIDA.swap(vk, Relaxed) != vk { if let Some(f) = FILA.get() { let _ = f.send(pedido); } }
                return LRESULT(1);
            }
            if !descendo && ENGOLIDA.load(Relaxed) == vk { ENGOLIDA.store(0, Relaxed); return LRESULT(1) }
        }
    }
    CallNextHookEx(None, codigo, wp, lp)
}
fn de_volume(vk: u32) -> Option<i8> { match VIRTUAL_KEY(vk as u16) { VK_VOLUME_UP => Some(1), VK_VOLUME_DOWN => Some(-1), VK_VOLUME_MUTE => Some(0), _ => None } }
/// As teclas do Alt + Tab. Diz se a tecla é nossa e não segue adiante.
unsafe fn trocar_janela(vk: u32, descendo: bool) -> bool {
    let enviar = |p| if let Some(f) = FILA.get() { let _ = f.send(p); };
    let trocando = TROCANDO.load(Relaxed);
    match VIRTUAL_KEY(vk as u16) {
        // Ctrl + Alt + Tab e Alt Gr continuam do Windows.
        VK_TAB if descendo && apertada(VK_MENU) && !apertada(VK_CONTROL) && !apertada(VK_LWIN) => {
            TROCANDO.store(true, Relaxed);
            enviar(Pedido::Janela { volta: apertada(VK_SHIFT) });
            true
        }
        VK_TAB => trocando && !descendo,
        // A subida do Alt segue adiante, senão o app de antes ficaria achando que ele está apertado.
        VK_LMENU | VK_RMENU | VK_MENU if trocando && !descendo => { TROCANDO.store(false, Relaxed); enviar(Pedido::Escolher); false }
        VK_ESCAPE if trocando && descendo => { TROCANDO.store(false, Relaxed); enviar(Pedido::Desistir); true }
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if trocando => {
            if descendo { enviar(match VIRTUAL_KEY(vk as u16) { VK_LEFT => Pedido::Seta(-1, 0), VK_RIGHT => Pedido::Seta(1, 0), VK_UP => Pedido::Seta(0, -1), _ => Pedido::Seta(0, 1) }) }
            true
        }
        _ => false,
    }
}
/// Win apertado, sem Ctrl, Alt nem Shift: Win + Shift + A e afins continuam do Windows.
unsafe fn so_win() -> bool {
    (apertada(VK_LWIN) || apertada(VK_RWIN)) && !com_outra()
}
unsafe fn com_outra() -> bool { apertada(VK_CONTROL) || apertada(VK_MENU) || apertada(VK_SHIFT) }
unsafe fn apertada(k: VIRTUAL_KEY) -> bool { GetAsyncKeyState(k.0 as i32) < 0 }

// ---------- limpeza do método antigo ----------
/// A versão anterior soltava as letras pelo `DisabledHotkeys` do Explorer. Tira só as que foram postas por nós.
fn devolver_registro(app: &AppHandle) {
    const CHAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    const VALOR: PCWSTR = w!("DisabledHotkeys");
    let cfg = app.state::<Guardada>();
    let nossas = cfg.ler().windows.letras;
    if nossas.is_empty() { return }
    let (mut b, mut n) = ([0u16; 128], 256u32);
    let feito = unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, CHAVE, VALOR, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) != ERROR_SUCCESS { ERROR_SUCCESS } else {
            let resto = tirar(&String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]), &nossas);
            let t = HSTRING::from(&resto);
            if resto.is_empty() { RegDeleteKeyValueW(HKEY_CURRENT_USER, CHAVE, VALOR) } else { RegSetKeyValueW(HKEY_CURRENT_USER, CHAVE, VALOR, REG_SZ.0, Some(t.as_ptr() as _), (t.len() as u32 + 1) * 2) }
        }
    };
    if feito == ERROR_SUCCESS { let _ = cfg.mudar(serde_json::json!({ "windows": { "letras": "" } })); }
}
fn tirar(atuais: &str, nossas: &str) -> String { atuais.chars().filter(|c| !nossas.contains(c.to_ascii_uppercase())).collect() }

#[cfg(test)]
mod testes {
    #[test]
    fn cada_letra_segue_a_sua_opcao() {
        use super::{da_letra, Pedido};
        let l = |c: char, a, b| da_letra(c as u32, a, b, false, false, false);
        assert!(l('E', true, true).is_none() && matches!(da_letra('E' as u32, false, false, true, false, false), Some(Pedido::Arquivos)));
        assert!(l('V', true, true).is_none() && matches!(da_letra('V' as u32, false, false, false, true, false), Some(Pedido::Copiados)) && matches!(da_letra('Z' as u32, false, false, false, false, true), Some(Pedido::Encaixe)) && l('Z', true, true).is_none());
        assert!(matches!(l('S', false, true), Some(Pedido::Buscar)) && matches!(l('Q', false, true), Some(Pedido::Buscar)) && l('S', true, false).is_none());
        assert!(matches!(l('A', true, false), Some(Pedido::Abrir(_))) && l('A', false, true).is_none() && l('R', true, true).is_none());
    }
    #[test]
    fn limpeza_so_tira_as_nossas() {
        assert_eq!(super::tirar("ASN", "N"), "AS");
        assert_eq!(super::tirar("AN", "AN"), "");
    }
}
