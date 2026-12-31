//! Temperatura e energia do processador, pelo driver PawnIO, que já é assinado e que a pessoa instala à parte. Aqui só se lê: as funções de escrita dele nunca são chamadas.
//! Os AMD Ryzen (famílias 17h, 19h e 1Ah) foram provados num 5700X. Os Intel seguem o manual do processador, e ainda não rodaram num de verdade.
use crate::acordo::Medida;
use std::{ffi::c_void, sync::Mutex, time::Instant};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::DeviceIoControl, SystemInformation::*, Threading::*}}};

const AMD: &[u8] = include_bytes!("../../../modulos/AMDFamily17.bin");
const INTEL: &[u8] = include_bytes!("../../../modulos/IntelMSR.bin");
const ABRIR: u32 = 41394 << 16 | 0x821 << 2;
const CHAMAR: u32 = 41394 << 16 | 0x841 << 2;
struct Driver(HANDLE);
unsafe impl Send for Driver {}
impl Drop for Driver { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
impl Driver {
    fn abrir(modulo: &[u8]) -> std::result::Result<Self, String> {
        unsafe {
            let d = Self(CreateFileW(w!(r"\\?\GLOBALROOT\Device\PawnIO"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).map_err(|_| "driver")?);
            // O driver confere a assinatura do autor e recusa qualquer outra coisa.
            DeviceIoControl(d.0, ABRIR, Some(modulo.as_ptr() as *const c_void), modulo.len() as u32, None, 0, None, None).map_err(|e| format!("O driver recusou o módulo: {}", e.message()))?;
            Ok(d)
        }
    }
    /// Uma leitura: um número entra, um número sai.
    fn ler(&self, funcao: &str, onde: u64) -> Option<u64> {
        let mut entra = [0u8; 40];
        entra[..funcao.len()].copy_from_slice(funcao.as_bytes());
        entra[32..].copy_from_slice(&onde.to_le_bytes());
        let (mut sai, mut n) = (0u64, 0u32);
        unsafe { DeviceIoControl(self.0, CHAMAR, Some(entra.as_ptr() as _), 40, Some(&mut sai as *mut _ as _), 8, Some(&mut n), None) }.ok()?;
        (n == 8).then_some(sai)
    }
}
/// O caminho até o sensor passa por dois registradores que todo programa de monitoramento usa. Eles combinam esta trava para um não atropelar o outro.
struct Vez(HANDLE);
unsafe impl Send for Vez {}
impl Vez {
    fn com<T>(&self, f: impl FnOnce() -> Option<T>) -> Option<T> {
        let r = unsafe { WaitForSingleObject(self.0, 50) };
        if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED { return None }
        let v = f();
        unsafe { let _ = ReleaseMutex(self.0); }
        v
    }
}
/// O contador de energia, que só sobe. Watts são o quanto ele andou desde a leitura anterior.
#[derive(Default)]
struct Energia { unidade: f64, antes: Option<(Instant, u32)>, ultima: Option<f32> }
impl Energia {
    fn andou(&mut self, agora: Instant, e: u32) -> Option<f32> {
        if self.unidade <= 0.0 { return None }
        // O contador tem 32 bits e dá a volta. Muito perto da leitura anterior a conta treme.
        match self.antes { Some((q, _)) if agora.duration_since(q).as_millis() < 200 => {} Some((q, a)) => { let w = e.wrapping_sub(a) as f64 * self.unidade / agora.duration_since(q).as_secs_f64(); self.ultima = (w > 0.0 && w < 1000.0).then_some(w as f32); self.antes = Some((agora, e)) } None => self.antes = Some((agora, e)) }
        self.ultima
    }
}
struct Ryzen { d: Driver, vez: Vez, ajuste: f32, /** Onde começam os sensores dos blocos de núcleos, e quantos podem existir. */ blocos: Option<(u64, u64)>, energia: Energia }
struct Intel { d: Driver, /** Em que temperatura ele se protege: o sensor conta quanto falta para ela. */ teto: f32, nucleos: Vec<GROUP_AFFINITY>, inteiro: bool, energia: Energia }
enum Sensor { Ryzen(Ryzen), Intel(Intel) }

/// Alguns dos primeiros Ryzen informam a temperatura mais alta do que ela é, para a ventoinha girar mais.
fn ajuste(nome: &str) -> f32 { if ["1600X", "1700X", "1800X"].iter().any(|n| nome.contains(n)) { 20.0 } else if nome.contains("2700X") { 10.0 } else if nome.contains("Threadripper 19") || nome.contains("Threadripper 29") { 27.0 } else { 0.0 } }
/// Registrador do sensor: 11 bits em oitavos de grau. Numa das escalas ele começa em 49 negativos.
fn graus(r: u32, ajuste: f32) -> Option<f32> { let g = (r >> 21) as f32 * 0.125 - if r & (1 << 19) != 0 || r >> 16 & 3 == 3 { 49.0 } else { 0.0 } - ajuste; (1.0..=125.0).contains(&g).then_some(g) }

/// O lugar dos sensores de cada bloco muda de uma geração para outra. Modelo desconhecido fica de fora: um endereço errado responderia outra coisa.
fn blocos(familia: u32, modelo: u32) -> Option<(u64, u64)> {
    let base = 0x5_9800;
    Some(match (familia, modelo) {
        (0x17, 0x31 | 0x60 | 0x68 | 0x71 | 0x90 | 0xA0) | (0x19, 0x00 | 0x01 | 0x08 | 0x21 | 0x50..=0x5F) => (base + 0x154, 8),
        (0x19, 0x40..=0x4F) => (base + 0x300, 8), (0x19, 0x60..=0x7F) | (0x1A, 0x40..=0x4F) => (base + 0x308, 8),
        (0x19, 0x10..=0x1F | 0xA0..=0xAF) => (base + 0x300, 12), _ => return None,
    })
}
/// 11 bits em oitavos, começando em 49 negativos. O bit seguinte diz se há mesmo um bloco ali.
fn graus_do_bloco(r: u32) -> Option<f32> { let g = (r & 0x7FF) as f32 * 0.125 - 49.0; (r & 0x800 != 0 && (1.0..=125.0).contains(&g)).then_some(g) }
/// O sensor da Intel diz quantos graus faltam para o teto. Num núcleo, o último bit avisa se a leitura vale.
fn graus_da_intel(r: u64, teto: f32, nucleo: bool) -> Option<f32> { let g = teto - (r >> 16 & 0x7F) as f32; ((!nucleo || r & 1 << 31 != 0) && (1.0..=125.0).contains(&g)).then_some(g) }
fn teto(r: u64) -> Option<f32> { let t = (r >> 16 & 0xFF) as f32; (60.0..=125.0).contains(&t).then_some(t) }

/// Uma thread de cada núcleo, para ler o sensor de dentro dele.
fn um_de_cada() -> Vec<GROUP_AFFINITY> {
    unsafe {
        let mut n = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut n);
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(b.as_mut_ptr() as _), &mut n).is_err() { return vec![] }
        let (mut o, mut v) = (0usize, vec![]);
        while o + 48 <= n as usize {
            let i = &*((b.as_ptr() as *const u8).add(o) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            if i.Size == 0 { break }
            let mut g = i.Anonymous.Processor.GroupMask[0]; g.Mask &= g.Mask.wrapping_neg(); g.Reserved = [0; 3];
            v.push(g); o += i.Size as usize;
        }
        v
    }
}
/// Vai para dentro de um núcleo, lê, e volta para onde estava.
fn la_dentro<T>(onde: &GROUP_AFFINITY, f: impl FnOnce() -> Option<T>) -> Option<T> {
    unsafe {
        let mut antes = GROUP_AFFINITY::default();
        if !SetThreadGroupAffinity(GetCurrentThread(), onde, Some(&mut antes)).as_bool() { return None }
        let r = f();
        let _ = SetThreadGroupAffinity(GetCurrentThread(), &antes, None);
        r
    }
}
#[cfg(target_arch = "x86_64")]
fn processador() -> (String, u32, String) {
    use std::arch::x86_64::__cpuid;
    #[allow(unused_unsafe)]
    unsafe {
        let (z, u) = (__cpuid(0), __cpuid(1));
        let marca: Vec<u8> = [z.ebx, z.edx, z.ecx].iter().flat_map(|r| r.to_le_bytes()).collect();
        let base = u.eax >> 8 & 15;
        let nome: Vec<u8> = (0x8000_0002u32..=0x8000_0004).flat_map(|i| { let c = __cpuid(i); [c.eax, c.ebx, c.ecx, c.edx] }).flat_map(|r| r.to_le_bytes()).collect();
        (String::from_utf8_lossy(&marca).into_owned(), if base == 15 { base + (u.eax >> 20 & 255) } else { base }, String::from_utf8_lossy(&nome).trim_matches(['\0', ' ']).to_string())
    }
}
#[cfg(not(target_arch = "x86_64"))]
fn processador() -> (String, u32, String) { Default::default() }

#[cfg(target_arch = "x86_64")]
fn ficha(folha: u32) -> (u32, u32) { let c = std::arch::x86_64::__cpuid(folha); (c.eax, c.ebx) }
#[cfg(not(target_arch = "x86_64"))]
fn ficha(_: u32) -> (u32, u32) { (0, 0) }
fn modelo() -> u32 { let a = ficha(1).0; (a >> 4 & 15) | (a >> 12 & 0xF0) }

fn preparar() -> std::result::Result<Sensor, String> {
    let (marca, familia, nome) = processador();
    if marca == "GenuineIntel" {
        // O próprio processador diz se tem o sensor de cada núcleo e o do conjunto.
        let tem = ficha(6).0;
        if familia != 6 || tem & 1 == 0 { return Err("processador".into()) }
        let d = Driver::abrir(INTEL)?;
        let teto = d.ler("ioctl_read_msr", 0x1A2).and_then(teto).ok_or("processador")?;
        // Alguns Atom contam a energia noutra unidade, e o número sairia errado.
        let unidade = if matches!(modelo(), 0x37 | 0x4A | 0x4D | 0x5A | 0x5D) { 0.0 } else { d.ler("ioctl_read_msr", 0x606).map_or(0.0, |u| 0.5f64.powi((u >> 8 & 31) as i32)) };
        return Ok(Sensor::Intel(Intel { d, teto, nucleos: um_de_cada(), inteiro: tem & 1 << 6 != 0, energia: Energia { unidade, ..Default::default() } }))
    }
    if marca != "AuthenticAMD" || !matches!(familia, 0x17 | 0x19 | 0x1A) { return Err("processador".into()) }
    let d = Driver::abrir(AMD)?;
    let vez = Vez(unsafe { CreateMutexW(None, false, w!("Global\\Access_PCI")) }.map_err(|e| e.message())?);
    let unidade = d.ler("ioctl_read_msr", 0xC001_0299).map_or(0.0, |u| 0.5f64.powi((u >> 8 & 31) as i32));
    Ok(Sensor::Ryzen(Ryzen { d, vez, ajuste: ajuste(&nome), blocos: blocos(familia, modelo()), energia: Energia { unidade, ..Default::default() } }))
}
impl Sensor {
    fn ler(&mut self, tudo: bool) -> Medida {
        match self {
            Sensor::Ryzen(r) => {
                let graus = r.vez.com(|| r.d.ler("ioctl_read_smn", 0x0005_9800)).and_then(|v| graus(v as u32, r.ajuste));
                let nucleos = match r.blocos { Some((de, quantos)) if tudo => (0..quantos).filter_map(|i| r.vez.com(|| r.d.ler("ioctl_read_smn", de + i * 4)).and_then(|v| graus_do_bloco(v as u32))).collect(), _ => vec![] };
                let watts = r.d.ler("ioctl_read_msr", 0xC001_029B).and_then(|e| r.energia.andou(Instant::now(), e as u32));
                Medida { graus, watts, nucleos, blocos: true, ..Default::default() }
            }
            Sensor::Intel(i) => {
                let cada = |i: &Intel| -> Vec<f32> { i.nucleos.iter().filter_map(|n| la_dentro(n, || i.d.ler("ioctl_read_msr", 0x19C)).and_then(|r| graus_da_intel(r, i.teto, true))).collect() };
                let nucleos = if tudo || !i.inteiro { cada(i) } else { vec![] };
                // Os mais antigos não têm o sensor do conjunto: vale o núcleo mais quente.
                let graus = if i.inteiro { i.d.ler("ioctl_read_msr", 0x1B1).and_then(|r| graus_da_intel(r, i.teto, false)) } else { None }.or_else(|| nucleos.iter().copied().reduce(f32::max));
                let watts = i.d.ler("ioctl_read_msr", 0x611).and_then(|e| i.energia.andou(Instant::now(), e as u32));
                Medida { graus, watts, nucleos, ..Default::default() }
            }
        }
    }
}
static SENSOR: Mutex<Option<std::result::Result<Sensor, String>>> = Mutex::new(None);
/// Graus, watts, e o que falta quando não vem nada: "driver", "processador" ou o erro. `tudo` traz também cada núcleo.
pub fn ler(tudo: bool) -> Medida {
    let mut r = SENSOR.lock().unwrap();
    // O driver pode ser instalado com o Pulso aberto: sem ele, tenta de novo de vez em quando.
    static FALTOU: Mutex<Option<Instant>> = Mutex::new(None);
    if matches!(&*r, Some(Err(e)) if e == "driver") { let mut f = FALTOU.lock().unwrap(); if f.get_or_insert_with(Instant::now).elapsed().as_secs() >= 10 { *f = None; *r = None } }
    match r.get_or_insert_with(preparar) { Ok(s) => s.ler(tudo), Err(e) => Medida { falta: e.clone(), ..Default::default() } }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn contas_do_sensor() {
        // 49 graus nas duas escalas.
        assert_eq!(graus(392 << 21, 0.0), Some(49.0));
        assert_eq!(graus(784 << 21 | 1 << 19, 0.0), Some(49.0));
        assert_eq!(graus(552 << 21, 20.0), Some(49.0));
        assert!(graus(0, 0.0).is_none() && graus(u32::MAX, 0.0).is_none_or(|g| g < 125.1));
        assert!(ajuste("AMD Ryzen 7 5700X 8-Core Processor") == 0.0 && ajuste("AMD Ryzen 7 2700X Eight-Core Processor") == 10.0);
        println!("{:?}", processador());
    }
    #[test] fn contas_da_intel() {
        // Teto de 100, faltando 42: 58 graus. Sem o bit que diz que vale, nada.
        assert_eq!((teto(0x64_0000), graus_da_intel(1 << 31 | 42 << 16, 100.0, true), graus_da_intel(42 << 16, 100.0, true), graus_da_intel(42 << 16, 100.0, false)), (Some(100.0), Some(58.0), None, Some(58.0)));
        assert!(teto(0).is_none() && graus_da_intel(1 << 31 | 0x7F << 16, 100.0, true).is_none());
    }
    #[test] fn contas_dos_blocos() { assert_eq!((graus_do_bloco(0x800 | 784), graus_do_bloco(784), blocos(0x19, 0x21), blocos(0x19, 0x99)), (Some(49.0), None, Some((0x5_9954, 8)), None)); }
    #[test] fn energia_que_da_a_volta() {
        let (q, mut e) = (Instant::now(), Energia { unidade: 0.5, ..Default::default() }); let d = std::time::Duration::from_secs(1);
        assert!(e.andou(q, u32::MAX - 9).is_none()); assert_eq!(e.andou(q + d, 90), Some(50.0)); assert_eq!(e.andou(q + d, 95), Some(50.0));
        assert!(Energia::default().andou(q, 1).is_none());
    }
    #[test] fn um_por_nucleo_e_volta() {
        let v = um_de_cada(); println!("{} núcleos, modelo {:x}", v.len(), modelo());
        assert!(!v.is_empty() && v.iter().all(|g| g.Mask.count_ones() == 1));
        let mut antes = GROUP_AFFINITY::default(); let mut depois = antes;
        unsafe { let _ = GetThreadGroupAffinity(GetCurrentThread(), &mut antes); }
        assert_eq!(la_dentro(v.last().unwrap(), || Some(unsafe { GetCurrentProcessorNumber() })), Some(v.last().unwrap().Mask.trailing_zeros()));
        unsafe { let _ = GetThreadGroupAffinity(GetCurrentThread(), &mut depois); } assert_eq!(antes.Mask, depois.Mask);
    }
    #[test] fn os_modulos_sao_os_oficiais() { assert!(AMD.len() == 10652 && INTEL.len() == 5452) }
}
