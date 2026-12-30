//! Temperatura e energia do processador, pelo driver PawnIO, que já é assinado e que a pessoa instala à parte. Aqui só se lê: as funções de escrita dele nunca são chamadas.
//! Por enquanto só os AMD Ryzen (famílias 17h, 19h e 1Ah), que são os que dá para provar.
use std::{ffi::c_void, sync::Mutex, time::Instant};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::DeviceIoControl, Threading::*}}};

const MODULO: &[u8] = include_bytes!("../../../modulos/AMDFamily17.bin");
const ABRIR: u32 = 41394 << 16 | 0x821 << 2;
const CHAMAR: u32 = 41394 << 16 | 0x841 << 2;
struct Driver(HANDLE);
unsafe impl Send for Driver {}
impl Drop for Driver { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
impl Driver {
    fn abrir() -> std::result::Result<Self, String> {
        unsafe {
            let d = Self(CreateFileW(w!(r"\\?\GLOBALROOT\Device\PawnIO"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).map_err(|_| "driver")?);
            // O driver confere a assinatura do autor e recusa qualquer outra coisa.
            DeviceIoControl(d.0, ABRIR, Some(MODULO.as_ptr() as *const c_void), MODULO.len() as u32, None, 0, None, None).map_err(|e| format!("O driver recusou o módulo: {}", e.message()))?;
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
struct Ryzen { d: Driver, vez: Vez, ajuste: f32, unidade: f64, antes: Option<(Instant, u32)>, ultima: Option<f32> }

/// Alguns dos primeiros Ryzen informam a temperatura mais alta do que ela é, para a ventoinha girar mais.
fn ajuste(nome: &str) -> f32 { if ["1600X", "1700X", "1800X"].iter().any(|n| nome.contains(n)) { 20.0 } else if nome.contains("2700X") { 10.0 } else if nome.contains("Threadripper 19") || nome.contains("Threadripper 29") { 27.0 } else { 0.0 } }
/// Registrador do sensor: 11 bits em oitavos de grau. Numa das escalas ele começa em 49 negativos.
fn graus(r: u32, ajuste: f32) -> Option<f32> { let g = (r >> 21) as f32 * 0.125 - if r & (1 << 19) != 0 || r >> 16 & 3 == 3 { 49.0 } else { 0.0 } - ajuste; (1.0..=125.0).contains(&g).then_some(g) }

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

fn preparar() -> std::result::Result<Ryzen, String> {
    let (marca, familia, nome) = processador();
    if marca != "AuthenticAMD" || !matches!(familia, 0x17 | 0x19 | 0x1A) { return Err("processador".into()) }
    let d = Driver::abrir()?;
    let vez = Vez(unsafe { CreateMutexW(None, false, w!("Global\\Access_PCI")) }.map_err(|e| e.message())?);
    let unidade = d.ler("ioctl_read_msr", 0xC001_0299).map_or(0.0, |u| 0.5f64.powi((u >> 8 & 31) as i32));
    Ok(Ryzen { d, vez, ajuste: ajuste(&nome), unidade, antes: None, ultima: None })
}
static RYZEN: Mutex<Option<std::result::Result<Ryzen, String>>> = Mutex::new(None);
/// Graus, watts, e o que falta quando não vem nada: "driver", "processador" ou o erro.
pub fn ler() -> (Option<f32>, Option<f32>, String) {
    let mut r = RYZEN.lock().unwrap();
    // O driver pode ser instalado com o Pulso aberto: sem ele, tenta de novo de vez em quando.
    static FALTOU: Mutex<Option<Instant>> = Mutex::new(None);
    if matches!(&*r, Some(Err(e)) if e == "driver") { let mut f = FALTOU.lock().unwrap(); if f.get_or_insert_with(Instant::now).elapsed().as_secs() >= 10 { *f = None; *r = None } }
    let r = match r.get_or_insert_with(preparar) { Ok(r) => r, Err(e) => return (None, None, e.clone()) };
    let g = r.vez.com(|| r.d.ler("ioctl_read_smn", 0x0005_9800)).and_then(|v| graus(v as u32, r.ajuste));
    if let (Some(e), true) = (r.d.ler("ioctl_read_msr", 0xC001_029B), r.unidade > 0.0) {
        let (agora, e) = (Instant::now(), e as u32);
        // O contador tem 32 bits e dá a volta. Muito perto da leitura anterior a conta treme.
        match r.antes { Some((q, a)) if agora.duration_since(q).as_millis() < 200 => { let _ = a; } Some((q, a)) => { let w = e.wrapping_sub(a) as f64 * r.unidade / agora.duration_since(q).as_secs_f64(); r.ultima = (w > 0.0 && w < 1000.0).then_some(w as f32); r.antes = Some((agora, e)) } None => r.antes = Some((agora, e)) }
    }
    (g, r.ultima, String::new())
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
    #[test] fn o_modulo_e_o_oficial() { assert!(MODULO.len() == 10652) }
}
