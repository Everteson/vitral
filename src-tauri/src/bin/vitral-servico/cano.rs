//! O canal por onde o Vitral pede. Só a conta que instalou entra, e nunca pela rede nem de dentro de uma área isolada, como a de uma página da internet.
use std::{fs::File, io::{BufRead, BufReader, Read, Write}, os::windows::io::FromRawHandle, sync::atomic::{AtomicU32, Ordering::SeqCst}, thread};
use windows::{core::*, Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::{Pipes::*, Registry::*}}};
use crate::{acordo::*, cru, kernel, mexer, rastro};

static LIGADOS: AtomicU32 = AtomicU32::new(0);
pub fn ligados() -> u32 { LIGADOS.load(SeqCst) }
const LUGARES: u32 = 4;
/// Uma linha de JSON por pedido, e uma por resposta.
const MAIOR_PEDIDO: usize = 64 << 10;

/// Quem instalou. Fica numa chave que só administrador escreve.
fn dono() -> Option<String> {
    let (mut b, mut n) = ([0u16; 200], 400u32);
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("SYSTEM\\CurrentControlSet\\Services\\{NOME}\\Parameters")), w!("Dono"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    let t = (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))?;
    e_conta(&t).then_some(t)
}
/// Só o número de uma conta de pessoa. Isto vai para dentro de uma regra de acesso, então nada além de dígitos passa.
pub fn e_conta(t: &str) -> bool { t.strip_prefix("S-1-5-21-").or_else(|| t.strip_prefix("S-1-12-1-")).is_some_and(|r| r.len() < 80 && r.split('-').count() == 4 && r.split('-').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))) }
/// Da rede ninguém entra; o sistema manda; o dono lê e escreve, mas não atende no nosso lugar. E programa de confiança baixa nem enxerga.
fn regra(dono: &str) -> String { format!("D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;0x12019b;;;{dono})S:(ML;;NWNRNX;;;ME)") }

struct Descritor(PSECURITY_DESCRIPTOR);
unsafe impl Send for Descritor {}
impl Drop for Descritor { fn drop(&mut self) { unsafe { let _ = LocalFree(Some(HLOCAL(self.0 .0))); } } }
fn um_cano(d: &Descritor, primeiro: bool) -> Result<HANDLE> {
    let s = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0 .0, bInheritHandle: false.into() };
    // O primeiro só nasce se ninguém tomou o nome antes.
    let abrir = if primeiro { PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE } else { PIPE_ACCESS_DUPLEX };
    let h = unsafe { CreateNamedPipeW(&HSTRING::from(CANO), abrir, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, LUGARES, 256 << 10, MAIOR_PEDIDO as u32, 0, Some(&s)) };
    if h.is_invalid() { Err(Error::from_thread()) } else { Ok(h) }
}
pub fn abrir() -> Result<()> {
    let dono = dono().ok_or(Error::from(ERROR_ACCESS_DENIED))?;
    let mut p = PSECURITY_DESCRIPTOR::default();
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(regra(&dono)), SDDL_REVISION_1, &mut p, None)? };
    let d = Descritor(p);
    let primeiro = um_cano(&d, true)?.0 as isize;
    thread::spawn(move || { let mut h = HANDLE(primeiro as _); loop {
        let ligou = unsafe { ConnectNamedPipe(h, None) }.is_ok() || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if !ligou { unsafe { let _ = CloseHandle(h); } } else {
            let quem = h.0 as isize;
            LIGADOS.fetch_add(1, SeqCst);
            thread::spawn(move || { let _ = std::panic::catch_unwind(|| atender(HANDLE(quem as _))); LIGADOS.fetch_sub(1, SeqCst); });
        }
        // Com os lugares tomados, espera um vagar.
        h = loop { match um_cano(&d, false) { Ok(h) => break h, Err(_) => thread::sleep(std::time::Duration::from_millis(200)) } };
    } });
    Ok(())
}
fn atender(h: HANDLE) {
    let mut vitral = 0u32;
    let f = unsafe { File::from_raw_handle(h.0) };
    if unsafe { GetNamedPipeClientProcessId(h, &mut vitral) }.is_err() || vitral == 0 { return }
    let Ok(mut sai) = f.try_clone() else { return };
    let mut entra = BufReader::new(f);
    let mut linha = vec![];
    loop {
        linha.clear();
        match (&mut entra).take(MAIOR_PEDIDO as u64 + 1).read_until(b'\n', &mut linha) { Ok(n) if n > 0 && linha.last() == Some(&b'\n') => {} _ => return }
        // Pedido que não se entende encerra a conversa: ninguém fica tentando.
        let Ok(p) = serde_json::from_slice::<Pedido>(&linha) else { return };
        let Ok(mut r) = serde_json::to_vec(&fazer(p, vitral)) else { return };
        r.push(b'\n');
        if sai.write_all(&r).is_err() { return }
    }
}
/// Nome que acaba em ponto ou espaço também não: o Windows os corta num lugar e não no outro, e a conferência olharia a pasta errada.
/// Só arquivo de um disco deste PC, e sem atalho de pasta no meio: por um atalho, o serviço poderia ser mandado para outro lugar.
fn caminho_local(c: &str) -> bool {
    let b = c.as_bytes();
    const FIXO: u32 = 3;
    if c.len() > 4000 || b.len() < 4 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" || c[3..].contains(':') || c.contains(['/', '\0']) || c.split('\\').any(|p| p.ends_with(['.', ' '])) { return false }
    if unsafe { GetDriveTypeW(&HSTRING::from(&c[..3])) } != FIXO { return false }
    std::path::Path::new(c).ancestors().skip(1).filter(|p| p.parent().is_some()).all(|p| std::fs::symlink_metadata(p).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0))
}
fn fazer(p: Pedido, vitral: u32) -> Volta {
    let feito = |r: std::result::Result<(), String>| r.map_or_else(Volta::Erro, |_| Volta::Feito);
    match p {
        Pedido::Ola => Volta::Versao(VERSAO),
        Pedido::Sensores => { let (graus, watts, falta) = kernel::ler(); Volta::Medida(Medida { trafego: vec![], graus, watts, falta }) }
        Pedido::Preso { caminhos } => Volta::Presos(caminhos.iter().take(4000).map(|c| caminho_local(c).then(|| cru::de_um(std::path::Path::new(c)).ok()).flatten()).collect()),
        Pedido::Medir => { let (graus, watts, falta) = kernel::ler(); Volta::Medida(Medida { trafego: rastro::ler(), graus, watts, falta }) }
        Pedido::Encerrar { alvos, filhos } => { let f = mexer::encerrar(&alvos, filhos, vitral); Volta::Fim(f) }
        Pedido::Suspender { pid, criado, sim } => feito(mexer::suspender(pid, criado, sim, vitral)),
        Pedido::Prioridade { pid, criado, qual } => feito(mexer::prioridade(pid, criado, &qual, vitral)),
        Pedido::Eficiencia { pid, criado, sim } => feito(mexer::eficiencia(pid, criado, sim, vitral)),
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_caminho_deste_pc() {
        let w = std::env::var("SystemRoot").unwrap();
        assert!(caminho_local(&format!("{w}\\System32\\notepad.exe")) && caminho_local(&w));
        for r in ["", "C:\\", "C:", "\\\\servidor\\pasta\\x", "\\\\.\\PhysicalDrive0", "\\\\?\\C:\\x", "C:/x/y", "C:\\x\\..\\y", "C:\\x:fluxo", "C:\\Windows \\x", "C:\\Windows.\\x", "C:\\Windows\\x ", "relativo\\x", "C:\\Documents and Settings\\x", "C:\\nao-existe-123\\x"] { assert!(!caminho_local(r), "{r}") }
    }
    #[test] fn so_conta_de_pessoa_entra_na_regra() {
        assert!(e_conta("S-1-5-21-1726077738-3013129500-2952631316-1001"));
        for r in ["", "S-1-1-0", "S-1-5-18", "S-1-5-32-544", "S-1-5-21-1-2-3-4)(A;;GA;;;WD", "S-1-5-21-1-2-3", "S-1-5-21-1-2-3-", "WD"] { assert!(!e_conta(r), "{r}") }
        let mut p = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(regra("S-1-5-21-1-2-3-4")), SDDL_REVISION_1, &mut p, None).unwrap() }
        drop(Descritor(p));
    }
}
