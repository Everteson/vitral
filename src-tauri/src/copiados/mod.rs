//! Win + V: o histórico do que foi copiado. Textos, imagens e arquivos, com busca, e escolher um cola ele onde a pessoa estava.
//! O que um gerenciador de senhas marca como secreto nunca entra. O resto fica cifrado neste PC (`guarda.rs`).
mod guarda;
pub mod imagem;
use std::{collections::hash_map::DefaultHasher, hash::{Hash, Hasher}, path::Path, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, Mutex}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};
use serde::Serialize;
use tauri::{ipc::Response, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::{core::*, Win32::{Foundation::*, System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT}, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::HDROP, WindowsAndMessaging::*}}};
use crate::{acervo::{arrasto, prancheta::{bloco, caminhos, lista as em_lista, Aberta}}, apps, atalhos, beirada, config::Guardada, vigia, Resposta};
pub use guarda::{cifrar, decifrar};
use guarda::{Guarda, Item, Partes, Tipo, LETRAS};

pub const NOME: &str = "copiados";
/// A lista, um vão, e o cartão de ver grande. O que não está desenhado deixa o clique passar.
const LARGURA: f64 = 916.0;
const ALTURA: f64 = 560.0;
const LISTA: f64 = 380.0;
static GUARDA: Mutex<Option<Guarda>> = Mutex::new(None);
static ABERTO: AtomicBool = AtomicBool::new(false);
static PRONTA: AtomicBool = AtomicBool::new(false);
static PEDIDO: AtomicBool = AtomicBool::new(false);
/// Quem vai receber o que for escolhido.
static ALVO: AtomicIsize = AtomicIsize::new(0);
/// A última mudança foi nossa: não é coisa nova.
static NOSSA: AtomicU32 = AtomicU32::new(0);
/// Enquanto a pessoa arrasta uma imagem para fora, o painel não fecha.
static LEVANDO: AtomicBool = AtomicBool::new(false);
static JANELA: AtomicIsize = AtomicIsize::new(0);

pub fn agora() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
fn com<T>(f: impl FnOnce(&mut Guarda) -> T) -> Option<T> { GUARDA.lock().unwrap().as_mut().map(f) }
fn soma(b: &[u8]) -> u64 { let mut h = DefaultHasher::new(); b.hash(&mut h); h.finish() }

// ---------- ouvir ----------
pub fn iniciar(app: AppHandle) {
    let pasta = match app.path().app_config_dir() { Ok(p) => p.join("copiados"), Err(e) => return eprintln!("copiados: {e}") };
    *GUARDA.lock().unwrap() = Some(Guarda::abrir(pasta));
    let (de, app2) = (app.clone(), app.clone());
    thread::spawn(move || loop {
        let c = de.state::<Guardada>().ler().copiados;
        if com(|g| g.prazo(c.dias, agora())) == Some(true) { avisar(&de) }
        thread::sleep(Duration::from_secs(600));
    });
    thread::spawn(move || unsafe {
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
        let modulo = GetModuleHandleW(None).map(HINSTANCE::from).unwrap_or_default();
        let classe = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: modulo, lpszClassName: w!("VitralCopiados"), ..Default::default() };
        RegisterClassW(&classe);
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), classe.lpszClassName, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(modulo), None) else { return };
        JANELA.store(h.0 as isize, Relaxed);
        if let Err(e) = AddClipboardFormatListener(h) { return eprintln!("copiados: {e}") }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_CLIPBOARDUPDATE {
                // Alguns programas põem o texto e, logo depois, o mesmo texto formatado: espera assentar.
                thread::sleep(Duration::from_millis(60));
                while PeekMessageW(&mut m, None, WM_CLIPBOARDUPDATE, WM_CLIPBOARDUPDATE, PM_REMOVE).as_bool() {}
                if app2.state::<Guardada>().ler().copiados.ligado && GetClipboardSequenceNumber() != NOSSA.load(Relaxed) { chegou(&app2) }
            }
            DispatchMessageW(&m);
        }
    });
}
fn avisar(app: &AppHandle) { let _ = app.emit_to(NOME, "copiados-mudou", ()); }
fn formato(nome: &str) -> u32 { unsafe { RegisterClipboardFormatW(&HSTRING::from(nome)) } }
unsafe fn dados(qual: u32) -> Option<Vec<u8>> {
    const DEMAIS: usize = 300 << 20;
    IsClipboardFormatAvailable(qual).ok()?;
    let g = HGLOBAL(GetClipboardData(qual).ok()?.0);
    let (p, n) = (GlobalLock(g) as *const u8, GlobalSize(g));
    if p.is_null() { return None }
    let v = (n <= DEMAIS).then(|| std::slice::from_raw_parts(p, n).to_vec());
    let _ = GlobalUnlock(g);
    v
}
/// Senha copiada de um gerenciador, ou da página de senhas do navegador.
unsafe fn secreto() -> bool {
    let tem = |n: &str| IsClipboardFormatAvailable(formato(n)).is_ok();
    tem("ExcludeClipboardContentFromMonitorProcessing") || tem("Clipboard Viewer Ignore") || dados(formato("CanIncludeInClipboardHistory")).is_some_and(|b| b.iter().take(4).all(|x| *x == 0))
}
unsafe fn chegou(app: &AppHandle) {
    let c = app.state::<Guardada>().ler().copiados;
    let dono = GetClipboardOwner().ok().map(|h| { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); p }).filter(|p| *p != 0).and_then(|p| de_quem(p)).or_else(|| { let mut p = 0; GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut p)); de_quem(p) });
    let (id, nome) = dono.map_or((String::new(), String::new()), |a| (a.id, a.nome));
    if c.ignorar.iter().any(|a| a.id.eq_ignore_ascii_case(&id)) { return }
    let base = Item { id: 0, quando: agora(), tipo: Tipo::Texto, fixo: false, texto: String::new(), quantos: 0, largura: 0, altura: 0, app: id, nome_app: nome, soma: 0, bytes: 0 };
    enum Lido { Texto(String, Partes), Arquivos(Vec<String>), Png(Vec<u8>), Dib(Vec<u8>) }
    // Fecha a área de transferência antes de trabalhar: enquanto está aberta, ninguém mais copia nem cola.
    let lido = {
        let Ok(_a) = Aberta::abrir(JANELA.load(Relaxed)) else { return };
        if secreto() { return }
        // Com imagem junto, o arquivo é só o outro jeito de colar a mesma coisa.
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() && !(c.imagens && IsClipboardFormatAvailable(formato("PNG")).is_ok()) { GetClipboardData(CF_HDROP.0 as u32).ok().map(|h| Lido::Arquivos(caminhos(HDROP(h.0)))) }
        else if let Some(b) = dados(CF_UNICODETEXT.0 as u32) {
            let t: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            // A formatação só vale guardar se for pequena: uma planilha inteira em HTML passa de dezenas de megas.
            let extra = ["HTML Format", "Rich Text Format"].into_iter().filter_map(|n| Some((n.to_string(), dados(formato(n)).filter(|b| b.len() < 2 << 20)?))).collect();
            Some(Lido::Texto(String::from_utf16_lossy(&t), extra))
        }
        else if !c.imagens { None }
        else { dados(formato("PNG")).map(Lido::Png).or_else(|| dados(CF_DIB.0 as u32).map(Lido::Dib)) }
    };
    let Some(lido) = lido else { return };
    let feito = match lido {
        Lido::Texto(t, extra) => {
            if t.trim().is_empty() { return }
            let mut partes: Partes = vec![("texto".into(), t.as_bytes().to_vec())];
            partes.extend(extra);
            let i = Item { soma: soma(t.as_bytes()), quantos: t.chars().count(), texto: t.chars().take(LETRAS).collect(), ..base };
            com(|g| g.por(i, &partes, None))
        }
        Lido::Arquivos(v) => { if v.is_empty() { return } let t = v.join("\n"); let i = Item { tipo: Tipo::Arquivos, soma: soma(t.as_bytes()), quantos: v.len(), texto: t.clone(), ..base }; com(|g| g.por(i, &vec![("arquivos".into(), t.into_bytes())], None)) }
        Lido::Png(b) | Lido::Dib(b) if b.is_empty() => return,
        Lido::Png(b) => { let Some(i) = imagem::do_png(&b) else { return }; por_imagem(base, &i, b) }
        Lido::Dib(b) => { let Some(i) = imagem::do_dib(&b) else { return }; let Some(b) = imagem::em_png(&i) else { return }; por_imagem(base, &i, b) }
    };
    match feito { Some(Err(e)) => eprintln!("copiados: {e}"), _ => avisar(app) }
}
fn por_imagem(base: Item, i: &imagem::Imagem, png: Vec<u8>) -> Option<std::io::Result<()>> {
    // A mesma imagem chega em formatos diferentes; o que conta são os pontos.
    let it = Item { tipo: Tipo::Imagem, largura: i.l, altura: i.a, quantos: 1, soma: soma(&i.px), ..base };
    let menor = imagem::em_png(&imagem::menor(i, 360));
    com(|g| g.por(it, &vec![("png".into(), png)], menor))
}
unsafe fn de_quem(pid: u32) -> Option<apps::App> {
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let (mut b, mut n) = ([0u16; 512], 512u32);
    let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
    let _ = CloseHandle(p);
    r.ok()?;
    let exe = String::from_utf16_lossy(&b[..n as usize]);
    if exe.to_lowercase().ends_with("\\explorer.exe") { return apps::por_id(crate::acervo::EXPLORER) }
    Some(apps::por_alvo(&exe).unwrap_or_else(|| apps::do_arquivo(&exe)))
}

// ---------- a janela ----------
pub fn aberto() -> bool { ABERTO.load(Relaxed) }
pub fn acertar(app: &AppHandle) {
    let c = app.state::<Guardada>().ler().copiados;
    match (c.ligado, app.get_webview_window(NOME)) {
        (true, None) => crate::abrir_painel(app, NOME, NOME, "Copiados do Vitral", (LARGURA, ALTURA), |j| j.skip_taskbar(true).always_on_top(true).focused(false)),
        (false, Some(j)) => { fechou(); let _ = j.close(); }
        _ => {}
    }
}
pub fn fechou() { PRONTA.store(false, Relaxed); ABERTO.store(false, Relaxed) }
pub fn alternar(app: &AppHandle) {
    vigia::adiar_foco(900);
    if aberto() { return esconder(app, true) }
    let Some(j) = app.get_webview_window(NOME).filter(|_| PRONTA.load(Relaxed)) else { PEDIDO.store(true, Relaxed); return acertar(app) };
    let alvo = unsafe { GetForegroundWindow() };
    ALVO.store(alvo.0 as isize, Relaxed);
    let direita = match unsafe { colocar(&j, alvo) } { Ok(d) => d, Err(e) => { eprintln!("copiados: {e}"); true } };
    ABERTO.store(true, Relaxed);
    let _ = app.emit_to(NOME, "copiados", (true, direita));
}
pub fn esconder(app: &AppHandle, devolver: bool) {
    if LEVANDO.load(Relaxed) || !ABERTO.swap(false, Relaxed) { return }
    let Some(j) = app.get_webview_window(NOME) else { return };
    let era = j.hwnd().is_ok_and(|h| unsafe { GetForegroundWindow() } == h);
    let _ = j.hide();
    let _ = app.emit_to(NOME, "copiados", (false, true));
    if era && devolver { vigia::voltar_foco() }
}
/// Perto de onde a pessoa está escrevendo. O programa não conta onde é: perto do mouse, se ele estiver nessa janela, ou no meio dela. Diz se o cartão de ver grande cabe à direita.
unsafe fn colocar(j: &WebviewWindow, alvo: HWND) -> tauri::Result<bool> {
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if GetGUIThreadInfo(GetWindowThreadProcessId(alvo, None), &mut g).is_ok() && !g.hwndCaret.is_invalid() && g.rcCaret.bottom > g.rcCaret.top {
        let mut q = POINT { x: g.rcCaret.left, y: g.rcCaret.bottom };
        if windows::Win32::Graphics::Gdi::ClientToScreen(g.hwndCaret, &mut q).as_bool() { p = q }
    } else {
        let mut r = RECT::default();
        let area = GetWindowRect(alvo, &mut r).is_ok() && r.right - r.left > 200 && r.bottom - r.top > 200 && !IsIconic(alvo).as_bool();
        if area && !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) { p = POINT { x: (r.left + r.right) / 2 - (LISTA / 2.0) as i32, y: r.top + (r.bottom - r.top) / 4 } }
    }
    let t = beirada::da_vez(p);
    let e = t.escala();
    let px = |v: f64| (v * e).round() as i32;
    let ((x, y), direita) = lugar(p, t.util, (px(LARGURA), px(LISTA), px(ALTURA)), px(12.0));
    j.set_position(PhysicalPosition::new(x, y))?;
    j.set_size(PhysicalSize::new(px(LARGURA) as u32, px(ALTURA) as u32))?;
    Ok(direita)
}
/// `(larga, lista, alta)`: a janela pode passar da tela no lado em que não tem nada desenhado.
fn lugar(p: POINT, t: RECT, (larga, lista, alta): (i32, i32, i32), vao: i32) -> ((i32, i32), bool) {
    let x = p.x.clamp(t.left + vao, (t.right - vao - lista).max(t.left + vao));
    let y = if p.y + vao + alta <= t.bottom - vao { p.y + vao } else if p.y - vao * 2 - alta >= t.top { p.y - vao * 2 - alta } else { (t.bottom - vao - alta).max(t.top + vao) };
    let direita = x + larga <= t.right - vao;
    ((if direita { x } else { x - (larga - lista) }, y), direita)
}

// ---------- colar ----------
unsafe fn por_de_volta(partes: &Partes, simples: bool) -> Result<()> {
    let achar = |n: &str| partes.iter().find(|p| p.0 == n).map(|p| &p.1);
    // Tudo pronto antes de abrir, porque a imagem grande leva um instante.
    let mut vao: Vec<(u32, Vec<u8>)> = vec![];
    if let Some(t) = achar("texto") {
        vao.push((CF_UNICODETEXT.0 as u32, String::from_utf8_lossy(t).encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()));
        if !simples { for n in ["HTML Format", "Rich Text Format"] { if let Some(b) = achar(n) { vao.push((formato(n), b.clone())) } } }
    } else if let Some(a) = achar("arquivos") { vao.push((CF_HDROP.0 as u32, em_lista(&String::from_utf8_lossy(a).split('\n').map(str::to_string).collect::<Vec<_>>()))) }
    else if let Some(b) = achar("png") { vao.push((formato("PNG"), b.clone())); if let Some(i) = imagem::do_png(b) { vao.push((CF_DIB.0 as u32, imagem::em_dib(&i))) } if let Some(a) = emprestar(b, &format!("Imagem {}", hora_no_nome())) { vao.push((CF_HDROP.0 as u32, em_lista(&[a.to_string_lossy().into_owned()]))) } }
    let _a = Aberta::abrir(JANELA.load(Relaxed))?;
    EmptyClipboard()?;
    for (f, b) in vao { SetClipboardData(f, Some(bloco(&b)?))?; }
    NOSSA.store(GetClipboardSequenceNumber(), Relaxed);
    Ok(())
}
/// A imagem também como arquivo, para colar numa pasta. Fica na pasta temporária, e as de ontem saem quando chega uma nova.
pub fn emprestar(png: &[u8], nome: &str) -> Option<std::path::PathBuf> {
    let p = std::env::temp_dir().join("Vitral copiados");
    std::fs::create_dir_all(&p).ok()?;
    for f in std::fs::read_dir(&p).ok()?.flatten() { if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t.as_secs() > 86_400)) { let _ = std::fs::remove_file(f.path()); } }
    let a = p.join(format!("{nome}.png"));
    std::fs::write(&a, png).ok().map(|_| a)
}
/// Para a captura: põe na área de transferência, e o histórico recebe como recebe o de qualquer programa.
pub fn levar_texto(t: &str) -> Result<()> { por(vec![(CF_UNICODETEXT.0 as u32, t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())]) }
/// Vai de dois jeitos: a imagem, para conversas e editores, e o arquivo, para pastas.
pub fn levar_imagem(png: &[u8], i: &imagem::Imagem, arquivo: Option<&std::path::Path>) -> Result<()> {
    let mut v = vec![(formato("PNG"), png.to_vec()), (CF_DIB.0 as u32, imagem::em_dib(i))];
    let a = arquivo.map(|a| a.to_path_buf()).or_else(|| emprestar(png, &format!("Captura {}", hora_no_nome())));
    if let Some(a) = a { v.push((CF_HDROP.0 as u32, em_lista(&[a.to_string_lossy().into_owned()]))) }
    por(v)
}
/// Arquivos, como quem copia no Acervo.
pub fn levar_arquivos(v: &[String]) -> Result<()> { crate::acervo::prancheta::por(JANELA.load(Relaxed), v, false) }
fn por(v: Vec<(u32, Vec<u8>)>) -> Result<()> { let _a = Aberta::abrir(JANELA.load(Relaxed))?; unsafe { EmptyClipboard()?; for (f, b) in v { SetClipboardData(f, Some(bloco(&b)?))?; } } Ok(()) }
/// Põe na área de transferência sem virar item novo.
fn devolver(id: u64, simples: bool) -> Resposta<()> {
    let partes = com(|g| g.partes(id)).flatten().ok_or("Esse item não existe mais.")?;
    unsafe { por_de_volta(&partes, simples) }.map_err(|e| e.message())?;
    NOSSA.store(unsafe { GetClipboardSequenceNumber() }, Relaxed);
    com(|g| g.subir(id, agora()));
    Ok(())
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tudo { pub itens: Vec<Item> }

#[tauri::command(async)]
pub fn copiados_ler() -> Tudo { Tudo { itens: com(|g| g.lista.clone()).unwrap_or_default() } }
#[tauri::command(async)]
pub fn copiados_pronto(app: AppHandle) { PRONTA.store(true, Relaxed); if PEDIDO.swap(false, Relaxed) { alternar(&app) } }
/// Escolheu: some, devolve o teclado para onde a pessoa estava e cola.
#[tauri::command(async)]
pub fn copiados_usar(app: AppHandle, id: u64, simples: bool, colar: bool) -> Resposta<()> {
    devolver(id, simples)?;
    avisar(&app);
    let alvo = HWND(ALVO.load(Relaxed) as _);
    esconder(&app, false);
    unsafe {
        if alvo.is_invalid() || !IsWindow(Some(alvo)).as_bool() || vigia::do_sistema(alvo) { return Ok(()) }
        vigia::adiar_foco(900);
        crate::dock::trazer(alvo);
        if !colar { return Ok(()) }
        // O Enter que escolheu ainda está apertado, e sairia como Ctrl + Enter.
        for _ in 0..60 {
            if GetForegroundWindow() == alvo && [VK_RETURN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON].iter().all(|k| GetAsyncKeyState(k.0 as i32) >= 0) { atalhos::colar(); return Ok(()) }
            thread::sleep(Duration::from_millis(15));
        }
    }
    Ok(())
}
/// A imagem pequena da lista, ou a inteira.
#[tauri::command(async)]
pub fn copiados_imagem(id: u64, inteira: bool) -> Resposta<Response> {
    let b = com(|g| if inteira { g.partes(id).and_then(|p| p.into_iter().find(|p| p.0 == "png").map(|p| p.1)) } else { g.ver(id) }).flatten();
    b.map(Response::new).ok_or("Essa imagem não existe mais.".into())
}
#[tauri::command(async)]
pub fn copiados_texto(id: u64) -> Resposta<String> { com(|g| g.partes(id)).flatten().and_then(|p| p.into_iter().find(|p| p.0 == "texto" || p.0 == "arquivos")).map(|p| String::from_utf8_lossy(&p.1).into_owned()).ok_or("Esse texto não existe mais.".into()) }
#[tauri::command(async)]
pub fn copiados_fixar(app: AppHandle, id: u64, sim: bool) { com(|g| g.fixar(id, sim)); avisar(&app) }
#[tauri::command(async)]
pub fn copiados_apagar(app: AppHandle, id: u64) { com(|g| g.apagar(id)); avisar(&app) }
#[tauri::command(async)]
pub fn copiados_limpar(app: AppHandle) { com(|g| g.limpar()); avisar(&app) }
/// Arrastar para fora: a imagem vira um arquivo PNG, que é o que o Discord e as pastas aceitam.
#[tauri::command(async)]
pub fn copiados_levar(app: AppHandle, janela: WebviewWindow, id: u64) -> Resposta<()> {
    let partes = com(|g| g.partes(id)).flatten().ok_or("Esse item não existe mais.")?;
    let v: Vec<String> = match partes.first() {
        Some((n, b)) if n == "arquivos" => String::from_utf8_lossy(b).split('\n').filter(|c| Path::new(c).exists()).map(str::to_string).collect(),
        Some((n, b)) if n == "png" => { let p = std::env::temp_dir().join("Vitral").join("copiados"); std::fs::create_dir_all(&p).map_err(crate::texto)?; let a = p.join(format!("Imagem {}.png", hora_no_nome())); std::fs::write(&a, b).map_err(crate::texto)?; vec![a.to_string_lossy().into_owned()] }
        _ => vec![],
    };
    if v.is_empty() { return Err("Esses arquivos não estão mais onde estavam.".into()) }
    LEVANDO.store(true, Relaxed);
    let r = arrasto::levar(&janela, v, true);
    LEVANDO.store(false, Relaxed);
    esconder(&app, false);
    r
}
/// "2026-12-28 09.41.07", para nome de arquivo.
pub fn hora_no_nome() -> String { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
/// As imagens arrastadas numa vez anterior já foram copiadas por quem recebeu.
pub fn faxina() { let _ = std::fs::remove_dir_all(std::env::temp_dir().join("Vitral").join("copiados")); }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn abre_perto_e_dentro_da_tela() {
        let t = RECT { left: 0, top: 0, right: 2560, bottom: 1440 }; let l = |x, y| lugar(POINT { x, y }, t, (916, 380, 560), 12);
        assert_eq!(l(100, 100), ((100, 112), true)); assert_eq!(l(100, 1400), ((100, 816), true), "sem lugar embaixo, abre em cima");
        // Na direita não cabe o cartão de ver grande: ele vai para a esquerda, e a lista continua perto do mouse.
        assert_eq!(l(2000, 100), ((2000 - 536, 112), false)); assert_eq!(l(2559, 100).0 .0 + 536 + 380, 2560 - 12);
        let baixa = RECT { left: 2560, top: 0, right: 4480, bottom: 700 }; let ((x, y), d) = lugar(POINT { x: 2600, y: 400 }, baixa, (916, 380, 560), 12); assert_eq!((x, y, d), (2600, 128, true));
    }
}
