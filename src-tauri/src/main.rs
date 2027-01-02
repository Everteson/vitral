#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acervo;
mod agendas;
mod alternador;
mod apps;
mod area;
mod atalhos;
mod atualizar;
mod avisos;
mod bandeja;
mod barra;
mod beirada;
mod brilho;
mod camaleao;
mod captura;
mod config;
mod copiados;
mod descanso;
mod dock;
mod local;
mod encaixe;
mod indice;
mod iniciar;
mod lente;
mod listas;
mod mixer;
mod mural;
mod moldura;
mod musica;
mod notas;
mod onda;
mod palco;
mod partida;
mod pedido;
mod plano;
mod pulso;
mod queda;
mod rapido;
mod retrato;
mod rolo;
mod liquido;
mod sistema;
mod tarefas;
mod temas;
mod topo;
mod vidro;
mod vigia;
mod volume;
mod widgets;

use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use tauri::{image::Image, include_image, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use beirada::Lado;
use moldura::Modo;
use vidro::{unir, Cartao, Vidro};
use windows::{core::w, Win32::{Foundation::*, System::{Registry::*, Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE}}, UI::WindowsAndMessaging::GetForegroundWindow}};

/// Um só renderizador para todas as janelas: medido, 3 painéis caem de 127 MB para 93 MB.
const NAVEGADOR: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --process-per-site";
const ILHA: (f64, f64) = (560.0, 170.0);
/// O menor tamanho das configurações.
const CONFIG: (f64, f64) = (680.0, 460.0);

/// Painéis que fecham ao clicar fora. O dashboard abre no meio da tela, as notas à esquerda e os outros à direita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Painel { Agenda, Rapido, Dash, Avisos, Notas, Mixer, Energia }
impl Painel {
    /// Nome da janela, título, largura e altura máxima. A agenda usa a tela toda, para as notificações empilharem até o topo.
    fn dados(self) -> (&'static str, &'static str, f64, f64) {
        match self { Painel::Agenda => ("agenda", "Agenda do Vitral", 340.0, f64::MAX), Painel::Rapido => ("rapido", "Painel rápido do Vitral", 340.0, 640.0), Painel::Dash => ("dash", "Dashboard do Vitral", 920.0, 520.0), Painel::Avisos => ("avisos", "Notificações do Vitral", 340.0, f64::MAX), Painel::Notas => ("notas", "Notas do Vitral", 340.0, f64::MAX), Painel::Mixer => ("mixer", "Volume dos apps do Vitral", 340.0, 720.0), Painel::Energia => ("painel-energia", "Energia do Vitral", 340.0, 640.0) }
    }
}

type Resposta<T> = Result<T, String>;
fn texto(e: impl std::fmt::Display) -> String { e.to_string() }

#[tauri::command]
fn vidro(janela: WebviewWindow, cartoes: Vec<Cartao>, forca: f32, ms: u32, com_vidro: bool) -> Resposta<()> {
    let app = janela.app_handle().clone();
    app.clone().run_on_main_thread(move || {
        if acervo::e_nossa(janela.label()) || matches!(janela.label(), captura::EDITOR | pulso::NOME) { if let Err(e) = acervo::vidro(&janela, &cartoes, forca, com_vidro) { eprintln!("vidro: {e}") } return }
        let (Ok(h), Ok(escala)) = (janela.hwnd(), janela.scale_factor()) else { return };
        let (h, escala, nome) = (h.0 as isize, escala as f32, janela.label().to_string());
        let v = app.state::<Vidro>();
        if !v.tem(&nome) {
            moldura::tirar(HWND(h as _), match Lado::de(&nome) { Some(Lado::Topo) => Modo::NoTopo, Some(_) => Modo::SemFoco, None if widgets::qual(&nome).is_some() || nome == alternador::NOME || nome == encaixe::PARTES || nome == captura::gravar::NOME || nome == encaixe::ESCOLHA && encaixe::pelo_mouse() => Modo::SemFoco, None if nome == "config" => Modo::Estica, None => Modo::Comum });
            if let Err(e) = v.anexar(&nome, h as _, captura::e_nossa(&nome) || nome == encaixe::PARTES) { return eprintln!("vidro: {e}") }
        }
        let pecas: &[Cartao] = if com_vidro { &cartoes } else { &[] };
        let geracao = match v.mover(&nome, escala, pecas, forca, ms) { Ok(g) => g, Err(e) => return eprintln!("vidro: {e}") };
        v.acertar_lentes(false, false);
        // Na beirada da tela, o que está entre um grupo e outro continua clicável. Nos painéis, o vão é do painel.
        // O rolo escurece a tela toda e recebe o clique em qualquer lugar dela.
        let areas = if nome == descanso::NOME || nome == alternador::NOME && alternador::no_rolo() { vec![vidro::Cartao { x: 0.0, y: 0.0, w: 20_000.0, h: 20_000.0, r: 0.0 }] } else if nome == "ilha" || Lado::de(&nome).is_some() || widgets::qual(&nome).is_some() { cartoes } else { cartoes.into_iter().reduce(unir).into_iter().collect() };
        if areas.is_empty() { return }
        v.recortar(&nome, h as _, escala, &areas, geracao, ms == 0);
        if ms == 0 { return }
        let app2 = app.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(ms as u64 + 40));
            let app3 = app2.clone();
            let _ = app2.run_on_main_thread(move || app3.state::<Vidro>().recortar(&nome, h as _, escala, &areas, geracao, true));
        });
    }).map_err(texto)
}

/// Liga a borda curva, se este Windows aceita, e guarda a escolha. As janelas abertas refazem o vidro com o aviso.
#[tauri::command(async)]
fn lente_mudar(app: AppHandle, sim: bool) -> Resposta<()> {
    if sim && !lente::serve() { return Err("este Windows não aceita a borda curva.".into()) }
    let curvar = |sim: bool| -> Resposta<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        let app2 = app.clone();
        app.run_on_main_thread(move || { let _ = tx.send(app2.state::<Vidro>().curvar(sim)); }).map_err(texto)?;
        rx.recv().map_err(texto)?.map_err(texto)?;
        app.emit("vidro", ()).map_err(texto)
    };
    let antes = if sim { lente::ritmo(Duration::from_millis(600)) } else { 0.0 };
    curvar(sim)?;
    if sim {
        // As telas refazem o vidro, e só então vale medir. Se este PC não aguenta, volta como estava.
        thread::sleep(Duration::from_millis(700));
        if lente::pesou(antes, lente::ritmo(Duration::from_millis(1200))) { curvar(false)?; return Err("ela deixou a tela lenta neste PC, então ficou desligada.".into()) }
    }
    let nova = app.state::<config::Guardada>().mudar(serde_json::json!({ "lente": sim })).map_err(texto)?;
    app.emit("config", nova).map_err(texto)
}

#[tauri::command]
fn agora(estado: State<musica::Agora>) -> (musica::Musica, Option<String>) { estado.0.lock().unwrap().clone() }

#[tauri::command(async)]
fn tocar(acao: String, posicao: Option<i64>) -> Resposta<bool> { musica::comandar(&acao, posicao).map_err(texto) }

#[tauri::command]
fn onda_ligar(janela: WebviewWindow, ligada: bool) { onda::ligar(janela.label(), ligada) }

#[tauri::command]
fn config_ler(cfg: State<config::Guardada>) -> config::Config { cfg.ler() }

/// Salva só o que mudou e avisa todas as janelas.
#[tauri::command]
fn config_mudar(app: AppHandle, cfg: State<config::Guardada>, parte: serde_json::Value) -> Resposta<()> {
    let nova = cfg.mudar(parte).map_err(texto)?;
    let app2 = app.clone();
    thread::spawn(move || { avisos::acertar_baloes(&app2, false); beirada::acertar(&app2); iniciar::acertar(&app2); copiados::acertar(&app2); captura::acertar(&app2); encaixe::acertar(&app2); mixer::acertar(&app2); alternador::acertar(&app2); tarefas::acertar(&app2); palco::acertar(&app2); palco::medir::acertar(&app2); descanso::acertar(&app2); area::acertar(&app2); widgets::acertar(&app2); agendas::acertar(&app2) });
    app.emit("config", nova).map_err(texto)
}

#[tauri::command(async)]
fn local_windows() -> Resposta<local::Local> { local::do_windows() }

#[tauri::command(async)]
fn local_nome(lat: f64, lon: f64) -> Resposta<Option<String>> { local::nome(lat, lon) }

/// A tela chama quando já está desenhada, para a janela não piscar em branco.
#[tauri::command]
fn mostrar(janela: WebviewWindow) -> Resposta<()> {
    if let Some(l) = Lado::de(janela.label()) { return beirada::mostrar(l, &janela).map_err(texto) }
    if captura::e_nossa(janela.label()) { return captura::mostrar(&janela) }
    if janela.label() == captura::gravar::NOME { return captura::gravar::mostrar(&janela) }
    if let Some(i) = widgets::qual(janela.label()) { return widgets::mostrar(i, &janela).map_err(texto) }
    // Fechou antes de aparecer: não volta.
    if janela.label() == iniciar::NOME && !iniciar::aberto() || janela.label() == copiados::NOME && !copiados::aberto() || janela.label() == area::NOME && !area::aberto() { return Ok(()) }
    if janela.label() == encaixe::ESCOLHA && encaixe::pelo_mouse() { return encaixe::mostrar_escolha(janela.hwnd().map_err(texto)?) }
    janela.show().and_then(|_| janela.set_focus()).map_err(texto)
}

#[tauri::command]
fn fechar(janela: WebviewWindow) -> Resposta<()> {
    if janela.label() == iniciar::NOME { iniciar::esconder(janela.app_handle(), true); return Ok(()) }
    if janela.label() == copiados::NOME { copiados::esconder(janela.app_handle(), true); return Ok(()) }
    if janela.label() == area::NOME { area::esconder(janela.app_handle()); return Ok(()) }
    janela.close().map_err(texto)
}

/// Fixados e recentes. O resto da lista vem por `iniciar_apps`.
#[tauri::command(async)]
fn iniciar_ler(app: AppHandle) -> (Vec<apps::App>, Vec<iniciar::Recente>) { (iniciar::fixados(&app), if app.state::<config::Guardada>().ler().iniciar.recentes { iniciar::recentes(6) } else { vec![] }) }

#[tauri::command(async)]
fn iniciar_apps(refazer: bool) -> Vec<apps::App> { apps::para_iniciar(refazer) }

#[tauri::command(async)]
fn iniciar_arquivos(texto: String) -> Resposta<Vec<iniciar::Recente>> { iniciar::arquivos(&texto).map_err(crate::texto) }

#[tauri::command(async)]
fn iniciar_agir(app: AppHandle, acao: String, alvo: String) -> Resposta<()> {
    iniciar::agir(&acao, &alvo)?;
    iniciar::esconder(&app, false);
    Ok(())
}

#[tauri::command(async)]
fn iniciar_pronto(app: AppHandle) { iniciar::pronta(&app) }

#[tauri::command(async)]
fn partida_ler() -> bool { partida::ligada() }

#[tauri::command(async)]
fn partida_mudar(cfg: State<config::Guardada>, ligar: bool) -> Resposta<()> { partida::mudar(ligar)?; partida::acertar(cfg.ler().windows.cedo) }
/// Diz na hora se o Windows deixou.
#[tauri::command(async)]
fn partida_cedo(app: AppHandle, cfg: State<config::Guardada>, sim: bool) -> Resposta<()> { partida::acertar(sim)?; let nova = cfg.mudar(serde_json::json!({ "windows": { "cedo": sim } })).map_err(texto)?; app.emit("config", nova).map_err(texto) }

#[tauri::command(async)]
fn alternar_miniaturas(janela: WebviewWindow, vez: u32, lugares: Vec<alternador::Lugar>) -> Resposta<()> { alternador::miniaturas(&janela, vez, lugares) }

#[tauri::command(async)]
fn alternar_ir(app: AppHandle, i: usize) { alternador::ir(&app, i) }

#[tauri::command(async)]
fn alternar_tocar(app: AppHandle, x: f32, y: f32) { alternador::tocar(&app, x, y) }

#[tauri::command(async)]
fn alternar_arrumada(vez: u32) { alternador::arrumada(vez) }

#[tauri::command(async)]
fn rolo_cara(cara: rolo::Cara) { rolo::cara(cara) }

#[tauri::command(async)]
fn alternar_escolher(app: AppHandle, i: usize) { alternador::escolher(&app, Some(i)) }

#[tauri::command(async)]
fn iniciar_alternar(app: AppHandle, janela: WebviewWindow) { iniciar::alternar(&app, do_dock(&janela)) }

#[tauri::command]
fn notas_ler(notas: State<notas::Notas>) -> Vec<notas::Nota> { notas.ler() }

#[tauri::command]
fn nota_criar(app: AppHandle, notas: State<notas::Notas>, dia: String, hora: String, texto: String) -> Resposta<Vec<notas::Nota>> { let v = notas.criar(dia, hora, texto).map_err(crate::texto)?; let _ = app.emit("notas", &v); Ok(v) }

#[tauri::command]
fn nota_apagar(app: AppHandle, notas: State<notas::Notas>, id: u64) -> Resposta<Vec<notas::Nota>> { let v = notas.apagar(id).map_err(texto)?; let _ = app.emit("notas", &v); Ok(v) }

#[tauri::command]
fn painel_alternar(app: AppHandle, qual: String, embaixo: bool) -> Resposta<()> {
    alternar(&app, match qual.as_str() { "agenda" => Painel::Agenda, "rapido" => Painel::Rapido, "dash" => Painel::Dash, "avisos" => Painel::Avisos, "notas" => Painel::Notas, "mixer" => Painel::Mixer, "energia" => Painel::Energia, _ => return Err(format!("painel desconhecido: {qual}")) }, embaixo);
    Ok(())
}

#[tauri::command(async)]
fn perfil_ler() -> sistema::Perfil { sistema::perfil() }

#[tauri::command(async)]
fn sistema_ler(g: tauri::State<config::Guardada>, placa: Option<bool>) -> Vec<sistema::Medida> {
    let mut v = sistema::ler(if g.ler().pulso.sensores { pulso::servico::sensores(true).0 } else { None });
    // Antes dos discos.
    if let Some((uso, graus)) = placa.unwrap_or(false).then(pulso::maquina::placa_agora).flatten() { v.insert(v.iter().position(|m| m.nome.ends_with(':')).unwrap_or(v.len()), sistema::Medida { nome: "GPU".into(), uso, graus }) }
    v
}

#[tauri::command(async)]
fn apps_listar() -> Resposta<Vec<apps::App>> { apps::listar().map_err(texto) }

#[tauri::command(async)]
fn apps_sugerir() -> Resposta<Vec<apps::App>> { apps::sugerir().map_err(texto) }

#[tauri::command(async)]
fn icone_trocar(app: AppHandle, id: String) -> Resposta<()> { if apps::trocar_icone(&id)? { let _ = app.emit("icone_mudou", id); } Ok(()) }
#[tauri::command(async)]
fn icone_voltar(app: AppHandle, id: String) -> Resposta<()> { apps::voltar_icone(&id)?; let _ = app.emit("icone_mudou", id); Ok(()) }
#[tauri::command(async)]
fn app_icone(id: String) -> Option<String> { apps::icone(&id) }

/// Fecha o dashboard e só então abre, para ele não aparecer na captura de tela nem ficar na frente.
#[tauri::command(async)]
fn dash_abrir(janela: WebviewWindow, tipo: String, alvo: String) -> Resposta<()> {
    let _ = janela.close();
    thread::sleep(Duration::from_millis(180));
    match tipo.as_str() { "app" => { apps::abrir(&alvo); Ok(()) } "link" => rapido::link(&alvo), "energia" => sistema::energia(&alvo), _ => rapido::pagina(&alvo) }
}

#[tauri::command(async)]
fn som_ler() -> Resposta<volume::Som> { volume::ler().map_err(texto) }

#[tauri::command(async)]
fn som_mudar(volume: Option<f32>, mudo: Option<bool>, saida: Option<String>) -> Resposta<()> {
    if let Some(id) = saida { volume::usar(&id).map_err(texto)? }
    if let Some(v) = volume { volume::mudar(v).map_err(texto)? }
    if let Some(m) = mudo { volume::mudo(m).map_err(texto)? }
    Ok(())
}

#[tauri::command(async)]
fn topo_ler(tudo: bool) -> topo::Estado { topo::ler(tudo) }

#[tauri::command(async)]
fn mic_ler() -> Option<volume::Microfone> { volume::microfone() }

#[tauri::command(async)]
fn mic_mudar(mudo: bool) -> Resposta<()> { volume::mudar_microfone(mudo).map_err(texto) }

#[tauri::command(async)]
fn energia(app: AppHandle, acao: String) -> Resposta<()> { if acao == "bloquear" && descanso::bloquear(&app) { return Ok(()) } sistema::energia(&acao) }

#[tauri::command(async)]
fn temas_ler(app: AppHandle) -> Resposta<Vec<temas::DaPasta>> { Ok(temas::ler(&temas::pasta(&app).map_err(texto)?)) }

#[tauri::command(async)]
fn tema_criar(app: AppHandle, nome: String, base: String, ficha: serde_json::Value) -> Resposta<String> { temas::criar(&temas::pasta(&app).map_err(texto)?, &nome, &base, &ficha).map_err(texto) }

#[tauri::command(async)]
fn temas_pasta(app: AppHandle, id: String) -> Resposta<()> {
    let raiz = temas::pasta(&app).map_err(texto)?;
    temas::guia(&raiz).map_err(texto)?;
    // Só abre pasta de tema que existe; qualquer outra coisa cai na raiz.
    let dele = temas::ler(&raiz).into_iter().find(|t| t.id == id).map_or(raiz.clone(), |t| raiz.join(t.id));
    rapido::abrir_pasta(&dele);
    Ok(())
}

#[tauri::command]
fn dock_ler(janela: WebviewWindow) -> (Vec<dock::Item>, bool, bool) { dock::ler(do_dock(&janela)) }
/// Em qual dock clicaram. Quem não é um deles fala do principal.
fn do_dock(j: &WebviewWindow) -> Lado { Lado::de(j.label()).filter(|l| *l != Lado::Topo).unwrap_or(Lado::Dock) }

#[tauri::command(async)]
fn dock_fixados(app: AppHandle) -> Vec<apps::App> { dock::fixados(&app) }

#[tauri::command(async)]
fn dock_soltar(caminhos: Vec<std::path::PathBuf>) -> Vec<apps::App> { caminhos.iter().filter_map(|c| apps::do_que_soltaram(c)).collect() }

/// Os recentes e as tarefas de um app do dock.
#[tauri::command(async)]
fn dock_lista(id: String) -> Resposta<Vec<listas::Linha>> { listas::ler(&id) }
#[tauri::command(async)]
fn dock_da_lista(id: String, qual: usize) -> Resposta<()> { listas::abrir(&id, qual) }
#[tauri::command(async)]
fn dock_agir(acao: String, id: String, janela: i64) -> Resposta<()> { dock::agir(&acao, &id, janela) }

#[tauri::command(async)]
fn bandeja_ler() -> Vec<bandeja::Icone> { bandeja::ler() }

#[tauri::command(async)]
fn bandeja_clicar(id: String, botao: String) -> Resposta<()> { bandeja::clicar(&id, &botao) }

#[tauri::command]
fn dock_icones(janela: WebviewWindow, icones: dock::Icones) { dock::icones(do_dock(&janela), icones) }

#[tauri::command]
fn dock_lugares(janela: WebviewWindow, dock: Option<[f64; 4]>, canto: Option<[f64; 4]>) { dock::lugares(do_dock(&janela), dock, canto) }

#[tauri::command]
fn dock_segurar(janela: WebviewWindow, sim: bool) { dock::segurar(do_dock(&janela), sim) }

#[tauri::command(async)]
fn dock_previa(janela: WebviewWindow, janelas: Vec<i64>) -> Resposta<Vec<f64>> { Ok(dock::previa(janela.hwnd().map_err(texto)?, &janelas)) }

#[tauri::command(async)]
fn dock_miniaturas(janela: WebviewWindow, lugares: Vec<alternador::Lugar>, anda: Option<dock::Anda>) -> Resposta<()> { dock::miniaturas(do_dock(&janela), janela.hwnd().map_err(texto)?, janela.scale_factor().map_err(texto)?, lugares, anda); Ok(()) }

#[tauri::command(async)]
fn brilho_ler() -> Vec<brilho::Monitor> { brilho::ler() }

#[tauri::command(async)]
fn brilho_mudar(id: usize, brilho: f32) { brilho::mudar(id, brilho) }

#[tauri::command(async)]
fn botoes_ler() -> rapido::Botoes { rapido::ler() }

#[tauri::command(async)]
fn luz_mudar(ligar: bool) -> Resposta<()> { rapido::luz(ligar) }

#[tauri::command(async)]
fn legendas_mudar(ligar: bool) { rapido::legendas(ligar) }

#[tauri::command(async)]
fn pagina_abrir(qual: String) -> Resposta<()> { rapido::pagina(&qual) }

#[tauri::command]
fn config_abrir(app: AppHandle) { abrir_config(&app) }

#[tauri::command]
fn sair(app: AppHandle) { app.exit(0) }

#[tauri::command(async)]
fn avisos_ler() -> Resposta<Vec<avisos::Aviso>> { avisos::ler() }

#[tauri::command(async)]
fn aviso_fechar(id: u32) -> Resposta<()> { if captura::e_recado(id) || id == atualizar::RECADO { return Ok(()) } avisos::fechar(id) }

#[tauri::command(async)]
fn avisos_limpar(app: AppHandle) -> Resposta<()> { avisos::limpar_ja(&app) }

#[tauri::command(async)]
fn aviso_abrir(app: AppHandle, id: u32, qual: Option<usize>) -> Resposta<()> { if id == atualizar::RECADO { return atualizar::do_recado(&app, qual) } if captura::e_recado(id) { return captura::do_recado(&app, id, qual) } avisos::abrir(id, qual) }

#[tauri::command(async)]
fn aviso_responder(id: u32, texto: String) -> Resposta<()> { avisos::responder(id, &texto) }

#[tauri::command(async)]
fn aviso_levar(id: u32, texto: String) -> Resposta<bool> { avisos::levar(id, &texto) }

/// A ilha não pega o teclado de ninguém; só enquanto a pessoa escreve nela. Depois ele volta para onde estava.
#[tauri::command]
fn ilha_escrever(janela: WebviewWindow, sim: bool) -> Resposta<()> {
    static ANTES: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    let (eu, agora) = (janela.hwnd().map_err(texto)?, unsafe { GetForegroundWindow() });
    vigia::ESCREVENDO.store(sim, Relaxed);
    if sim { if agora != eu { ANTES.store(agora.0 as isize, Relaxed) } vigia::adiar_foco(900); return janela.set_focus().map_err(texto) }
    // Se ela já foi para outra janela por conta própria, fica lá.
    let antes = ANTES.swap(0, Relaxed);
    if agora == eu && antes != 0 { vigia::adiar_foco(900); unsafe { dock::trazer(HWND(antes as _)) } }
    Ok(())
}

fn criar_ilha(app: &tauri::App) -> tauri::Result<WebviewWindow> {
    let j = WebviewWindowBuilder::new(app, "ilha", WebviewUrl::App("index.html".into()))
        .title("Vitral").inner_size(ILHA.0, ILHA.1)
        .transparent(true).decorations(false).shadow(false).resizable(false).maximizable(false)
        .always_on_top(true).skip_taskbar(true).focused(false).visible(false)
        .additional_browser_args(NAVEGADOR)
        .build()?;
    if let Some(m) = app.primary_monitor()? {
        let x = m.position().x + (m.size().width as i32 - (ILHA.0 * m.scale_factor()) as i32) / 2;
        j.set_position(PhysicalPosition::new(x, m.position().y))?;
    }
    Ok(j)
}

type Construtor<'a> = WebviewWindowBuilder<'a, tauri::Wry, AppHandle>;

/// Um painel só existe enquanto está aberto. Fechou, a memória volta.
fn abrir_painel(app: &AppHandle, nome: &'static str, rota: &'static str, titulo: &'static str, tamanho: (f64, f64), ajustar: impl for<'a> FnOnce(Construtor<'a>) -> Construtor<'a> + Send + 'static) {
    let app = app.clone();
    // Criar janela dentro de um evento trava no Windows; por isso, em outra thread.
    thread::spawn(move || {
        let j = WebviewWindowBuilder::new(&app, nome, WebviewUrl::App(format!("index.html#{rota}").into()))
            .title(titulo).inner_size(tamanho.0, tamanho.1)
            .transparent(true).decorations(false).shadow(false).resizable(false).maximizable(false).visible(false)
            .additional_browser_args(NAVEGADOR);
        if let Err(e) = ajustar(j).build() { eprintln!("{nome}: {e}") }
    });
}

/// Em que parte as configurações abrem, até a tela buscar.
static SECAO: Mutex<Option<String>> = Mutex::new(None);
#[tauri::command]
fn config_secao() -> Option<String> { SECAO.lock().unwrap().take() }
#[tauri::command(async)]
fn config_abrir_em(app: AppHandle, secao: String) { abrir_config_em(&app, &secao) }
pub fn abrir_config_em(app: &AppHandle, secao: &str) { *SECAO.lock().unwrap() = Some(secao.into()); let _ = app.emit_to("config", "config-secao", ()); abrir_config(app) }
fn abrir_config(app: &AppHandle) {
    if let Some(j) = app.get_webview_window("config") { let _ = j.set_focus(); return }
    let c = app.state::<config::Guardada>().ler().janela;
    abrir_painel(app, "config", "config", "Configurações do Vitral", (c.largura.clamp(CONFIG.0, 4000.0), c.altura.clamp(CONFIG.1, 3000.0)), |j| j.center().resizable(true).min_inner_size(CONFIG.0, CONFIG.1));
}
/// Fechando: a próxima abre do mesmo tamanho.
fn fechando_config(j: &tauri::Window) {
    let (Ok(t), Ok(e)) = (j.inner_size(), j.scale_factor()) else { return };
    let (nova, g) = (config::Janela { largura: (t.width as f64 / e).round(), altura: (t.height as f64 / e).round() }, j.state::<config::Guardada>());
    if g.ler().janela != nova { let _ = g.mudar(serde_json::json!({ "janela": nova })); }
}

/// O último painel aberto nasceu em cima?
static EM_CIMA: AtomicBool = AtomicBool::new(false);
/// O último que fechou porque a pessoa clicou fora, e quando.
static SAIU: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// O clique que devia fechar já fechou, ao tirar o foco. Sem isto, ele abriria de novo.
pub fn acabou_de_sair(nome: &str) -> bool { SAIU.lock().unwrap().take().is_some_and(|(n, t)| n == nome && t.elapsed() < Duration::from_millis(350)) }

/// Tem painel aberto pela ilha ou pela barra de cima? Enquanto tiver, as duas ficam à vista.
pub fn painel_de_cima(app: &AppHandle) -> bool { EM_CIMA.load(Relaxed) && ["agenda", "rapido", "avisos", "notas", "mixer", "painel-energia"].iter().any(|n| app.get_webview_window(n).is_some()) }

/// Aberto pela bandeja: ela fica à vista até ele fechar.
pub fn painel_de_baixo(app: &AppHandle) -> bool { !EM_CIMA.load(Relaxed) && ["agenda", "rapido", "mixer", "painel-energia"].iter().any(|n| app.get_webview_window(n).is_some()) }

/// Pela barra do Windows o painel nasce embaixo, no lugar do dela; pela ilha e pela barra de cima, em cima.
pub fn alternar(app: &AppHandle, painel: Painel, embaixo: bool) {
    let (nome, titulo, largura, altura) = painel.dados();
    if let Some(j) = app.get_webview_window(nome) { let _ = j.close(); return }
    if acabou_de_sair(nome) { return }
    let Ok(Some(m)) = app.primary_monitor() else { return };
    const VAO: f64 = 12.0;
    let (area, escala) = (*m.work_area(), m.scale_factor());
    let (direita, topo) = ((area.position.x + area.size.width as i32) as f64 / escala, area.position.y as f64 / escala);
    let livre = area.size.height as f64 / escala;
    let mut x = if painel == Painel::Notas { area.position.x as f64 / escala + VAO } else { direita - largura - VAO };
    let bandeja = dock::topo_da_bandeja((x * escala) as i32, ((x + largura) * escala) as i32).filter(|_| embaixo);
    let base = (topo + livre - VAO).min(bandeja.map_or(f64::MAX, |t| t as f64 / escala - VAO));
    // Abaixo da barra de cima, se ela existe.
    let inicio = if app.state::<config::Guardada>().ler().topo.ligada { m.position().y as f64 / escala + beirada::TOPO } else { topo + VAO };
    let altura = altura.min(base - if embaixo { topo + VAO } else { inicio });
    let mut y = if embaixo { base - altura } else { inicio };
    EM_CIMA.store(!embaixo && painel != Painel::Dash, Relaxed);
    if painel == Painel::Dash {
        x = area.position.x as f64 / escala + (area.size.width as f64 / escala - largura) / 2.0;
        y = topo + (livre - altura) / 2.0;
    }
    let rota = match (painel, embaixo) { (Painel::Agenda, false) => "agenda", (Painel::Agenda, true) => "agenda-baixo", (Painel::Rapido, false) => "rapido", (Painel::Rapido, true) => "rapido-baixo", (Painel::Dash, _) => "dash", (Painel::Avisos, _) => "avisos", (Painel::Notas, _) => "notas", (Painel::Mixer, false) => "mixer", (Painel::Mixer, true) => "mixer-baixo", (Painel::Energia, false) => "energia", (Painel::Energia, true) => "energia-baixo" };
    abrir_painel(app, nome, rota, titulo, (largura, altura), move |j| j.skip_taskbar(true).always_on_top(true).position(x, y));
}

/// Clicar fora fecha o painel. O foco pula entre a janela e a tela web, então confere depois de um instante.
/// Enquanto carrega ele está escondido e também recebe "perdeu o foco"; aí não vale.
fn fechar_se_saiu(j: &tauri::Window) {
    if !j.is_visible().unwrap_or(false) { return }
    let j = j.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        if let Ok(h) = j.hwnd() { if unsafe { GetForegroundWindow() }.0 != h.0 { *SAIU.lock().unwrap() = Some((j.label().into(), Instant::now())); if j.label() == iniciar::NOME { iniciar::esconder(j.app_handle(), false) } else if j.label() == copiados::NOME { copiados::esconder(j.app_handle(), false) } else if j.label() == area::NOME { area::esconder(j.app_handle()) } else { let _ = j.close(); } } }
    });
}

/// Símbolo branco na barra escura e preto na barra clara, no tamanho que a tela pede.
fn icone_bandeja(escala: f64) -> Image<'static> {
    let (mut clara, mut tam) = (0u32, 4u32);
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut clara as *mut _ as _), Some(&mut tam)); }
    match (clara == 1, escala > 1.0) {
        (false, false) => include_image!("icons/bandeja-clara-16.png"),
        (false, true) => include_image!("icons/bandeja-clara-32.png"),
        (true, false) => include_image!("icons/bandeja-escura-16.png"),
        (true, true) => include_image!("icons/bandeja-escura-32.png"),
    }
}

/// O menu do nosso ícone, com a cara do tema. Nasce com a ponta no mouse e não sai da tela.
const MENU: &str = "menu-bandeja";
fn menu_da_bandeja(app: &AppHandle, mouse: PhysicalPosition<f64>) {
    if let Some(j) = app.get_webview_window(MENU) { let _ = j.close(); return }
    if acabou_de_sair(MENU) { return }
    let tela = app.monitor_from_point(mouse.x, mouse.y).ok().flatten().or_else(|| app.primary_monitor().ok().flatten());
    let Some(m) = tela else { return };
    let (e, p, t) = (m.scale_factor(), m.position(), m.size());
    let (x, y) = lugar_do_menu((mouse.x / e, mouse.y / e), (p.x as f64 / e, p.y as f64 / e, t.width as f64 / e, t.height as f64 / e));
    abrir_painel(app, MENU, "menu", "Menu do Vitral", MENU_TAM, move |j| j.skip_taskbar(true).always_on_top(true).position(x, y));
}
/// Seis linhas de 34, dois separadores de 9 e a margem.
const MENU_TAM: (f64, f64) = (216.0, 234.0);
/// Para cima e para a esquerda do mouse quando não cabe do outro lado.
fn lugar_do_menu((x, y): (f64, f64), (tx, ty, tl, ta): (f64, f64, f64, f64)) -> (f64, f64) {
    const VAO: f64 = 8.0;
    let cabe = |de: f64, tam: f64, ini: f64, fim: f64| (if de + tam + VAO > fim { de - tam } else { de }).min(fim - tam - VAO).max(ini + VAO);
    (cabe(x, MENU_TAM.0, tx, tx + tl), cabe(y, MENU_TAM.1, ty, ty + ta))
}
#[tauri::command]
fn bandeja_menu(app: AppHandle, qual: String) {
    if let Some(j) = app.get_webview_window(MENU) { let _ = j.close(); }
    match qual.as_str() { "acervo" => acervo::abrir_inicio(), "pulso" => pulso::abrir(), "dash" => alternar(&app, Painel::Dash, false), "agenda" => alternar(&app, Painel::Agenda, true), "config" => abrir_config(&app), "sair" => app.exit(0), _ => {} }
}

fn criar_bandeja(app: &tauri::App) -> tauri::Result<()> {
    let escala = app.primary_monitor()?.map_or(1.0, |m| m.scale_factor());
    TrayIconBuilder::new()
        .icon(icone_bandeja(escala))
        .tooltip("Vitral")
        .on_tray_icon_event(|bandeja, e| match e {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => abrir_config(bandeja.app_handle()),
            TrayIconEvent::Click { button: MouseButton::Right, button_state: MouseButtonState::Up, position, .. } => menu_da_bandeja(bandeja.app_handle(), position),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// O que o Vitral e a tela de descanso, que é outro processo, têm em comum.
pub fn montar() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        // Sem isto, com uma janela nossa em foco o Tauri pega o teclado para si, e o gancho da tecla Win não recebe nada.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .manage(musica::Agora::default())
        .register_asynchronous_uri_scheme_protocol("acervo", |c, pedido, volta| {
            // Só as janelas do Acervo e o Palco pedem arquivos, e só os que o Rust acabou de oferecer a eles.
            let nossa = acervo::e_nossa(c.webview_label()) || c.webview_label() == palco::NOME;
            thread::spawn(move || volta.respond(if nossa { acervo::visto::atender(&pedido) } else { acervo::visto::nada() }));
        })
        .invoke_handler(tauri::generate_handler![descanso::descanso_ver, descanso::descanso_foto, palco::palco_abrir, palco::palco_pronto, palco::palco_mostrar, palco::palco_esconder, palco::palco_inteiro, palco::palco_mouse, palco::palco_jogos, palco::palco_jogar, palco::palco_fechar_programa, palco::palco_ir, palco::palco_medidas, palco::palco_gravar, palco::medir::contador_pronto, palco::palco_fingir, lente_mudar, partida_cedo, agendas::agendas_ler, agendas::agendas_eventos, agendas::agendas_por, agendas::agendas_mudar, agendas::agendas_tirar, agendas::agendas_olhar, agendas::agendas_site, widgets::widgets_telas, widgets::widgets_vistos, widgets::widgets_mouse, config_abrir_em, camaleao::camaleao_ler, atualizar::atualizar_ler, atualizar::atualizar_olhar, atualizar::atualizar_instalar, area::area_pronta, area::area_escolher, config_secao, plano::plano_ler, plano::plano_mudar, bandeja_menu, icone_trocar, icone_voltar, mural::mural_estado, mural::mural_galeria, mural::mural_escolher, mural::mural_opcoes, mural::mural_opcao, mural::mural_ajuste, mural::riva::mural_riva, pulso::pulso_ler, pulso::pulso_alvo, pulso::pulso_abrir, pulso::pulso_detalhes, pulso::pulso_encerrar, pulso::pulso_fechar, pulso::pulso_mexer, pulso::pulso_preso, pulso::pulso_portas, pulso::pulso_pecas, pulso::pulso_servicos, pulso::pulso_servico, pulso::pulso_ao_ligar, pulso::pulso_ao_ligar_mudar, pulso::pulso_admin, pulso::pulso_admin_mudar, pulso::pulso_gerente_mudar, pulso::pulso_grafico, pulso::pulso_trecho, pulso::pulso_guardado, pulso::pulso_apagar, pulso::pulso_mostrar, acervo::acervo_abrir, acervo::acervo_comeco, acervo::acervo_lembrar, acervo::acervo_ler, acervo::acervo_resolver, acervo::acervo_lugares, acervo::acervo_tipos, acervo::acervo_miniatura, acervo::acervo_olhar, acervo::acervo_executar, acervo::acervo_janela, acervo::acervo_titulo, acervo::acervo_ramos, acervo::acervo_recentes, acervo::acervo_fixar, acervo::acervo_esquecer, acervo::acervo_visitou, acervo::acervo_ver, acervo::acervo_detalhes, acervo::acervo_senha, acervo::mexer::acervo_lixeira, acervo::acervo_buscar, acervo::acervo_achados, acervo::acervo_parar_busca, acervo::acervo_medir, acervo::acervo_parar_de_medir, acervo::mexer::acervo_extrair, acervo::mexer::acervo_compactar, acervo::mexer::acervo_mexer, acervo::mexer::acervo_soltar, acervo::mexer::acervo_copiar, acervo::mexer::acervo_colar, acervo::mexer::acervo_apagar, acervo::mexer::acervo_desfazer, acervo::mexer::acervo_obra, acervo::mexer::acervo_responder, acervo::mexer::acervo_insistir, acervo::mexer::acervo_renomear, acervo::mexer::acervo_novo, acervo::mexer::acervo_arrastar, acervo::mexer::acervo_alvo, acervo::mexer::acervo_menu, acervo::mexer::acervo_disco, vidro, agora, tocar, onda_ligar, config_ler, config_mudar, local_windows, local_nome, mostrar, fechar, notas_ler, nota_criar, nota_apagar, painel_alternar, perfil_ler, sistema_ler, apps_listar, apps_sugerir, app_icone, dash_abrir, avisos_ler, aviso_fechar, avisos_limpar, aviso_abrir, aviso_responder, aviso_levar, ilha_escrever, som_ler, som_mudar, topo_ler, mic_ler, mic_mudar, energia, temas_ler, tema_criar, temas_pasta, dock_ler, dock_fixados, dock_soltar, dock_agir, dock_lista, dock_da_lista, dock_lugares, dock_icones, dock_segurar, dock_previa, dock_miniaturas, bandeja_ler, bandeja_clicar, iniciar_ler, iniciar_apps, iniciar_arquivos, iniciar_agir, iniciar_pronto, iniciar_alternar, copiados::copiados_ler, copiados::copiados_pronto, copiados::copiados_usar, copiados::copiados_imagem, copiados::copiados_texto, copiados::copiados_fixar, copiados::copiados_apagar, copiados::copiados_limpar, copiados::copiados_levar, indice::indice_estado, indice::rapida::indice_rapido, mixer::mixer_ler, mixer::mixer_mudar, mixer::mixer_ocupadas, encaixe::encaixe_escolha, encaixe::encaixe_usar, encaixe::encaixe_guardar, encaixe::encaixe_voltar, captura::gravar::gravacao_ler, captura::gravar::gravacao_agir, captura::captura_pronta, captura::captura_comeco, captura::captura_tela, captura::captura_sair, captura::captura_fim, captura::captura_cor, captura::captura_modo, captura::editor_ler, captura::editor_imagem, captura::editor_usar, partida_ler, partida_mudar, alternar_miniaturas, alternar_ir, alternar_escolher, alternar_tocar, alternar_arrumada, rolo_cara, brilho_ler, brilho_mudar, botoes_ler, luz_mudar, legendas_mudar, pagina_abrir, config_abrir, sair])
}
pub fn contexto() -> tauri::Context { tauri::generate_context!() }

fn main() {
    if descanso::sou() { return }
    if indice::rapida::sou_ajudante() || pulso::agir::sou_ajudante() || tarefas::sou_guarda() || partida::pediram_para_sair() || partida::pediram_sem_tarefa() || lente::sou_prova() || partida::desistir() { return }
    // Uma cópia só: abrir de novo faz a primeira mostrar as configurações.
    let chamado = unsafe {
        let mut e = CreateEventW(None, false, false, partida::ABRIR).expect("evento do Windows");
        let mut repetida = GetLastError() == ERROR_ALREADY_EXISTS;
        // Reaberto depois de uma queda: a cópia de antes ainda está saindo, então espera a vez.
        for _ in 0..if queda::tentativa() > 0 { 100 } else { 0 } {
            if !repetida { break }
            let _ = CloseHandle(e);
            thread::sleep(Duration::from_millis(100));
            e = CreateEventW(None, false, false, partida::ABRIR).expect("evento do Windows");
            repetida = GetLastError() == ERROR_ALREADY_EXISTS;
        }
        // O Windows abre pelos dois caminhos; a segunda vez não é a pessoa pedindo as configurações.
        if repetida { if !partida::sozinho() { let _ = SetEvent(e); } return }
        e.0 as isize
    };
    partida::esperar_windows();
    montar()
        .on_window_event(|j, e| match e {
            WindowEvent::Moved(_) => j.state::<Vidro>().acertar_lentes(false, false),
            WindowEvent::Resized(_) => { if acervo::e_nossa(j.label()) { acervo::mudou_tamanho(j) } else if j.label() == pulso::NOME { pulso::mudou_tamanho(j) } j.state::<Vidro>().acertar_lentes(false, false) }
            WindowEvent::CloseRequested { .. } if j.label() == "config" => fechando_config(j),
            WindowEvent::CloseRequested { .. } if j.label() == pulso::NOME => pulso::fechando(j),
            WindowEvent::CloseRequested { .. } if acervo::e_nossa(j.label()) => acervo::fechando(j),
            WindowEvent::Destroyed => { j.state::<Vidro>().soltar(j.label()); onda::ligar(j.label(), false); if let Some(l) = Lado::de(j.label()) { beirada::fechou(l) } if let Some(i) = widgets::qual(j.label()) { widgets::fechou(i) } if j.label() == iniciar::NOME { iniciar::fechou() } if j.label() == palco::medir::NOME { palco::medir::fechou() } if j.label() == palco::NOME { palco::fechou() } if j.label() == area::NOME { area::fechou() } if j.label() == pulso::NOME { pulso::fechou() } if j.label() == copiados::NOME { copiados::fechou() } if captura::e_nossa(j.label()) { captura::fechou(j.label()) } if acervo::e_nossa(j.label()) { acervo::fechou(j.label()) } }
            WindowEvent::Focused(false) if matches!(j.label(), "agenda" | "rapido" | "dash" | "avisos" | "notas" | "mixer" | "painel-energia" | MENU | iniciar::NOME | copiados::NOME | area::NOME | encaixe::ESCOLHA) => fechar_se_saiu(j),
            _ => {}
        })
        .setup(move |app| {
            let pasta = app.path().app_config_dir()?;
            app.manage(config::Guardada::abrir(pasta.join("config.json")));
            apps::guardar_icones_em(pasta.join("icones"));
            app.manage(notas::Notas::abrir(pasta.join("notas.json")));
            agendas::iniciar(app.handle().clone(), pasta.join("agendas"));
            let vidro = Vidro::novo()?;
            if app.state::<config::Guardada>().ler().lente && lente::serve() { if let Err(e) = vidro.curvar(true) { eprintln!("lente: {e}") } }
            app.manage(vidro);
            acervo::iniciar(app.handle().clone());
            let ilha = criar_ilha(app)?;
            let h = ilha.hwnd()?.0;
            app.state::<Vidro>().anexar("ilha", h, false)?;
            moldura::tirar(HWND(h), Modo::NoTopo);
            queda::vigiar(&ilha)?;
            ilha.show()?;
            vigia::iniciar(app.handle().clone(), h as isize);
            musica::iniciar(app.handle().clone());
            onda::iniciar(app.handle().clone());
            barra::iniciar(app.handle().clone());
            avisos::vigiar(app.handle().clone());
            liquido::iniciar(app.handle().clone());
            avisos::acertar_baloes(app.handle(), false);
            atalhos::iniciar(app.handle().clone());
            criar_bandeja(app)?;
            beirada::acertar(app.handle());
            iniciar::acertar(app.handle());
            copiados::faxina();
            copiados::iniciar(app.handle().clone());
            copiados::acertar(app.handle());
            area::iniciar(app.handle().clone());
            atualizar::vigiar(app.handle().clone());
            widgets::acertar(app.handle());
            widgets::vigiar(app.handle().clone());
            camaleao::vigiar(app.handle().clone());
            area::acertar(app.handle());
            captura::acertar(app.handle());
            indice::iniciar(app.handle().clone());
            encaixe::iniciar(app.handle().clone());
            mixer::iniciar(app.handle().clone());
            pulso::iniciar(app.handle().clone());
            mural::iniciar(app.handle().clone());
            palco::acertar(app.handle());
            palco::medir::acertar(app.handle());
            palco::iniciar(app.handle().clone());
            descanso::acertar(app.handle());
            alternador::acertar(app.handle());
            dock::iniciar(app.handle().clone());
            temas::vigiar(app.handle().clone());
            bandeja::iniciar(app.handle().clone());
            tarefas::vigiar(app.handle().clone());
            partida::vigiar_saida(app.handle().clone());
            vidro::vigiar(app.handle().clone());
            let cedo = app.state::<config::Guardada>().ler().windows.cedo;
            thread::spawn(move || if let Err(e) = partida::acertar(cedo) { eprintln!("partida: {e}") });
            let app = app.handle().clone();
            thread::spawn(move || while unsafe { WaitForSingleObject(HANDLE(chamado as _), INFINITE) } == WAIT_OBJECT_0 { abrir_config(&app) });
            Ok(())
        })
        .build(contexto())
        .expect("o Vitral não abriu")
        // Saiu, os balões do Windows voltam o espaço reservado é devolvido e a barra de tarefas reaparece.
        .run(|app, e| if let RunEvent::Exit = e { mural::encerrar(); captura::gravar::encerrar(); pulso::historico::guardar(); liquido::devolver(); acervo::tomar::parar(); acervo::mexer::parar(); beirada::devolver(); tarefas::devolver(app); avisos::acertar_baloes(app, true); mixer::devolver(); });
}
