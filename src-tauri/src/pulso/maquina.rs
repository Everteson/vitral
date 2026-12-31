//! O PC todo: processador, memória, discos, rede e placa de vídeo. Os números são os que o próprio Windows mede.
use std::{collections::HashMap, ffi::c_void, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, OnceLock}, time::Instant};
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, Graphics::Dxgi::*, NetworkManagement::IpHelper::*, System::{LibraryLoader::*, Performance::*, ProcessStatus::*, Registry::*, SystemInformation::*}}};
use super::processos::NtQuerySystemInformation;

/// Contadores do Windows. Existem só enquanto alguém olha.
struct Contas { consulta: PDH_HQUERY, contas: Vec<PDH_HCOUNTER> }
// SAFETY: a biblioteca aceita ser usada de qualquer thread, uma de cada vez, e quem guarda isto é uma trava.
unsafe impl Send for Contas {}
impl Contas {
    fn abrir(caminhos: &[&str]) -> Option<Self> {
        unsafe {
            let mut consulta = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut consulta) != 0 { return None }
            let mut s = Self { consulta, contas: vec![] };
            for c in caminhos { let mut h = PDH_HCOUNTER::default(); let _ = PdhAddEnglishCounterW(consulta, &HSTRING::from(*c), 0, &mut h); s.contas.push(h) }
            PdhCollectQueryData(consulta);
            Some(s)
        }
    }
    fn colher(&self) { unsafe { PdhCollectQueryData(self.consulta); } }
    /// Um número só. Zero quando este PC não tem o contador.
    fn um(&self, qual: usize) -> f64 { let mut v = PDH_FMT_COUNTERVALUE::default(); if unsafe { PdhGetFormattedCounterValue(self.contas[qual], PDH_FMT_DOUBLE, None, &mut v) } == 0 && v.CStatus <= 1 { unsafe { v.Anonymous.doubleValue } } else { 0.0 } }
    fn ler(&self, qual: usize) -> Vec<(String, f64)> {
        unsafe {
            let (mut n, mut q) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.contas[qual], PDH_FMT_DOUBLE, &mut n, &mut q, None);
            if n == 0 { return vec![] }
            let mut b = vec![0u64; n as usize / 8 + 64];
            n = (b.len() * 8) as u32;
            if PdhGetFormattedCounterArrayW(self.contas[qual], PDH_FMT_DOUBLE, &mut n, &mut q, Some(b.as_mut_ptr() as _)) != 0 { return vec![] }
            std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, q as usize).iter().filter(|i| i.FmtValue.CStatus <= 1).map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
        }
    }
}
impl Drop for Contas { fn drop(&mut self) { unsafe { PdhCloseQuery(self.consulta); } } }

/// "pid_1234_luid_0x0_0xD3F5_phys_0_eng_0_engtype_3D": de quem é, e qual motor da placa.
fn motor(nome: &str) -> Option<(u32, &str, &str)> {
    let (pid, resto) = nome.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, resto, resto.rsplit_once("engtype_")?.1))
}
/// Quanto a placa trabalha no total, e quanto cada programa usa. Como o Windows, vale o motor mais ocupado.
fn placa(v: &[(String, f64)]) -> (f32, HashMap<u32, f32>, Vec<(String, f32)>) {
    let (mut motores, mut deles): (HashMap<&str, f64>, HashMap<(u32, &str), f64>) = (HashMap::new(), HashMap::new());
    for (n, x) in v { if let Some((pid, qual, tipo)) = motor(n).filter(|_| *x > 0.0) { *motores.entry(qual).or_default() += x; *deles.entry((pid, tipo)).or_default() += x } }
    let mut por_pid: HashMap<u32, f32> = HashMap::new();
    for ((pid, _), x) in deles { let e = por_pid.entry(pid).or_default(); *e = e.max(x.min(100.0) as f32) }
    // Cada tipo de motor pelo mais ocupado dele. Os que ninguém usa também aparecem.
    let mut tipos: HashMap<&str, f64> = HashMap::new();
    for (n, _) in v { if let Some((_, qual, tipo)) = motor(n) { let e = tipos.entry(tipo).or_default(); *e = e.max(motores.get(qual).copied().unwrap_or(0.0)) } }
    let mut tipos: Vec<(String, f32)> = tipos.into_iter().filter(|(t, _)| !t.is_empty()).map(|(t, x)| (t.to_string(), x.min(100.0) as f32)).collect();
    tipos.sort_by(|a, b| a.0.cmp(&b.0));
    (motores.values().fold(0.0, |a: f64, b| a.max(*b)).min(100.0) as f32, por_pid, tipos)
}

/// Só a placa de vídeo, de 0 a 1, e os graus dela: para o widget. Quem deixa de perguntar solta o contador na próxima vez.
pub fn placa_agora() -> Option<(f32, Option<f32>)> {
    static C: Mutex<Option<(Instant, Contas)>> = Mutex::new(None);
    let mut c = C.lock().unwrap();
    if c.as_ref().is_none_or(|(q, _)| q.elapsed().as_secs() > 20) { *c = Some((Instant::now(), Contas::abrir(&["\\GPU Engine(*)\\Utilization Percentage"])?)); std::thread::sleep(std::time::Duration::from_millis(150)) }
    let (quando, contas) = c.as_mut()?; *quando = Instant::now(); contas.colher();
    let v = contas.ler(0); if v.is_empty() { return None }
    let graus = nvidia().and_then(|n| { let mut g = 0u32; (unsafe { (n.graus)(n.placa, 0, &mut g) } == 0).then_some(g as f32) });
    Some((placa(&v).0 / 100.0, graus))
}

// ---------- NVIDIA ----------
/// A biblioteca que vem com o driver da NVIDIA. Só lê, e é a única temperatura que se consegue sem administrador.
struct Nvidia { biblioteca: HMODULE, placa: *mut c_void, graus: Dois, watts: Um, memoria: Um64, nome: String }
impl Nvidia {
    fn acha(&self, n: PCSTR) -> Option<*const c_void> { unsafe { GetProcAddress(self.biblioteca, n) }.map(|f| f as *const c_void) }
    // SAFETY: os nomes passados aqui têm exatamente estas formas na nvml.h.
    fn um(&self, n: PCSTR) -> Option<u32> { let mut v = 0; unsafe { std::mem::transmute::<*const c_void, Um>(self.acha(n)?)(self.placa, &mut v) == 0 }.then_some(v) }
    fn relogio(&self, n: PCSTR, qual: u32) -> Option<u32> { let mut v = 0; unsafe { std::mem::transmute::<*const c_void, Dois>(self.acha(n)?)(self.placa, qual, &mut v) == 0 }.then_some(v) }
    fn ficha(&self) -> &'static FichaDaPlaca {
        static F: OnceLock<FichaDaPlaca> = OnceLock::new();
        F.get_or_init(|| {
            let texto = |b: [u8; 96]| String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(96)]).into_owned();
            let (mut driver, mut bios) = ([0u8; 96], [0u8; 96]);
            unsafe {
                if let Some(f) = self.acha(s!("nvmlSystemGetDriverVersion")) { std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut u8, u32) -> i32>(f)(driver.as_mut_ptr(), 96); }
                if let Some(f) = self.acha(s!("nvmlDeviceGetVbiosVersion")) { std::mem::transmute::<*const c_void, unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32>(f)(self.placa, bios.as_mut_ptr(), 96); }
            }
            FichaDaPlaca { driver: texto(driver), bios: texto(bios), nucleos: self.um(s!("nvmlDeviceGetNumGpuCores")), barramento: self.um(s!("nvmlDeviceGetMemoryBusWidth")), mhz_max: self.relogio(s!("nvmlDeviceGetMaxClockInfo"), 0), mhz_mem_max: self.relogio(s!("nvmlDeviceGetMaxClockInfo"), 2), pcie_max: self.um(s!("nvmlDeviceGetMaxPcieLinkGeneration")).zip(self.um(s!("nvmlDeviceGetMaxPcieLinkWidth"))), watts_max: self.um(s!("nvmlDeviceGetEnforcedPowerLimit")).map(|w| w as f32 / 1000.0) }
        })
    }
}
/// O que não muda com o PC ligado.
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FichaDaPlaca { pub driver: String, pub bios: String, pub nucleos: Option<u32>, /** Em bits. */ pub barramento: Option<u32>, pub mhz_max: Option<u32>, pub mhz_mem_max: Option<u32>, /** Geração e pistas. */ pub pcie_max: Option<(u32, u32)>, pub watts_max: Option<f32> }
type Um = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type Dois = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type Um64 = unsafe extern "C" fn(*mut c_void, *mut [u64; 3]) -> i32;
unsafe impl Send for Nvidia {} unsafe impl Sync for Nvidia {}
fn nvidia() -> Option<&'static Nvidia> {
    static N: OnceLock<Option<Nvidia>> = OnceLock::new();
    N.get_or_init(|| unsafe {
        let b = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = |n: PCSTR| GetProcAddress(b, n).map(|f| f as *const c_void);
        let ligar: unsafe extern "C" fn() -> i32 = std::mem::transmute(f(s!("nvmlInit_v2"))?);
        let pegar: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = std::mem::transmute(f(s!("nvmlDeviceGetHandleByIndex_v2"))?);
        let chamar: unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32 = std::mem::transmute(f(s!("nvmlDeviceGetName"))?);
        if ligar() != 0 { return None }
        let (mut placa, mut n) = (std::ptr::null_mut(), [0u8; 96]);
        if pegar(0, &mut placa) != 0 { return None }
        chamar(placa, n.as_mut_ptr(), 96);
        let nome = String::from_utf8_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(96)]).into_owned();
        Some(Nvidia { biblioteca: b, placa, graus: std::mem::transmute::<*const c_void, Dois>(f(s!("nvmlDeviceGetTemperature"))?), watts: std::mem::transmute::<*const c_void, Um>(f(s!("nvmlDeviceGetPowerUsage"))?), memoria: std::mem::transmute::<*const c_void, Um64>(f(s!("nvmlDeviceGetMemoryInfo"))?), nome })
    }).as_ref()
}
/// Quanto a placa de vídeo gasta agora. Só NVIDIA conta.
pub fn watts_da_placa() -> Option<f32> { let n = nvidia()?; let mut w = 0u32; (unsafe { (n.watts)(n.placa, &mut w) } == 0).then_some(w as f32 / 1000.0) }
fn placa_comum() -> Option<(String, u64)> {
    static P: OnceLock<Option<(String, u64)>> = OnceLock::new();
    P.get_or_init(|| unsafe { let d = CreateDXGIFactory1::<IDXGIFactory1>().ok()?.EnumAdapters1(0).ok()?.GetDesc1().ok()?; let n = d.Description.iter().position(|c| *c == 0).unwrap_or(128); Some((String::from_utf16_lossy(&d.Description[..n]), d.DedicatedVideoMemory as u64)) }).clone()
}

// ---------- tudo junto ----------
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Disco { pub nome: String, pub uso: f32, pub le: f64, pub grava: f64, /** Pedidos por segundo. */ pub leituras: f64, pub gravacoes: f64, /** Milésimos por pedido. */ pub espera_le: f64, pub espera_grava: f64, pub fila: f64, pub graus: Option<i16> }
/// Para onde vai a memória, em bytes.
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Memoria { pub modificada: u64, pub espera: u64, pub livre: u64, pub nucleo_pag: u64, pub nucleo_fixa: u64, /** Por segundo. */ pub faltas: f64, pub do_disco: f64 }
/// Os totais são desde que o Windows ligou.
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Trabalho { pub desceu: u64, pub subiu: u64, /** Pacotes por segundo. */ pub pac_desce: f64, pub pac_sobe: f64, pub erros: u64, pub perdidos: u64 }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Gpu { pub nome: String, pub uso: f32, pub mem: u64, pub mem_total: u64, pub graus: Option<u32>, pub watts: Option<f32>, pub mhz: Option<u32>, pub mhz_mem: Option<u32>, pub ventoinha: Option<u32>, /** Geração e pistas em uso. */ pub pcie: Option<(u32, u32)>, /** De P0, a toda, a P15. */ pub estado: Option<u32>, pub motores: Vec<(String, f32)>, pub ficha: Option<&'static FichaDaPlaca> }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Maquina {
    pub cpu: f32, pub nucleos: Vec<f32>, pub cpu_nome: String, pub mhz: u32, pub mem: u64, pub mem_total: u64, pub cache: u64, pub confirmada: u64, pub confirmada_max: u64,
    pub discos: Vec<Disco>, pub desce: f64, pub sobe: f64, pub gpu: Option<Gpu>, pub threads: u32, pub alcas: u32, pub ligado_ms: u64,
    /** Parte do processador gasta no próprio Windows. */ pub nucleo: f32, pub trocas: f64, pub interrupcoes: f64, pub fila: f64, pub detalhe: Memoria, pub trabalho: Trabalho,
    /** Só com o modo administrador. */ pub cpu_graus: Option<f32>, pub cpu_watts: Option<f32>,
}
#[derive(Default)]
pub struct Olho { nucleos: Vec<(i64, i64)>, rede: Option<(Instant, [u64; 4])>, contas: Option<Contas>, tentou: bool }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Nucleo { parado: i64, nucleo: i64, usuario: i64, _resto: [i64; 2], _n: u64 }

/// Os sete primeiros depois do parado seguem a ordem dos campos do `Disco`.
const CONTADORES: &[&str] = &["\\PhysicalDisk(*)\\% Idle Time", "\\PhysicalDisk(*)\\Disk Read Bytes/sec", "\\PhysicalDisk(*)\\Disk Write Bytes/sec", "\\PhysicalDisk(*)\\Disk Reads/sec", "\\PhysicalDisk(*)\\Disk Writes/sec", "\\PhysicalDisk(*)\\Avg. Disk sec/Read", "\\PhysicalDisk(*)\\Avg. Disk sec/Write", "\\PhysicalDisk(*)\\Current Disk Queue Length",
    "\\Processor Information(_Total)\\% Processor Performance", "\\Processor Information(_Total)\\% Privileged Time", "\\Processor Information(_Total)\\Interrupts/sec", "\\System\\Context Switches/sec", "\\System\\Processor Queue Length",
    "\\Memory\\Modified Page List Bytes", "\\Memory\\Free & Zero Page List Bytes", "\\Memory\\Standby Cache Normal Priority Bytes", "\\Memory\\Standby Cache Reserve Bytes", "\\Memory\\Standby Cache Core Bytes", "\\Memory\\Page Faults/sec", "\\Memory\\Pages Input/sec", "\\GPU Engine(*)\\Utilization Percentage"];
/// A temperatura muda devagar e a pergunta vai até o disco: uma vez a cada 15 segundos, e fora do caminho de quem mede.
fn graus_dos_discos() -> HashMap<u32, i16> {
    static G: Mutex<(Option<Instant>, Option<HashMap<u32, i16>>)> = Mutex::new((None, None));
    static INDO: AtomicBool = AtomicBool::new(false);
    let mut g = G.lock().unwrap();
    if g.0.is_none_or(|q| q.elapsed().as_secs() >= 15) && !INDO.swap(true, Relaxed) {
        g.0 = Some(Instant::now());
        std::thread::spawn(|| { let v = super::pecas::graus(); G.lock().unwrap().1 = Some(v); INDO.store(false, Relaxed) });
    }
    g.1.clone().unwrap_or_default()
}

impl Olho {
    pub fn medir(&mut self) -> (Maquina, HashMap<u32, f32>) {
        let mut m = Maquina { ligado_ms: unsafe { GetTickCount64() }, ..Default::default() };
        // Processador, um núcleo de cada vez.
        let mut b = vec![Nucleo::default(); 256];
        let mut usado = 0u32;
        if unsafe { NtQuerySystemInformation(8, b.as_mut_ptr() as _, (b.len() * size_of::<Nucleo>()) as u32, &mut usado) } == 0 {
            // O tempo do núcleo já inclui o parado.
            let agora: Vec<(i64, i64)> = b[..usado as usize / size_of::<Nucleo>()].iter().map(|n| (n.parado, n.nucleo + n.usuario)).collect();
            if self.nucleos.len() == agora.len() {
                let dif: Vec<(i64, i64)> = agora.iter().zip(&self.nucleos).map(|(a, d)| (a.0 - d.0, a.1 - d.1)).collect();
                let uso = |p: i64, t: i64| if t > 0 { (100.0 * (1.0 - p as f64 / t as f64)).clamp(0.0, 100.0) as f32 } else { 0.0 };
                m.nucleos = dif.iter().map(|(p, t)| uso(*p, *t)).collect();
                m.cpu = uso(dif.iter().map(|d| d.0).sum(), dif.iter().map(|d| d.1).sum());
            }
            self.nucleos = agora;
        }
        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        if unsafe { GetPerformanceInfo(&mut p, p.cb) }.is_ok() {
            let k = p.PageSize as u64;
            m.mem_total = p.PhysicalTotal as u64 * k; m.mem = m.mem_total - p.PhysicalAvailable as u64 * k; m.cache = p.SystemCache as u64 * k;
            m.confirmada = p.CommitTotal as u64 * k; m.confirmada_max = p.CommitLimit as u64 * k; m.threads = p.ThreadCount; m.alcas = p.HandleCount;
            (m.detalhe.nucleo_pag, m.detalhe.nucleo_fixa) = (p.KernelPaged as u64 * k, p.KernelNonpaged as u64 * k);
        }
        let (r, trabalho) = rede();
        m.trabalho = trabalho;
        if let Some((q, a)) = self.rede.replace((Instant::now(), r)) { let t = q.elapsed().as_secs_f64().max(0.05); let v = |i: usize| r[i].saturating_sub(a[i]) as f64 / t; (m.desce, m.sobe, m.trabalho.pac_desce, m.trabalho.pac_sobe) = (v(0), v(1), v(2), v(3)) }
        let (nome, base) = processador();
        (m.cpu_nome, m.mhz) = (nome.clone(), *base);
        if !self.tentou { self.tentou = true; self.contas = Contas::abrir(CONTADORES) }
        let mut deles = HashMap::new();
        if let Some(c) = &self.contas {
            c.colher();
            let por: Vec<HashMap<String, f64>> = (1..=7).map(|i| c.ler(i).into_iter().collect()).collect();
            let temperatura = graus_dos_discos();
            // "0 C:" ou "1 D: E:". O número é a ordem do Windows; para a pessoa valem as letras.
            m.discos = c.ler(0).into_iter().filter(|(n, _)| n != "_Total").map(|(n, parado)| {
                let v = |i: usize| por[i].get(&n).copied().unwrap_or(0.0);
                let (numero, letras) = n.split_once(' ').unwrap_or((&n, ""));
                Disco { le: v(0), grava: v(1), leituras: v(2), gravacoes: v(3), espera_le: v(4) * 1000.0, espera_grava: v(5) * 1000.0, fila: v(6), uso: (100.0 - parado).clamp(0.0, 100.0) as f32, graus: numero.parse().ok().and_then(|n: u32| temperatura.get(&n).copied()), nome: if letras.is_empty() { format!("Disco {n}") } else { letras.to_string() } }
            }).collect();
            m.discos.sort_by(|a, b| a.nome.cmp(&b.nome));
            let x = c.um(8);
            if x > 1.0 { m.mhz = (*base as f64 * x / 100.0) as u32 }
            (m.nucleo, m.interrupcoes, m.trocas, m.fila) = (c.um(9) as f32, c.um(10), c.um(11), c.um(12));
            (m.detalhe.modificada, m.detalhe.livre, m.detalhe.espera, m.detalhe.faltas, m.detalhe.do_disco) = (c.um(13) as u64, c.um(14) as u64, (c.um(15) + c.um(16) + c.um(17)) as u64, c.um(18), c.um(19));
            let (uso, motores); (uso, deles, motores) = placa(&c.ler(20));
            m.gpu = match nvidia() {
                Some(n) => { let (mut g, mut w, mut mem) = (0u32, 0u32, [0u64; 3]); unsafe { Some(Gpu { nome: n.nome.clone(), uso, graus: ((n.graus)(n.placa, 0, &mut g) == 0).then_some(g), watts: ((n.watts)(n.placa, &mut w) == 0).then_some(w as f32 / 1000.0), mem_total: { (n.memoria)(n.placa, &mut mem); mem[0] }, mem: mem[2], mhz: n.relogio(s!("nvmlDeviceGetClockInfo"), 0), mhz_mem: n.relogio(s!("nvmlDeviceGetClockInfo"), 2), ventoinha: n.um(s!("nvmlDeviceGetFanSpeed")), pcie: n.um(s!("nvmlDeviceGetCurrPcieLinkGeneration")).zip(n.um(s!("nvmlDeviceGetCurrPcieLinkWidth"))), estado: n.um(s!("nvmlDeviceGetPerformanceState")), motores, ficha: Some(n.ficha()) }) } }
                None => placa_comum().map(|(nome, mem_total)| Gpu { nome, uso, mem_total, motores, ..Default::default() }),
            };
        }
        (m, deles)
    }
}
/// Nome e velocidade de fábrica.
pub fn processador() -> &'static (String, u32) {
    static P: OnceLock<(String, u32)> = OnceLock::new();
    P.get_or_init(|| unsafe {
        const C: PCWSTR = w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
        let (mut b, mut n, mut mhz, mut m) = ([0u16; 128], 256u32, 0u32, 4u32);
        let nome = if RegGetValueW(HKEY_LOCAL_MACHINE, C, w!("ProcessorNameString"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) == ERROR_SUCCESS { String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim().to_string() } else { "Processador".into() };
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, C, w!("~MHz"), RRF_RT_REG_DWORD, None, Some(&mut mhz as *mut _ as _), Some(&mut m));
        (nome, mhz)
    })
}
/// Bytes que desceram e subiram desde que o PC ligou, só nas placas de verdade: a rede de um túnel passa por elas também.
fn rede() -> ([u64; 4], Trabalho) {
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t) != ERROR_SUCCESS || t.is_null() { return Default::default() }
        let v = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // O primeiro bit é "placa física".
        let r = v.iter().filter(|l| l.InterfaceAndOperStatusFlags._bitfield & 1 == 1).fold(([0u64; 4], Trabalho::default()), |(c, t), l| ([c[0] + l.InOctets, c[1] + l.OutOctets, c[2] + l.InUcastPkts + l.InNUcastPkts, c[3] + l.OutUcastPkts + l.OutNUcastPkts], Trabalho { desceu: t.desceu + l.InOctets, subiu: t.subiu + l.OutOctets, erros: t.erros + l.InErrors + l.OutErrors, perdidos: t.perdidos + l.InDiscards + l.OutDiscards, ..t }));
        FreeMibTable(t as _);
        r
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn motores_da_placa() {
        let n = |p: u32, e: u32, t: &str, x: f64| (format!("pid_{p}_luid_0x0_0xD3F5_phys_0_eng_{e}_engtype_{t}"), x);
        let (total, d, tipos) = placa(&[n(10, 0, "3D", 30.0), n(11, 0, "3D", 25.0), n(10, 5, "VideoDecode", 40.0), n(12, 0, "3D", 0.0), ("lixo".into(), 9.0)]);
        assert_eq!((total, d.get(&10), d.get(&11), d.get(&12)), (55.0, Some(&40.0), Some(&25.0), None));
        assert_eq!(tipos, [("3D".to_string(), 55.0), ("VideoDecode".to_string(), 40.0)]);
    }
    #[test] fn numeros_do_pc_fazem_sentido() {
        let mut o = Olho::default();
        o.medir();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let q = Instant::now();
        let (m, _) = o.medir();
        println!("custo {:?} {m:?}", q.elapsed());
        assert!(m.nucleos.len() as u32 == super::super::processos::nucleos() && (0.0..=100.0).contains(&m.cpu) && m.cpu > 0.0);
        assert!(m.mem > 1 << 30 && m.mem < m.mem_total && m.mhz > 400 && m.cpu_nome.len() > 3);
        assert!(m.discos.iter().any(|d| d.nome.contains("C:")) && m.discos.iter().all(|d| (0.0..=100.0).contains(&d.uso)));
    }
}
