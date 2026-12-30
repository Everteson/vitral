//! Lê a MFT, a tabela em que o NTFS guarda o nome de tudo que tem no disco. Só leitura.
//! Roda como administrador, então desconfia de cada número que vem do disco: o que não faz sentido é pulado, e nunca seguido.
use std::io::{self, Read, Seek, SeekFrom};
use super::arvore::{APONTA, OCULTO, PASTA};

/// A pasta raiz é sempre a de número 5. Antes do 24 ficam os arquivos do próprio NTFS.
pub const RAIZ_NTFS: u32 = 5;
const DELES: u64 = 24;
const PEDACO: usize = 4 << 20;

pub enum Achado<'a> { /** Pasta, oculto ou atalho. */ Marcas(u32, u8), /** Um arquivo pode ter vários nomes, cada um numa pasta. */ Nome { numero: u32, dona: u32, nome: &'a [u16] } }

fn u16_em(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?)) }
fn u32_em(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?)) }
fn u64_em(b: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i.checked_add(8)?)?.try_into().ok()?)) }
fn ruim(t: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, t.to_string()) }
/// Os 16 bits de cima contam quantas vezes o número foi reaproveitado.
fn numero(r: u64) -> u64 { r & 0xFFFF_FFFF_FFFF }

struct Forma { cluster: u64, registro: usize, mft: u64 }
fn forma(b: &[u8]) -> Option<Forma> {
    if b.get(3..11)? != b"NTFS    " { return None }
    let setor = u16_em(b, 11)? as u64;
    let por = b[13] as u64;
    let cluster = setor * if por > 128 { 1 << (256 - por).min(12) } else { por };
    let r = b[64] as i8;
    let registro = if r < 0 { 1u64.checked_shl(-(r as i32) as u32)? } else { r as u64 * cluster };
    if !(512..=4096).contains(&setor) || !setor.is_power_of_two() || !cluster.is_power_of_two() || cluster > 2 << 20 || !(1024..=65536).contains(&registro) || !registro.is_power_of_two() { return None }
    Some(Forma { cluster, registro: registro as usize, mft: u64_em(b, 48)? })
}
/// O NTFS troca os dois últimos bytes de cada 512 por um número, para saber se a gravação parou no meio. Aqui eles voltam. Falso: esse registro não vale.
fn arrumar(r: &mut [u8]) -> bool {
    if r.get(..4) != Some(b"FILE") { return false }
    let (Some(onde), Some(n)) = (u16_em(r, 4), u16_em(r, 6)) else { return false };
    let (onde, n) = (onde as usize, n as usize);
    if n != r.len() / 512 + 1 || onde + n * 2 > 510 { return false }
    for i in 1..n {
        let fim = i * 512 - 2;
        if r[fim..fim + 2] != r[onde..onde + 2] { return false }
        let certo = [r[onde + i * 2], r[onde + i * 2 + 1]];
        r[fim..fim + 2].copy_from_slice(&certo);
    }
    true
}
/// Cada propriedade do arquivo: o tipo e os bytes dela.
fn partes(r: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    let mut i = u16_em(r, 20).unwrap_or(0) as usize;
    std::iter::from_fn(move || {
        let (tipo, tam) = (u32_em(r, i)?, u32_em(r, i + 4)? as usize);
        if tipo == u32::MAX || tam < 24 || i < 40 { return None }
        let p = r.get(i..i.checked_add(tam)?)?;
        i += tam;
        Some((tipo, p))
    })
}
/// O conteúdo, quando ele mora no próprio registro.
fn conteudo(p: &[u8]) -> Option<&[u8]> { if p[8] != 0 { return None } let (n, i) = (u32_em(p, 16)? as usize, u16_em(p, 20)? as usize); p.get(i..i.checked_add(n)?) }
/// Onde estão os pedaços de um arquivo grande: o cluster e quantos.
fn pedacos(p: &[u8]) -> Option<Vec<(u64, u64)>> {
    let (mut i, mut aqui, mut v) = (u16_em(p, 32)? as usize, 0i64, vec![]);
    while *p.get(i)? != 0 {
        let (nt, no) = ((p[i] & 15) as usize, (p[i] >> 4) as usize);
        // Sem endereço é buraco, e a MFT não tem buraco.
        if nt == 0 || nt > 8 || no == 0 || no > 8 { return None }
        let (t, o) = (p.get(i + 1..i + 1 + nt)?, p.get(i + 1 + nt..i + 1 + nt + no)?);
        let quantos = t.iter().rev().fold(0u64, |a, b| a << 8 | *b as u64);
        let pulo = o.iter().rev().fold(if o[no - 1] & 128 != 0 { -1i64 } else { 0 }, |a, b| a << 8 | *b as i64);
        aqui = aqui.checked_add(pulo)?;
        if aqui < 0 || quantos == 0 { return None }
        v.push((aqui as u64, quantos));
        i += 1 + nt + no;
    }
    Some(v)
}
fn ler_em(f: &mut (impl Read + Seek), onde: u64, b: &mut [u8]) -> io::Result<()> { f.seek(SeekFrom::Start(onde))?; f.read_exact(b) }

/// Os pedaços da própria MFT. Num disco velho ela fica tão picada que a lista continua noutros registros dela mesma.
fn mapa(f: &mut (impl Read + Seek), g: &Forma) -> io::Result<(Vec<(u64, u64)>, u64)> {
    const DADOS: u32 = 0x80;
    const LISTA: u32 = 0x20;
    let inicio = g.mft.checked_mul(g.cluster).ok_or_else(|| ruim("endereço da MFT"))?;
    let mut r = vec![0; g.registro.max(4096)];
    ler_em(f, inicio, &mut r)?;
    r.truncate(g.registro);
    if !arrumar(&mut r) { return Err(ruim("o primeiro registro da MFT")) }
    let dados = |r: &[u8]| -> Vec<(u64, Vec<(u64, u64)>, u64)> { partes(r).filter(|(t, p)| *t == DADOS && p[8] != 0 && p[9] == 0).filter_map(|(_, p)| Some((u64_em(p, 16)?, pedacos(p)?, u64_em(p, 48).unwrap_or(0)))).collect() };
    let mut v = dados(&r);
    let tam = v.iter().find(|x| x.0 == 0).map(|x| x.2).ok_or_else(|| ruim("o tamanho da MFT"))?;
    if let Some((_, p)) = partes(&r).find(|(t, _)| *t == LISTA) {
        let lista = conteudo(p).ok_or_else(|| ruim("MFT picada demais"))?;
        let (mut i, mut vistos) = (0, vec![0u64]);
        while let (Some(tipo), Some(t), Some(onde)) = (u32_em(lista, i), u16_em(lista, i + 4), u64_em(lista, i + 16)) {
            if t < 24 { break }
            let n = numero(onde);
            if tipo == DADOS && !vistos.contains(&n) {
                vistos.push(n);
                v.sort_by_key(|x| x.0);
                let mut e = vec![0; g.registro.max(4096)];
                // Lê a página inteira em que ele está: disco de verdade só lê em setores.
                let onde = achar(&juntar(&v), n * g.registro as u64, g.cluster).ok_or_else(|| ruim("um pedaço da MFT"))?;
                let sobra = (onde % 4096) as usize;
                ler_em(f, onde - sobra as u64, &mut e)?;
                let e = e.get_mut(sobra..sobra + g.registro).ok_or_else(|| ruim("um pedaço da MFT"))?;
                if !arrumar(e) { return Err(ruim("um pedaço da MFT")) }
                v.extend(dados(e));
            }
            i += t as usize;
        }
    }
    v.sort_by_key(|x| x.0);
    // Todos os pedaços, um colado no outro, até cobrir o tamanho.
    let mut vcn = 0;
    for (de, p, _) in &v { if *de != vcn { return Err(ruim("falta um pedaço da MFT")) } vcn += p.iter().map(|x| x.1).sum::<u64>(); }
    if vcn.checked_mul(g.cluster).is_none_or(|t| t < tam) || tam / g.registro as u64 > u32::MAX as u64 { return Err(ruim("a MFT não fecha")) }
    Ok((juntar(&v), tam))
}
fn juntar(v: &[(u64, Vec<(u64, u64)>, u64)]) -> Vec<(u64, u64)> { v.iter().flat_map(|x| x.1.iter().copied()).collect() }
fn achar(p: &[(u64, u64)], mut posicao: u64, cluster: u64) -> Option<u64> { for (c, n) in p { let t = n.checked_mul(cluster)?; if posicao < t { return c.checked_mul(cluster)?.checked_add(posicao) } posicao -= t } None }

/// Passa por tudo que tem no disco. `cada` devolve erro para parar no meio.
pub fn ler(f: &mut (impl Read + Seek), mut cada: impl FnMut(Achado) -> io::Result<()>) -> io::Result<()> {
    let mut b = vec![0; 4096];
    ler_em(f, 0, &mut b)?;
    let g = forma(&b).ok_or_else(|| ruim("não é NTFS"))?;
    let (onde, tam) = mapa(f, &g)?;
    let (mut falta, mut n, mut resto, mut nome) = (tam, 0u64, Vec::<u8>::with_capacity(PEDACO + g.registro), Vec::<u16>::new());
    for (c, quantos) in onde {
        let (mut p, mut t) = (c * g.cluster, quantos * g.cluster);
        while t > 0 && falta > 0 {
            let agora = t.min(PEDACO as u64) as usize;
            let i = resto.len();
            resto.resize(i + agora, 0);
            ler_em(f, p, &mut resto[i..])?;
            (p, t) = (p + agora as u64, t - agora as u64);
            let mut feitos = 0;
            while resto.len() - feitos >= g.registro && falta >= g.registro as u64 {
                registro(&mut resto[feitos..feitos + g.registro], n, &mut nome, &mut cada)?;
                feitos += g.registro; n += 1; falta -= g.registro as u64;
            }
            resto.drain(..feitos);
        }
    }
    Ok(())
}
fn registro(r: &mut [u8], n: u64, nome: &mut Vec<u16>, cada: &mut impl FnMut(Achado) -> io::Result<()>) -> io::Result<()> {
    if n < DELES || !arrumar(r) { return Ok(()) }
    let (Some(jeito), Some(base)) = (u16_em(r, 22), u64_em(r, 32)) else { return Ok(()) };
    if jeito & 1 == 0 { return Ok(()) }
    // Arquivo com muita coisa continua noutro registro, que diz de quem é.
    let dele = if numero(base) == 0 { n } else { numero(base) };
    if dele < DELES || dele > u32::MAX as u64 { return Ok(()) }
    let mut m = if numero(base) == 0 && jeito & 2 != 0 { PASTA } else { 0 };
    for (tipo, p) in partes(r) {
        let Some(c) = conteudo(p) else { continue };
        match tipo {
            0x10 => if u32_em(c, 32).unwrap_or(0) & 2 != 0 { m |= OCULTO },
            0x30 => {
                let (Some(dona), Some(atr), Some(marca), Some(&letras), Some(&jeito)) = (u64_em(c, 0), u32_em(c, 56), u32_em(c, 60), c.get(64), c.get(65)) else { continue };
                if atr & 0x400 != 0 && marca & 0x2000_0000 != 0 { m |= APONTA }
                // O nome curto do DOS repete um que já veio.
                let (dona, Some(l)) = (numero(dona), c.get(66..66 + letras as usize * 2)) else { continue };
                if jeito == 2 || dona > u32::MAX as u64 || l.is_empty() { continue }
                nome.clear();
                nome.extend(l.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])));
                cada(Achado::Nome { numero: dele as u32, dona: dona as u32, nome })?;
            }
            0xC0 => if u32_em(c, 0).unwrap_or(0) & 0x2000_0000 != 0 { m |= APONTA },
            _ => {}
        }
    }
    if m != 0 { cada(Achado::Marcas(dele as u32, m))? }
    Ok(())
}

#[cfg(test)]
pub mod testes {
    use super::*;
    const R: usize = 1024;
    const C: usize = 4096;
    fn parte(tipo: u32, c: &[u8]) -> Vec<u8> { let t = (24 + c.len()).div_ceil(8) * 8; let mut p = vec![0; t]; p[..4].copy_from_slice(&tipo.to_le_bytes()); p[4..8].copy_from_slice(&(t as u32).to_le_bytes()); p[16..20].copy_from_slice(&(c.len() as u32).to_le_bytes()); p[20] = 24; p[24..24 + c.len()].copy_from_slice(c); p }
    fn chama(dona: u64, nome: &str, jeito: u8) -> Vec<u8> { let l: Vec<u16> = nome.encode_utf16().collect(); let mut c = vec![0; 66]; c[..8].copy_from_slice(&(dona | 3 << 48).to_le_bytes()); c[64] = l.len() as u8; c[65] = jeito; c.extend(l.iter().flat_map(|x| x.to_le_bytes())); parte(0x30, &c) }
    fn info(atr: u32) -> Vec<u8> { let mut c = vec![0; 48]; c[32..36].copy_from_slice(&atr.to_le_bytes()); parte(0x10, &c) }
    fn grande(vcn: u64, tam: u64, p: &[(i64, u8)]) -> Vec<u8> { let mut r: Vec<u8> = p.iter().flat_map(|(o, n)| { let o = o.to_le_bytes(); [0x31, *n, o[0], o[1], o[2]] }).collect(); r.push(0); let t = (64 + r.len()).div_ceil(8) * 8; let mut v = vec![0; t]; v[0] = 0x80; v[4..8].copy_from_slice(&(t as u32).to_le_bytes()); v[8] = 1; v[16..24].copy_from_slice(&vcn.to_le_bytes()); v[32] = 64; v[48..56].copy_from_slice(&tam.to_le_bytes()); v[64..64 + r.len()].copy_from_slice(&r); v }
    /// Um registro com o carimbo de cada 512 bytes, como o NTFS grava.
    fn reg(jeito: u16, base: u64, partes: &[Vec<u8>]) -> Vec<u8> { let mut r = vec![0; R]; r[..4].copy_from_slice(b"FILE"); r[4] = 48; r[6] = 3; r[20] = 56; r[22..24].copy_from_slice(&jeito.to_le_bytes()); r[32..40].copy_from_slice(&base.to_le_bytes()); let mut i = 56; for p in partes { r[i..i + p.len()].copy_from_slice(p); i += p.len() } r[i..i + 4].copy_from_slice(&[255; 4]); r[48..50].copy_from_slice(&[7, 9]); for k in 1..3 { let f = k * 512 - 2; let (a, b) = (r[f], r[f + 1]); r[48 + k * 2] = a; r[49 + k * 2] = b; r[f] = 7; r[f + 1] = 9 } r }
    /// Um disco de mentira. A MFT fica em três pedaços fora de ordem, e o último só aparece num registro de continuação.
    pub fn disco() -> Vec<u8> {
        let mut m = vec![vec![0; R]; 48]; let mut por = |n: usize, r: Vec<u8>| m[n] = r;
        let lista = { let mut l = vec![]; for (vcn, n) in [(0u64, 0u64), (8, 16)] { let mut e = vec![0; 32]; e[0] = 0x80; e[4] = 32; e[8..16].copy_from_slice(&vcn.to_le_bytes()); e[16..24].copy_from_slice(&(n | 1 << 48).to_le_bytes()); l.extend(e) } parte(0x20, &l) };
        por(0, reg(1, 0, &[lista, grande(0, 48 * R as u64, &[(20, 5), (-10, 3)])])); por(16, reg(1, 0, &[grande(8, 0, &[(40, 4)])])); por(5, reg(3, 0, &[info(6), chama(5, ".", 3)]));
        por(24, reg(3, 0, &[info(0), chama(5, "Projetos", 1), chama(5, "PROJET~1", 2)])); por(25, reg(1, 0, &[info(2), chama(24, "ação.txt", 1)]));
        // Dois nomes: um aqui, outro num registro de continuação.
        por(26, reg(1, 0, &[info(0), chama(24, "um.dll", 1)])); por(40, reg(1, 26 | 2 << 48, &[chama(27, "outro.dll", 1)])); por(27, reg(3, 0, &[chama(5, "Windows", 3)]));
        por(28, reg(3, 0, &[info(0x400), chama(5, "atalho", 1), parte(0xC0, &0xA000_0003u32.to_le_bytes())])); por(29, reg(3, 0, &[info(0x400), chama(5, "OneDrive", 1), parte(0xC0, &0x9000_001Au32.to_le_bytes())])); por(30, reg(1, 0, &[chama(28, "escondido-no-atalho.txt", 1)]));
        por(31, reg(0, 0, &[chama(5, "apagado.txt", 1)])); let mut r = reg(1, 0, &[chama(5, "pela metade.txt", 1)]); r[1022] = 1; por(32, r); por(33, reg(3, 0, &[chama(5, "$Recycle.Bin", 1)])); por(34, reg(1, 0, &[chama(33, "lixo.txt", 1)])); por(47, reg(1, 0, &[chama(27, "ultimo.exe", 1)]));
        let mut d = vec![0; 48 * C]; d[3..11].copy_from_slice(b"NTFS    "); d[11..13].copy_from_slice(&512u16.to_le_bytes()); d[13] = 8; d[48] = 20; d[64] = -10i8 as u8;
        for (n, r) in m.iter().enumerate() { let vcn = n / 4; let c = match vcn { 0..5 => 20 + vcn, 5..8 => 10 + vcn - 5, _ => 40 + vcn - 8 }; let i = c * C + n % 4 * R; d[i..i + R].copy_from_slice(r) } d
    }
    pub fn tudo(d: Vec<u8>) -> io::Result<(Vec<(u32, u32, String)>, Vec<(u32, u8)>)> { let (mut n, mut m) = (vec![], vec![]); ler(&mut io::Cursor::new(d), |a| { match a { Achado::Marcas(i, k) => m.push((i, k)), Achado::Nome { numero, dona, nome } => n.push((numero, dona, String::from_utf16_lossy(nome))) } Ok(()) })?; Ok((n, m)) }
    #[test] fn le_uma_mft_picada() {
        let (n, m) = tudo(disco()).unwrap(); let n: Vec<_> = n.iter().map(|(a, b, c)| (*a, *b, c.as_str())).collect();
        assert_eq!(n, [(24, 5, "Projetos"), (25, 24, "ação.txt"), (26, 24, "um.dll"), (27, 5, "Windows"), (28, 5, "atalho"), (29, 5, "OneDrive"), (30, 28, "escondido-no-atalho.txt"), (33, 5, "$Recycle.Bin"), (34, 33, "lixo.txt"), (26, 27, "outro.dll"), (47, 27, "ultimo.exe")]);
        assert_eq!(m, [(24, PASTA), (25, OCULTO), (27, PASTA), (28, PASTA | APONTA), (29, PASTA), (33, PASTA)]);
    }
    /// Roda com poder total: disco estragado pode dar erro, mas nunca derrubar nem travar.
    #[test] fn disco_estragado_nao_derruba() {
        assert!(tudo(vec![0; 8192]).is_err()); assert!(tudo(disco()[..90_000].to_vec()).is_err()); let mut x = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..4000 { let mut d = disco(); for _ in 0..6 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; let i = if x & 1 == 0 { 20 * C + (x >> 8) as usize % R } else { (x >> 8) as usize % d.len() }; d[i] = (x >> 40) as u8 } let _ = tudo(d); }
    }
}
