//! Arrastar para fora e receber o que vem de fora, inclusive de outra janela nossa.
//! Quem solta é avisado de "copiado", nunca de "movido": o programa que recebe "movido" apaga a origem por conta própria, e aqui quem move somos nós.
use std::{cell::Cell, collections::HashMap, path::Path, sync::Mutex, thread};
use serde::Serialize;
use tauri::{Emitter, WebviewWindow};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, System::{Com::*, Ole::*, SystemServices::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};
use super::{casca, obra, prancheta};
use crate::vigia;

/// O que está passando por cima da janela agora. `padrao` é o que acontece sem segurar tecla: mover no mesmo disco, copiar para outro.
#[derive(Default, Clone)]
struct Passando { fontes: Vec<String>, alvo: Option<String>, padrao: DROPEFFECT, /** O que a origem deixa fazer. */ pode: DROPEFFECT }
static PASSANDO: Mutex<Option<HashMap<String, Passando>>> = Mutex::new(None);
fn com<R>(nome: &str, f: impl FnOnce(&mut Passando) -> R) -> R { f(PASSANDO.lock().unwrap().get_or_insert_default().entry(nome.into()).or_default()) }
#[derive(Serialize, Clone)]
struct Aviso { fase: &'static str, x: i32, y: i32, quantos: usize, acao: &'static str, direito: bool }

/// A tela diz em cima de qual pasta o arrasto está. Nada quer dizer que ali não dá para soltar.
pub fn alvo(nome: &str, alvo: Option<String>) {
    let fonte = com(nome, |p| p.fontes.first().cloned());
    let padrao = match (&fonte, &alvo) { (_, Some(a)) if a == super::virtuais::LIXEIRA => DROPEFFECT_MOVE, (Some(f), Some(a)) if obra::mesmo_disco(Path::new(f), Path::new(a)) => DROPEFFECT_MOVE, _ => DROPEFFECT_COPY };
    com(nome, |p| { p.alvo = alvo; p.padrao = padrao });
}
pub fn fontes(nome: &str) -> Vec<String> { com(nome, |p| p.fontes.clone()) }
pub fn fechou(nome: &str) { if let Some(m) = PASSANDO.lock().unwrap().as_mut() { m.remove(nome); } }
fn efeito(p: &Passando, teclas: MODIFIERKEYS_FLAGS) -> DROPEFFECT {
    if p.alvo.is_none() { return DROPEFFECT_NONE }
    let (c, s) = (teclas.0 & MK_CONTROL.0 != 0, teclas.0 & MK_SHIFT.0 != 0);
    let e = if c && s { DROPEFFECT_LINK } else if c { DROPEFFECT_COPY } else if s { DROPEFFECT_MOVE } else { p.padrao };
    if p.pode.0 & e.0 != 0 { e } else { DROPEFFECT_COPY }
}
fn chamado(e: DROPEFFECT) -> &'static str { match e { DROPEFFECT_MOVE => "mover", DROPEFFECT_COPY => "copiar", DROPEFFECT_LINK => "atalho", _ => "" } }

#[implement(IDropTarget)]
struct Alvo { janela: WebviewWindow, raiz: isize, figura: Option<IDropTargetHelper>, ultimo: Cell<(i32, i32, u32)>, direito: Cell<bool>, serve: Cell<bool> }
impl Alvo {
    fn avisar(&self, fase: &'static str, pt: &POINTL, acao: &'static str) {
        let mut p = POINT { x: pt.x, y: pt.y };
        let _ = unsafe { ScreenToClient(HWND(self.raiz as _), &mut p) };
        let nome = self.janela.label();
        let _ = self.janela.emit_to(nome, "arrasto", Aviso { fase, x: p.x, y: p.y, quantos: com(nome, |p| p.fontes.len()), acao, direito: self.direito.get() });
    }
}
impl IDropTarget_Impl for Alvo_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, saida: *mut DROPEFFECT) -> Result<()> {
        let v = d.as_ref().map(prancheta::do_arrasto).unwrap_or_default();
        self.serve.set(!v.is_empty()); self.direito.set(teclas.0 & MK_RBUTTON.0 != 0); self.ultimo.set((i32::MIN, 0, 0));
        com(self.janela.label(), |p| *p = Passando { fontes: v, pode: unsafe { *saida }, ..Default::default() });
        unsafe { *saida = DROPEFFECT_NONE; if let (Some(f), Some(d)) = (&self.figura, d.as_ref()) { let _ = f.DragEnter(HWND(self.raiz as _), d, &POINT { x: pt.x, y: pt.y }, DROPEFFECT_NONE); } }
        if self.serve.get() { self.avisar("entra", pt, "") }
        Ok(())
    }
    fn DragOver(&self, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, saida: *mut DROPEFFECT) -> Result<()> {
        let e = if self.serve.get() { com(self.janela.label(), |p| efeito(p, teclas)) } else { DROPEFFECT_NONE };
        unsafe { *saida = e; if let Some(f) = &self.figura { let _ = f.DragOver(&POINT { x: pt.x, y: pt.y }, e); } }
        let agora = (pt.x, pt.y, e.0);
        if self.serve.get() && self.ultimo.replace(agora) != agora { self.avisar("passa", pt, chamado(e)) }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> { if let Some(f) = &self.figura { let _ = unsafe { f.DragLeave() }; } if self.serve.replace(false) { self.avisar("sai", &POINTL::default(), "") } Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, pt: &POINTL, saida: *mut DROPEFFECT) -> Result<()> {
        let e = if self.serve.replace(false) { com(self.janela.label(), |p| efeito(p, teclas)) } else { DROPEFFECT_NONE };
        unsafe { *saida = if e == DROPEFFECT_MOVE { DROPEFFECT_COPY } else { e }; if let (Some(f), Some(d)) = (&self.figura, d.as_ref()) { let _ = f.Drop(d, &POINT { x: pt.x, y: pt.y }, e); } }
        self.avisar(if e == DROPEFFECT_NONE { "sai" } else { "solta" }, pt, chamado(e));
        Ok(())
    }
}
/// O navegador embutido recebe os arrastos nas janelas de dentro dele; tomamos o lugar em cada uma. Roda na thread da janela.
pub fn receber(j: &WebviewWindow) {
    let Ok(raiz) = j.hwnd() else { return };
    let mut dentro: Vec<HWND> = vec![];
    unsafe extern "system" fn junta(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); true.into() }
    unsafe {
        let _ = EnumChildWindows(Some(raiz), Some(junta), LPARAM(&mut dentro as *mut _ as _));
        for h in dentro {
            let t: IDropTarget = Alvo { janela: j.clone(), raiz: raiz.0 as isize, figura: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok(), ultimo: Cell::default(), direito: Cell::default(), serve: Cell::default() }.into();
            let _ = RevokeDragDrop(h);
            let _ = RegisterDragDrop(h, &t);
        }
    }
}

/// Começa um arrasto com estes arquivos e espera ele acabar.
pub fn levar(j: &WebviewWindow, caminhos: Vec<String>, so_copia: bool) -> crate::Resposta<()> {
    let dona = unsafe { GetWindowThreadProcessId(j.hwnd().map_err(crate::texto)?, None) };
    let h = j.hwnd().map_err(crate::texto)?.0 as isize;
    vigia::adiar_foco(1500);
    thread::spawn(move || unsafe {
        OleInitialize(None).map_err(|e| e.message())?;
        // O botão foi apertado na janela, e é a thread dela que sabe disso.
        let eu = GetCurrentThreadId();
        let ligada = AttachThreadInput(eu, dona, true).as_bool();
        let r = (|| -> Result<()> {
            let d: IDataObject = casca::itens(&caminhos)?.BindToHandler(None, &BHID_DataObject)?;
            // Demorou para preparar e a pessoa já soltou: soltar agora seria em cima do que estiver ali.
            if GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 && GetAsyncKeyState(VK_RBUTTON.0 as i32) >= 0 { return Ok(()) }
            // O que vier de resposta não muda nada: quem recebeu já fez a parte dele, e nós nunca apagamos a origem.
            SHDoDragDrop(Some(HWND(h as _)), &d, None, if so_copia { DROPEFFECT_COPY } else { DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK }).map(|_| ())
        })();
        if ligada { let _ = AttachThreadInput(eu, dona, false); }
        OleUninitialize();
        r.map_err(|e| e.message())
    }).join().map_err(|_| "O arrasto não começou.".to_string())?
}
