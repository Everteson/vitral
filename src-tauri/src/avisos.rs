//! Notificações do Windows, para a agenda e para a ilha. Não saem deste PC.
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Foundation::Size, Storage::Streams::IRandomAccessStreamReference, UI::Notifications::{KnownNotificationBindings, Management::*, NotificationKinds, UserNotification}, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};
use crate::{apps, config::Guardada, musica::ler_imagem, pedido, rapido, retrato, vigia};

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Aviso { /** A foto de quem mandou, se o app mandou uma, e se ela é um círculo. */ pub rosto: Option<Arc<str>>, pub redondo: bool, /** A figura grande. */ pub figura: Option<Arc<str>>, pub id: u32, pub app: String, pub app_id: String, pub icone: Option<String>, pub titulo: String, pub texto: String, pub quando: i64, /** Os botões dele, na ordem. */ pub acoes: Vec<String>, /** Dá para responder escrevendo, e isto é o que o app sugere no campo. */ pub campo: Option<String>, /** Ligação e despertador esperam a pessoa. */ pub espera: bool, pub importante: bool, /** A imagem pequena, no aviso da nossa captura. */ pub foto: Option<String> }
/// O pedido de cada aviso, guardado porque o banco do Windows só precisa ser lido uma vez.
type Fotos = (Option<Arc<str>>, Option<Arc<str>>);
static CRUS: Mutex<Option<HashMap<(u32, i64), (pedido::Cru, Fotos)>>> = Mutex::new(None);
fn com_fotos(id: u32, quando: i64, app_id: &str) -> (pedido::Cru, Fotos) {
    if let Some(c) = CRUS.lock().unwrap().get_or_insert_default().get(&(id, quando)) { return c.clone() }
    let lido = pedido::ler(id);
    // Acabou de chegar e ainda não está no banco: tenta de novo na próxima volta.
    let novo = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) - quando < 10_000;
    let c = lido.clone().unwrap_or_default();
    // Já: daqui a pouco o app pode apagar o arquivo.
    let fotos = (c.rosto.as_ref().and_then(|r| retrato::ler(&r.0, app_id, retrato::ROSTO)), c.figura.as_ref().and_then(|f| retrato::ler(f, app_id, retrato::FIGURA)));
    let c = (c, fotos);
    if lido.is_some() || !novo { CRUS.lock().unwrap().get_or_insert_default().insert((id, quando), c.clone()); }
    c
}

static ICONES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
fn erro(e: Error) -> String { e.message() }

fn ouvinte() -> std::result::Result<UserNotificationListener, String> {
    let o = UserNotificationListener::Current().map_err(erro)?;
    let mut acesso = o.GetAccessStatus().map_err(erro)?;
    if acesso == UserNotificationListenerAccessStatus::Unspecified { acesso = o.RequestAccessAsync().and_then(|a| a.join()).map_err(erro)? }
    if acesso != UserNotificationListenerAccessStatus::Allowed { return Err("O Windows não liberou a leitura das notificações.".into()) }
    Ok(o)
}

/// Alguns apps, como o Discord, apagam o aviso do Windows poucos segundos depois, e a pessoa ainda está escrevendo a resposta. O que é
/// preciso para abrir e responder fica lembrado aqui por uma hora, só na memória.
static LEMBRADOS: Mutex<Vec<(Instant, Aviso, pedido::Cru)>> = Mutex::new(vec![]);
fn lembrar(a: &Aviso, c: &pedido::Cru) {
    let mut v = LEMBRADOS.lock().unwrap();
    v.retain(|(t, b, _)| t.elapsed() < Duration::from_secs(3600) && b.id != a.id);
    if v.len() >= 100 { v.remove(0); }
    v.push((Instant::now(), Aviso { rosto: None, figura: None, icone: None, ..a.clone() }, c.clone()));
}
fn achar(id: u32) -> Option<(Aviso, pedido::Cru)> { LEMBRADOS.lock().unwrap().iter().rev().find(|(_, a, _)| a.id == id).map(|(_, a, c)| (a.clone(), c.clone())) }

/// Da mais nova para a mais antiga.
pub fn ler() -> std::result::Result<Vec<Aviso>, String> {
    let lista = ouvinte()?.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).map_err(erro)?;
    // Uma notificação malformada não esconde as outras.
    let mut v: Vec<Aviso> = lista.into_iter().filter_map(|n| um(&n).ok()).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.quando));
    CRUS.lock().unwrap().get_or_insert_default().retain(|k, _| v.iter().any(|a| (a.id, a.quando) == *k));
    Ok(v)
}

fn um(n: &UserNotification) -> Result<Aviso> {
    let app = n.AppInfo()?;
    let app_id = app.AppUserModelId()?.to_string();
    let textos: Vec<String> = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?
        .into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect();
    let info = app.DisplayInfo()?;
    // Só guarda o que deu certo: na partida do PC o Windows às vezes ainda não responde.
    let pronto = ICONES.lock().unwrap().get_or_insert_default().get(&app_id).cloned();
    let icone = pronto.or_else(|| {
        let i = info.GetLogo(Size { Width: 32.0, Height: 32.0 }).and_then(|l| l.cast::<IRandomAccessStreamReference>()).and_then(|l| ler_imagem(&l)).ok()?;
        ICONES.lock().unwrap().get_or_insert_default().insert(app_id.clone(), i.clone());
        Some(i)
    });
    let (id, quando) = (n.Id()?, n.CreationTime()?.UniversalTime / 10_000 - 11_644_473_600_000);
    let (c, (rosto, figura)) = com_fotos(id, quando, &app_id);
    let (campo, tudo) = (c.campo.as_ref().map(|c| c.dica.clone()), c.clone());
    let a = Aviso {
        campo, rosto, figura, redondo: c.rosto.as_ref().is_some_and(|r| r.1),
        id, app: info.DisplayName()?.to_string(), app_id, icone,
        titulo: textos.first().cloned().unwrap_or_default(), texto: textos.get(1..).unwrap_or_default().join("\n"),
        quando, acoes: c.acoes.into_iter().map(|a| a.nome).collect(), espera: matches!(c.cena.as_str(), "incomingCall" | "alarm"), importante: !c.cena.is_empty(), foto: None,
    };
    lembrar(&a, &tudo);
    Ok(a)
}

/// Tira também da central do Windows.
pub fn fechar(id: u32) -> std::result::Result<(), String> { ouvinte()?.RemoveNotification(id).map_err(erro) }
/// Tira tudo, uma por uma: o "limpar tudo" do Windows só funciona em app da loja, e aqui responde que o elemento não existe.
fn limpar() -> std::result::Result<(), String> {
    let o = ouvinte()?;
    let ids = |o: &UserNotificationListener| -> Result<Vec<u32>> { Ok(o.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().filter_map(|n| n.Id().ok()).collect()) };
    // Uma que saiu sozinha no meio do caminho não é problema.
    for id in ids(&o).map_err(erro)? { let _ = o.RemoveNotification(id); }
    // O Windows leva um instante para tirar da lista.
    let mut resta = 0;
    for _ in 0..10 { resta = ids(&o).map_err(erro)?.len(); if resta == 0 { return Ok(()) } thread::sleep(Duration::from_millis(60)) }
    Err(if resta == 1 { "O Windows não deixou tirar uma delas.".into() } else { format!("O Windows não deixou tirar {resta} delas.") })
}

/// Entrega o clique ao app, que abre na conversa. `qual` é um dos botões do aviso. Se o app não recebe cliques, só abre ele.
pub fn abrir(id: u32, qual: Option<usize>) -> std::result::Result<(), String> {
    let (a, c) = achar(id).ok_or("Essa notificação não existe mais.")?;
    let acao = match qual { Some(q) => c.acoes.get(q).cloned().ok_or("Esse botão não existe mais.")?, None => c.clique };
    vigia::adiar_foco(900);
    let mut feito = pedido::entregar(&a.app_id, &acao);
    if feito == Ok(true) && qual.is_none() && pedido::ficou_no_vazio(&a.app_id, &acao) { feito = Ok(false) }
    if let Err(e) = &feito { eprintln!("aviso: {e}") }
    // Fora do menu Iniciar o Windows não acha o app, e abriria a pasta Documentos no lugar.
    if qual.is_none() && feito != Ok(true) { if apps::por_id(&a.app_id).is_none() { return feito.and(Err("Esse app não deixa abrir pela notificação.".into())) } unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("shell:AppsFolder\\{}", a.app_id)), None, SW_SHOWNORMAL); } } else { feito?; }
    // Como no Windows: usou, sai da lista.
    let _ = fechar(id);
    Ok(())
}

/// Para qualquer app, mesmo o que não aceita resposta daqui: abre a conversa e cola o texto, sem enviar. Diz se colou; se não, ele fica copiado.
pub fn levar(id: u32, texto: &str) -> std::result::Result<bool, String> {
    let a = achar(id).map(|(a, _)| a);
    crate::copiados::levar_texto(texto.trim()).map_err(erro)?;
    let Some(a) = a else { return Err("Essa notificação não existe mais. O texto ficou copiado.".into()) };
    abrir(id, None)?;
    let t = Instant::now();
    // Só cola quando é mesmo a janela dele que está na frente, e dá um tempo para a conversa abrir.
    while t.elapsed() < Duration::from_secs(6) {
        thread::sleep(Duration::from_millis(60));
        if crate::dock::da_frente().is_some_and(|d| d.id.eq_ignore_ascii_case(&a.app_id)) { thread::sleep(Duration::from_millis(450)); crate::atalhos::colar(); return Ok(true) }
    }
    Ok(false)
}

/// Envia a resposta escrita, sem abrir o app.
pub fn responder(id: u32, texto: &str) -> std::result::Result<(), String> {
    let texto = texto.trim();
    if texto.is_empty() { return Err("A resposta está vazia.".into()) }
    let (a, c) = achar(id).ok_or("Essa notificação não existe mais.")?;
    let campo = c.campo.ok_or("Esse app não aceita resposta por aqui.")?;
    pedido::responder(&a.app_id, &campo, texto)?;
    let _ = fechar(id);
    Ok(())
}

/// O Windows troca este número a cada aviso que entra ou sai, na mesma hora, e olhar custa 20 milionésimos de segundo. Não tem
/// documentação: se um dia sumir, o vigia volta a perguntar a lista de tempo em tempo.
fn marca() -> Option<u32> {
    #[link(name = "ntdll")]
    unsafe extern "system" { fn NtQueryWnfStateData(nome: *const u64, tipo: *const GUID, escopo: *const std::ffi::c_void, marca: *mut u32, dado: *mut std::ffi::c_void, tam: *mut u32) -> i32; }
    const NOTIFICACOES: u64 = 0x0D83_063E_A3BC_1035;
    let (mut m, mut dado, mut tam) = (0u32, [0u64; 512], 4096u32);
    let r = unsafe { NtQueryWnfStateData(&NOTIFICACOES, std::ptr::null(), std::ptr::null(), &mut m, dado.as_mut_ptr() as _, &mut tam) };
    (r == 0 && m != 0).then_some(m)
}
/// Quantas há agora, para quem só mostra o número.
pub static QUANTOS: AtomicU32 = AtomicU32::new(0);
/// Enquanto tira todas, o vigia espera: senão o número desceria de um em um na tela.
static LIMPANDO: AtomicBool = AtomicBool::new(false);
fn dizer(app: &AppHandle, n: u32) { QUANTOS.store(n, Relaxed); let _ = app.emit("avisos-mudou", n); }
/// A tela fica vazia já, e o Windows tira as dele em seguida.
pub fn limpar_ja(app: &AppHandle) -> std::result::Result<(), String> {
    LIMPANDO.store(true, Relaxed);
    dizer(app, 0);
    let r = limpar();
    LIMPANDO.store(false, Relaxed);
    r
}

/// Manda para a ilha cada notificação nova, e conta a quem mostra a lista ou o número. O evento do Windows só funciona em app da loja.
pub fn vigiar(app: AppHandle) {
    thread::spawn(move || {
        let (mut vistos, mut chegando): (Option<HashSet<u32>>, Vec<(Instant, Aviso)>) = (None, vec![]);
        let (mut ultima, mut leu, mut baloes, mut avisava) = (None, None::<Instant>, Instant::now(), false);
        loop {
            thread::sleep(Duration::from_millis(40));
            // O não perturbe do Windows pode ser mexido por fora, e aí os balões voltariam em dobro.
            if baloes.elapsed() > Duration::from_secs(10) { acertar_baloes(&app, false); baloes = Instant::now() }
            if LIMPANDO.load(Relaxed) { leu = None; continue }
            let m = marca();
            let folga = Duration::from_millis(if m.is_some() { 4000 } else { 800 });
            if m != ultima || leu.is_none_or(|l| l.elapsed() > folga) {
                (ultima, leu) = (m, Some(Instant::now()));
                if let Ok(mut lista) = ler() {
                    // O banco do Windows recebe a foto e os botões uns milésimos depois do aviso.
                    for _ in 0..8 { if vistos.is_none() || lista.iter().all(|a| vistos.as_ref().is_some_and(|v| v.contains(&a.id)) || lido(a)) { break } thread::sleep(Duration::from_millis(15)); if let Ok(l) = ler() { lista = l } }
                    let (ids, c): (HashSet<u32>, _) = (lista.iter().map(|a| a.id).collect(), app.state::<Guardada>().ler());
                    // Na primeira volta, e quando acabam de ligar os recados, tudo é antigo. No não perturbe, fica só guardado na agenda.
                    if let (Some(v), true) = (&vistos, avisava && c.ilha.recados && !c.ilha.silencio) { chegando.extend(lista.iter().rev().filter(|a| !v.contains(&a.id)).map(|a| (Instant::now(), a.clone()))) }
                    avisava = c.ilha.recados;
                    // Desligaram a ligação, ou a pessoa leu no celular.
                    if let Some(v) = &vistos { let foram: Vec<u32> = v.difference(&ids).copied().collect(); if !foram.is_empty() { let _ = app.emit_to("ilha", "recado-saiu", foram); } }
                    if !LIMPANDO.load(Relaxed) && (vistos.as_ref() != Some(&ids) || QUANTOS.load(Relaxed) != ids.len() as u32) { dizer(&app, ids.len() as u32) }
                    vistos = Some(ids);
                }
            }
            // Em jogo também fica só na agenda. Mas a tela da captura cobre tudo por um instante, e o aviso dela chega bem nessa hora: espera um pouco antes de desistir.
            chegando.retain(|(t, _)| t.elapsed() < Duration::from_secs(5));
            if !chegando.is_empty() && !vigia::coberta() { for (_, a) in chegando.drain(..) { let _ = app.emit_to("ilha", "recado", a); } }
        }
    });
}
/// Os detalhes deste já foram lidos do banco?
fn lido(a: &Aviso) -> bool { CRUS.lock().unwrap().get_or_insert_default().contains_key(&(a.id, a.quando)) }

/// Com os recados na ilha, os balões do Windows ficam calados de vez; senão os dois avisam a mesma coisa. Ao sair, volta o modo em que ele estava.
pub fn acertar_baloes(app: &AppHandle, saindo: bool) {
    static SAINDO: Mutex<bool> = Mutex::new(false);
    let mut sai = SAINDO.lock().unwrap();
    if *sai { return }
    *sai = saindo;
    let cfg = app.state::<Guardada>();
    let c = cfg.ler();
    let guardar = |antes: Option<&str>| { let _ = cfg.mudar(serde_json::json!({ "windows": { "focoAntes": antes, "silenciamos": null } })); };
    let feito = rapido::modo_dos_baloes().and_then(|agora| {
        if c.ilha.recados && !saindo {
            if let Some(antes) = calar(&agora, c.windows.foco_antes.as_deref(), c.windows.silenciamos.is_some()) { guardar(Some(&antes)); if agora != rapido::ALARMES { rapido::mudar_baloes(rapido::ALARMES)? } }
        } else if let Some(antes) = &c.windows.foco_antes {
            if agora == rapido::ALARMES { rapido::mudar_baloes(antes)? }
            guardar(None);
        } else if c.windows.silenciamos == Some(true) { if agora == rapido::PRIORIDADE { rapido::mudar_baloes(rapido::LIVRE)? } guardar(None) }
        Ok(())
    });
    if let Err(e) = feito { eprintln!("balões: {e}") }
}
/// O que guardar como "antes", ou nada se já está tudo certo. Se a pessoa mexer no não perturbe do Windows no meio, é essa escolha que volta depois.
fn calar(agora: &str, antes: Option<&str>, versao_antiga: bool) -> Option<String> {
    if agora == rapido::ALARMES { return if antes.is_some() { None } else { Some(rapido::LIVRE.into()) } }
    Some(if versao_antiga && agora == rapido::PRIORIDADE { rapido::LIVRE } else { agora }.into())
}

#[cfg(test)]
mod testes {
    #[test] fn lembra_do_aviso_que_o_app_apagou() {
        let (a, c) = (super::Aviso { id: 4_000_000_001, app_id: "app.teste".into(), ..Default::default() }, crate::pedido::Cru { cena: "x".into(), ..Default::default() });
        super::lembrar(&a, &c); super::lembrar(&a, &c);
        assert_eq!(super::achar(a.id).map(|(a, c)| (a.app_id, c.cena)), Some(("app.teste".into(), "x".into())));
        assert_eq!(super::LEMBRADOS.lock().unwrap().iter().filter(|x| x.1.id == a.id).count(), 1);
        assert!(super::achar(4_000_000_002).is_none());
    }
    use crate::rapido::{ALARMES as A, LIVRE as L, PRIORIDADE as P};
    #[test] fn o_que_volta_depois() {
        assert_eq!(super::calar(L, None, false).as_deref(), Some(L)); assert_eq!(super::calar(P, None, false).as_deref(), Some(P), "a pessoa já não queria balões");
        assert_eq!(super::calar(P, None, true).as_deref(), Some(L), "sobra da versão antiga"); assert_eq!(super::calar(A, Some(L), false), None); assert_eq!(super::calar(A, None, false).as_deref(), Some(L)); assert_eq!(super::calar(P, Some(L), false).as_deref(), Some(P), "mexeu no meio");
    }
    /// Só conta: de quem são os avisos guardados, sem mostrar o que dizem.
    #[test] #[ignore] fn de_quem_sao() {
        eprintln!("balões do Windows: {:?}", crate::rapido::modo_dos_baloes().map_err(|e| e.message()));
        let l = super::ouvinte().unwrap().GetNotificationsAsync(windows::UI::Notifications::NotificationKinds::Toast).unwrap().join().unwrap();
        for n in l { let a = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|x| x.to_string()); let r = super::um(&n); eprintln!("{:?} {a:?} -> {}", n.Id(), match r { Ok(a) => format!("ok titulo {} texto {} icone {} botões {:?} clique {} letras", a.titulo.len(), a.texto.len(), a.icone.is_some(), a.acoes, super::com_fotos(a.id, a.quando, "").0.clique.pedido.len()), Err(e) => format!("ERRO {}", e.message()) }); }
    }
    /// A marca do Windows ainda existe nesta versão? Sem ela o vigia pergunta de tempo em tempo.
    #[test] #[ignore] fn tem_marca() { eprintln!("marca: {:?}", super::marca()); assert!(super::marca().is_some()); }
}
