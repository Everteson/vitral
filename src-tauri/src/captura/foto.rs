//! A foto de uma tela inteira, e o recorte dela.
use windows::{core::*, Win32::{Foundation::RECT, Graphics::Gdi::*}};
use crate::copiados::imagem::Imagem;

/// A tela como estava na hora da tecla. As cores ficam na ordem do Windows (azul, verde, vermelho) até alguém precisar.
pub struct Foto { pub area: RECT, pub px: Vec<u8> }
impl Foto {
    pub fn largura(&self) -> i32 { self.area.right - self.area.left }
    pub fn altura(&self) -> i32 { self.area.bottom - self.area.top }
    pub fn tirar(area: RECT) -> Result<Self> {
        let (l, a) = (area.right - area.left, area.bottom - area.top);
        unsafe {
            let tela = GetDC(None);
            let dc = CreateCompatibleDC(Some(tela));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut p = std::ptr::null_mut();
            let r = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut p, None, 0).and_then(|mapa| {
                let antes = SelectObject(dc, mapa.into());
                let r = BitBlt(dc, 0, 0, l, a, Some(tela), area.left, area.top, SRCCOPY | CAPTUREBLT);
                let _ = GdiFlush();
                let px = r.map(|_| std::slice::from_raw_parts(p as *const u8, (l * a * 4) as usize).to_vec());
                SelectObject(dc, antes);
                let _ = DeleteObject(mapa.into());
                px
            });
            let _ = DeleteDC(dc);
            ReleaseDC(None, tela);
            Ok(Self { area, px: r? })
        }
    }
    /// Para a tela desenhar: vermelho, verde, azul e nada transparente.
    pub fn cores(&self) -> Vec<u8> { let mut v = self.px.clone(); acertar(&mut v); v }
    /// Em pixels, a partir do canto desta tela. O que passar da beirada é cortado.
    pub fn recorte(&self, (x, y, l, a): (i32, i32, i32, i32)) -> Option<Imagem> {
        let (e, t) = (x.clamp(0, self.largura()), y.clamp(0, self.altura()));
        let (d, b) = (x.saturating_add(l).clamp(e, self.largura()), y.saturating_add(a).clamp(t, self.altura()));
        if d <= e || b <= t { return None }
        let linha = self.largura() as usize * 4;
        let mut px = Vec::with_capacity(((d - e) * (b - t) * 4) as usize);
        for y in t..b { let i = y as usize * linha; px.extend_from_slice(&self.px[i + e as usize * 4..i + d as usize * 4]) }
        acertar(&mut px);
        Some(Imagem { l: (d - e) as usize, a: (b - t) as usize, px })
    }
}
fn acertar(v: &mut [u8]) { for p in v.chunks_exact_mut(4) { p.swap(0, 2); p[3] = 255 } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn recorta_e_nao_passa_da_beirada() {
        let f = Foto { area: RECT { left: 100, top: 50, right: 104, bottom: 53 }, px: (0..12u8).flat_map(|n| [n, 100 + n, 200 + n, 0]).collect() };
        let r = f.recorte((1, 1, 2, 1)).unwrap(); assert_eq!((r.l, r.a, r.px), (2, 1, vec![205, 105, 5, 255, 206, 106, 6, 255]));
        let r = f.recorte((3, 2, 50, 50)).unwrap(); assert_eq!((r.l, r.a, r.px[2]), (1, 1, 11)); let r = f.recorte((-5, -5, 6, 6)).unwrap(); assert_eq!((r.l, r.a), (1, 1)); assert!(f.recorte((4, 0, 5, 5)).is_none() && f.recorte((0, 0, 0, 3)).is_none() && f.recorte((i32::MAX, 0, i32::MAX, 3)).is_none());
        assert_eq!(f.cores().len(), 48);
    }
}
