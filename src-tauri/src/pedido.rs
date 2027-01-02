//! O que o clique numa notificação entrega ao app: o endereço da conversa, o link da captura, o "Atender" de uma ligação.
//! O Windows só conta o texto dela para quem lê pelo caminho oficial. O resto está no banco de notificações da própria pessoa, que aqui é só lido.
//! A entrega é a mesma que o Windows faz: um link, ou o ativador que o app registrou (`INotificationActivationCallback`).
use std::{ffi::c_void, path::Path, ptr::{null, null_mut}};
use serde::Serialize;
use windows::{core::*, ApplicationModel::AppInfo, Data::Xml::Dom::{XmlDocument, XmlElement}, Win32::{Foundation::PROPERTYKEY, System::{Com::*, Registry::*}, UI::{Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA}, Shell::*, WindowsAndMessaging::*}}};
use crate::{acervo, dock, Resposta};

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct Acao { pub nome: String, #[serde(skip)] pub pedido: String, #[serde(skip)] pub tipo: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cru { pub clique: Acao, pub acoes: Vec<Acao>, /** Dá para responder escrevendo. */ pub campo: Option<Campo>, /** "incomingCall", "alarm", "reminder", "urgent" ou nada. */ pub cena: String, /** De onde vem a foto de quem mandou, e se ela é para ser um círculo. */ pub rosto: Option<(String, bool)>, /** A figura grande. */ pub figura: Option<String> }

/// O lugar de escrever a resposta: o nome que o app deu a ele, o que sugere, e o botão que envia.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Campo { pub id: String, pub dica: String, pub enviar: Acao }

// ---------- ler ----------
// O SQLite que vem no Windows.
type Db = *mut c_void;
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_open_v2(nome: *const u8, db: *mut Db, modo: i32, vfs: *const u8) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_busy_timeout(db: Db, ms: i32) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_prepare_v2(db: Db, sql: *const u8, n: i32, s: *mut Db, resto: *mut *const u8) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_bind_int64(s: Db, i: i32, v: i64) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_step(s: Db) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_column_blob(s: Db, i: i32) -> *const u8);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_column_bytes(s: Db, i: i32) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_finalize(s: Db) -> i32);
windows_core::link!("winsqlite3.dll" "system" fn sqlite3_close(db: Db) -> i32);
const SO_LER: i32 = 1;
const LINHA: i32 = 100;

/// O aviso, e a etiqueta e o grupo que o app deu a ele.
fn do_banco(id: u32) -> Option<(String, String, String)> {
    let arquivo = format!("{}\\Microsoft\\Windows\\Notifications\\wpndatabase.db\0", std::env::var("LOCALAPPDATA").ok()?);
    unsafe {
        let (mut db, mut s, mut achou): (Db, Db, _) = (null_mut(), null_mut(), None);
        if sqlite3_open_v2(arquivo.as_ptr(), &mut db, SO_LER, null()) == 0 {
            sqlite3_busy_timeout(db, 150);
            if sqlite3_prepare_v2(db, c"SELECT Payload, Tag, [Group] FROM Notification WHERE Id = ?1 AND Type = 'toast' ORDER BY ArrivalTime DESC LIMIT 1".as_ptr() as _, -1, &mut s, null_mut()) == 0 {
                sqlite3_bind_int64(s, 1, id as i64);
                if sqlite3_step(s) == LINHA {
                    let coluna = |i| { let (p, n) = (sqlite3_column_blob(s, i), sqlite3_column_bytes(s, i)); if p.is_null() || n <= 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned() } };
                    achou = Some((coluna(0), coluna(1), coluna(2))).filter(|a| !a.0.is_empty());
                }
            }
            sqlite3_finalize(s);
        }
        sqlite3_close(db);
        achou
    }
}
pub fn ler(id: u32) -> Option<Cru> {
    let (xml, etiqueta, grupo) = do_banco(id)?;
    let mut c = separar(xml.trim_end_matches('\0')).ok()?;
    if c.clique.pedido.is_empty() { c.clique.pedido = do_electron(etiqueta.trim_end_matches('\0'), grupo.trim_end_matches('\0')).unwrap_or_default() }
    Some(c)
}
/// O Discord, o VS Code e outros feitos em Electron mandam o aviso sem dizer para onde vai o clique: contam que o balão do Windows avise por dentro.
/// Mas eles também aceitam o clique com a identidade do aviso, que é a etiqueta dele. O grupo é o que o Electron põe quando o app não escolhe um.
fn do_electron(etiqueta: &str, grupo: &str) -> Option<String> { (grupo == "Notifications" && !etiqueta.is_empty() && !etiqueta.contains(['&', '='])).then(|| format!("{DO_ELECTRON}{etiqueta}")) }
const DO_ELECTRON: &str = "type=click&tag=";

fn separar(xml: &str) -> Result<Cru> {
    let d = XmlDocument::new()?;
    d.LoadXml(&HSTRING::from(xml))?;
    let de = |e: &XmlElement, nome: &str| e.GetAttribute(&HSTRING::from(nome)).map(|v| v.to_string()).unwrap_or_default();
    let r = d.DocumentElement()?;
    let tem_campo = d.GetElementsByTagName(h!("input"))?.Size()? > 0;
    // Só com um botão ligado ao campo se sabe para onde vai o texto.
    let campo = d.GetElementsByTagName(h!("input"))?.into_iter().filter_map(|n| n.cast::<XmlElement>().ok()).filter(|c| de(c, "type") == "text").find_map(|c| {
        let id = de(&c, "id");
        let b = d.GetElementsByTagName(h!("action")).ok()?.into_iter().filter_map(|n| n.cast::<XmlElement>().ok()).find(|a| !id.is_empty() && de(a, "hint-inputId") == id)?;
        Some(Campo { dica: de(&c, "placeHolderContent"), enviar: Acao { nome: de(&b, "content"), pedido: de(&b, "arguments"), tipo: de(&b, "activationType") }, id })
    });
    let acoes = d.GetElementsByTagName(h!("action"))?.into_iter().filter_map(|n| n.cast::<XmlElement>().ok())
        // O menu de botão direito e o "Enviar" da resposta escrita não cabem na ilha.
        .filter(|a| de(a, "placement") != "contextMenu" && de(a, "hint-inputId").is_empty() && !(tem_campo && de(a, "activationType") == "background"))
        .map(|a| Acao { nome: de(&a, "content"), pedido: de(&a, "arguments"), tipo: de(&a, "activationType") }).filter(|a| !a.nome.trim().is_empty()).take(3).collect();
    // A de destaque vale mais que a do meio do texto.
    let (mut rosto, mut figura, mut destaque) = (None, None, false);
    for i in d.GetElementsByTagName(h!("image"))?.into_iter().filter_map(|n| n.cast::<XmlElement>().ok()) {
        let src = de(&i, "src");
        if src.is_empty() { continue }
        match de(&i, "placement").as_str() {
            "appLogoOverride" => rosto = rosto.or(Some((src, de(&i, "hint-crop") == "circle"))),
            "hero" if !destaque => { figura = Some(src); destaque = true }
            _ => figura = figura.or(Some(src)),
        }
    }
    Ok(Cru { rosto, figura, clique: Acao { nome: String::new(), pedido: de(&r, "launch"), tipo: de(&r, "activationType") }, acoes, campo, cena: de(&r, "scenario") })
}

// ---------- entregar ----------
/// `true` se o app recebeu o pedido. `false` se só dá para abrir o app.
pub fn entregar(app: &str, a: &Acao) -> Resposta<bool> {
    // O clique foi na ilha, e quem vai para a frente é o app.
    dock::teclar(&[windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(0xE8)]);
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    // "Dispensar" e "Adiar" são do Windows: para nós, os dois tiram o aviso da frente.
    if a.tipo == "system" { return Ok(true) }
    if a.tipo == "protocol" {
        if !e_link(&a.pedido) { return Err("Essa notificação não tem um link válido.".into()) }
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(&a.pedido), None, None, SW_SHOWNORMAL) };
        return if r.0 as isize > 32 { Ok(true) } else { Err("O Windows não conseguiu abrir o link da notificação.".into()) };
    }
    let (app, pedido) = (app.to_string(), a.pedido.clone());
    acervo::numa_sta(move || unsafe {
        let todos = ativadores(&app);
        if !todos.is_empty() { return chamar_algum(&todos, &app, &pedido, None).map(|_| true) }
        // App da loja sem ativador recebe o pedido como argumento.
        if app.contains('!') && !pedido.is_empty() {
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
            return m.ActivateApplication(&HSTRING::from(&app), &HSTRING::from(&pedido), AO_NONE).map(|_| true)
        }
        Ok(false)
    })?.map_err(|e: Error| e.message())
}
/// Leva a resposta escrita ao app. Ele envia sem vir para a frente.
pub fn responder(app: &str, c: &Campo, texto: &str) -> Resposta<()> {
    let (app, id, pedido, texto) = (app.to_string(), c.id.clone(), c.enviar.pedido.clone(), texto.to_string());
    if c.enviar.tipo == "protocol" { return Err("Esse app não aceita resposta por aqui.".into()) }
    acervo::numa_sta(move || unsafe { match ativadores(&app) { v if v.is_empty() => Err("Esse app não aceita resposta por aqui.".to_string()), v => chamar_algum(&v, &app, &pedido, Some((&id, &texto))).map_err(|e| { eprintln!("resposta: {app}: {e:?}"); format!("O app não aceitou a resposta daqui (0x{:08X}).", e.code().0) }) } })?
}
/// O primeiro que atender. Só passa para o próximo se nem chegou a falar com este: assim nada vai duas vezes.
unsafe fn chamar_algum(todos: &[GUID], app: &str, pedido: &str, resposta: Option<(&str, &str)>) -> Result<()> {
    let mut r = Err(Error::empty());
    for g in todos {
        r = chamar(g, app, pedido, resposta);
        match &r { Err(e) if [windows::Win32::Foundation::REGDB_E_CLASSNOTREG, windows::Win32::Foundation::CO_E_SERVER_EXEC_FAILURE, windows::Win32::Foundation::E_NOINTERFACE, windows::Win32::Foundation::CO_E_APPNOTFOUND].contains(&e.code()) => {} _ => break }
    }
    r
}
unsafe fn chamar(c: &GUID, app: &str, pedido: &str, resposta: Option<(&str, &str)>) -> Result<()> {
    let quem: INotificationActivationCallback = CoCreateInstance(c, None, CLSCTX_LOCAL_SERVER)?;
    if resposta.is_none() { let _ = CoAllowSetForegroundWindow(&quem, None); }
    let textos = resposta.map(|(k, v)| (HSTRING::from(k), HSTRING::from(v)));
    let dados: Vec<NOTIFICATION_USER_INPUT_DATA> = textos.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
    quem.Activate(&HSTRING::from(app), &HSTRING::from(pedido), &dados)
}
/// O app feito em Electron esquece os avisos quando reinicia, e aí o clique não faz nada. Diz se foi isso: o pedido era desses, e a janela dele não veio.
pub fn ficou_no_vazio(app: &str, a: &Acao) -> bool {
    if !a.pedido.starts_with(DO_ELECTRON) { return false }
    let app = app.to_string();
    let Some(dele) = acervo::numa_sta(move || unsafe { ativador(&app).and_then(|g| servidor(&g)) }).ok().flatten() else { return false };
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        let mut pid = 0; unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)); }
        if crate::pulso::cru::exe_de(pid).is_some_and(|e| mesmo_programa(&e, &dele)) { return false }
    }
    true
}
/// Pelo nome: a pasta do Discord muda a cada versão dele.
fn mesmo_programa(a: &str, b: &str) -> bool { let n = |t: &str| t.trim().trim_matches('"').rsplit('\\').next().unwrap_or_default().to_lowercase(); !n(a).is_empty() && n(a) == n(b) }
/// O programa que atende por esse ativador.
unsafe fn servidor(g: &GUID) -> Option<String> {
    let (mut b, mut n) = ([0u16; 600], 1200u32);
    RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(format!("CLSID\\{{{g:?}}}\\LocalServer32")), None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
/// Arquivo e letra de disco não: um aviso nunca pode mandar abrir um programa.
fn e_link(t: &str) -> bool { t.split_once(':').is_some_and(|(e, _)| e.len() > 1 && !e.eq_ignore_ascii_case("file") && e.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) }

const NOME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const ATIVADOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 26 };
/// Quem pode receber os cliques desse app: está no registro dele, no atalho do menu Iniciar ou no pacote da loja. O Windows procura na
/// hora de cada clique, e nós também: um app que se atualiza pode trocar de endereço sem avisar. Pode haver mais de um, o antigo e o novo.
unsafe fn ativadores(app: &str) -> Vec<GUID> {
    let mut v: Vec<GUID> = do_registro(app).into_iter().collect();
    if app.contains('!') { v.extend(do_pacote(app)) } else { v.extend(dos_atalhos(app)) }
    let mut vistos = vec![];
    v.retain(|g| { let novo = !vistos.contains(g); vistos.push(*g); novo });
    v
}
unsafe fn ativador(app: &str) -> Option<GUID> { ativadores(app).into_iter().next() }
unsafe fn dos_atalhos(app: &str) -> Vec<GUID> {
    ["APPDATA", "ProgramData"].into_iter().filter_map(|v| std::env::var(v).ok()).flat_map(|r| crate::iniciar::atalhos(&Path::new(&r).join("Microsoft\\Windows\\Start Menu\\Programs"), 3)).filter_map(|p| {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None).ok()?;
        if !acervo::texto(i.GetString(&NOME))?.eq_ignore_ascii_case(app) { return None }
        i.GetCLSID(&ATIVADOR).ok().filter(|g| *g != GUID::zeroed())
    }).collect()
}
unsafe fn do_registro(app: &str) -> Option<GUID> {
    let (mut b, mut n) = ([0u16; 64], 128u32);
    RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{app}")), w!("CustomActivator"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
    guid(&String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
fn do_pacote(app: &str) -> Option<GUID> {
    if !app.contains('!') { return None }
    let pasta = AppInfo::GetFromAppUserModelId(&HSTRING::from(app)).ok()?.Package().ok()?.InstalledPath().ok()?.to_string();
    let t = std::fs::read_to_string(Path::new(&pasta).join("AppxManifest.xml")).ok()?;
    guid(t.split_once("ToastActivatorCLSID=")?.1.get(1..)?.split(['"', '\'']).next()?)
}
fn guid(t: &str) -> Option<GUID> { u128::from_str_radix(&t.trim_matches(['{', '}', ' ']).replace('-', ""), 16).ok().filter(|_| t.matches('-').count() == 4).map(GUID::from_u128) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn separa_o_aviso() {
        let c = separar(r#"<toast launch="action=chat&amp;id=7" scenario="incomingCall"><visual/><actions><input id="r" type="text"/><action content="Enviar" arguments="x" activationType="background" hint-inputId="r"/><action content="Atender" arguments="sim" activationType="foreground"/><action content="Calar" placement="contextMenu" arguments="m"/></actions></toast>"#).unwrap();
        assert_eq!((c.clique.pedido.as_str(), c.cena.as_str(), c.acoes.iter().map(|a| (a.nome.as_str(), a.pedido.as_str())).collect::<Vec<_>>()), ("action=chat&id=7", "incomingCall", vec![("Atender", "sim")]));
        assert!(separar("<toast").is_err()); assert_eq!(c.campo, Some(Campo { id: "r".into(), dica: String::new(), enviar: Acao { nome: "Enviar".into(), pedido: "x".into(), tipo: "background".into() } }));
        assert_eq!(separar(r#"<toast><actions><input id="r" type="text"/><action content="A" arguments="x"/></actions></toast>"#).unwrap().campo, None, "sem botão ligado ao campo");
    }
    #[test] fn acha_as_imagens() {
        let c = separar(r#"<toast><visual><binding template="ToastGeneric"><image src="C:\m.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\r.png"/><image placement="hero" src="C:\g.png"/></binding></visual></toast>"#).unwrap();
        assert_eq!((c.rosto, c.figura.as_deref()), (Some(("C:\\r.png".into(), true)), Some("C:\\g.png")));
    }
    /// Um app de mentira recebe a resposta pelo mesmo caminho do de verdade.
    #[test] fn a_resposta_chega() {
        use windows::Win32::UI::Notifications::INotificationActivationCallback_Impl;
        type Chegou = std::sync::mpsc::Sender<(String, String, Vec<(String, String)>)>;
        #[windows_core::implement(INotificationActivationCallback)] struct Falso(Chegou);
        impl INotificationActivationCallback_Impl for Falso_Impl { fn Activate(&self, a: &PCWSTR, p: &PCWSTR, d: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> { unsafe { let v = std::slice::from_raw_parts(d, n as usize).iter().map(|x| (x.Key.to_string().unwrap(), x.Value.to_string().unwrap())).collect(); let _ = self.0.send((a.to_string()?, p.to_string()?, v)); } Ok(()) } }
        #[windows_core::implement(IClassFactory)] struct Fabrica(Chegou);
        impl IClassFactory_Impl for Fabrica_Impl { fn CreateInstance(&self, _: Ref<IUnknown>, i: *const GUID, o: *mut *mut c_void) -> Result<()> { let f: IUnknown = Falso(self.0.clone()).into(); unsafe { f.query(i, o).ok() } } fn LockServer(&self, _: BOOL) -> Result<()> { Ok(()) } }
        let (tx, rx) = std::sync::mpsc::channel(); const EU: GUID = GUID::from_u128(0x7d1f5a52_33c4_4c0e_9b7e_61a0c2f4e911);
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let f: IClassFactory = Fabrica(tx).into(); let n = CoRegisterClassObject(&EU, &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap(); chamar(&EU, "app.teste", "conversa=7", Some(("campo", "Oi, tô \"chegando\"!"))).unwrap(); let _ = CoRevokeClassObject(n); }
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap(), ("app.teste".into(), "conversa=7".into(), vec![("campo".into(), "Oi, tô \"chegando\"!".into())]));
    }
    #[test] fn clique_sem_endereco() {
        assert_eq!(do_electron("8d203444-69e1-4a0b-9f0e-1c2d3e4f5a6b", "Notifications").as_deref(), Some("type=click&tag=8d203444-69e1-4a0b-9f0e-1c2d3e4f5a6b"));
        for (e, g) in [("", "Notifications"), ("abc", ""), ("abc", "outro"), ("a&type=reply", "Notifications")] { assert_eq!(do_electron(e, g), None) }
    }
    #[test] fn o_mesmo_programa() { assert!(mesmo_programa("C:\\D\\app-1\\Discord.exe", "\"C:\\D\\app-2\\discord.exe\"")); assert!(!mesmo_programa("C:\\a.exe", "C:\\b.exe") && !mesmo_programa("", "")) }
    /// Só lê os que estão guardados: de cada um, se já dá para saber para onde o clique vai. Não mostra texto nenhum.
    #[test] #[ignore] fn para_onde_vao() {
        let l = windows::UI::Notifications::Management::UserNotificationListener::Current().unwrap().GetNotificationsAsync(windows::UI::Notifications::NotificationKinds::Toast).unwrap().join().unwrap();
        for n in l { let c = ler(n.Id().unwrap()).unwrap_or_default(); eprintln!("{:?} -> {}", n.AppInfo().and_then(|a| a.AppUserModelId()).map(|x| x.to_string()).unwrap_or_default(), c.clique.pedido.chars().take(24).collect::<String>()) }
    }
    /// Os que estão guardados agora: de que app, e se a foto e a figura abriram. Não mostra texto nem caminho.
    #[test] #[ignore] fn imagens_de_agora() {
        for a in crate::avisos::ler().unwrap() { let c = ler(a.id).unwrap_or_default(); eprintln!("{} | foto: pediu {} abriu {} | figura: pediu {} abriu {}", a.app, c.rosto.is_some(), a.rosto.is_some(), c.figura.is_some(), a.figura.is_some()) }
    }
    #[test] fn so_link_de_verdade() { assert!(e_link("ms-screensketch:edit?a=1") && e_link("https://a.b")); for r in ["file:///C:/x.exe", "FILE:x", "C:\\x.exe", "x.exe", "", ":", "a b:c"] { assert!(!e_link(r), "{r}") } }
    #[test] fn le_o_guid() { assert_eq!(guid("{A2C6CB58-C076-425C-ACB7-6D19D64428CD}"), Some(GUID::from_u128(0xA2C6CB58_C076_425C_ACB7_6D19D64428CD))); assert_eq!(guid("bebd6a5e-1b14-4a57-a195-c772d28b6d15").map(|g| g.data1), Some(0xbebd6a5e)); assert_eq!(guid("nada"), None); }
    /// Como os avisos de agora pedem para ser respondidos, sem mostrar números nem textos, e quem os recebe. Não envia nada.
    #[test] #[ignore] fn como_respondem() {
        let sem = |t: &str| t.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).take(160).collect::<String>();
        let mut vistos = vec![];
        for a in crate::avisos::ler().unwrap() {
            let c = ler(a.id).unwrap_or_default();
            eprintln!("{} | clique {:?} {:?} | campo {:?}", a.app, c.clique.tipo, sem(&c.clique.pedido), c.campo.as_ref().map(|c| (c.id.as_str(), c.enviar.tipo.as_str(), sem(&c.enviar.pedido))));
            if vistos.contains(&a.app_id) || c.campo.is_none() { continue }
            vistos.push(a.app_id.clone());
            let t = std::time::Instant::now();
            let id = a.app_id.clone();
            let r = acervo::numa_sta(move || unsafe { ativador(&id).map(|g| CoCreateInstance::<_, INotificationActivationCallback>(&g, None, CLSCTX_LOCAL_SERVER).map(|_| ()).map_err(|e| e.to_string())) });
            eprintln!("  quem recebe: {r:?} em {:?}", t.elapsed());
        }
    }
    /// Só lê: quem tem ativador neste PC.
    #[test] #[ignore] fn quem_recebe() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } for a in ["Chrome", "MSEdge", "com.squirrel.Discord.Discord", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App", "Claude_pzs8sxrjxfjjc!Claude"] { eprintln!("{a} -> {:?} {:?}", unsafe { ativador(a) }, unsafe { ativador(a).and_then(|g| servidor(&g)) }) } }
}
