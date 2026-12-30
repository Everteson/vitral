//! De onde vêm os arquivos de uma cena: o pacote dela, a pasta dela, e os que todas usam, da instalação do Wallpaper Engine.
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::Mutex};
use serde_json::Value;

pub struct Fonte { dentro: HashMap<String, (usize, usize)>, corpo: Vec<u8>, pasta: PathBuf, comuns: PathBuf, efeitos: Vec<PathBuf>, achados: Mutex<HashMap<String, Option<PathBuf>>> }

fn u32_em(b: &[u8], o: &mut usize) -> Option<usize> { let v = u32::from_le_bytes(b.get(*o..*o + 4)?.try_into().ok()?); *o += 4; Some(v as usize) }
fn texto_em(b: &[u8], o: &mut usize) -> Option<String> { let n = u32_em(b, o)?; let t = b.get(*o..o.checked_add(n)?)?; *o += n; Some(String::from_utf8_lossy(t).into_owned()) }
fn indice(b: &[u8]) -> Option<HashMap<String, (usize, usize)>> {
    let mut o = 0;
    if !texto_em(b, &mut o)?.starts_with("PKGV") { return None }
    let n = u32_em(b, &mut o)?;
    let mut v = HashMap::new();
    for _ in 0..n { let k = texto_em(b, &mut o)?; let (a, t) = (u32_em(b, &mut o)?, u32_em(b, &mut o)?); v.insert(k.to_lowercase(), (a, t)); }
    for x in v.values_mut() { x.0 = x.0.checked_add(o)?; if x.0.checked_add(x.1)? > b.len() { return None } }
    Some(v)
}
/// Um nome de arquivo vem do autor: nunca sai da pasta.
fn seguro(n: &str) -> bool { !n.is_empty() && !n.contains(':') && Path::new(n).components().all(|c| matches!(c, std::path::Component::Normal(_))) }

impl Fonte {
    /// `comuns` é a pasta `assets` do Wallpaper Engine.
    pub fn abrir(pasta: &Path, comuns: &Path) -> Result<Self, String> {
        let corpo = ["scene.pkg", "gifscene.pkg"].iter().find_map(|n| fs::read(pasta.join(n)).ok()).unwrap_or_default();
        let dentro = if corpo.is_empty() { HashMap::new() } else { indice(&corpo).ok_or("O pacote da cena está estragado.")? };
        let efeitos = fs::read_dir(comuns.join("effects")).into_iter().flatten().flatten().map(|x| x.path()).collect();
        Ok(Self { dentro, corpo, pasta: pasta.into(), comuns: comuns.into(), efeitos, achados: Default::default() })
    }
    pub fn ler(&self, nome: &str) -> Option<Vec<u8>> {
        let n = nome.replace('\\', "/").to_lowercase();
        if let Some((a, t)) = self.dentro.get(&n) { return Some(self.corpo[*a..a + t].to_vec()) }
        if !seguro(&n) { return None }
        let onde = self.achados.lock().unwrap().entry(n.clone()).or_insert_with(|| {
            [&self.pasta, &self.comuns].into_iter().chain(&self.efeitos).map(|d| d.join(&n)).find(|p| p.is_file())
        }).clone()?;
        fs::read(onde).ok()
    }
    pub fn texto(&self, nome: &str) -> Option<String> { self.ler(nome).map(|b| String::from_utf8_lossy(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).into_owned()) }
    pub fn json(&self, nome: &str) -> Option<Value> { let t = self.texto(nome)?; serde_json::from_str(&t).or_else(|_| serde_json::from_str(&limpar(&t))).ok() }
    pub fn nomes(&self) -> impl Iterator<Item = &String> { self.dentro.keys() }
}
/// Uns arquivos têm comentário e vírgula sobrando.
fn limpar(t: &str) -> String {
    let (mut r, mut c, mut aspas) = (String::with_capacity(t.len()), t.chars().peekable(), false);
    while let Some(x) = c.next() {
        if aspas { r.push(x); if x == '\\' { if let Some(y) = c.next() { r.push(y) } } else if x == '"' { aspas = false } continue }
        match x {
            '"' => { aspas = true; r.push(x) }
            '/' if c.peek() == Some(&'/') => while c.peek().is_some_and(|y| *y != '\n') { c.next(); },
            ']' | '}' => { let n = r.trim_end().len(); if r[..n].ends_with(',') { r.truncate(n - 1) } r.push(x) }
            _ => r.push(x),
        }
    }
    r
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn json_com_sobras() { assert_eq!(serde_json::from_str::<Value>(&limpar("{ // oi\n \"a\": [1, 2, ], \"b\": \"//x,]\", }")).unwrap()["b"], "//x,]"); }
    #[test] fn pacote_estragado_nao_derruba() {
        let mut b = vec![8, 0, 0, 0]; b.extend(b"PKGV0001"); b.extend([1, 0, 0, 0, 1, 0, 0, 0, b'A', 0, 0, 0, 0, 2, 0, 0, 0, 7, 8]);
        assert_eq!(indice(&b).unwrap()["a"], (b.len() - 2, 2));
        for n in 0..b.len() { assert!(indice(&b[..n]).is_none()) }
        assert!(!seguro("../x") && !seguro("c:/x") && seguro("materials/a b.tex"));
    }
}
