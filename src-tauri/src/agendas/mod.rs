//! As agendas de fora: o Google Agenda e qualquer outra que dê um endereço iCal. Só leitura, sem conta nem login.
//! O endereço vale como senha, então ele e os eventos ficam cifrados pelo Windows (DPAPI), fora do config.json, e nunca voltam para a tela nem aparecem em erro.
mod ical;
use std::{fs, path::PathBuf, sync::{mpsc::{channel, RecvTimeoutError, Sender}, Mutex, OnceLock}, thread, time::Duration};
use jiff::{tz::TimeZone, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::{Array, HSTRING}, Foundation::Uri, Security::Cryptography::CryptographicBuffer, Web::Http::{Filters::*, HttpClient}};
use crate::{config::Guardada, copiados::{agora, cifrar, decifrar}, Resposta};
pub use ical::Evento;

/// Quantos dias para trás e para a frente ficam guardados.
const ANTES: i64 = 62;
const DEPOIS: i64 = 400;
/// Uma agenda de muitos anos tem poucos megas.
const MAIOR: u32 = 40 << 20;
const CORES: usize = 5;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Agenda { id: u64, nome: String, endereco: String, cor: usize, ligada: bool, eventos: Vec<Evento>, /** Quando respondeu pela última vez. */ quando: i64, #[serde(skip)] erro: String }
/// O que a tela vê dela. Sem o endereço.
#[derive(Serialize, Clone, PartialEq)]
pub struct Vista { id: u64, nome: String, cor: usize, ligada: bool, quantos: usize, quando: i64, erro: String }
#[derive(Serialize, Clone, PartialEq)]
pub struct EventoVisto { #[serde(flatten)] evento: Evento, agenda: String, cor: usize }

static LISTA: Mutex<Vec<Agenda>> = Mutex::new(vec![]);
static ARQUIVO: OnceLock<PathBuf> = OnceLock::new();
static CHAMA: OnceLock<Sender<()>> = OnceLock::new();
/// O que as telas já sabem, para não avisar à toa.
static DITO: Mutex<Option<Vec<EventoVisto>>> = Mutex::new(None);

fn abrir(p: PathBuf) -> Vec<Agenda> {
    let Ok(b) = fs::read(&p) else { return vec![] };
    decifrar(&b).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| { let _ = fs::rename(&p, p.with_extension("estragado")); vec![] })
}
fn salvar(l: &[Agenda]) -> Resposta<()> {
    let p = ARQUIVO.get().ok_or("As agendas ainda não abriram.")?;
    let b = cifrar(&serde_json::to_vec(l).map_err(crate::texto)?).map_err(crate::texto)?;
    let novo = p.with_extension("novo");
    fs::write(&novo, b).and_then(|_| fs::rename(novo, p)).map_err(|e| format!("Não consegui guardar: {e}"))
}
fn vistas(l: &[Agenda]) -> Vec<Vista> { let hoje = ZonedDateTime::now().date().to_string(); l.iter().map(|a| Vista { id: a.id, nome: a.nome.clone(), cor: a.cor, ligada: a.ligada, quantos: a.eventos.iter().filter(|e| e.ate_dia >= hoje).count(), quando: a.quando, erro: a.erro.clone() }).collect() }
fn juntos(l: &[Agenda], ligado: bool) -> Vec<EventoVisto> {
    if !ligado { return vec![] }
    let mut v: Vec<_> = l.iter().filter(|a| a.ligada).flat_map(|a| a.eventos.iter().map(|e| EventoVisto { evento: e.clone(), agenda: a.nome.clone(), cor: a.cor })).collect();
    v.sort_by(|a, b| (&a.evento.dia, &a.evento.hora).cmp(&(&b.evento.dia, &b.evento.hora)));
    v
}
fn ligado(app: &AppHandle) -> bool { app.state::<Guardada>().ler().agendas.ligado }
/// Conta para as janelas: a lista sempre, e os eventos só se mudaram.
fn contar(app: &AppHandle) {
    let (v, e) = { let l = LISTA.lock().unwrap(); (vistas(&l), juntos(&l, ligado(app))) };
    let _ = app.emit("agendas", v);
    let mut d = DITO.lock().unwrap();
    if d.as_ref() != Some(&e) { let _ = app.emit("eventos", &e); *d = Some(e) }
}
/// Muda a lista e guarda. Se o disco não deixar, fica como estava.
fn mexer<T>(app: &AppHandle, f: impl FnOnce(&mut Vec<Agenda>) -> Resposta<T>) -> Resposta<T> {
    let r = { let mut l = LISTA.lock().unwrap(); let mut nova = l.clone(); let r = f(&mut nova)?; salvar(&nova)?; *l = nova; r };
    contar(app);
    Ok(r)
}

/// Aceita o que costumam colar, e diz o que está errado no resto.
fn arrumar(t: &str) -> Resposta<String> {
    let t = t.trim();
    let t = match t.split_once("://") { Some((p, r)) if p.eq_ignore_ascii_case("webcal") || p.eq_ignore_ascii_case("webcals") || p.eq_ignore_ascii_case("https") => format!("https://{r}"), _ => return Err("Cole o endereço inteiro, que começa com https://.".into()) };
    if t.contains(char::is_whitespace) { return Err("Tem espaço no meio do endereço. Copie de novo pelo botão do Google.".into()) }
    if t.contains("calendar.google.com") && !t.contains("/ical/") { return Err("Esse é o endereço da página. O que serve é o \"Endereço secreto no formato iCal\", que termina em basic.ics.".into()) }
    Ok(t)
}
/// O e-mail do dono está no endereço do Google: .../ical/nome%40gmail.com/private-.../basic.ics
fn dono(endereco: &str) -> String {
    let Some(t) = endereco.split_once("calendar.google.com/calendar/ical/").and_then(|x| x.1.split('/').next()) else { return String::new() };
    let (mut v, mut c) = (vec![], t.bytes());
    while let Some(b) = c.next() { if b != b'%' { v.push(b); continue } let p = [c.next().unwrap_or(0), c.next().unwrap_or(0)]; if let Some(n) = std::str::from_utf8(&p).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(n) } }
    String::from_utf8_lossy(&v).into_owned()
}
/// Nada dela fica no disco: sem cache e sem cookies. Os erros não levam o endereço.
fn baixar(endereco: &str) -> Resposta<Vec<u8>> {
    let sem_rede = |_| "Sem resposta. Veja se a internet está funcionando.".to_string();
    let r = (|| {
        let f = HttpBaseProtocolFilter::new()?;
        f.SetAllowUI(false)?; f.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
        let c = f.CacheControl()?; c.SetReadBehavior(HttpCacheReadBehavior::NoCache)?; c.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
        let c = HttpClient::Create(&f)?;
        c.DefaultRequestHeaders()?.UserAgent()?.ParseAdd(&HSTRING::from(format!("Vitral/{}", env!("CARGO_PKG_VERSION"))))?;
        c.GetAsync(&Uri::CreateUri(&HSTRING::from(endereco))?)?.join()
    })().map_err(sem_rede)?;
    let n = r.StatusCode().map_err(sem_rede)?.0;
    if n == 404 && endereco.contains("/public/") { return Err("Esse é o endereço público, e a sua agenda é particular. Copie o secreto, que fica logo abaixo dele.".into()) }
    if matches!(n, 401 | 403 | 404 | 410) { return Err("Esse endereço não vale mais. Copie de novo nas configurações da agenda.".into()) }
    if n != 200 { return Err(format!("A agenda respondeu com o erro {n}. Tento de novo mais tarde.")) }
    (|| {
        let b = r.Content()?.ReadAsBufferAsync()?.join()?;
        if b.Length()? > MAIOR { return Ok(Err("Essa agenda é grande demais.".to_string())) }
        let mut v = Array::new(); CryptographicBuffer::CopyToByteArray(&b, &mut v)?; Ok(Ok(v.to_vec()))
    })().map_err(sem_rede)?
}
fn buscar(endereco: &str) -> Resposta<ical::Lida> {
    let (b, hoje, aqui) = (baixar(endereco)?, ZonedDateTime::now().date(), TimeZone::system());
    let (de, ate) = (hoje.checked_sub(ANTES.days()).map_err(crate::texto)?, hoje.checked_add(DEPOIS.days()).map_err(crate::texto)?);
    ical::ler(&b, de, ate, &aqui, &dono(endereco)).ok_or_else(|| "Isso não é uma agenda. O endereço certo termina em .ics.".into())
}
/// Pergunta por todas as ligadas. Diz se alguma falhou.
fn atualizar(app: &AppHandle) -> bool {
    let lista: Vec<(u64, String)> = LISTA.lock().unwrap().iter().filter(|a| a.ligada).map(|a| (a.id, a.endereco.clone())).collect();
    let mut falhou = false;
    for (id, endereco) in lista {
        let r = buscar(&endereco);
        falhou |= r.is_err();
        // Pode ter sido tirada enquanto respondia.
        let _ = mexer(app, |l| { if let Some(a) = l.iter_mut().find(|a| a.id == id) { match r { Ok(x) => { a.eventos = x.eventos; a.quando = agora(); a.erro.clear() } Err(e) => a.erro = e } } Ok(()) });
    }
    falhou
}
/// Quanto esperar. Depois de uma falha, tenta logo, e cada vez com mais calma.
fn espera(minutos: u32, falhas: u32) -> Duration { let m = minutos.clamp(5, 240); Duration::from_secs(60 * if falhas == 0 { m } else { m.min(1 << (falhas - 1).min(7)) } as u64) }

/// Só os eventos já guardados, para a tela de descanso. Quem atualiza é o Vitral.
pub fn so_ler(arquivo: PathBuf) { *LISTA.lock().unwrap() = abrir(arquivo); }
pub fn iniciar(app: AppHandle, arquivo: PathBuf) {
    *LISTA.lock().unwrap() = abrir(arquivo.clone());
    let _ = ARQUIVO.set(arquivo);
    let (chama, ouve) = channel();
    let _ = CHAMA.set(chama);
    thread::spawn(move || {
        // O PC acabou de ligar e a rede pode nem ter subido. Até lá valem os eventos guardados.
        thread::sleep(Duration::from_secs(12));
        let mut falhas = 0;
        loop {
            if ligado(&app) { falhas = if atualizar(&app) { falhas + 1 } else { 0 } }
            if ouve.recv_timeout(espera(app.state::<Guardada>().ler().agendas.minutos, falhas)) == Err(RecvTimeoutError::Disconnected) { return }
            while ouve.try_recv().is_ok() {}
        }
    });
}
/// A pessoa mexeu nas configurações. Ao ligar, atualiza na hora.
pub fn acertar(app: &AppHandle) {
    static ANTES: Mutex<Option<(bool, u32)>> = Mutex::new(None);
    let c = app.state::<Guardada>().ler().agendas;
    let antes = ANTES.lock().unwrap().replace((c.ligado, c.minutos));
    if antes == Some((c.ligado, c.minutos)) { return }
    contar(app);
    if antes.is_some() { chamar() }
}
fn chamar() { if let Some(c) = CHAMA.get() { let _ = c.send(()); } }

#[tauri::command]
pub fn agendas_ler() -> Vec<Vista> { vistas(&LISTA.lock().unwrap()) }
#[tauri::command]
pub fn agendas_eventos(app: AppHandle) -> Vec<EventoVisto> { juntos(&LISTA.lock().unwrap(), ligado(&app)) }
/// Só entra se responder com uma agenda de verdade.
#[tauri::command(async)]
pub fn agendas_por(app: AppHandle, endereco: String) -> Resposta<()> {
    let endereco = arrumar(&endereco)?;
    let repetida = |l: &[Agenda]| l.iter().any(|a| a.endereco == endereco);
    if repetida(&LISTA.lock().unwrap()) { return Err("Essa agenda já está na lista.".into()) }
    let x = buscar(&endereco)?;
    mexer(&app, |l| {
        if repetida(l) { return Err("Essa agenda já está na lista.".into()) }
        // A principal do Google tem o e-mail por nome: não é para ficar à mostra.
        let nome = if x.nome.is_empty() || x.nome.contains('@') { if endereco.contains("calendar.google.com") { "Google Agenda" } else { "Agenda" }.to_string() } else { x.nome };
        let cor = (0..CORES).find(|c| l.iter().all(|a| a.cor != *c)).unwrap_or(l.len() % CORES);
        l.push(Agenda { id: l.iter().map(|a| a.id).max().unwrap_or(0) + 1, nome, endereco: endereco.clone(), cor, ligada: true, eventos: x.eventos, quando: agora(), erro: String::new() });
        Ok(())
    })
}
#[tauri::command(async)]
pub fn agendas_mudar(app: AppHandle, id: u64, ligada: Option<bool>, cor: Option<usize>, nome: Option<String>) -> Resposta<()> {
    mexer(&app, |l| { let a = l.iter_mut().find(|a| a.id == id).ok_or("Essa agenda já saiu.")?; if let Some(x) = ligada { a.ligada = x } if let Some(x) = cor { a.cor = x % CORES } if let Some(x) = nome.map(|n| n.trim().chars().take(40).collect::<String>()).filter(|n| !n.is_empty()) { a.nome = x } Ok(()) })?;
    if ligada == Some(true) { chamar() }
    Ok(())
}
#[tauri::command(async)]
pub fn agendas_tirar(app: AppHandle, id: u64) -> Resposta<()> { mexer(&app, |l| { l.retain(|a| a.id != id); Ok(()) }) }
/// Os painéis pedem ao abrir, e aí só vale se a última resposta já tem uns minutos.
#[tauri::command]
pub fn agendas_olhar(ja: bool) { if ja || LISTA.lock().unwrap().iter().any(|a| a.ligada && agora() - a.quando > 120_000) { chamar() } }

/// A página do Google onde fica o endereço secreto.
#[tauri::command(async)]
pub fn agendas_site() -> Resposta<()> { crate::rapido::link("https://calendar.google.com/calendar/u/0/r/settings") }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_endereco() {
        assert_eq!(arrumar(" webcal://x.com/a.ics ").unwrap(), "https://x.com/a.ics");
        for (t, por) in [("http://x.com/a.ics", "começa com"), ("oi", "começa com"), ("https://calendar.google.com/calendar/u/0/r/settings", "página"), ("https://x.com/a b.ics", "espaço")] { assert!(arrumar(t).unwrap_err().contains(por), "{t}") }
        assert_eq!(dono("https://calendar.google.com/calendar/ical/ana%40exemplo.com/private-abc/basic.ics"), "ana@exemplo.com");
        assert_eq!(dono("https://outro.com/x.ics"), "");
    }
    #[test] fn a_espera() { assert_eq!([0, 1, 2, 5, 9].map(|f| espera(15, f).as_secs() / 60), [15, 1, 2, 15, 15]); assert_eq!(espera(0, 0).as_secs(), 300) }
    #[test] fn guardada_cifrada_e_sem_perder_a_estragada() {
        let p = std::env::temp_dir().join(format!("vitral-agendas-{}", std::process::id()));
        let _ = ARQUIVO.set(p.clone());
        let a = Agenda { id: 1, nome: "Casa".into(), endereco: "https://x.com/segredo.ics".into(), ligada: true, eventos: vec![Evento { texto: "Dentista".into(), ..Default::default() }], ..Default::default() };
        salvar(&[a.clone()]).unwrap();
        let cru = String::from_utf8_lossy(&fs::read(&p).unwrap()).into_owned();
        assert!(!cru.contains("segredo") && !cru.contains("Dentista"));
        assert_eq!(abrir(p.clone())[0].endereco, a.endereco);
        assert!(!serde_json::to_string(&(vistas(&[a.clone()]), juntos(&[a], true))).unwrap().contains("segredo"), "o endereço não vai para a tela");
        fs::write(&p, "x").unwrap(); assert!(abrir(p.clone()).is_empty()); assert!(p.with_extension("estragado").exists());
        fs::remove_file(p.with_extension("estragado")).unwrap();
    }
    /// Os feriados do Google, de verdade. `cargo test agendas -- --ignored --nocapture`
    #[test] #[ignore] fn a_de_verdade() {
        let x = buscar("https://calendar.google.com/calendar/ical/pt.brazilian%23holiday%40group.v.calendar.google.com/public/basic.ics").unwrap();
        println!("{}: {} eventos, {:?}", x.nome, x.eventos.len(), x.eventos.iter().take(4).map(|e| (&e.dia, &e.texto)).collect::<Vec<_>>());
        assert!(x.eventos.iter().any(|e| e.texto.contains("Natal")));
        assert!(buscar("https://calendar.google.com/calendar/ical/ninguem-aqui-xyz%40gmail.com/public/basic.ics").err().unwrap().contains("público"));
        assert!(buscar("https://example.com/").err().unwrap().contains("não é uma agenda"));
    }
}
