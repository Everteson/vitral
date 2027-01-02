//! Win + Shift + S: congela as telas, a pessoa marca um pedaço, e ele vai para a área de transferência, para a pasta e para a ilha. No modo vídeo, o pedaço é gravado (`gravar.rs`).
mod filme;
mod foto;
pub mod gravar;
mod letras;
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, Arc, Mutex}};
use base64::Engine;
use serde::Serialize;
use tauri::{ipc::{InvokeBody, Request, Response}, AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::{Foundation::*, UI::{Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_CREATE}, WindowsAndMessaging::*}};
use crate::{acervo, avisos::Aviso, beirada, config::Guardada, copiados::{self, imagem::{self, Imagem}}, dock, texto, vigia, Resposta};
use foto::Foto;

pub const PREFIXO: &str = "captura-";
pub const EDITOR: &str = "editor";
const NOMES: [&str; 4] = ["captura-1", "captura-2", "captura-3", "captura-4"];
static ABERTA: AtomicBool = AtomicBool::new(false);
/// O que cada tela mostrava na hora da tecla, e as janelas que estavam nela, da frente para trás.
static CONGELADAS: Mutex<Vec<(Arc<Foto>, Vec<[i32; 4]>)>> = Mutex::new(vec![]);
static PRONTAS: Mutex<Vec<String>> = Mutex::new(vec![]);
static ANTES: AtomicIsize = AtomicIsize::new(0);
pub fn aberta() -> bool { ABERTA.load(Relaxed) }
static VEZ: AtomicU32 = AtomicU32::new(0);
/// "imagem", "video" ou "texto": o que fazer com o pedaço.
static MODO: Mutex<&str> = Mutex::new("imagem");
fn modo_de(t: &str) -> &'static str { match t { "video" => "video", "texto" => "texto", _ => "imagem" } }
/// As janelas que já apareceram desta vez.
static A_VISTA: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// O teclado está em outro programa, e o Esc de lá também tem que sair daqui.
pub fn sem_teclado() -> bool { aberta() && !A_VISTA.lock().unwrap().contains(&(unsafe { GetForegroundWindow() }.0 as isize)) }
pub fn e_nossa(nome: &str) -> bool { nome.starts_with(PREFIXO) }
fn qual(nome: &str) -> Option<usize> { NOMES.iter().position(|n| *n == nome) }

// ---------- escolher o pedaço ----------
/// Uma janela por tela, pronta e escondida: abrir na hora deixaria a tela piscar.
pub fn acertar(app: &AppHandle) {
    let telas = if app.state::<Guardada>().ler().captura.ligada { beirada::ler_telas() } else { vec![] };
    for (i, nome) in NOMES.iter().enumerate() {
        match (telas.get(i), app.get_webview_window(nome)) {
            (Some(t), None) => { let (e, r) = (t.escala(), t.toda); crate::abrir_painel(app, nome, "captura", "Captura do Vitral", ((r.right - r.left) as f64 / e, (r.bottom - r.top) as f64 / e), move |j| j.skip_taskbar(true).always_on_top(true).focused(false).position(r.left as f64 / e, r.top as f64 / e)) }
            (None, Some(j)) => { fechou(nome); let _ = j.close(); }
            _ => {}
        }
    }
}
pub fn fechou(nome: &str) { PRONTAS.lock().unwrap().retain(|n| n != nome) }
/// Win + Shift + R: direto no vídeo. Com uma gravação andando, ela para.
pub fn gravar_agora(app: &AppHandle) { if gravar::aberta() { let _ = gravar::gravacao_agir(app.clone(), "parar".into()); return } abrir_em(app, "video") }
pub fn abrir(app: &AppHandle) { abrir_em(app, "imagem") }
fn abrir_em(app: &AppHandle, modo: &'static str) {
    if ABERTA.swap(true, Relaxed) { return sair(app, true) }
    // A foto vem antes de tudo: menu e dica somem assim que o foco muda.
    let telas = beirada::ler_telas();
    let janelas = dock::areas_abertas();
    let mut v = vec![];
    for t in telas.iter().take(NOMES.len()) {
        let r = t.toda;
        let nela = janelas.iter().filter_map(|w| { let (e, c, d, b) = (w.left.max(r.left), w.top.max(r.top), w.right.min(r.right), w.bottom.min(r.bottom)); (d - e > 40 && b - c > 40).then_some([e - r.left, c - r.top, d - e, b - c]) }).collect();
        match Foto::tirar(r) { Ok(f) => v.push((Arc::new(f), nela)), Err(e) => { eprintln!("captura: {e}"); ABERTA.store(false, Relaxed); return } }
    }
    *CONGELADAS.lock().unwrap() = v;
    *MODO.lock().unwrap() = modo;
    ANTES.store(unsafe { GetForegroundWindow() }.0 as isize, Relaxed);
    A_VISTA.lock().unwrap().clear();
    vigia::adiar_foco(1500);
    acertar(app);
    // Se nenhuma tela aparecer, a captura desiste: aberta e invisível, ela seguraria a tecla e o resto do Vitral.
    let (app2, minha) = (app.clone(), VEZ.fetch_add(1, Relaxed) + 1);
    std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(5)); if VEZ.load(Relaxed) == minha && A_VISTA.lock().unwrap().is_empty() { sair(&app2, false) } });
    // Quem ainda está carregando pergunta por conta própria quando ficar pronta.
    for n in PRONTAS.lock().unwrap().iter() { let _ = app.emit_to(n.as_str(), "captura", true); }
}
#[derive(Serialize)]
pub struct Comeco { largura: i32, altura: i32, janelas: Vec<[i32; 4]>, mouse: Option<[i32; 2]>, modo: &'static str }
/// A tela carregou. Diz se já tem captura esperando.
#[tauri::command(async)]
pub fn captura_pronta(janela: WebviewWindow) -> bool { let mut p = PRONTAS.lock().unwrap(); if !p.iter().any(|n| n == janela.label()) { p.push(janela.label().into()) } aberta() }
#[tauri::command(async)]
pub fn captura_comeco(janela: WebviewWindow) -> Option<Comeco> {
    let v = CONGELADAS.lock().unwrap();
    let (f, j) = v.get(qual(janela.label())?)?;
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    let dentro = p.x >= f.area.left && p.x < f.area.right && p.y >= f.area.top && p.y < f.area.bottom;
    Some(Comeco { largura: f.largura(), altura: f.altura(), janelas: j.clone(), mouse: dentro.then_some([p.x - f.area.left, p.y - f.area.top]), modo: *MODO.lock().unwrap() })
}
#[tauri::command(async)]
pub fn captura_tela(janela: WebviewWindow) -> Resposta<Response> {
    // Solta a lista antes da conta: as outras telas pedem a delas ao mesmo tempo.
    let f = { let v = CONGELADAS.lock().unwrap(); qual(janela.label()).and_then(|i| v.get(i)).map(|(f, _)| f.clone()) };
    f.map(|f| Response::new(f.cores())).ok_or("A captura já terminou.".into())
}
/// Desenhou: aparece por cima de tudo, no lugar exato da tela dela. O teclado vai para a que tem o mouse.
pub fn mostrar(j: &WebviewWindow) -> Resposta<()> {
    let area = { let v = CONGELADAS.lock().unwrap(); let Some((f, _)) = qual(j.label()).and_then(|i| v.get(i)) else { return Ok(()) }; f.area };
    if !aberta() { return Ok(()) }
    let h = j.hwnd().map_err(texto)?;
    unsafe {
        let (mut p, por) = (POINT::default(), |f| SetWindowPos(h, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE | f));
        let _ = GetCursorPos(&mut p);
        // Duas vezes: numa tela de outra escala, o Windows refaz o tamanho quando a janela chega lá.
        por(SWP_NOREDRAW).and_then(|_| por(SWP_SHOWWINDOW)).map_err(texto)?;
        A_VISTA.lock().unwrap().push(h.0 as isize);
        if p.x >= area.left && p.x < area.right && p.y >= area.top && p.y < area.bottom { dock::trazer(h); let _ = j.set_focus(); }
    }
    Ok(())
}
pub fn sair(app: &AppHandle, devolver: bool) {
    if !ABERTA.swap(false, Relaxed) { return }
    vigia::adiar_foco(600);
    for n in NOMES { if let Some(h) = app.get_webview_window(n).and_then(|j| j.hwnd().ok()) { unsafe { let _ = ShowWindow(h, SW_HIDE); } } let _ = app.emit_to(n, "captura", false); }
    CONGELADAS.lock().unwrap().clear();
    let h = HWND(ANTES.load(Relaxed) as _);
    if devolver { unsafe { if IsWindow(Some(h)).as_bool() { let _ = SetForegroundWindow(h); } } }
}
#[tauri::command(async)]
pub fn captura_sair(app: AppHandle) { sair(&app, true) }
/// O pedaço escolhido, em pixels da tela em que foi marcado.
#[tauri::command(async)]
pub fn captura_fim(app: AppHandle, janela: WebviewWindow, area: [i32; 4], modo: String) -> Resposta<()> {
    if modo == "video" {
        let tela = { let v = CONGELADAS.lock().unwrap(); qual(janela.label()).and_then(|n| v.get(n)).map(|(f, _)| f.area) }.ok_or("A captura já terminou.")?;
        sair(&app, true);
        if gravar::aberta() { return Err("Já tem uma gravação aberta.".into()) }
        let t = beirada::ler_telas().into_iter().find(|t| t.toda == tela).ok_or("Essa tela não está mais aqui.")?;
        gravar::preparar(&app, t, RECT { left: area[0], top: area[1], right: area[0] + area[2], bottom: area[1] + area[3] });
        return Ok(())
    }
    let i = { let v = CONGELADAS.lock().unwrap(); qual(janela.label()).and_then(|n| v.get(n)).and_then(|(f, _)| f.recorte((area[0], area[1], area[2], area[3]))) };
    sair(&app, true);
    let i = i.ok_or("Esse pedaço está vazio.")?;
    if modo == "texto" { copiar_letras(&app, &i); return Ok(()) }
    guardar_nova(&app, i)
}
/// O modo vale para todas as telas, e não só para a que tem o teclado.
#[tauri::command(async)]
pub fn captura_modo(app: AppHandle, modo: String) { let m = modo_de(&modo); *MODO.lock().unwrap() = m; for n in NOMES { let _ = app.emit_to(n, "captura-modo", m); } }
/// A cor de um ponto, que a lupa mostra.
#[tauri::command(async)]
pub fn captura_cor(app: AppHandle, cor: String) -> Resposta<()> {
    sair(&app, true);
    copiados::levar_texto(&cor).map_err(|e| e.message())?;
    recado(&app, "Cor copiada", &cor, None, vec![], 0);
    Ok(())
}

// ---------- depois de escolher ----------
#[derive(Clone)]
struct Feita { id: u32, png: Arc<Vec<u8>>, l: usize, a: usize, arquivo: Option<PathBuf>, para: Option<String> }
/// As últimas, para os botões da ilha e para o editor.
static FEITAS: Mutex<Vec<Feita>> = Mutex::new(vec![]);
/// Acima disto o número é nosso, e não de uma notificação do Windows.
const BASE: u32 = 0xF000_0000;
static CONTA: AtomicU32 = AtomicU32::new(BASE);
fn novo_id() -> u32 { CONTA.fetch_add(1, Relaxed) + 1 }
pub fn e_recado(id: u32) -> bool { id >= BASE }
fn feita(id: u32) -> Option<Feita> { FEITAS.lock().unwrap().iter().find(|f| f.id == id).cloned() }

fn pasta() -> PathBuf {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None);
        let r = p.as_ref().ok().and_then(|p| p.to_string().ok());
        if let Ok(p) = p { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)) }
        r.map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
    }
}
/// Um nome que ainda não existe nesta pasta.
fn livre(pasta: &Path, nome: &str, fim: &str) -> PathBuf { (1..).map(|n| pasta.join(if n == 1 { format!("{nome}.{fim}") } else { format!("{nome} ({n}).{fim}") })).find(|p| !p.exists()).unwrap() }
fn guardar_nova(app: &AppHandle, i: Imagem) -> Resposta<()> {
    let c = app.state::<Guardada>().ler().captura;
    let png = imagem::em_png(&i).ok_or("A imagem não pôde ser montada.")?;
    let arquivo = if c.salvar { let p = pasta(); let a = livre(&p, &format!("Captura {}", copiados::hora_no_nome()), "png"); match std::fs::create_dir_all(&p).and_then(|_| std::fs::write(&a, &png)) { Ok(()) => Some(a), Err(e) => { recado(app, "A captura não foi salva", &e.to_string(), None, vec![], 0); None } } } else { None };
    let copiou = copiados::levar_imagem(&png, &i, arquivo.as_deref()).map_err(|e| e.message());
    let para = acervo::pasta_da_vez().filter(|p| !p.eq_ignore_ascii_case(&pasta().to_string_lossy()));
    let id = CONTA.fetch_add(1, Relaxed) + 1;
    let f = Feita { id, png: png.into(), l: i.l, a: i.a, arquivo, para };
    { let mut v = FEITAS.lock().unwrap(); v.insert(0, f.clone()); v.truncate(4); }
    if c.editar { return abrir_editor(app, id) }
    let pequena = imagem::em_png(&imagem::menor(&i, 200)).map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
    let onde = match (&copiou, &f.arquivo) { (Ok(()), Some(_)) => "Copiada e salva", (Ok(()), None) => "Copiada", (Err(_), Some(_)) => "Salva, mas não copiada", _ => "Não foi copiada nem salva" };
    let mut acoes = vec!["Editar".to_string(), "Salvar como".into(), "Copiar texto".into()];
    if let Some(p) = &f.para { acoes.push(format!("Salvar em {}", nome_da(p))) }
    recado(app, onde, &format!("{} × {}", f.l, f.a), pequena, acoes, id);
    Ok(())
}
fn nome_da(p: &str) -> String { Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.into()) }
fn recado(app: &AppHandle, titulo: &str, texto: &str, foto: Option<String>, acoes: Vec<String>, id: u32) {
    let id = if id == 0 { CONTA.fetch_add(1, Relaxed) + 1 } else { id };
    let _ = app.emit_to("ilha", "recado", Aviso { id, app: "Captura".into(), app_id: String::new(), icone: None, titulo: titulo.into(), texto: texto.into(), quando: copiados::agora(), acoes, campo: None, espera: false, importante: false, foto, ..Default::default() });
}
fn copiar_letras(app: &AppHandle, i: &Imagem) {
    match letras::ler(i) {
        Ok(t) if t.trim().is_empty() => recado(app, "Não achei texto aí", "Tente um pedaço maior, ou com a letra mais nítida.", None, vec![], 0),
        Ok(t) => match copiados::levar_texto(&t) { Ok(()) => recado(app, "Texto copiado", &t.replace("\r\n", " "), None, vec![], 0), Err(e) => recado(app, "O texto não foi copiado", &e.message(), None, vec![], 0) },
        Err(e) => recado(app, "Não consegui ler o texto", &e, None, vec![], 0),
    }
}
/// Clicaram no recado da ilha. `botao` vazio é o recado em si.
pub fn do_recado(app: &AppHandle, id: u32, botao: Option<usize>) -> Resposta<()> {
    if let Some(r) = gravar::do_recado(app, id, botao) { return r }
    let Some(f) = feita(id) else { return Ok(()) };
    match botao {
        None | Some(0) => abrir_editor(app, id),
        Some(1) => { if let Some(a) = salvar_como(0, &pasta(), &nome_para(&f), "png")? { gravar_png(&a, &f.png)?; salva(app, &a) } Ok(()) }
        Some(2) => { copiar_letras(app, &imagem::do_png(&f.png).ok_or("A imagem não abriu.")?); Ok(()) }
        _ => { let p = f.para.clone().ok_or("Essa pasta não está mais aberta.")?; salvar_em(app, &f, Path::new(&p), &f.png) }
    }
}
fn nome_para(f: &Feita) -> String { f.arquivo.as_ref().and_then(|a| a.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("Captura {}", copiados::hora_no_nome())) }
/// Só troca o que já existia depois de a nova estar inteira no disco.
fn gravar_png(a: &Path, png: &[u8]) -> Resposta<()> { let novo = a.with_extension("novo"); std::fs::write(&novo, png).and_then(|_| std::fs::rename(&novo, a)).map_err(texto) }
fn salva(app: &AppHandle, a: &Path) { recado(app, &format!("Salva em {}", nome_da(&a.parent().unwrap_or(a).to_string_lossy())), &nome_da(&a.to_string_lossy()), None, vec![], 0) }
/// A janela do Windows que pergunta onde e com que nome. Da segunda vez em diante ela abre na última pasta usada. Nada quando a pessoa desiste.
pub(super) fn salvar_como(dono: isize, pasta: &Path, nome: &str, fim: &'static str) -> Resposta<Option<PathBuf>> {
    use windows::{core::*, Win32::{System::Com::*, UI::Shell::{Common::COMDLG_FILTERSPEC, *}}};
    let (pasta, nome) = (pasta.to_path_buf(), nome.to_string());
    vigia::adiar_foco(900);
    // Esta janela precisa de uma thread só dela.
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> Result<Option<PathBuf>> {
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            let video = fim == "mp4";
            d.SetClientGuid(&GUID::from_u128(if video { 0x7a1f_52c4_9b0e_4d63_a2c8_51e0_6f3b_9d11 } else { 0x7a1f_52c4_9b0e_4d63_a2c8_51e0_6f3b_9d10 }))?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)?;
            d.SetFileTypes(&[if video { COMDLG_FILTERSPEC { pszName: w!("Vídeo MP4"), pszSpec: w!("*.mp4") } } else { COMDLG_FILTERSPEC { pszName: w!("Imagem PNG"), pszSpec: w!("*.png") } }])?;
            d.SetDefaultExtension(&HSTRING::from(fim))?;
            d.SetFileName(&HSTRING::from(nome))?;
            if let Ok(p) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(pasta.as_os_str()), None) { d.SetDefaultFolder(&p)? }
            if d.Show(Some(HWND(dono as _))).is_err() { return Ok(None) }
            let n = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let t = n.to_string().unwrap_or_default();
            CoTaskMemFree(Some(n.0 as _));
            Ok(Some(PathBuf::from(t)))
        })();
        CoUninitialize();
        r.map_err(|e| e.message())
    }).join().map_err(|_| "A janela de salvar fechou sozinha.".to_string())?
}
fn salvar_em(app: &AppHandle, f: &Feita, p: &Path, png: &[u8]) -> Resposta<()> {
    let a = livre(p, &nome_para(f), "png");
    std::fs::write(&a, png).map_err(texto)?;
    recado(app, &format!("Salva em {}", nome_da(&p.to_string_lossy())), &nome_da(&a.to_string_lossy()), None, vec![], 0);
    Ok(())
}

// ---------- editor ----------
static EDITANDO: AtomicU32 = AtomicU32::new(0);
fn abrir_editor(app: &AppHandle, id: u32) -> Resposta<()> {
    let f = feita(id).ok_or("Essa captura não está mais guardada.")?;
    EDITANDO.store(id, Relaxed);
    if let Some(j) = app.get_webview_window(EDITOR) { let _ = app.emit_to(EDITOR, "editar", ()); vigia::adiar_foco(900); if let Ok(h) = j.hwnd() { unsafe { dock::trazer(h) } } return Ok(()) }
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    let t = beirada::da_vez(p);
    let ((x, y), (l, a)) = lugar(t.util, t.escala(), (f.l, f.a));
    crate::abrir_painel(app, EDITOR, "editor", "Captura", (l, a), move |j| j.position(x, y).resizable(true).min_inner_size(620.0, 360.0));
    Ok(())
}
/// Do tamanho da imagem, com a barra das ferramentas, sem passar de 9/10 da tela. Em pixels do CSS.
fn lugar(t: RECT, e: f64, (l, a): (usize, usize)) -> ((f64, f64), (f64, f64)) {
    let (tl, ta) = ((t.right - t.left) as f64 / e, (t.bottom - t.top) as f64 / e);
    let (l, a) = ((l as f64 / e + 48.0).clamp(760.0_f64.min(tl), (tl * 0.9).max(620.0)), (a as f64 / e + 132.0).clamp(420.0_f64.min(ta), (ta * 0.9).max(360.0)));
    ((t.left as f64 / e + (tl - l) / 2.0, t.top as f64 / e + (ta - a) / 2.0), (l, a))
}
#[derive(Serialize)]
pub struct NoEditor { id: u32, largura: usize, altura: usize, arquivo: Option<String>, para: Option<String> }
#[tauri::command(async)]
pub fn editor_ler() -> Resposta<NoEditor> { feita(EDITANDO.load(Relaxed)).map(|f| NoEditor { id: f.id, largura: f.l, altura: f.a, arquivo: f.arquivo.as_ref().map(|a| a.to_string_lossy().into_owned()), para: f.para.as_deref().map(nome_da) }).ok_or("Essa captura não está mais guardada.".into()) }
#[tauri::command(async)]
pub fn editor_imagem(id: u32) -> Resposta<Response> { feita(id).map(|f| Response::new(f.png.to_vec())).ok_or("Essa captura não está mais guardada.".into()) }
/// O corpo do pedido é o PNG pronto, e o cabeçalho diz o que fazer: "copiar", "salvar", "acervo" ou "letras".
#[tauri::command(async)]
pub fn editor_usar(app: AppHandle, pedido: Request<'_>) -> Resposta<String> {
    let InvokeBody::Raw(png) = pedido.body() else { return Err("Faltou a imagem.".into()) };
    let ler = |n: &str| pedido.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let f = feita(ler("id").parse().unwrap_or(0)).ok_or("Essa captura não está mais guardada.")?;
    let i = imagem::do_png(png).ok_or("A imagem não pôde ser montada.")?;
    match ler("acao").as_str() {
        "copiar" => { copiados::levar_imagem(png, &i, None).map_err(|e| e.message())?; Ok("Copiada".into()) }
        "salvar" => {
            let dono = app.get_webview_window(EDITOR).and_then(|j| j.hwnd().ok()).map_or(0, |h| h.0 as isize);
            let Some(a) = salvar_como(dono, &pasta(), &nome_para(&f), "png")? else { return Ok(String::new()) };
            gravar_png(&a, png)?;
            Ok(format!("Salva em {}", nome_da(&a.parent().unwrap_or(&a).to_string_lossy())))
        }
        "acervo" => { let p = f.para.clone().ok_or("Nenhuma pasta aberta no Acervo.")?; salvar_em(&app, &f, Path::new(&p), png)?; Ok(format!("Salva em {}", nome_da(&p))) }
        _ => { let t = letras::ler(&i)?; if t.trim().is_empty() { return Err("Não achei texto aí.".into()) } copiados::levar_texto(&t).map_err(|e| e.message())?; Ok("Texto copiado".into()) }
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn editor_cabe_na_tela() {
        let t = RECT { left: 2560, top: 0, right: 4480, bottom: 1040 }; let ((x, y), (l, a)) = lugar(t, 1.0, (300, 200)); assert_eq!((l, a), (760.0, 420.0)); assert!(x >= 2560.0 && x + l <= 4480.0 && y >= 0.0 && y + a <= 1040.0);
        let (_, (l, a)) = lugar(t, 1.0, (1920, 1080)); assert_eq!((l, a), (1728.0, 936.0)); let (_, (l, a)) = lugar(RECT { left: 0, top: 0, right: 1366, bottom: 728 }, 1.5, (1366, 768)); assert!(l <= 1366.0 / 1.5 && a <= 728.0 / 1.5);
    }
    #[test] fn nome_livre() { let p = std::env::temp_dir().join(format!("vitral-captura-{}", std::process::id())); std::fs::create_dir_all(&p).unwrap(); assert_eq!(livre(&p, "a", "png"), p.join("a.png")); std::fs::write(p.join("a.png"), "").unwrap(); std::fs::write(p.join("a (2).png"), "").unwrap(); assert_eq!(livre(&p, "a", "png"), p.join("a (3).png")); assert_eq!(livre(&p, "a", "mp4"), p.join("a.mp4")); std::fs::remove_dir_all(p).unwrap(); }
}
