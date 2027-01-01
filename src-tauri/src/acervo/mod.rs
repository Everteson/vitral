//! Acervo, o nosso explorador de arquivos. Aqui ficam as janelas e o que a tela pede; ler pasta, ícones, lugares e o aviso de mudança ficam ao lado.
//! O plano está em `docs/acervo.md`.
pub mod arrasto;
mod busca;
mod caixa;
mod casca;
pub mod icones;
mod inicio;
mod lugares;
pub mod mexer;
mod obra;
mod olho;
pub mod pasta;
pub mod prancheta;
pub mod saltar;
pub mod tomar;
mod virtuais;
pub mod visto;

use std::{collections::HashMap, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, Ordering::Relaxed}, Mutex, OnceLock}, thread};
use serde::{Deserialize, Serialize};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}}};
use crate::{apps, config::Guardada, queda, vidro::{Cartao, Vidro}, vigia, Resposta, NAVEGADOR};

pub use casca::{numa_sta, texto};
const PREFIXO: &str = "acervo-";
/// Como o Windows chama o Explorer na lista de apps. No dock, a nossa janela fica junto dele.
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";
static APP: OnceLock<AppHandle> = OnceLock::new();
/// `abas` só vem quando a janela está voltando de uma queda, com `atual` sendo a da frente.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Comeco { caminho: String, marcar: Option<String>, /** Quando são vários. */ #[serde(default)] marcados: Vec<String>, abas: Vec<String>, atual: usize, /** Algo que a pessoa precisa saber ao abrir. */ #[serde(default)] aviso: String, /** Já abre procurando isto. */ #[serde(default)] busca: String }
#[derive(Default)]
struct Janela { h: isize, comeco: Comeco, agora: Comeco, maximizada: bool }
static JANELAS: Mutex<Option<HashMap<String, Janela>>> = Mutex::new(None);

pub fn iniciar(app: AppHandle) { caixa::limpar_emprestados(); let _ = APP.set(app.clone()); if queda::tentativa() > 0 { reabrir(&app) } }

// ---------- depois de uma queda ----------
/// O navegador embutido pode ser derrubado por outro programa. Quem estava com pastas abertas recebe as janelas de volta, com as mesmas abas.
fn arquivo(app: &AppHandle) -> Option<PathBuf> { app.path().app_config_dir().ok().map(|p| p.join("acervo-abertas.json")) }
pub fn guardar_abertas(app: &AppHandle) {
    let l: Vec<Comeco> = JANELAS.lock().unwrap().iter().flatten().map(|(_, j)| Comeco { aviso: if mexer::andando() { "O Vitral precisou reabrir e a tarefa parou no meio. O que já tinha ido está inteiro.".into() } else { String::new() }, ..j.agora.clone() }).filter(|c| !c.abas.is_empty()).collect();
    if let Some(a) = arquivo(app).filter(|_| !l.is_empty()) { if let Err(e) = crate::notas::gravar(&a, &l) { eprintln!("acervo: {e}") } }
}
fn reabrir(app: &AppHandle) {
    let Some(a) = arquivo(app) else { return };
    let l: Vec<Comeco> = std::fs::read(&a).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let _ = std::fs::remove_file(a);
    for c in l { abrir(c); }
}
/// A tela conta quais pastas estão abertas.
#[tauri::command]
pub fn acervo_lembrar(janela: WebviewWindow, abas: Vec<String>, atual: usize) { if let Some(c) = abas.get(atual).filter(|c| c.contains('\\')) { *ULTIMA.lock().unwrap() = Some(c.clone()) } if let Some(j) = JANELAS.lock().unwrap().get_or_insert_default().get_mut(janela.label()) { j.agora = Comeco { abas, atual, ..Default::default() } } }
/// As pastas que estão na frente em cada janela do Acervo, da usada agora para a usada há mais tempo. Sem nenhuma aberta, a última que ficou.
fn pastas_abertas() -> Vec<String> {
    let mut v: Vec<(usize, String)> = { let ordem = vigia::recentes(); JANELAS.lock().unwrap().iter().flatten().filter_map(|(_, j)| Some((ordem.iter().position(|h| *h == j.h).unwrap_or(usize::MAX), j.agora.abas.get(j.agora.atual)?.clone()))).filter(|(_, c)| saltar::serve(c)).collect() };
    if v.is_empty() { v.extend(ULTIMA.lock().unwrap().clone().filter(|c| saltar::serve(c)).map(|c| (0, c))) }
    v.sort();
    let mut v: Vec<String> = v.into_iter().map(|x| x.1).collect();
    v.dedup();
    v
}
/// A pasta que a pessoa está vendo agora, ou viu por último.
pub fn pasta_da_vez() -> Option<String> { pastas_abertas().into_iter().next() }
static ULTIMA: Mutex<Option<String>> = Mutex::new(None);
pub fn e_nossa(nome: &str) -> bool { nome.starts_with(PREFIXO) }
/// Janela comum do Vitral, que aparece no dock e no Alt + Tab.
pub fn e_janela(h: HWND) -> bool { JANELAS.lock().unwrap().iter().flatten().any(|(_, j)| j.h == h.0 as isize && j.h != 0) }

// ---------- no lugar do Explorer ----------
fn no_lugar() -> bool { APP.get().is_some_and(|a| a.state::<Guardada>().ler().acervo.no_lugar) }
/// Pediram para abrir o Explorer ou uma pasta, pelo dock ou pelo Iniciar? Com a chave ligada, quem abre é o Acervo.
pub fn assumir(id: &str) -> bool {
    if !no_lugar() { return false }
    let onde = if id.eq_ignore_ascii_case(EXPLORER) { String::new() } else {
        match apps::arquivo_de(id).filter(|_| id.starts_with("exe:")) {
            Some(p) if Path::new(&p).is_dir() => p,
            Some(p) if p.to_lowercase().ends_with(".lnk") => match apps::alvo_do_atalho(Path::new(&p)).filter(|a| Path::new(a).is_dir()) { Some(a) => a, None => return false },
            _ => return false,
        }
    };
    abrir(Comeco { caminho: onde, ..Default::default() });
    true
}
/// "Abrir o local do arquivo", com ele marcado.
pub fn mostrar(arquivo: &str) -> bool {
    let p = Path::new(arquivo);
    let (Some(pasta), Some(nome), true) = (p.parent(), p.file_name(), no_lugar()) else { return false };
    abrir(Comeco { caminho: pasta.to_string_lossy().into_owned(), marcar: Some(nome.to_string_lossy().into_owned()), ..Default::default() });
    true
}
pub fn abrir_inicio() { abrir(Comeco::default()); }
/// O PC inteiro, já com o resultado na tela.
pub fn abrir_busca(texto: &str) { abrir(Comeco { busca: texto.into(), ..Default::default() }); }

// ---------- janelas ----------
/// A pasta que outro programa pediu. Se ela já está na frente de uma janela nossa, é essa que vem.
fn abrir_ou_trazer(onde: &str, marcados: &[String]) -> String {
    let ja = JANELAS.lock().unwrap().iter().flatten().find(|(_, j)| j.h != 0 && j.agora.abas.get(j.agora.atual).is_some_and(|a| a.eq_ignore_ascii_case(onde))).map(|(n, j)| (n.clone(), j.h));
    let Some((nome, h)) = ja else { return abrir(Comeco::em(onde, marcados)) };
    vigia::adiar_foco(1500);
    unsafe { crate::dock::trazer(HWND(h as _)) }
    if !marcados.is_empty() { marcar(&nome, onde, marcados) }
    nome
}
fn marcar(janela: &str, onde: &str, nomes: &[String]) { if let Some(a) = APP.get() { let _ = a.emit_to(janela, "marcar", (onde, nomes)); } }
fn a_vista(janela: &str) -> bool { JANELAS.lock().unwrap().get_or_insert_default().get(janela).is_some_and(|j| j.h != 0 && unsafe { IsWindowVisible(HWND(j.h as _)).as_bool() }) }
/// Nascendo todas no meio, a nova tamparia a anterior por inteiro. Como no Windows, ela vem um pouco para o lado e para baixo.
fn ao_lado_das_outras(j: &WebviewWindow) {
    let (Ok(p), Ok(t), Ok(Some(m)), Ok(e)) = (j.outer_position(), j.outer_size(), j.current_monitor(), j.scale_factor()) else { return };
    let outras: Vec<(i32, i32)> = JANELAS.lock().unwrap().iter().flatten().filter(|(_, o)| o.h != 0).filter_map(|(_, o)| unsafe {
        let (h, mut r) = (HWND(o.h as _), RECT::default());
        (IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok()).then_some((r.left, r.top))
    }).collect();
    let u = *m.work_area();
    let fim = (u.position.x + u.size.width as i32 - t.width as i32, u.position.y + u.size.height as i32 - t.height as i32);
    let (x, y) = lugar_livre((p.x, p.y), &outras, (32.0 * e) as i32, (u.position.x, u.position.y), fim);
    if (x, y) != (p.x, p.y) { let _ = j.set_position(tauri::PhysicalPosition::new(x, y)); }
}
/// Desce em degraus até achar onde ninguém começa. Chegando na beirada, recomeça do alto.
fn lugar_livre(quero: (i32, i32), outras: &[(i32, i32)], passo: i32, comeco: (i32, i32), fim: (i32, i32)) -> (i32, i32) {
    let livre = |(x, y): (i32, i32)| !outras.iter().any(|o| (o.0 - x).abs() < passo / 2 && (o.1 - y).abs() < passo / 2);
    let mut p = quero;
    for _ in 0..60 {
        if livre(p) { return p }
        p = (p.0 + passo, p.1 + passo);
        if p.0 > fim.0 { p.0 = comeco.0 }
        if p.1 > fim.1 { p.1 = comeco.1 }
    }
    quero
}
/// Devolve o nome da janela, que ainda vai nascer.
fn abrir(comeco: Comeco) -> String {
    static CONTA: AtomicU32 = AtomicU32::new(1);
    let nome = format!("{PREFIXO}{}", CONTA.fetch_add(1, Relaxed));
    let Some(app) = APP.get().cloned() else { return nome };
    let n = nome.clone();
    // Criar janela dentro de um evento trava no Windows; por isso, em outra thread.
    thread::spawn(move || {
        vigia::adiar_foco(1500);
        let nome = n;
        JANELAS.lock().unwrap().get_or_insert_default().insert(nome.clone(), Janela { comeco, ..Default::default() });
        let c = app.state::<Guardada>().ler().acervo;
        let feita = WebviewWindowBuilder::new(&app, &nome, WebviewUrl::App("index.html#acervo".into()))
            .title("Acervo").inner_size(c.largura.clamp(640.0, 4000.0), c.altura.clamp(420.0, 3000.0)).min_inner_size(640.0, 420.0).center()
            .transparent(true).decorations(false).shadow(false).visible(false)
            .disable_drag_drop_handler().additional_browser_args(NAVEGADOR).build();
        match feita {
            Ok(j) => { ao_lado_das_outras(&j); if let (Ok(h), Some(e)) = (j.hwnd(), JANELAS.lock().unwrap().get_or_insert_default().get_mut(&nome)) { e.h = h.0 as isize }
                let alvo = j.clone(); let _ = j.run_on_main_thread(move || arrasto::receber(&alvo)); }
            Err(e) => { eprintln!("{nome}: {e}"); fechou(&nome) }
        }
    });
    nome
}
pub fn fechou(nome: &str) { olho::fechou(nome); arrasto::fechou(nome); mexer::fechou(nome); busca::fechou(nome); if let Some(j) = JANELAS.lock().unwrap().as_mut() { j.remove(nome); } }

/// A pessoa esticou, encaixou ou maximizou: o botão do canto muda de desenho, e os cantos deixam de ser redondos.
pub fn mudou_tamanho(j: &tauri::Window) {
    let agora = j.is_maximized().unwrap_or(false);
    let mudou = JANELAS.lock().unwrap().get_or_insert_default().get_mut(j.label()).is_some_and(|e| std::mem::replace(&mut e.maximizada, agora) != agora);
    if mudou { let _ = j.emit_to(j.label(), "maximizada", agora); }
}
/// Fechando: a próxima abre do mesmo tamanho.
pub fn fechando(j: &tauri::Window) {
    if j.is_maximized().unwrap_or(true) || j.is_minimized().unwrap_or(true) { return }
    let (Ok(t), Ok(e)) = (j.inner_size(), j.scale_factor()) else { return };
    let (l, a) = ((t.width as f64 / e).round(), (t.height as f64 / e).round());
    let c = j.state::<Guardada>();
    let antes = c.ler().acervo;
    if (antes.largura, antes.altura) != (l, a) { let _ = c.mudar(serde_json::json!({ "acervo": { "largura": l, "altura": a } })); }
}

/// O vidro de janela comum: ela inteira, com os cantos do próprio Windows. Roda na thread da janela.
pub fn vidro(janela: &WebviewWindow, cartoes: &[Cartao], forca: f32, com_vidro: bool) -> Result<()> {
    let (Ok(h), nome, v) = (janela.hwnd(), janela.label(), janela.state::<Vidro>()) else { return Ok(()) };
    if !v.tem(nome) { v.anexar(nome, h.0, false)? }
    let canto = if cartoes.first().is_some_and(|c| c.r > 0.0) { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as _, 4);
        // O fio de luz da borda é nosso.
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE as *const _ as _, 4);
    }
    // O Windows arredonda em 8, e em nada quando o tema é de canto reto.
    let escala = janela.scale_factor().unwrap_or(1.0) as f32;
    v.cobrir(nome, com_vidro.then_some(forca), if canto == DWMWCP_ROUND { 8.0 * escala } else { 0.0 }, escala)?;
    v.acertar_lentes(false, false);
    Ok(())
}

// ---------- o que a tela pede ----------
#[tauri::command]
pub fn acervo_abrir(caminho: String) { abrir(Comeco { caminho, ..Default::default() }); }
#[tauri::command]
pub fn acervo_comeco(janela: WebviewWindow) -> Comeco { JANELAS.lock().unwrap().get_or_insert_default().get(janela.label()).map(|j| j.comeco.clone()).unwrap_or_default() }

#[tauri::command(async)]
pub fn acervo_ler(app: AppHandle, caminho: String, ordem: String, desce: bool) -> Resposta<Response> {
    let ordenada = |v| pasta::empacotar(&pasta::ordenar(v, pasta::Ordem::de(&ordem), desce));
    if caminho == virtuais::LIXEIRA { let mut b = ordenada(virtuais::lixeira()?); b[12] = 8; return Ok(Response::new(b)) }
    if caminho == virtuais::REDE || virtuais::e_computador(&caminho) { return Ok(Response::new(ordenada(virtuais::rede(&caminho)?))) }
    // Dentro de um compactado a pasta é só para ler, e a tela precisa saber.
    if let Some((a, d)) = caixa::separar(&caminho) { let mut b = ordenada(caixa::listar(&a, &d)?); b[12] = 1; return Ok(Response::new(b)) }
    let ocultos = app.state::<Guardada>().ler().acervo.ocultos;
    Ok(Response::new(pasta::empacotar(&pasta::ordenar(pasta::listar(&caminho, ocultos)?, pasta::Ordem::de(&ordem), desce))))
}
#[tauri::command(async)]
pub fn acervo_resolver(texto: String, de: String) -> Resposta<Comeco> { pasta::resolver(&texto, &de).map(|(caminho, marcar)| Comeco { caminho, marcar, ..Default::default() }) }
#[tauri::command(async)]
pub fn acervo_lugares() -> Resposta<Vec<lugares::Lugar>> { casca::numa_sta(lugares::ler) }
#[tauri::command(async)]
pub fn acervo_ramos(app: AppHandle, caminho: String) -> Resposta<Vec<lugares::Ramo>> { lugares::ramos(&caminho, app.state::<Guardada>().ler().acervo.ocultos) }
#[tauri::command(async)]
pub fn acervo_recentes() -> Resposta<Vec<inicio::Recente>> { casca::numa_sta(inicio::recentes) }
#[tauri::command(async)]
pub fn acervo_fixar(app: AppHandle, caminho: String, sim: bool) -> Resposta<()> { inicio::fixar(caminho, sim)?; for n in app.webview_windows().keys().filter(|n| e_nossa(n)) { let _ = app.emit_to(n.as_str(), "lugares", ()); } Ok(()) }
#[tauri::command(async)]
pub fn acervo_esquecer(caminho: String) -> Resposta<()> { inicio::esquecer(caminho) }
/// A pessoa ficou um tempo nesta pasta: conta para as frequentes do Windows.
#[tauri::command]
pub fn acervo_visitou(caminho: String) { match caixa::separar(&caminho) { None => inicio::abriu(&caminho, true), Some((_, d)) if d.is_empty() => inicio::abriu(&caminho, false), _ => {} } }
#[tauri::command(async)]
pub fn acervo_tipos(finais: Vec<String>) -> HashMap<String, String> { icones::tipos(finais) }
#[tauri::command(async)]
pub fn acervo_miniatura(caminho: String, lado: i32) -> Resposta<Response> { icones::miniatura(&caminho, lado.clamp(16, 1024)).map(Response::new).map_err(|e| e.message()) }
#[tauri::command(async)]
pub fn acervo_ver(caminho: String) -> Resposta<visto::Visto> { visto::ver(&caminho) }
#[tauri::command(async)]
pub fn acervo_detalhes(caminho: String) -> Vec<(String, String)> { caixa::trazer(vec![caminho], false).map(|v| visto::detalhes(&v[0])).unwrap_or_default() }
#[tauri::command(async)]
pub fn acervo_senha(caminho: String, senha: String) { if let Some((a, _)) = caixa::separar(&caminho) { caixa::lembrar_senha(&a, senha) } }
#[tauri::command(async)]
pub fn acervo_buscar(janela: WebviewWindow, caminho: String, texto: String) -> Resposta<u32> { busca::comecar(janela.label(), &caminho, &texto, janela.state::<Guardada>().ler().acervo.ocultos) }
#[tauri::command(async)]
pub fn acervo_achados(id: u32, ordem: String, desce: bool, espera: bool) -> Resposta<Response> { busca::achados(id, pasta::Ordem::de(&ordem), desce, espera).map(Response::new) }
#[tauri::command]
pub fn acervo_parar_busca(janela: WebviewWindow) { busca::parar(janela.label()) }
#[tauri::command(async)]
pub fn acervo_medir(janela: WebviewWindow, caminho: String) -> Resposta<Option<busca::Medida>> { busca::medir(janela.label(), &caminho) }
#[tauri::command]
pub fn acervo_parar_de_medir(janela: WebviewWindow) { busca::parar_de_medir(janela.label()) }
#[tauri::command]
pub fn acervo_olhar(janela: WebviewWindow, mut pastas: Vec<String>) { pastas.retain(|p| caixa::separar(p).is_none()); olho::olhar(janela.app_handle(), janela.label(), pastas) }

/// Abre com o programa de sempre. Atalho para uma pasta não sai daqui: devolve para onde ele aponta.
#[tauri::command(async)]
pub fn acervo_executar(acao: String, caminho: String) -> Resposta<Option<String>> {
    // De dentro de um compactado abre uma cópia. Das propriedades, valem as do compactado.
    let dele = caixa::separar(&caminho).filter(|(_, d)| !d.is_empty());
    let caminho = match &dele { Some((a, _)) if acao == "propriedades" => a.to_string_lossy().into_owned(), _ => caixa::trazer(vec![caminho], true)?.remove(0) };
    if dele.is_some() && acao == "abrir" && caixa::e_caixa(Path::new(&caminho)) { return Ok(Some(caminho)) }
    let p = Path::new(&caminho);
    let pasta = p.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    match acao.as_str() {
        "abrir" => {
            if caminho.to_lowercase().ends_with(".lnk") { if let Some(a) = apps::alvo_do_atalho(p).filter(|a| Path::new(a).is_dir()) { return Ok(Some(a)) } }
            match chamar("", &caminho, None, &pasta) {
                // Ninguém abre esse tipo ainda: a pessoa escolhe quem.
                Err(e) if e == SEM_PROGRAMA => chamar("openas", &caminho, None, &pasta)?,
                Err(_) if !p.exists() => return Err("Esse arquivo não existe mais.".into()),
                r => r?,
            }
            if dele.is_none() { inicio::abriu(&caminho, false) }
        }
        "com" => chamar("openas", &caminho, None, &pasta)?,
        "admin" => chamar("runas", &caminho, None, &pasta)?,
        "propriedades" => chamar("properties", &caminho, None, &pasta)?,
        "explorer" => { tomar::deixar(); chamar("", "explorer.exe", Some(&if caminho.starts_with("shell:") { caminho.clone() } else if p.is_dir() { format!("\"{caminho}\"") } else { format!("/select,\"{caminho}\"") }), "")? }
        // O Terminal do Windows, ou o PowerShell em quem não tem.
        "terminal" => if chamar("", "wt.exe", Some(&format!("-d \"{}\"", if caminho.ends_with('\\') { format!("{caminho}\\") } else { caminho.clone() })), &caminho).is_err() { chamar("", "powershell.exe", None, &caminho)? },
        _ => return Err(format!("ação desconhecida: {acao}")),
    }
    Ok(None)
}
const SEM_PROGRAMA: &str = "Nenhum programa abre esse tipo de arquivo.";
/// Numa thread só dela: programas que se penduram no Windows podem demorar para responder.
fn chamar(verbo: &str, alvo: &str, com: Option<&str>, pasta: &str) -> Resposta<()> {
    vigia::adiar_foco(900);
    let (verbo, alvo, com, pasta) = (HSTRING::from(verbo), HSTRING::from(alvo), com.map(HSTRING::from), HSTRING::from(pasta));
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let nada = PCWSTR::null();
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: if verbo == "properties" { SEE_MASK_INVOKEIDLIST } else { SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI },
            lpVerb: if verbo.is_empty() { nada } else { PCWSTR(verbo.as_ptr()) }, lpFile: PCWSTR(alvo.as_ptr()), lpParameters: com.as_ref().map_or(nada, |c| PCWSTR(c.as_ptr())),
            lpDirectory: if pasta.is_empty() { nada } else { PCWSTR(pasta.as_ptr()) }, nShow: SW_SHOWNORMAL.0, ..Default::default()
        };
        ShellExecuteExW(&mut i)
    }).join().map_err(|_| "O Windows não respondeu.".to_string())?.or_else(|e| match WIN32_ERROR::from_error(&e) { Some(ERROR_CANCELLED) => Ok(()), Some(ERROR_NO_ASSOCIATION) => Err(SEM_PROGRAMA.into()), _ => Err(e.message()) })
}

#[tauri::command]
pub fn acervo_janela(janela: WebviewWindow, acao: String) -> Resposta<()> {
    match acao.as_str() { "minimizar" => janela.minimize(), "cheia" => janela.set_fullscreen(!janela.is_fullscreen().unwrap_or(false)), "maximizar" if janela.is_maximized().unwrap_or(false) => janela.unmaximize(), "maximizar" => janela.maximize(), _ => janela.close() }.map_err(crate::texto)
}
#[tauri::command]
pub fn acervo_titulo(janela: WebviewWindow, titulo: String) -> Resposta<()> { janela.set_title(&titulo).map_err(crate::texto) }

#[cfg(test)]
mod testes_das_janelas {
    use super::lugar_livre;
    #[test] fn a_nova_nao_tampa_a_anterior() {
        let (a, b) = ((0, 0), (1440, 560));
        assert_eq!(lugar_livre((720, 279), &[], 32, a, b), (720, 279));
        assert_eq!(lugar_livre((720, 279), &[(720, 279)], 32, a, b), (752, 311));
        assert_eq!(lugar_livre((720, 279), &[(720, 279), (752, 311)], 32, a, b), (784, 343));
        // No fim da tela, volta para o alto; e numa que ocupa tudo, fica onde der.
        assert_eq!(lugar_livre((720, 550), &[(720, 550)], 32, a, b), (752, 0));
        assert_eq!(lugar_livre((0, 0), &[(0, 0)], 32, a, (0, 0)), (0, 0));
    }
}
