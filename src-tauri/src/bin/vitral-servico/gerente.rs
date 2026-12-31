//! No lugar do Gerenciador do Windows. O Windows abre isto quando alguém pede o `taskmgr`, às vezes já como administrador,
//! e por isso ele só faz duas coisas: avisar o Vitral que está aberto e, se o Pulso não aparecer, abrir o do Windows.
//! O que veio na linha de comando é ignorado, e o Vitral nunca é aberto daqui: ele mora na pasta da pessoa, e ganharia poder de administrador.
use std::os::windows::ffi::OsStrExt;
use windows::{core::*, Win32::{Foundation::*, System::{Diagnostics::Debug::*, SystemInformation::GetSystemDirectoryW, Threading::*}, UI::WindowsAndMessaging::*}};
use crate::acordo::{ABRIR_PULSO, PULSO_ABRIU};

struct Alca(HANDLE);
impl Drop for Alca { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

/// O Vitral desta sessão abriu a janela?
fn pelo_vitral(abrir: PCWSTR, abriu: PCWSTR, espera: u32) -> bool {
    unsafe {
        let Ok(a) = OpenEventW(EVENT_MODIFY_STATE, false, abrir).map(Alca) else { return false };
        let Ok(b) = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, abriu).map(Alca) else { return false };
        // Quem foi chamado pela pessoa é este programa; ele passa a vez para a janela do Pulso vir para a frente.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        SetEvent(a.0).is_ok() && WaitForSingleObject(b.0, espera) == WAIT_OBJECT_0
    }
}
/// Abre um programa sem passar de novo pela troca: quem é aberto para depurar não é trocado, e a depuração termina na hora.
fn direto(programa: &std::path::Path, resto: &str) -> Result<u32> {
    let caminho: Vec<u16> = programa.as_os_str().encode_wide().chain([0]).collect();
    let mut linha: Vec<u16> = format!("\"{}\" {resto}", programa.display()).encode_utf16().chain([0]).collect();
    let (s, mut p) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
    unsafe {
        let mut abrir = || CreateProcessW(PCWSTR(caminho.as_ptr()), Some(PWSTR(linha.as_mut_ptr())), None, None, false, DEBUG_ONLY_THIS_PROCESS, None, None, &s, &mut p);
        if let Err(e) = abrir() {
            if WIN32_ERROR::from_error(&e) != Some(ERROR_ELEVATION_REQUIRED) { return Err(e) }
            // Sem poder de administrador, ele abre como a pessoa.
            std::env::set_var("__COMPAT_LAYER", "RunAsInvoker"); abrir()?;
        }
        let (_a, _b) = (Alca(p.hProcess), Alca(p.hThread));
        let _ = AllowSetForegroundWindow(p.dwProcessId);
        let _ = DebugSetProcessKillOnExit(false);
        DebugActiveProcessStop(p.dwProcessId)?;
    }
    Ok(p.dwProcessId)
}
pub fn abrir() {
    if pelo_vitral(ABRIR_PULSO, PULSO_ABRIU, 6000) { return }
    // A pasta do Windows perguntada a ele, e não o caminho que veio no pedido.
    let mut b = [0u16; 300];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    if n > 0 && n < b.len() { let _ = direto(&std::path::PathBuf::from(String::from_utf16_lossy(&b[..n])).join("Taskmgr.exe"), ""); }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn sem_o_vitral_nao_espera() { let t = std::time::Instant::now(); assert!(!pelo_vitral(w!("Local\\VitralTesteNaoExiste"), w!("Local\\VitralTesteNaoExiste2"), 6000) && t.elapsed().as_millis() < 500); }
    #[test] fn espera_a_janela_aparecer() {
        unsafe {
            let (a, b) = (Alca(CreateEventW(None, false, false, w!("Local\\VitralTesteAbrir")).unwrap()), Alca(CreateEventW(None, false, false, w!("Local\\VitralTesteAbriu")).unwrap()));
            assert!(!pelo_vitral(w!("Local\\VitralTesteAbrir"), w!("Local\\VitralTesteAbriu"), 100));
            assert!(WaitForSingleObject(a.0, 0) == WAIT_OBJECT_0);
            SetEvent(b.0).unwrap();
            assert!(pelo_vitral(w!("Local\\VitralTesteAbrir"), w!("Local\\VitralTesteAbriu"), 100));
        }
    }
    /// O programa aberto por fora da troca corre até o fim, solto.
    #[test] fn abre_e_solta() {
        let p = direto(&std::path::PathBuf::from(std::env::var("ComSpec").unwrap()), "/c ping -n 2 127.0.0.1 >nul & exit 7").unwrap();
        unsafe {
            let h = Alca(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, p).unwrap());
            assert!(WaitForSingleObject(h.0, 10_000) == WAIT_OBJECT_0); let mut c = 0; GetExitCodeProcess(h.0, &mut c).unwrap(); assert_eq!(c, 7);
        }
    }
}
