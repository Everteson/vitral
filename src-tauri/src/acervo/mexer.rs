//! O que muda arquivos: cada pedido vira uma tarefa, que anda sozinha, mostra quanto falta, pode parar e pode ser desfeita.
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, Ordering::*}, mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::{core::*, Win32::{Storage::FileSystem::*, System::Com::*, UI::Shell::*}};
use super::{arrasto, caixa, virtuais, casca::{self, Pedido}, obra::{self, Controle, Escolha, Falha, Plano}, prancheta, APP};
use crate::Resposta;

struct Tarefa { id: u32, janela: String, acao: &'static str, c: Arc<Controle>, quantos: u64, total: u64, comeco: Instant, espera: Option<mpsc::Sender<Option<Escolha>>> }
static TAREFAS: Mutex<Vec<Tarefa>> = Mutex::new(vec![]);
#[derive(Serialize, Clone)]
pub struct Andamento { id: u32, acao: &'static str, nome: String, feitos: f64, quantos: f64, bytes: f64, total: f64, parada: bool, ms: f64 }
#[derive(Serialize, Clone)]
struct Lado { tam: f64, data: f64 }
#[derive(Serialize, Clone)]
struct Pergunta { id: u32, acao: &'static str, quantos: usize, nome: String, pasta: String, novo: Lado, antigo: Lado }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Fim { id: u32, acao: &'static str, feitos: usize, pulados: usize, quantas_falhas: usize, falhas: Vec<Falha>, negado: bool, sem_lixeira: bool, cancelada: bool, destino: String, novos: Vec<String>, desfaz: bool }

// ---------- desfazer ----------
/// O que foi feito, guardado do jeito que dá para voltar. Voltar devolve o contrário, e é assim que refazer funciona.
enum Feito { Criou(Vec<PathBuf>), Moveu(Vec<(PathBuf, PathBuf)>), Lixeira(Vec<(PathBuf, PathBuf)>) }
impl Feito { fn vazio(&self) -> bool { match self { Self::Criou(v) => v.is_empty(), Self::Moveu(v) | Self::Lixeira(v) => v.is_empty() } } }
static FEITOS: Mutex<Vec<Feito>> = Mutex::new(vec![]);
static DESFEITOS: Mutex<Vec<Feito>> = Mutex::new(vec![]);
fn anotar(f: Feito) -> bool {
    if f.vazio() { return false }
    let mut v = FEITOS.lock().unwrap();
    v.push(f);
    if v.len() > 50 { v.remove(0); }
    DESFEITOS.lock().unwrap().clear();
    true
}
fn inverter(f: Feito, id: u32, c: &Controle) -> (Feito, Vec<Falha>) {
    match f {
        // Desfazer uma cópia não apaga: manda para a Lixeira.
        Feito::Criou(v) => { let (foram, falhas) = casca::lixeira(v.into_iter().filter(|p| obra::atributos(p).is_some()).collect()); (Feito::Lixeira(foram), falhas) }
        Feito::Lixeira(v) => { let (voltaram, falhas) = casca::restaurar(&v); (Feito::Criou(voltaram), falhas) }
        Feito::Moveu(v) => {
            for (de, _) in &v { if let Some(p) = de.parent() { let _ = std::fs::create_dir_all(p); } }
            let p = obra::por_pares(&v.into_iter().map(|(de, para)| (para, de)).collect::<Vec<_>>(), true, false);
            medir(id, &p);
            let e = if p.repetidos.is_empty() { Some(Escolha::Ambos) } else { perguntar(id, "desfazer", &p) };
            let Some(e) = e else { return (Feito::Moveu(vec![]), vec![]) };
            let r = obra::fazer(p, e, c);
            (Feito::Moveu(r.movidos), r.falhas)
        }
    }
}

// ---------- tarefas ----------
fn mandar<T: Serialize + Clone>(janela: &str, evento: &str, dado: T) { if let Some(a) = APP.get() { let _ = a.emit_to(janela, evento, dado); } }
fn todas(evento: &str, dado: impl Serialize + Clone) { if let Some(a) = APP.get() { for n in a.webview_windows().keys().filter(|n| super::e_nossa(n)) { let _ = a.emit_to(n.as_str(), evento, dado.clone()); } } }
fn andamento() -> Vec<Andamento> {
    TAREFAS.lock().unwrap().iter().map(|t| Andamento { id: t.id, acao: t.acao, nome: t.c.nome.lock().unwrap().clone(), feitos: t.c.feitos.load(Relaxed) as f64, quantos: t.quantos as f64, bytes: t.c.bytes.load(Relaxed) as f64, total: t.total as f64, parada: t.c.parada.load(Relaxed), ms: t.comeco.elapsed().as_millis() as f64 }).collect()
}
/// Alguma janela do Acervo está na frente? Lá a cópia já tem o cartão dela.
fn a_vista() -> bool {
    let Some(a) = APP.get() else { return false };
    let f = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    a.webview_windows().iter().any(|(n, j)| super::e_nossa(n) && j.hwnd().is_ok_and(|h| h.0 == f.0))
}
/// O que acaba num instante não aparece, nem o que está esperando a pessoa responder.
const DEMORA: u128 = 1200;
fn quer_ilha() -> bool { APP.get().is_some_and(|a| a.state::<crate::config::Guardada>().ler().ilha.copias) }
fn na_ilha() {
    let esperando: Vec<u32> = TAREFAS.lock().unwrap().iter().filter(|t| t.espera.is_some()).map(|t| t.id).collect();
    let v = if quer_ilha() && !a_vista() { andamento().into_iter().filter(|o| o.ms > DEMORA as f64 && !esperando.contains(&o.id)).collect() } else { vec![] };
    mandar("ilha", "obras-ilha", v);
}
/// O fim, só do que a ilha estava acompanhando.
#[derive(Serialize, Clone)]
struct Acabou { acao: &'static str, feitos: usize, falhas: usize }
fn comecar(janela: &str, acao: &'static str, f: impl FnOnce(u32, &Controle) -> Fim + Send + 'static) -> u32 {
    static IDS: AtomicU32 = AtomicU32::new(1);
    let (id, c, janela) = (IDS.fetch_add(1, Relaxed), Arc::new(Controle::default()), janela.to_string());
    TAREFAS.lock().unwrap().push(Tarefa { id, janela: janela.clone(), acao, c: c.clone(), quantos: 0, total: 0, comeco: Instant::now(), espera: None });
    // Conta quanto falta enquanto ela existir.
    thread::spawn(move || while TAREFAS.lock().unwrap().iter().any(|t| t.id == id) { thread::sleep(Duration::from_millis(150)); { todas("obras", andamento()); na_ilha() } });
    thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(id, &c)));
        let durou = TAREFAS.lock().unwrap().iter().find(|t| t.id == id).map_or(0, |t| t.comeco.elapsed().as_millis());
        TAREFAS.lock().unwrap().retain(|t| t.id != id);
        let mut fim = r.unwrap_or_else(|_| Fim { quantas_falhas: 1, falhas: vec![Falha::nova(Path::new(""), "Algo deu errado no meio. O que já tinha sido feito continua feito.")], ..Default::default() });
        (fim.id, fim.acao, fim.cancelada) = (id, acao, c.cancelada.load(Relaxed));
        if fim.quantas_falhas == 0 { fim.quantas_falhas = fim.falhas.len() }
        fim.negado |= fim.falhas.iter().any(|f| f.negado); fim.sem_lixeira |= fim.falhas.iter().any(|f| f.motivo == casca::SEM_LIXEIRA);
        fim.falhas.truncate(40);
        if !fim.negado && !fim.sem_lixeira { PEDIDOS.lock().unwrap().get_or_insert_default().remove(&id); }
        todas("obras", andamento());
        na_ilha();
        if durou > DEMORA && !fim.cancelada && quer_ilha() && !a_vista() { mandar("ilha", "obra-ilha-fim", Acabou { acao, feitos: c.feitos.load(Relaxed) as usize, falhas: fim.quantas_falhas }) }
        mandar(&janela, "obra-fim", fim);
    });
    id
}
fn medir(id: u32, p: &Plano) { medir_com(id, p.quantos() as u64, p.total) }
fn medir_com(id: u32, quantos: u64, total: u64) { if let Some(t) = TAREFAS.lock().unwrap().iter_mut().find(|t| t.id == id) { t.quantos = quantos; t.total = total } }
/// Já existe algum com o mesmo nome: a pessoa decide uma vez, para todos. Sem resposta, nada é feito.
fn perguntar(id: u32, acao: &'static str, p: &Plano) -> Option<Escolha> {
    let (manda, recebe) = mpsc::channel();
    let janela = { let mut t = TAREFAS.lock().unwrap(); let t = t.iter_mut().find(|t| t.id == id)?; t.espera = Some(manda); t.janela.clone() };
    let (de, para) = p.exemplo()?;
    let lado = |p: &Path| obra::olhar(p).map(|i| Lado { tam: i.tam as f64, data: (i.data as f64 / 1e4) - 11_644_473_600_000.0 }).unwrap_or(Lado { tam: 0.0, data: -1.0 });
    mandar(&janela, "obra-pergunta", Pergunta { id, acao, quantos: p.repetidos.len(), nome: para.file_name().unwrap_or_default().to_string_lossy().into_owned(), pasta: para.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), novo: lado(de), antigo: lado(para) });
    let e = recebe.recv().ok().flatten();
    if e.is_none() { if let Some(t) = TAREFAS.lock().unwrap().iter().find(|t| t.id == id) { t.c.cancelada.store(true, Relaxed) } }
    if let Some(t) = TAREFAS.lock().unwrap().iter_mut().find(|t| t.id == id) { t.espera = None; t.comeco = Instant::now() }
    e
}
/// A janela fechou com uma pergunta na tela: ninguém vai responder. O que já está andando continua.
pub fn fechou(janela: &str) { for t in TAREFAS.lock().unwrap().iter_mut().filter(|t| t.janela == janela) { if let Some(e) = t.espera.take() { let _ = e.send(None); } } }
pub fn andando() -> bool { !TAREFAS.lock().unwrap().is_empty() }
/// O Vitral vai sair: para tudo e espera o Windows largar o arquivo da vez, para não ficar pedaço no disco.
pub fn parar() {
    for t in TAREFAS.lock().unwrap().iter_mut() { t.c.cancelada.store(true, Relaxed); if let Some(e) = t.espera.take() { let _ = e.send(None); } }
    let t = Instant::now();
    while !TAREFAS.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(4) { thread::sleep(Duration::from_millis(40)) }
}

/// Pastas de que o Windows depende, e tudo que as contém. Copiar pode; tirar do lugar, não.
fn protegida(p: &Path) -> bool {
    let limpa = |s: &str| s.trim_end_matches('\\').to_lowercase();
    let p = limpa(&p.to_string_lossy());
    if p.len() <= 2 { return true }
    ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "USERPROFILE", "APPDATA", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var(v).ok()).any(|v| { let v = limpa(&v); v == p || v.starts_with(&(p.clone() + "\\")) })
}
fn separar(v: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<Falha>) { let (ruins, bons): (Vec<_>, Vec<_>) = v.into_iter().partition(|p| protegida(p)); (bons, ruins.iter().map(|p| Falha::nova(p, "O Windows precisa dessa pasta onde ela está.")).collect()) }

fn transferir(id: u32, c: &Controle, mover: bool, fontes: Vec<PathBuf>, destino: &Path) -> Fim {
    let (fontes, presas) = if mover { separar(fontes) } else { (fontes, vec![]) };
    let p = obra::planejar(&fontes, destino, mover);
    let fim = |falhas: Vec<Falha>| Fim { falhas, destino: destino.to_string_lossy().into_owned(), ..Default::default() };
    if p.vazio() { return fim([presas, p.falhas].concat()) }
    if let Some(f) = obra::falta_espaco(&p, destino) { return fim(vec![Falha::nova(destino, &format!("Faltam {:.1} GB livres nesse disco. Nada foi feito.", (f as f64 / (1u64 << 30) as f64).max(0.1)))]) }
    medir(id, &p);
    let e = if p.repetidos.is_empty() { Escolha::Ambos } else { match perguntar(id, if mover { "mover" } else { "copiar" }, &p) { Some(e) => e, None => return fim(vec![]) } };
    let mut r = obra::fazer(p, e, c);
    r.falhas.extend(presas);
    // Na tela interessa o que apareceu na própria pasta de destino.
    let novos = r.criados.iter().chain(r.movidos.iter().map(|(_, p)| p)).filter(|p| p.parent() == Some(destino)).take(5000).map(|p| p.to_string_lossy().into_owned()).collect();
    let desfaz = anotar(if mover { Feito::Moveu(r.movidos) } else { Feito::Criou(r.criados) });
    Fim { feitos: c.feitos.load(Relaxed) as usize, pulados: r.pulados, novos, desfaz, ..fim(r.falhas) }
}
fn atalhos(v: &[PathBuf], destino: &Path) -> Fim {
    let (mut criados, mut falhas) = (vec![], vec![]);
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    for p in v {
        let onde = obra::nome_livre_ou(&destino.join(format!("{} - Atalho.lnk", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().replace([':', '\\'], "")))));
        let r = (|| unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(&HSTRING::from(p.as_os_str()))?; if let Some(d) = p.parent() { l.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))? } l.cast::<IPersistFile>()?.Save(&HSTRING::from(onde.as_os_str()), true) })();
        match r { Ok(()) => criados.push(onde), Err(e) => falhas.push(Falha::do_windows(p, &e)) }
    }
    let novos = criados.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    Fim { feitos: criados.len(), falhas, novos, destino: destino.to_string_lossy().into_owned(), desfaz: anotar(Feito::Criou(criados)), ..Default::default() }
}

/// O que vem numa pasta só, ou é um arquivo, cai direto no destino. Vários soltos ganham uma pasta com o nome do compactado.
fn extrair(id: u32, c: &Controle, arquivo: &Path, quais: &[String], destino: &Path) -> Fim {
    let fim = |falhas: Vec<Falha>| Fim { falhas, destino: destino.to_string_lossy().into_owned(), ..Default::default() };
    let fora = match caixa::tirar(arquivo, quais, destino, c, |n, t| medir_com(id, n, t)) {
        Ok(f) => f, Err(_) if c.cancelada.load(Relaxed) => return fim(vec![]),
        Err(e) => return fim(vec![Falha::nova(arquivo, if e == caixa::SENHA || e == caixa::SENHA_ERRADA { "A senha não serviu." } else { &e })]),
    };
    let v: Vec<PathBuf> = match obra::dentro(&fora.pasta) { Ok(v) => v.into_iter().map(|x| x.0).collect(), Err(e) => return fim(vec![Falha::do_windows(destino, &e)]) };
    let (criados, mut falhas) = if quais.is_empty() && v.len() > 1 {
        let nome = arquivo.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let p = destino.join(nome.strip_suffix(".part1").or(nome.strip_suffix(".part01")).unwrap_or(&nome));
        let p = if obra::atributos(&p).is_some() { obra::nome_livre(&p, false, true) } else { p };
        match unsafe { SetFileAttributesW(&obra::l(&fora.pasta), FILE_ATTRIBUTE_NORMAL).and_then(|_| MoveFileExW(&obra::l(&fora.pasta), &obra::l(&p), MOVE_FILE_FLAGS(0))) } { Ok(()) => (vec![p], vec![]), Err(e) => return fim(vec![Falha::do_windows(&p, &e)]) }
    } else {
        let p = obra::planejar(&v, destino, true);
        let e = if p.repetidos.is_empty() { Escolha::Ambos } else { match perguntar(id, "extrair", &p) { Some(e) => e, None => return fim(vec![]) } };
        // O que ficou no lugar de outro não entra no desfazer: ele levaria embora o único que sobrou.
        let trocados: Vec<String> = if e == Escolha::Substituir { p.repetidos.clone() } else { vec![] };
        // Aqui é só pôr no lugar: a conta de quanto já foi é a da extração.
        let r = obra::fazer(p, e, &Controle::default());
        (r.movidos.into_iter().map(|(_, p)| p).filter(|p| !trocados.contains(&p.to_string_lossy().into_owned())).collect(), r.falhas)
    };
    falhas.extend(fora.falhas.iter().cloned());
    let novos = criados.iter().filter(|p| p.parent() == Some(destino)).map(|p| p.to_string_lossy().into_owned()).collect();
    Fim { feitos: c.feitos.load(Relaxed) as usize, novos, desfaz: anotar(Feito::Criou(criados)), ..fim(falhas) }
}

// ---------- pedidos da tela ----------
/// O que foi negado fica guardado, para a pessoa poder repetir como administrador.
#[derive(Clone)]
enum Guardado { Copiar(Vec<String>, String), Mover(Vec<String>, String), Lixeira(Vec<String>), Apagar(Vec<String>) }
static PEDIDOS: Mutex<Option<HashMap<u32, Guardado>>> = Mutex::new(None);
fn guardar(id: u32, g: Guardado) { PEDIDOS.lock().unwrap().get_or_insert_default().insert(id, g); }
fn em_caminhos(v: &[String]) -> Vec<PathBuf> { v.iter().map(PathBuf::from).collect() }
fn dona(j: &WebviewWindow) -> isize { j.hwnd().map(|h| h.0 as isize).unwrap_or(0) }

pub fn pedir(janela: &str, acao: &str, fontes: Vec<String>, destino: String) -> Resposta<u32> {
    if fontes.is_empty() { return Err("Nada para fazer.".into()) }
    if destino == virtuais::LIXEIRA { return mandar_embora(janela, fontes, false) }
    if caixa::separar(&destino).is_some() { return Err("Não dá para pôr coisas dentro de um compactado. Extraia, mude e compacte de novo.".into()) }
    // De dentro de um compactado nada se move: sai uma cópia.
    let (de_caixa, fontes) = (fontes.iter().any(|f| caixa::separar(f).is_some_and(|(_, d)| !d.is_empty())), caixa::trazer(fontes, false)?);
    let acao = if de_caixa && acao == "mover" { "copiar" } else { acao };
    if !obra::atributos(Path::new(&destino)).is_some_and(|a| a & FILE_ATTRIBUTE_DIRECTORY.0 != 0) { return Err("Essa pasta não existe mais.".into()) }
    let v = em_caminhos(&fontes);
    let mover = match acao { "mover" => true, "copiar" => false, "atalho" => return Ok(comecar(janela, "atalho", move |_, _| atalhos(&v, Path::new(&destino)))), _ => return Err(format!("ação desconhecida: {acao}")) };
    let g = if mover { Guardado::Mover(fontes, destino.clone()) } else { Guardado::Copiar(fontes, destino.clone()) };
    Ok(comecar(janela, if mover { "mover" } else { "copiar" }, move |id, c| { guardar(id, g); transferir(id, c, mover, v, Path::new(&destino)) }))
}
#[tauri::command(async)]
pub fn acervo_mexer(janela: WebviewWindow, acao: String, fontes: Vec<String>, destino: String) -> Resposta<u32> { pedir(janela.label(), &acao, fontes, destino) }
#[tauri::command(async)]
pub fn acervo_soltar(janela: WebviewWindow, acao: String, destino: String) -> Resposta<u32> { pedir(janela.label(), &acao, arrasto::fontes(janela.label()), destino) }
#[tauri::command(async)]
pub fn acervo_copiar(janela: WebviewWindow, caminhos: Vec<String>, recortar: bool) -> Resposta<()> { let recortar = recortar && !caminhos.iter().any(|c| caixa::separar(c).is_some_and(|(_, d)| !d.is_empty())); let caminhos = caixa::trazer(caminhos, false)?; prancheta::por(dona(&janela), &caminhos, recortar).map_err(|e| e.message())?; todas("prancheta", if recortar { caminhos } else { vec![] }); Ok(()) }
#[tauri::command(async)]
pub fn acervo_colar(janela: WebviewWindow, destino: String, atalho: bool) -> Resposta<u32> {
    let (v, mover) = prancheta::ler(dona(&janela)).ok_or("Não tem arquivo copiado.")?;
    let id = pedir(janela.label(), if atalho { "atalho" } else if mover { "mover" } else { "copiar" }, v, destino)?;
    if mover && !atalho { prancheta::limpar(dona(&janela)); todas("prancheta", Vec::<String>::new()) }
    Ok(id)
}
#[tauri::command(async)]
pub fn acervo_apagar(janela: WebviewWindow, itens: Vec<String>, de_vez: bool) -> Resposta<u32> { mandar_embora(janela.label(), itens, de_vez) }
fn mandar_embora(janela: &str, itens: Vec<String>, de_vez: bool) -> Resposta<u32> {
    if itens.is_empty() { return Err("Nada para apagar.".into()) }
    if itens.iter().any(|c| caixa::separar(c).is_some_and(|(_, d)| !d.is_empty())) { return Err(SO_LER.into()) }
    let v = em_caminhos(&itens);
    Ok(comecar(janela, if de_vez { "apagar" } else { "lixeira" }, move |id, c| {
        let (v, presas) = separar(v);
        guardar(id, if de_vez { Guardado::Apagar(itens) } else { Guardado::Lixeira(itens) });
        if v.is_empty() { return Fim { falhas: presas, ..Default::default() } }
        if de_vez { let f = obra::apagar(&v, c); return Fim { feitos: c.feitos.load(Relaxed) as usize, falhas: [f, presas].concat(), ..Default::default() } }
        let (foram, f) = casca::lixeira(v);
        Fim { feitos: foram.len(), falhas: [f, presas].concat(), desfaz: anotar(Feito::Lixeira(foram)), ..Default::default() }
    }))
}
/// "voltar" e "apagar" valem para os marcados; "esvaziar", para tudo.
#[tauri::command(async)]
pub fn acervo_lixeira(janela: WebviewWindow, acao: String, itens: Vec<String>) -> Resposta<u32> {
    let acao: &'static str = match acao.as_str() { "voltar" => "voltar", "apagar" => "apagar", "esvaziar" => "esvaziar", _ => return Err(format!("ação desconhecida: {acao}")) };
    Ok(comecar(janela.label(), acao, move |_, c| {
        let r = match acao { "voltar" => virtuais::voltar(&itens).map(|(v, f)| (v.len(), f)), "apagar" => virtuais::apagar(&itens, c).map(|f| (itens.len() - f.len().min(itens.len()), f)), _ => virtuais::esvaziar().map(|_| (0, vec![])) };
        match r { Ok((feitos, falhas)) => Fim { feitos, falhas, ..Default::default() }, Err(e) => Fim { falhas: vec![Falha::nova(Path::new("Lixeira"), &e)], ..Default::default() } }
    }))
}
#[tauri::command(async)]
pub fn acervo_desfazer(janela: WebviewWindow, refazer: bool) -> Resposta<u32> {
    let f = if refazer { &DESFEITOS } else { &FEITOS }.lock().unwrap().pop().ok_or(if refazer { "Nada para refazer." } else { "Nada para desfazer." })?;
    Ok(comecar(janela.label(), if refazer { "refazer" } else { "desfazer" }, move |id, c| {
        let (volta, falhas) = inverter(f, id, c);
        if !volta.vazio() { if refazer { &FEITOS } else { &DESFEITOS }.lock().unwrap().push(volta) }
        Fim { falhas, feitos: 1, ..Default::default() }
    }))
}
#[tauri::command]
pub fn acervo_obra(id: u32, acao: String) { if let Some(t) = TAREFAS.lock().unwrap().iter_mut().find(|t| t.id == id) { match acao.as_str() { "parar" => t.c.parada.store(true, Relaxed), "seguir" => t.c.parada.store(false, Relaxed), _ => { t.c.cancelada.store(true, Relaxed); if let Some(e) = t.espera.take() { let _ = e.send(None); } } } } }
#[tauri::command]
pub fn acervo_responder(id: u32, escolha: Option<Escolha>) { if let Some(e) = TAREFAS.lock().unwrap().iter_mut().find(|t| t.id == id).and_then(|t| t.espera.take()) { let _ = e.send(escolha); } }
/// Repete o que foi negado, agora pelo Windows, que sabe pedir a permissão.
#[tauri::command(async)]
pub fn acervo_insistir(janela: WebviewWindow, id: u32) -> Resposta<()> {
    let g = PEDIDOS.lock().unwrap().get_or_insert_default().remove(&id).ok_or("Esse pedido já passou.")?;
    let ainda = |v: Vec<String>| v.into_iter().filter(|c| obra::atributos(Path::new(c)).is_some() && !protegida(Path::new(c))).collect::<Vec<_>>();
    casca::pelo_windows(dona(&janela), match g { Guardado::Copiar(v, d) => Pedido::Copiar(v, d), Guardado::Mover(v, d) => Pedido::Mover(ainda(v), d), Guardado::Lixeira(v) => Pedido::Lixeira(ainda(v)), Guardado::Apagar(v) => Pedido::Apagar(ainda(v)) })
}

const SO_LER: &str = "Dentro de um compactado não dá para mexer. Extraia antes.";
/// Sem `quais`, sai tudo. `arquivo` pode ser um caminho lá de dentro. Sem `destino`, vai para o lado do compactado.
#[tauri::command(async)]
pub fn acervo_extrair(janela: WebviewWindow, arquivo: String, quais: Vec<String>, destino: String) -> Resposta<u32> {
    let (a, _) = caixa::separar(&arquivo).ok_or("Isso não é um compactado.")?;
    caixa::conferir(&a)?;
    let destino = if destino.is_empty() { a.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() } else { destino };
    let quais: Vec<String> = quais.iter().filter_map(|q| caixa::separar(q)).map(|(_, d)| d).filter(|d| !d.is_empty()).collect();
    Ok(comecar(janela.label(), "extrair", move |id, c| extrair(id, c, &a, &quais, Path::new(&destino))))
}
#[tauri::command(async)]
pub fn acervo_compactar(janela: WebviewWindow, itens: Vec<String>, sete: bool) -> Resposta<u32> {
    if itens.iter().any(|c| caixa::separar(c).is_some_and(|(_, d)| !d.is_empty())) { return Err("Isso já está dentro de um compactado.".into()) }
    let v = em_caminhos(&itens);
    Ok(comecar(janela.label(), "compactar", move |id, c| match caixa::criar(&v, sete, c, |n, t| medir_com(id, n, t)) {
        Ok((p, falhas)) => Fim { feitos: c.feitos.load(Relaxed) as usize, falhas, destino: p.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), novos: vec![p.to_string_lossy().into_owned()], desfaz: anotar(Feito::Criou(vec![p])), ..Default::default() },
        Err(_) if c.cancelada.load(Relaxed) => Fim::default(), Err(e) => Fim { falhas: vec![Falha::nova(&v[0], &e)], ..Default::default() },
    }))
}

// ---------- nomes ----------
pub fn nome_serve(n: &str) -> Resposta<()> {
    if n.trim().is_empty() { return Err("O nome não pode ficar vazio.".into()) }
    if n.chars().any(|c| "\\/:*?\"<>|".contains(c) || (c as u32) < 32) { return Err("O nome não pode ter \\ / : * ? \" < > |".into()) }
    if n.ends_with(['.', ' ']) { return Err("O nome não pode terminar com ponto nem espaço.".into()) }
    let base = n.split('.').next().unwrap_or("").trim_end().to_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit() { return Err("O Windows reserva esse nome.".into()) }
    if n.encode_utf16().count() > 255 { return Err("O nome é comprido demais.".into()) }
    Ok(())
}
/// Um item recebe o nome exato. Vários viram "nome (1)", "nome (2)", cada um com o seu final.
#[tauri::command(async)]
pub fn acervo_renomear(janela: WebviewWindow, itens: Vec<String>, nome: String) -> Resposta<Vec<String>> { renomear(dona(&janela), itens, nome) }
fn renomear(dona: isize, itens: Vec<String>, nome: String) -> Resposta<Vec<String>> {
    nome_serve(&nome)?;
    if itens.iter().any(|c| caixa::separar(c).is_some_and(|(_, d)| !d.is_empty())) { return Err(SO_LER.into()) }
    let (mut feitos, mut novos) = (vec![], vec![]);
    let varios = itens.len() > 1;
    let mut n = 0;
    for c in &itens {
        let de = PathBuf::from(c);
        if protegida(&de) { return Err("O Windows precisa dessa pasta com o nome que ela tem.".into()) }
        let mut para = de.with_file_name(&nome);
        if varios {
            let final_ = if de.is_dir() { String::new() } else { de.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default() };
            let base = nome.strip_suffix(&final_).unwrap_or(&nome).to_string();
            loop { n += 1; para = de.with_file_name(format!("{base} ({n}){final_}")); if para == de || obra::atributos(&para).is_none() { break } }
        }
        if para != de {
            if let Err(e) = unsafe { MoveFileExW(&obra::l(&de), &obra::l(&para), MOVE_FILE_FLAGS(0)) } {
                let f = Falha::do_windows(&de, &e);
                // Pasta protegida: o Windows pede a permissão e renomeia.
                if f.negado && !varios { casca::pelo_windows(dona, Pedido::Renomear(c.clone(), nome.clone()))? } else { anotar(Feito::Moveu(feitos)); return Err(f.motivo) }
            }
            feitos.push((de, para.clone()));
        }
        novos.push(para.to_string_lossy().into_owned());
    }
    anotar(Feito::Moveu(feitos));
    Ok(novos)
}
/// Pasta ou arquivo de texto novo, com um nome que ainda não existe. A tela já entra em renomear.
#[tauri::command(async)]
pub fn acervo_novo(janela: WebviewWindow, pasta: String, tipo: String) -> Resposta<String> {
    let e_pasta = tipo == "pasta";
    let p = obra::nome_livre_ou(&Path::new(&pasta).join(if e_pasta { "Nova pasta" } else { "Novo documento de texto.txt" }));
    let r = if e_pasta { unsafe { CreateDirectoryW(&obra::l(&p), None) } } else { std::fs::OpenOptions::new().write(true).create_new(true).open(obra::l(&p).to_os_string()).map(|_| ()).map_err(Error::from) };
    if let Err(e) = r { let f = Falha::do_windows(&p, &e); if !(f.negado && e_pasta) { return Err(f.motivo) } casca::pelo_windows(dona(&janela), Pedido::Pasta(pasta, p.file_name().unwrap().to_string_lossy().into_owned()))? }
    let c = p.to_string_lossy().into_owned();
    anotar(Feito::Criou(vec![p]));
    Ok(c)
}

// ---------- arrasto, menu e discos ----------
#[tauri::command(async)]
pub fn acervo_arrastar(janela: WebviewWindow, caminhos: Vec<String>) -> Resposta<()> { let de_caixa = caminhos.iter().any(|c| caixa::separar(c).is_some_and(|(_, d)| !d.is_empty())); arrasto::levar(&janela, caixa::trazer(caminhos, false)?, de_caixa) }
#[tauri::command]
pub fn acervo_alvo(janela: WebviewWindow, alvo: Option<String>) { arrasto::alvo(janela.label(), alvo) }
#[tauri::command]
pub fn acervo_menu(app: AppHandle, janela: WebviewWindow, alvos: Vec<String>, fundo: bool, mais: bool) {
    let nome = janela.label().to_string();
    let p = app.cursor_position().unwrap_or_default();
    if !alvos.is_empty() { casca::menu(alvos, fundo, p.x as i32, p.y as i32, mais, move |v| mandar(&nome, "menu-pediu", v)) }
}
#[tauri::command]
pub fn acervo_disco(janela: WebviewWindow, acao: String, disco: String) -> Resposta<()> { if acao == "formatar" { casca::formatar(dona(&janela), &disco) } else { thread::spawn(move || { let r = casca::ejetar(&disco); mandar(janela.label(), "disco", r.err()) }); Ok(()) } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_que_o_windows_precisa_nao_sai_do_lugar() {
        for p in ["C:\\", "C:", "c:\\windows", "C:\\Windows\\", "C:\\Users", "C:\\Program Files", &std::env::var("USERPROFILE").unwrap(), &std::env::var("LOCALAPPDATA").unwrap()] { assert!(protegida(Path::new(p)), "{p}") }
        for p in ["C:\\Windows.old", "C:\\Jogos", "F:\\PROGRAMAS", &(std::env::var("USERPROFILE").unwrap() + "\\Downloads\\x"), &(std::env::var("LOCALAPPDATA").unwrap() + "\\Temp\\x")] { assert!(!protegida(Path::new(p)), "{p}") }
    }
    #[test] fn nomes() { for n in ["a.txt", ".env", "ação 1", "com10", "console.log"] { assert!(nome_serve(n).is_ok(), "{n}") } for n in ["", "  ", "a/b", "a:b", "fim.", "fim ", "nul", "NUL.txt", "com1", "lpt9.x", "a\tb"] { assert!(nome_serve(n).is_err(), "{n}") } assert!(nome_serve(&"x".repeat(256)).is_err()) }
    #[test] fn lixeira_e_voltas() {
        let p = std::env::temp_dir().join(format!("vitral-mexer-{}", std::process::id())); let _ = std::fs::remove_dir_all(&p); std::fs::create_dir_all(p.join("pasta\\dentro")).unwrap(); let le = |n: &str| std::fs::read_to_string(p.join(n)).unwrap_or_else(|_| "<nada>".into());
        std::fs::write(p.join("a.txt"), "a").unwrap(); std::fs::write(p.join("pasta\\dentro\\b.txt"), "b").unwrap(); let c = Controle::default();
        let (foram, f) = casca::lixeira(vec![p.join("a.txt"), p.join("pasta")]); assert!(f.is_empty(), "{f:?}"); assert_eq!(foram.len(), 2, "{foram:?}"); assert!(!p.join("a.txt").exists() && !p.join("pasta").exists()); assert!(foram.iter().all(|(_, la)| la.exists()));
        // Volta, vai de novo e volta outra vez: desfazer, refazer, desfazer.
        let (x, f) = inverter(Feito::Lixeira(foram), 0, &c); assert!(f.is_empty(), "{f:?}"); assert_eq!((le("a.txt").as_str(), le("pasta\\dentro\\b.txt").as_str()), ("a", "b")); let (x, _) = inverter(x, 0, &c); assert!(!p.join("a.txt").exists()); let (x, _) = inverter(x, 0, &c); assert_eq!(le("pasta\\dentro\\b.txt"), "b"); assert!(!x.vazio());
        // Alguém ocupou o lugar: não é trocado.
        let (foram, _) = casca::lixeira(vec![p.join("a.txt")]); std::fs::write(p.join("a.txt"), "outro").unwrap(); let (_, f) = inverter(Feito::Lixeira(vec![(foram[0].0.clone(), foram[0].1.clone())]), 0, &c); assert_eq!((f.len(), le("a.txt").as_str()), (1, "outro")); std::fs::remove_file(p.join("a.txt")).unwrap(); assert!(casca::restaurar(&foram).1.is_empty());
        // Renomear um, vários e desfazer.
        let s = |n: &str| p.join(n).to_string_lossy().into_owned(); renomear(0, vec![s("a.txt")], "A.txt".into()).unwrap(); assert!(std::fs::read_dir(&p).unwrap().any(|e| e.unwrap().file_name() == "A.txt")); std::fs::write(p.join("c.md"), "c").unwrap(); assert!(renomear(0, vec![s("A.txt")], "c.md".into()).is_err()); assert_eq!((le("A.txt").as_str(), le("c.md").as_str()), ("a", "c"));
        let v = renomear(0, vec![s("A.txt"), s("c.md"), s("pasta")], "férias".into()).unwrap(); assert_eq!(v.iter().map(|c| Path::new(c).file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(), ["férias (1).txt", "férias (2).md", "férias (3)"]); let f = FEITOS.lock().unwrap().pop().unwrap(); inverter(f, 0, &c); assert_eq!((le("A.txt").as_str(), le("c.md").as_str(), le("pasta\\dentro\\b.txt").as_str()), ("a", "c", "b"));
        let f = atalhos(&[p.join("A.txt")], &p); assert!(f.falhas.is_empty()); assert!(p.join("A.txt - Atalho.lnk").exists()); std::fs::remove_dir_all(&p).unwrap();
    }
}
