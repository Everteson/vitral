//! Copiar e mover. Vários arquivos ao mesmo tempo, técnica estudada no RustyFiles (MIT); ver `docs/acervo.md`.
//! As regras que protegem os arquivos:
//! - Substituir escreve com outro nome, ao lado, e só troca no fim. Falhou ou cancelou, o antigo continua inteiro.
//! - Mover para outro disco só apaga a origem depois de a cópia bater em tamanho e data.
//! - Atalho de pasta (junção) nunca é seguido. - O que já existe nunca é trocado sem a pessoa escolher.
use std::{collections::HashSet, ffi::{c_void, OsString}, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, Condvar, Mutex}, thread, time::Duration};
use serde::{Deserialize, Serialize};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}}};
use super::pasta;

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Escolha { Substituir, Pular, Ambos }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Falha { pub caminho: String, pub motivo: String, #[serde(skip)] pub negado: bool }
impl Falha {
    pub fn nova(p: &Path, motivo: &str) -> Self { Self { caminho: p.to_string_lossy().into_owned(), motivo: motivo.into(), negado: false } }
    pub fn do_windows(p: &Path, e: &Error) -> Self {
        let c = WIN32_ERROR::from_error(e);
        let motivo = match c {
            Some(ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD) => "Sem permissão.".into(), Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => "Está aberto em outro programa.".into(),
            Some(ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL) => "O disco encheu.".into(), Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => "Não existe mais.".into(),
            Some(ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS) => "Já existe um com esse nome.".into(), Some(ERROR_WRITE_PROTECT) => "O disco está protegido contra gravação.".into(),
            Some(ERROR_FILE_TOO_LARGE) => "Grande demais para o formato desse disco.".into(), _ => e.message(),
        };
        Self { caminho: p.to_string_lossy().into_owned(), motivo, negado: matches!(c, Some(ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD)) }
    }
}

struct Arquivo { de: PathBuf, para: PathBuf, tam: u64, aponta: bool, topo: usize }
/// O que vai ser feito, já conferido e sem ter mexido em nada.
#[derive(Default)]
pub struct Plano { mover: bool, topos: Vec<Topo>, direto: Vec<usize>, pastas: Vec<(PathBuf, PathBuf)>, arquivos: Vec<Arquivo>, pub falhas: Vec<Falha>, pub total: u64, pub repetidos: Vec<String> }
struct Topo { de: PathBuf, para: PathBuf, novo: bool, mesmo_disco: bool }
impl Plano { pub fn quantos(&self) -> usize { self.direto.len() + self.arquivos.len() } /// O primeiro que já existe, para mostrar na pergunta.
    pub fn exemplo(&self) -> Option<(&Path, &Path)> { let r = self.repetidos.first()?; self.arquivos.iter().find(|a| a.para.to_string_lossy() == *r).map(|a| (a.de.as_path(), a.para.as_path())) }
    pub fn vazio(&self) -> bool { self.direto.is_empty() && self.arquivos.is_empty() && self.pastas.is_empty() } }

/// Quem está fazendo e quem está olhando conversam por aqui.
#[derive(Default)]
pub struct Controle { pub parada: AtomicBool, pub cancelada: AtomicBool, pub bytes: AtomicU64, pub feitos: AtomicU64, pub nome: Mutex<String> }
impl Controle {
    /// Diz se é para seguir. Pausada, espera aqui mesmo.
    pub fn segue(&self) -> bool { while self.parada.load(Relaxed) && !self.cancelada.load(Relaxed) { thread::sleep(Duration::from_millis(60)) } !self.cancelada.load(Relaxed) }
}
/// O que ficou diferente no disco, para poder desfazer.
#[derive(Default, Debug)]
pub struct Resultado { pub criados: Vec<PathBuf>, pub movidos: Vec<(PathBuf, PathBuf)>, pub falhas: Vec<Falha>, pub pulados: usize }

pub fn l(p: &Path) -> HSTRING {
    // Com o prefixo de caminho longo o Windows não aceita "/".
    let v: Vec<u16> = p.as_os_str().encode_wide().map(|c| if c == 47 { 92 } else { c }).collect();
    let (barra, comeco): (u16, Vec<u16>) = (92, "\\\\?\\".encode_utf16().collect());
    if v.starts_with(&comeco) { return HSTRING::from_wide(&v) }
    HSTRING::from_wide(&if v.starts_with(&[barra, barra]) { ["\\\\?\\UNC\\".encode_utf16().collect(), v[2..].to_vec()].concat() } else { [comeco, v].concat() })
}
pub fn atributos(p: &Path) -> Option<u32> { let a = unsafe { GetFileAttributesW(&l(p)) }; (a != INVALID_FILE_ATTRIBUTES).then_some(a) }
fn e_pasta(a: u32) -> bool { a & FILE_ATTRIBUTE_DIRECTORY.0 != 0 }
/// Um item só, com o tipo e para onde aponta. Lido na pasta dele, que é o único jeito de saber a marca.
pub fn olhar(p: &Path) -> Result<pasta::Item> {
    let mut d = WIN32_FIND_DATAW::default();
    unsafe { let h = FindFirstFileExW(&l(p), FindExInfoBasic, &mut d as *mut _ as _, FindExSearchNameMatch, None, FIND_FIRST_EX_FLAGS(0))?; let _ = FindClose(h); }
    Ok(pasta::Item { nome: vec![], tam: (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, data: (d.ftLastWriteTime.dwHighDateTime as u64) << 32 | d.ftLastWriteTime.dwLowDateTime as u64, atr: d.dwFileAttributes, tag: d.dwReserved0 })
}
pub fn dentro(pasta: &Path) -> Result<Vec<(PathBuf, pasta::Item)>> { Ok(pasta::varrer(&pasta.to_string_lossy(), |_| true)?.into_iter().map(|i| (pasta.join(OsString::from_wide(&i.nome)), i)).collect()) }
fn igual(a: &Path, b: &Path) -> bool { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() }
/// O endereço de verdade, sem os atalhos de pasta do caminho. O último nome fica como está: se ele mesmo é um atalho, é nele que se mexe.
fn real(p: &Path) -> PathBuf { match (p.parent().and_then(|d| std::fs::canonicalize(l(d).to_os_string()).ok()), p.file_name()) { (Some(d), Some(n)) => d.join(n), _ => p.into() } }
/// Os dois caminhos levam ao mesmo arquivo? Sem conseguir saber, responde que sim: é o lado que não apaga.
fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    let id = |p: &Path| unsafe {
        let h = CreateFileW(&l(p), 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).ok()?;
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        let r = GetFileInformationByHandle(h, &mut i);
        let _ = CloseHandle(h);
        r.ok().map(|_| (i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow))
    };
    match (id(a), id(b)) { (Some(a), Some(b)) => a == b, _ => true }
}
fn fica_dentro(p: &Path, de: &Path) -> bool { let (p, d) = (p.to_string_lossy().to_lowercase(), de.to_string_lossy().to_lowercase()); p == d || p.starts_with(&(d.trim_end_matches('\\').to_string() + "\\")) }
fn volume(p: &Path) -> Option<Vec<u16>> {
    let mut v = vec![0u16; 1024];
    // Se o lugar ainda não existe, vale o da pasta de cima.
    p.ancestors().find(|a| atributos(a).is_some()).and_then(|a| unsafe { GetVolumePathNameW(&HSTRING::from(a.as_os_str()), &mut v) }.ok())?;
    v.truncate(v.iter().position(|c| *c == 0)?);
    Some(String::from_utf16_lossy(&v).to_lowercase().encode_utf16().collect())
}
pub fn mesmo_disco(a: &Path, b: &Path) -> bool { volume(a).is_some_and(|v| Some(v) == volume(b)) }

/// "foto.jpg" vira "foto (2).jpg", ou "foto - Cópia.jpg". Pasta não tem final: "v1.2" vira "v1.2 (2)".
pub fn nome_livre(p: &Path, copia: bool, pasta: bool) -> PathBuf {
    let nome = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let corte = if pasta { nome.len() } else { nome.rfind('.').filter(|i| *i > 0).unwrap_or(nome.len()) };
    let (base, fim) = nome.split_at(corte);
    if copia { let c = p.with_file_name(format!("{base} - Cópia{fim}")); if atributos(&c).is_none() { return c } }
    (2..).map(|n| p.with_file_name(if copia { format!("{base} - Cópia ({n}){fim}") } else { format!("{base} ({n}){fim}") })).find(|c| atributos(c).is_none()).unwrap()
}

/// O próprio nome, se ninguém usa. Senão, com um número.
pub fn nome_livre_ou(p: &Path) -> PathBuf { if atributos(p).is_none() { p.into() } else { nome_livre(p, false, p.extension().is_none()) } }

// ---------- planejar ----------
/// Cada fonte vai para dentro de `destino`, com o mesmo nome.
pub fn planejar(fontes: &[PathBuf], destino: &Path, mover: bool) -> Plano {
    let (mut pares, mut falhas) = (vec![], vec![]);
    let la = std::fs::canonicalize(l(destino).to_os_string()).unwrap_or_else(|_| destino.into());
    for f in fontes {
        let Some(nome) = f.file_name() else { falhas.push(Falha::nova(f, "Não dá para copiar um disco inteiro por aqui.")); continue };
        let para = destino.join(nome);
        let e_dir = atributos(f).is_some_and(e_pasta);
        let aqui = real(f);
        if igual(&aqui, &la.join(nome)) { if !mover { pares.push((f.clone(), nome_livre(&para, true, e_dir))) } continue }
        if e_dir && fica_dentro(&la, &aqui) { falhas.push(Falha::nova(f, "Uma pasta não cabe dentro dela mesma.")); continue }
        pares.push((f.clone(), para));
    }
    let mut p = por_pares(&pares, mover, false);
    p.falhas.extend(falhas);
    p
}
/// Cada um para um lugar exato. `como_outro_disco` é para os testes.
pub fn por_pares(pares: &[(PathBuf, PathBuf)], mover: bool, como_outro_disco: bool) -> Plano {
    let mut p = Plano { mover, ..Default::default() };
    for (de, para) in pares {
        let i = match olhar(de) { Ok(i) => i, Err(e) => { p.falhas.push(Falha::do_windows(de, &e)); continue } };
        let la = atributos(para);
        if la.is_some_and(|a| e_pasta(a) != i.pasta()) { p.falhas.push(Falha::nova(para, if i.pasta() { "Já existe um arquivo com o nome dessa pasta." } else { "Já existe uma pasta com o nome desse arquivo." })); continue }
        let topo = p.topos.len();
        p.topos.push(Topo { de: de.clone(), para: para.clone(), novo: la.is_none(), mesmo_disco: mover && !como_outro_disco && mesmo_disco(de, para) });
        if p.topos[topo].mesmo_disco && la.is_none() { p.direto.push(topo); continue }
        if i.pasta() && !i.aponta() { andar(&mut p, de, para, topo) } else { juntar(&mut p, de.clone(), para.clone(), &i, topo) }
    }
    p
}
fn andar(p: &mut Plano, de: &Path, para: &Path, topo: usize) {
    p.pastas.push((de.into(), para.into()));
    // Pasta nova não tem com quem repetir, e nem pergunta.
    let nova = atributos(para).is_none();
    match dentro(de) {
        Ok(l) => for (c, i) in l {
            let alvo = para.join(c.file_name().unwrap());
            if !nova && atributos(&alvo).is_some_and(|a| e_pasta(a) != i.pasta()) { p.falhas.push(Falha::nova(&alvo, "Já existe outro tipo de item com esse nome.")); continue }
            if i.pasta() && !i.aponta() { andar(p, &c, &alvo, topo) } else { juntar(p, c, alvo, &i, topo) }
        },
        Err(e) => p.falhas.push(Falha::do_windows(de, &e)),
    }
}
fn juntar(p: &mut Plano, de: PathBuf, para: PathBuf, i: &pasta::Item, topo: usize) {
    if atributos(&para).is_some() { p.repetidos.push(para.to_string_lossy().into_owned()) }
    p.total += i.tam;
    p.arquivos.push(Arquivo { de, para, tam: i.tam, aponta: i.aponta(), topo });
}
/// Falta espaço? Diz quanto.
pub fn falta_espaco(p: &Plano, destino: &Path) -> Option<u64> {
    let mut livre = 0u64;
    let precisa: u64 = p.arquivos.iter().filter(|a| !p.topos[a.topo].mesmo_disco).map(|a| a.tam).sum();
    let onde = destino.ancestors().find(|a| atributos(a).is_some())?;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(onde.as_os_str()), Some(&mut livre), None, None) }.ok()?;
    precisa.checked_sub(livre).filter(|f| *f > 0)
}

// ---------- fazer ----------
pub fn fazer(p: Plano, escolha: Escolha, c: &Controle) -> Resultado {
    let r = Mutex::new(Resultado { falhas: p.falhas, ..Default::default() });
    let falhou = |f: Falha| r.lock().unwrap().falhas.push(f);
    for t in p.direto.iter().map(|i| &p.topos[*i]) {
        if !c.segue() { break }
        dizer(c, &t.de);
        match unsafe { MoveFileExW(&l(&t.de), &l(&t.para), MOVE_FILE_FLAGS(0)) } { Ok(()) => { r.lock().unwrap().movidos.push((t.de.clone(), t.para.clone())); c.feitos.fetch_add(1, Relaxed); } Err(e) => falhou(Falha::do_windows(&t.de, &e)) }
    }
    // Pastas primeiro, de fora para dentro. Se uma não nasce, os de dentro falham sozinhos, cada um com o seu motivo.
    let mut nossas: HashSet<PathBuf> = HashSet::new();
    for (de, para) in &p.pastas {
        if !c.segue() { break }
        if atributos(para).is_some() { continue }
        match unsafe { CreateDirectoryW(&l(para), None) } { Ok(()) => { vestir(de, para); nossas.insert(para.clone()); if para.parent().is_none_or(|p| !nossas.contains(p)) { r.lock().unwrap().criados.push(para.clone()) } } Err(e) => falhou(Falha::do_windows(para, &e)) }
    }
    // Em HD, dois arquivos grandes ao mesmo tempo fazem a cabeça de leitura pular de um para o outro.
    const GRANDE: u64 = 8 << 20;
    let prato = p.topos.iter().flat_map(|t| [&t.de, &t.para]).filter_map(|x| volume(x)).collect::<HashSet<_>>().iter().any(|v| e_prato(v));
    let vagas = Vagas::nova(if prato { 1 } else { 3 });
    let vez = AtomicUsize::new(0);
    // Espalhados: gravar vários na mesma pasta faz um esperar o outro.
    let ordem: Vec<usize> = { let g = 61.min(p.arquivos.len().max(1)); (0..g).flat_map(|r| (r..p.arquivos.len()).step_by(g)).collect() };
    thread::scope(|s| for _ in 0..thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(p.arquivos.len()) {
        s.spawn(|| while c.segue() {
            let Some(a) = ordem.get(vez.fetch_add(1, Relaxed)).map(|i| &p.arquivos[*i]) else { break };
            let _vaga = (a.tam >= GRANDE).then(|| vagas.pegar());
            dizer(c, &a.de);
            let t = &p.topos[a.topo];
            match um(a, p.mover, t.mesmo_disco, escolha, c) {
                Ok(Some((onde, trocou))) => {
                    let mut r = r.lock().unwrap();
                    if p.mover { if !t.novo { r.movidos.push((a.de.clone(), onde)) } } else if !trocou && a.para.parent().is_none_or(|p| !nossas.contains(p)) { r.criados.push(onde) }
                    drop(r);
                    c.feitos.fetch_add(1, Relaxed);
                }
                Ok(None) => { r.lock().unwrap().pulados += 1; c.bytes.fetch_add(a.tam, Relaxed); }
                Err(e) if WIN32_ERROR::from_error(&e) == Some(ERROR_REQUEST_ABORTED) => break,
                Err(e) => falhou(Falha::do_windows(&a.de, &e)),
            }
        });
    });
    let mut r = r.into_inner().unwrap();
    if p.mover {
        // Só sai a pasta que ficou vazia, de dentro para fora. Sobrou algo que falhou ou foi pulado, ela fica.
        for (de, _) in p.pastas.iter().rev() { unsafe { if let Some(a) = atributos(de).filter(|a| a & FILE_ATTRIBUTE_READONLY.0 != 0) { let _ = SetFileAttributesW(&l(de), FILE_FLAGS_AND_ATTRIBUTES(a & !FILE_ATTRIBUTE_READONLY.0)); } let _ = RemoveDirectoryW(&l(de)); } }
        // Foi inteiro para um lugar novo: desfazer é trazer inteiro de volta.
        for (i, t) in p.topos.iter().enumerate() { if t.novo && !p.direto.contains(&i) && atributos(&t.para).is_some() { r.movidos.push((t.de.clone(), t.para.clone())) } }
        r.criados.clear();
    }
    r
}
/// Oculta, do sistema e "só leitura" (que numa pasta quer dizer ícone próprio) passam para a cópia.
fn vestir(de: &Path, para: &Path) { let a = atributos(de).unwrap_or(0) & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_READONLY).0; if a != 0 { let _ = unsafe { SetFileAttributesW(&l(para), FILE_FLAGS_AND_ATTRIBUTES(a)) }; } }
pub fn dizer(c: &Controle, p: &Path) { if let Ok(mut n) = c.nome.try_lock() { *n = p.file_name().unwrap_or_default().to_string_lossy().into_owned() } }

/// Um arquivo. Devolve onde ele ficou e se tomou o lugar de outro, ou nada se a pessoa mandou pular.
fn um(a: &Arquivo, mover: bool, mesmo_disco: bool, escolha: Escolha, c: &Controle) -> Result<Option<(PathBuf, bool)>> {
    let existe = atributos(&a.para);
    if existe.is_some() && escolha == Escolha::Pular { return Ok(None) }
    let trocar = existe.is_some() && escolha == Escolha::Substituir;
    let mut para = if existe.is_some() && !trocar { nome_livre(&a.para, false, false) } else { a.para.clone() };
    unsafe {
        // Só leitura e oculto não deixam trocar. Só tira na hora da troca: se a cópia falhar, o antigo fica como estava.
        let abre = || if trocar { let _ = SetFileAttributesW(&l(&a.para), FILE_ATTRIBUTE_NORMAL); };
        if mover && mesmo_disco { abre(); loop { match MoveFileExW(&l(&a.de), &l(&para), if trocar { MOVEFILE_REPLACE_EXISTING } else { MOVE_FILE_FLAGS(0) }) { Err(e) if ja_existe(&e) && escolha == Escolha::Ambos => para = nome_livre(&a.para, false, false), r => { r?; c.bytes.fetch_add(a.tam, Relaxed); return Ok(Some((para, trocar))) } } } }
        if trocar {
            let ao_lado = a.para.with_file_name(format!(".~vitral-{}-{}", std::process::id(), SEQUENCIA.fetch_add(1, Relaxed)));
            copiar(a, &ao_lado, c)?;
            if let Err(e) = confere(&a.de, &ao_lado).and_then(|_| { abre(); MoveFileExW(&l(&ao_lado), &l(&a.para), MOVEFILE_REPLACE_EXISTING) }) { let _ = DeleteFileW(&l(&ao_lado)); return Err(e) }
        } else {
            // Alguém pode ter criado um igual neste meio tempo.
            loop { match copiar(a, &para, c) { Err(e) if ja_existe(&e) && escolha == Escolha::Ambos => para = nome_livre(&a.para, false, false), r => { r?; break } } }
        }
        if mover {
            confere(&a.de, &para)?;
            // O mesmo arquivo por dois caminhos: apagar a origem apagaria o único que existe.
            if mesmo_arquivo(&a.de, &para) { return Ok(Some((para, trocar))) }
            if let Some(t) = atributos(&a.de).filter(|t| t & FILE_ATTRIBUTE_READONLY.0 != 0) { let _ = SetFileAttributesW(&l(&a.de), FILE_FLAGS_AND_ATTRIBUTES(t & !FILE_ATTRIBUTE_READONLY.0)); }
            DeleteFileW(&l(&a.de))?;
        }
    }
    Ok(Some((para, trocar)))
}
static SEQUENCIA: AtomicUsize = AtomicUsize::new(1);
fn ja_existe(e: &Error) -> bool { matches!(WIN32_ERROR::from_error(e), Some(ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS)) }
/// A cópia tem o mesmo tamanho e a mesma data? Pendrive em FAT guarda a data de dois em dois segundos.
fn confere(de: &Path, para: &Path) -> Result<()> {
    let (a, b) = (olhar(de)?, olhar(para)?);
    if a.tam == b.tam && a.data.abs_diff(b.data) <= 20_000_000 { Ok(()) } else { Err(ERROR_CRC.to_hresult().into()) }
}
struct Andando<'a> { c: &'a Controle, somado: u64 }
fn copiar(a: &Arquivo, para: &Path, c: &Controle) -> Result<()> {
    if a.aponta { return Err(Error::new(ERROR_NOT_SUPPORTED.to_hresult(), "É um atalho de pasta ou arquivo do sistema (junção). Ele não foi seguido nem copiado.")) }
    let mut d = Andando { c, somado: 0 };
    let r = unsafe { CopyFileExW(&l(&a.de), &l(para), Some(andou), Some(&mut d as *mut _ as *const c_void), None, COPYFILE_FLAGS(COPY_FILE_FAIL_IF_EXISTS.0)) };
    // Falhou no meio: o que tinha contado sai da conta. Cancelado, o próprio Windows apaga o pedaço.
    match r { Ok(()) => { c.bytes.fetch_add(a.tam.saturating_sub(d.somado), Relaxed); Ok(()) } Err(e) => { c.bytes.fetch_sub(d.somado, Relaxed); Err(e) } }
}
unsafe extern "system" fn andou(_total: i64, feito: i64, _: i64, _: i64, _: u32, _: LPPROGRESS_ROUTINE_CALLBACK_REASON, _: HANDLE, _: HANDLE, dado: *const c_void) -> COPYPROGRESSROUTINE_PROGRESS {
    let d = &mut *(dado as *mut Andando);
    d.c.bytes.fetch_add((feito as u64).saturating_sub(d.somado), Relaxed);
    d.somado = d.somado.max(feito as u64);
    if d.c.segue() { PROGRESS_CONTINUE } else { PROGRESS_CANCEL }
}
struct Vagas { livres: Mutex<usize>, sinal: Condvar }
struct Vaga<'a>(&'a Vagas);
impl Vagas { fn nova(n: usize) -> Self { Self { livres: Mutex::new(n), sinal: Condvar::new() } } fn pegar(&self) -> Vaga<'_> { let mut l = self.sinal.wait_while(self.livres.lock().unwrap(), |n| *n == 0).unwrap(); *l -= 1; Vaga(self) } }
impl Drop for Vaga<'_> { fn drop(&mut self) { *self.0.livres.lock().unwrap() += 1; self.0.sinal.notify_one(); } }
/// HD de prato, e não SSD. Na dúvida (rede, pendrive), trata como HD.
fn e_prato(volume: &[u16]) -> bool {
    let v = String::from_utf16_lossy(volume);
    if v.len() != 3 { return true }
    unsafe {
        let Ok(h) = CreateFileW(&HSTRING::from(format!("\\\\.\\{}", &v[..2])), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return true };
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let (mut d, mut n) = (DEVICE_SEEK_PENALTY_DESCRIPTOR::default(), 0u32);
        let r = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(&mut d as *mut _ as _), size_of_val(&d) as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        r.is_err() || d.IncursSeekPenalty
    }
}

// ---------- apagar de vez ----------
pub fn apagar(fontes: &[PathBuf], c: &Controle) -> Vec<Falha> {
    let (mut arquivos, mut pastas, falhas) = (vec![], vec![], Mutex::new(vec![]));
    fn andar(p: PathBuf, i: &pasta::Item, arquivos: &mut Vec<(PathBuf, u32)>, pastas: &mut Vec<PathBuf>, falhas: &Mutex<Vec<Falha>>) {
        if !i.pasta() { return arquivos.push((p, i.atr)) }
        // Junção sai como pasta vazia: o que está do outro lado fica.
        if !i.aponta() { match dentro(&p) { Ok(l) => for (c, i) in l { andar(c, &i, arquivos, pastas, falhas) }, Err(e) => falhas.lock().unwrap().push(Falha::do_windows(&p, &e)) } }
        pastas.push(p);
    }
    for f in fontes { match olhar(f) { Ok(i) => andar(f.clone(), &i, &mut arquivos, &mut pastas, &falhas), Err(e) => falhas.lock().unwrap().push(Falha::do_windows(f, &e)) } }
    let vez = AtomicUsize::new(0);
    let solta = |p: &Path, atr: u32| if atr & FILE_ATTRIBUTE_READONLY.0 != 0 { let _ = unsafe { SetFileAttributesW(&l(p), FILE_ATTRIBUTE_NORMAL) }; };
    thread::scope(|s| for _ in 0..8.min(arquivos.len()) { s.spawn(|| while c.segue() {
        let Some((p, atr)) = arquivos.get(vez.fetch_add(1, Relaxed)) else { break };
        solta(p, *atr); dizer(c, p);
        match unsafe { DeleteFileW(&l(p)) } { Ok(()) => { c.feitos.fetch_add(1, Relaxed); } Err(e) => falhas.lock().unwrap().push(Falha::do_windows(p, &e)) }
    }); });
    let mut falhas = falhas.into_inner().unwrap();
    // De dentro para fora. Se um de dentro ficou, a pasta também fica, e o motivo que interessa é o dele.
    let ruins = !falhas.is_empty() || c.cancelada.load(Relaxed);
    for p in pastas { solta(&p, atributos(&p).unwrap_or(0)); if let Err(e) = unsafe { RemoveDirectoryW(&l(&p)) } { if !ruins { falhas.push(Falha::do_windows(&p, &e)) } } }
    falhas
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;
    struct Chao(PathBuf);
    impl Chao { fn novo(n: &str) -> Self { let p = std::env::temp_dir().join(format!("vitral-obra-{}-{n}", std::process::id())); let _ = apagar(&[p.clone()], &Controle::default()); fs::create_dir_all(&p).unwrap(); Self(p) } fn p(&self, s: &str) -> PathBuf { self.0.join(s) } fn poe(&self, s: &str, t: &str) -> PathBuf { let p = self.p(s); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, t).unwrap(); p } fn le(&self, s: &str) -> String { fs::read_to_string(self.p(s)).unwrap_or_else(|_| "<nada>".into()) } }
    impl Drop for Chao { fn drop(&mut self) { apagar(&[self.0.clone()], &Controle::default()); } }
    fn arvore(p: &Path) -> Vec<String> { let mut v = vec![]; for (c, i) in dentro(p).unwrap() { let n = c.file_name().unwrap().to_string_lossy().into_owned(); if i.pasta() { v.push(n.clone() + "/"); if !i.aponta() { v.extend(arvore(&c).into_iter().map(|x| format!("{n}/{x}"))) } } else { v.push(format!("{n}={}", i.tam)) } } v.sort(); v }
    fn vai(p: Plano, e: Escolha) -> Resultado { fazer(p, e, &Controle::default()) }
    fn outro_disco(de: &Path, para: &Path) -> Plano { por_pares(&[(de.into(), para.into())], true, true) }
    fn atalho(de: &Path, para: &Path) { assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([de, para].map(|p| p.to_string_lossy().replace('/', "\\"))).output().unwrap().status.success()) }
    fn preso(p: &Path) -> fs::File { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap() }

    #[test] fn copia_a_arvore_inteira() {
        let c = Chao::novo("arvore");
        for i in 0..300 { c.poe(&format!("de/lote {}/ação {i}.txt", i % 7), &"x".repeat(i)); }
        fs::create_dir_all(c.p("de/vazia/mais vazia")).unwrap();
        let fundo = format!("de/{}/fim.txt", vec!["pasta com nome bem comprido"; 14].join("/"));
        let f = c.p(&fundo.replace('/', "\\")); fs::create_dir_all(PathBuf::from(l(f.parent().unwrap()).to_os_string())).unwrap(); fs::write(l(&f).to_os_string(), "longe").unwrap();
        let so = c.poe("de/so leitura.txt", "a"); unsafe { SetFileAttributesW(&l(&so), FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN).unwrap() }
        fs::create_dir_all(c.p("para")).unwrap();
        let p = planejar(&[c.p("de")], &c.p("para"), false); assert_eq!((p.repetidos.len(), p.arquivos.len()), (0, 302));
        let ctl = Controle::default(); let total = p.total; let r = fazer(p, Escolha::Ambos, &ctl);
        assert_eq!((r.falhas.len(), ctl.bytes.load(Relaxed), ctl.feitos.load(Relaxed)), (0, total, 302));
        assert_eq!(arvore(&c.p("de")), arvore(&c.p("para/de"))); assert_eq!(r.criados, [c.p("para").join("de")]);
        assert_eq!(atributos(&c.p("para/de/so leitura.txt")).unwrap() & 3, 3);
        assert_eq!(olhar(&so).unwrap().data, olhar(&c.p("para/de/so leitura.txt")).unwrap().data);
    }
    #[test] fn as_tres_escolhas() {
        for (e, a, extra, r_pulados) in [(Escolha::Pular, "velho", "<nada>", 1), (Escolha::Substituir, "novo!", "<nada>", 0), (Escolha::Ambos, "velho", "novo!", 0)] {
            for (mover, outro) in [(false, false), (true, false), (true, true)] {
                let c = Chao::novo(&format!("escolha{e:?}{mover}{outro}")); c.poe("de/p/a.txt", "novo!"); c.poe("de/p/so.txt", "so aqui"); let v = c.poe("para/p/a.txt", "velho"); c.poe("para/p/fica.txt", "fica"); unsafe { SetFileAttributesW(&l(&v), FILE_ATTRIBUTE_READONLY).unwrap() }
                let p = por_pares(&[(c.p("de/p"), c.p("para/p"))], mover, outro); assert_eq!(p.repetidos.len(), 1); let r = vai(p, e);
                assert!(r.falhas.is_empty(), "{e:?} {mover} {outro}: {:?}", r.falhas); assert_eq!((c.le("para/p/a.txt").as_str(), c.le("para/p/a (2).txt").as_str(), r.pulados), (a, extra, r_pulados), "{e:?} mover {mover} outro {outro}");
                assert_eq!((c.le("para/p/so.txt").as_str(), c.le("para/p/fica.txt").as_str()), ("so aqui", "fica"));
                assert_eq!(c.le("de/p/a.txt"), if mover && e != Escolha::Pular { "<nada>" } else { "novo!" }); assert_eq!(c.p("de/p").exists(), !mover || e == Escolha::Pular);
                assert!(!arvore(&c.p("para")).iter().any(|n| n.contains("~vitral")));
                // Desfazer uma cópia nunca leva embora o que tomou o lugar de outro.
                if e == Escolha::Substituir && !mover { assert_eq!(r.criados, [c.p("para/p").join("so.txt")]) }
            }
        }
    }
    #[test] fn falhar_nao_estraga_nada() {
        let c = Chao::novo("falha"); let a = c.poe("de/p/preso.txt", "novo"); c.poe("de/p/solto.txt", "solto"); c.poe("para/p/preso.txt", "velho");
        let trava = preso(&a); let r = vai(outro_disco(&c.p("de/p"), &c.p("para/p")), Escolha::Substituir); drop(trava);
        assert_eq!(r.falhas.len(), 1); assert_eq!(r.falhas[0].motivo, "Está aberto em outro programa.");
        assert_eq!((c.le("para/p/preso.txt").as_str(), c.le("de/p/preso.txt").as_str(), c.le("para/p/solto.txt").as_str(), c.le("de/p/solto.txt").as_str()), ("velho", "novo", "solto", "<nada>"));
        // Agora quem está preso é o que seria substituído.
        let trava = preso(&c.p("para/p/preso.txt")); let r = vai(outro_disco(&c.p("de/p"), &c.p("para/p")), Escolha::Substituir); drop(trava);
        assert_eq!(r.falhas.len(), 1); assert_eq!((c.le("para/p/preso.txt").as_str(), c.le("de/p/preso.txt").as_str()), ("velho", "novo")); assert!(!arvore(&c.p("para")).iter().any(|n| n.contains("~vitral")));
    }
    #[test] fn cancelar_no_meio() {
        let c = Chao::novo("cancela"); fs::create_dir_all(c.p("de")).unwrap(); fs::write(c.p("de/grande.bin"), vec![7u8; 300 << 20]).unwrap(); c.poe("para/grande.bin", "velho");
        for (alvo, antes) in [("para/grande.bin", "velho"), ("para/novo.bin", "<nada>")] {
            let ctl = Controle::default(); let p = por_pares(&[(c.p("de/grande.bin"), c.p(alvo))], true, true);
            let r = thread::scope(|s| { s.spawn(|| { let t = std::time::Instant::now(); while ctl.bytes.load(Relaxed) == 0 && t.elapsed().as_secs() < 5 { thread::yield_now() } ctl.cancelada.store(true, Relaxed) }); fazer(p, Escolha::Substituir, &ctl) });
            assert_eq!((c.le(alvo).as_str(), fs::metadata(c.p("de/grande.bin")).unwrap().len(), r.falhas.len()), (antes, 300 << 20, 0)); assert!(!arvore(&c.p("para")).iter().any(|n| n.contains("~vitral")), "sobrou pedaço");
        }
    }
    #[test] fn atalho_de_pasta_nunca_e_seguido() {
        let c = Chao::novo("atalho"); c.poe("fora/valioso.txt", "valioso"); c.poe("de/p/a.txt", "a"); atalho(&c.p("de/p/porta"), &c.p("fora"));
        let r = vai(planejar(&[c.p("de/p")], &c.p("fora"), false), Escolha::Ambos); assert_eq!(r.falhas.len(), 1); assert_eq!(arvore(&c.p("fora/p")), ["a.txt=1"]);
        // Mover para outro disco: o atalho não vai, e fica onde estava.
        fs::create_dir_all(c.p("la")).unwrap(); let r = vai(outro_disco(&c.p("de/p"), &c.p("la/p")), Escolha::Ambos); assert_eq!((r.falhas.len(), c.le("de/p/porta/valioso.txt").as_str()), (1, "valioso"));
        // No mesmo disco ele anda junto, inteiro.
        let r = vai(planejar(&[c.p("de/p")], &c.p("la"), true), Escolha::Ambos); assert!(r.falhas.is_empty()); assert_eq!(c.le("la/p/porta/valioso.txt"), "valioso");
        assert!(apagar(&[c.p("la")], &Controle::default()).is_empty()); assert!(!c.p("la").exists()); assert_eq!(c.le("fora/valioso.txt"), "valioso");
    }
    #[test] fn o_mesmo_lugar_por_dois_caminhos() {
        let c = Chao::novo("mesmo"); c.poe("casa/p/unico.txt", "unico"); atalho(&c.p("porta"), &c.p("casa"));
        let p = planejar(&[c.p("casa/p")], &c.p("porta"), true); assert!(p.vazio() && p.falhas.is_empty()); vai(p, Escolha::Substituir); assert_eq!(c.le("casa/p/unico.txt"), "unico");
        // Mesmo que o plano deixe passar, a origem não é apagada.
        let r = vai(outro_disco(&c.p("casa/p"), &c.p("porta/p")), Escolha::Substituir); assert_eq!((c.le("casa/p/unico.txt").as_str(), r.falhas.len()), ("unico", 0));
        fs::create_dir_all(c.p("casa/p/dentro")).unwrap(); for onde in ["casa/p", "casa/p/dentro", "porta/p/dentro"] { let p = planejar(&[c.p("casa/p")], &c.p(onde), true); assert!(p.vazio() && p.falhas.len() == 1, "{onde}") }
        let r = vai(planejar(&[c.p("casa/p/unico.txt"), c.p("casa/p")], &c.p("casa/p"), false), Escolha::Ambos); assert_eq!((r.falhas.len(), c.le("casa/p/unico - Cópia.txt").as_str()), (1, "unico"));
    }
    #[test] fn nomes_livres() {
        let c = Chao::novo("nomes"); let n = |p: &Path, co, pa| nome_livre(p, co, pa).file_name().unwrap().to_string_lossy().into_owned(); let a = c.poe("foto.tar.gz", ""); let o = c.poe(".env", ""); let v = c.p("v1.2"); fs::create_dir(&v).unwrap();
        assert_eq!([n(&a, false, false), n(&a, true, false), n(&o, false, false), n(&v, false, true)], ["foto.tar (2).gz", "foto.tar - Cópia.gz", ".env (2)", "v1.2 (2)"]); c.poe("foto.tar - Cópia.gz", ""); assert_eq!(n(&a, true, false), "foto.tar - Cópia (2).gz");
    }
    #[test] fn ir_e_voltar() {
        let c = Chao::novo("volta"); c.poe("de/p/a.txt", "a"); c.poe("de/p/s/b.txt", "b"); c.poe("de/solto.txt", "s"); fs::create_dir_all(c.p("para")).unwrap(); let antes = arvore(&c.0);
        for outro in [false, true] { let r = vai(por_pares(&[(c.p("de/p"), c.p("para/p")), (c.p("de/solto.txt"), c.p("para/solto.txt"))], true, outro), Escolha::Ambos); assert_eq!((r.falhas.len(), arvore(&c.p("de")).len(), r.movidos.len()), (0, 0, 2)); let v: Vec<_> = r.movidos.into_iter().map(|(a, b)| (b, a)).collect(); assert!(vai(por_pares(&v, true, outro), Escolha::Pular).falhas.is_empty()); assert_eq!(arvore(&c.0), antes) }
    }
    #[test] fn tipo_trocado_nao_passa() { let c = Chao::novo("tipo"); c.poe("de/x/a.txt", "a"); c.poe("para/x", "arquivo"); let r = vai(planejar(&[c.p("de/x")], &c.p("para"), true), Escolha::Substituir); assert_eq!((r.falhas.len(), c.le("para/x").as_str(), c.le("de/x/a.txt").as_str()), (1, "arquivo", "a")); }
}
