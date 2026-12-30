//! Quanto cada programa lê, grava, baixa e envia. O Windows só conta isso para administrador, por eventos.
use std::{collections::HashMap, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}, thread};
use windows::{core::*, Win32::{Foundation::*, System::Diagnostics::Etw::*}};
use crate::{acordo::Trafego, cru};

const NOME: &str = "Vitral Pulso";
const TCP: GUID = GUID::from_u128(0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2);
const UDP: GUID = GUID::from_u128(0xbf3a50c5_a9c9_4988_a005_2df0b7c80f80);
const DISCO: GUID = GUID::from_u128(0x3d6fa8d4_fe05_11d0_9dda_00c04fd7ba7c);
static CONTA: Mutex<Option<HashMap<u32, Trafego>>> = Mutex::new(None);
/// O evento do disco diz a thread, e não o processo.
static FIOS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
static LENDO: AtomicU64 = AtomicU64::new(0);

#[repr(C)] struct Ficha { p: EVENT_TRACE_PROPERTIES, nome: [u16; 64] }
fn ficha() -> Ficha {
    let mut f = Ficha { p: EVENT_TRACE_PROPERTIES::default(), nome: [0; 64] };
    f.p.Wnode.BufferSize = size_of::<Ficha>() as u32;
    f.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    f.p.Wnode.ClientContext = 1;
    // Uma sessão do núcleo só nossa: não mexe na de outros programas de monitoramento.
    f.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
    f.p.EnableFlags = EVENT_TRACE_FLAG_DISK_IO | EVENT_TRACE_FLAG_NETWORK_TCPIP;
    f.p.LoggerNameOffset = std::mem::offset_of!(Ficha, nome) as u32;
    (f.p.BufferSize, f.p.MinimumBuffers, f.p.MaximumBuffers, f.p.FlushTimer) = (64, 4, 32, 1);
    f
}
/// Falso quando o Windows não deixou: a próxima leitura tenta de novo.
fn ligar() -> bool {
    // Uma sessão que sobrou de uma queda continuaria gastando à toa.
    desligar();
    unsafe {
        let (mut s, mut f) = (CONTROLTRACE_HANDLE::default(), ficha());
        if StartTraceW(&mut s, &HSTRING::from(NOME), &mut f.p) != ERROR_SUCCESS { return false }
    }
    thread::spawn(|| unsafe {
        let mut nome: Vec<u16> = NOME.encode_utf16().chain([0]).collect();
        let mut l = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(nome.as_mut_ptr()), ..Default::default() };
        l.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        l.Anonymous2.EventRecordCallback = Some(chegou);
        let h = OpenTraceW(&mut l);
        if h.Value == u64::MAX { return }
        LENDO.store(h.Value, Relaxed);
        let _ = ProcessTrace(&[h], None, None);
    });
    true
}
pub fn desligar() {
    unsafe {
        let h = LENDO.swap(0, Relaxed);
        if h != 0 { let _ = CloseTrace(PROCESSTRACE_HANDLE { Value: h }); }
        let mut f = ficha();
        let _ = ControlTraceW(CONTROLTRACE_HANDLE::default(), &HSTRING::from(NOME), &mut f.p, EVENT_TRACE_CONTROL_STOP);
    }
}
unsafe extern "system" fn chegou(e: *mut EVENT_RECORD) {
    let e = &*e;
    if e.UserData.is_null() { return }
    let dados = std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize);
    let quatro = |i: usize| dados.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (id, g) = (e.EventHeader.EventDescriptor.Opcode, e.EventHeader.ProviderId);
    if let Some((pid, t)) = if g == TCP || g == UDP { da_rede(id, &quatro) } else if g == DISCO { do_disco(id, &quatro) } else { None } {
        let mut c = CONTA.lock().unwrap();
        let c = c.get_or_insert_default().entry(pid).or_default();
        c.le += t.le; c.grava += t.grava; c.desce += t.desce; c.sobe += t.sobe;
    }
}
/// Enviou: 10 no IPv4 e 26 no IPv6. Recebeu é o seguinte. Os dois primeiros campos são o processo e o tamanho.
fn da_rede(id: u8, quatro: &dyn Fn(usize) -> Option<u32>) -> Option<(u32, Trafego)> {
    let n = quatro(4)? as u64;
    let t = match id { 10 | 26 => Trafego { sobe: n, ..Default::default() }, 11 | 27 => Trafego { desce: n, ..Default::default() }, _ => return None };
    Some((quatro(0)?, t))
}
/// 10 leu e 11 gravou. O tamanho é o terceiro campo, e a thread que pediu vem no fim.
fn do_disco(id: u8, quatro: &dyn Fn(usize) -> Option<u32>) -> Option<(u32, Trafego)> {
    let n = quatro(8)? as u64;
    let t = match id { 10 => Trafego { le: n, ..Default::default() }, 11 => Trafego { grava: n, ..Default::default() }, _ => return None };
    let fio = quatro(48)?;
    let mut f = FIOS.lock().unwrap();
    let f = f.get_or_insert_default();
    if let Some(p) = f.get(&fio) { return Some((*p, t)) }
    // Thread nova. Refazer a lista a cada desconhecida pesaria; quem já fechou fica por conta do Windows.
    static REFEITA: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut r = REFEITA.lock().unwrap();
    if r.is_none_or(|q| q.elapsed().as_millis() > 700) { *r = Some(std::time::Instant::now()); f.clear(); cru::todos_e_fios(Some(f)); }
    Some((f.get(&fio).copied().unwrap_or(4), t))
}
static PEDIDO: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// Só conta enquanto alguém pede. Chamada pelo relógio do serviço.
pub fn conferir() { let mut p = PEDIDO.lock().unwrap(); if p.is_some_and(|q| q.elapsed().as_secs() >= 15) { *p = None; desligar() } }
pub fn ler() -> Vec<(u32, Trafego)> {
    { let mut p = PEDIDO.lock().unwrap(); if p.is_some() || ligar() { *p = Some(std::time::Instant::now()) } }
    let mut c = CONTA.lock().unwrap();
    let c = c.get_or_insert_default();
    if c.len() > 600 { let vivos: std::collections::HashSet<u32> = cru::todos().iter().map(|p| p.pid).collect(); c.retain(|p, _| vivos.contains(p)) }
    c.iter().map(|(p, t)| (*p, *t)).collect()
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_os_campos_certos() {
        let com = |v: Vec<u32>| move |i: usize| v.get(i / 4).copied();
        assert_eq!(da_rede(11, &com(vec![77, 1500, 0])), Some((77, Trafego { desce: 1500, ..Default::default() })));
        assert_eq!(da_rede(26, &com(vec![77, 9, 0])), Some((77, Trafego { sobe: 9, ..Default::default() })));
        assert!(da_rede(12, &com(vec![77, 9])).is_none() && da_rede(10, &com(vec![77])).is_none());
        *FIOS.lock().unwrap() = Some(HashMap::from([(5, 123)]));
        let mut v = vec![0u32; 13]; (v[2], v[12]) = (4096, 5);
        assert_eq!(do_disco(11, &com(v)), Some((123, Trafego { grava: 4096, ..Default::default() })));
    }
}
