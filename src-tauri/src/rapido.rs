//! Os botões do painel rápido (Win + A).
use serde::Serialize;
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Registry::*}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::*}}};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Botoes { pub luz_noturna: Option<bool>, pub legendas: bool }

pub fn ler() -> Botoes { Botoes { luz_noturna: ler_luz().map(|d| luz_ligada(&d)), legendas: janela_legendas().is_some() } }

// ---------- luz noturna ----------
// Não há API pública. O estado é um registro binário; ligado, ele leva o campo `10 00` a mais.
const LUZ: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate");

fn ler_luz() -> Option<Vec<u8>> {
    let (mut b, mut n) = (vec![0u8; 256], 256u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, LUZ, w!("Data"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    b.truncate(n as usize);
    formato_conhecido(&b).then_some(b)
}
/// Cabeçalho, marca de tempo em 10..15 e, em 18, o tamanho do miolo, que começa em 19 com `43 42 01 00`.
fn formato_conhecido(d: &[u8]) -> bool {
    d.len() > 25 && d[..4] == [0x43, 0x42, 1, 0] && d[15..18] == [0x2A, 0x2B, 0x0E] && d[19..23] == [0x43, 0x42, 1, 0] && 19 + d[18] as usize <= d.len()
}
fn luz_ligada(d: &[u8]) -> bool { d[23..25] == [0x10, 0x00] }
fn trocar_luz(d: &[u8]) -> Vec<u8> {
    let mut n = d.to_vec();
    if luz_ligada(d) { n.drain(23..25); n[18] -= 2 } else { n.splice(23..23, [0x10, 0x00]); n[18] += 2 }
    // O Windows só aceita um estado mais novo que o anterior. O número é varint: o bit alto de cada byte fica.
    for i in 10..15 { if n[i] & 0x7F != 0x7F { n[i] += 1; break } }
    n
}
pub fn luz(ligar: bool) -> std::result::Result<(), String> {
    let d = ler_luz().ok_or("O Windows guarda a luz noturna de um jeito que ainda não conheço.")?;
    if luz_ligada(&d) == ligar { return Ok(()) }
    let n = trocar_luz(&d);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, LUZ, w!("Data"), REG_BINARY.0, Some(n.as_ptr() as _), n.len() as u32) }.ok().map_err(|e| e.message())
}

// ---------- legendas ao vivo ----------
fn janela_legendas() -> Option<HWND> { unsafe { FindWindowW(w!("LiveCaptionsDesktopWindow"), None).ok() } }
pub fn legendas(ligar: bool) {
    match (janela_legendas(), ligar) {
        (None, true) => abrir_no_windows(w!("LiveCaptions.exe")),
        (Some(h), false) => unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); },
        _ => {}
    }
}

// ---------- o que o Windows só deixa mudar na tela dele ----------
fn abrir_no_windows(alvo: PCWSTR) { unsafe { ShellExecuteW(None, w!("open"), alvo, None, None, SW_SHOWNORMAL); } }
pub fn pagina(qual: &str) -> std::result::Result<(), String> {
    abrir_no_windows(match qual {
        "transmitir" => w!("ms-settings-connectabledevices:devicediscovery"),
        "proximidade" => w!("ms-settings:crossdevice"),
        "acessibilidade" => w!("ms-settings:easeofaccess"),
        "energia" => w!("ms-settings:powersleep"),
        "som" => w!("ms-settings:sound"),
        "luz" => w!("ms-settings:nightlight"),
        "configuracoes" => w!("ms-settings:"),
        "bluetooth" => w!("ms-settings:bluetooth"),
        "rede" => w!("ms-settings:network"),
        "hora" => w!("ms-settings:dateandtime"),
        "captura" => w!("ms-screenclip:"),
        "downloads" => w!("shell:Downloads"),
        "terminal" => w!("wt.exe"),
        "calculadora" => w!("calculator:"),
        "tarefas" => { if crate::pulso::no_lugar() { crate::pulso::abrir(); return Ok(()) } w!("taskmgr.exe") }
        "lixeira" => w!("shell:RecycleBinFolder"),
        _ => return Err(format!("página desconhecida: {qual}")),
    });
    Ok(())
}

pub fn abrir_pasta(p: &std::path::Path) { unsafe { ShellExecuteW(None, w!("explore"), &HSTRING::from(p.as_os_str()), None, None, SW_SHOWNORMAL); } }

/// Só endereço da web: um link salvo nunca vira um programa.
pub fn link(url: &str) -> std::result::Result<(), String> {
    if !endereco_web(url) { return Err("O link precisa começar com https:// ou http://.".into()) }
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL); }
    Ok(())
}
fn endereco_web(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    ["https://", "http://"].iter().any(|p| u.strip_prefix(p).is_some_and(|r| !r.is_empty())) && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

// ---------- não perturbe ----------
// Interface interna do Windows, sem documentação oficial: lê e troca o modo de foco escolhido pela pessoa.
#[windows_core::interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: windows_core::IUnknown {
    fn ler_perfil(&self, perfil: *mut PWSTR) -> HRESULT;
    fn mudar_perfil(&self, perfil: PCWSTR) -> HRESULT;
}
const FOCO: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
pub const LIVRE: &str = "Microsoft.QuietHoursProfile.Unrestricted";
pub const PRIORIDADE: &str = "Microsoft.QuietHoursProfile.PriorityOnly";
/// No "só prioridade" o Windows ainda mostra lembretes, avisos urgentes e os apps que ele acha importantes, como a Captura. Aqui nenhum balão passa.
pub const ALARMES: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";

fn foco() -> Result<IQuietHoursSettings> { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); CoCreateInstance(&FOCO, None, CLSCTX_LOCAL_SERVER) } }
/// Em que modo os balões do Windows estão.
pub fn modo_dos_baloes() -> Result<String> {
    unsafe {
        let mut p = PWSTR::null();
        foco()?.ler_perfil(&mut p).ok()?;
        if p.is_null() { return Err(Error::empty()) }
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(t)
    }
}
pub fn mudar_baloes(modo: &str) -> Result<()> { unsafe { foco()?.mudar_perfil(PCWSTR(HSTRING::from(modo).as_ptr())).ok() } }

#[cfg(test)]
mod testes {
    use super::*;
    const DESLIGADA: [u8; 38] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xD3, 0x9A, 0x9D, 0xD5, 6, 0x2A, 0x2B, 0x0E, 0x10, 0x43, 0x42, 1, 0, 0xC6, 0x14, 0xDA, 0xDB, 0xF6, 0xC9, 0x81, 0xFD, 0xD0, 0xEE, 1, 0, 0, 0, 0];
    #[test]
    fn link_so_abre_pagina() {
        assert!(endereco_web("https://github.com") && endereco_web("HTTP://a.b/c?d=1"));
        for ruim in ["file:///c:/x.exe", "calc.exe", "javascript:alert(1)", "https://", "https://a b", "ms-settings:"] { assert!(!endereco_web(ruim), "{ruim}") }
    }
    #[test]
    fn luz_noturna_vai_e_volta() {
        assert!(formato_conhecido(&DESLIGADA) && !luz_ligada(&DESLIGADA));
        let on = trocar_luz(&DESLIGADA);
        assert!(formato_conhecido(&on) && luz_ligada(&on));
        assert_eq!((on.len(), on[18], on[10]), (40, 0x12, 0xD4));
        let off = trocar_luz(&on);
        assert_eq!((&off[15..], off[10]), (&DESLIGADA[15..], 0xD5));
        assert!(!formato_conhecido(&[0; 38]) && !formato_conhecido(&DESLIGADA[..20]));
    }
}
