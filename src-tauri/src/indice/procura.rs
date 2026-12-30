//! Comparar um nome com o que a pessoa digitou, milhões de vezes por tecla. Por isso nada aqui pede memória no caminho comum.
use std::{cmp::Reverse, collections::HashMap, sync::atomic::{AtomicBool, Ordering::Relaxed}, thread};
use super::arvore::{Arvore, ACENTO, APONTA, OCULTO, PASTA, RAIZ};

/// Sem acento e em minúscula.
fn simples(t: &str) -> String {
    const DE: &str = "àáâãäåçèéêëìíîïñòóôõöùúûüýÿ"; const PARA: &[u8] = b"aaaaaaceeeeiiiinooooouuuuyy";
    t.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_lowercase).map(|c| if c.is_ascii() { c } else { DE.chars().position(|d| d == c).map_or(c, |n| PARA[n] as char) }).collect()
}
/// As palavras do pedido. Todas têm que aparecer, no nome ou numa das pastas de cima. "Entre aspas" vale junto, e com * ou ? é um molde do nome.
pub struct Pedido { palavras: Vec<Palavra>, todas: u32, inteiro: String }
struct Palavra { texto: Vec<u8>, molde: bool, ascii: bool }
impl Pedido {
    pub fn de(t: &str) -> Option<Self> {
        let (mut v, mut p, mut aspas) = (vec![], String::new(), false);
        for c in simples(t).chars() { if c == '"' { aspas = !aspas } else if (c.is_whitespace() || c == '\\' || c == '/') && !aspas { if !p.is_empty() { v.push(std::mem::take(&mut p)) } } else { p.push(c) } }
        if !p.is_empty() { v.push(p) }
        // Aspas que a pessoa ainda não fechou deixam espaço sobrando.
        let mut v: Vec<String> = v.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        v.truncate(16);
        if v.is_empty() { return None }
        Some(Self { todas: (1 << v.len()) - 1, inteiro: v.join(" "), palavras: v.into_iter().map(|p| Palavra { molde: p.contains(['*', '?']), ascii: p.is_ascii(), texto: p.into_bytes() }).collect() })
    }
    /// Um bit para cada palavra que este nome tem.
    fn quais(&self, nome: &[u8], marcas: u8) -> u32 {
        let dobrado; let (n, limpo) = if marcas & ACENTO != 0 { dobrado = simples(&String::from_utf8_lossy(nome)); (dobrado.as_bytes(), true) } else { (nome, false) };
        self.palavras.iter().enumerate().filter(|(_, p)| if p.molde { molde(&p.texto, n) } else if !limpo && !p.ascii { false } else { tem(n, &p.texto) }).fold(0, |a, (i, _)| a | 1 << i)
    }
}
/// `p` já vem em minúscula. Olha a primeira letra antes de comparar o resto.
fn tem(n: &[u8], p: &[u8]) -> bool {
    if p.len() > n.len() { return false }
    let (a, b) = (p[0], p[0].to_ascii_uppercase());
    n[..=n.len() - p.len()].iter().enumerate().any(|(i, c)| (*c == a || *c == b) && n[i + 1..i + p.len()].iter().zip(&p[1..]).all(|(x, y)| x.to_ascii_lowercase() == *y))
}
fn molde(m: &[u8], n: &[u8]) -> bool {
    let (mut i, mut j, mut volta) = (0, 0, None);
    while j < n.len() {
        if m.get(i) == Some(&b'*') { volta = Some((i, j)); i += 1 }
        else if m.get(i).is_some_and(|c| *c == b'?' || *c == n[j].to_ascii_lowercase()) { i += 1; j += 1 }
        else if let Some((a, b)) = volta { i = a + 1; j = b + 1; volta = Some((a, b + 1)) }
        else { return false }
    }
    m[i..].iter().all(|c| *c == b'*')
}

/// Pastas que programas enchem sozinhos. O que está nelas aparece, mas depois do resto.
const BARULHO: &[&str] = &["node_modules", ".git", "appdata", "programdata", "windows", "winsxs", "$recycle.bin", "target", "cache", ".cache", "__pycache__", ".cargo", ".rustup", ".gradle", ".nuget", ".venv", "venv", "site-packages", "temp", "tmp", "obj"];
/// Quanto o nome combina. Maior é melhor.
fn nota(p: &Pedido, nome: &[u8], marcas: u8) -> i32 {
    let n = simples(&String::from_utf8_lossy(nome)); let n = n.as_str();
    let sem_final = n.rsplit_once('.').map_or(n, |(a, _)| a);
    let q = p.inteiro.as_str();
    let primeira = std::str::from_utf8(&p.palavras[0].texto).unwrap_or_default();
    let comeca = |t: &str| n.match_indices(t).any(|(i, _)| i == 0 || !n[..i].chars().next_back().is_some_and(char::is_alphanumeric));
    let base = if n == q || sem_final == q { 1000 } else if n.starts_with(q) { 800 } else if comeca(q) { 600 } else if n.contains(q) { 450 } else if comeca(primeira) { 350 } else { 250 };
    // Entre iguais, o nome curto costuma ser o certo.
    base - n.len().min(120) as i32 + if marcas & PASTA != 0 { 40 } else { 0 }
}

pub struct Regra<'a> { /** Só o que está dentro desta pasta. */ pub dentro: u32, /** As palavras têm que estar no nome, e a pasta não ajuda. */ pub so_nome: bool, pub ocultos: bool, pub maximo: usize, pub parar: &'a AtomicBool }
/// Lembra o que já se sabe de cada pasta: as palavras que o caminho dela tem, se está dentro da pasta pedida, se está escondida, e se é barulho.
#[derive(Clone, Copy)]
struct Sabida { palavras: u32, dentro: bool, escondida: bool, barulho: bool }
fn saber(a: &Arvore, p: &Pedido, r: &Regra, i: u32, memo: &mut HashMap<u32, Sabida>) -> Sabida {
    if let Some(s) = memo.get(&i) { return *s }
    let mut fila = vec![i];
    while let Some(d) = a.dona(*fila.last().unwrap()) { if memo.contains_key(&d) || fila.len() > 400 { break } fila.push(d) }
    let mut s = fila.last().and_then(|t| a.dona(*t)).and_then(|d| memo.get(&d).copied()).unwrap_or(Sabida { palavras: 0, dentro: false, escondida: false, barulho: false });
    while let Some(x) = fila.pop() {
        let (n, m) = (a.nome(x), a.marcas(x));
        s = Sabida { palavras: s.palavras | if r.so_nome { 0 } else { p.quais(n, m) }, dentro: s.dentro || x == r.dentro, escondida: s.escondida && x != r.dentro || m & OCULTO != 0 && x != r.dentro && x != RAIZ, barulho: s.barulho && x != r.dentro || x != r.dentro && BARULHO.iter().any(|b| n.eq_ignore_ascii_case(b.as_bytes())) };
        memo.insert(x, s);
    }
    s
}
/// Os melhores, com a nota de cada um. O segundo diz se tinha mais do que coube.
pub fn procurar(a: &Arvore, p: &Pedido, r: &Regra) -> (Vec<(i32, u32)>, bool) {
    let total = a.total();
    let n = thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 12) as u32;
    // Pedaços pequenos: quem terminar pega outro, e parar no meio é rápido.
    let (pedaco, conta) = ((total / (n * 4)).max(20_000), std::sync::atomic::AtomicU32::new(0));
    let partes: Vec<(Vec<(i32, u32)>, bool)> = thread::scope(|s| (0..n.min(total / pedaco + 1)).map(|_| s.spawn(|| {
        let (mut v, mut cortou, mut memo, mut vistos) = (vec![], false, HashMap::new(), vec![]);
        loop {
            let de = conta.fetch_add(pedaco, Relaxed);
            if de >= total || r.parar.load(Relaxed) { break }
            a.faixa(de, (de + pedaco).min(total), |i, nome, marcas| { let q = p.quais(nome, marcas); if q != 0 && i != RAIZ { vistos.push((i, q)) } });
            for (i, q) in vistos.drain(..) {
                if r.so_nome && q != p.todas || !a.vivo(i) || a.marcas(i) & OCULTO != 0 && !r.ocultos { continue }
                let s = saber(a, p, r, a.dona(i).unwrap_or(RAIZ), &mut memo);
                if (q | s.palavras) != p.todas || !s.dentro || s.escondida && !r.ocultos { continue }
                v.push((nota(p, a.nome(i), a.marcas(i)) - if s.barulho { 700 } else { 0 } - if q == p.todas { 0 } else { 150 }, i));
            }
            if v.len() > r.maximo * 2 + 1000 { melhores(&mut v, r.maximo); cortou = true }
        }
        (v, cortou)
    })).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap_or_default()).collect());
    let mut cortou = partes.iter().any(|x| x.1);
    let mut v: Vec<(i32, u32)> = partes.into_iter().flat_map(|x| x.0).collect();
    cortou |= v.len() > r.maximo;
    melhores(&mut v, r.maximo);
    (v, cortou)
}
fn melhores(v: &mut Vec<(i32, u32)>, n: usize) { if v.len() > n && n > 0 { v.select_nth_unstable_by_key(n, |x| (Reverse(x.0), x.1)); v.truncate(n) } v.sort_unstable_by_key(|x| (Reverse(x.0), x.1)) }
/// Não segue atalho de pasta: contaria tudo de novo.
pub fn entra(marcas: u8) -> bool { marcas & PASTA != 0 && marcas & APONTA == 0 }

#[cfg(test)]
mod testes {
    use super::{super::arvore::testes::{montar, sumir}, *};
    fn achar(a: &Arvore, t: &str, dentro: &str, so_nome: bool, ocultos: bool) -> Vec<String> { let parar = AtomicBool::new(false); procurar(a, &Pedido::de(t).unwrap(), &Regra { dentro: a.achar(dentro).unwrap(), so_nome, ocultos, maximo: 50, parar: &parar }).0.into_iter().map(|(_, i)| a.caminho(i)).collect() }
    #[test] fn acha_pelo_nome_e_pelo_caminho() {
        let a = montar("procura"); assert_eq!(achar(&a, "ACAO", "", false, false), ["C:\\Ação.txt"]); assert_eq!(achar(&a, "vitral mod", "", false, false), ["C:\\Projetos\\vitral\\mod.rs"]); assert!(achar(&a, "vitral mod", "", true, false).is_empty(), "só no nome");
        assert_eq!(achar(&a, "projetos\\notas", "", false, false), ["C:\\Projetos\\notas.md"]); assert_eq!(achar(&a, "*.md", "", true, false), ["C:\\Projetos\\notas.md"]); assert_eq!(achar(&a, "vi", "", true, false), ["C:\\Projetos\\vitral"]); assert!(achar(&a, "acao", "Projetos", true, false).is_empty(), "fora da pasta pedida");
        assert!(achar(&a, "segredo", "", true, false).is_empty()); assert_eq!(achar(&a, "segredo", "", true, true), ["C:\\Projetos\\vitral\\Segredo"]); sumir(a);
    }
    #[test] fn o_mais_parecido_vem_antes() {
        let mut a = montar("ordem"); a.conferir(RAIZ, &[("Projetos".into(), PASTA), ("AppData".into(), PASTA), ("meu contrato.pdf".into(), 0), ("contrato.pdf".into(), 0), ("contratos antigos.zip".into(), 0), ("subcontrato.txt".into(), 0)]); let d = a.achar("AppData").unwrap(); a.conferir(d, &[("contrato.pdf".into(), 0)]);
        assert_eq!(achar(&a, "contrato", "", false, false), ["C:\\contrato.pdf", "C:\\contratos antigos.zip", "C:\\meu contrato.pdf", "C:\\subcontrato.txt", "C:\\AppData\\contrato.pdf"]); sumir(a);
    }
    #[test] fn pecas() {
        assert!(tem(b"Relatorio.PDF", b"pdf") && tem(b"a", b"a") && !tem(b"a", b"ab") && !tem(b"", b"a") && tem(b"aab", b"ab")); assert!(molde(b"*.p?f", b"x.PDF") && !molde(b"a*", b"ba") && molde(b"*", b"")); assert_eq!(simples("AÇÃO ÿ e\u{301}"), "acao y e");
        assert!(Pedido::de("  \" ").is_none()); assert_eq!(Pedido::de("\"a b\" c").unwrap().palavras.len(), 2); let mut v = vec![(1, 1), (5, 2), (3, 3)]; melhores(&mut v, 2); assert_eq!(v, [(5, 2), (3, 3)]);
    }
}
