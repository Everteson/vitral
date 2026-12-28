//! Pastas que outro programa mandou o Windows abrir, e o "mostrar na pasta" do navegador, caem no Acervo.
//! Nada vai para o registro: trocar o programa das pastas por lá é o mesmo gesto de um vírus, e os antivírus acusam (aconteceu com o RustyFiles).
//! O Vitral percebe a janela do Explorer que nasce, deixa ela transparente, lê a pasta e o que está marcado, abre o mesmo lugar no Acervo e fecha a dele.
//! Com o Vitral fechado, ou se algo der errado no caminho, quem aparece é o Explorer de sempre. A ideia de vigiar a janela veio do estudo do RustyFiles (MIT).
use std::{collections::HashSet, path::Path, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, SystemInformation::GetTickCount64, Threading::GetCurrentThreadId, Variant::VARIANT}, UI::{Accessibility::*, Shell::*, WindowsAndMessaging::*}}};
use super::{caixa, casca, virtuais};
use crate::vigia;

static LIGADO: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Até quando a próxima janela do Explorer é um pedido nosso, e fica com ele.
static NOSSO_PEDIDO: AtomicU64 = AtomicU64::new(0);
/// As que a pessoa quis no Explorer, ou que não são pasta.
static DEIXADAS: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
static ESPERAS: Mutex<Vec<Espera>> = Mutex::new(vec![]);
/// Nasceram e ainda não apareceram, com o estilo que tinham. Só o processo da área de trabalho é vigiado aqui.
static PRONTAS: Mutex<Vec<(isize, isize)>> = Mutex::new(vec![]);

#[derive(Clone, PartialEq, Debug)]
struct Lugar { onde: String, marcados: Vec<String> }
enum Achado { Pasta(Lugar), DoWindows, Ainda }
enum Fase { Lendo { antes: Option<String>, desde: Instant }, Abrindo { janela: String, onde: String, marcou: bool, desde: Instant }, Fechando { desde: Instant } }
struct Espera { h: isize, estilo: isize, nasceu: Instant, fase: Fase }

/// Vamos abrir o Explorer de propósito.
pub fn deixar() { NOSSO_PEDIDO.store(unsafe { GetTickCount64() } + 6000, Relaxed) }
pub fn ligar(quer: bool) {
    if LIGADO.swap(quer, Relaxed) == quer { return }
    if quer { thread::spawn(|| unsafe { vigiar() }); } else { unsafe { let _ = PostThreadMessageW(THREAD.load(Relaxed), WM_QUIT, WPARAM(0), LPARAM(0)); } }
}
/// Nenhuma janela pode ficar transparente para trás.
pub fn parar() { LIGADO.store(false, Relaxed); for e in ESPERAS.lock().unwrap().drain(..) { unsafe { revelar(&e) } } }

/// Se o Vitral caiu bem na hora, a janela ficou transparente. Quem chama é a cópia que devolve a barra de tarefas, e o próprio Vitral quando volta.
pub fn resgatar() {
    unsafe extern "system" fn uma(h: HWND, _: LPARAM) -> BOOL {
        let mut a = 255u8;
        if do_explorer(h) && GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0 && GetLayeredWindowAttributes(h, None, Some(&mut a), None).is_ok() && a == 0 { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); }
        TRUE
    }
    unsafe { let _ = EnumWindows(Some(uma), LPARAM(0)); }
}
unsafe fn vigiar() {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    THREAD.store(GetCurrentThreadId(), Relaxed);
    resgatar();
    // As que já estavam abertas ficam como estão.
    unsafe extern "system" fn uma(h: HWND, _: LPARAM) -> BOOL { if do_explorer(h) && IsWindowVisible(h).as_bool() { DEIXADAS.lock().unwrap().get_or_insert_default().insert(h.0 as isize); } TRUE }
    let _ = EnumWindows(Some(uma), LPARAM(0));
    // Só avisa que uma janela apareceu ou sumiu. Nada nosso entra no Explorer.
    let g = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, None, Some(janela), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    // O nascimento, só no processo que cria as janelas de pasta. Se ele reiniciar, o aviso é religado na próxima janela.
    let nascer = || { let mut p = 0; GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)); (p, (p != 0).then(|| SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE, None, Some(nasceu), p, 0, WINEVENT_OUTOFCONTEXT))) };
    let mut n = nascer();
    let (mut m, mut relogio) = (MSG::default(), 0);
    while GetMessageW(&mut m, None, 0, 0).as_bool() {
        if m.message == WM_TIMER { andar() } else { DispatchMessageW(&m); }
        if m.message == WM_APP {
            let mut p = 0;
            GetWindowThreadProcessId(GetShellWindow(), Some(&mut p));
            if p != n.0 { if let Some(g) = n.1 { let _ = UnhookWinEvent(g); } n = nascer() }
        }
        // Sem ninguém esperando, a thread dorme de verdade.
        let tem = !ESPERAS.lock().unwrap().is_empty();
        if tem && relogio == 0 { relogio = SetTimer(None, 0, 30, None) } else if !tem && relogio != 0 { let _ = KillTimer(None, relogio); relogio = 0 }
    }
    if relogio != 0 { let _ = KillTimer(None, relogio); }
    let _ = UnhookWinEvent(g);
    if let Some(g) = n.1 { let _ = UnhookWinEvent(g); }
    for (h, estilo) in PRONTAS.lock().unwrap().drain(..) { SetWindowLongPtrW(HWND(h as _), GWL_EXSTYLE, estilo); }
    for e in ESPERAS.lock().unwrap().drain(..) { revelar(&e) }
    CoUninitialize();
}
unsafe fn do_explorer(h: HWND) -> bool { let mut c = [0u16; 32]; let n = GetClassNameW(h, &mut c) as usize; String::from_utf16_lossy(&c[..n]) == "CabinetWClass" }

/// Mudar o estilo espera a janela responder, e na hora de aparecer ela está ocupada: daria para ver ela por uns 4 quadros.
/// Então ela já nasce pronta para ficar transparente, mas opaca: o Windows pode criar uma janela escondida e só mostrar muito depois.
unsafe extern "system" fn nasceu(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, filho: i32, _: u32, _: u32) {
    if objeto != OBJID_WINDOW.0 || filho != 0 || h.is_invalid() || !do_explorer(h) || GetAncestor(h, GA_ROOT) != h { return }
    let estilo = GetWindowLongPtrW(h, GWL_EXSTYLE);
    if estilo & WS_EX_LAYERED.0 as isize != 0 { return }
    { let mut p = PRONTAS.lock().unwrap(); p.retain(|x| IsWindow(Some(HWND(x.0 as _))).as_bool() && x.0 != h.0 as isize); p.push((h.0 as isize, estilo)); }
    SetWindowLongPtrW(h, GWL_EXSTYLE, estilo | WS_EX_LAYERED.0 as isize);
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
    anotar(&format!("nasceu {:x}", h.0 as isize));
}
unsafe extern "system" fn janela(_: HWINEVENTHOOK, evento: u32, h: HWND, objeto: i32, filho: i32, _: u32, _: u32) {
    if objeto != OBJID_WINDOW.0 || filho != 0 || h.is_invalid() || !do_explorer(h) || GetAncestor(h, GA_ROOT) != h { return }
    let k = h.0 as isize;
    let mut d = DEIXADAS.lock().unwrap();
    let d = d.get_or_insert_default();
    // O Windows pode esconder uma janela fechada e usar de novo depois: aí é outro pedido.
    if evento == EVENT_OBJECT_HIDE { d.remove(&k); return }
    if d.contains(&k) || ESPERAS.lock().unwrap().iter().any(|e| e.h == k) { return }
    // Quem estava numa janela do Explorer e abriu outra (Ctrl + N, aba puxada para fora) quer continuar nele.
    let estava_nele = vigia::recentes().into_iter().find(|r| *r != k).is_some_and(|r| d.contains(&r));
    let pronta = { let mut p = PRONTAS.lock().unwrap(); p.iter().position(|x| x.0 == k).map(|i| p.remove(i).1) };
    if NOSSO_PEDIDO.swap(0, Relaxed) > GetTickCount64() || estava_nele { d.insert(k); if let Some(e) = pronta { SetWindowLongPtrW(h, GWL_EXSTYLE, e); } return }
    let agora = GetWindowLongPtrW(h, GWL_EXSTYLE);
    let estilo = pronta.map_or(agora, |_| agora & !(WS_EX_LAYERED.0 as isize));
    // Transparente, e não escondida: escondida, ela perderia o foco, e voltar para o Explorer daria uma piscada.
    if agora & WS_EX_LAYERED.0 as isize == 0 { SetWindowLongPtrW(h, GWL_EXSTYLE, agora | WS_EX_LAYERED.0 as isize); }
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
    anotar(&format!("apareceu {k:x}"));
    ESPERAS.lock().unwrap().push(Espera { h: k, estilo, nasceu: Instant::now(), fase: Fase::Lendo { antes: None, desde: Instant::now() } });
    // Este aviso chega por dentro do GetMessage, que não volta sozinho para o laço ligar o relógio.
    let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0));
}
unsafe fn revelar(e: &Espera) {
    let h = HWND(e.h as _);
    if !IsWindow(Some(h)).as_bool() { return }
    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
    if e.estilo & WS_EX_LAYERED.0 as isize == 0 { SetWindowLongPtrW(h, GWL_EXSTYLE, e.estilo); }
}
unsafe fn devolver(e: &Espera) { anotar("devolvida ao Explorer"); DEIXADAS.lock().unwrap().get_or_insert_default().insert(e.h); revelar(e) }

/// Roda a cada 30 ms, só enquanto tem janela esperando.
unsafe fn andar() {
    let esperas = std::mem::take(&mut *ESPERAS.lock().unwrap());
    let ficam: Vec<Espera> = esperas.into_iter().filter_map(|e| passo(e)).collect();
    ESPERAS.lock().unwrap().extend(ficam);
}
unsafe fn passo(mut e: Espera) -> Option<Espera> {
    let h = HWND(e.h as _);
    if !IsWindow(Some(h)).as_bool() { return None }
    match &mut e.fase {
        Fase::Lendo { antes, desde } => match ler(h) {
            Achado::DoWindows => { devolver(&e); return None }
            Achado::Ainda => if e.nasceu.elapsed() > Duration::from_secs(4) { devolver(&e); return None },
            Achado::Pasta(l) => {
                if antes.as_ref() != Some(&l.onde) { anotar(&format!("lugar {:?}", l)); *antes = Some(l.onde.clone()); *desde = Instant::now(); return Some(e) }
                // O Início pode ser só o ponto de partida de quem ainda vai para uma pasta. O arquivo marcado às vezes chega depois, e aí entra com a nossa já aberta.
                if l.onde.is_empty() && desde.elapsed() < Duration::from_millis(500) { return Some(e) }
                anotar(&format!("abre {:?}", l));
                let marcou = !l.marcados.is_empty();
                let janela = super::abrir_ou_trazer(&l.onde, &l.marcados);
                e.fase = Fase::Abrindo { janela, onde: l.onde, marcou, desde: Instant::now() };
            }
        },
        Fase::Abrindo { janela, onde, marcou, desde } => {
            let nossa = super::a_vista(janela);
            if nossa && !*marcou { if let Achado::Pasta(l) = ler(h) { if l.onde == *onde && !l.marcados.is_empty() { anotar("marca atrasada"); super::marcar(janela, &l.onde, &l.marcados); *marcou = true } } }
            // Fechar antes da nossa aparecer devolveria o foco para o programa de antes.
            if nossa && (*marcou || desde.elapsed() > Duration::from_millis(900)) || desde.elapsed() > Duration::from_secs(4) {
                anotar("fecha a dele");
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                e.fase = Fase::Fechando { desde: Instant::now() };
            }
        }
        Fase::Fechando { desde } => {
            if !IsWindowVisible(h).as_bool() { revelar(&e); return None }
            if desde.elapsed() > Duration::from_secs(3) { devolver(&e); return None }
        }
    }
    Some(e)
}

/// Onde essa janela está e o que está marcado nela. O próprio Explorer responde.
unsafe fn ler(h: HWND) -> Achado {
    let le = || -> Result<(IFolderView2, IShellItem)> {
        let todas: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        for i in 0..todas.Count()? {
            let Ok(d) = todas.Item(&VARIANT::from(i)) else { continue };
            if d.cast::<IWebBrowserApp>().and_then(|b| b.HWND()).map(|x| x.0 as isize) != Ok(h.0 as isize) { continue }
            let nav: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            let v: IFolderView2 = nav.QueryActiveShellView()?.cast()?;
            let id = v.GetFolder::<IPersistFolder2>()?.GetCurFolder()?;
            let item = SHCreateItemFromIDList(id);
            CoTaskMemFree(Some(id as _));
            return Ok((v, item?));
        }
        Err(E_FAIL.into())
    };
    let Ok((v, i)) = le() else { return Achado::Ainda };
    let onde = match casca::caminho(&i) {
        Some(c) if Path::new(&c).is_dir() || caixa::separar(&c).is_some() => c,
        Some(_) => return Achado::DoWindows,
        None => match casca::texto(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).and_then(|t| nosso(&t)) { Some(c) => c.into(), None => return Achado::DoWindows },
    };
    let marcados = v.GetSelection(false).ok().map(|s| (0..s.GetCount().unwrap_or(0).min(200)).filter_map(|n| s.GetItemAt(n).ok()).filter_map(|i| casca::texto(i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING))).collect()).unwrap_or_default();
    Achado::Pasta(Lugar { onde, marcados })
}
/// Os lugares do Windows que não são pasta e que o Acervo também tem.
fn nosso(t: &str) -> Option<&'static str> {
    match t.trim_start_matches("shell:").to_uppercase().as_str() {
        "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}" => Some("pc:"), "::{645FF040-5081-101B-9F08-00AA002F954E}" => Some(virtuais::LIXEIRA), "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}" => Some(virtuais::REDE),
        "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}" | "::{679F85CB-0220-4080-B29B-5540CC05AAB6}" => Some(""), _ => None,
    }
}
#[cfg(debug_assertions)]
fn anotar(t: &str) { use std::io::Write; if let Ok(mut f) = std::fs::File::options().create(true).append(true).open(std::env::temp_dir().join("vitral-tomar.txt")) { let _ = writeln!(f, "{} {t}", unsafe { GetTickCount64() }); } }
#[cfg(not(debug_assertions))]
fn anotar(_: &str) {}

impl super::Comeco { pub(super) fn em(onde: &str, marcados: &[String]) -> Self { Self { caminho: onde.into(), marcar: marcados.first().cloned(), marcados: if marcados.len() > 1 { marcados.to_vec() } else { vec![] }, ..Default::default() } } }

#[cfg(test)]
mod testes {
    #[test] fn lugares_que_temos() { assert_eq!(super::nosso("::{645ff040-5081-101b-9f08-00aa002f954e}"), Some("lixeira:")); assert_eq!(super::nosso("::{26EE0668-A00A-44D7-9371-BEB064C98683}"), None); assert_eq!(super::nosso("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}"), Some("")); }
}
