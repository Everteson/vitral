//! A leitura rápida: com a aprovação da pessoa, um ajudante lê a tabela de nomes do disco em vez de andar de pasta em pasta.
//! O ajudante é o próprio Vitral, aberto como administrador só para isso. Ele não grava nada nem recebe ordens: manda os nomes por um cano e fecha. Quem monta a lista é o Vitral de sempre, sem permissão nenhuma.
use std::{collections::{HashMap, VecDeque}, fs::File, io::{self, BufReader, BufWriter, Read, Write}, os::windows::{fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::*}, Mutex}, thread, time::Instant};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, Pipes::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}}};
use super::{arvore::{Cabeca, Montagem, RAIZ}, diario::Diario, ntfs::{self, Achado, RAIZ_NTFS}, procura::entra, FORA};

const CHAVE: &str = "--ler-discos";
const CANO: &str = r"\\.\pipe\vitral-discos-";
// O que o ajudante manda.
const DISCO: u8 = 1;
const MARCAS: u8 = 2;
const NOME: u8 = 3;
const FIM: u8 = 4;
const ERRO: u8 = 5;

// ---------- o ajudante ----------
/// Fomos abertos só para ler os discos? Então lê, e quem chamou fecha.
pub fn sou_ajudante() -> bool {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_none_or(|x| x != CHAVE) { return false }
    if let [_, cano, discos] = a.as_slice() { if cano.starts_with(CANO) { let _ = ajudar(cano, discos); } }
    true
}
fn ajudar(cano: &str, discos: &str) -> io::Result<()> {
    // Quem está do outro lado não pode agir com a nossa permissão.
    let f = std::fs::OpenOptions::new().write(true).security_qos_flags(0).open(cano)?;
    let mut s = BufWriter::with_capacity(1 << 20, f);
    for d in discos.bytes().filter(|d| d.is_ascii_uppercase()) {
        s.write_all(&[DISCO, d])?;
        // Disco com problema não impede os outros. Cano fechado, sim: a pessoa desistiu.
        match std::fs::OpenOptions::new().read(true).share_mode(7).open(format!(r"\\.\{}:", d as char)).and_then(|mut v| mandar(&mut v, &mut s)) {
            Ok(()) => s.write_all(&[FIM])?,
            Err(e) => { let t = e.to_string(); let t = &t.as_bytes()[..t.len().min(300)]; s.write_all(&[ERRO])?; s.write_all(&(t.len() as u16).to_le_bytes())?; s.write_all(t)? }
        }
        s.flush()?;
    }
    s.flush()
}
fn mandar(v: &mut (impl io::Read + io::Seek), s: &mut impl Write) -> io::Result<()> {
    ntfs::ler(v, |a| match a {
        Achado::Marcas(n, m) => { s.write_all(&[MARCAS])?; s.write_all(&n.to_le_bytes())?; s.write_all(&[m]) }
        Achado::Nome { numero, dona, nome } => { let t = String::from_utf16_lossy(nome); s.write_all(&[NOME])?; s.write_all(&numero.to_le_bytes())?; s.write_all(&dona.to_le_bytes())?; s.write_all(&(t.len() as u16).to_le_bytes())?; s.write_all(t.as_bytes()) }
    })
}

// ---------- quem monta ----------
/// O que chegou de um disco, ainda sem ordem.
#[derive(Default)]
struct Chegou { marcas: Vec<u8>, nomes: Vec<(u32, u32, u32, u16)>, letras: Vec<u8> }
impl Chegou {
    /// De um disco só, até o fim dele. O texto do erro é o do ajudante.
    fn receber(c: &mut impl Read, conta: &AtomicU32) -> io::Result<std::result::Result<Self, String>> {
        let (mut x, mut b) = (Self::default(), [0u8; 10]);
        loop {
            c.read_exact(&mut b[..1])?;
            match b[0] {
                MARCAS => {
                    c.read_exact(&mut b[..5])?;
                    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
                    // Nenhum NTFS de casa chega a isto; um número maldoso pediria a memória toda.
                    if n >= 1 << 30 { return Err(io::ErrorKind::InvalidData.into()) }
                    if x.marcas.len() <= n { x.marcas.resize(n + 1, 0) }
                    x.marcas[n] |= b[4];
                }
                NOME => {
                    c.read_exact(&mut b)?;
                    let (n, dona, tam, i) = (u32::from_le_bytes(b[..4].try_into().unwrap()), u32::from_le_bytes(b[4..8].try_into().unwrap()), u16::from_le_bytes([b[8], b[9]]), x.letras.len());
                    if i > u32::MAX as usize - 65536 { return Err(io::ErrorKind::InvalidData.into()) }
                    x.letras.resize(i + tam as usize, 0);
                    c.read_exact(&mut x.letras[i..])?;
                    x.nomes.push((dona, n, i as u32, tam));
                    if x.nomes.len() % 4096 == 0 { conta.fetch_add(4096, Relaxed); }
                }
                FIM => return Ok(Ok(x)),
                ERRO => { c.read_exact(&mut b[..2])?; let mut t = vec![0; u16::from_le_bytes([b[0], b[1]]) as usize]; c.read_exact(&mut t)?; return Ok(Err(String::from_utf8_lossy(&t).into_owned())) }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
    }
    /// Da raiz para baixo. `posso` diz se a pessoa vê o que tem numa pasta: a tabela mostra tudo, até o que é de outra conta.
    fn montar(mut self, raiz: &str, posso: impl Fn(&str) -> bool) -> Montagem {
        self.nomes.sort_unstable();
        let mut m = Montagem::nova(raiz);
        let (mut fila, mut visto) = (VecDeque::from([(RAIZ_NTFS, RAIZ, Some(raiz.to_string()))]), vec![0u64; self.marcas.len() / 64 + 1]);
        while let Some((n, aqui, caminho)) = fila.pop_front() {
            let de = self.nomes.partition_point(|x| x.0 < n);
            let v: Vec<(u32, &str, u8)> = self.nomes[de..].iter().take_while(|x| x.0 == n)
                .map(|x| (x.1, std::str::from_utf8(&self.letras[x.2 as usize..][..x.3 as usize]).unwrap_or_default(), self.marcas.get(x.1 as usize).copied().unwrap_or(0)))
                .filter(|x| !x.1.is_empty() && !x.1.contains('\\') && (aqui != RAIZ || !FORA.iter().any(|f| f.eq_ignore_ascii_case(x.1)))).collect();
            if m.cheia() { break }
            let inicio = m.encher(aqui, v.iter().map(|x| (x.1, x.2)));
            for (i, (filho, nome, k)) in v.iter().enumerate() {
                let (casa, bit) = (*filho as usize / 64, 1u64 << (filho % 64));
                // Cada pasta uma vez: um disco com erro pode ter uma dentro dela mesma.
                if !entra(*k) || visto[casa] & bit != 0 { continue }
                visto[casa] |= bit;
                // Pasta fechada costuma ficar perto da raiz. Conferir todas seria andar o disco inteiro de novo.
                let c = caminho.as_ref().map(|c| format!("{c}\\{nome}"));
                if c.as_ref().is_some_and(|c| !posso(c)) { continue }
                fila.push_back((*filho, inicio + i as u32, c.filter(|c| c.matches('\\').count() < 3)));
            }
        }
        m
    }
}
fn posso(c: &str) -> bool {
    match unsafe { CreateFileW(&HSTRING::from(format!("{c}\\")), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) } {
        Ok(h) => { let _ = unsafe { CloseHandle(h) }; true }
        Err(e) => WIN32_ERROR::from_error(&e) != Some(ERROR_ACCESS_DENIED),
    }
}

// ---------- pedir ----------
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Andamento { /** Esperando a aprovação, ou lendo. */ andando: bool, disco: String, lidos: u32, /** Como terminou a última. */ recado: String }
static ANDAMENTO: Mutex<Andamento> = Mutex::new(Andamento { andando: false, disco: String::new(), lidos: 0, recado: String::new() });
static ANDANDO: AtomicBool = AtomicBool::new(false);
static LENDO: AtomicBool = AtomicBool::new(false);
static CONTA: AtomicU32 = AtomicU32::new(0);
/// Listas prontas, esperando quem cuida de cada disco vir buscar.
static ENTREGUES: Mutex<Option<HashMap<String, (Montagem, Cabeca)>>> = Mutex::new(None);
pub fn andamento() -> Andamento { Andamento { lidos: CONTA.load(Relaxed), ..ANDAMENTO.lock().unwrap().clone() } }
/// O ajudante está usando o disco: a leitura comum espera, para as duas não brigarem.
pub fn lendo() -> bool { LENDO.load(Relaxed) }
pub fn chegou(raiz: &str) -> bool { ENTREGUES.lock().unwrap().as_ref().is_some_and(|e| e.contains_key(raiz)) }
pub fn buscar(raiz: &str) -> Option<(Montagem, Cabeca)> { ENTREGUES.lock().unwrap().as_mut()?.remove(raiz) }
fn ntfs(raiz: &str) -> bool { let mut n = [0u16; 16]; unsafe { GetVolumeInformationW(&HSTRING::from(format!("{raiz}\\")), None, None, None, None, Some(&mut n)) }.is_ok() && String::from_utf16_lossy(&n).starts_with("NTFS\0") }

#[tauri::command(async)]
pub fn indice_rapido() -> std::result::Result<(), String> {
    if !super::LIGADO.load(Relaxed) { return Err("Ligue a busca no PC inteiro primeiro.".into()) }
    if ANDANDO.swap(true, SeqCst) { return Err("Já está lendo.".into()) }
    CONTA.store(0, Relaxed);
    *ANDAMENTO.lock().unwrap() = Andamento { andando: true, ..Default::default() };
    thread::spawn(|| {
        let r = pedir(&super::fixos().into_iter().filter(|r| ntfs(r)).collect::<Vec<_>>());
        LENDO.store(false, Relaxed);
        *ANDAMENTO.lock().unwrap() = Andamento { recado: r.unwrap_or_else(|e| e), ..Default::default() };
        ANDANDO.store(false, SeqCst);
        super::SINO.notify_all();
    });
    Ok(())
}
struct Alca(HANDLE);
impl Drop for Alca { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
unsafe impl Sync for Alca {}

/// Abre o ajudante. É aqui que o Windows mostra a tela de aprovação.
fn abrir(cano: &str, discos: &str) -> std::result::Result<Alca, String> {
    let (eu, com) = (HSTRING::from(std::env::current_exe().map_err(|e| e.to_string())?.as_os_str()), HSTRING::from(format!("{CHAVE} {cano} {discos}")));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: w!("runas"), lpFile: PCWSTR(eu.as_ptr()), lpParameters: PCWSTR(com.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); ShellExecuteExW(&mut i) }.map_err(|e| if WIN32_ERROR::from_error(&e) == Some(ERROR_CANCELLED) { "Não foi aprovado. Nada mudou.".into() } else { e.message() })?;
    Ok(Alca(i.hProcess))
}
fn pedir(discos: &[String]) -> std::result::Result<String, String> {
    if discos.is_empty() { return Err("Nenhum disco daqui usa NTFS.".into()) }
    let (nome, cano) = criar_cano()?;
    let ele = abrir(&nome, &discos.iter().map(|d| &d[..1]).collect::<String>())?;
    esperar(&cano, &nome, &ele)?;
    LENDO.store(true, Relaxed);
    receber_tudo(BufReader::with_capacity(1 << 20, cano), discos, |raiz, m, c| { ENTREGUES.lock().unwrap().get_or_insert_default().insert(raiz.into(), (m, c)); super::SINO.notify_all(); })
}
fn criar_cano() -> std::result::Result<(String, File), String> {
    let nome = format!("{CANO}{}-{:x}", std::process::id(), GUID::new().map_err(|e| e.message())?.to_u128());
    let cano = unsafe { CreateNamedPipeW(&HSTRING::from(&nome), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 1 << 20, 0, None) };
    if cano.is_invalid() { return Err(Error::from_thread().message()) }
    Ok((nome, unsafe { File::from_raw_handle(cano.0) }))
}
/// Até o ajudante ligar. Só ele serve: outro programa não pode mandar uma lista no lugar dele.
fn esperar(cano: &File, nome: &str, ele: &Alca) -> std::result::Result<(), String> {
    let (h, ligou) = (HANDLE(cano.as_raw_handle()), AtomicBool::new(false));
    thread::scope(|s| {
        // Se ele fechar antes de ligar, este toque acorda a espera, e o número não bate.
        s.spawn(|| while !ligou.load(Relaxed) { if unsafe { WaitForSingleObject(ele.0, 200) } != WAIT_TIMEOUT { let _ = std::fs::OpenOptions::new().write(true).open(nome); return } });
        let r = unsafe { ConnectNamedPipe(h, None) };
        ligou.store(true, Relaxed);
        r.or_else(|e| if matches!(WIN32_ERROR::from_error(&e), Some(ERROR_PIPE_CONNECTED | ERROR_NO_DATA)) { Ok(()) } else { Err(e.message()) })
    })?;
    let mut quem = 0;
    unsafe { GetNamedPipeClientProcessId(h, &mut quem) }.map_err(|e| e.message())?;
    if quem == 0 || quem != unsafe { GetProcessId(ele.0) } { return Err("O ajudante fechou antes de ler.".into()) }
    Ok(())
}
fn receber_tudo(mut c: impl Read, discos: &[String], mut pronta: impl FnMut(&str, Montagem, Cabeca)) -> std::result::Result<String, String> {
    let (mut bons, mut ruins, t) = (vec![], vec![], Instant::now());
    for raiz in discos {
        let mut b = [0; 2];
        c.read_exact(&mut b).map_err(|_| "A leitura parou no meio. A lista de antes continua.".to_string())?;
        if b != [DISCO, raiz.as_bytes()[0]] { return Err("O ajudante respondeu errado. A lista de antes continua.".into()) }
        ANDAMENTO.lock().unwrap().disco = raiz.clone();
        // Marcado antes de ler: o que mudar durante a leitura vem depois, pelo diário. E um pouco para trás, porque o Windows demora a gravar na tabela.
        let (id, usn) = Diario::abrir(raiz).and_then(|d| d.estado()).map_or((0, 0), |(id, de, ate)| (id, atras(de, ate)));
        let cabeca = Cabeca::nova(id, usn, super::serie(raiz));
        match Chegou::receber(&mut c, &CONTA).map_err(|_| "A leitura parou no meio. A lista de antes continua.".to_string())? {
            Ok(x) => {
                let m = x.montar(raiz, posso);
                let antes = super::DISCOS.read().unwrap().iter().find(|d| d.raiz == *raiz).map_or(0, |d| d.arvore.vivos());
                // Metade do que já se conhecia é sinal de leitura errada, e não de faxina.
                if m.quantos() < 2 || m.quantos() < antes / 2 { ruins.push(format!("{raiz} veio incompleto")) } else { pronta(raiz, m, cabeca); bons.push(raiz.clone()) }
            }
            Err(e) => ruins.push(format!("{raiz} {e}")),
        }
        if !super::LIGADO.load(Relaxed) { return Err("A busca foi desligada.".into()) }
    }
    let s = t.elapsed().as_secs_f32();
    let feito = if bons.is_empty() { String::new() } else { format!("{} em {} s.", bons.join(", "), if s < 10.0 { format!("{s:.1}").replace('.', ",") } else { format!("{s:.0}") }) };
    if ruins.is_empty() { Ok(format!("Pronto: {feito}")) } else { Ok(format!("{feito} Não deu: {}. A lista de antes continua.", ruins.join("; ")).trim().into()) }
}
/// Oito MB de diário para trás. Os registros nunca atravessam blocos de 4096, então um múltiplo dele é sempre um começo.
fn atras(de: i64, ate: i64) -> i64 { ((ate - (8 << 20)) & !4095).max(de) }

#[cfg(test)]
mod testes {
    use super::*;
    use super::super::{arvore::Arvore, procura, ntfs::testes::disco};
    fn todos(m: Montagem, nome: &str) -> Vec<String> { let p = std::env::temp_dir().join(format!("vitral-rapida-{}-{nome}", std::process::id())); m.gravar(&p, Cabeca::default()).unwrap(); let a = Arvore::abrir(&p).unwrap(); let mut v: Vec<String> = (1..a.total()).map(|i| format!("{}{}", a.caminho(i), if procura::entra(a.marcas(i)) { "\\" } else { "" })).collect(); v.sort(); drop(a); std::fs::remove_file(p).unwrap(); v }
    /// Do disco de mentira até a lista, passando pelo que o ajudante manda.
    #[test] fn do_disco_a_lista() {
        let mut b = vec![]; mandar(&mut io::Cursor::new(disco()), &mut b).unwrap(); let corte = b.len() / 2; assert!(Chegou::receber(&mut &b[..corte], &CONTA).is_err()); b.push(FIM);
        let le = || Chegou::receber(&mut b.as_slice(), &CONTA).unwrap().unwrap();
        // O atalho aparece, mas não se entra nele. A lixeira fica fora. O arquivo de dois nomes aparece nos dois lugares.
        assert_eq!(todos(le().montar("C:", |_| true), "a"), ["C:\\OneDrive\\", "C:\\Projetos\\", "C:\\Projetos\\ação.txt", "C:\\Projetos\\um.dll", "C:\\Windows\\", "C:\\Windows\\outro.dll", "C:\\Windows\\ultimo.exe", "C:\\atalho"]);
        assert_eq!(todos(le().montar("C:", |c| c != "C:\\Windows"), "b").len(), 6, "pasta que a pessoa não vê fica fechada");
    }
    #[test] fn pasta_dentro_dela_mesma_nao_trava() { let mut b = vec![]; for (n, d) in [(30u32, 5u32), (31, 30), (30, 31)] { b.extend([MARCAS]); b.extend(n.to_le_bytes()); b.push(1); b.extend([NOME]); b.extend(n.to_le_bytes()); b.extend(d.to_le_bytes()); b.extend([1, 0, b'a']) } b.push(FIM); assert_eq!(Chegou::receber(&mut b.as_slice(), &CONTA).unwrap().unwrap().montar("C:", |_| true).quantos(), 4); }
    #[test] fn erro_do_ajudante_e_lixo() { let mut b = vec![ERRO, 3, 0]; b.extend(b"nao"); assert_eq!(Chegou::receber(&mut b.as_slice(), &CONTA).unwrap().err().as_deref(), Some("nao")); assert!(Chegou::receber(&mut &[99u8, 0][..], &CONTA).is_err()); assert!(Chegou::receber(&mut &[MARCAS, 255, 255, 255, 255, 1][..], &CONTA).is_err()); assert!(Chegou::receber(&mut &[][..], &CONTA).is_err()); }
    /// O diário aceita voltar para o começo de um bloco, no disco de verdade.
    #[test] fn volta_no_diario() { let Some(mut d) = Diario::abrir("C:") else { return }; let (_, de, ate) = d.estado().unwrap(); d.usn = atras(de, ate); assert!(d.usn < ate || de == ate); assert!(d.ler().is_ok()); }
    /// O cano de verdade, com outro processo no lugar do ajudante.
    #[test] fn so_o_ajudante_serve() {
        let (nome, cano) = criar_cano().unwrap(); assert!(CreateNamed(&nome), "um segundo dono do mesmo nome é recusado");
        let eu = Alca(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, std::process::id()) }.unwrap()); let n = nome.clone();
        let t = thread::spawn(move || { let mut f = std::fs::OpenOptions::new().write(true).security_qos_flags(0).open(n).unwrap(); f.write_all(b"oi").unwrap(); }); esperar(&cano, &nome, &eu).unwrap(); let mut b = [0; 2]; (&cano).read_exact(&mut b).unwrap(); assert_eq!(&b, b"oi"); t.join().unwrap();
        // Um que fecha sem ligar não deixa a espera presa.
        let (nome, cano) = criar_cano().unwrap(); let mut p = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().unwrap(); let h = Alca(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, p.id()) }.unwrap()); p.wait().unwrap(); assert!(esperar(&cano, &nome, &h).is_err());
    }
    /// Compara duas listas do mesmo disco: `ANTES=... DEPOIS=... cargo test compara -- --ignored --nocapture`.
    #[test] #[ignore] fn compara() {
        let abre = |v: &str| Arvore::abrir(std::path::Path::new(&std::env::var(v).unwrap())).unwrap(); let (a, b) = (abre("ANTES"), abre("DEPOIS")); let t = |a: &Arvore| (1..a.total()).filter(|i| a.vivo(*i)).map(|i| (a.caminho(i), a.marcas(i))).collect::<HashMap<_, _>>(); let (x, y) = (t(&a), t(&b));
        let so = |x: &HashMap<String, u8>, y: &HashMap<String, u8>| { let mut v: Vec<&String> = x.keys().filter(|k| !y.contains_key(*k)).collect(); v.sort(); let mut p: HashMap<String, usize> = HashMap::new(); for c in &v { *p.entry(c.split('\\').take(4).collect::<Vec<_>>().join("\\")).or_default() += 1 } let mut p: Vec<_> = p.into_iter().collect(); p.sort_by_key(|x| std::cmp::Reverse(x.1)); p.truncate(12); (v.len(), p) };
        println!("antes {} depois {} | so antes {:?} | so depois {:?} | marcas diferentes {}", x.len(), y.len(), so(&x, &y), so(&y, &x), x.iter().filter(|(k, m)| y.get(*k).is_some_and(|n| n != *m)).count());
    }
    #[allow(non_snake_case)] fn CreateNamed(nome: &str) -> bool { unsafe { CreateNamedPipeW(&HSTRING::from(nome), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE, 1, 0, 0, 0, None) }.is_invalid() }
}
