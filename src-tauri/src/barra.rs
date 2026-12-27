//! Cobre o relógio e o ícone de rede e volume da barra do Windows com janelas invisíveis: o clique abre os nossos painéis.
//! Nada é injetado no Explorer e não há gancho de mouse. Se algo der errado, sobra a barra normal.
use std::{sync::{Mutex, OnceLock}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Manager};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Variant::VARIANT}, UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};
use crate::{config::Guardada, vigia, volume, Painel};

/// O que cada cobertura abre: relógio (com o sino) e volume.
const PAINEIS: [Painel; 2] = [Painel::Agenda, Painel::Rapido];
static APP: OnceLock<AppHandle> = OnceLock::new();
static ESTADO: Mutex<Estado> = Mutex::new(Estado { lugares: [None; 2], procurado: None, ceder_ate: None });
struct Estado { lugares: [Option<RECT>; 2], procurado: Option<Instant>, ceder_ate: Option<Instant> }

pub fn iniciar(app: AppHandle) {
    let _ = APP.set(app);
    thread::spawn(|| if let Err(e) = unsafe { rodar() } { eprintln!("barra: {e}") });
}

unsafe fn rodar() -> Result<()> {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    let modulo = GetModuleHandleW(None)?;
    let classe = WNDCLASSW { lpfnWndProc: Some(mensagem), hInstance: modulo.into(), lpszClassName: w!("VitralBarra"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
    RegisterClassW(&classe);
    for (i, nome) in [w!("Vitral no relógio"), w!("Vitral no volume")].into_iter().enumerate() {
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("VitralBarra"), nome, WS_POPUP, 0, 0, 1, 1, None, None, Some(modulo.into()), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, i as isize);
        // Alfa 1 de 255: não se vê, mas recebe o clique. Com zero o Windows deixaria o clique passar.
        SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA)?;
        SetTimer(Some(h), 1, 300, None);
    }
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    Ok(())
}

unsafe extern "system" fn mensagem(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let i = GetWindowLongPtrW(h, GWLP_USERDATA) as usize;
    match msg {
        WM_TIMER => { ajustar(h, i); LRESULT(0) }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => { if let Some(app) = APP.get() { crate::alternar(app, PAINEIS[i], true) } LRESULT(0) }
        WM_RBUTTONUP => { ceder_clique_direito(h); LRESULT(0) }
        // O ícone de volume do Windows aceita a roda e o botão do meio; o nosso também.
        WM_MOUSEWHEEL if i == 1 => { let _ = volume::passo(((wp.0 >> 16) as i16 as f32 / 120.0) * 0.02); LRESULT(0) }
        WM_MBUTTONUP if i == 1 => { let _ = volume::alternar_mudo(); LRESULT(0) }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// O botão direito continua sendo do Windows (acertar data e hora, opções de som).
unsafe fn ceder_clique_direito(h: HWND) {
    ESTADO.lock().unwrap().ceder_ate = Some(Instant::now() + Duration::from_millis(900));
    let _ = ShowWindow(h, SW_HIDE);
    let clique = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
    SendInput(&[clique(MOUSEEVENTF_RIGHTDOWN), clique(MOUSEEVENTF_RIGHTUP)], size_of::<INPUT>() as i32);
}

/// Os apps que a barra do Windows mostra, na ordem dela: identificação e texto do botão.
pub unsafe fn apps_do_windows() -> Result<Vec<(String, String)>> {
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)?;
    let barra = ui.ElementFromHandle(crate::bandeja::barra_real().ok_or_else(Error::empty)?)?;
    let l = barra.FindAll(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("Taskbar.TaskListButtonAutomationPeer"))?)?;
    (0..l.Length()?).map(|i| { let b = l.GetElement(i)?; Ok((b.CurrentAutomationId()?.to_string().trim_start_matches("Appid: ").to_string(), b.CurrentName()?.to_string())) }).collect()
}

unsafe fn ajustar(h: HWND, i: usize) {
    let ligado = APP.get().is_some_and(|a| a.state::<Guardada>().ler().windows.barra) && !vigia::coberta();
    let mut e = ESTADO.lock().unwrap();
    if e.ceder_ate.is_some_and(|t| t > Instant::now()) { return }
    // Os ícones mudam de lugar raramente. Faltando algum (Explorer subindo), procura mais vezes.
    let espera = Duration::from_secs(if e.lugares.iter().all(|l| l.is_some()) { 8 } else { 2 });
    if ligado && e.procurado.is_none_or(|t| t.elapsed() > espera) {
        e.procurado = Some(Instant::now());
        e.lugares = achar().unwrap_or_else(|erro| { eprintln!("barra: {erro}"); [None; 2] });
    }
    let (true, Some(r)) = (ligado, e.lugares[i]) else { let _ = ShowWindow(h, SW_HIDE); return };
    drop(e);
    let mut atual = RECT::default();
    let _ = GetWindowRect(h, &mut atual);
    let em_cima = WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
    if em_cima == h && atual == r { return }
    // Só sobe quando quem está ali é a própria barra: não cobre menu, jogo nem janela da pessoa.
    if em_cima == h || eh_a_barra(em_cima) {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

unsafe fn eh_a_barra(h: HWND) -> bool {
    let mut nome = [0u16; 32];
    let n = GetClassNameW(GetAncestor(h, GA_ROOT), &mut nome) as usize;
    String::from_utf16_lossy(&nome[..n]) == "Shell_TrayWnd"
}

/// Procura os botões do canto da barra: rede, volume, relógio e, com o não perturbe ligado, um sino.
unsafe fn achar() -> Result<[Option<RECT>; 2]> {
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
    let barra = ui.ElementFromHandle(crate::bandeja::barra_real().ok_or_else(Error::empty)?)?;
    // O nome muda com a posição (OmniButton, OmniButtonLeft, OmniButtonRight), às vezes só de reiniciar o Explorer.
    let classe = |n: &str| ui.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from(n), PropertyConditionFlags_MatchSubstring);
    let qualquer = ui.CreateOrCondition(&classe("SystemTray.OmniButton")?, &classe("SystemTray.AccentButton")?)?;
    let botoes = barra.FindAll(TreeScope_Descendants, &qualquer)?;
    let mut lista = vec![];
    for i in 0..botoes.Length()? {
        let b = botoes.GetElement(i)?;
        let r = b.CurrentBoundingRectangle()?;
        if r.right > r.left { lista.push((r, tem_hora(&b.CurrentName()?.to_string()))) }
    }
    Ok(escolher(lista))
}

fn tem_hora(nome: &str) -> bool { nome.as_bytes().windows(3).any(|t| t[0].is_ascii_digit() && t[1] == b':' && t[2].is_ascii_digit()) }

/// O relógio é o que tem hora no nome. Dele para a direita (o sino) é agenda; os vizinhos encostados à esquerda
/// (rede e volume) são o painel rápido.
fn escolher(mut lista: Vec<(RECT, bool)>) -> [Option<RECT>; 2] {
    const VAO: i32 = 16;
    lista.sort_by_key(|(r, _)| r.left);
    let Some(i) = lista.iter().rposition(|(_, hora)| *hora) else { return [None; 2] };
    let agenda = RECT { right: lista[lista.len() - 1].0.right, ..lista[i].0 };
    let mut rapido: Option<RECT> = None;
    for (r, _) in lista[..i].iter().rev() {
        if rapido.map_or(agenda.left, |a| a.left) - r.right > VAO { break }
        rapido = Some(RECT { left: r.left, ..rapido.unwrap_or(*r) });
    }
    [Some(agenda), rapido]
}

#[cfg(test)]
mod testes {
    use super::*;
    fn r(left: i32, largura: i32) -> RECT { RECT { left, top: 1392, right: left + largura, bottom: 1440 } }
    #[test]
    fn reconhece_o_relogio_com_e_sem_sino() {
        // Medidas tiradas da barra de verdade: rede, volume, relógio.
        assert_eq!(escolher(vec![(r(2474, 70), true), (r(2442, 24), false), (r(2414, 24), false)]), [Some(r(2474, 70)), Some(r(2414, 52))]);
        // Com o sino tudo anda para a esquerda, e o sino entra na área da agenda.
        assert_eq!(escolher(vec![(r(2386, 24), false), (r(2414, 24), false), (r(2446, 70), true), (r(2520, 24), false)]), [Some(r(2446, 98)), Some(r(2386, 52))]);
        // Ícone longe não é rede nem volume.
        assert_eq!(escolher(vec![(r(2200, 24), false), (r(2474, 70), true)]), [Some(r(2474, 70)), None]);
        assert_eq!(escolher(vec![(r(2442, 24), false)]), [None, None]);
        assert!(tem_hora("Relógio 23:14 26/12/2026") && !tem_hora("Volume 100%: alto-falantes"));
    }
}
