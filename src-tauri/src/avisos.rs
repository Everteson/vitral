//! Notificações do Windows, para a agenda e para a ilha. Não saem deste PC.
use std::{collections::{HashMap, HashSet}, sync::Mutex, thread, time::Duration};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Foundation::Size, Storage::Streams::IRandomAccessStreamReference, UI::Notifications::{KnownNotificationBindings, Management::*, NotificationKinds, UserNotification}, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};
use crate::{config::Guardada, musica::ler_imagem, rapido, vigia};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Aviso { pub id: u32, pub app: String, pub app_id: String, pub icone: Option<String>, pub titulo: String, pub texto: String, pub quando: i64 }

static ICONES: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
fn erro(e: Error) -> String { e.message() }

fn ouvinte() -> std::result::Result<UserNotificationListener, String> {
    let o = UserNotificationListener::Current().map_err(erro)?;
    let mut acesso = o.GetAccessStatus().map_err(erro)?;
    if acesso == UserNotificationListenerAccessStatus::Unspecified { acesso = o.RequestAccessAsync().and_then(|a| a.join()).map_err(erro)? }
    if acesso != UserNotificationListenerAccessStatus::Allowed { return Err("O Windows não liberou a leitura das notificações.".into()) }
    Ok(o)
}

/// Da mais nova para a mais antiga.
pub fn ler() -> std::result::Result<Vec<Aviso>, String> {
    let lista = ouvinte()?.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).map_err(erro)?;
    // Uma notificação malformada não esconde as outras.
    let mut v: Vec<Aviso> = lista.into_iter().filter_map(|n| um(&n).ok()).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.quando));
    Ok(v)
}

fn um(n: &UserNotification) -> Result<Aviso> {
    let app = n.AppInfo()?;
    let app_id = app.AppUserModelId()?.to_string();
    let textos: Vec<String> = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?
        .into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect();
    let info = app.DisplayInfo()?;
    let icone = ICONES.lock().unwrap().get_or_insert_default().entry(app_id.clone())
        .or_insert_with(|| info.GetLogo(Size { Width: 32.0, Height: 32.0 }).and_then(|l| l.cast::<IRandomAccessStreamReference>()).and_then(|l| ler_imagem(&l)).ok()).clone();
    Ok(Aviso {
        id: n.Id()?, app: info.DisplayName()?.to_string(), app_id, icone,
        titulo: textos.first().cloned().unwrap_or_default(), texto: textos.get(1..).unwrap_or_default().join("\n"),
        quando: n.CreationTime()?.UniversalTime / 10_000 - 11_644_473_600_000,
    })
}

pub fn quantos() -> u32 {
    ouvinte().ok().and_then(|o| o.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).and_then(|l| l.Size()).ok()).unwrap_or(0)
}

/// Tira também da central do Windows.
pub fn fechar(id: u32) -> std::result::Result<(), String> { ouvinte()?.RemoveNotification(id).map_err(erro) }
pub fn limpar() -> std::result::Result<(), String> { ouvinte()?.ClearNotifications().map_err(erro) }

/// Abre o app que mandou a notificação.
pub fn abrir(id: u32) -> std::result::Result<(), String> {
    let app_id = ler()?.into_iter().find(|a| a.id == id).ok_or("Essa notificação não existe mais.")?.app_id;
    unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("shell:AppsFolder\\{app_id}")), None, SW_SHOWNORMAL); }
    Ok(())
}

/// Manda para a ilha cada notificação nova. O evento do Windows só funciona em app da loja, então confere de tempo em tempo.
pub fn vigiar(app: AppHandle) {
    thread::spawn(move || {
        let mut vistos: Option<HashSet<u32>> = None;
        loop {
            let c = app.state::<Guardada>().ler();
            if !c.ilha.recados { vistos = None; thread::sleep(Duration::from_secs(2)); continue }
            if let Ok(lista) = ler() {
                let ids: HashSet<u32> = lista.iter().map(|a| a.id).collect();
                // Na primeira volta tudo é antigo. Em jogo ou no não perturbe, fica só guardado na agenda.
                if let (Some(v), false, false) = (&vistos, c.ilha.silencio, vigia::coberta()) {
                    for a in lista.iter().rev().filter(|a| !v.contains(&a.id)) { let _ = app.emit_to("ilha", "recado", a); }
                }
                vistos = Some(ids);
            }
            thread::sleep(Duration::from_millis(1200));
        }
    });
}

/// Deixa os balões do Windows de acordo com a opção. Se a pessoa já tinha ligado o não perturbe, não mexe.
pub fn acertar_baloes(app: &AppHandle, saindo: bool) {
    let cfg = app.state::<Guardada>();
    let c = cfg.ler();
    let calar = c.ilha.recados && !saindo;
    if calar == c.windows.silenciamos { return }
    let feito = if calar { rapido::baloes().and_then(|mostra| if mostra { rapido::mudar_baloes(false).map(|_| true) } else { Ok(false) }) } else { rapido::mudar_baloes(true).map(|_| false) };
    match feito {
        Ok(silenciamos) => { let _ = cfg.mudar(serde_json::json!({ "windows": { "silenciamos": silenciamos } })); }
        Err(e) => eprintln!("balões: {e}"),
    }
}
