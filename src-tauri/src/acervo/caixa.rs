//! ZIP, RAR e 7z: abrem como pasta, extraem e são criados. Quem lê é o `rarchive`; RAR só se lê, porque criar é exclusivo do WinRAR.
//! - Nome de dentro do arquivo nunca sai da pasta escolhida: "..", "C:" e afins ficam de fora.
//! - Extrair escreve numa pasta escondida ao lado, e só entra no lugar quando terminou. Falhou, cancelou ou a senha estava errada, nada aparece.
//! - Se o compactado veio da internet, o que sai dele leva a mesma marca, e o Windows avisa antes de abrir programa.
use std::{collections::HashMap, fs::File, io::{self, Read, Write}, os::windows::io::AsRawHandle, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::*}, mpsc, Arc, Mutex}, thread, time::UNIX_EPOCH};
use rarchive::{Archive, Entry, Sink};
use windows::Win32::{Foundation::*, Globalization::*, Storage::FileSystem::*};
use super::{obra::{self, Controle, Falha}, pasta};
use crate::Resposta;

// Só o Windows sabe a hora do jeito do DOS, que é a do ZIP.
windows_core::link!("kernel32.dll" "system" fn DosDateTimeToFileTime(dia: u16, hora: u16, f: *mut FILETIME) -> windows_core::BOOL);
windows_core::link!("kernel32.dll" "system" fn FileTimeToDosDateTime(f: *const FILETIME, dia: *mut u16, hora: *mut u16) -> windows_core::BOOL);

/// A tela reconhece estes dois e pergunta a senha.
pub const SENHA: &str = "SENHA";
pub const SENHA_ERRADA: &str = "SENHA_ERRADA";
const FINAIS: [&str; 6] = ["zip", "rar", "7z", "cbz", "cbr", "cb7"];
pub fn e_caixa(p: &Path) -> bool { let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(); let n = n.strip_suffix(".001").unwrap_or(&n); FINAIS.iter().any(|f| n.strip_suffix(f).is_some_and(|r| r.len() > 1 && r.ends_with('.'))) }
/// "C:\x\fotos.zip\praia\1.jpg" vira o arquivo e o caminho lá dentro.
pub fn separar(caminho: &str) -> Option<(PathBuf, String)> {
    let p = Path::new(caminho);
    let a = p.ancestors().find(|a| e_caixa(a) && obra::atributos(a).is_some_and(|t| t & FILE_ATTRIBUTE_DIRECTORY.0 == 0))?;
    Some((a.into(), p.strip_prefix(a).ok()?.to_string_lossy().into_owned()))
}

pub struct Caixa { a: Archive, /** O nome já seguro, com "\". Nada para quem não pode sair daqui. */ nomes: Vec<Option<String>>, data: u64, tam: u64, com_senha: bool }
static ABERTAS: Mutex<Vec<(PathBuf, Arc<Caixa>)>> = Mutex::new(vec![]);
static SENHAS: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
/// Vale até o Vitral fechar, e só na memória.
pub fn lembrar_senha(arquivo: &Path, senha: String) { SENHAS.lock().unwrap().get_or_insert_default().insert(arquivo.into(), senha); ABERTAS.lock().unwrap().retain(|(p, _)| p != arquivo); }
fn erro(e: rarchive::Error) -> String {
    use rarchive::Error::*;
    match e { Io(e) => obra::Falha::do_windows(Path::new(""), &e.into()).motivo, NotArchive => "Isso não é um compactado que eu saiba ler.".into(), NeedPassword => SENHA.into(), BadPassword => SENHA_ERRADA.into(), OldFormat | Unsupported(_) => "Esse compactado usa um recurso que ainda não sei ler.".into(), Corrupt(_) => "O compactado está danificado.".into(), BadChecksum(n) => format!("\"{n}\" está danificado dentro do compactado."), }
}
pub fn abrir(arquivo: &Path) -> Resposta<Arc<Caixa>> {
    let i = obra::olhar(arquivo).map_err(|e| pasta::motivo(&e))?;
    let mut v = ABERTAS.lock().unwrap();
    if let Some(n) = v.iter().position(|(p, c)| p == arquivo && (c.data, c.tam) == (i.data, i.tam)) { let x = v.remove(n); let c = x.1.clone(); v.push(x); return Ok(c) }
    let senha = SENHAS.lock().unwrap().get_or_insert_default().get(arquivo).cloned();
    let a = Archive::open_with_password(arquivo, senha.as_deref()).map_err(erro)?;
    let nomes = a.entries().iter().map(|e| limpo(&nome_de(e))).collect();
    let c = Arc::new(Caixa { a, nomes, data: i.data, tam: i.tam, com_senha: senha.is_some() });
    v.retain(|(p, _)| p != arquivo);
    v.push((arquivo.into(), c.clone()));
    // Lista grande ocupa memória: só as últimas ficam prontas.
    if v.len() > 3 { v.remove(0); }
    Ok(c)
}
/// ZIP antigo guarda o nome nas letras do PC de quem criou, sem dizer quais. No Brasil quase sempre são as mesmas deste PC.
fn nome_de(e: &Entry) -> String {
    let r = &e.raw_name;
    if r.is_ascii() || r.is_empty() || e.name.as_bytes() == r.as_slice() { return e.name.clone() }
    if let Ok(t) = std::str::from_utf8(r) { return t.into() }
    if e.dos_time.is_none() { return e.name.clone() }
    das_letras(r, CP_OEMCP)
}
fn das_letras(r: &[u8], quais: u32) -> String {
    let mut v = vec![0u16; r.len()];
    let n = unsafe { MultiByteToWideChar(quais, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), r, Some(&mut v)) };
    String::from_utf16_lossy(&v[..n as usize])
}
fn limpo(nome: &str) -> Option<String> {
    let mut v = vec![];
    for p in nome.split(['/', '\\']) {
        if p.is_empty() || p == "." { continue }
        if p == ".." || v.is_empty() && p.len() == 2 && p.ends_with(':') { return None }
        let mut p: String = p.chars().map(|c| if "<>:\"|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
        let certo = p.trim_end_matches(['.', ' ']).len();
        p.replace_range(certo.., &"_".repeat(p.len() - certo));
        if super::mexer::nome_serve(&p).is_err() { p.insert(0, '_') }
        v.push(p);
    }
    (!v.is_empty()).then(|| v.join("\\"))
}
fn data_de(e: &Entry) -> u64 {
    let junta = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    if let Some(t) = e.mtime.and_then(|t| t.duration_since(UNIX_EPOCH).ok()) { return 116_444_736_000_000_000 + t.as_nanos() as u64 / 100 }
    let (mut l, mut u) = (FILETIME::default(), FILETIME::default());
    unsafe { e.dos_time.and_then(|d| DosDateTimeToFileTime((d >> 16) as u16, d as u16, &mut l).ok().and_then(|_| LocalFileTimeToFileTime(&l, &mut u)).ok()).map_or(0, |_| junta(u)) }
}

/// O que aparece numa pasta de dentro. Pasta que o compactado não anotou, mas que tem coisa dentro, também conta.
pub fn listar(arquivo: &Path, dentro: &str) -> Resposta<Vec<pasta::Item>> {
    let c = abrir(arquivo)?;
    let (antes, mut v) = (if dentro.is_empty() { String::new() } else { format!("{}\\", dentro.to_lowercase()) }, HashMap::<String, pasta::Item>::new());
    let mut existe = dentro.is_empty();
    for (e, n) in c.a.entries().iter().zip(&c.nomes) {
        let Some(n) = n else { continue };
        if n.eq_ignore_ascii_case(dentro) { existe = true; continue }
        if !antes.is_empty() && !n.to_lowercase().starts_with(&antes) { continue }
        existe = true;
        let Some(resto) = n.get(antes.len()..) else { continue };
        let (nome, e_pasta) = match resto.split_once('\\') { Some((p, _)) => (p, true), None => (resto, e.is_dir) };
        let novo = pasta::Item { nome: nome.encode_utf16().collect(), tam: if e_pasta { 0 } else { e.size }, data: data_de(e), atr: if e_pasta { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 }, tag: 0 };
        // A pasta fica com a data mais nova do que tem nela.
        v.entry(nome.to_lowercase()).and_modify(|i| i.data = i.data.max(novo.data)).or_insert(novo);
    }
    if !existe { return Err("Essa pasta não existe no compactado.".into()) }
    Ok(v.into_values().collect())
}
/// Tudo que está abaixo de `dentro` e serve, com o caminho contado a partir dali.
pub fn achar(arquivo: &Path, dentro: &str, serve: &dyn Fn(&[u16]) -> bool) -> Resposta<Vec<pasta::Item>> {
    let c = abrir(arquivo)?;
    let (antes, mut v) = (if dentro.is_empty() { String::new() } else { format!("{}\\", dentro.to_lowercase()) }, HashMap::<String, pasta::Item>::new());
    for (e, n) in c.a.entries().iter().zip(&c.nomes) {
        let Some(n) = n.as_ref().filter(|n| n.to_lowercase().starts_with(&antes)).and_then(|n| n.get(antes.len()..)).filter(|n| !n.is_empty()) else { continue };
        // As pastas do caminho contam, mesmo que o compactado não tenha anotado elas.
        for fim in n.match_indices('\\').map(|(i, _)| i).chain([n.len()]) {
            let (p, e_pasta) = (&n[..fim], fim < n.len() || e.is_dir);
            if !serve(&p[p.rfind('\\').map_or(0, |i| i + 1)..].encode_utf16().collect::<Vec<_>>()) { continue }
            v.entry(p.to_lowercase()).or_insert_with(|| pasta::Item { nome: p.encode_utf16().collect(), tam: if e_pasta { 0 } else { e.size }, data: data_de(e), atr: if e_pasta { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 }, tag: 0 });
        }
    }
    Ok(v.into_values().collect())
}
/// Um resumo em texto, para a espiada.
pub fn resumo(arquivo: &Path) -> Resposta<String> {
    let c = abrir(arquivo)?;
    let e: Vec<_> = c.a.entries().iter().zip(&c.nomes).filter(|(e, _)| !e.is_dir).filter_map(|(e, n)| Some((n.as_ref()?, e.size))).collect();
    Ok(e.iter().take(400).map(|(n, t)| format!("{n}\t{t}")).chain([format!("\n{}\t{}", e.len(), e.iter().map(|x| x.1).sum::<u64>())]).collect::<Vec<_>>().join("\n"))
}

// ---------- extrair ----------
fn parou() -> io::Error { io::Error::other("cancelado") }
struct Grava<'a> { c: &'a Controle, para: &'a HashMap<&'a str, PathBuf>, marca: Option<&'a [u8]>, agora: Option<(File, PathBuf, u64)> }
impl Sink for Grava<'_> {
    fn begin(&mut self, e: &Entry) -> io::Result<bool> {
        if !self.c.segue() { return Err(parou()) }
        let Some(p) = self.para.get(e.name.as_str()).filter(|_| !e.is_dir && !e.is_link) else { return Ok(false) };
        obra::dizer(self.c, p);
        // Dois com o mesmo nome no compactado: o segundo ganha um número.
        let p = if obra::atributos(p).is_some() { obra::nome_livre(p, false, false) } else { p.clone() };
        self.agora = Some((File::options().write(true).create_new(true).open(obra::l(&p).to_os_string())?, p, 0));
        Ok(true)
    }
    fn data(&mut self, b: &[u8]) -> io::Result<()> {
        if !self.c.segue() { return Err(parou()) }
        let Some((f, _, n)) = &mut self.agora else { return Ok(()) };
        f.write_all(b)?;
        *n += b.len() as u64;
        self.c.bytes.fetch_add(b.len() as u64, Relaxed);
        Ok(())
    }
    fn end(&mut self, e: &Entry) -> io::Result<()> {
        let Some((f, p, _)) = self.agora.take() else { return Ok(()) };
        let d = data_de(e);
        if d > 0 { let t = FILETIME { dwLowDateTime: d as u32, dwHighDateTime: (d >> 32) as u32 }; let _ = unsafe { SetFileTime(HANDLE(f.as_raw_handle() as _), None, None, Some(&t)) }; }
        drop(f);
        if let Some(m) = self.marca { let mut n = obra::l(&p).to_os_string(); n.push(":Zone.Identifier"); let _ = std::fs::write(n, m); }
        self.c.feitos.fetch_add(1, Relaxed);
        Ok(())
    }
}
/// Diz logo se falta a senha, antes de começar uma tarefa.
pub fn conferir(arquivo: &Path) -> Resposta<()> { let x = abrir(arquivo)?; if x.a.needs_password() { if !x.com_senha { return Err(SENHA.into()) } x.a.verify_password().map_err(erro)? } Ok(()) }
/// Escreve estes itens nestes lugares. As pastas já têm que existir.
fn gravar(arquivo: &Path, x: &Caixa, para: &HashMap<&str, PathBuf>, c: &Controle) -> Resposta<()> {
    conferir(arquivo)?;
    let marca = { let mut n = obra::l(arquivo).to_os_string(); n.push(":Zone.Identifier"); std::fs::read(n).ok().filter(|m| m.len() < 4096) };
    let uns = thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    x.a.extract_parallel(uns, || Grava { c, para, marca: marca.as_deref(), agora: None }).map_err(|e| if c.cancelada.load(Relaxed) { "Cancelado.".into() } else { erro(e) })
}
static CONTA: AtomicUsize = AtomicUsize::new(1);
/// O que saiu, ainda na pasta escondida: (pasta escondida, falhas).
pub struct Fora { pub pasta: PathBuf, pub falhas: Vec<Falha> }
impl Drop for Fora { fn drop(&mut self) { obra::apagar(&[self.pasta.clone()], &Controle::default()); } }
/// `quais` são caminhos de dentro; vazio é tudo. Devolve a pasta escondida com o que saiu, já com o nome certo.
pub fn tirar(arquivo: &Path, quais: &[String], destino: &Path, c: &Controle, medir: impl FnOnce(u64, u64)) -> Resposta<Fora> {
    let x = abrir(arquivo)?;
    let baixo: Vec<String> = quais.iter().map(|q| q.to_lowercase()).collect();
    // De "fotos\praia" sai "praia": some o que vem antes do que foi escolhido.
    let relativo = |n: &str| -> Option<String> {
        if baixo.is_empty() { return Some(n.into()) }
        let m = n.to_lowercase();
        let q = baixo.iter().find(|q| m == **q || m.starts_with(&format!("{q}\\")))?;
        n.get(q.rfind('\\').map_or(0, |i| i + 1)..).map(Into::into)
    };
    let escondida = destino.join(format!(".~vitral-abre-{}-{}", std::process::id(), CONTA.fetch_add(1, Relaxed)));
    let (mut para, mut falhas, mut pastas, mut total) = (HashMap::new(), vec![], vec![escondida.clone()], 0u64);
    for (e, n) in x.a.entries().iter().zip(&x.nomes) {
        let Some(n) = n else { if baixo.is_empty() { falhas.push(Falha::nova(Path::new(&e.name), "O nome aponta para fora da pasta. Ficou de fora por segurança.")) } continue };
        let Some(r) = relativo(n) else { continue };
        let p = escondida.join(&r);
        if e.is_link { falhas.push(Falha::nova(Path::new(n), "É um atalho do sistema dentro do compactado, e não foi seguido.")); continue }
        if e.is_dir { pastas.push(p) } else { if let Some(d) = p.parent() { pastas.push(d.into()) } total += e.size; para.insert(e.name.as_str(), p); }
    }
    if para.is_empty() && pastas.len() < 2 { return Err("Não achei isso dentro do compactado.".into()) }
    let mut livre = 0u64;
    let _ = unsafe { GetDiskFreeSpaceExW(&windows::core::HSTRING::from(destino.as_os_str()), Some(&mut livre), None, None) };
    if total > livre { return Err(format!("Faltam {:.1} GB livres nesse disco. Nada foi feito.", ((total - livre) as f64 / (1u64 << 30) as f64).max(0.1))) }
    medir(para.len() as u64, total);
    pastas.sort(); pastas.dedup();
    for p in &pastas { std::fs::create_dir_all(PathBuf::from(obra::l(p).to_os_string())).map_err(|e| Falha::do_windows(p, &e.into()).motivo)? }
    let fora = Fora { pasta: escondida, falhas };
    let _ = unsafe { SetFileAttributesW(&obra::l(&fora.pasta), FILE_ATTRIBUTE_HIDDEN) };
    gravar(arquivo, &x, &para, c)?;
    Ok(fora)
}

// ---------- abrir direto de dentro ----------
fn emprestados() -> PathBuf { std::env::temp_dir().join("Vitral").join("abertos") }
/// Os da vez passada já não servem para ninguém. O que ainda estiver aberto em algum programa fica.
pub fn limpar_emprestados() { thread::spawn(|| { let p = emprestados(); if obra::atributos(&p).is_some() { obra::apagar(&[p], &Controle::default()); } }); }
/// Caminho de dentro de um compactado vira um arquivo de verdade, numa pasta temporária. Os outros passam direto.
/// Para abrir num programa ele fica só leitura, para ninguém editar achando que muda o de dentro.
pub fn trazer(caminhos: Vec<String>, para_abrir: bool) -> Resposta<Vec<String>> {
    let mut fora = Vec::with_capacity(caminhos.len());
    let mut por: Vec<(PathBuf, Vec<(usize, String)>)> = vec![];
    for (i, c) in caminhos.into_iter().enumerate() {
        match separar(&c).filter(|(_, d)| !d.is_empty()) { Some((a, d)) => match por.iter_mut().find(|(p, _)| *p == a) { Some((_, v)) => v.push((i, d)), None => por.push((a, vec![(i, d)])) }, None => {} }
        fora.push(c);
    }
    for (a, quais) in por {
        let x = abrir(&a)?;
        // Cada versão do compactado tem a sua pasta, e o que já saiu dela não sai de novo.
        let base = emprestados().join(format!("{:x}-{:x}-{}", x.data, x.tam, a.file_stem().unwrap_or_default().to_string_lossy()));
        std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let onde = |d: &str| base.join(format!("{:x}", d.to_lowercase().bytes().fold(5381u64, |h, b| h.wrapping_mul(33) ^ b as u64))).join(d.rsplit('\\').next().unwrap_or(d));
        let faltam: Vec<_> = quais.iter().filter(|(_, d)| obra::atributos(&onde(d)).is_none()).map(|(_, d)| d.clone()).collect();
        // Um grupo por pasta de dentro: assim um nunca está dentro do outro.
        let mut grupos: HashMap<&str, Vec<String>> = HashMap::new();
        for d in &faltam { grupos.entry(d.rfind('\\').map_or("", |i| &d[..i])).or_default().push(d.clone()) }
        for g in grupos.values() {
            let f = tirar(&a, g, &base, &Controle::default(), |_, _| ())?;
            for d in g {
                let (p, nome) = (onde(d), d.rsplit('\\').next().unwrap_or(d));
                std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
                unsafe { MoveFileExW(&obra::l(&f.pasta.join(nome)), &obra::l(&p), MOVE_FILE_FLAGS(0)) }.map_err(|e| Falha::do_windows(&p, &e).motivo)?;
            }
        }
        for (i, d) in &quais {
            let p = onde(d);
            if let Some(t) = obra::atributos(&p).filter(|t| t & FILE_ATTRIBUTE_DIRECTORY.0 == 0) { let _ = unsafe { SetFileAttributesW(&obra::l(&p), FILE_FLAGS_AND_ATTRIBUTES(if para_abrir { t | FILE_ATTRIBUTE_READONLY.0 } else { t & !FILE_ATTRIBUTE_READONLY.0 })) }; }
            fora[*i] = p.to_string_lossy().into_owned();
        }
    }
    Ok(fora)
}
pub fn tamanho_de(arquivo: &Path, dentro: &str) -> Option<u64> { let x = abrir(arquivo).ok()?; let n = x.nomes.iter().position(|n| n.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(dentro)))?; Some(x.a.entries()[n].size) }

// ---------- criar ----------
/// Abre só quando chega a vez dele, e fecha no fim: compactar dez mil arquivos não pode abrir dez mil de uma vez.
struct Lendo<'a> { p: &'a Path, f: Option<File>, c: &'a Controle, acabou: bool }
impl Read for Lendo<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.acabou { return Ok(0) }
        if !self.c.segue() { return Err(parou()) }
        if self.f.is_none() { obra::dizer(self.c, self.p); self.f = Some(File::open(obra::l(self.p).to_os_string())?) }
        let n = self.f.as_mut().unwrap().read(b)?;
        if n == 0 && !b.is_empty() { self.f = None; self.acabou = true; self.c.feitos.fetch_add(1, Relaxed); }
        self.c.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}
struct Entra { p: PathBuf, nome: String, i: pasta::Item }
fn juntar(p: &Path, nome: String, v: &mut Vec<Entra>, falhas: &mut Vec<Falha>) {
    match obra::olhar(p) {
        Ok(i) if i.aponta() => falhas.push(Falha::nova(p, "É um atalho de pasta do sistema, e não foi seguido.")),
        Ok(i) => {
            let pasta = i.pasta();
            v.push(Entra { p: p.into(), nome: nome.clone(), i });
            if pasta { match obra::dentro(p) { Ok(l) => for (c, _) in l { let n = format!("{nome}/{}", c.file_name().unwrap().to_string_lossy()); juntar(&c, n, v, falhas) }, Err(e) => falhas.push(Falha::do_windows(p, &e)) } }
        }
        Err(e) => falhas.push(Falha::do_windows(p, &e)),
    }
}
/// Já vem apertado: tentar de novo só gasta tempo.
fn apertado(p: &Path) -> bool { matches!(p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "heic" | "mp4" | "mkv" | "mov" | "webm" | "avi" | "mp3" | "m4a" | "aac" | "ogg" | "opus" | "flac" | "zip" | "rar" | "7z" | "gz" | "xz" | "zst" | "docx" | "xlsx" | "pptx" | "jar" | "apk")) }
fn hora_do_zip(data: u64) -> zip::DateTime {
    let f = FILETIME { dwLowDateTime: data as u32, dwHighDateTime: (data >> 32) as u32 };
    let (mut l, mut d, mut h) = (FILETIME::default(), 0u16, 0u16);
    unsafe { FileTimeToLocalFileTime(&f, &mut l).and_then(|_| FileTimeToDosDateTime(&l, &mut d, &mut h).ok()) }.ok().and_then(|_| zip::DateTime::try_from_msdos(d, h).ok()).unwrap_or_default()
}
/// Compacta ao lado do primeiro. Devolve o arquivo pronto.
pub fn criar(itens: &[PathBuf], sete: bool, c: &Controle, medir: impl FnOnce(u64, u64)) -> Resposta<(PathBuf, Vec<Falha>)> {
    let primeiro = itens.first().ok_or("Nada para compactar.")?;
    let pasta = primeiro.parent().ok_or("Um disco inteiro não dá para compactar por aqui.")?;
    let nome = if itens.len() == 1 { if primeiro.is_dir() { primeiro.file_name() } else { primeiro.file_stem() } } else { pasta.file_name() }.map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Compactado".into());
    let (mut v, mut falhas) = (vec![], vec![]);
    for p in itens { juntar(p, p.file_name().unwrap_or_default().to_string_lossy().into_owned(), &mut v, &mut falhas) }
    if v.is_empty() { return Err(falhas.first().map_or("Nada para compactar.".into(), |f| f.motivo.clone())) }
    let arquivos: Vec<&Entra> = v.iter().filter(|e| !e.i.pasta()).collect();
    medir(arquivos.len() as u64, arquivos.iter().map(|e| e.i.tam).sum());
    // Arquivo preso por outro programa: fica de fora e é avisado, em vez de estragar o resto.
    let mut presos = vec![];
    for e in &arquivos { if let Err(x) = File::open(obra::l(&e.p).to_os_string()) { presos.push(e.nome.clone()); falhas.push(Falha::do_windows(&e.p, &x.into())) } }
    let arquivos: Vec<&Entra> = arquivos.into_iter().filter(|e| !presos.contains(&e.nome)).collect();
    let pastas: Vec<&Entra> = v.iter().filter(|e| e.i.pasta()).collect();
    let escondido = pasta.join(format!(".~vitral-{}-{}", std::process::id(), CONTA.fetch_add(1, Relaxed)));
    let r = if sete { fazer_7z(&escondido, &pastas, &arquivos, c) } else { fazer_zip(&escondido, &pastas, &arquivos, c) };
    let pronto = r.and_then(|_| {
        let p = obra::nome_livre_ou(&pasta.join(format!("{nome}.{}", if sete { "7z" } else { "zip" })));
        unsafe { MoveFileExW(&obra::l(&escondido), &obra::l(&p), MOVE_FILE_FLAGS(0)) }.map(|_| p.clone()).map_err(|e| Falha::do_windows(&p, &e).motivo)
    });
    if pronto.is_err() { let _ = unsafe { DeleteFileW(&obra::l(&escondido)) }; }
    pronto.map(|p| (p, falhas))
}
fn motivo(e: impl Into<Box<dyn std::error::Error>>, c: &Controle) -> String { if c.cancelada.load(Relaxed) { return "Cancelado.".into() } let e = e.into(); let mut x: Option<&(dyn std::error::Error + 'static)> = Some(e.as_ref()); while let Some(y) = x { if let Some(i) = y.downcast_ref::<io::Error>().and_then(io::Error::raw_os_error) { return Falha::do_windows(Path::new(""), &windows::core::Error::from_hresult(WIN32_ERROR(i as u32).to_hresult())).motivo } x = y.source() } e.to_string() }
fn criar_em(p: &Path) -> Resposta<File> { File::options().read(true).write(true).create_new(true).open(obra::l(p).to_os_string()).map_err(|e| Falha::do_windows(p, &e.into()).motivo) }
fn fazer_zip(para: &Path, pastas: &[&Entra], arquivos: &[&Entra], c: &Controle) -> Resposta<()> {
    use zip::{write::{SimpleFileOptions, ZipFileBuilder}, CompressionMethod::*, ZipWriter};
    const PEQUENO: u64 = 8 << 20;
    let jeito = |e: &Entra| SimpleFileOptions::default().compression_method(if apertado(&e.p) { Stored } else { Deflated }).last_modified_time(hora_do_zip(e.i.data)).large_file(e.i.tam >= u32::MAX as u64);
    let mut z = ZipWriter::new(io::BufWriter::with_capacity(1 << 20, criar_em(para)?));
    for p in pastas { z.add_directory(p.nome.as_str(), SimpleFileOptions::default().last_modified_time(hora_do_zip(p.i.data))).map_err(|e| motivo(e, c))? }
    let (pequenos, grandes): (Vec<&Entra>, Vec<&Entra>) = arquivos.iter().partition(|e| e.i.tam < PEQUENO);
    // Os pequenos são apertados em várias threads e só entram na fila prontos; os grandes, um por vez.
    let vez = AtomicUsize::new(0);
    thread::scope(|s| -> Resposta<()> {
        let (manda, recebe) = mpsc::sync_channel(32);
        for _ in 0..thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(pequenos.len()) {
            let (manda, vez, pequenos) = (manda.clone(), &vez, &pequenos);
            s.spawn(move || while let Some(e) = pequenos.get(vez.fetch_add(1, Relaxed)) {
                let r = (|| -> Resposta<_> { let mut b = ZipFileBuilder::new(&e.nome, jeito(e)).map_err(|e| motivo(e, c))?; io::copy(&mut Lendo { p: &e.p, f: None, c, acabou: false }, &mut b).map_err(|e| motivo(e, c))?; b.finish().map_err(|e| motivo(e, c)) })();
                let ruim = r.is_err();
                if manda.send(r).is_err() || ruim { break }
            });
        }
        drop(manda);
        for r in recebe { z.add_prepared_file(r?).map_err(|e| motivo(e, c))? }
        Ok(())
    })?;
    for e in grandes { z.start_file(e.nome.as_str(), jeito(e)).map_err(|e| motivo(e, c))?; io::copy(&mut Lendo { p: &e.p, f: None, c, acabou: false }, &mut z).map_err(|e| motivo(e, c))?; }
    z.finish().map_err(|e| motivo(e, c))?.flush().map_err(|e| motivo(e, c))
}
fn fazer_7z(para: &Path, pastas: &[&Entra], arquivos: &[&Entra], c: &Controle) -> Resposta<()> {
    use sevenz_rust2::{encoder_options::Lzma2Options, ArchiveEntry, ArchiveWriter, SourceReader};
    const BLOCO: u64 = 1 << 30;
    let mut z = ArchiveWriter::new(io::BufWriter::with_capacity(1 << 20, criar_em(para)?)).map_err(|e| motivo(e, c))?;
    z.set_content_methods(vec![Lzma2Options::from_level_mt(5, thread::available_parallelism().map_or(4, |n| n.get()).min(8) as u32, 32 << 20).into()]);
    for p in pastas { z.push_archive_entry::<io::Empty>(ArchiveEntry::from_path(&p.p, p.nome.clone()), None).map_err(|e| motivo(e, c))?; }
    // Vazio não tem conteúdo para apertar; e em blocos, para um arquivo sozinho não obrigar a abrir tudo.
    let (vazios, cheios): (Vec<&&Entra>, Vec<&&Entra>) = arquivos.iter().partition(|e| e.i.tam == 0);
    for e in vazios { z.push_archive_entry::<io::Empty>(ArchiveEntry::from_path(&e.p, e.nome.clone()), None).map_err(|e| motivo(e, c))?; c.feitos.fetch_add(1, Relaxed); }
    let mut i = 0;
    while i < cheios.len() {
        let (de, mut soma) = (i, 0);
        while i < cheios.len() && (i == de || soma + cheios[i].i.tam <= BLOCO) { soma += cheios[i].i.tam; i += 1 }
        let lote = &cheios[de..i];
        z.push_archive_entries(lote.iter().map(|e| ArchiveEntry::from_path(&e.p, e.nome.clone())).collect(), lote.iter().map(|e| SourceReader::new(Lendo { p: &e.p, f: None, c, acabou: false })).collect()).map_err(|e| motivo(e, c))?;
    }
    z.finish().map_err(|e| motivo(e, c))?.flush().map_err(|e| motivo(e, c))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;
    struct Chao(PathBuf);
    impl Chao { fn novo(n: &str) -> Self { let p = std::env::temp_dir().join(format!("vitral-caixa-{}-{n}", std::process::id())); obra::apagar(&[p.clone()], &Controle::default()); fs::create_dir_all(&p).unwrap(); Self(p) } fn p(&self, s: &str) -> PathBuf { self.0.join(s.replace('/', "\\")) } fn poe(&self, s: &str, t: &[u8]) -> PathBuf { let p = self.p(s); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, t).unwrap(); p } }
    impl Drop for Chao { fn drop(&mut self) { obra::apagar(&[self.0.clone()], &Controle::default()); } }
    fn arvore(p: &Path) -> Vec<(String, Vec<u8>)> { let mut v = vec![]; for (c, i) in obra::dentro(p).unwrap() { let n = c.file_name().unwrap().to_string_lossy().into_owned(); if i.pasta() { v.push((n.clone() + "/", vec![])); v.extend(arvore(&c).into_iter().map(|(x, y)| (format!("{n}/{x}"), y))) } else { v.push((n, fs::read(obra::l(&c).to_os_string()).unwrap())) } } v.sort(); v }
    fn nomes(v: &[pasta::Item]) -> Vec<String> { let mut n: Vec<String> = v.iter().map(|i| String::from_utf16_lossy(&i.nome) + if i.pasta() { "/" } else { "" }).collect(); n.sort(); n }
    fn nada(_: u64, _: u64) {}
    /// Um ZIP com os nomes exatamente como vierem.
    fn cru(p: &Path, l: &[(&str, &[u8])]) { let mut z = zip::ZipWriter::new(File::create(p).unwrap()); for (n, b) in l { z.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap(); z.write_all(b).unwrap() } z.finish().unwrap(); }

    #[test] fn vai_e_volta_igual() {
        for sete in [false, true] {
            let c = Chao::novo(if sete { "7z" } else { "zip" }); let grande: Vec<u8> = (0..9_500_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
            for i in 0..120 { c.poe(&format!("de/lote {}/ação {i}.txt", i % 5), &vec![b'a' + (i % 20) as u8; i * 37]); } c.poe("de/grande.bin", &grande); c.poe("de/foto.jpg", &grande[..90_000]); c.poe("de/vazio.txt", b""); fs::create_dir_all(c.p("de/pasta vazia")).unwrap();
            let ctl = Controle::default(); let total = Mutex::new((0, 0)); let (p, falhas) = criar(&[c.p("de")], sete, &ctl, |n, t| *total.lock().unwrap() = (n, t)).unwrap(); let (n, t) = *total.lock().unwrap();
            assert!(falhas.is_empty(), "{falhas:?}"); assert_eq!(p, c.p(if sete { "de.7z" } else { "de.zip" })); assert_eq!((ctl.feitos.load(Relaxed), ctl.bytes.load(Relaxed)), (n, t)); assert_eq!(n, 123);
            assert_eq!(nomes(&listar(&p, "").unwrap()), ["de/"]); assert_eq!(nomes(&listar(&p, "de").unwrap()), ["foto.jpg", "grande.bin", "lote 0/", "lote 1/", "lote 2/", "lote 3/", "lote 4/", "pasta vazia/", "vazio.txt"]);
            let ctl = Controle::default(); let f = tirar(&p, &[], &c.0, &ctl, nada).unwrap(); assert!(arvore(&f.pasta.join("de")) == arvore(&c.p("de"))); assert_eq!((ctl.feitos.load(Relaxed), ctl.bytes.load(Relaxed)), (n, t)); let e = f.pasta.clone(); drop(f); assert!(!e.exists());
            // Só uma pasta de dentro, sem o que vem antes dela. E a data acompanha.
            let f = tirar(&p, &["de\\lote 2".into()], &c.0, &Controle::default(), nada).unwrap(); assert!(arvore(&f.pasta.join("lote 2")) == arvore(&c.p("de/lote 2"))); assert_eq!(arvore(&f.pasta).len(), 25); let d = |p: &Path| obra::olhar(p).unwrap().data; assert!(d(&f.pasta.join("lote 2\\ação 2.txt")).abs_diff(d(&c.p("de/lote 2/ação 2.txt"))) <= 20_000_000);
            assert!(criar(&[c.p("de")], sete, &Controle::default(), nada).unwrap().0.ends_with(if sete { "de (2).7z" } else { "de (2).zip" }));
        }
    }
    #[test] fn nome_perigoso_nao_sai_da_pasta() {
        let c = Chao::novo("perigo"); fs::create_dir_all(c.p("aqui")).unwrap(); let z = c.p("mau.zip");
        cru(&z, &[("../fora.txt", b"x"), ("a/../../fora.txt", b"x"), ("C:/Windows/x.txt", b"x"), ("/raiz.txt", b"r"), ("bom/a.txt", b"bom"), ("nul.txt", b"n"), ("a:b.txt", b"f"), ("fim. ", b"p")]);
        let f = tirar(&z, &[], &c.p("aqui"), &Controle::default(), nada).unwrap(); assert_eq!(f.falhas.len(), 3, "{:?}", f.falhas); let v: Vec<String> = arvore(&f.pasta).into_iter().map(|x| x.0).collect(); assert_eq!(v, ["_nul.txt", "a_b.txt", "bom/", "bom/a.txt", "fim__", "raiz.txt"]);
        assert!(!c.p("fora.txt").exists() && !c.p("aqui/fora.txt").exists()); assert_eq!(nomes(&listar(&z, "").unwrap()), ["_nul.txt", "a_b.txt", "bom/", "fim__", "raiz.txt"]); assert!(listar(&z, "nada").is_err()); assert_eq!(nomes(&achar(&z, "", &|n| String::from_utf16_lossy(n).contains("om") || String::from_utf16_lossy(n) == "a.txt").unwrap()), ["bom/", "bom\\a.txt"]); assert_eq!(nomes(&achar(&z, "bom", &|_| true).unwrap()), ["a.txt"]);
    }
    #[test] fn cancelar_nao_deixa_nada() {
        let c = Chao::novo("cancela"); c.poe("de/g.bin", &vec![3u8; 60 << 20]); let (p, _) = criar(&[c.p("de/g.bin")], false, &Controle::default(), nada).unwrap(); fs::create_dir_all(c.p("la")).unwrap();
        let parado = |f: &(dyn Fn(&Controle) + Sync)| { let ctl = Controle::default(); thread::scope(|s| { s.spawn(|| { let t = std::time::Instant::now(); while ctl.bytes.load(Relaxed) == 0 && t.elapsed().as_secs() < 5 { thread::yield_now() } ctl.cancelada.store(true, Relaxed) }); f(&ctl) }) };
        parado(&|x| assert!(tirar(&p, &[], &c.p("la"), x, nada).is_err())); assert!(arvore(&c.p("la")).is_empty()); parado(&|x| assert!(criar(&[c.p("de/g.bin")], true, x, nada).is_err())); assert_eq!(arvore(&c.p("de")).len(), 2);
    }
    #[test] fn a_marca_da_internet_acompanha() { let c = Chao::novo("marca"); let z = c.p("baixado.zip"); cru(&z, &[("p/x.exe", b"MZ")]); let m = b"[ZoneTransfer]\r\nZoneId=3\r\n"; fs::write(format!("{}:Zone.Identifier", z.display()), m).unwrap(); let f = tirar(&z, &[], &c.0, &Controle::default(), nada).unwrap(); assert_eq!(fs::read(format!("{}:Zone.Identifier", f.pasta.join("p\\x.exe").display())).unwrap(), m); }
    #[test] fn acento_de_zip_antigo() {
        let c = Chao::novo("acento"); let z = c.p("velho.zip"); cru(&z, &[("aXYo.txt", b"oi")]); let mut b = fs::read(&z).unwrap(); let onde: Vec<usize> = b.windows(4).enumerate().filter(|(_, w)| *w == b"aXYo").map(|(i, _)| i).collect(); assert_eq!(onde.len(), 2); for i in onde { b[i + 1] = 0x87; b[i + 2] = 0xc6; } fs::write(&z, b).unwrap();
        // 850 são as letras do Windows em português. Em outro idioma o nome sai diferente, mas tem que sair igual nos dois lugares.
        let velho = b"a\x87\xc6o.txt"; assert_eq!(das_letras(velho, 850), "ação.txt"); let aqui = das_letras(velho, CP_OEMCP);
        assert_eq!(nomes(&listar(&z, "").unwrap()), [aqui.clone()]); let f = tirar(&z, &[], &c.0, &Controle::default(), nada).unwrap(); assert_eq!(arvore(&f.pasta), [(aqui, b"oi".to_vec())]);
    }
    #[test] fn arquivo_preso_fica_de_fora_e_avisa() { use std::os::windows::fs::OpenOptionsExt; let c = Chao::novo("preso"); c.poe("de/a.txt", b"a"); let p = c.poe("de/preso.txt", b"p"); let t = fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap(); let (z, f) = criar(&[c.p("de")], false, &Controle::default(), nada).unwrap(); drop(t); assert_eq!((f.len(), f[0].motivo.as_str()), (1, "Está aberto em outro programa.")); assert_eq!(nomes(&listar(&z, "de").unwrap()), ["a.txt"]); }
    #[test] fn caminhos_de_dentro() {
        let c = Chao::novo("dentro"); let z = c.p("x.zip"); cru(&z, &[("p/a.txt", b"conteudo")]); let s = z.to_string_lossy().into_owned();
        assert_eq!(separar(&s), Some((z.clone(), String::new()))); assert_eq!(separar(&format!("{s}\\p\\a.txt")), Some((z.clone(), "p\\a.txt".into()))); assert_eq!(separar(&c.p("nao.zip/x").to_string_lossy()), None); fs::create_dir_all(c.p("pasta.zip")).unwrap(); assert_eq!(separar(&c.p("pasta.zip").to_string_lossy()), None);
        for (n, sim) in [("a.zip", true), ("a.ZIP", true), ("a.7z.001", true), ("a.part1.rar", true), (".zip", false), ("azip", false), ("a.docx", false)] { assert_eq!(e_caixa(Path::new(n)), sim, "{n}") }
        let t = trazer(vec!["C:\\solto.txt".into(), format!("{s}\\p\\a.txt"), format!("{s}\\p")], true).unwrap(); assert_eq!(t[0], "C:\\solto.txt"); assert_eq!(fs::read(&t[1]).unwrap(), b"conteudo"); assert!(fs::metadata(&t[1]).unwrap().permissions().readonly()); assert_eq!(arvore(Path::new(&t[2])).len(), 1); let t = trazer(vec![format!("{s}\\p\\a.txt")], false).unwrap(); assert!(!fs::metadata(&t[0]).unwrap().permissions().readonly()); obra::apagar(&[Path::new(&t[0]).ancestors().nth(2).unwrap().into()], &Controle::default());
    }
    /// Precisa do 7-Zip instalado e de uma pasta com RARs de amostra (`VITRAL_RAR`), então só roda quando pedem.
    #[test] #[ignore] fn conversa_com_os_outros() {
        let sete = |a: &[&str]| { let r = std::process::Command::new("C:\\Program Files\\7-Zip\\7z.exe").args(a).output().unwrap(); assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout)); };
        let c = Chao::novo("outros"); for i in 0..30 { c.poe(&format!("de/p {i}/ação.txt"), &vec![b'x'; i * 1000]); } let de = c.p("de"); let ds = de.to_str().unwrap();
        for s in [false, true] { let (p, _) = criar(&[de.clone()], s, &Controle::default(), nada).unwrap(); sete(&["t", p.to_str().unwrap()]); }
        for (n, a) in [("s.7z", vec![]), ("s.zip", vec![]), ("c.7z", vec!["-psegredo", "-mhe=on"]), ("c.zip", vec!["-psegredo", "-mem=AES256"]), ("v.7z", vec!["-v8k", "-mx0"])] {
            let p = c.p(n); let ps = p.to_string_lossy().into_owned(); let mut l = vec!["a", &ps, ds]; l.extend(&a); sete(&l); let p = if n == "v.7z" { c.p("v.7z.001") } else { p };
            if n.starts_with('c') { assert_eq!(tirar(&p, &[], &c.0, &Controle::default(), nada).err().as_deref(), Some(SENHA), "{n}"); lembrar_senha(&p, "errada".into()); assert_eq!(tirar(&p, &[], &c.0, &Controle::default(), nada).err().as_deref(), Some(SENHA_ERRADA), "{n}"); lembrar_senha(&p, "segredo".into()); }
            let f = tirar(&p, &[], &c.0, &Controle::default(), nada).unwrap(); assert!(arvore(&f.pasta.join("de")) == arvore(&de), "{n}"); eprintln!("ok {n}");
        }
        let r = PathBuf::from(std::env::var("VITRAL_RAR").unwrap()); for (n, s) in [("generated\\enc-files.rar", "şifre 123"), ("generated\\enc-solid-headers.rar", "şifre 123"), ("volumes\\vol.part1.rar", ""), ("volumes\\vol-solid.rar", ""), ("volumes\\vol-enc.part1.rar", "parça şifresi")] {
            let p = r.join(n); if !s.is_empty() { assert_eq!(tirar(&p, &[], &c.0, &Controle::default(), nada).err().as_deref(), Some(SENHA), "{n}"); lembrar_senha(&p, s.into()); }
            let f = tirar(&p, &[], &c.0, &Controle::default(), nada).unwrap(); let (a, b) = (arvore(&f.pasta), arvore(&p.with_file_name("src"))); let so = |v: &[(String, Vec<u8>)]| { let mut v: Vec<_> = v.iter().filter(|x| !x.0.ends_with('/')).map(|x| (x.0.rsplit('/').next().unwrap().to_string(), x.1.len(), x.1.iter().map(|b| *b as u64).sum::<u64>())).collect(); v.sort(); v }; assert!(!a.is_empty() && so(&a).iter().all(|x| so(&b).contains(x)), "{n}: {:?} {:?}", so(&a), so(&b)); eprintln!("ok {n} ({} arquivos)", so(&a).len());
        }
    }
    #[test] fn estragado_avisa() { let c = Chao::novo("ruim"); let z = c.poe("ruim.zip", b"isto nao e um zip"); assert!(listar(&z, "").is_err()); let z = c.poe("ruim.7z", b"7z\xbc\xaf\x27\x1c\0\x04lixo"); assert!(listar(&z, "").is_err()); let z = c.poe("ruim.rar", b"Rar!\x1a\x07\x01\0lixo lixo lixo"); assert!(listar(&z, "").is_err()); }
}
