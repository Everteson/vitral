//! Ícones que os apps põem ao lado do relógio. O Windows não deixa ler essa lista, então fazemos como outras barras:
//! uma janela com o nome da barra (`Shell_TrayWnd`) recebe os pedidos dos apps, anota e repassa tudo para a barra de
//! verdade, que continua funcionando igual. Se o Vitral fechar, os apps voltam a falar direto com ela. Nada é injetado.
use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, thread, time::Duration};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::VIRTUAL_KEY, WindowsAndMessaging::*}}};
use crate::{apps, config::Guardada, dock, vigia};

const BARRA: PCWSTR = w!("Shell_TrayWnd");

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Icone { pub id: String, pub app: String, pub dica: String, pub imagem: Option<String> }

#[derive(Clone, Debug)]
struct Guardado { dono: isize, uid: u32, aviso: u32, versao: u32, escondido: bool, dica: String, imagem: Option<String>, app: String }

static ICONES: Mutex<Option<HashMap<String, Guardado>>> = Mutex::new(None);
static MUDOU: AtomicBool = AtomicBool::new(false);
static NOSSA: AtomicIsize = AtomicIsize::new(0);
static DIRETO: AtomicBool = AtomicBool::new(false);

/// A barra do Windows de verdade. A nossa tem o mesmo nome, por isso não dá para usar `FindWindow` direto.
pub fn barra_real() -> Option<HWND> {
    let mut h = HWND::default();
    loop {
        h = unsafe { FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), BARRA, None) }.ok().filter(|h| !h.is_invalid())?;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid != std::process::id() { return Some(h) }
    }
}

pub fn iniciar(app: AppHandle) {
    thread::spawn(move || {
        // No login, o Explorer ainda está montando a barra dele: a nossa só entra na frente depois.
        if crate::partida::sozinho() { thread::sleep(Duration::from_secs(2)) }
        loop {
        if app.state::<Guardada>().ler().bandeja.ligada { if let Err(e) = unsafe { receber(&app) } { eprintln!("bandeja: {e}"); thread::sleep(Duration::from_secs(10)) } }
        thread::sleep(Duration::from_millis(500));
        }
    });
}

unsafe fn receber(app: &AppHandle) -> Result<()> {
    let modulo = GetModuleHandleW(None)?;
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensagem), hInstance: modulo.into(), lpszClassName: BARRA, ..Default::default() });
    let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, BARRA, None, WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 0, 0, None, None, Some(modulo.into()), None)?;
    let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
    NOSSA.store(h.0 as isize, Relaxed);
    na_frente(h);
    // É assim que o Explorer avisa que a barra nasceu, e cada app manda o ícone dele de novo.
    let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
    SetTimer(Some(h), 1, 250, None);
    let (mut m, mut volta) = (MSG::default(), 0u32);
    while GetMessageW(&mut m, None, 0, 0).as_bool() {
        if m.message != WM_TIMER { DispatchMessageW(&m); continue }
        volta = volta.wrapping_add(1);
        na_frente(h);
        if volta % 8 == 0 {
            if !app.state::<Guardada>().ler().bandeja.ligada { break }
            // App que fechou sem se despedir deixa o ícone para trás.
            let mut l = ICONES.lock().unwrap();
            let l = l.get_or_insert_default();
            let antes = l.len();
            l.retain(|_, i| IsWindow(Some(HWND(i.dono as _))).as_bool());
            if l.len() != antes { MUDOU.store(true, Relaxed) }
        }
        // Tem app que troca o ícone toda hora; com o dock escondido, ninguém precisa saber.
        if dock::bandeja_visivel() && MUDOU.swap(false, Relaxed) { let _ = app.emit_to("dock", "bandeja", ler()); }
    }
    NOSSA.store(0, Relaxed);
    let _ = DestroyWindow(h);
    ICONES.lock().unwrap().take();
    let _ = app.emit_to("dock", "bandeja", Vec::<Icone>::new());
    Ok(())
}
/// Os apps falam com a primeira janela que acharem com esse nome, e ela precisa ser a nossa.
unsafe fn na_frente(h: HWND) {
    if DIRETO.load(Relaxed) { return }
    if FindWindowW(BARRA, None).ok() != Some(h) { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING); }
}

/// Para o próprio Vitral reservar espaço na tela. Se quem pede e quem atende são o mesmo processo, o Windows manda um endereço de
/// memória que o Explorer não consegue ler, e a reserva se perde. Por um instante a nossa barra sai da frente.
pub fn direto<T>(f: impl FnOnce() -> T) -> T {
    let h = HWND(NOSSA.load(Relaxed) as _);
    if h.is_invalid() { return f() }
    DIRETO.store(true, Relaxed);
    unsafe { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING); }
    let r = f();
    DIRETO.store(false, Relaxed);
    unsafe { na_frente(h) };
    r
}

unsafe extern "system" fn mensagem(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COPYDATA if lp.0 != 0 => {
            let c = &*(lp.0 as *const COPYDATASTRUCT);
            let dados = if c.lpData.is_null() { &[][..] } else { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
            // 1 é pedido de ícone; 3 é "onde está meu ícone?"; 0 é espaço reservado na tela.
            let nosso = c.dwData == 1 && Pedido::ler(dados).is_some_and(|p| anotar(p));
            let real = repassar(msg, wp, lp);
            if c.dwData == 3 && real.0 == 0 { return onde(dados) }
            if nosso { LRESULT(1) } else { real }
        }
        WM_COMMAND => repassar(msg, wp, lp),
        m if m >= WM_USER => repassar(msg, wp, lp),
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
unsafe fn repassar(msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut r = 0usize;
    if let Some(b) = barra_real() { SendMessageTimeoutW(b, msg, wp, lp, SMTO_ABORTIFHUNG, 1500, Some(&mut r)); }
    LRESULT(r as isize)
}
/// Com a barra do Windows escondida, ela não sabe onde o ícone está. Quem pergunta acabou de ser clicado: é onde está o mouse.
unsafe fn onde(dados: &[u8]) -> LRESULT {
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let lado = if u32_em(dados, 4) == Some(2) { 16 } else { 0 };
    LRESULT((((p.y - 8 + lado) as u16 as u32) << 16 | (p.x - 8 + lado) as u16 as u32) as isize)
}

fn u32_em(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn texto_em(b: &[u8], i: usize, letras: usize) -> String {
    let v: Vec<u16> = b.get(i..).unwrap_or_default().chunks_exact(2).take(letras).map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&v)
}

/// Um `Shell_NotifyIcon` como ele viaja: sempre no formato de 32 bits, depois de uma marca e do tipo do pedido.
#[derive(Debug, PartialEq)]
struct Pedido { tipo: u32, dono: isize, uid: u32, marcas: u32, aviso: u32, icone: isize, dica: String, estado: u32, mascara: u32, versao: u32, guid: Option<u128> }
impl Pedido {
    fn ler(b: &[u8]) -> Option<Self> {
        if u32_em(b, 0)? != 0x3475_3423 { return None }
        let n = b.get(8..)?;
        let marcas = u32_em(n, 12)?;
        Some(Self {
            tipo: u32_em(b, 4)?, dono: u32_em(n, 4)? as i32 as isize, uid: u32_em(n, 8)?, marcas, aviso: u32_em(n, 16)?, icone: u32_em(n, 20)? as i32 as isize,
            dica: texto_em(n, 24, 128), estado: u32_em(n, 280).unwrap_or(0), mascara: u32_em(n, 284).unwrap_or(0), versao: u32_em(n, 800).unwrap_or(0),
            guid: (marcas & 0x20 != 0).then(|| n.get(936..952)).flatten().map(|g| u128::from_le_bytes(g.try_into().unwrap())),
        })
    }
    fn chave(&self) -> String { self.guid.map_or_else(|| format!("{:x}-{:x}", self.dono, self.uid), |g| format!("g{g:x}")) }
}

unsafe fn anotar(p: Pedido) -> bool {
    const ADICIONAR: u32 = 0;
    const MUDAR: u32 = 1;
    const TIRAR: u32 = 2;
    const VERSAO: u32 = 4;
    let mut l = ICONES.lock().unwrap();
    let l = l.get_or_insert_default();
    let chave = p.chave();
    match p.tipo {
        TIRAR => { if l.remove(&chave).is_some() { MUDOU.store(true, Relaxed) } true }
        VERSAO => { if let Some(i) = l.get_mut(&chave) { i.versao = p.versao } true }
        ADICIONAR | MUDAR => {
            // Mudança de quem ainda não conhecemos serve de apresentação, desde que traga o desenho.
            if !l.contains_key(&chave) && p.marcas & 2 == 0 { return false }
            let i = l.entry(chave).or_insert_with(|| Guardado { dono: p.dono, uid: p.uid, aviso: 0, versao: 0, escondido: false, dica: String::new(), imagem: None, app: programa(HWND(p.dono as _)) });
            if p.marcas & 1 != 0 { i.aviso = p.aviso }
            if p.marcas & 2 != 0 { let nova = apps::desenho(HICON(p.icone as _)); if nova.is_some() && nova != i.imagem { i.imagem = nova; MUDOU.store(true, Relaxed) } }
            if p.marcas & 4 != 0 && p.dica != i.dica { i.dica = p.dica; MUDOU.store(true, Relaxed) }
            if p.marcas & 8 != 0 && p.mascara & 1 != 0 && i.escondido != (p.estado & 1 != 0) { i.escondido = !i.escondido; MUDOU.store(true, Relaxed) }
            true
        }
        _ => false,
    }
}
/// Nome do arquivo do programa, que não muda de um dia para o outro: serve para ordenar e para esconder.
unsafe fn programa(h: HWND) -> String {
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return "desconhecido".into() };
    let (mut b, mut n) = ([0u16; 512], 512u32);
    let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
    let _ = CloseHandle(p);
    if r.is_err() { return "desconhecido".into() }
    let c = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
    c.rsplit('\\').next().unwrap_or(&c).trim_end_matches(".exe").to_string()
}

/// Rede, som e bateria do Windows têm sempre o mesmo código, que só muda no último dígito. No lugar deles vão os nossos, no estilo do tema.
fn do_windows(id: &str) -> bool { id.len() == 33 && id.starts_with("g9c5b7db61ce4c182422923e37820ae7") }

/// Em ordem de programa, para cada um ficar sempre no mesmo lugar.
pub fn ler() -> Vec<Icone> {
    let l = ICONES.lock().unwrap();
    let mut v: Vec<Icone> = l.iter().flatten().filter(|(id, i)| !i.escondido && i.imagem.is_some() && !do_windows(id)).map(|(id, i)| Icone { id: id.clone(), app: i.app.clone(), dica: i.dica.clone(), imagem: i.imagem.clone() }).collect();
    v.sort_by(|a, b| (&a.app, &a.id).cmp(&(&b.app, &b.id)));
    v
}

/// Entrega o clique ao dono do ícone, do jeito que a barra do Windows entregaria.
pub fn clicar(id: &str, botao: &str) -> std::result::Result<(), String> {
    let Some(i) = ICONES.lock().unwrap().iter().flatten().find(|(k, _)| *k == id).map(|(_, i)| i.clone()) else { return Err("Esse ícone não existe mais.".into()) };
    const SELECIONOU: u32 = WM_USER;
    let avisos: &[u32] = match botao { "direito" => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU], "meio" => &[WM_MBUTTONDOWN, WM_MBUTTONUP], "duplo" => &[WM_LBUTTONDBLCLK, WM_LBUTTONUP], _ => &[WM_LBUTTONDOWN, WM_LBUTTONUP, SELECIONOU] };
    // O menu do app precisa poder vir para a frente.
    vigia::adiar_foco(2500);
    unsafe {
        let (dono, mut pid, mut p) = (HWND(i.dono as _), 0, POINT::default());
        GetWindowThreadProcessId(dono, Some(&mut pid));
        // Quem recebeu o clique foi o navegador embutido; uma tecla sem função nos dá o direito de passar a vez ao app.
        if AllowSetForegroundWindow(pid).is_err() { dock::teclar(&[VIRTUAL_KEY(0xE8)]); let _ = AllowSetForegroundWindow(pid); }
        let _ = GetCursorPos(&mut p);
        for a in avisos {
            // Os dois últimos avisos só existem para quem pediu a versão 3 ou mais nova.
            if matches!(*a, WM_CONTEXTMENU | SELECIONOU) && i.versao < 3 { continue }
            let (w, l) = pacote(i.versao, i.uid, *a, p);
            let _ = SendNotifyMessageW(dono, i.aviso, WPARAM(w), LPARAM(l));
        }
    }
    Ok(())
}
/// Na versão 4 vai a posição do mouse; antes dela, só o número do ícone.
fn pacote(versao: u32, uid: u32, aviso: u32, p: POINT) -> (usize, isize) {
    if versao >= 4 { (((p.y as u16 as usize) << 16) | p.x as u16 as usize, ((uid as u16 as isize) << 16) | aviso as isize) } else { (uid as usize, aviso as isize) }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn pedido() -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut por = |i: usize, v: u32| b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        por(0, 0x3475_3423); por(4, 1); por(8, 956); por(12, 0x00AB_1234); por(16, 7); por(20, 1 | 2 | 4); por(24, 0x8001); por(28, 0xFFFF_8001); por(8 + 800, 4);
        for (i, c) in "Olá".encode_utf16().enumerate() { b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes()) }
        b
    }
    #[test]
    fn le_o_pedido_de_icone() {
        let p = Pedido::ler(&pedido()).unwrap();
        assert_eq!((p.tipo, p.dono, p.uid, p.aviso, p.dica.as_str(), p.versao, p.guid), (1, 0x00AB_1234, 7, 0x8001, "Olá", 4, None));
        assert_eq!(p.icone, 0xFFFF_8001u32 as i32 as isize, "identificador de 32 bits com sinal");
        assert_eq!(p.chave(), "ab1234-7");
        assert!(Pedido::ler(&pedido()[..20]).is_none() && Pedido::ler(&[0; 964]).is_none());
        let mut g = pedido(); g[20] |= 0x20; g[8 + 936] = 5;
        assert_eq!(Pedido::ler(&g).unwrap().chave(), "g5");
    }
    #[test]
    fn os_do_windows_dao_lugar_aos_nossos() {
        assert!(do_windows("g9c5b7db61ce4c182422923e37820ae73") && do_windows("g9c5b7db61ce4c182422923e37820ae74"));
        assert!(!do_windows("g33390eaa0fcf32b047adf405ba82e2dc") && !do_windows("ab1234-7"));
    }
    #[test]
    fn clique_nas_duas_versoes() {
        let p = POINT { x: 2400, y: 1420 };
        assert_eq!(pacote(0, 7, WM_LBUTTONUP, p), (7, WM_LBUTTONUP as isize));
        assert_eq!(pacote(4, 7, WM_CONTEXTMENU, p), ((1420 << 16) | 2400, (7 << 16) | WM_CONTEXTMENU as isize));
    }
}
