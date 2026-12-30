//! A lista de processos direto do Windows. Sem nada do resto do Vitral, porque o serviço de administrador usa o mesmo arquivo.
use std::{collections::HashMap, ffi::c_void, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path};
use windows::{core::PWSTR, Win32::{Foundation::CloseHandle, System::Threading::*}};

#[link(name = "ntdll")]
extern "system" { pub fn NtQuerySystemInformation(classe: u32, onde: *mut c_void, tamanho: u32, usado: *mut u32) -> i32; }

/// `SYSTEM_PROCESS_INFORMATION` como o Windows 11 de 64 bits manda.
#[repr(C)]
struct Bruto {
    proximo: u32, threads: u32, privada: i64, falhas_duras: u32, _alto: u32, _ciclos: u64,
    criado: i64, usuario: i64, nucleo: i64, nome_bytes: u16, _nome_max: u16, nome: *const u16,
    prioridade: i32, pid: usize, pai: usize, alcas: u32, sessao: u32, _chave: usize,
    _virtual: [usize; 2], _falhas: u32, _trabalho: [usize; 2], _cotas: [usize; 4], _pagina: [usize; 2], confirmada: usize,
    _ops: [i64; 3], lidos: i64, gravados: i64, _outros: i64,
}
#[repr(C)]
struct Fio { _tempos: [i64; 3], _espera: u32, _inicio: usize, dono: [usize; 2], _prioridade: [i32; 2], _trocas: u32, estado: u32, motivo: u32 }
const _: () = assert!(size_of::<Bruto>() == 256 && size_of::<Fio>() == 80);

#[derive(Clone, Default, Debug)]
pub struct Lido { pub pid: u32, pub pai: u32, /** Em milésimos desde 1970: cabe certo num número da tela. */ pub criado: i64, pub nome: String, pub tempo: i64, pub es: u64, pub mem: u64, pub alcas: u32, pub threads: u32, pub sessao: u32, pub suspenso: bool }
/// Do relógio do Windows para o da tela.
pub fn milesimos(t: i64) -> i64 { if t == 0 { 0 } else { t / 10_000 - 11_644_473_600_000 } }

pub fn todos() -> Vec<Lido> { todos_e_fios(None) }
/// Com um mapa, anota também de que processo é cada thread.
pub fn todos_e_fios(mut donos: Option<&mut HashMap<u32, u32>>) -> Vec<Lido> {
    let mut b: Vec<u64> = vec![0; 96 << 10];
    let mut usado = 0u32;
    loop {
        let r = unsafe { NtQuerySystemInformation(5, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut usado) };
        if r == 0 { break }
        const PEQUENO: i32 = 0xC0000004u32 as i32;
        if r != PEQUENO || b.len() > 8 << 20 { return vec![] }
        b.resize(b.len().max(usado as usize / 8) + (32 << 10), 0);
    }
    let (mut v, mut em, fim) = (Vec::with_capacity(400), 0usize, b.len() * 8);
    while em + size_of::<Bruto>() <= fim {
        // SAFETY: o Windows alinha cada bloco em 8 bytes, e a conta acima garante que ele cabe.
        let p = unsafe { &*((b.as_ptr() as *const u8).add(em) as *const Bruto) };
        let fios = unsafe { (p as *const Bruto).add(1) as *const Fio };
        let cabem = (p.threads as usize).min((fim - em - size_of::<Bruto>()) / size_of::<Fio>());
        let suspenso = cabem > 0 && (0..cabem).all(|i| unsafe { let f = &*fios.add(i); f.estado == 5 && f.motivo == 5 });
        if let Some(d) = donos.as_deref_mut() { for n in 0..cabem { let f = unsafe { &*fios.add(n) }; d.insert(f.dono[1] as u32, f.dono[0] as u32); } }
        if p.pid != 0 {
            let nome = if p.nome.is_null() { "System".into() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p.nome, p.nome_bytes as usize / 2) }) };
            v.push(Lido { pid: p.pid as u32, pai: p.pai as u32, criado: milesimos(p.criado), nome, tempo: p.usuario + p.nucleo, es: (p.lidos + p.gravados) as u64, mem: p.privada.max(0) as u64, alcas: p.alcas, threads: p.threads, sessao: p.sessao, suspenso });
        }
        if p.proximo == 0 { break }
        em += p.proximo as usize;
    }
    v
}

pub fn exe_de(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// Ele e tudo o que nasceu dele, o mais velho primeiro.
pub fn com_filhos(v: &[Lido], pid: u32, criado: i64) -> Vec<(u32, i64)> {
    let mut sai = vec![(pid, criado)];
    let mut k = 0;
    while k < sai.len() {
        let (p, c) = sai[k];
        for x in v { if x.pai == p && x.criado >= c && x.pid != p && !sai.contains(&(x.pid, x.criado)) { sai.push((x.pid, x.criado)) } }
        k += 1;
    }
    sai
}

// ---------- quem usa um arquivo ----------
#[repr(C)] struct Resposta2 { estado: usize, informacao: usize }
#[link(name = "ntdll")]
extern "system" { fn NtQueryInformationFile(h: *mut c_void, r: *mut Resposta2, b: *mut c_void, n: u32, classe: u32) -> i32; }

/// Os processos com este arquivo ou pasta aberto. Olhar não atrapalha ninguém: só pede os atributos, e divide tudo.
pub fn de_um(p: &Path) -> std::io::Result<Vec<u32>> {
    const ATRIBUTOS: u32 = 0x80;
    // Se do outro lado houver um programa, ele não pode agir em nosso nome.
    const SO_SE_IDENTIFICA: u32 = 0x0001_0000;
    const PASTA_E_ATALHO: u32 = 0x0200_0000 | 0x0020_0000;
    let f = std::fs::OpenOptions::new().access_mode(ATRIBUTOS).share_mode(7).security_qos_flags(SO_SE_IDENTIFICA).custom_flags(PASTA_E_ATALHO).open(p)?;
    let mut b = vec![0usize; 128];
    loop {
        let mut r = Resposta2 { estado: 0, informacao: 0 };
        let e = unsafe { NtQueryInformationFile(f.as_raw_handle() as _, &mut r, b.as_mut_ptr() as _, (b.len() * 8) as u32, 47) };
        if e == 0 { break }
        const PEQUENO: i32 = 0xC0000004u32 as i32;
        if e != PEQUENO || b.len() > 1 << 16 { return Ok(vec![]) }
        b.resize(b.len() * 4, 0);
    }
    let n = (b[0] as u32 as usize).min(b.len() - 1);
    let eu = std::process::id();
    Ok(b[1..=n].iter().map(|p| *p as u32).filter(|p| *p != eu && *p != 0).collect())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn filhos_dos_filhos() {
        let l = |pid, pai, criado| Lido { pid, pai, criado, ..Default::default() };
        assert_eq!(com_filhos(&[l(1, 0, 1), l(2, 1, 2), l(3, 2, 3), l(4, 1, 0), l(5, 9, 5)], 1, 1), [(1, 1), (2, 2), (3, 3)]);
    }
    #[test] fn sabe_de_quem_e_cada_thread() { let mut d = HashMap::new(); todos_e_fios(Some(&mut d)); assert_eq!(d.get(&unsafe { GetCurrentThreadId() }), Some(&std::process::id())); }
}
