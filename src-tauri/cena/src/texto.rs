//! Textos: a fonte vem no pacote, e quem desenha as letras é o Windows. Saem brancas, com a transparência no lugar certo; a cor vem depois.
use std::collections::HashMap;
use windows::{core::*, Win32::Graphics::Gdi::*, Win32::Foundation::*};
use crate::textura::{Bruta, Nivel};

pub struct Letra { /** Quanto subir o texto para ele cair onde o Wallpaper Engine põe: preso em cima, no meio (ali só conta o que está acima da linha) e embaixo. */ pub sobe: [f32; 3], /** De uma linha à outra. */ passo: f32, /** Os pares que a fonte manda juntar ou afastar, como o "1" e o "7". */ pares: HashMap<(u16, u16), i32>, fonte: HFONT, recurso: Option<HANDLE> }
impl Drop for Letra { fn drop(&mut self) { unsafe { let _ = DeleteObject(self.fonte.into()); if let Some(r) = self.recurso { let _ = RemoveFontMemResourceEx(r); } } } }
#[derive(Clone, Copy, Default)]
pub struct Forma { pub margem: [i32; 2], /** -1 esquerda, 0 meio, 1 direita. */ pub lado: i8, /** Largura máxima, ou zero. */ pub largura: i32, pub linhas: i32, /** A grossura do contorno, em pixels, e a cor dele já dividida pela da letra. */ pub contorno: f32, pub borda: [u8; 3], /** Fora da letra não sobra cor nenhuma: os efeitos de brilho olham para ela. */ pub limpa: bool }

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
/// Quanto a fonte diz que sobe, que desce e que pula de uma linha para outra, em quadrados da letra. O Windows olha outra medida, que às vezes é maior.
fn medidas(b: &[u8]) -> Option<[f32; 3]> {
    let u = |o: usize| Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?)); let d = |o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    let base = if b.get(..4)? == b"ttcf" { d(12)? } else { 0 };
    let acha = |n: &[u8]| (0..u(base + 4)? as usize).find_map(|i| { let r = base + 12 + i * 16; (b.get(r..r + 4)? == n).then(|| d(r + 8))? });
    let h = acha(b"hhea")?;
    // Algumas pedem, com um bit só, que se use a outra tabela.
    let (t, k) = match acha(b"OS/2") { Some(o) if u(o + 62)? & 128 != 0 => (o, 68), _ => (h, 4) };
    let n = |o: usize| Some(u(t + k + o)? as i16 as f32);
    let (sobe, desce, folga, em) = (n(0)?, -n(2)?, n(4)?, u(acha(b"head")? + 18)? as f32);
    (sobe > 0.0 && desce >= 0.0 && em > 0.0).then_some([sobe / em, desce / em, (sobe + desce + folga.max(0.0)) / em])
}
impl Letra {
    /// `altura`: em pixels, do quadrado da letra.
    pub fn nova(nome: &str, arquivo: Option<Vec<u8>>, altura: f32) -> Self {
        unsafe {
            let mut recurso = None; let mut diz = None;
            let mut f = nome.strip_prefix("systemfont_").unwrap_or("Segoe UI").to_string();
            if let Some(b) = arquivo { diz = medidas(&b); if let Some(n) = familia(&b) { let mut q = 0; let r = AddFontMemResourceEx(b.as_ptr() as _, b.len() as u32, None, &mut q); if !r.is_invalid() { recurso = Some(r); f = n } else { diz = None } } else { diz = None } }
            let fonte = CreateFontW(-(altura.round().clamp(4.0, 1200.0) as i32), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &HSTRING::from(f));
            let dc = CreateCompatibleDC(None); let velha = SelectObject(dc, fonte.into());
            let mut m = TEXTMETRICW::default(); let _ = GetTextMetricsW(dc, &mut m);
            let mut p = vec![KERNINGPAIR::default(); GetKerningPairsW(dc, None) as usize];
            if !p.is_empty() { GetKerningPairsW(dc, Some(&mut p)); }
            let pares = p.into_iter().filter(|p| p.iKernAmount != 0).map(|p| ((p.wFirst, p.wSecond), p.iKernAmount)).collect();
            SelectObject(dc, velha); let _ = DeleteDC(dc);
            let (a, b) = (m.tmAscent as f32, m.tmDescent as f32);
            let [sobe, desce, passo] = diz.map_or([a, b, a + b + m.tmExternalLeading as f32], |x| x.map(|x| x * altura));
            Self { sobe: [a - sobe, (a - b - sobe) / 2.0, desce - b], passo, pares, fonte, recurso }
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
            // Sem largura máxima, cada linha é escrita à parte, na distância que a fonte pede.
            let linhas: Vec<Vec<u16>> = if f.largura > 0 { vec![] } else { t.split(|c| *c == 10).map(<[u16]>::to_vec).collect() };
            let passo = self.passo.round() as i32;
            if linhas.len() > 1 { let mut m = TEXTMETRICW::default(); let _ = GetTextMetricsW(dc, &mut m); r.bottom = passo * (linhas.len() as i32 - 1) + m.tmHeight }
            // Quem tem pares ajustados diz à mão quanto anda cada letra.
            let andam: Vec<Option<Vec<i32>>> = linhas.iter().map(|l| {
                if !l.windows(2).any(|p| self.pares.contains_key(&(p[0], p[1]))) { return None }
                let (mut v, mut t) = (vec![0; l.len()], SIZE::default());
                if !GetTextExtentExPointW(dc, PCWSTR(l.as_ptr()), l.len() as i32, 0, None, Some(v.as_mut_ptr()), &mut t).as_bool() { return None }
                for i in (1..v.len()).rev() { v[i] -= v[i - 1] }
                for (i, p) in l.windows(2).enumerate() { v[i] += self.pares.get(&(p[0], p[1])).copied().unwrap_or(0) }
                Some(v)
            }).collect();
            if andam.iter().any(Option::is_some) { r.right = linhas.iter().zip(&andam).map(|(l, v)| v.as_ref().map_or_else(|| { let mut t = SIZE::default(); let _ = GetTextExtentPoint32W(dc, l, &mut t); t.cx }, |v| v.iter().sum())).max().unwrap_or(0) }
            if f.linhas > 0 { let mut m = TEXTMETRICW::default(); let _ = GetTextMetricsW(dc, &mut m); r.bottom = r.bottom.min(m.tmHeight * f.linhas) }
            // Uma linha comprida passa fácil de 4096; o teto de verdade é o da placa, e o de baixo segura a memória.
            let l = (r.right + f.margem[0] * 2).clamp(1, 16384); let a = (r.bottom + f.margem[1] * 2).clamp(1, (4096 * 4096 / l).min(16384));
            let mut p = std::ptr::null_mut();
            let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut s = None;
            if let Ok(b) = CreateDIBSection(Some(dc), &i, DIB_RGB_COLORS, &mut p, None, 0) {
                let v = SelectObject(dc, b.into());
                SetBkMode(dc, TRANSPARENT); SetTextColor(dc, COLORREF(0xFF_FFFF));
                let mut q = RECT { left: f.margem[0], top: f.margem[1], right: l - f.margem[0], bottom: a - f.margem[1] };
                if linhas.len() > 1 || andam.iter().any(Option::is_some) { for (l, v) in linhas.into_iter().zip(andam) {
                    if let Some(v) = v { let sobra = q.right - q.left - v.iter().sum::<i32>(); let x = q.left + match f.lado { -1 => 0, 1 => sobra, _ => sobra / 2 }; let _ = ExtTextOutW(dc, x, q.top, ETO_OPTIONS(0), None, PCWSTR(l.as_ptr()), l.len() as u32, Some(v.as_ptr())); }
                    else if !l.is_empty() { DrawTextW(dc, &mut l.clone(), &mut q.clone(), jeito); }
                    q.top += passo
                } } else { DrawTextW(dc, &mut t, &mut q, jeito); }
                let _ = GdiFlush();
                let d = std::slice::from_raw_parts(p as *const u8, (l * a * 4) as usize).chunks_exact(4).flat_map(|c| [255, 255, 255, c[1]]).collect();
                let d = if f.contorno > 0.0 { contornar(d, l as usize, a as usize, f.contorno, f.borda) } else { d };
                let d = if f.limpa { let mut d = d; for p in d.chunks_exact_mut(4) { if p[3] == 0 { p.fill(0) } } d } else { d };
                SelectObject(dc, v); let _ = DeleteObject(b.into());
                s = Some(Bruta { formato: 0, marcas: 2, l: l as u32, a: a as u32, il: l as u32, ia: a as u32, imagens: vec![vec![Nivel { l: l as u32, a: a as u32, dados: d }]], quadros: vec![], video: false });
            }
            SelectObject(dc, velha); let _ = DeleteDC(dc);
            s
        }
    }
}
/// Engorda a letra e pinta de outra cor o que sobrou em volta.
fn contornar(d: Vec<u8>, l: usize, a: usize, grosso: f32, cor: [u8; 3]) -> Vec<u8> {
    let g = grosso.ceil() as isize;
    let pontos: Vec<(isize, isize, f32)> = (-g..=g).flat_map(|y| (-g..=g).map(move |x| (x, y))).filter_map(|(x, y)| { let f = (grosso + 0.5 - ((x * x + y * y) as f32).sqrt()).clamp(0.0, 1.0); (f > 0.0).then_some((x, y, f)) }).collect();
    let mut gorda = vec![0u8; l * a];
    for y in 0..a { for x in 0..l {
        let q = d[(y * l + x) * 4 + 3];
        if q == 0 { continue }
        for (dx, dy, f) in &pontos { let (i, j) = (x as isize + dx, y as isize + dy); if i >= 0 && j >= 0 && (i as usize) < l && (j as usize) < a { let p = &mut gorda[j as usize * l + i as usize]; *p = (*p).max((q as f32 * f) as u8) } }
    } }
    let mut r = d;
    for (p, g) in r.chunks_exact_mut(4).zip(gorda) {
        let g = g.max(p[3]);
        if g > 0 { let k = p[3] as f32 / g as f32; for i in 0..3 { p[i] = (255.0 * k + cor[i] as f32 * (1.0 - k)) as u8 } }
        p[3] = g;
    }
    r
}
#[cfg(test)]
mod testes { use super::*; #[test] fn escreve() { let l = Letra::nova("systemfont_arial", None, 40.0); let t = l.desenhar("12:34", Forma { margem: [8, 8], ..Default::default() }).unwrap(); assert!(t.l > 80 && t.a > 50 && t.imagens[0][0].dados.chunks(4).any(|c| c[3] > 200), "{}x{}", t.l, t.a); assert!(l.desenhar("a\nb", Forma::default()).unwrap().a > 80); let c = l.desenhar("12:34", Forma { margem: [8, 8], contorno: 2.0, borda: [0, 0, 0], ..Default::default() }).unwrap(); let conta = |b: &Bruta| b.imagens[0][0].dados.chunks(4).filter(|c| c[3] > 128).count(); assert!(conta(&c) > conta(&t) * 5 / 4 && c.imagens[0][0].dados.chunks(4).any(|c| c[3] > 200 && c[0] < 30)); } }
