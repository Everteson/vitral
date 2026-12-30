//! O que precisa passar por todas as pastas de dentro: a busca e o tamanho de uma pasta. Várias threads andam juntas, e param assim que ninguém mais quer a resposta.
use std::{collections::{HashMap, VecDeque}, path::Path, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*}, Arc, Condvar, Mutex}, thread, time::{Duration, Instant}};
use serde::Serialize;
use super::{caixa, pasta::{self, Item}};
use crate::Resposta;

/// Passa por tudo que está dentro de `raiz`. `cada` recebe a pasta, contada a partir dela, e o que tem lá; `entra` diz em quais pastas seguir.
/// As mais perto vêm antes. Devolve quantas pastas não deixaram ler.
fn andar(raiz: &str, quer: impl Fn(u32) -> bool + Sync, segue: impl Fn() -> bool + Sync, cada: impl Fn(&str, Vec<Item>) + Sync) -> u32 {
    struct Fila { pastas: VecDeque<String>, ocupadas: usize }
    let (fila, sino, negadas) = (Mutex::new(Fila { pastas: [String::new()].into(), ocupadas: 0 }), Condvar::new(), AtomicU32::new(0));
    let raiz = raiz.trim_end_matches('\\');
    thread::scope(|s| for _ in 0..thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8) {
        s.spawn(|| loop {
            let aqui = {
                let mut f = fila.lock().unwrap();
                loop {
                    if !segue() { f.pastas.clear() }
                    if let Some(p) = f.pastas.pop_front() { f.ocupadas += 1; break p }
                    // Vazia, mas alguém ainda pode achar mais pastas.
                    if f.ocupadas == 0 { sino.notify_all(); return }
                    f = sino.wait(f).unwrap();
                }
            };
            let lido = pasta::varrer(&if aqui.is_empty() { format!("{raiz}\\") } else { format!("{raiz}\\{aqui}") }, &quer);
            let mais: Vec<String> = match lido {
                Ok(v) => { let m = v.iter().filter(|i| i.pasta() && !i.aponta()).map(|i| dentro_de(&aqui, &String::from_utf16_lossy(&i.nome))).collect(); if segue() { cada(&aqui, v) } m }
                Err(_) => { negadas.fetch_add(1, Relaxed); vec![] }
            };
            let mut f = fila.lock().unwrap();
            f.ocupadas -= 1; f.pastas.extend(mais);
            sino.notify_all();
        });
    });
    negadas.load(Relaxed)
}
fn dentro_de(pasta: &str, nome: &str) -> String { if pasta.is_empty() { nome.into() } else { format!("{pasta}\\{nome}") } }

// ---------- o que procurar ----------
/// Sem acento e em minúscula, letra por letra, para "acao" achar "Ação".
fn simples(c: char) -> char {
    if c.is_ascii() { return c.to_ascii_lowercase() }
    const DE: &str = "àáâãäåçèéêëìíîïñòóôõöùúûüýÿ"; const PARA: &str = "aaaaaaceeeeiiiinooooouuuuyy";
    let c = c.to_lowercase().next().unwrap_or(c);
    DE.chars().position(|d| d == c).and_then(|n| PARA.chars().nth(n)).unwrap_or(c)
}
fn dobrar(t: impl Iterator<Item = char>) -> Vec<char> { t.filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(simples).collect() }
/// Palavras soltas, todas têm que aparecer. "Entre aspas" vale junto. Com * ou ? a palavra é um molde para o nome inteiro.
pub struct Termo(Vec<Vec<char>>);
impl Termo {
    pub fn de(t: &str) -> Self {
        let (mut v, mut p, mut aspas) = (vec![], String::new(), false);
        for c in t.chars() { if c == '"' { aspas = !aspas } else if c.is_whitespace() && !aspas { if !p.is_empty() { v.push(std::mem::take(&mut p)) } } else { p.push(c) } }
        if !p.is_empty() { v.push(p) }
        Self(v.into_iter().map(|p| dobrar(p.chars())).collect())
    }
    pub fn serve(&self, nome: &[u16]) -> bool {
        let n = dobrar(char::decode_utf16(nome.iter().copied()).map(|c| c.unwrap_or('\u{fffd}')));
        !self.0.is_empty() && self.0.iter().all(|t| if t.contains(&'*') || t.contains(&'?') { molde(t, &n) } else { n.windows(t.len()).any(|j| j == t.as_slice()) })
    }
}
fn molde(m: &[char], n: &[char]) -> bool {
    let (mut i, mut j, mut volta) = (0, 0, None);
    while j < n.len() {
        if m.get(i) == Some(&'*') { volta = Some((i, j)); i += 1 }
        else if m.get(i).is_some_and(|c| *c == '?' || *c == n[j]) { i += 1; j += 1 }
        else if let Some((a, b)) = volta { i = a + 1; j = b + 1; volta = Some((a, b + 1)) }
        else { return false }
    }
    m[i..].iter().all(|c| *c == '*')
}

// ---------- a busca ----------
/// Mais do que isso ninguém lê, e a pessoa precisa é de um termo melhor.
const MAXIMO: usize = 100_000;
struct Busca { id: u32, janela: String, achados: Mutex<Vec<Item>>, acabou: AtomicBool, parada: AtomicBool, de_caixa: bool }
static BUSCAS: Mutex<Vec<Arc<Busca>>> = Mutex::new(vec![]);
static CONTA: AtomicU32 = AtomicU32::new(1);
pub fn parar(janela: &str) { for b in BUSCAS.lock().unwrap().iter().filter(|b| b.janela == janela) { b.parada.store(true, Relaxed) } }
pub fn fechou(janela: &str) { parar(janela); BUSCAS.lock().unwrap().retain(|b| b.janela != janela); parar_de_medir(janela) }
/// Começa e já devolve o número. A de antes, nesta janela, para.
pub fn comecar(janela: &str, caminho: &str, texto: &str, ocultos: bool) -> Resposta<u32> {
    let termo = Termo::de(texto);
    if termo.0.is_empty() { return Err("Digite o que procurar.".into()) }
    parar(janela);
    let caixa = caixa::separar(caminho);
    // Sem caminho é o PC inteiro, e só a lista pronta dá conta.
    if caminho.is_empty() { if !crate::indice::pronto() { return Err("A lista do PC inteiro ainda não está pronta. Ligue em Configurações, Iniciar.".into()) } }
    else if caixa.is_none() && !Path::new(caminho).is_dir() { return Err("Essa pasta não existe mais.".into()) }
    let b = Arc::new(Busca { id: CONTA.fetch_add(1, Relaxed), janela: janela.into(), achados: Mutex::default(), acabou: AtomicBool::new(false), parada: AtomicBool::new(false), de_caixa: caixa.is_some() });
    { let mut v = BUSCAS.lock().unwrap(); let minhas = v.iter().filter(|b| b.janela == janela).count(); if minhas >= 6 { let n = v.iter().position(|b| b.janela == janela).unwrap(); v.remove(n); } v.push(b.clone()); }
    if let Some((a, d)) = caixa { *b.achados.lock().unwrap() = caixa::achar(&a, &d, &|n| termo.serve(n))?; b.acabou.store(true, Relaxed); return Ok(b.id) }
    let (id, caminho, texto) = (b.id, caminho.to_string(), texto.to_string());
    thread::spawn(move || {
        if da_lista(&b, &caminho, &texto, ocultos) { b.acabou.store(true, Relaxed); return }
        andar(&caminho, |a| pasta::a_mostra(a, ocultos), || !b.parada.load(Relaxed), |onde, v| {
            let mut achei: Vec<Item> = v.into_iter().filter(|i| termo.serve(&i.nome)).collect();
            if achei.is_empty() { return }
            if !onde.is_empty() { let antes: Vec<u16> = onde.encode_utf16().chain([92]).collect(); for i in &mut achei { i.nome.splice(0..0, antes.iter().copied()); } }
            let mut t = b.achados.lock().unwrap();
            t.extend(achei);
            if t.len() >= MAXIMO { t.truncate(MAXIMO); b.parada.store(true, Relaxed) }
        });
        b.acabou.store(true, Relaxed);
    });
    Ok(id)
}
/// Com a lista do PC pronta, o nome já se sabe; falta só o tamanho e a data de cada achado, que vêm do disco.
fn da_lista(b: &Busca, caminho: &str, texto: &str, ocultos: bool) -> bool {
    const BASTA: usize = 10_000;
    let Some((nomes, _)) = crate::indice::dentro_de(caminho, texto, ocultos, BASTA, &b.parada) else { return false };
    let (raiz, conta) = (if caminho.is_empty() { String::new() } else { format!("{}\\", caminho.trim_end_matches('\\')) }, AtomicU32::new(0));
    thread::scope(|s| for _ in 0..8 { s.spawn(|| loop {
        let n = conta.fetch_add(1, Relaxed) as usize * 64;
        if n >= nomes.len() || b.parada.load(Relaxed) { return }
        // Sumiu agora há pouco: a lista ainda não sabe, mas o disco sabe.
        let v: Vec<Item> = nomes[n..(n + 64).min(nomes.len())].iter().filter_map(|c| pasta::um(&format!("{raiz}{c}")).filter(|i| pasta::a_mostra(i.atr, ocultos)).map(|i| Item { nome: c.encode_utf16().collect(), ..i })).collect();
        b.achados.lock().unwrap().extend(v);
    }); });
    true
}
/// O que já foi achado, no mesmo bloco de uma pasta. Espera um pouco se ainda está no começo, para busca rápida aparecer de uma vez só.
pub fn achados(id: u32, ordem: pasta::Ordem, desce: bool, espera: bool) -> Resposta<Vec<u8>> {
    let b = BUSCAS.lock().unwrap().iter().find(|b| b.id == id).cloned().ok_or("ACABOU")?;
    let t = Instant::now();
    while espera && !b.acabou.load(Relaxed) && t.elapsed() < Duration::from_millis(250) { thread::sleep(Duration::from_millis(8)) }
    // Antes de copiar: o que chegar depois ainda conta como "procurando".
    let acabou = b.acabou.load(Relaxed);
    let v: Vec<Item> = b.achados.lock().unwrap().iter().map(|i| Item { nome: i.nome.clone(), ..*i }).collect();
    let mut r = pasta::empacotar(&pasta::ordenar(v, ordem, desce));
    r[12] = 2 | b.de_caixa as u8 | if acabou { 0 } else { 4 };
    Ok(r)
}

// ---------- tamanho ----------
#[derive(Serialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Medida { tam: u64, arquivos: u64, pastas: u64, negadas: u32 }
static VEZES: Mutex<Option<HashMap<String, Arc<AtomicU32>>>> = Mutex::new(None);
fn vez_de(janela: &str) -> Arc<AtomicU32> { VEZES.lock().unwrap().get_or_insert_default().entry(janela.into()).or_default().clone() }
/// As contas que esta janela tinha pedido não interessam mais.
pub fn parar_de_medir(janela: &str) { vez_de(janela).fetch_add(1, Relaxed); }
/// Nada quando a pessoa já foi para outro lugar.
pub fn medir(janela: &str, caminho: &str) -> Resposta<Option<Medida>> {
    if let Some((a, d)) = caixa::separar(caminho) { let v = caixa::achar(&a, &d, &|_| true)?; let p = v.iter().filter(|i| i.pasta()).count() as u64; return Ok(Some(Medida { tam: v.iter().map(|i| i.tam).sum(), arquivos: v.len() as u64 - p, pastas: p, negadas: 0 })) }
    let vez = vez_de(janela); let minha = vez.load(Relaxed);
    let (tam, arquivos, pastas) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let negadas = andar(caminho, |_| true, || vez.load(Relaxed) == minha, |_, v| {
        let p = v.iter().filter(|i| i.pasta()).count() as u64;
        tam.fetch_add(v.iter().filter(|i| !i.pasta()).map(|i| i.tam).sum(), Relaxed); arquivos.fetch_add(v.len() as u64 - p, Relaxed); pastas.fetch_add(p, Relaxed);
    });
    Ok((vez.load(Relaxed) == minha).then(|| Medida { tam: tam.into_inner(), arquivos: arquivos.into_inner(), pastas: pastas.into_inner(), negadas }))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::{fs, path::PathBuf};
    fn u(t: &str) -> Vec<u16> { t.encode_utf16().collect() }
    fn chao(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("vitral-busca-{}-{n}", std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir_all(&p).unwrap(); p }
    fn nomes(id: u32) -> Vec<String> { let t = Instant::now(); while !BUSCAS.lock().unwrap().iter().find(|b| b.id == id).unwrap().acabou.load(Relaxed) { assert!(t.elapsed().as_secs() < 20); thread::sleep(Duration::from_millis(5)) } let mut v: Vec<String> = BUSCAS.lock().unwrap().iter().find(|b| b.id == id).unwrap().achados.lock().unwrap().iter().map(|i| String::from_utf16_lossy(&i.nome)).collect(); v.sort(); v }
    #[test] fn termos() {
        for (t, n, sim) in [("acao", "Relatório de AÇÃO.pdf", true), ("ação", "acao.txt", true), ("rel pdf", "Relatório.pdf", true), ("rel doc", "Relatório.pdf", false), ("\"de ação\"", "relatorio de acao", true), ("\"de ação\"", "acao de", false), ("*.pdf", "a.pdf", true), ("*.pdf", "a.pdf.txt", false), ("foto?.jpg", "Foto1.JPG", true), ("foto?.jpg", "foto12.jpg", false), ("*a*b*", "xaxxbx", true), ("", "x", false), ("cafe\u{301}", "CAFÉ", true)] { assert_eq!(Termo::de(t).serve(&u(n)), sim, "{t} em {n}") }
    }
    #[test] fn acha_em_todos_os_niveis() {
        let c = chao("niveis"); let mut esperado = vec![]; for i in 0..12 { for j in 0..6 { let p = format!("p{i}\\q{j}\\r"); fs::create_dir_all(c.join(&p)).unwrap(); fs::write(c.join(&p).join("Ação.txt"), "x").unwrap(); fs::write(c.join(&p).join("outro.txt"), "x").unwrap(); esperado.push(format!("{p}\\Ação.txt")); } } fs::write(c.join("acao na raiz"), "").unwrap(); esperado.push("acao na raiz".into()); esperado.sort();
        let s = c.to_str().unwrap(); let id = comecar("teste-a", s, "acao", false).unwrap(); assert_eq!(nomes(id), esperado); let b = achados(id, pasta::Ordem::Nome, false, true).unwrap(); assert_eq!((b[12], u32::from_le_bytes(b[..4].try_into().unwrap())), (2, 73));
        let m = medir("teste-a", s).unwrap().unwrap(); assert_eq!(m, Medida { tam: 144, arquivos: 145, pastas: 12 + 72 + 72, negadas: 0 });
        // Atalho de pasta não é seguido: aqui ele aponta para a própria raiz, e daria volta para sempre.
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(c.join("volta")).arg(&c).output().unwrap().status.success()); assert_eq!(medir("teste-a", s).unwrap().unwrap().arquivos, 145); fs::remove_dir(c.join("volta")).unwrap(); fs::remove_dir_all(&c).unwrap(); assert!(comecar("teste-a", s, "x", false).is_err()); fechou("teste-a"); assert!(achados(id, pasta::Ordem::Nome, false, false).is_err());
    }
    #[test] fn para_quando_pedem() { let t = Instant::now(); let id = comecar("teste-b", "C:\\Windows", "nome que nao existe em lugar nenhum", true).unwrap(); thread::sleep(Duration::from_millis(30)); parar("teste-b"); assert!(nomes(id).is_empty()); assert!(t.elapsed().as_secs() < 3); let f = thread::spawn(|| medir("teste-c", "C:\\Windows")); thread::sleep(Duration::from_millis(60)); parar_de_medir("teste-c"); assert_eq!(f.join().unwrap().unwrap(), None); }
    /// Só mede: quanto demora de verdade neste PC.
    #[test] #[ignore] fn quanto_demora() { for c in ["C:\\Program Files", "F:\\PROGRAMAS"] { for _ in 0..2 { let t = Instant::now(); let m = medir("teste-d", c).unwrap().unwrap(); eprintln!("{c}: {m:?} em {} ms", t.elapsed().as_millis()); } let t = Instant::now(); let id = comecar("teste-d", c, "*.dll", true).unwrap(); let n = nomes(id).len(); let a = t.elapsed().as_millis(); let t = Instant::now(); let b = achados(id, pasta::Ordem::Nome, false, false).unwrap().len(); eprintln!("  busca: {n} em {a} ms, pronto para a tela em {} ms ({b} bytes)", t.elapsed().as_millis()); } }
}
