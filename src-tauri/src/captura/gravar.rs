//! A gravação de tela: a área escolhida ganha uma moldura e uma barra, e o vídeo vai para a pasta de gravações do Windows. Nem a barra nem a moldura aparecem nele.
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicIsize, AtomicU32, AtomicU8, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant}};
use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::CoTaskMemFree, LibraryLoader::GetModuleHandleW}, UI::{Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_CREATE}, WindowsAndMessaging::*}}};
use crate::{acervo, beirada::Tela, config::Guardada, copiados::{self, imagem}, texto, Resposta};
use super::filme::{self, Controle, Pedido};

pub const NOME: &str = "gravacao";
const TAMANHO: (f64, f64) = (404.0, 60.0);
const PRONTA: u8 = 0;
const CONTANDO: u8 = 1;
const GRAVANDO: u8 = 2;
const SALVANDO: u8 = 3;
struct Sessao { tela: Tela, /** Na tela toda, e não a partir do canto. */ area: RECT, fase: AtomicU8, desde: Mutex<Instant>, descartar: std::sync::atomic::AtomicBool, k: Controle }
static ATUAL: Mutex<Option<Arc<Sessao>>> = Mutex::new(None);
fn atual() -> Option<Arc<Sessao>> { ATUAL.lock().unwrap().clone() }
/// Tem barra na tela, gravando ou não.
pub fn aberta() -> bool { atual().is_some() }

/// A pessoa marcou a área: aparece a barra, e só o botão começa.
pub fn preparar(app: &AppHandle, tela: Tela, area: RECT) {
    if aberta() { return }
    let r = nova(app, tela, area);
    moldura(r, tela.toda);
    let ((x, y), e) = (lugar(r, tela.util, tela.escala()), tela.escala());
    crate::abrir_painel(app, NOME, "gravacao", "Gravação do Vitral", TAMANHO, move |j| j.skip_taskbar(true).always_on_top(true).focused(false).position(x as f64 / e, y as f64 / e));
}
/// Pedida pelo controle, no meio de um jogo: a tela inteira, sem barra nem moldura por cima dele.
pub fn preparar_quieta(app: &AppHandle, tela: Tela) { if !aberta() { let t = tela.toda; nova(app, tela, RECT { left: 0, top: 0, right: t.right - t.left, bottom: t.bottom - t.top }); } }
fn nova(app: &AppHandle, tela: Tela, area: RECT) -> RECT {
    let c = app.state::<Guardada>().ler().captura;
    let (l, a) = (tela.toda.right - tela.toda.left, tela.toda.bottom - tela.toda.top);
    let r = filme::area_boa(area, l, a);
    let r = RECT { left: r.left + tela.toda.left, top: r.top + tela.toda.top, right: r.right + tela.toda.left, bottom: r.bottom + tela.toda.top };
    *ATUAL.lock().unwrap() = Some(Arc::new(Sessao { tela, area: r, fase: AtomicU8::new(PRONTA), desde: Mutex::new(Instant::now()), descartar: false.into(), k: Controle { som: c.som.into(), mic: c.mic.into(), ..Default::default() } }));
    r
}
/// Embaixo da área; sem espaço, em cima dela; e se ela ocupa tudo, dentro, no alto.
fn lugar(r: RECT, t: RECT, e: f64) -> (i32, i32) {
    let (l, a, vao) = ((TAMANHO.0 * e) as i32, (TAMANHO.1 * e) as i32, (12.0 * e) as i32);
    let x = ((r.left + r.right - l) / 2).clamp(t.left + vao, (t.right - l - vao).max(t.left + vao));
    let y = if r.bottom + vao + a <= t.bottom { r.bottom + vao } else if r.top - vao - a >= t.top { r.top - vao - a } else { r.top.max(t.top) + vao };
    (x, y)
}
/// Aparece no lugar, sem tirar o teclado de ninguém, e invisível para qualquer gravação.
pub fn mostrar(j: &WebviewWindow) -> Resposta<()> {
    let Some(s) = atual() else { return j.close().map_err(texto) };
    let h = j.hwnd().map_err(texto)?;
    let e = s.tela.escala();
    let (x, y) = lugar(s.area, s.tela.util, e);
    unsafe {
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        for f in [SWP_NOREDRAW, SWP_SHOWWINDOW] { SetWindowPos(h, Some(HWND_TOPMOST), x, y, (TAMANHO.0 * e) as i32, (TAMANHO.1 * e) as i32, SWP_NOACTIVATE | f).map_err(texto)? }
    }
    Ok(())
}
fn largar(app: &AppHandle) {
    *ATUAL.lock().unwrap() = None;
    tirar_moldura();
    if let Some(j) = app.get_webview_window(NOME) { let _ = j.close(); }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estado { fase: &'static str, /** Em milésimos. */ tempo: i64, /** Quanto falta para começar. */ faltam: u32, pausada: bool, som: bool, mic: bool, sem_mic: bool, largura: i32, altura: i32 }
#[tauri::command(async)]
pub fn gravacao_ler() -> Option<Estado> {
    let s = atual()?;
    let (fase, ha) = (s.fase.load(Relaxed), s.desde.lock().unwrap().elapsed().as_secs() as u32);
    Some(Estado { fase: ["pronta", "contando", "gravando", "salvando"][fase as usize], tempo: s.k.tempo.load(Relaxed), faltam: 3u32.saturating_sub(ha).max(1), pausada: s.k.pausada.load(Relaxed), som: s.k.som.load(Relaxed), mic: s.k.mic.load(Relaxed), sem_mic: s.k.sem_mic.load(Relaxed), largura: s.area.right - s.area.left, altura: s.area.bottom - s.area.top })
}
/// "iniciar", "parar", "pausar", "som", "mic" ou "descartar". Sem começar ainda, descartar só fecha.
#[tauri::command(async)]
pub fn gravacao_agir(app: AppHandle, acao: String) -> Resposta<()> {
    let s = atual().ok_or("A gravação já terminou.")?;
    let fase = s.fase.load(Relaxed);
    match acao.as_str() {
        "iniciar" => if s.fase.compare_exchange(PRONTA, CONTANDO, Relaxed, Relaxed).is_ok() { *s.desde.lock().unwrap() = Instant::now(); thread::spawn(move || contar(app, s)); },
        "parar" => if fase == GRAVANDO { s.k.parar.store(true, Relaxed) } else if fase != SALVANDO { largar(&app) },
        "pausar" if fase == GRAVANDO => { s.k.pausada.fetch_xor(true, Relaxed); }
        // Vale só para esta: o microfone ligado uma vez não pode ficar ligado na próxima sem a pessoa lembrar.
        "som" => { s.k.som.fetch_xor(true, Relaxed); }
        "mic" => { s.k.mic.fetch_xor(true, Relaxed); }
        "descartar" => { s.descartar.store(true, Relaxed); if fase == GRAVANDO { s.k.parar.store(true, Relaxed) } else if fase != SALVANDO { largar(&app) } }
        _ => {}
    }
    Ok(())
}
fn contar(app: AppHandle, s: Arc<Sessao>) {
    while s.desde.lock().unwrap().elapsed() < Duration::from_secs(3) { thread::sleep(Duration::from_millis(40)); if !atual().is_some_and(|a| Arc::ptr_eq(&a, &s)) { return } }
    let c = app.state::<Guardada>().ler().captura;
    let nome = format!("Gravação {}", copiados::hora_no_nome());
    let pronto = pasta().and_then(|p| std::fs::create_dir_all(&p).map(|_| p).map_err(texto)).and_then(|p| {
        // Com outro nome até o fim: se faltar luz no meio, não sobra um vídeo que não abre.
        let (feito, meio) = (super::livre(&p, &nome, "mp4"), p.join(format!("{nome}.gravando")));
        let (t, r) = (s.tela.toda, s.area);
        let pedido = Pedido { tela: s.tela.id, area: RECT { left: r.left - t.left, top: r.top - t.top, right: r.right - t.left, bottom: r.bottom - t.top }, quadros: if c.quadros > 30 { 60 } else { 30 }, arquivo: meio.clone() };
        let foi = filme::gravar(&pedido, &s.k, || { s.fase.store(GRAVANDO, Relaxed); cor(VERMELHO); });
        s.fase.store(SALVANDO, Relaxed);
        if s.descartar.load(Relaxed) { let _ = std::fs::remove_file(&meio); return Ok(None) }
        match foi { Ok((foto, aviso)) => std::fs::rename(&meio, &feito).map(|_| Some((feito, foto, aviso))).map_err(texto), Err(e) => { let _ = std::fs::remove_file(&meio); Err(e.message()) } }
    });
    let tempo = s.k.tempo.load(Relaxed) / 1000;
    largar(&app);
    match pronto {
        Ok(None) => {}
        Ok(Some((a, foto, aviso))) => {
            let id = super::novo_id();
            { let mut v = FEITAS.lock().unwrap(); v.insert(0, (id, a.clone())); v.truncate(6); }
            let pequena = foto.and_then(|i| imagem::em_png(&imagem::menor(&i, 200))).map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
            let mb = std::fs::metadata(&a).map_or(0, |m| m.len()) as f64 / 1048576.0;
            let copiou = copiados::levar_arquivos(&[a.to_string_lossy().into_owned()]).is_ok();
            super::recado(&app, if aviso.is_some() { "A gravação parou antes, mas foi salva" } else if copiou { "Gravação salva e copiada" } else { "Gravação salva" }, &aviso.unwrap_or_else(|| format!("{}:{:02}, {:.1} MB", tempo / 60, tempo % 60, mb).replace('.', ",")), pequena, vec!["Assistir".into(), "Salvar como".into(), "Mostrar na pasta".into()], id);
        }
        Err(e) => super::recado(&app, "A gravação não deu certo", &e, None, vec![], 0),
    }
}
/// Fechando o Vitral no meio: salva o que tem.
pub fn encerrar() {
    let Some(s) = atual() else { return };
    s.k.parar.store(true, Relaxed);
    let t = Instant::now();
    while matches!(s.fase.load(Relaxed), GRAVANDO | SALVANDO) && aberta() && t.elapsed() < Duration::from_secs(10) { thread::sleep(Duration::from_millis(50)) }
}

/// As últimas, para os botões do aviso.
static FEITAS: Mutex<Vec<(u32, PathBuf)>> = Mutex::new(vec![]);
/// Clicaram no aviso. Diz se era de uma gravação.
pub fn do_recado(app: &AppHandle, id: u32, botao: Option<usize>) -> Option<Resposta<()>> {
    let a = FEITAS.lock().unwrap().iter().find(|f| f.0 == id)?.1.to_string_lossy().into_owned();
    Some(match botao {
        None | Some(0) => acervo::acervo_executar("abrir".into(), a).map(|_| ()),
        Some(1) => mudar_de_lugar(app, id, Path::new(&a)),
        _ => if acervo::mostrar(&a) { Ok(()) } else { acervo::acervo_executar("explorer".into(), a).map(|_| ()) },
    })
}
/// Pergunta onde fica e leva o arquivo para lá, em vez de deixar dois iguais.
fn mudar_de_lugar(app: &AppHandle, id: u32, a: &Path) -> Resposta<()> {
    if !a.exists() { return Err("Essa gravação não está mais na pasta.".into()) }
    let nome = a.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(p) = super::salvar_como(0, a.parent().unwrap_or(a), &nome, "mp4")? else { return Ok(()) };
    if p == a { return Ok(()) }
    // Para outro disco não dá para só mudar o nome.
    if std::fs::rename(a, &p).is_err() { std::fs::copy(a, &p).map_err(texto)?; let _ = std::fs::remove_file(a); }
    if let Some(f) = FEITAS.lock().unwrap().iter_mut().find(|f| f.0 == id) { f.1 = p.clone() }
    let _ = copiados::levar_arquivos(&[p.to_string_lossy().into_owned()]);
    super::salva(app, &p);
    Ok(())
}
/// A mesma que o Windows usa, no idioma dele.
fn pasta() -> Resposta<PathBuf> {
    let v = unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_CREATE, None).map_err(|e| e.message())?; let t = p.to_string().map_err(texto); CoTaskMemFree(Some(p.0 as _)); PathBuf::from(t?) };
    Ok(["Gravações de Tela", "Screen Recordings"].iter().map(|n| v.join(n)).find(|p| p.is_dir()).unwrap_or_else(|| v.join("Gravações de Tela")))
}

// ---------- a moldura ----------
const BRANCO: u32 = 0x00FF_FFFF;
const VERMELHO: u32 = 0x003C_3CF0;
static COR: AtomicU32 = AtomicU32::new(BRANCO);
static LADOS: [AtomicIsize; 4] = [const { AtomicIsize::new(0) }; 4];
/// Quatro tiras em volta, por onde o clique passa. Uma janela só, do tamanho da área, pesaria em cima de um jogo.
fn moldura(r: RECT, t: RECT) {
    COR.store(BRANCO, Relaxed);
    thread::spawn(move || unsafe {
        let Ok(m) = GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tira), hInstance: m.into(), lpszClassName: w!("VitralMoldura"), ..Default::default() });
        for (i, f) in tiras(r, t).into_iter().enumerate() {
            if f.right <= f.left || f.bottom <= f.top { continue }
            let Ok(h) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("VitralMoldura"), None, WS_POPUP, f.left, f.top, f.right - f.left, f.bottom - f.top, None, None, Some(m.into()), None) else { continue };
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 230, LWA_ALPHA);
            let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            LADOS[i].store(h.0 as isize, Relaxed);
        }
        // Cancelou enquanto elas nasciam.
        if !aberta() { tirar_moldura() }
        let mut g = MSG::default();
        while LADOS.iter().any(|l| l.load(Relaxed) != 0) && GetMessageW(&mut g, None, 0, 0).as_bool() { DispatchMessageW(&g); }
    });
}
/// Por fora da área, e só o que cabe na tela.
fn tiras(r: RECT, t: RECT) -> [RECT; 4] {
    const G: i32 = 3;
    let fora = RECT { left: r.left - G, top: r.top - G, right: r.right + G, bottom: r.bottom + G };
    [RECT { bottom: r.top, ..fora }, RECT { top: r.bottom, ..fora }, RECT { right: r.left, top: r.top, bottom: r.bottom, ..fora }, RECT { left: r.right, top: r.top, bottom: r.bottom, ..fora }].map(|f| RECT { left: f.left.max(t.left), top: f.top.max(t.top), right: f.right.min(t.right), bottom: f.bottom.min(t.bottom) })
}
fn cada_tira(f: impl Fn(HWND)) { for l in &LADOS { let h = l.load(Relaxed); if h != 0 { f(HWND(h as _)) } } }
fn cor(c: u32) { COR.store(c, Relaxed); cada_tira(|h| { let _ = unsafe { InvalidateRect(Some(h), None, true) }; }) }
fn tirar_moldura() { cada_tira(|h| { let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }; }) }
unsafe extern "system" fn tira(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => { let mut p = PAINTSTRUCT::default(); let dc = BeginPaint(h, &mut p); let b = CreateSolidBrush(COLORREF(COR.load(Relaxed))); FillRect(dc, &p.rcPaint, b); let _ = DeleteObject(b.into()); let _ = EndPaint(h, &p); LRESULT(0) }
        WM_CLOSE => { for s in &LADOS { let _ = s.compare_exchange(h.0 as isize, 0, Relaxed, Relaxed); } let _ = DestroyWindow(h); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn r(a: i32, b: i32, c: i32, d: i32) -> RECT { RECT { left: a, top: b, right: c, bottom: d } }
    #[test] fn barra_fora_da_area_quando_cabe() {
        let t = r(0, 0, 2560, 1380); assert_eq!(lugar(r(400, 300, 1200, 900), t, 1.0), (598, 912)); assert_eq!(lugar(r(400, 700, 1200, 1370), t, 1.0), (598, 628)); assert_eq!(lugar(r(0, 0, 2560, 1440), t, 1.0), (1078, 12)); assert_eq!(lugar(r(0, 300, 200, 500), t, 1.0).0, 12); assert_eq!(lugar(r(2400, 300, 2560, 500), t, 1.0).0, 2560 - 404 - 12);
    }
    #[test] fn moldura_so_na_tela_dela() { let t = r(0, 0, 100, 100); assert_eq!(tiras(r(10, 10, 50, 50), t), [r(7, 7, 53, 10), r(7, 50, 53, 53), r(7, 10, 10, 50), r(50, 10, 53, 50)]); assert!(tiras(t, t).iter().all(|f| f.right <= f.left || f.bottom <= f.top)); }
    /// Grava de verdade um pedaço da tela: `cargo test grava_de_verdade -- --ignored --nocapture`. Deixa o arquivo em %TEMP%.
    #[test] #[ignore] fn grava_de_verdade() {
        let t = crate::beirada::ler_telas()[0]; let a = std::env::temp_dir().join("vitral-gravacao.mp4"); let k = Arc::new(Controle { som: true.into(), ..Default::default() }); let k2 = k.clone();
        thread::spawn(move || { let s = |n| thread::sleep(Duration::from_millis(n)); s(2500); k2.pausada.store(true, Relaxed); s(1500); k2.pausada.store(false, Relaxed); s(2500); k2.parar.store(true, Relaxed) });
        let (foto, aviso) = filme::gravar(&Pedido { tela: t.id, area: filme::area_boa(r(200, 200, 1480, 920), 2560, 1440), quadros: 30, arquivo: a.clone() }, &k, || {}).unwrap(); println!("{:?} foto {:?} aviso {aviso:?} tempo {} ms, {} KB", a, foto.map(|f| (f.l, f.a)), k.tempo.load(Relaxed), std::fs::metadata(&a).unwrap().len() / 1024);
    }
}
