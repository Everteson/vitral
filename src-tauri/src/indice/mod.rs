//! A busca no PC inteiro. Lê cada disco uma vez, guarda a lista, e depois só relê as pastas que o Windows disser que mudaram. Não precisa de administrador; com ele, a primeira leitura é mais rápida (`rapida.rs`).
mod arvore;
mod diario;
mod ntfs;
mod procura;
pub mod rapida;
use std::{collections::{HashMap, VecDeque}, fs, path::PathBuf, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Condvar, Mutex, OnceLock, RwLock}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::{core::HSTRING, Win32::{Storage::FileSystem::*, System::Threading::*}};
use crate::{acervo::pasta, config::Guardada, vigia};
use arvore::{Arvore, Cabeca, Montagem, APONTA, OCULTO, PASTA, RAIZ};
use diario::{Diario, Falta};

struct Disco { /** "C:" */ raiz: String, arvore: Arvore }
static DISCOS: RwLock<Vec<Disco>> = RwLock::new(vec![]);
static PASTA_DELE: OnceLock<PathBuf> = OnceLock::new();
static LIGADO: AtomicBool = AtomicBool::new(false);
/// Quantos já foram lidos no disco que está sendo lido agora.
static LIDOS: AtomicU32 = AtomicU32::new(0);
static LENDO: Mutex<String> = Mutex::new(String::new());
/// Quem quer a lista em dia chama, e cada disco diz até que chamada já atendeu.
#[derive(Default)]
struct Chamadas { vez: u64, atendidas: Option<HashMap<String, u64>> }
static CHAMADAS: Mutex<Chamadas> = Mutex::new(Chamadas { vez: 0, atendidas: None });
static SINO: Condvar = Condvar::new();
/// Diz que atendeu até `vez`, e dorme até a próxima chamada ou a hora de olhar de novo.
fn proxima(raiz: &str, vez: u64) -> u64 {
    let mut c = CHAMADAS.lock().unwrap();
    c.atendidas.get_or_insert_default().insert(raiz.into(), vez);
    SINO.notify_all();
    SINO.wait_timeout_while(c, Duration::from_millis(1500), |c| c.vez == vez && !rapida::chegou(raiz)).unwrap().0.vez
}
/// Espera entrar na lista o que acabou de mudar, para uma busca não esquecer o arquivo que a pessoa renomeou agora. Nunca mais que meio segundo.
fn em_dia(caminho: &str) {
    let discos: Vec<String> = DISCOS.read().unwrap().iter().map(|d| d.raiz.clone()).filter(|r| caminho.is_empty() || caminho.get(..2).is_some_and(|c| c.eq_ignore_ascii_case(r))).collect();
    let mut c = CHAMADAS.lock().unwrap();
    c.vez += 1;
    let minha = c.vez;
    SINO.notify_all();
    let _c = SINO.wait_timeout_while(c, Duration::from_millis(500), |c| discos.iter().any(|d| c.atendidas.as_ref().and_then(|a| a.get(d)).is_none_or(|v| *v < minha))).unwrap();
}
/// Lixeira e guardados do sistema não são de ninguém procurar.
const FORA: [&str; 3] = ["$Recycle.Bin", "System Volume Information", "$WinREAgent"];

pub fn iniciar(app: AppHandle) {
    let Ok(p) = app.path().app_local_data_dir().map(|p| p.join("indice")) else { return };
    let _ = PASTA_DELE.set(p.clone());
    thread::spawn(move || {
        let mut vigias: HashMap<String, thread::JoinHandle<()>> = HashMap::new();
        let (mut estava, ligado) = (true, || { let l = app.state::<Guardada>().ler().indice.ligado; LIGADO.store(l, Relaxed); l });
        loop {
            let quer = ligado();
            if std::mem::replace(&mut estava, quer) && !quer {
                // Desligou: some com tudo, inclusive o arquivo.
                for (_, v) in vigias.drain() { let _ = v.join(); }
                DISCOS.write().unwrap().clear();
                let _ = fs::remove_dir_all(&p);
            }
            if quer {
                let _ = fs::create_dir_all(&p);
                vigias.retain(|_, v| !v.is_finished());
                // Um disco de cada vez: dois juntos no mesmo aparelho só atrapalham um ao outro.
                for raiz in fixos() { if !vigias.contains_key(&raiz) { let (r, abre) = (raiz.clone(), std::sync::mpsc::channel()); let sinal = abre.0; vigias.insert(raiz, thread::spawn(move || cuidar(&r, move || { let _ = sinal.send(()); }))); while abre.1.recv_timeout(Duration::from_secs(1)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) { if !ligado() { break } } } }
            }
            thread::sleep(Duration::from_secs(if quer { 20 } else { 2 }));
        }
    });
}
fn fixos() -> Vec<String> {
    let m = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| m >> i & 1 == 1).map(|i| format!("{}:", (b'A' + i) as char)).filter(|r| unsafe { GetDriveTypeW(&HSTRING::from(format!("{r}\\"))) } == 3).collect()
}
/// Disco de prato: várias leituras ao mesmo tempo fazem a agulha pular de um lado para o outro, e sai mais devagar.
fn de_prato(raiz: &str) -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::{Ioctl::*, IO::DeviceIoControl}};
    unsafe {
        let Ok(h) = CreateFileW(&HSTRING::from(format!("\\\\.\\{raiz}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        let (q, mut r, mut n) = (STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() }, DEVICE_SEEK_PENALTY_DESCRIPTOR::default(), 0);
        let f = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(&mut r as *mut _ as _), size_of_val(&r) as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        f.is_ok() && r.IncursSeekPenalty
    }
}
fn serie(raiz: &str) -> u32 { let mut s = 0; let _ = unsafe { GetVolumeInformationW(&HSTRING::from(format!("{raiz}\\")), None, Some(&mut s), None, None, None) }; s }
fn nome_novo(raiz: &str) -> PathBuf {
    static CONTA: AtomicU64 = AtomicU64::new(0);
    PASTA_DELE.get().unwrap().join(format!("{}-{:x}-{}.lista", &raiz[..1], std::process::id(), CONTA.fetch_add(1, Relaxed)))
}
fn dele(raiz: &str) -> Vec<PathBuf> { fs::read_dir(PASTA_DELE.get().unwrap()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{}-", &raiz[..1])))).collect() }

/// A vida de um disco: abre a lista guardada ou lê tudo, e depois acompanha. `pronto` avisa que já dá para usar.
fn cuidar(raiz: &str, pronto: impl Fn()) {
    let mut d = Diario::abrir(raiz);
    let ser = serie(raiz);
    let mut melhor: Option<Arvore> = None;
    for p in dele(raiz) {
        // A mais nova que abrir. As outras são de uma vez que não terminou.
        match Arvore::abrir(&p) {
            Ok(a) if a.cabeca.serie == ser && d.as_ref().map_or(0, |d| d.id) == a.cabeca.diario && melhor.as_ref().is_none_or(|m| a.cabeca.usn > m.cabeca.usn) => { if let Some(v) = melhor.replace(a) { apagar(v) } }
            Ok(a) => apagar(a),
            Err(_) => { let _ = fs::remove_file(p); }
        }
    }
    let mut demorou = Duration::ZERO;
    let tinha = melhor.is_some();
    match melhor {
        Some(a) => { if let Some(d) = &mut d { d.usn = a.cabeca.usn } por(raiz, a) }
        None => match ler_tudo(raiz, &mut d, ser) { Some(t) => demorou = t, None => return pronto() },
    }
    pronto();
    // Sem diário não há como saber o que mudou com o Vitral fechado: lê de novo, já podendo usar a de antes.
    if tinha && d.is_none() { demorou = ler_tudo(raiz, &mut d, ser).unwrap_or_default() }
    let (mut espera, mut leitura): (HashMap<u64, (u32, Instant)>, Instant) = (HashMap::new(), Instant::now());
    let mut fila: std::collections::HashSet<u64> = Default::default();
    let mut vez = CHAMADAS.lock().unwrap().vez;
    while LIGADO.load(Relaxed) {
        let nova = proxima(raiz, vez);
        let chamada = nova != vez;
        vez = nova;
        if let Some((m, c)) = rapida::buscar(raiz) { if let Some(d) = &mut d { d.usn = c.usn } fila.clear(); espera.clear(); trocar(raiz, m, c); leitura = Instant::now(); continue }
        // Em jogo, o disco é do jogo. O diário guarda, e a gente alcança depois.
        if vigia::coberta() { continue }
        let Some(diario) = &mut d else {
            if leitura.elapsed() > Duration::from_secs(600).max(demorou * 200) { demorou = ler_tudo(raiz, &mut None, ser).unwrap_or(demorou); leitura = Instant::now() }
            continue;
        };
        match diario.ler() {
            Ok(v) => fila.extend(v),
            Err(Falta::Perdeu) => { d = Diario::abrir(raiz); fila.clear(); if ler_tudo(raiz, &mut d, ser).is_none() { return } leitura = Instant::now(); continue }
            // O disco saiu, ou está saindo.
            Err(Falta::Erro) => { if serie(raiz) != ser { break } continue }
        }
        // Pasta que muda sem parar, como a de um navegador, espera cada vez mais, até dois minutos.
        let agora = Instant::now();
        let mut agora_sim: Vec<u64> = fila.iter().copied().filter(|n| chamada || espera.get(n).is_none_or(|(k, t)| agora.duration_since(*t) > Duration::from_secs((1u64 << (*k).min(7)).min(120) - 1))).collect();
        // As sossegadas primeiro: é nelas que a pessoa mexe.
        agora_sim.sort_by_key(|n| espera.get(n).map_or(0, |e| e.0));
        for n in &agora_sim {
            fila.remove(n);
            let e = espera.entry(*n).or_insert((0, agora));
            *e = (if agora.duration_since(e.1) < Duration::from_secs(300) { e.0 + 1 } else { 0 }, agora);
            if let Some(c) = diario.onde(*n) { reler(raiz, &c) }
            if !LIGADO.load(Relaxed) { break }
        }
        if espera.len() > 20_000 { espera.retain(|_, (_, t)| agora.duration_since(*t) < Duration::from_secs(300)) }
        // Guarda de novo antes de o diário esquecer onde paramos, ou quando o pedaço por cima ficou grande.
        let guarda = { let v = DISCOS.read().unwrap(); v.iter().find(|x| x.raiz == raiz).map(|x| (x.arvore.mudou(), x.arvore.cabeca.usn)) };
        if let (Some((mudou, usn)), Some((id, de, ate))) = (guarda, diario.estado()) { if fila.is_empty() && mudou > 0 && (diario.usn - usn > (ate - de) / 2 || mudou > 150_000) { guardar(raiz, Cabeca::nova(id, diario.usn, ser)) } }
    }
    tirar(raiz);
}
fn apagar(a: Arvore) { let p = a.arquivo().to_path_buf(); drop(a); let _ = fs::remove_file(p); }
fn por(raiz: &str, a: Arvore) {
    let velha = { let mut v = DISCOS.write().unwrap(); let velha = v.iter().position(|d| d.raiz == raiz).map(|n| v.remove(n)); v.push(Disco { raiz: raiz.into(), arvore: a }); v.sort_by(|a, b| a.raiz.cmp(&b.raiz)); velha };
    if let Some(d) = velha { apagar(d.arvore) }
}
/// O arquivo fica: serve de começo da próxima vez.
fn tirar(raiz: &str) { DISCOS.write().unwrap().retain(|d| d.raiz != raiz) }
fn guardar(raiz: &str, c: Cabeca) {
    let m = { let v = DISCOS.read().unwrap(); let Some(d) = v.iter().find(|d| d.raiz == raiz) else { return }; d.arvore.refazer() };
    trocar(raiz, m, c);
}
fn marcas(i: &pasta::Item) -> u8 { (if i.pasta() { PASTA } else { 0 }) | (if i.atr & FILE_ATTRIBUTE_HIDDEN.0 != 0 { OCULTO } else { 0 }) | (if i.aponta() { APONTA } else { 0 }) }
fn nomes(caminho: &str) -> windows::core::Result<Vec<(String, u8)>> { Ok(pasta::varrer(caminho, |_| true)?.into_iter().map(|i| (String::from_utf16_lossy(&i.nome), marcas(&i))).filter(|(n, _)| caminho.len() > 3 || !FORA.iter().any(|f| f.eq_ignore_ascii_case(n))).collect()) }

/// O disco inteiro. Com o diário marcado antes de começar, o que mudar no meio entra depois.
fn ler_tudo(raiz: &str, d: &mut Option<Diario>, ser: u32) -> Option<Duration> {
    let (t, c) = (Instant::now(), Cabeca::nova(d.as_ref().map_or(0, |d| d.id), d.as_ref().and_then(|d| d.estado()).map_or(0, |e| e.2), ser));
    if let Some(d) = d { d.usn = c.usn }
    LIDOS.store(0, Relaxed);
    *LENDO.lock().unwrap() = raiz.into();
    let m = andar(raiz);
    LENDO.lock().unwrap().clear();
    // A leitura rápida chegou antes: fica a dela.
    let (m, c) = match rapida::buscar(raiz) { Some((m, c)) => { if let Some(d) = d { d.usn = c.usn } (m, c) } None => (m?, c) };
    trocar(raiz, m, c).then(|| t.elapsed())
}
/// Grava a lista nova, e só então larga a de antes.
fn trocar(raiz: &str, m: Montagem, c: Cabeca) -> bool {
    let p = nome_novo(raiz);
    match m.gravar(&p, c).and_then(|_| Arvore::abrir(&p)) { Ok(a) => { por(raiz, a); true } Err(e) => { eprintln!("indice: {e}"); let _ = fs::remove_file(p); false } }
}
fn andar(raiz: &str) -> Option<Montagem> {
    struct Fila { pastas: VecDeque<(u32, String)>, ocupadas: usize }
    let (m, fila, sino, parou) = (Mutex::new(Montagem::nova(raiz)), Mutex::new(Fila { pastas: [(RAIZ, format!("{raiz}\\"))].into(), ocupadas: 0 }), Condvar::new(), AtomicBool::new(false));
    thread::scope(|s| for _ in 0..if de_prato(raiz) { 2 } else { thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 6) } {
        s.spawn(|| {
            // Quem está usando o PC vem primeiro.
            unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST); }
            loop {
                let (id, aqui) = {
                    let mut f = fila.lock().unwrap();
                    loop {
                        if !LIGADO.load(Relaxed) || parou.load(Relaxed) || rapida::chegou(raiz) { parou.store(true, Relaxed); f.pastas.clear() }
                        if let Some(p) = f.pastas.pop_back() { f.ocupadas += 1; break p }
                        if f.ocupadas == 0 { sino.notify_all(); return }
                        f = sino.wait(f).unwrap();
                    }
                };
                while (vigia::coberta() || rapida::lendo()) && LIGADO.load(Relaxed) && !rapida::chegou(raiz) { thread::sleep(Duration::from_millis(500)) }
                let v = nomes(&aqui).unwrap_or_default();
                let inicio = { let mut m = m.lock().unwrap(); if m.cheia() { parou.store(true, Relaxed) } let i = m.encher(id, v.iter().map(|(n, k)| (n.as_str(), *k))); LIDOS.store(m.quantos() as u32, Relaxed); i };
                let base = aqui.trim_end_matches('\\');
                let mais: Vec<(u32, String)> = v.iter().enumerate().filter(|(_, (_, k))| procura::entra(*k)).map(|(n, (nome, _))| (inicio + n as u32, format!("{base}\\{nome}"))).collect();
                let mut f = fila.lock().unwrap();
                f.ocupadas -= 1; f.pastas.extend(mais);
                sino.notify_all();
            }
        });
    });
    (!parou.load(Relaxed)).then(|| m.into_inner().unwrap())
}
/// Uma pasta mudou. As que nasceram dentro dela são lidas também.
fn reler(raiz: &str, caminho: &str) {
    let mut fila = vec![caminho.to_string()];
    while let Some(c) = fila.pop() {
        if !c.get(..2).is_some_and(|r| r.eq_ignore_ascii_case(raiz)) { continue }
        // Sumiu nesse meio tempo: quem conta é a pasta de cima.
        let Ok(v) = nomes(&if c.len() == 2 { format!("{c}\\") } else { c.clone() }) else { continue };
        let mut t = DISCOS.write().unwrap();
        let Some(a) = t.iter_mut().find(|d| d.raiz == raiz).map(|d| &mut d.arvore) else { return };
        let Some(i) = a.achar(&c[2..]) else { continue };
        // Pasta que é atalho para outra fica fechada aqui também.
        if !procura::entra(a.marcas(i)) { continue }
        fila.extend(a.conferir(i, &v).into_iter().map(|n| format!("{}\\{n}", c.trim_end_matches('\\'))));
    }
}

// ---------- perguntar ----------
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Estado { ligado: bool, /** Os discos que já dá para procurar, e quantos itens cada um tem. */ prontos: Vec<(String, usize)>, /** O que está sendo lido pela primeira vez. */ lendo: String, lidos: u32, /** A leitura com permissão de administrador. */ rapida: rapida::Andamento }
#[tauri::command(async)]
pub fn indice_estado() -> Estado { Estado { ligado: LIGADO.load(Relaxed), prontos: DISCOS.read().unwrap().iter().map(|d| (d.raiz.clone(), d.arvore.vivos())).collect(), lendo: LENDO.lock().unwrap().clone(), lidos: LIDOS.load(Relaxed), rapida: rapida::andamento() } }
/// Todos os discos já foram lidos?
pub fn pronto() -> bool { LIGADO.load(Relaxed) && LENDO.lock().unwrap().is_empty() && !DISCOS.read().unwrap().is_empty() }
/// Os mais parecidos do PC inteiro. Palavra que não está no nome pode estar no caminho: "vitral mod.rs".
pub fn procurar(texto: &str, maximo: usize) -> Vec<String> {
    let Some(p) = procura::Pedido::de(texto) else { return vec![] };
    let (d, parar) = (DISCOS.read().unwrap(), AtomicBool::new(false));
    let mut v: Vec<(i32, usize, u32)> = d.iter().enumerate().flat_map(|(n, x)| procura::procurar(&x.arvore, &p, &procura::Regra { dentro: RAIZ, so_nome: false, ocultos: false, maximo, parar: &parar }).0.into_iter().map(move |(nota, i)| (nota, n, i))).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.truncate(maximo);
    v.into_iter().map(|(_, n, i)| d[n].arvore.caminho(i)).collect()
}
/// O que tem dentro de uma pasta, com o caminho contado a partir dela. Vazia é o PC inteiro. Nada se esse disco não está na lista.
pub fn dentro_de(caminho: &str, texto: &str, ocultos: bool, maximo: usize, parar: &AtomicBool) -> Option<(Vec<String>, bool)> {
    let p = procura::Pedido::de(texto)?;
    if LIGADO.load(Relaxed) { em_dia(caminho) }
    let d = DISCOS.read().unwrap();
    if caminho.is_empty() { if d.is_empty() { return None } } else if !d.iter().any(|d| caminho.get(..2).is_some_and(|r| r.eq_ignore_ascii_case(&d.raiz))) { return None }
    let (mut v, mut cortou) = (vec![], false);
    for x in d.iter().filter(|d| caminho.is_empty() || d.raiz.eq_ignore_ascii_case(&caminho[..2])) {
        let raiz = if caminho.is_empty() { RAIZ } else { x.arvore.achar(&caminho[2..])? };
        let (a, mais) = procura::procurar(&x.arvore, &p, &procura::Regra { dentro: raiz, so_nome: true, ocultos, maximo, parar });
        let corta = if caminho.is_empty() { 0 } else { x.arvore.caminho(raiz).len() + 1 };
        cortou |= mais;
        v.extend(a.into_iter().map(|(nota, i)| (nota, x.arvore.caminho(i)[corta..].to_string())));
    }
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    cortou |= v.len() > maximo;
    v.truncate(maximo);
    Some((v.into_iter().map(|x| x.1).collect(), cortou))
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Um disco inteiro de mentira não dá: usa o de verdade, mas só uma pasta de teste entra na lista.
    #[test] fn acompanha_o_que_muda() {
        let p = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("vitral-acompanha-{}", std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir_all(p.join("a\\b")).unwrap(); fs::write(p.join("a\\b\\velho-zzq.txt"), "x").unwrap();
        let c = p.to_string_lossy().trim_start_matches("\\\\?\\").to_string(); let arq = std::env::temp_dir().join(format!("vitral-acompanha-{}.lista", std::process::id())); let mut m = Montagem::nova(&c); m.encher(RAIZ, std::iter::empty()); m.gravar(&arq, Cabeca::default()).unwrap();
        // A raiz da lista é a pasta de teste, então o caminho dela vale como letra do disco.
        let mut a = Arvore::abrir(&arq).unwrap(); let ler = |a: &mut Arvore| { let mut f = vec![String::new()]; while let Some(x) = f.pop() { let Ok(v) = nomes(&format!("{c}\\{x}")) else { continue }; let i = a.achar(&x).unwrap(); for (n, k) in &v { if procura::entra(*k) { f.push(if x.is_empty() { n.clone() } else { format!("{x}\\{n}") }) } } a.conferir(i, &v); } }; ler(&mut a);
        let achar = |a: &Arvore, t: &str| { let parar = AtomicBool::new(false); let mut v: Vec<String> = procura::procurar(a, &procura::Pedido::de(t).unwrap(), &procura::Regra { dentro: RAIZ, so_nome: true, ocultos: true, maximo: 9, parar: &parar }).0.into_iter().map(|(_, i)| a.caminho(i)[c.len() + 1..].to_string()).collect(); v.sort(); v };
        assert_eq!(achar(&a, "zzq"), ["a\\b\\velho-zzq.txt"]); fs::rename(p.join("a\\b"), p.join("a\\c")).unwrap(); fs::write(p.join("a\\c\\novo-zzq.txt"), "x").unwrap(); fs::write(p.join("solto-zzq.txt"), "x").unwrap(); ler(&mut a); assert_eq!(achar(&a, "zzq"), ["a\\c\\novo-zzq.txt", "a\\c\\velho-zzq.txt", "solto-zzq.txt"]); assert!(achar(&a, "b").iter().all(|n| n != "a\\b")); let q = a.arquivo().to_path_buf(); drop(a); fs::remove_file(q).unwrap(); fs::remove_dir_all(p).unwrap();
    }
}
