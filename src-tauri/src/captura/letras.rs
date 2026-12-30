//! O texto que está numa imagem, lido pelo próprio Windows, neste PC.
use windows::{core::*, Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap}, Media::Ocr::OcrEngine, Security::Cryptography::CryptographicBuffer, Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED}};
use crate::copiados::imagem::Imagem;

/// Letra pequena sai melhor com a imagem maior, até onde o leitor aceita.
fn vezes(l: usize, a: usize, maior: usize) -> usize { if l.max(a) * 3 <= maior.min(3000) { 3 } else if l.max(a) * 2 <= maior.min(5200) { 2 } else { 1 } }
/// Aumenta misturando os vizinhos: repetir pontos deixaria a letra serrilhada, e o leitor erra mais.
fn maior(i: &Imagem, n: usize) -> Imagem {
    if n == 1 { return i.clone() }
    let (l, a) = (i.l * n, i.a * n);
    let ponto = |x: usize, y: usize, c: usize| i.px[(y * i.l + x) * 4 + c] as usize;
    let eixo = |v: usize, max: usize| { let p = (v * 2 + 1).saturating_sub(n); let q = p / (2 * n); (q.min(max - 1), (q + 1).min(max - 1), p % (2 * n)) };
    let mut px = Vec::with_capacity(l * a * 4);
    for y in 0..a { let (y0, y1, fy) = eixo(y, i.a); for x in 0..l { let (x0, x1, fx) = eixo(x, i.l); let t = 2 * n; for c in 0..4 { px.push(((ponto(x0, y0, c) * (t - fx) * (t - fy) + ponto(x1, y0, c) * fx * (t - fy) + ponto(x0, y1, c) * (t - fx) * fy + ponto(x1, y1, c) * fx * fy) / (t * t)) as u8) } } }
    Imagem { l, a, px }
}
/// Uma linha por linha da imagem. Vazio quando não achou letra nenhuma.
pub fn ler(i: &Imagem) -> std::result::Result<String, String> {
    let erro = |e: Error| e.message();
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let teto = OcrEngine::MaxImageDimension().map_err(erro)? as usize;
    if i.l.max(i.a) > teto { return Err("A imagem é grande demais para ler o texto.".into()) }
    let leitor = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| "O Windows não tem leitor de texto para o seu idioma. Dá para instalar em Configurações, Idioma, Reconhecimento óptico de caracteres.")?;
    let g = maior(i, vezes(i.l, i.a, teto));
    let mut v = vec![];
    // Em volta de um recorte justo o leitor perde a primeira e a última letra: uma margem da cor do canto resolve.
    const M: usize = 24;
    let (l, a) = (g.l + 2 * M, g.a + 2 * M);
    v.reserve(l * a * 4);
    let canto = [g.px[2], g.px[1], g.px[0], 255];
    for y in 0..a { for x in 0..l { if y < M || y >= g.a + M || x < M || x >= g.l + M { v.extend(canto) } else { let p = &g.px[((y - M) * g.l + x - M) * 4..]; v.extend([p[2], p[1], p[0], 255]) } } }
    let b = CryptographicBuffer::CreateFromByteArray(&v).map_err(erro)?;
    let mapa = SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, l as i32, a as i32).map_err(erro)?;
    let r = leitor.RecognizeAsync(&mapa).and_then(|r| r.join()).map_err(erro)?;
    let mut linhas = vec![];
    for l in r.Lines().map_err(erro)? { linhas.push(l.Text().map_err(erro)?.to_string()) }
    Ok(linhas.join("\r\n"))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn aumentar_mantem_as_cores() {
        let i = Imagem { l: 2, a: 1, px: vec![0, 0, 0, 255, 200, 200, 200, 255] }; let g = maior(&i, 2); assert_eq!((g.l, g.a), (4, 2)); assert_eq!((g.px[0], g.px[12]), (0, 200)); assert!(g.px[4] < g.px[8] && g.px[3] == 255);
        assert_eq!((vezes(800, 100, 10000), vezes(1900, 100, 10000), vezes(4000, 100, 10000)), (3, 2, 1));
    }
}
