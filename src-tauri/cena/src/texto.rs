//! Textos: a fonte vem no pacote, e quem desenha as letras é o Windows. Saem brancas, com a transparência no lugar certo; a cor vem depois.
use windows::{core::*, Win32::Graphics::Gdi::*, Win32::Foundation::*};
use crate::textura::{Bruta, Nivel};

pub struct Letra { fonte: HFONT, recurso: Option<HANDLE> }
impl Drop for Letra { fn drop(&mut self) { unsafe { let _ = DeleteObject(self.fonte.into()); if let Some(r) = self.recurso { let _ = RemoveFontMemResourceEx(r); } } } }
#[derive(Clone, Copy, Default)]
pub struct Forma { pub margem: [i32; 2], /** -1 esquerda, 0 meio, 1 direita. */ pub lado: i8, /** Largura máxima, ou zero. */ pub largura: i32, pub linhas: i32 }

/// O nome da família, de dentro do arquivo da fonte.
fn familia(b: &[u8]) -> Option<String> {
    let u = |o: usize| Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize); let d = |o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    let base = if b.get(..4)? == b"ttcf" { d(12)? } else { 0 };
    let n = (0..u(base + 4)?).find_map(|i| { let r = base + 12 + i * 16; (b.get(r..r + 4)? == b"name").then(|| d(r + 8))? })?;
    let textos = n + u(n + 4)?;
    let mut achou = None;
    for i in 0..u(n + 2)? {
        let r = n + 6 + i * 12;
        // Família, escrita para o Windows. O inglês vence.
        if u(r)? == 3 && u(r + 6)? == 1 { let (t, o) = (u(r + 8)?, u(r + 10)?); let s: Vec<u16> = b.get(textos + o..textos + o + t)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(); let ingles = u(r + 4)? == 0x409; if achou.is_none() || ingles { achou = Some(String::from_utf16_lossy(&s)) } if ingles { break } }
    }
    achou
}
impl Letra {
    /// `altura`: em pixels, do quadrado da letra.
    pub fn nova(nome: &str, arquivo: Option<Vec<u8>>, altura: f32) -> Self {
        unsafe {
            let mut recurso = None;
            let mut f = nome.strip_prefix("systemfont_").unwrap_or("Segoe UI").to_string();
            if let Some(b) = arquivo { if let Some(n) = familia(&b) { let mut q = 0; let r = AddFontMemResourceEx(b.as_ptr() as _, b.len() as u32, None, &mut q); if !r.is_invalid() { recurso = Some(r); f = n } } }
            let fonte = CreateFontW(-(altura.round().clamp(4.0, 1200.0) as i32), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &HSTRING::from(f));
            Self { fonte, recurso }
        }
    }
    pub fn desenhar(&self, texto: &str, f: Forma) -> Option<Bruta> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let velha = SelectObject(dc, self.fonte.into());
            let mut t: Vec<u16> = if texto.is_empty() { " ".encode_utf16().collect() } else { texto.replace("\r\n", "\n").encode_utf16().take(4000).collect() };
            let jeito = DT_NOPREFIX | match f.lado { -1 => DT_LEFT, 1 => DT_RIGHT, _ => DT_CENTER } | if f.largura > 0 { DT_WORDBREAK | DT_END_ELLIPSIS } else { DT_NOCLIP };
            let mut r = RECT { left: 0, top: 0, right: f.largura.max(0), bottom: 0 };
            DrawTextW(dc, &mut t.clone(), &mut r, jeito | DT_CALCRECT);
            if f.linhas > 0 { let mut m = TEXTMETRICW::default(); let _ = GetTextMetricsW(dc, &mut m); r.bottom = r.bottom.min(m.tmHeight * f.linhas) }
            let (l, a) = ((r.right + f.margem[0] * 2).clamp(1, 4096), (r.bottom + f.margem[1] * 2).clamp(1, 4096));
            let mut p = std::ptr::null_mut();
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut s = None;
            if let Ok(b) = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut p, None, 0) {
                let v = SelectObject(dc, b.into());
                SetBkMode(dc, TRANSPARENT); SetTextColor(dc, COLORREF(0xFF_FFFF));
                let mut q = RECT { left: f.margem[0], top: f.margem[1], right: l - f.margem[0], bottom: a - f.margem[1] };
                DrawTextW(dc, &mut t, &mut q, jeito);
                let _ = GdiFlush();
                let d = std::slice::from_raw_parts(p as *const u8, (l * a * 4) as usize).chunks_exact(4).flat_map(|c| [255, 255, 255, c[1]]).collect();
                SelectObject(dc, v); let _ = DeleteObject(b.into());
                s = Some(Bruta { formato: 0, marcas: 2, l: l as u32, a: a as u32, il: l as u32, ia: a as u32, imagens: vec![vec![Nivel { l: l as u32, a: a as u32, dados: d }]], quadros: vec![], video: false });
            }
            SelectObject(dc, velha); let _ = DeleteDC(dc);
            s
        }
    }
}
#[cfg(test)]
mod testes { use super::*; #[test] fn escreve() { let l = Letra::nova("systemfont_arial", None, 40.0); let t = l.desenhar("12:34", Forma { margem: [8, 8], ..Default::default() }).unwrap(); assert!(t.l > 80 && t.a > 50 && t.imagens[0][0].dados.chunks(4).any(|c| c[3] > 200), "{}x{}", t.l, t.a); assert!(l.desenhar("a\nb", Forma::default()).unwrap().a > 80); } }
