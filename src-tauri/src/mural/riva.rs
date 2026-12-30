//! O RivaTuner escreve os números dele em tudo que desenha pela placa de vídeo, e o papel de parede vira um jogo para ele.
//! Ele já traz um arquivo de duas linhas para o Wallpaper Engine ser ignorado. Aqui se põe um igual para o Vitral, na pasta dele, que é de administrador.
use std::path::PathBuf;
use windows::{core::*, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*}};
use crate::Resposta;

pub const CHAVE: &str = "--riva-ignorar";
fn arquivo() -> Option<PathBuf> {
    let (mut b, mut n) = ([0u16; 400], 800u32);
    // A chave é de administrador, então ninguém sem poder aponta para outra pasta.
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\WOW6432Node\\Unwinder\\RTSS"), w!("InstallDir"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    let d = (r == ERROR_SUCCESS).then(|| PathBuf::from(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).join("Profiles"))?;
    d.is_dir().then(|| d.join("vitral.exe.cfg"))
}
/// Tem o RivaTuner, e ele ainda não sabe do Vitral. Com um arquivo de lá, a escolha já é da pessoa.
pub fn falta() -> bool { arquivo().is_some_and(|a| !a.exists()) }
/// Na cópia aprovada.
pub fn escrever() -> std::io::Result<()> { match arquivo() { Some(a) if !a.exists() => std::fs::write(a, "[Hooking]\r\nEnableHooking=0\r\n"), _ => Ok(()) } }
#[tauri::command(async)]
pub fn mural_riva() -> Resposta<()> {
    if crate::pulso::agir::como_admin(CHAVE)? != 0 || falta() { return Err("Não deu para escrever na pasta do RivaTuner.".into()) }
    // Ele só olha a lista quando a janela nasce.
    super::recomecar();
    Ok(())
}
