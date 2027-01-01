//! Tira a moldura clássica do Windows de verdade.
//! Recortar a janela (`SetWindowRgn`) faz o sistema voltar a pintar a barra de título antiga, e ela aparece
//! atrás do vidro. Aqui a pintura é recusada, e os estilos que o Tauri tenta devolver são corrigidos na hora.
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetWindowDC, PatBlt, ReleaseDC, BLACKNESS},
    UI::{Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*},
};

const MOLDURA: u32 = WS_CAPTION.0 | WS_SYSMENU.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
// Pintura da barra de título com tema, sem nome público no SDK.
const WM_NCUAHDRAWCAPTION: u32 = 0xAE;
const WM_NCUAHDRAWFRAME: u32 = 0xAF;

/// O que a janela é, além de não ter moldura.
#[derive(Clone, Copy, PartialEq)]
pub enum Modo {
    /// Painel e configurações: recebem o teclado.
    Comum,
    /// Comum, mas a pessoa puxa a borda para mudar o tamanho.
    Estica,
    /// Clicar nela não tira o foco do que você está usando.
    SemFoco,
    /// Sem foco, e não sai do topo da tela.
    NoTopo,
}

/// Chamar na thread da janela.
pub fn tirar(h: HWND, modo: Modo) {
    unsafe {
        let _ = SetWindowSubclass(h, Some(mensagem), 1, modo as usize);
        // Regravar os estilos passa pelo WM_STYLECHANGING abaixo, que faz a correção.
        SetWindowLongPtrW(h, GWL_STYLE, GetWindowLongPtrW(h, GWL_STYLE));
        SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE));
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        limpar(h);
    }
}

/// Apaga o que já foi pintado: preto com alfa zero é transparente.
unsafe fn limpar(h: HWND) {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r).is_err() { return }
    let dc = GetWindowDC(Some(h));
    let _ = PatBlt(dc, 0, 0, r.right - r.left, r.bottom - r.top, BLACKNESS);
    ReleaseDC(Some(h), dc);
}

unsafe extern "system" fn mensagem(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, modo: usize) -> LRESULT {
    match msg {
        WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => LRESULT(0),
        // -1 no lparam pede ao Windows para trocar o estado sem pintar.
        WM_NCACTIVATE => DefSubclassProc(h, msg, wp, LPARAM(-1)),
        WM_STYLECHANGING => {
            let e = &mut *(lp.0 as *mut STYLESTRUCT);
            if wp.0 as i32 == GWL_STYLE.0 { e.styleNew = e.styleNew & !MOLDURA | WS_POPUP.0 | if modo == Modo::Estica as usize { WS_THICKFRAME.0 } else { 0 } }
            // Ferramenta, e não app: sem isso ela ganha um ícone na barra quando o Explorer reinicia.
            if modo != Modo::Comum as usize && modo != Modo::Estica as usize && wp.0 as i32 == GWL_EXSTYLE.0 { e.styleNew = e.styleNew & !WS_EX_APPWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 }
            DefSubclassProc(h, msg, wp, lp)
        }
        // Ao reservar o topo para a barra, o Explorer empurra as outras janelas para baixo. A tela principal começa sempre no zero.
        WM_WINDOWPOSCHANGING if modo == Modo::NoTopo as usize => { (*(lp.0 as *mut WINDOWPOS)).y = 0; DefSubclassProc(h, msg, wp, lp) }
        WM_SHOWWINDOW => { let r = DefSubclassProc(h, msg, wp, lp); limpar(h); if wp.0 != 0 { crate::vidro::apareceu() } r }
        _ => DefSubclassProc(h, msg, wp, lp),
    }
}
