//! A saúde dos discos, do jeito que eles mesmos contam. Só lê, e sem administrador.
//! Cada fabricante guarda os números do seu jeito: o que não dá para saber com certeza fica de fora.
use std::{collections::HashMap, fs::File, os::windows::io::AsRawHandle, sync::Mutex, time::{Duration, Instant}};
use serde::Serialize;
use windows::Win32::{Foundation::HANDLE, System::{Ioctl::*, IO::DeviceIoControl}};

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Saude { /** O próprio disco avisa que vai falhar. */ pub falha: bool, pub horas: Option<u32>, pub ligou: Option<u32>, /** Quanto resta, de 0 a 100. */ pub vida: Option<u8>, /** Bytes gravados na vida toda. */ pub gravou: Option<u64>, /** Setores trocados por reservas. */ pub trocados: Option<u64>, /** Setores que ele não conseguiu ler e ainda espera. */ pub ruins: Option<u64>, /** Leituras que nem ele conseguiu consertar. */ pub perdidas: Option<u64>, #[serde(skip)] pub graus: Option<i16> }

/// O setor SMART: 30 fichas de 12 bytes, a partir do terceiro byte. Número, dois de marca, valor de agora, o pior, e seis crus.
fn sata(b: &[u8; 512], falha: bool, modelo: &str, prato: bool) -> Option<Saude> {
    let mut f: HashMap<u8, (u8, u64)> = HashMap::new();
    for x in b[2..362].chunks_exact(12) { if x[0] != 0 { f.insert(x[0], (x[3], x[5..11].iter().rev().fold(0, |a, c| a << 8 | *c as u64))); } }
    if f.is_empty() { return None }
    let cru = |n: u8| f.get(&n).map(|x| x.1);
    let baixo = |n: u8| cru(n).map(|v| v as u32);
    let modelo = modelo.to_uppercase();
    Some(Saude {
        falha,
        // Os de cima guardam minutos em alguns.
        horas: baixo(9).filter(|h| *h < 200_000), ligou: baixo(12).filter(|n| *n < 1_000_000),
        // Só quando os dois jeitos de contar concordam: 94 de vida com 6 de uso.
        vida: f.get(&231).filter(|(v, r)| !prato && *v <= 100 && *r == 100 - *v as u64).map(|x| x.0),
        gravou: cru(241).filter(|v| *v > 0).and_then(|v| if v > 1 << 30 { v.checked_mul(512) } else if !prato && ["SANDISK", "WDC", "HS-SSD"].iter().any(|m| modelo.starts_with(m)) { Some(v << 30) } else { None }),
        trocados: baixo(5).map(u64::from), ruins: baixo(197).map(u64::from), perdidas: cru(187).map(|v| v & 0xFFFF),
        graus: cru(194).or(cru(190)).map(|v| (v & 0xFF) as i16).filter(|g| (1..=110).contains(g)),
    })
}
/// A folha de saúde do NVMe, igual em todos.
fn nvme(b: &[u8; 512]) -> Option<Saude> {
    let n = |o: usize| u128::from_le_bytes(b[o..o + 16].try_into().unwrap());
    if b.iter().all(|x| *x == 0) { return None }
    let graus = u16::from_le_bytes([b[1], b[2]]) as i16;
    Some(Saude { falha: b[0] & 0b1_1100 != 0, horas: u32::try_from(n(128)).ok(), ligou: u32::try_from(n(112)).ok(), vida: Some(100u8.saturating_sub(b[5])), gravou: u64::try_from(n(48)).ok().and_then(|v| v.checked_mul(512_000)), perdidas: u64::try_from(n(160)).ok(), graus: Some(graus - 273).filter(|g| (1..=110).contains(g)), ..Default::default() })
}
fn perguntar(n: u32) -> Option<Saude> {
    let u = super::pecas::disco(n, vec![])?;
    let f = super::pecas::abrir(&format!("\\\\.\\PhysicalDrive{n}"))?;
    if u.tipo.ends_with("NVMe") { return nvme(&folha_nvme(&f)?) }
    if !u.tipo.ends_with("SATA") { return None }
    let (mut b, mut n) = ([0u32; 129], 0u32);
    unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), IOCTL_STORAGE_PREDICT_FAILURE, None, 0, Some(b.as_mut_ptr() as _), 516, Some(&mut n), None) }.ok()?;
    if n < 516 { return None }
    let bytes: Vec<u8> = b[1..].iter().flat_map(|x| x.to_le_bytes()).collect();
    sata(bytes[..].try_into().ok()?, b[0] != 0, &u.modelo, u.tipo.starts_with("HD"))
}
fn folha_nvme(f: &File) -> Option<[u8; 512]> {
    // A pergunta e a resposta usam o mesmo espaço: 8 bytes de cabeça, 40 do pedido e a folha.
    #[repr(C, align(8))] struct Troca { cabeca: [u32; 2], pedido: STORAGE_PROTOCOL_SPECIFIC_DATA, folha: [u8; 512] }
    let mut t = Troca { cabeca: [StorageDeviceProtocolSpecificProperty.0 as u32, PropertyStandardQuery.0 as u32], pedido: STORAGE_PROTOCOL_SPECIFIC_DATA { ProtocolType: ProtocolTypeNvme, DataType: NVMeDataTypeLogPage.0 as u32, ProtocolDataRequestValue: 2, ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32, ProtocolDataLength: 512, ..Default::default() }, folha: [0; 512] };
    let (p, tam, mut n) = (&mut t as *mut Troca as *mut core::ffi::c_void, size_of::<Troca>() as u32, 0u32);
    unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), IOCTL_STORAGE_QUERY_PROPERTY, Some(p), tam, Some(p), tam, Some(&mut n), None) }.ok()?;
    (n >= tam && t.pedido.ProtocolDataLength >= 512).then_some(t.folha)
}
/// Muda devagar: uma pergunta por minuto para cada disco. Só para os comandados pelos drivers do próprio Windows.
pub fn de(n: u32, confio: &[u32]) -> Option<Saude> {
    static S: Mutex<Option<HashMap<u32, (Instant, Option<Saude>)>>> = Mutex::new(None);
    if !confio.contains(&n) { return None }
    if let Some((q, s)) = S.lock().unwrap().get_or_insert_default().get(&n) { if q.elapsed() < Duration::from_secs(60) { return s.clone() } }
    let s = perguntar(n);
    S.lock().unwrap().get_or_insert_default().insert(n, (Instant::now(), s.clone()));
    s
}
#[cfg(test)]
mod testes {
    use super::*;
    fn setor(f: &[(u8, u8, u64)]) -> [u8; 512] { let mut b = [0u8; 512]; for (i, (n, v, r)) in f.iter().enumerate() { let o = 2 + i * 12; b[o] = *n; b[o + 3] = *v; b[o + 5..o + 11].copy_from_slice(&r.to_le_bytes()[..6]) } b }
    #[test] fn le_a_ficha() {
        let s = sata(&setor(&[(5, 100, 0), (9, 100, 4274), (12, 100, 1089), (194, 31, 0x23_0017_001F), (197, 100, 0), (231, 94, 6), (241, 100, 34161)]), false, "HS-SSD-E100N 512G", false).unwrap();
        assert_eq!((s.vida, s.horas, s.ligou, s.graus, s.gravou, s.ruins, s.falha), (Some(94), Some(4274), Some(1089), Some(31), Some(34161 << 30), Some(0), false));
        // Vida que não fecha com o uso, e unidade que não se conhece, ficam de fora.
        let s = sata(&setor(&[(231, 94, 50), (241, 100, 34161)]), true, "OUTRA MARCA", false).unwrap();
        assert!(s.vida.is_none() && s.gravou.is_none() && s.falha);
        // HD conta em setores.
        assert_eq!(sata(&setor(&[(241, 100, 161_122_964_688), (187, 86, 14)]), false, "ST1000DM010", true).map(|s| (s.gravou, s.perdidas)), Some((Some(161_122_964_688 * 512), Some(14))));
        assert!(sata(&[0; 512], false, "", false).is_none());
    }
    #[test] fn le_a_folha_do_nvme() {
        let mut b = [0u8; 512];
        b[1..3].copy_from_slice(&(273u16 + 45).to_le_bytes()); b[5] = 7; b[48] = 10; b[112] = 3; b[128] = 200;
        let s = nvme(&b).unwrap();
        assert_eq!((s.vida, s.graus, s.gravou, s.ligou, s.horas, s.falha), (Some(93), Some(45), Some(5_120_000), Some(3), Some(200), false));
        b[0] = 4; b[5] = 255; let s = nvme(&b).unwrap(); assert!(s.falha && s.vida == Some(0) && nvme(&[0; 512]).is_none());
        assert_eq!(size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>(), 40);
    }
}
