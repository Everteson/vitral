//! O diário do NTFS: o Windows anota cada arquivo que nasce, some ou troca de nome. Sem ser administrador ele não diz o nome, mas diz a pasta, e reler a pasta basta.
use std::collections::HashSet;
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}}};

pub struct Diario { raiz: isize, pub id: u64, pub usn: i64 }
unsafe impl Send for Diario {}
#[derive(Debug, PartialEq)]
pub enum Falta { /** Encheu e jogou fora o que ainda não lemos, ou começou de novo. */ Perdeu, Erro }

impl Diario {
    /// Nada quando o disco não tem diário: cartão, pendrive, ou o Windows nunca ligou nele.
    pub fn abrir(raiz: &str) -> Option<Self> {
        unsafe {
            let h = CreateFileW(&HSTRING::from(format!("{raiz}\\")), FILE_TRAVERSE.0 | FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).ok()?;
            let mut d = Self { raiz: h.0 as isize, id: 0, usn: 0 };
            let (id, _, proximo) = d.estado()?;
            (d.id, d.usn) = (id, proximo);
            Some(d)
        }
    }
    fn h(&self) -> HANDLE { HANDLE(self.raiz as _) }
    /// O número dele, o mais velho que ainda guarda e o próximo.
    pub fn estado(&self) -> Option<(u64, i64, i64)> {
        let (mut j, mut n) = (USN_JOURNAL_DATA_V0::default(), 0);
        unsafe { DeviceIoControl(self.h(), FSCTL_QUERY_USN_JOURNAL, None, 0, Some(&mut j as *mut _ as _), size_of_val(&j) as u32, Some(&mut n), None) }.ok()?;
        Some((j.UsnJournalID, j.FirstUsn, j.NextUsn))
    }
    /// As pastas em que algo nasceu, sumiu ou trocou de nome desde a última leitura.
    pub fn ler(&mut self) -> std::result::Result<HashSet<u64>, Falta> {
        const NOMES: u32 = USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME;
        let (mut v, mut b) = (HashSet::new(), vec![0u64; 16 << 10]);
        loop {
            let pedido = READ_USN_JOURNAL_DATA_V0 { StartUsn: self.usn, ReasonMask: NOMES, UsnJournalID: self.id, ..Default::default() };
            let mut n = 0u32;
            if let Err(e) = unsafe { DeviceIoControl(self.h(), FSCTL_READ_UNPRIVILEGED_USN_JOURNAL, Some(&pedido as *const _ as _), size_of_val(&pedido) as u32, Some(b.as_mut_ptr() as _), (b.len() * 8) as u32, Some(&mut n), None) } {
                return Err(match WIN32_ERROR::from_error(&e) { Some(ERROR_JOURNAL_ENTRY_DELETED | ERROR_JOURNAL_NOT_ACTIVE | ERROR_JOURNAL_DELETE_IN_PROGRESS | ERROR_INVALID_PARAMETER) => Falta::Perdeu, _ => Falta::Erro });
            }
            let lido = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) };
            let Some(proximo) = pastas(lido, &mut v) else { return Err(Falta::Erro) };
            if proximo <= self.usn { return Ok(v) }
            self.usn = proximo;
        }
    }
    /// O caminho de uma pasta pelo número. Nada se ela já sumiu, ou se não podemos ver.
    pub fn onde(&self, numero: u64) -> Option<String> {
        unsafe {
            let id = FILE_ID_DESCRIPTOR { dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: FileIdType, Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: numero as i64 } };
            let h = OpenFileById(self.h(), &id, FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, FILE_FLAG_BACKUP_SEMANTICS).ok()?;
            let mut b = vec![0u16; 1024];
            let mut n = GetFinalPathNameByHandleW(h, &mut b, VOLUME_NAME_DOS) as usize;
            if n > b.len() { b.resize(n + 1, 0); n = GetFinalPathNameByHandleW(h, &mut b, VOLUME_NAME_DOS) as usize }
            let _ = CloseHandle(h);
            if n == 0 || n > b.len() { return None }
            Some(String::from_utf16_lossy(&b[..n]).trim_start_matches("\\\\?\\").to_string())
        }
    }
}
impl Drop for Diario { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.h()); } } }
/// Os oito primeiros bytes dizem onde continuar; depois vem um registro atrás do outro.
fn pastas(b: &[u8], v: &mut HashSet<u64>) -> Option<i64> {
    let u64_em = |i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?));
    let proximo = u64_em(0)? as i64;
    let mut i = 8;
    while i + 60 <= b.len() {
        let tam = u32::from_le_bytes(b[i..i + 4].try_into().ok()?) as usize;
        if tam < 60 || i + tam > b.len() { break }
        // A versão 2 é a do NTFS.
        if b[i + 4] == 2 { v.insert(u64_em(i + 16)?); }
        i += tam;
    }
    Some(proximo)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn percorre_os_registros() {
        let mut b = 500i64.to_le_bytes().to_vec(); for dona in [11u64, 12, 11] { let mut r = vec![0u8; 64]; r[0] = 64; r[4] = 2; r[16..24].copy_from_slice(&dona.to_le_bytes()); b.extend(r) }
        let mut v = HashSet::new(); assert_eq!(pastas(&b, &mut v), Some(500)); assert_eq!(v, [11, 12].into()); let mut c = v.clone(); assert_eq!(pastas(&b[..70], &mut c), Some(500)); b[8] = 0; assert_eq!(pastas(&b, &mut c), Some(500)); assert_eq!(pastas(&[1, 2], &mut c), None);
    }
    /// No disco de verdade: o Windows conta que a pasta mudou, e diz qual é.
    #[test] fn ve_um_arquivo_nascer() {
        let p = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("vitral-diario-{}", std::process::id())); std::fs::create_dir_all(&p).unwrap(); let c = p.to_string_lossy().trim_start_matches("\\\\?\\").to_string();
        let Some(mut d) = Diario::abrir(&c[..2]) else { return std::fs::remove_dir_all(p).unwrap() }; d.ler().unwrap(); std::fs::write(p.join("nasci.txt"), "x").unwrap();
        let v = d.ler().unwrap(); assert!(v.iter().any(|n| d.onde(*n).is_some_and(|o| o.eq_ignore_ascii_case(&c))), "{} pastas", v.len()); d.usn = 1; assert_eq!(d.ler(), Err(Falta::Perdeu)); std::fs::remove_dir_all(p).unwrap();
    }
}
