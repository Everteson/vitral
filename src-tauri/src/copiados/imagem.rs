//! A imagem da área de transferência, do jeito do Windows (DIB) para PNG e de volta.
const MAIOR: usize = 64 << 20;
/// Largura, altura e as cores em RGBA, de cima para baixo.
#[derive(Clone, PartialEq, Debug)]
pub struct Imagem { pub l: usize, pub a: usize, pub px: Vec<u8> }

fn n(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
/// Só os formatos que os programas põem de verdade: 24 e 32 bits, sem compressão.
pub fn do_dib(b: &[u8]) -> Option<Imagem> {
    let (cab, l, a) = (n(b, 0)? as usize, n(b, 4)? as i32, n(b, 8)? as i32);
    let (bits, modo) = (u16::from_le_bytes([*b.get(14)?, *b.get(15)?]) as usize, n(b, 16)?);
    let (largo, alto) = (usize::try_from(l).ok()?, a.unsigned_abs() as usize);
    if cab < 40 || largo == 0 || alto == 0 || largo.checked_mul(alto)? > MAIOR || !matches!((bits, modo), (24 | 32, 0) | (32, 3)) { return None }
    // As máscaras vêm depois do cabeçalho antigo, e dentro dos mais novos.
    let mascaras = if modo == 3 { [n(b, 40)?, n(b, 44)?, n(b, 48)?] } else { [0xff0000, 0xff00, 0xff] };
    let inicio = cab + if modo == 3 && cab == 40 { 12 } else { 0 } + if bits <= 8 { 0 } else { n(b, 32)? as usize * 4 };
    let linha = (largo * bits).div_ceil(32) * 4;
    let dados = b.get(inicio..inicio.checked_add(linha.checked_mul(alto)?)?)?;
    let desce = |m: u32| m.trailing_zeros().min(31);
    let mut px = vec![255u8; largo * alto * 4];
    for y in 0..alto {
        let de = &dados[if a > 0 { alto - 1 - y } else { y } * linha..][..linha];
        for (x, s) in px[y * largo * 4..][..largo * 4].chunks_exact_mut(4).enumerate() {
            if bits == 24 { let p = &de[x * 3..x * 3 + 3]; s[0] = p[2]; s[1] = p[1]; s[2] = p[0] } else { let v = n(de, x * 4)?; for c in 0..3 { s[c] = ((v & mascaras[c]) >> desce(mascaras[c])) as u8 } }
        }
    }
    Some(Imagem { l: largo, a: alto, px })
}
/// Programa antigo não entende transparência: o que é transparente vira branco.
pub fn em_dib(i: &Imagem) -> Vec<u8> {
    let mut v = Vec::with_capacity(40 + i.px.len());
    for x in [40, i.l as u32, i.a as u32, 1 | 32 << 16, 0, i.px.len() as u32, 0, 0, 0, 0] { v.extend(x.to_le_bytes()) }
    for y in (0..i.a).rev() { for p in i.px[y * i.l * 4..][..i.l * 4].chunks_exact(4) { let a = p[3] as u32; let c = |v: u8| ((v as u32 * a + 255 * (255 - a)) / 255) as u8; v.extend([c(p[2]), c(p[1]), c(p[0]), 255]) } }
    v
}
pub fn do_png(b: &[u8]) -> Option<Imagem> {
    let mut d = png::Decoder::new(std::io::Cursor::new(b));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let (l, a) = (r.info().width as usize, r.info().height as usize);
    if l * a > MAIOR { return None }
    let mut v = vec![0; r.output_buffer_size()?];
    let f = r.next_frame(&mut v).ok()?;
    v.truncate(f.buffer_size());
    let px = match f.color_type { png::ColorType::Rgba => v, png::ColorType::GrayscaleAlpha => v.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(), _ => return None };
    Some(Imagem { l, a, px })
}
pub fn em_png(i: &Imagem) -> Option<Vec<u8>> {
    let mut sai = vec![];
    let mut p = png::Encoder::new(&mut sai, i.l as u32, i.a as u32);
    p.set_color(png::ColorType::Rgba);
    p.set_depth(png::BitDepth::Eight);
    p.set_compression(png::Compression::Fast);
    p.write_header().ok()?.write_image_data(&i.px).ok()?;
    Some(sai)
}
/// Uma menor para a lista, tirando a média dos pontos. Quem já é pequena fica como está.
pub fn menor(i: &Imagem, lado: usize) -> Imagem {
    let vezes = i.l.max(i.a).div_ceil(lado).max(1);
    if vezes == 1 { return i.clone() }
    let (l, a) = ((i.l / vezes).max(1), (i.a / vezes).max(1));
    let mut px = Vec::with_capacity(l * a * 4);
    for y in 0..a { for x in 0..l {
        let mut s = [0u32; 5];
        for yy in y * vezes..((y + 1) * vezes).min(i.a) { for p in i.px[(yy * i.l + x * vezes) * 4..(yy * i.l + ((x + 1) * vezes).min(i.l)) * 4].chunks_exact(4) { for c in 0..4 { s[c] += p[c] as u32 } s[4] += 1 } }
        px.extend((0..4).map(|c| (s[c] / s[4].max(1)) as u8));
    } }
    Imagem { l, a, px }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn xadrez() -> Imagem { Imagem { l: 3, a: 2, px: (0..6u8).flat_map(|k| [k * 40, 255 - k * 40, k, 255]).collect() } }
    #[test] fn vai_e_volta() { let i = xadrez(); assert_eq!(do_dib(&em_dib(&i)), Some(i.clone())); assert_eq!(do_png(&em_png(&i).unwrap()), Some(i)); }
    #[test] fn dib_de_24_com_sobra_na_linha_e_de_cima_para_baixo() {
        let mut b: Vec<u8> = [40u32, 1, (-2i32) as u32, 1 | 24 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect(); b.extend([3, 2, 1, 0, 6, 5, 4, 0]);
        assert_eq!(do_dib(&b).unwrap().px, [1, 2, 3, 255, 4, 5, 6, 255]); assert_eq!(do_dib(&b[..44]), None);
    }
    #[test] fn mascaras_trocadas() { let mut b: Vec<u8> = [40u32, 1, 1, 1 | 32 << 16, 3, 0, 0, 0, 0, 0, 0xff, 0xff00, 0xff0000].iter().flat_map(|x| x.to_le_bytes()).collect(); b.extend([9, 8, 7, 0]); assert_eq!(do_dib(&b).unwrap().px, [9, 8, 7, 255]); }
    #[test] fn lixo_nao_derruba() { for b in [&[][..], &[0; 40], &[255; 60]] { assert_eq!(do_dib(b), None); assert!(do_png(b).is_none()) } }
    #[test] fn transparente_vira_branco() { assert_eq!(&em_dib(&Imagem { l: 1, a: 1, px: vec![0, 0, 0, 0] })[40..], [255, 255, 255, 255]); }
    #[test] fn a_menor_cabe() { let i = Imagem { l: 1000, a: 400, px: vec![100; 1_600_000] }; let m = menor(&i, 360); assert!(m.l <= 360 && m.a <= 360 && m.px.len() == m.l * m.a * 4 && m.px.iter().all(|p| *p == 100), "{}x{}", m.l, m.a); }
}
