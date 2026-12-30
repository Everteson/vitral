//! O histórico no disco. Tudo é cifrado pelo Windows com a chave da pessoa (DPAPI): outro usuário do PC, ou quem copiar a pasta, não lê nada.
use std::{collections::HashMap, fs, path::PathBuf};
use serde::{Deserialize, Serialize};
use windows::{core::*, Win32::{Foundation::{LocalFree, HLOCAL}, Security::Cryptography::*}};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tipo { Texto, Imagem, Arquivos }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u64, pub quando: i64, pub tipo: Tipo, pub fixo: bool,
    /// O começo do texto, ou os caminhos, um por linha. É nele que a busca procura.
    pub texto: String,
    /// Quantas letras tem ao todo, ou quantos arquivos.
    pub quantos: usize,
    pub largura: usize, pub altura: usize,
    /// O app de onde veio.
    pub app: String, pub nome_app: String,
    #[serde(default)] pub soma: u64, #[serde(default)] pub bytes: u64,
}
/// O que vai de volta para a área de transferência: o nome do formato e os bytes dele.
pub type Partes = Vec<(String, Vec<u8>)>;
pub const LETRAS: usize = 20_000;
/// Passou disso, os mais antigos sem fixar vão embora.
const MAXIMO: usize = 500;
const ESPACO: u64 = 400 << 20;

pub fn cifrar(b: &[u8]) -> Result<Vec<u8>> { unsafe { passar(b, |de, para| CryptProtectData(de, w!("Vitral"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, para)) } }
pub fn decifrar(b: &[u8]) -> Result<Vec<u8>> { unsafe { passar(b, |de, para| CryptUnprotectData(de, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, para)) } }
unsafe fn passar(b: &[u8], f: impl FnOnce(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> Result<()>) -> Result<Vec<u8>> {
    let (de, mut para) = (CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ }, CRYPT_INTEGER_BLOB::default());
    f(&de, &mut para)?;
    let v = std::slice::from_raw_parts(para.pbData, para.cbData as usize).to_vec();
    LocalFree(Some(HLOCAL(para.pbData as _)));
    Ok(v)
}

#[derive(Default)]
pub struct Guarda { pasta: PathBuf, pub lista: Vec<Item> }
impl Guarda {
    pub fn abrir(pasta: PathBuf) -> Self {
        let mut g = Self { lista: vec![], pasta };
        // Lista que não abre: guarda a pasta inteira ao lado e começa outra, porque sem a lista a faxina abaixo apagaria tudo.
        if let Ok(b) = fs::read(g.pasta.join("lista")) { match decifrar(&b).ok().and_then(|b| serde_json::from_slice(&b).ok()) { Some(v) => g.lista = v, None => { let fora = g.pasta.with_extension("estragada"); let _ = fs::remove_dir_all(&fora); let _ = fs::rename(&g.pasta, fora); } } }
        // Arquivo sem dono é de uma vez em que o PC desligou no meio.
        let donos: HashMap<u64, ()> = g.lista.iter().map(|i| (i.id, ())).collect();
        for f in fs::read_dir(&g.pasta).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().into_owned(); if n.trim_end_matches(".m").parse::<u64>().is_ok_and(|id| !donos.contains_key(&id)) { let _ = fs::remove_file(f.path()); } }
        g
    }
    fn salvar(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.pasta)?;
        let b = cifrar(&serde_json::to_vec(&self.lista)?).map_err(std::io::Error::other)?;
        let novo = self.pasta.join("lista.novo");
        fs::write(&novo, b)?;
        fs::rename(novo, self.pasta.join("lista"))
    }
    fn arquivo(&self, id: u64) -> PathBuf { self.pasta.join(id.to_string()) }
    fn miniatura(&self, id: u64) -> PathBuf { self.pasta.join(format!("{id}.m")) }
    /// Copiar de novo a mesma coisa só traz ela para cima.
    pub fn por(&mut self, mut i: Item, partes: &Partes, menor: Option<Vec<u8>>) -> std::io::Result<()> {
        if let Some(n) = self.lista.iter().position(|x| x.soma == i.soma && x.tipo == i.tipo) { let mut v = self.lista.remove(n); v.quando = i.quando; self.lista.insert(0, v); return self.salvar() }
        i.id = self.lista.iter().map(|x| x.id).max().unwrap_or(0).max(i.quando as u64) + 1;
        fs::create_dir_all(&self.pasta)?;
        let b = cifrar(&juntar(partes)).map_err(std::io::Error::other)?;
        i.bytes = b.len() as u64;
        fs::write(self.arquivo(i.id), b)?;
        if let Some(m) = menor { fs::write(self.miniatura(i.id), cifrar(&m).map_err(std::io::Error::other)?)? }
        self.lista.insert(0, i);
        self.enxugar(0, 0);
        self.salvar()
    }
    /// Tira o que passou do limite ou do prazo. O que está fixado fica sempre. `dias` 0 é sem prazo.
    pub fn enxugar(&mut self, dias: u32, agora: i64) -> bool {
        let (mut n, mut soma, mut foram) = (0, 0, vec![]);
        self.lista.retain(|i| {
            if i.fixo { return true }
            n += 1; soma += i.bytes;
            let fica = n <= MAXIMO && (soma <= ESPACO || n == 1) && (dias == 0 || agora - i.quando < dias as i64 * 86_400_000);
            if !fica { foram.push(i.id) }
            fica
        });
        for id in &foram { self.jogar(*id) }
        !foram.is_empty()
    }
    pub fn prazo(&mut self, dias: u32, agora: i64) -> bool { let m = self.enxugar(dias, agora); if m { let _ = self.salvar(); } m }
    fn jogar(&self, id: u64) { let _ = fs::remove_file(self.arquivo(id)); let _ = fs::remove_file(self.miniatura(id)); }
    pub fn partes(&self, id: u64) -> Option<Partes> { separar(&decifrar(&fs::read(self.arquivo(id)).ok()?).ok()?) }
    pub fn ver(&self, id: u64) -> Option<Vec<u8>> { decifrar(&fs::read(self.miniatura(id)).ok()?).ok() }
    pub fn subir(&mut self, id: u64, agora: i64) { if let Some(n) = self.lista.iter().position(|x| x.id == id) { let mut i = self.lista.remove(n); i.quando = agora; self.lista.insert(0, i); let _ = self.salvar(); } }
    pub fn fixar(&mut self, id: u64, sim: bool) { if let Some(i) = self.lista.iter_mut().find(|i| i.id == id) { i.fixo = sim; let _ = self.salvar(); } }
    pub fn apagar(&mut self, id: u64) { self.lista.retain(|i| i.id != id); self.jogar(id); let _ = self.salvar(); }
    /// Os fixados ficam: quem fixou quis guardar.
    pub fn limpar(&mut self) { let v: Vec<u64> = self.lista.iter().filter(|i| !i.fixo).map(|i| i.id).collect(); self.lista.retain(|i| i.fixo); for id in v { self.jogar(id) } let _ = self.salvar(); }
}
fn juntar(p: &Partes) -> Vec<u8> { let mut v = vec![]; for (n, b) in p { v.extend((n.len() as u32).to_le_bytes()); v.extend(n.as_bytes()); v.extend((b.len() as u32).to_le_bytes()); v.extend(b) } v }
fn separar(mut b: &[u8]) -> Option<Partes> {
    let mut v = vec![];
    fn pega<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> { let n = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize; let r = b.get(4..4usize.checked_add(n)?)?; *b = &b[4 + n..]; Some(r) }
    while !b.is_empty() { let n = String::from_utf8(pega(&mut b)?.to_vec()).ok()?; v.push((n, pega(&mut b)?.to_vec())) }
    Some(v)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn item(t: &str, quando: i64) -> Item { Item { id: 0, quando, tipo: Tipo::Texto, fixo: false, texto: t.into(), quantos: t.len(), largura: 0, altura: 0, app: String::new(), nome_app: String::new(), soma: t.bytes().fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)), bytes: 0 } }
    fn chao(n: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("vitral-copiados-{}-{n}", std::process::id())); let _ = fs::remove_dir_all(&p); p }
    fn textos(g: &Guarda) -> Vec<&str> { g.lista.iter().map(|i| i.texto.as_str()).collect() }
    #[test] fn guarda_cifrado_e_le_de_volta() {
        let p = chao("volta"); let mut g = Guarda::abrir(p.clone()); let partes = vec![("texto".to_string(), "segredo do João".as_bytes().to_vec()), ("HTML Format".to_string(), vec![1, 2, 3])];
        g.por(item("segredo do João", 1), &partes, Some(vec![9, 9])).unwrap(); g.por(item("dois", 2), &vec![], None).unwrap(); let id = g.lista[1].id;
        let g = Guarda::abrir(p.clone()); assert_eq!(textos(&g), ["dois", "segredo do João"]); assert_eq!(g.partes(id), Some(partes)); assert_eq!(g.ver(id), Some(vec![9, 9]));
        for f in fs::read_dir(&p).unwrap().flatten() { let b = fs::read(f.path()).unwrap(); assert!(!b.windows(7).any(|w| w == b"segredo"), "{:?}", f.path()) }
        fs::write(p.join("999"), b"solto").unwrap(); let _ = Guarda::abrir(p.clone()); assert!(!p.join("999").exists()); fs::write(p.join("lista"), b"estragada").unwrap(); assert!(Guarda::abrir(p.clone()).lista.is_empty()); let fora = p.with_extension("estragada"); assert!(!p.exists() && fora.join(id.to_string()).exists(), "o que estava guardado continua lá"); fs::remove_dir_all(fora).unwrap();
    }
    #[test] fn repetido_sobe_e_o_fixo_fica() {
        let p = chao("sobe"); let mut g = Guarda::abrir(p.clone()); for (n, t) in ["a", "b", "c", "a"].iter().enumerate() { g.por(item(t, n as i64), &vec![], None).unwrap() } assert_eq!(textos(&g), ["a", "c", "b"]);
        let b = g.lista[2].id; g.fixar(b, true); g.subir(g.lista[1].id, 10); assert_eq!(textos(&g), ["c", "a", "b"]); assert!(g.prazo(1, 86_400_000 + 5)); assert_eq!(textos(&g), ["c", "b"], "o fixo não vence"); g.limpar(); assert_eq!(textos(&g), ["b"]); g.apagar(b); assert!(g.lista.is_empty()); assert_eq!(fs::read_dir(&p).unwrap().count(), 1); fs::remove_dir_all(p).unwrap();
    }
    #[test] fn nao_cresce_para_sempre() { let p = chao("limite"); let mut g = Guarda { pasta: p, lista: (0..MAXIMO as i64 + 30).map(|n| Item { id: n as u64 + 1, fixo: n > MAXIMO as i64 + 10, ..item(&n.to_string(), 0) }).collect() }; g.enxugar(0, 0); assert_eq!(g.lista.len(), MAXIMO + 19); for i in &mut g.lista { i.bytes = 100 << 20 } g.enxugar(0, 0); assert_eq!(g.lista.iter().filter(|i| !i.fixo).count(), 4); }
    #[test] fn arquivo_cortado_nao_derruba() { let b = juntar(&vec![("a".into(), vec![1; 9])]); assert!(separar(&b).is_some()); for n in 1..b.len() { assert!(separar(&b[..n]).is_none(), "{n}") } }
}
