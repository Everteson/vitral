//! Quantos quadros por segundo um programa entrega. O Windows conta cada um por eventos do DirectX, só para administrador. Nada entra no jogo.
use std::{collections::VecDeque, sync::{atomic::{AtomicU32, AtomicU64, Ordering::Relaxed}, Mutex}, thread, time::Instant};
use windows::{core::*, Win32::{Foundation::*, System::{Diagnostics::Etw::*, SystemInformation::GetSystemTimePreciseAsFileTime}}};

const NOME: &str = "Vitral Quadros";
const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
/// Em décimos de milionésimo de segundo, como o Windows marca os eventos.
const SEGUNDO: i64 = 10_000_000;
static DE_QUEM: AtomicU32 = AtomicU32::new(0);
static HORAS: Mutex<VecDeque<i64>> = Mutex::new(VecDeque::new());
static LENDO: AtomicU64 = AtomicU64::new(0);
static PEDIDO: Mutex<Option<Instant>> = Mutex::new(None);

#[repr(C)] struct Ficha { p: EVENT_TRACE_PROPERTIES, nome: [u16; 64] }
fn ficha() -> Ficha {
    let mut f = Ficha { p: EVENT_TRACE_PROPERTIES::default(), nome: [0; 64] };
    f.p.Wnode.BufferSize = size_of::<Ficha>() as u32;
    f.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    f.p.Wnode.ClientContext = 1;
    f.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    f.p.LoggerNameOffset = std::mem::offset_of!(Ficha, nome) as u32;
    (f.p.BufferSize, f.p.MinimumBuffers, f.p.MaximumBuffers, f.p.FlushTimer) = (16, 4, 16, 1);
    f
}
/// Só os eventos de "entreguei um quadro": o resto o Windows nem manda.
#[repr(C)] struct Quais { dentro: u8, sobra: u8, quantos: u16, quais: [u16; 2] }
fn ligar() -> bool {
    desligar();
    unsafe {
        let (mut s, mut f) = (CONTROLTRACE_HANDLE::default(), ficha());
        if StartTraceW(&mut s, &HSTRING::from(NOME), &mut f.p) != ERROR_SUCCESS { return false }
        for (g, quais) in [(DXGI, [42u16, 55]), (D3D9, [1, 1])] {
            let q = Quais { dentro: 1, sobra: 0, quantos: 2, quais };
            let mut d = EVENT_FILTER_DESCRIPTOR { Ptr: &q as *const _ as u64, Size: size_of::<Quais>() as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
            let p = ENABLE_TRACE_PARAMETERS { Version: ENABLE_TRACE_PARAMETERS_VERSION_2, EnableFilterDesc: &mut d, FilterDescCount: 1, ..Default::default() };
            let _ = EnableTraceEx2(s, &g, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, TRACE_LEVEL_VERBOSE as u8, 0, 0, 0, Some(&p));
        }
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
    HORAS.lock().unwrap().clear();
}
unsafe extern "system" fn chegou(e: *mut EVENT_RECORD) {
    let e = &*e;
    let (g, id) = (e.EventHeader.ProviderId, e.EventHeader.EventDescriptor.Id);
    if e.EventHeader.ProcessId != DE_QUEM.load(Relaxed) || !(g == DXGI && matches!(id, 42 | 55) || g == D3D9 && id == 1) { return }
    if id == 42 && !e.UserData.is_null() {
        let dados = std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize);
        if so_pergunta(dados, if e.EventHeader.Flags as u32 & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 { 4 } else { 8 }) { return }
    }
    let mut h = HORAS.lock().unwrap();
    h.push_back(e.EventHeader.TimeStamp);
    if h.len() > 2000 { h.pop_front(); }
}
/// O jogo também chama a entrega só para saber se a tela está livre. Não é um quadro. Vem depois do ponteiro.
fn so_pergunta(dados: &[u8], ponteiro: usize) -> bool { dados.get(ponteiro..ponteiro + 4).is_some_and(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & 1 != 0) }
/// O ritmo do último segundo que chegou. O Windows entrega em lotes de um segundo.
fn ritmo(h: &[i64], agora: i64) -> Option<f32> {
    let fim = *h.last()?;
    if agora - fim > 3 * SEGUNDO { return None }
    let v: Vec<i64> = h.iter().copied().filter(|t| fim - t <= SEGUNDO).collect();
    let dura = fim - *v.iter().min()?;
    (v.len() > 2 && dura > 0).then(|| (v.len() - 1) as f32 * SEGUNDO as f32 / dura as f32)
}
/// Só conta enquanto alguém pede. Chamada pelo relógio do serviço.
pub fn conferir() { let mut p = PEDIDO.lock().unwrap(); if p.is_some_and(|q| q.elapsed().as_secs() >= 6) { *p = None; desligar() } }
pub fn ler(pid: u32) -> Option<f32> {
    { let mut p = PEDIDO.lock().unwrap(); if p.is_some() || ligar() { *p = Some(Instant::now()) } }
    if DE_QUEM.swap(pid, Relaxed) != pid { HORAS.lock().unwrap().clear() }
    let a = unsafe { GetSystemTimePreciseAsFileTime() };
    ritmo(HORAS.lock().unwrap().make_contiguous(), (a.dwHighDateTime as i64) << 32 | a.dwLowDateTime as i64)
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn conta_o_ultimo_segundo() {
        let v: Vec<i64> = (0..200).map(|i| i * SEGUNDO / 100).collect();
        assert!((ritmo(&v, v[199]).unwrap() - 100.0).abs() < 0.5);
        assert!(ritmo(&v, v[199] + 4 * SEGUNDO).is_none() && ritmo(&[], 0).is_none() && ritmo(&v[..2], v[1]).is_none());
    }
    #[test] fn pergunta_nao_e_quadro() { let mut d = vec![9u8; 8]; d.extend([1, 0, 0, 0, 0]); assert!(so_pergunta(&d, 8)); d[8] = 0; assert!(!so_pergunta(&d, 8) && !so_pergunta(&d[..9], 8)); }
}
