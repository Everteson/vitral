//! A lista de tudo que tem num disco. A parte grande fica num arquivo que o Windows traz para a memória só quando precisa; o que mudou depois fica num pedaço pequeno, por cima.
use std::{collections::HashMap, fs, io::{self, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::{Path, PathBuf}};
use windows::Win32::{Foundation::{CloseHandle, HANDLE}, System::Memory::{CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READONLY}};

pub const PASTA: u8 = 1;
pub const OCULTO: u8 = 2;
/// Tem letra fora do inglês, e a comparação rápida não serve.
pub const ACENTO: u8 = 4;
/// Aponta para outro lugar: não se entra nele, para não contar duas vezes.
pub const APONTA: u8 = 8;
pub const RAIZ: u32 = 0;
const NINGUEM: u32 = u32::MAX;

/// Doze bytes por arquivo, e mais o nome.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct No { nome: u32, dona: u32, tam: u16, marcas: u8, _sobra: u8 }
/// Os filhos de uma pasta ficam sempre juntos, um atrás do outro.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Filhos { dona: u32, inicio: u32, quantos: u32 }
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Cabeca { marca: [u8; 8], pub diario: u64, pub usn: i64, letras: u64, nos: u32, pastas: u32, pub serie: u32, _sobra: u32 }
impl Cabeca { pub fn nova(diario: u64, usn: i64, serie: u32) -> Self { Self { diario, usn, serie, ..Default::default() } } }
const MARCA: [u8; 8] = *b"VITRAL01";

// ---------- montar ----------
/// Enquanto a primeira leitura anda.
#[derive(Default)]
pub struct Montagem { nos: Vec<No>, filhos: Vec<Filhos>, letras: Vec<u8> }
impl Montagem {
    pub fn nova(raiz: &str) -> Self { let mut m = Self::default(); m.por(raiz, NINGUEM, PASTA); m }
    fn por(&mut self, nome: &str, dona: u32, marcas: u8) -> u32 {
        let i = self.nos.len() as u32;
        self.nos.push(No { nome: self.letras.len() as u32, dona, tam: nome.len() as u16, marcas: marcas | if nome.is_ascii() { 0 } else { ACENTO }, _sobra: 0 });
        self.letras.extend(nome.as_bytes());
        i
    }
    /// Os filhos de uma pasta, de uma vez. Devolve o número do primeiro.
    pub fn encher<'a>(&mut self, dona: u32, v: impl Iterator<Item = (&'a str, u8)>) -> u32 {
        let inicio = self.nos.len() as u32;
        for (n, m) in v { self.por(n, dona, m); }
        let quantos = self.nos.len() as u32 - inicio;
        if quantos > 0 { self.filhos.push(Filhos { dona, inicio, quantos }) }
        inicio
    }
    pub fn quantos(&self) -> usize { self.nos.len() }
    /// Cabe? O número do nome tem 32 bits.
    pub fn cheia(&self) -> bool { self.letras.len() > u32::MAX as usize - (1 << 20) || self.nos.len() > u32::MAX as usize - (1 << 20) }
    pub fn gravar(mut self, arquivo: &Path, mut c: Cabeca) -> io::Result<()> {
        self.filhos.sort_unstable_by_key(|f| f.dona);
        c = Cabeca { marca: MARCA, letras: self.letras.len() as u64, nos: self.nos.len() as u32, pastas: self.filhos.len() as u32, ..c };
        let mut f = io::BufWriter::with_capacity(1 << 20, fs::File::create(arquivo)?);
        f.write_all(bytes(std::slice::from_ref(&c)))?; f.write_all(bytes(&self.nos))?; f.write_all(bytes(&self.filhos))?; f.write_all(&self.letras)?;
        f.into_inner().map_err(|e| e.into_error())?.sync_all()
    }
}
fn bytes<T: Copy>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as _, size_of_val(v)) } }

// ---------- o arquivo ----------
struct Mapa { p: *const u8, tam: usize, mapa: isize, pub arquivo: PathBuf }
unsafe impl Send for Mapa {}
unsafe impl Sync for Mapa {}
impl Mapa {
    fn abrir(arquivo: &Path) -> io::Result<Self> {
        // Deixa apagar enquanto está aberto: a lista nova nasce noutro arquivo, e a velha sai depois.
        let f = fs::OpenOptions::new().read(true).share_mode(7).open(arquivo)?;
        let tam = f.metadata()?.len() as usize;
        if tam < size_of::<Cabeca>() { return Err(io::ErrorKind::InvalidData.into()) }
        unsafe {
            let m = CreateFileMappingW(HANDLE(f.as_raw_handle()), None, PAGE_READONLY, 0, 0, None)?;
            let p = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0);
            if p.Value.is_null() { let e = io::Error::last_os_error(); let _ = CloseHandle(m); return Err(e) }
            Ok(Self { p: p.Value as _, tam, mapa: m.0 as isize, arquivo: arquivo.into() })
        }
    }
    fn pedaco<T: Copy>(&self, inicio: usize, n: usize) -> &[T] { assert!(inicio + n * size_of::<T>() <= self.tam && inicio % align_of::<T>() == 0); unsafe { std::slice::from_raw_parts(self.p.add(inicio) as _, n) } }
}
impl Drop for Mapa { fn drop(&mut self) { unsafe { let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.p as _ }); let _ = CloseHandle(HANDLE(self.mapa as _)); } } }

// ---------- a árvore ----------
pub struct Arvore {
    mapa: Mapa, pub cabeca: Cabeca,
    /// O que nasceu depois do arquivo. Os números continuam de onde os dele param.
    novos: Vec<No>, letras: Vec<u8>, filhos: HashMap<u32, Vec<u32>>,
    /// Um bit para cada um que saiu.
    mortos: Vec<u64>, quantos_mortos: usize,
}
impl Arvore {
    pub fn abrir(arquivo: &Path) -> io::Result<Self> {
        let mapa = Mapa::abrir(arquivo)?;
        let cabeca = mapa.pedaco::<Cabeca>(0, 1)[0];
        let a = Self { mapa, cabeca, novos: vec![], letras: vec![], filhos: HashMap::new(), mortos: vec![], quantos_mortos: 0 };
        // Arquivo cortado ou mexido por fora não pode derrubar o app no meio de uma busca.
        let (n, p, l) = (cabeca.nos as usize, cabeca.pastas as usize, cabeca.letras as usize);
        let certo = cabeca.marca == MARCA && n > 0 && size_of::<Cabeca>().checked_add(n * 12 + p * 12).and_then(|t| t.checked_add(l)) == Some(a.mapa.tam)
            && a.nos().iter().enumerate().all(|(i, x)| x.nome as usize + x.tam as usize <= l && (i == 0 || (x.dona as usize) < n))
            && a.pastas().iter().all(|f| f.inicio as usize + f.quantos as usize <= n) && a.pastas().is_sorted_by_key(|f| f.dona);
        if certo { Ok(a) } else { Err(io::ErrorKind::InvalidData.into()) }
    }
    pub fn arquivo(&self) -> &Path { &self.mapa.arquivo }
    fn nos(&self) -> &[No] { self.mapa.pedaco(size_of::<Cabeca>(), self.cabeca.nos as usize) }
    fn pastas(&self) -> &[Filhos] { self.mapa.pedaco(size_of::<Cabeca>() + self.cabeca.nos as usize * 12, self.cabeca.pastas as usize) }
    fn letras_do_arquivo(&self) -> &[u8] { self.mapa.pedaco(size_of::<Cabeca>() + (self.cabeca.nos as usize + self.cabeca.pastas as usize) * 12, self.cabeca.letras as usize) }
    /// Quantos números existem, contando os que saíram.
    pub fn total(&self) -> u32 { self.cabeca.nos + self.novos.len() as u32 }
    pub fn vivos(&self) -> usize { self.total() as usize - self.quantos_mortos }
    /// Quanto já se afastou do arquivo.
    pub fn mudou(&self) -> usize { self.novos.len() + self.quantos_mortos }
    pub fn no(&self, i: u32) -> &No { if i < self.cabeca.nos { &self.nos()[i as usize] } else { &self.novos[(i - self.cabeca.nos) as usize] } }
    pub fn nome(&self, i: u32) -> &[u8] { let n = self.no(i); let l = if i < self.cabeca.nos { self.letras_do_arquivo() } else { &self.letras }; &l[n.nome as usize..][..n.tam as usize] }
    pub fn marcas(&self, i: u32) -> u8 { self.no(i).marcas }
    pub fn dona(&self, i: u32) -> Option<u32> { Some(self.no(i).dona).filter(|d| *d != NINGUEM) }
    pub fn vivo(&self, i: u32) -> bool { self.mortos.get(i as usize / 64).is_none_or(|b| b >> (i % 64) & 1 == 0) }
    /// Para quem passa por muitos seguidos: os do arquivo, num pedaço só, sem perguntar um por um.
    pub fn faixa(&self, de: u32, ate: u32, mut cada: impl FnMut(u32, &[u8], u8)) {
        let (nos, letras) = (self.nos(), self.letras_do_arquivo());
        for i in de..ate.min(self.cabeca.nos) { let n = &nos[i as usize]; cada(i, &letras[n.nome as usize..][..n.tam as usize], n.marcas) }
        for i in de.max(self.cabeca.nos)..ate { cada(i, self.nome(i), self.marcas(i)) }
    }
    pub fn dentro(&self, dona: u32) -> Vec<u32> {
        let v = self.pastas();
        let mut r: Vec<u32> = v.binary_search_by_key(&dona, |f| f.dona).ok().map(|n| (v[n].inicio..v[n].inicio + v[n].quantos).collect()).unwrap_or_default();
        if let Some(f) = self.filhos.get(&dona) { r.extend(f) }
        r.retain(|i| self.vivo(*i));
        r
    }
    /// O caminho inteiro, desde a letra do disco.
    pub fn caminho(&self, i: u32) -> String {
        let mut v = vec![]; let mut a = Some(i);
        while let Some(x) = a { v.push(String::from_utf8_lossy(self.nome(x))); a = self.dona(x); if v.len() > 400 { break } }
        v.reverse(); v.join("\\")
    }
    /// O número de uma pasta, pelo caminho a partir da raiz: "Users\\fulano".
    pub fn achar(&self, dentro_da_raiz: &str) -> Option<u32> {
        let mut aqui = RAIZ;
        for p in dentro_da_raiz.split('\\').filter(|p| !p.is_empty()) { aqui = self.dentro(aqui).into_iter().find(|i| igual(self.nome(*i), p.as_bytes()))?; }
        Some(aqui)
    }
    fn matar(&mut self, i: u32) {
        let mut fila = vec![i];
        while let Some(i) = fila.pop() {
            fila.extend(self.dentro(i));
            let n = i as usize / 64;
            if self.mortos.len() <= n { self.mortos.resize(n + 1, 0) }
            if self.mortos[n] >> (i % 64) & 1 == 0 { self.mortos[n] |= 1 << (i % 64); self.quantos_mortos += 1 }
        }
    }
    /// A pasta foi lida de novo. Entra o que é novo, sai o que sumiu, e o resto fica. Devolve os nomes das pastas que nasceram, para serem lidas também.
    pub fn conferir(&mut self, dona: u32, lido: &[(String, u8)]) -> Vec<String> {
        let mut antes: HashMap<Vec<u8>, u32> = self.dentro(dona).into_iter().map(|i| (self.nome(i).to_vec(), i)).collect();
        let mut pastas = vec![];
        for (nome, marcas) in lido {
            if let Some(i) = antes.remove(nome.as_bytes()) { if (self.marcas(i) ^ marcas) & (PASTA | APONTA) == 0 { continue } self.matar(i) }
            let i = self.total();
            self.novos.push(No { nome: self.letras.len() as u32, dona, tam: nome.len() as u16, marcas: marcas | if nome.is_ascii() { 0 } else { ACENTO }, _sobra: 0 });
            self.letras.extend(nome.as_bytes());
            self.filhos.entry(dona).or_default().push(i);
            if marcas & PASTA != 0 && marcas & APONTA == 0 { pastas.push(nome.clone()) }
        }
        for i in antes.into_values() { self.matar(i) }
        pastas
    }
    /// Junta tudo de novo numa lista só, sem os que saíram.
    pub fn refazer(&self) -> Montagem {
        let mut m = Montagem::nova(&String::from_utf8_lossy(self.nome(RAIZ)));
        let mut fila = std::collections::VecDeque::from([(RAIZ, RAIZ)]);
        while let Some((velho, novo)) = fila.pop_front() {
            let d = self.dentro(velho);
            let nomes: Vec<_> = d.iter().map(|i| (String::from_utf8_lossy(self.nome(*i)), self.marcas(*i))).collect();
            let inicio = m.encher(novo, nomes.iter().map(|(n, k)| (n.as_ref(), *k)));
            fila.extend(d.iter().enumerate().filter(|(_, i)| self.marcas(**i) & PASTA != 0).map(|(n, i)| (*i, inicio + n as u32)));
        }
        m
    }
}
/// O Windows não liga para maiúscula no caminho.
fn igual(a: &[u8], b: &[u8]) -> bool { a.eq_ignore_ascii_case(b) || !a.is_ascii() && String::from_utf8_lossy(a).to_lowercase() == String::from_utf8_lossy(b).to_lowercase() }

#[cfg(test)]
pub mod testes {
    use super::*;
    pub fn montar(nome: &str) -> Arvore {
        let mut m = Montagem::nova("C:"); let i = m.encher(RAIZ, [("Projetos", PASTA), ("Ação.txt", 0), ("vazia", PASTA)].into_iter()); let j = m.encher(i, [("vitral", PASTA), ("notas.md", 0)].into_iter()); m.encher(j, [("mod.rs", 0), ("Segredo", PASTA | OCULTO)].into_iter()); m.encher(j + 1, [].into_iter());
        let p = std::env::temp_dir().join(format!("vitral-indice-{}-{nome}.idx", std::process::id())); m.gravar(&p, Cabeca { diario: 7, usn: 9, ..Default::default() }).unwrap(); Arvore::abrir(&p).unwrap()
    }
    pub fn sumir(a: Arvore) { let p = a.arquivo().to_path_buf(); drop(a); fs::remove_file(p).unwrap() }
    fn todos(a: &Arvore) -> Vec<String> { let mut v: Vec<String> = (0..a.total()).filter(|i| a.vivo(*i)).map(|i| a.caminho(i)).collect(); v.sort(); v }
    #[test] fn grava_e_le_de_volta() {
        let a = montar("volta"); assert_eq!((a.cabeca.diario, a.cabeca.usn, a.vivos()), (7, 9, 8)); assert_eq!(todos(&a), ["C:", "C:\\Ação.txt", "C:\\Projetos", "C:\\Projetos\\notas.md", "C:\\Projetos\\vitral", "C:\\Projetos\\vitral\\Segredo", "C:\\Projetos\\vitral\\mod.rs", "C:\\vazia"]);
        assert_eq!(a.achar("projetos\\VITRAL").map(|i| a.caminho(i)).as_deref(), Some("C:\\Projetos\\vitral")); assert_eq!((a.achar(""), a.achar("nada"), a.achar("AÇÃO.TXT").is_some()), (Some(RAIZ), None, true)); assert_eq!(a.marcas(a.achar("Ação.txt").unwrap()), ACENTO); sumir(a);
    }
    #[test] fn mudancas_por_cima_e_refazer() {
        let mut a = montar("muda"); let p = a.achar("Projetos").unwrap(); assert_eq!(a.conferir(p, &[("vitral".into(), PASTA), ("notas.md".into(), 0)]), Vec::<String>::new()); assert_eq!(a.mudou(), 0);
        // Sai uma pasta com tudo dentro, entram um arquivo e uma pasta com o nome de um arquivo de antes.
        assert_eq!(a.conferir(p, &[("notas.md".into(), PASTA), ("novo.txt".into(), 0)]), ["notas.md"]); let n = a.achar("Projetos\\notas.md").unwrap(); a.conferir(n, &[("dentro.txt".into(), 0)]);
        let v = ["C:", "C:\\Ação.txt", "C:\\Projetos", "C:\\Projetos\\notas.md", "C:\\Projetos\\notas.md\\dentro.txt", "C:\\Projetos\\novo.txt", "C:\\vazia"]; assert_eq!(todos(&a), v); assert!(a.achar("Projetos\\vitral").is_none()); assert_eq!(a.vivos(), 7);
        let arq = a.arquivo().with_extension("2"); a.refazer().gravar(&arq, a.cabeca).unwrap(); let b = Arvore::abrir(&arq).unwrap(); assert_eq!(todos(&b), v); assert_eq!((b.mudou(), b.vivos()), (0, 7)); assert_eq!(b.achar("projetos\\notas.md\\dentro.txt").map(|i| b.caminho(i)).as_deref(), Some("C:\\Projetos\\notas.md\\dentro.txt")); sumir(b); sumir(a);
    }
    #[test] fn arquivo_estragado_e_recusado() { let a = montar("ruim"); let p = a.arquivo().to_path_buf(); drop(a); let b = fs::read(&p).unwrap(); for corte in [0, 10, 40, b.len() - 1] { fs::write(&p, &b[..corte]).unwrap(); assert!(Arvore::abrir(&p).is_err(), "{corte}") } let mut c = b.clone(); c[size_of::<Cabeca>()] = 255; c[size_of::<Cabeca>() + 1] = 255; fs::write(&p, &c).unwrap(); assert!(Arvore::abrir(&p).is_err()); fs::remove_file(p).unwrap(); }
}
