//! Quem está rodando e quanto pesa. Uma chamada só ao Windows traz todos, sem abrir nenhum e sem administrador.
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex}, thread, time::Instant};
use serde::Serialize;
use windows::{Win32::{Foundation::*, System::{Services::*, Threading::*}, UI::WindowsAndMessaging::IsHungAppWindow}};
use crate::{apps, dock};

pub use super::cru::*;

// ---------- nomes ----------
type Fichas = HashMap<(u32, i64), Option<Arc<str>>>;
/// O arquivo de um processo não muda enquanto ele vive: pergunta uma vez.
static FICHAS: Mutex<Option<Fichas>> = Mutex::new(None);
/// O nome bonito de cada programa. Ler custa, então quem lê é outra thread, e até lá vale o nome do arquivo.
static NOMES: Mutex<Option<HashMap<Arc<str>, Option<String>>>> = Mutex::new(None);
const DO_WINDOWS: [(&str, &str); 16] = [("svchost.exe", "Serviços do Windows"), ("System", "Núcleo do Windows"), ("dwm.exe", "Desenho das janelas (DWM)"), ("Memory Compression", "Memória comprimida"), ("Secure System", "Sistema protegido"), ("Registry", "Registro do Windows"), ("lsass.exe", "Contas e senhas (LSASS)"), ("csrss.exe", "Sessão do Windows (CSRSS)"), ("smss.exe", "Início das sessões (SMSS)"), ("wininit.exe", "Início do Windows"), ("winlogon.exe", "Entrada do Windows"), ("services.exe", "Chefe dos serviços"), ("MsMpEng.exe", "Antivírus do Windows (Defender)"), ("SearchIndexer.exe", "Busca do Windows"), ("spoolsv.exe", "Impressoras"), ("explorer.exe", "Explorador do Windows")];
fn nome_bonito(exe: Option<&Arc<str>>, arquivo: &str) -> String {
    let curto = || arquivo.strip_suffix(".exe").or_else(|| arquivo.strip_suffix(".EXE")).unwrap_or(arquivo).to_string();
    // Estes não deixam ler o arquivo, e o nome deles não diz nada.
    if let Some((_, n)) = DO_WINDOWS.iter().find(|(a, _)| arquivo.eq_ignore_ascii_case(a)) { return n.to_string() }
    let Some(e) = exe else { return curto() };
    NOMES.lock().unwrap().get_or_insert_default().entry(e.clone()).or_default().clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(curto)
}
fn buscar_nomes() {
    static ANDANDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    let faltam: Vec<Arc<str>> = NOMES.lock().unwrap().get_or_insert_default().iter().filter(|(_, n)| n.is_none()).map(|(e, _)| e.clone()).collect();
    if faltam.is_empty() || ANDANDO.swap(true, SeqCst) { return }
    thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        for e in faltam { let n = apps::do_arquivo(&e).nome; NOMES.lock().unwrap().get_or_insert_default().insert(e, Some(n)); }
        ANDANDO.store(false, SeqCst);
    });
}

// ---------- quem é de quem ----------
/// Abrem programas dos outros. O que nasce deles não é parte deles.
const PORTEIROS: [&str; 14] = ["explorer.exe", "services.exe", "svchost.exe", "wininit.exe", "winlogon.exe", "csrss.exe", "smss.exe", "userinit.exe", "sihost.exe", "taskhostw.exe", "runtimebroker.exe", "dllhost.exe", "system", "vitral.exe"];
const NAVEGADOR_DOS_OUTROS: &str = "msedgewebview2.exe";
pub struct Parente<'a> { pub pid: u32, pub pai: u32, pub criado: i64, pub nome: &'a str, pub janela: bool }
/// Para cada um, a posição do dono do grupo: o ajudante do Chrome é do Chrome, e o jogo que o Steam abriu é só dele.
pub fn donos(v: &[Parente]) -> Vec<usize> {
    let onde: HashMap<u32, usize> = v.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
    let nome: Vec<String> = v.iter().map(|p| p.nome.to_lowercase()).collect();
    let pai = |i: usize| -> Option<usize> {
        let p = &v[i];
        // O Windows reaproveita os números: pai que nasceu depois é outro processo.
        let k = *onde.get(&p.pai).filter(|k| **k != i && v[**k].criado <= p.criado)?;
        if nome[k] == nome[i] || nome[i] == NAVEGADOR_DOS_OUTROS { return Some(k) }
        (!PORTEIROS.contains(&nome[k].as_str()) && !p.janela).then_some(k)
    };
    (0..v.len()).map(|i| { let mut n = i; for _ in 0..32 { match pai(n) { Some(k) => n = k, None => break } } n }).collect()
}
/// Os serviços dentro de cada processo: é o que diz para que serve um `svchost`.
fn servicos() -> HashMap<u32, Vec<String>> {
    let mut v: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let Ok(g) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return v };
        let (mut falta, mut n) = (0u32, 0u32);
        let _ = EnumServicesStatusExW(g, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, None, &mut falta, &mut n, None, None);
        let mut b = vec![0u64; falta as usize / 8 + 1024];
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
        if EnumServicesStatusExW(g, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, Some(bytes), &mut falta, &mut n, None, None).is_ok() {
            for s in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) { v.entry(s.ServiceStatusProcess.dwProcessId).or_default().push(s.lpDisplayName.to_string().unwrap_or_default()) }
        }
        let _ = CloseServiceHandle(g);
    }
    v
}

// ---------- a medida ----------
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Um {
    pub pid: u32, pub pai: u32, pub criado: i64, pub arquivo: String, pub nome: String, /** Do PC todo, de 0 a 100. */ pub cpu: f32, pub mem: u64, /** Bytes por segundo, somando disco, rede e conversa entre programas. */ pub es: u64, pub gpu: f32,
    pub alcas: u32, pub threads: u32, pub suspenso: bool, pub grupo: usize, /** Só quando não é o do grupo. */ #[serde(skip_serializing_if = "Option::is_none")] pub exe: Option<Arc<str>>, #[serde(skip_serializing_if = "Vec::is_empty")] pub servicos: Vec<String>, #[serde(skip_serializing_if = "Vec::is_empty")] pub janelas: Vec<String>, /** Há quantos segundos não responde. */ #[serde(skip_serializing_if = "Option::is_none")] pub travado: Option<u64>,
}
#[derive(Serialize, Clone, Debug)]
pub struct Grupo { pub chave: String, pub nome: String, /** O arquivo, para o ícone. */ pub exe: String, /** "app", "fundo" ou "windows". */ pub tipo: &'static str }
#[derive(Default)]
pub struct Medidor { antes: HashMap<(u32, i64), (i64, u64)>, quando: Option<Instant>, travados: HashMap<isize, Instant>, servicos: HashMap<u32, Vec<String>>, hospedeiros: Vec<u32> }

pub fn nucleos() -> u32 { static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *N.get_or_init(|| unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1)) }

impl Medidor {
    /// `de_olho` lê também janelas, travados e serviços. O histórico não precisa deles.
    pub fn medir(&mut self, gpu: &HashMap<u32, f32>, de_olho: bool) -> (Vec<Um>, Vec<Grupo>) {
        let lidos = todos();
        let passou = self.quando.replace(Instant::now()).map(|q| q.elapsed().as_secs_f64()).filter(|s| *s > 0.05);
        let janelas = if de_olho { dock::janelas_e_donos() } else { vec![] };
        let com_janela: HashSet<u32> = janelas.iter().map(|j| j.0).collect();
        self.travados.retain(|h, _| janelas.iter().any(|j| j.1 == *h));
        let mut deles: HashMap<u32, (Vec<String>, Option<u64>)> = HashMap::new();
        for (pid, h, titulo) in janelas {
            let e = deles.entry(pid).or_default();
            if unsafe { IsHungAppWindow(HWND(h as _)) }.as_bool() { let s = self.travados.entry(h).or_insert_with(Instant::now).elapsed().as_secs(); e.1 = Some(e.1.unwrap_or(0).max(s)) } else { self.travados.remove(&h); }
            e.0.push(titulo);
        }
        if de_olho {
            let h: Vec<u32> = lidos.iter().filter(|p| p.sessao == 0).map(|p| p.pid).collect();
            if h != self.hospedeiros { self.servicos = servicos(); self.hospedeiros = h }
        }
        let exes: Vec<Option<Arc<str>>> = {
            let mut f = FICHAS.lock().unwrap();
            let f = f.get_or_insert_default();
            if f.len() > lidos.len() * 2 { let vivos: HashSet<_> = lidos.iter().map(|p| (p.pid, p.criado)).collect(); f.retain(|k, _| vivos.contains(k)) }
            lidos.iter().map(|p| f.entry((p.pid, p.criado)).or_insert_with(|| exe_de(p.pid).map(Arc::from)).clone()).collect()
        };
        let dono = donos(&lidos.iter().map(|p| Parente { pid: p.pid, pai: p.pai, criado: p.criado, nome: &p.nome, janela: com_janela.contains(&p.pid) }).collect::<Vec<_>>());
        let (mut grupos, mut qual): (Vec<Grupo>, HashMap<String, usize>) = (vec![], HashMap::new());
        let mut ums = Vec::with_capacity(lidos.len());
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
        for (i, p) in lidos.iter().enumerate() {
            let d = dono[i];
            let chave = lidos[d].nome.to_lowercase();
            let g = *qual.entry(chave.clone()).or_insert_with(|| {
                let exe = exes[d].as_deref().unwrap_or("").to_string();
                let tipo = if lidos[d].sessao == 0 || exe.is_empty() || exe.to_lowercase().starts_with(&windows) { "windows" } else { "fundo" };
                grupos.push(Grupo { chave, nome: nome_bonito(exes[d].as_ref(), &lidos[d].nome), exe, tipo });
                grupos.len() - 1
            });
            if com_janela.contains(&p.pid) { grupos[g].tipo = "app" }
            let antes = self.antes.get(&(p.pid, p.criado));
            let (cpu, es) = match (antes, passou) { (Some((t, e)), Some(s)) => ((p.tempo - t).max(0) as f64 / 1e7 / s / nucleos() as f64 * 100.0, p.es.saturating_sub(*e) as f64 / s), _ => (0.0, 0.0) };
            let (titulos, travado) = deles.remove(&p.pid).unwrap_or_default();
            ums.push(Um { pid: p.pid, pai: p.pai, criado: p.criado, nome: nome_bonito(exes[i].as_ref(), &p.nome), arquivo: p.nome.clone(), cpu: cpu.min(100.0) as f32, mem: p.mem, es: es as u64, gpu: gpu.get(&p.pid).copied().unwrap_or(0.0), alcas: p.alcas, threads: p.threads, suspenso: p.suspenso, grupo: g, exe: Some(exes[i].clone().unwrap_or_else(|| Arc::from(""))).filter(|e| **e != *grupos[g].exe), servicos: self.servicos.get(&p.pid).cloned().unwrap_or_default(), janelas: titulos, travado });
        }
        self.antes = lidos.iter().map(|p| ((p.pid, p.criado), (p.tempo, p.es))).collect();
        buscar_nomes();
        (ums, grupos)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn p(pid: u32, pai: u32, nome: &str, janela: bool) -> Parente<'_> { Parente { pid, pai, criado: pid as i64, nome, janela } }
    #[test] fn cada_ajudante_com_o_seu_app() {
        let v = [p(1, 0, "explorer.exe", false), p(2, 1, "chrome.exe", true), p(3, 2, "chrome.exe", false), p(4, 3, "crashpad.exe", false), p(5, 1, "steam.exe", true), p(6, 5, "jogo.exe", true), p(7, 5, "steamwebhelper.exe", false), p(8, 1, "vitral.exe", false), p(9, 8, "msedgewebview2.exe", false), p(10, 8, "notepad.exe", false)];
        assert_eq!(donos(&v), [0, 1, 1, 1, 4, 5, 4, 7, 7, 9]);
    }
    #[test] fn numero_reaproveitado_nao_e_pai() { let v = [Parente { pid: 5, pai: 0, criado: 100, nome: "novo.exe", janela: false }, Parente { pid: 6, pai: 5, criado: 50, nome: "velho.exe", janela: false }]; assert_eq!(donos(&v), [0, 1]); }
    #[test] fn le_o_pc_de_verdade() {
        let v = todos();
        let eu = v.iter().find(|p| p.pid == std::process::id()).expect("este teste está rodando");
        assert!(v.len() > 30 && eu.mem > 100_000 && eu.threads > 0 && eu.nome.ends_with(".exe") && !eu.suspenso, "{eu:?}");
        assert!((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 - eu.criado).abs() < 600_000);
        let mut m = Medidor::default();
        m.medir(&HashMap::new(), true);
        let fim = Instant::now() + std::time::Duration::from_millis(300);
        while Instant::now() < fim { std::hint::black_box(0); }
        let (u, g) = m.medir(&HashMap::new(), true);
        let eu = u.iter().find(|p| p.pid == std::process::id()).unwrap();
        // Uma thread sem parar é um núcleo inteiro.
        let um = 100.0 / nucleos() as f32;
        assert!(eu.cpu > um * 0.5 && eu.cpu <= 100.0, "{} de {um}", eu.cpu);
        assert!(u.iter().map(|p| p.cpu).sum::<f32>() < 130.0 && u.iter().any(|p| !p.servicos.is_empty()) && g.iter().any(|g| g.tipo == "windows"));
    }
}
