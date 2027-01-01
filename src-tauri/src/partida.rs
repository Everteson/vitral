//! Ligar junto com o Windows, e sair com calma quando o instalador pede.
//! O Windows abre a lista de "Ao ligar" uma por uma e sem pressa: medido num PC com 15 nela, o Vitral chegou 47 s depois da barra.
//! A tarefa de login não entra nessa fila. A lista continua valendo: é ela que diz se está ligado, e é a reserva se a tarefa falhar.
use std::{thread::sleep, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Registry::*, TaskScheduler::*, Threading::*, Variant::VARIANT}, UI::WindowsAndMessaging::*}};
use crate::{bandeja, tarefas};

const NOME: PCWSTR = w!("Vitral");
const LIGAR: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Onde o Gerenciador de Tarefas guarda o que a pessoa desligou por lá.
const APROVADOS: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const SAIR: PCWSTR = w!("Local\\VitralSair");
pub const ABRIR: PCWSTR = w!("Local\\VitralAbrir");
pub const GUARDA: PCWSTR = w!("Local\\VitralGuarda");
/// Veio da partida do Windows, e não de um clique.
const PARTIDA: &str = "--inicio";
/// Veio da tarefa de login, na frente da fila.
const CEDO: &str = "--cedo";
fn tem(arg: &str) -> bool { std::env::args().any(|a| a == arg) }
/// Foi o Windows que abriu, por um caminho ou pelo outro.
pub fn sozinho() -> bool { tem(PARTIDA) || tem(CEDO) }
/// A tarefa existe, mas a pessoa desligou o Vitral no Gerenciador de Tarefas: vale o que ela escolheu.
pub fn desistir() -> bool { tem(CEDO) && !ligada() }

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

// ---------- a tarefa de login ----------
/// Cada pessoa do PC tem a dela.
pub fn nome_da_tarefa() -> String { format!("Vitral de {}", std::env::var("USERNAME").unwrap_or_default()) }
fn pasta_das_tarefas() -> Result<(ITaskService, ITaskFolder)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let (s, n): (ITaskService, _) = (CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?, VARIANT::default());
        s.Connect(&n, &n, &n, &n)?;
        let p = s.GetFolder(&BSTR::from("\\"))?;
        Ok((s, p))
    }
}
/// O programa que a tarefa abre hoje. Nada se ela não existe ou está desligada.
fn alvo_da_tarefa(p: &ITaskFolder, nome: &str) -> Option<String> {
    unsafe {
        let t = p.GetTask(&BSTR::from(nome)).ok()?;
        if !t.Enabled().ok()?.as_bool() { return None }
        let mut exe = BSTR::new();
        t.Definition().ok()?.Actions().ok()?.get_Item(1).ok()?.cast::<IExecAction>().ok()?.Path(&mut exe).ok()?;
        Some(exe.to_string())
    }
}
fn por_tarefa(nome: &str, exe: &str) -> Result<()> {
    let (s, p) = pasta_das_tarefas()?;
    if alvo_da_tarefa(&p, nome).is_some_and(|a| a.eq_ignore_ascii_case(exe)) { return Ok(()) }
    let quem = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let (nao, quem) = (VARIANT_BOOL::from(false), BSTR::from(quem));
    unsafe {
        let d = s.NewTask(0)?;
        d.RegistrationInfo()?.SetDescription(&BSTR::from("Abre o Vitral assim que você entra no PC. Dá para desligar nas configurações dele, em Windows."))?;
        let c = d.Settings()?;
        // De fábrica uma tarefa roda com prioridade baixa, morre depois de três dias e não abre na bateria.
        c.SetPriority(4)?; c.SetExecutionTimeLimit(&BSTR::from("PT0S"))?; c.SetDisallowStartIfOnBatteries(nao)?; c.SetStopIfGoingOnBatteries(nao)?;
        c.SetMultipleInstances(TASK_INSTANCES_PARALLEL)?; c.SetAllowHardTerminate(nao)?; c.IdleSettings()?.SetStopOnIdleEnd(nao)?;
        // Dizendo de quem é o login, a pessoa cria sem ser administradora.
        d.Triggers()?.Create(TASK_TRIGGER_LOGON)?.cast::<ILogonTrigger>()?.SetUserId(&quem)?;
        let a = d.Actions()?.Create(TASK_ACTION_EXEC)?.cast::<IExecAction>()?;
        a.SetPath(&BSTR::from(exe))?; a.SetArguments(&BSTR::from(CEDO))?;
        let eu = d.Principal()?;
        eu.SetUserId(&quem)?; eu.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?; eu.SetRunLevel(TASK_RUNLEVEL_LUA)?;
        let n = VARIANT::default();
        p.RegisterTaskDefinition(&BSTR::from(nome), &d, TASK_CREATE_OR_UPDATE.0, &n, &n, TASK_LOGON_INTERACTIVE_TOKEN, &n)?;
    }
    Ok(())
}
fn tirar_tarefa(nome: &str) {
    let Ok((_, p)) = pasta_das_tarefas() else { return };
    unsafe { if p.GetTask(&BSTR::from(nome)).is_ok() { if let Err(e) = p.DeleteTask(&BSTR::from(nome), 0) { eprintln!("partida: {e}") } } }
}
/// Põe ou tira a tarefa, conforme a escolha. Só a cópia que está na lista do Windows mexe: uma de teste não toma o lugar dela.
pub fn acertar(cedo: bool) -> std::result::Result<(), String> {
    let Ok(exe) = std::env::current_exe().map(|e| e.display().to_string()) else { return Ok(()) };
    let Some(linha) = ler(LIGAR, RRF_RT_REG_SZ).map(|v| String::from_utf16_lossy(&v.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect::<Vec<_>>())) else { tirar_tarefa(&nome_da_tarefa()); return Ok(()) };
    if !e_meu(&linha, &exe) { return Ok(()) }
    if cedo { por_tarefa(&nome_da_tarefa(), &exe).map_err(|e| e.message()) } else { tirar_tarefa(&nome_da_tarefa()); Ok(()) }
}
fn e_meu(linha: &str, exe: &str) -> bool { linha.to_lowercase().starts_with(&format!("\"{}\"", exe.to_lowercase())) }
/// `vitral --sem-tarefa`: o desinstalador pede, para não sobrar nada.
pub fn pediram_sem_tarefa() -> bool { let sim = tem("--sem-tarefa"); if sim { tirar_tarefa(&nome_da_tarefa()); crate::palco::desinstalou() } sim }

/// Ligado junto com o Windows, o Vitral pode chegar antes da barra de tarefas, e quase tudo aqui conversa com ela.
/// Enquanto espera, a barra já some para quem a esconde, antes de qualquer tela nossa existir.
pub fn esperar_windows() {
    if !sozinho() { return }
    tarefas::esconder_cedo();
    let t = Instant::now();
    let pronta = || unsafe { !GetShellWindow().is_invalid() && bandeja::barra_real().is_some_and(|b| IsWindowVisible(b).as_bool() || tarefas::ja_vista()) };
    while !pronta() && t.elapsed() < Duration::from_secs(60) { sleep(Duration::from_millis(40)) }
    anotar(t);
}
/// Quando o Vitral abriu e quando a barra ficou pronta, só da última vez, para dar para conferir a demora.
fn anotar(comeco: Instant) {
    let Some(pasta) = std::env::var_os("LOCALAPPDATA").map(|p| std::path::Path::new(&p).join("dev.vitral.app")) else { return };
    let (espera, caminho) = (comeco.elapsed().as_millis(), if tem(CEDO) { "tarefa" } else { "lista" });
    let _ = std::fs::write(pasta.join("partida.txt"), format!("{} pela {caminho}; esperou a barra por {espera} ms\n", jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S")));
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
    fn so_a_da_lista_mexe_na_tarefa() {
        assert!(super::e_meu("\"C:\\A b\\vitral.exe\" --inicio", "c:\\a B\\Vitral.exe") && !super::e_meu("\"C:\\Outro\\vitral.exe\" --inicio", "C:\\A b\\vitral.exe"));
    }
    /// Cria uma de mentira no Windows de verdade, confere e tira: `cargo test tarefa_de_login -- --ignored`.
    #[test] #[ignore]
    fn tarefa_de_login_sem_administrador() {
        let (nome, exe) = ("Vitral teste", "C:\\Windows\\System32\\where.exe");
        super::por_tarefa(nome, exe).unwrap();
        let (_, p) = super::pasta_das_tarefas().unwrap();
        assert_eq!(super::alvo_da_tarefa(&p, nome).as_deref(), Some(exe));
        super::tirar_tarefa(nome);
        assert!(super::alvo_da_tarefa(&p, nome).is_none());
    }
    #[test]
    fn respeita_quem_desligou_pelo_gerenciador_de_tarefas() {
        assert!(super::permitido(None) && super::permitido(Some(&[2, 0, 0])) && super::permitido(Some(&[6])) && !super::permitido(Some(&[3, 0, 0])));
    }
}
