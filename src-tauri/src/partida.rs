//! Ligar junto com o Windows, e sair com calma quando o instalador pede.
use std::{thread::sleep, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::{Registry::*, Threading::*}, UI::WindowsAndMessaging::*}};
use crate::bandeja;

const NOME: PCWSTR = w!("Vitral");
const LIGAR: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Onde o Gerenciador de Tarefas guarda o que a pessoa desligou por lá.
const APROVADOS: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const SAIR: PCWSTR = w!("Local\\VitralSair");
pub const ABRIR: PCWSTR = w!("Local\\VitralAbrir");
pub const GUARDA: PCWSTR = w!("Local\\VitralGuarda");
/// Veio da partida do Windows, e não de um clique.
const PARTIDA: &str = "--inicio";

fn ler(chave: PCWSTR, tipo: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let mut n = 0u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, chave, NOME, tipo, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(HKEY_CURRENT_USER, chave, NOME, tipo, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
/// Ímpar no primeiro byte é "desativado" no Gerenciador de Tarefas.
fn permitido(aprovado: Option<&[u8]>) -> bool { aprovado.and_then(|v| v.first()).is_none_or(|b| b % 2 == 0) }
pub fn ligada() -> bool { ler(LIGAR, RRF_RT_REG_SZ).is_some() && permitido(ler(APROVADOS, RRF_RT_REG_BINARY).as_deref()) }

pub fn mudar(ligar: bool) -> std::result::Result<(), String> {
    let feito = unsafe {
        if ligar {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let linha = HSTRING::from(format!("\"{}\" {PARTIDA}", exe.display()));
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APROVADOS, NOME);
            RegSetKeyValueW(HKEY_CURRENT_USER, LIGAR, NOME, REG_SZ.0, Some(linha.as_ptr() as _), (linha.len() as u32 + 1) * 2)
        } else { match RegDeleteKeyValueW(HKEY_CURRENT_USER, LIGAR, NOME) { ERROR_FILE_NOT_FOUND => ERROR_SUCCESS, e => e } }
    };
    feito.ok().map_err(|e| e.message())
}

/// Ligado junto com o Windows, o Vitral pode chegar antes da barra de tarefas, e quase tudo aqui conversa com ela.
pub fn esperar_windows() {
    if !std::env::args().any(|a| a == PARTIDA) { return }
    let t = Instant::now();
    let pronta = || unsafe { !GetShellWindow().is_invalid() && bandeja::barra_real().is_some_and(|b| IsWindowVisible(b).as_bool()) };
    while !pronta() && t.elapsed() < Duration::from_secs(60) { sleep(Duration::from_millis(250)) }
    // Um respiro para os apps da bandeja se registrarem na barra de verdade.
    if t.elapsed() > Duration::from_millis(400) { sleep(Duration::from_secs(2)) }
}

/// `vitral --sair`: pede para a cópia aberta sair do jeito normal e só termina quando ela saiu e a barra do Windows voltou.
/// Encerrada à força pelo instalador, ela e a guarda morreriam juntas e a pessoa ficaria sem barra.
pub fn pediram_para_sair() -> bool {
    if !std::env::args().any(|a| a == "--sair") { return false }
    let existe = |nome| unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, nome) }.map(|h| unsafe { let _ = CloseHandle(h); }).is_ok();
    if let Ok(e) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, SAIR) } { unsafe { let _ = SetEvent(e); let _ = CloseHandle(e); } }
    let t = Instant::now();
    while (existe(ABRIR) || existe(GUARDA)) && t.elapsed() < Duration::from_secs(12) { sleep(Duration::from_millis(100)) }
    // O arquivo do programa só fica livre um instante depois de o processo terminar.
    sleep(Duration::from_millis(300));
    true
}
pub fn vigiar_saida(app: tauri::AppHandle) {
    std::thread::spawn(move || unsafe {
        let Ok(e) = CreateEventW(None, false, false, SAIR) else { return };
        if WaitForSingleObject(e, INFINITE) == WAIT_OBJECT_0 { app.exit(0) }
    });
}
/// Existe enquanto a cópia que devolve a barra estiver viva: ninguém fecha, o Windows fecha quando ela termina.
pub fn marcar_guarda() { unsafe { let _ = CreateEventW(None, true, false, GUARDA); } }

#[cfg(test)]
mod testes {
    #[test]
    fn respeita_quem_desligou_pelo_gerenciador_de_tarefas() {
        assert!(super::permitido(None) && super::permitido(Some(&[2, 0, 0])) && super::permitido(Some(&[6])) && !super::permitido(Some(&[3, 0, 0])));
    }
}
