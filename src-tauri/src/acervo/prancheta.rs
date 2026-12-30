//! Copiar e colar arquivos, na área de transferência do Windows: o que sai daqui cola no Explorer, e o contrário.
use std::{mem::size_of, ptr, thread, time::Duration};
use windows::{core::*, Win32::{Foundation::*, System::{Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL}, DataExchange::*, Memory::*, Ole::{ReleaseStgMedium, CF_HDROP}}, UI::Shell::*}};

fn efeito() -> u32 { unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } }
pub struct Aberta;
impl Aberta {
    /// Outro programa pode estar com ela aberta por um instante.
    pub fn abrir(dona: isize) -> Result<Self> { let mut r = Ok(()); for _ in 0..12 { r = unsafe { OpenClipboard(Some(HWND(dona as _))) }; if r.is_ok() { break } thread::sleep(Duration::from_millis(25)) } r.map(|_| Self) }
}
impl Drop for Aberta { fn drop(&mut self) { let _ = unsafe { CloseClipboard() }; } }
pub unsafe fn bloco(b: &[u8]) -> Result<HANDLE> { let h = GlobalAlloc(GMEM_MOVEABLE, b.len())?; let p = GlobalLock(h); if p.is_null() { return Err(Error::from_thread()) } ptr::copy_nonoverlapping(b.as_ptr(), p as _, b.len()); let _ = GlobalUnlock(h); Ok(HANDLE(h.0)) }
/// A lista de arquivos do jeito que o Windows guarda: um cabeçalho e os caminhos, cada um terminado em zero.
pub fn lista(v: &[String]) -> Vec<u8> {
    let c = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    let mut b = unsafe { std::slice::from_raw_parts(&c as *const _ as *const u8, size_of::<DROPFILES>()) }.to_vec();
    for c in v { b.extend(c.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)) }
    b.extend([0, 0]);
    b
}
pub fn por(dona: isize, v: &[String], recortar: bool) -> Result<()> {
    unsafe {
        let _a = Aberta::abrir(dona)?;
        EmptyClipboard()?;
        SetClipboardData(CF_HDROP.0 as u32, Some(bloco(&lista(v))?))?;
        // 2 é mover; 5 é copiar, ou criar atalho.
        SetClipboardData(efeito(), Some(bloco(&(if recortar { 2u32 } else { 5 }).to_le_bytes())?))?;
    }
    Ok(())
}
pub unsafe fn caminhos(h: HDROP) -> Vec<String> { (0..DragQueryFileW(h, u32::MAX, None)).map(|i| { let mut v = vec![0u16; DragQueryFileW(h, i, None) as usize + 1]; let n = DragQueryFileW(h, i, Some(&mut v)); String::from_utf16_lossy(&v[..n as usize]) }).collect() }
/// Os arquivos que estão lá, e se foram recortados.
pub fn ler(dona: isize) -> Option<(Vec<String>, bool)> {
    unsafe {
        IsClipboardFormatAvailable(CF_HDROP.0 as u32).ok()?;
        let _a = Aberta::abrir(dona).ok()?;
        let v = caminhos(HDROP(GetClipboardData(CF_HDROP.0 as u32).ok()?.0));
        let mover = GetClipboardData(efeito()).ok().is_some_and(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u32; let m = !p.is_null() && GlobalSize(g) >= 4 && *p & 2 != 0; let _ = GlobalUnlock(g); m });
        (!v.is_empty()).then_some((v, mover))
    }
}
/// Depois de colar o que foi recortado não sobra nada para colar de novo.
pub fn limpar(dona: isize) { if let Ok(_a) = Aberta::abrir(dona) { let _ = unsafe { EmptyClipboard() }; } }

/// O que vem num arrasto. Caminho comprido não cabe na lista comum, então aí vale a lista de itens.
pub fn do_arrasto(d: &IDataObject) -> Vec<String> {
    unsafe {
        let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        if let Ok(mut m) = d.GetData(&f) { let v = caminhos(HDROP(m.u.hGlobal.0)); ReleaseStgMedium(&mut m); return v }
        let Ok(l) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d) else { return vec![] };
        (0..l.GetCount().unwrap_or(0)).filter_map(|i| super::casca::caminho(&l.GetItemAt(i).ok()?)).collect()
    }
}

#[cfg(test)]
mod testes { #[test] fn a_lista_no_formato_do_windows() { let b = super::lista(&["C:\\ação.txt".into(), "D:\\b".into()]); let v = unsafe { let h = windows::Win32::System::Memory::GlobalAlloc(windows::Win32::System::Memory::GMEM_FIXED, b.len()).unwrap(); std::ptr::copy_nonoverlapping(b.as_ptr(), h.0 as _, b.len()); let v = super::caminhos(super::HDROP(h.0)); let _ = windows::Win32::Foundation::GlobalFree(Some(h)); v }; assert_eq!(v, ["C:\\ação.txt", "D:\\b"]) } }
