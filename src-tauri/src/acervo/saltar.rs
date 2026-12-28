//! Com uma janela "Abrir" ou "Salvar como" na frente, Ctrl + G leva ela para a pasta que está aberta no Acervo. De novo, vai para a próxima.
//! É o mesmo que a pessoa faria: Ctrl + L, escrever a pasta e Enter. Nada nosso entra no outro programa.
//! Escrever a pasta no campo do nome e confirmar parece mais simples, mas na janela de salvar isso salvou o arquivo na pasta errada.
use std::{path::Path, sync::Mutex, thread, time::Duration};
use windows::{core::*, Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

unsafe fn classe(h: HWND) -> String { let mut c = [0u16; 64]; let n = GetClassNameW(h, &mut c) as usize; String::from_utf16_lossy(&c[..n]) }
unsafe fn filhas(h: HWND) -> Vec<HWND> {
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); TRUE }
    let mut v: Vec<HWND> = vec![];
    let _ = EnumChildWindows(Some(h), Some(uma), LPARAM(&mut v as *mut _ as isize));
    v
}
/// O gancho do teclado pergunta a cada Ctrl + G: tem que ser rápido.
pub unsafe fn na_frente() -> bool { let h = GetForegroundWindow(); classe(h) == "#32770" && FindWindowExW(Some(h), None, w!("DUIViewWndClassName"), None).is_ok_and(|x| !x.is_invalid()) }

/// A barra de endereço dela, que só existe como campo depois do Ctrl + L. É o único lugar em que escrevemos: ela navega, e nunca salva nem escolhe nada.
unsafe fn endereco(d: HWND) -> Option<HWND> {
    filhas(d).into_iter().find(|h| classe(*h) == "Edit" && IsWindowVisible(*h).as_bool() && { let mut p = *h; (0..5).any(|_| { p = GetParent(p).unwrap_or_default(); !p.is_invalid() && classe(p) == "Address Band Root" }) })
}
/// Os números que o Windows dá ao campo do nome: 1001 em "Salvar como", 1148 em "Abrir" e 1152 em "Escolher pasta".
unsafe fn nome(d: HWND) -> Option<HWND> {
    filhas(d).into_iter().find(|h| classe(*h) == "Edit" && IsWindowVisible(*h).as_bool() && { let mut p = *h; (0..3).any(|n| { if n > 0 { p = GetParent(p).unwrap_or_default() } !p.is_invalid() && matches!(GetDlgCtrlID(p), 1001 | 1148 | 1152) }) })
}
unsafe fn pedir(h: HWND, m: u32, w: usize, l: isize) -> Option<usize> { let mut r = 0usize; (SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 800, Some(&mut r)).0 != 0).then_some(r) }
unsafe fn ler(h: HWND) -> Option<String> { let mut b = vec![0u16; 4096]; let n = pedir(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize)?; Some(String::from_utf16_lossy(&b[..n.min(b.len())])) }
unsafe fn escrever(h: HWND, t: &str) -> bool { let t = HSTRING::from(t); pedir(h, WM_SETTEXT, 0, t.as_ptr() as isize).is_some() }

static ULTIMO: Mutex<(isize, usize)> = Mutex::new((0, 0));
pub fn saltar() {
    let pastas = super::pastas_abertas();
    if pastas.is_empty() { return }
    unsafe {
        let d = GetForegroundWindow();
        if !na_frente() { return }
        let vez = { let mut u = ULTIMO.lock().unwrap(); *u = if u.0 == d.0 as isize { (u.0, u.1 + 1) } else { (d.0 as isize, 0) }; u.1 };
        let pasta = &pastas[vez % pastas.len()];
        // A pessoa ainda está com o Ctrl apertado.
        for _ in 0..100 { if GetAsyncKeyState(VK_CONTROL.0 as i32) >= 0 && GetAsyncKeyState('G' as i32) >= 0 { break } thread::sleep(Duration::from_millis(15)); }
        if GetForegroundWindow() != d { return }
        crate::dock::teclar(&[VK_CONTROL, VIRTUAL_KEY('L' as u16)]);
        let espera = |f: &dyn Fn() -> bool| { for _ in 0..40 { if f() { return true } thread::sleep(Duration::from_millis(25)) } false };
        if !espera(&|| endereco(d).is_some()) { return }
        let Some(c) = endereco(d) else { return };
        if escrever(c, pasta) && ler(c).as_deref() == Some(pasta) {
            tecla(c, VK_RETURN);
            // Chegou: o campo vira de novo os pedaços do caminho.
            espera(&|| endereco(d).is_none());
        }
        if let Some(c) = endereco(d) { tecla(c, VK_ESCAPE) }
        // Quem estava dando nome ao arquivo continua no nome.
        if let Some(n) = nome(d) { let _ = PostMessageW(Some(d), WM_NEXTDLGCTL, WPARAM(n.0 as usize), LPARAM(1)); }
    }
}
/// Só para este campo, e não para quem estiver com o foco.
unsafe fn tecla(h: HWND, k: VIRTUAL_KEY) { let _ = PostMessageW(Some(h), WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(1)); let _ = PostMessageW(Some(h), WM_KEYUP, WPARAM(k.0 as usize), LPARAM(0xC000_0001u32 as i32 as isize)); }
/// Só pasta de verdade serve: Início, Lixeira e o que está dentro de um compactado não.
pub fn serve(c: &str) -> bool { Path::new(c).is_dir() }
