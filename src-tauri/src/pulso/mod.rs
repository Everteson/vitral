//! Pulso, o nosso gerenciador de tarefas. Aqui ficam a janela e o que a tela pede; medir, agir e lembrar ficam ao lado.
//! O plano está em `docs/gerenciador.md`. Com a janela fechada só o histórico trabalha, e só se a pessoa ligou.
mod acordo;
pub mod agir;
mod aoligar;
pub mod cru;
pub mod historico;
pub mod maquina;
mod mexer;
mod pecas;
mod portas;
mod preso;
mod processos;
mod saude;
pub mod servico;
mod servicos;

use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, thread};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::Foundation::HWND;
use crate::{config::Guardada, dock, vigia, Resposta, NAVEGADOR};
use acordo::{Pedido, Volta};

pub const NOME: &str = "pulso";
/// Como ele aparece no Iniciar, na busca e no dock.
pub const APP: &str = "vitral:pulso";
static JANELA: AtomicIsize = AtomicIsize::new(0);
static MAXIMIZADA: AtomicBool = AtomicBool::new(false);
/// O arquivo ou pasta que pediram para olhar, até a tela buscar.
static ALVO: Mutex<Option<String>> = Mutex::new(None);
type Medidores = (processos::Medidor, maquina::Olho, Antes);
/// Quando foi a última conta do serviço, e quanto cada programa tinha.
type Antes = Option<(std::time::Instant, HashMap<u32, acordo::Trafego>)>;
static OLHO: Mutex<Option<Medidores>> = Mutex::new(None);
static APPH: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

pub fn iniciar(app: AppHandle) { let _ = APPH.set(app.clone()); historico::iniciar(app);
    servico::esperar_o_gerente(abrir, || { let j = JANELA.load(Relaxed); j != 0 && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(HWND(j as _)) }.as_bool() });
}
/// Tem algum destes programas aberto?
pub fn aberto(nomes: &[&str]) -> bool { cru::todos().iter().any(|p| nomes.iter().any(|n| p.nome.eq_ignore_ascii_case(n))) }
fn aberta() -> bool { JANELA.load(Relaxed) != 0 }
pub fn e_janela(h: HWND) -> bool { let j = JANELA.load(Relaxed); j != 0 && j == h.0 as isize }
/// Com o atalho ligado, o botão de tarefas da dashboard também é nosso.
pub fn no_lugar() -> bool { APPH.get().is_some_and(|a| a.state::<Guardada>().ler().pulso.tecla) }
pub fn abrir() { abrir_com(None) }
pub fn abrir_com(alvo: Option<String>) {
    let Some(app) = APPH.get().cloned() else { return };
    let tem = alvo.is_some();
    if tem { *ALVO.lock().unwrap() = alvo }
    // Criar janela dentro de um evento trava no Windows; por isso, em outra thread.
    thread::spawn(move || {
        vigia::adiar_foco(1500);
        if let Some(j) = app.get_webview_window(NOME) {
            if let Ok(h) = j.hwnd() { unsafe { dock::trazer(HWND(h.0)) } }
            if tem { let _ = app.emit_to(NOME, "pulso-alvo", ()); }
            return;
        }
        // Começa a medir já: quando a tela pedir, a primeira resposta sai com os números de verdade.
        thread::spawn(|| { medir(&mut OLHO.lock().unwrap()); });
        let c = app.state::<Guardada>().ler().pulso;
        match WebviewWindowBuilder::new(&app, NOME, WebviewUrl::App("index.html#pulso".into()))
            .title("Pulso").inner_size(c.largura.clamp(680.0, 4000.0), c.altura.clamp(440.0, 3000.0)).min_inner_size(680.0, 440.0).center()
            .transparent(true).decorations(false).shadow(false).visible(false).additional_browser_args(NAVEGADOR).build() {
            Ok(j) => if let Ok(h) = j.hwnd() { JANELA.store(h.0 as isize, Relaxed) },
            Err(e) => eprintln!("pulso: {e}"),
        }
    });
}
pub fn fechou() { JANELA.store(0, Relaxed); MAXIMIZADA.store(false, Relaxed); thread::spawn(|| { *OLHO.lock().unwrap() = None; servico::largar() }); }
pub fn mudou_tamanho(j: &tauri::Window) { let agora = j.is_maximized().unwrap_or(false); if MAXIMIZADA.swap(agora, Relaxed) != agora { let _ = j.emit_to(NOME, "maximizada", agora); } }
/// Fechando: a próxima abre do mesmo tamanho.
pub fn fechando(j: &tauri::Window) {
    if j.is_maximized().unwrap_or(true) || j.is_minimized().unwrap_or(true) { return }
    let (Ok(t), Ok(e)) = (j.inner_size(), j.scale_factor()) else { return };
    let (l, a, g) = ((t.width as f64 / e).round(), (t.height as f64 / e).round(), j.state::<Guardada>());
    let c = g.ler().pulso;
    if (c.largura, c.altura) != (l, a) { let _ = g.mudar(serde_json::json!({ "pulso": { "largura": l, "altura": a } })); }
}

// ---------- o que a tela pede ----------
#[derive(Serialize)]
pub struct Leitura { processos: Vec<processos::Um>, grupos: Vec<processos::Grupo>, pc: maquina::Maquina, /** Por processo e por segundo: lê, grava, baixa e envia. Nulo sem o modo administrador. */ trafego: Option<HashMap<u32, [f64; 4]>>, /** Por que não veio a temperatura. */ falta: String, /** De cada núcleo, ou de cada bloco deles nos Ryzen. */ graus: Vec<f32>, blocos: bool }
fn por_segundo(antes: &mut Antes, v: Vec<(u32, acordo::Trafego)>) -> HashMap<u32, [f64; 4]> {
    let agora: HashMap<_, _> = v.into_iter().collect();
    let Some((q, a)) = antes.replace((std::time::Instant::now(), agora.clone())) else { return HashMap::new() };
    let t = q.elapsed().as_secs_f64().max(0.05);
    agora.into_iter().filter_map(|(p, x)| { let o = a.get(&p).copied().unwrap_or_default(); let d = |n: u64, v: u64| n.saturating_sub(v) as f64 / t; let r = [d(x.le, o.le), d(x.grava, o.grava), d(x.desce, o.desce), d(x.sobe, o.sobe)]; r.iter().any(|v| *v > 0.0).then_some((p, r)) }).collect()
}
fn medir(o: &mut Option<Medidores>) -> Leitura {
    let (m, olho, antes) = o.get_or_insert_default();
    let (mut pc, gpu) = olho.medir();
    let (processos, grupos) = m.medir(&gpu, true);
    let (mut trafego, mut falta, mut graus, mut blocos) = (None, String::new(), vec![], false);
    match servico::medida() { Some(x) => { (pc.cpu_graus, pc.cpu_watts, falta, graus, blocos) = (x.graus, x.watts, x.falta, x.nucleos, x.blocos); trafego = Some(por_segundo(antes, x.trafego)) } None => *antes = None }
    Leitura { processos, grupos, pc, trafego, falta, graus, blocos }
}
#[tauri::command(async)]
pub fn pulso_ler() -> Leitura { medir(&mut OLHO.lock().unwrap()) }
#[tauri::command]
pub fn pulso_alvo() -> Option<String> { ALVO.lock().unwrap().take() }
#[tauri::command]
pub fn pulso_abrir(alvo: Option<String>) { abrir_com(alvo) }
#[tauri::command(async)]
pub fn pulso_detalhes(pid: u32, criado: i64) -> Resposta<agir::Detalhes> { agir::detalhes(pid, criado) }
/// Cada alvo é o número e a hora em que abriu. `admin` mostra a tela de aprovação do Windows.
#[tauri::command(async)]
pub fn pulso_encerrar(alvos: Vec<(u32, i64)>, filhos: bool, admin: bool) -> Resposta<mexer::Fim> {
    if !admin {
        let mut f = mexer::encerrar(&alvos, filhos, std::process::id());
        // Com o modo administrador, o que faltou vai direto. O serviço confere tudo de novo.
        if !f.negados.is_empty() { if let Some(Volta::Fim(g)) = servico::pedir(&Pedido::Encerrar { alvos: f.negados.clone(), filhos: false }) { f.feitos += g.feitos; f.falhas.extend(g.falhas); f.negados = g.negados } }
        return Ok(f)
    }
    let ficaram = agir::encerrar_como_admin(&alvos)? as usize;
    Ok(mexer::Fim { feitos: alvos.len().saturating_sub(ficaram), falhas: if ficaram > 0 { vec![format!("{ficaram} não fecharam: são protegidos pelo Windows.")] } else { vec![] }, ..Default::default() })
}
#[tauri::command(async)]
pub fn pulso_fechar(pids: Vec<u32>) -> usize { agir::fechar(&pids) }
#[tauri::command(async)]
pub fn pulso_mexer(pid: u32, criado: i64, acao: String, valor: String) -> Resposta<()> {
    let (eu, sim) = (std::process::id(), valor == "sim");
    let (r, p) = match acao.as_str() { "suspender" => (mexer::suspender(pid, criado, sim, eu), Pedido::Suspender { pid, criado, sim }), "prioridade" => (mexer::prioridade(pid, criado, &valor, eu), Pedido::Prioridade { pid, criado, qual: valor }), "eficiencia" => (mexer::eficiencia(pid, criado, sim, eu), Pedido::Eficiencia { pid, criado, sim }), _ => return Err(format!("ação desconhecida: {acao}")) };
    match r { Err(e) if e == mexer::NEGADO => match servico::pedir(&p) { Some(Volta::Feito) => Ok(()), Some(Volta::Erro(e)) => Err(e), _ => Err(e) }, r => r }
}
#[tauri::command(async)]
pub fn pulso_admin() -> servico::Estado { let e = servico::estado(); if !aberta() { servico::largar() } e }
/// Mostra a tela de aprovação do Windows.
#[tauri::command(async)]
pub fn pulso_admin_mudar(ligado: bool) -> Resposta<()> { if ligado { servico::ligar() } else { servico::desligar() }
}
/// Mostra a tela de aprovação do Windows.
#[tauri::command(async)]
pub fn pulso_gerente_mudar(ligado: bool) -> Resposta<()> { servico::no_lugar_do_windows(ligado) }
#[tauri::command(async)]
pub fn pulso_preso(caminho: String) -> Resposta<preso::Achado> { preso::ler(&caminho) }
#[tauri::command(async)]
pub fn pulso_portas() -> Vec<portas::Porta> { portas::ler() }
#[tauri::command(async)]
pub fn pulso_pecas() -> pecas::Pecas { pecas::ler() }
#[tauri::command(async)]
pub fn pulso_servicos() -> Vec<servicos::Servico> { servicos::ler() }
/// Mostra a tela de aprovação do Windows. Só aceita um serviço que está na lista.
#[tauri::command(async)]
pub fn pulso_servico(id: String, acao: String) -> Resposta<()> {
    if !servicos::ler().iter().any(|s| s.id == id) || !matches!(acao.as_str(), "iniciar" | "parar" | "reiniciar") { return Err("Esse serviço não está na lista.".into()) }
    agir::servico_como_admin(&id, &acao)
}
#[tauri::command(async)]
pub fn pulso_ao_ligar() -> Vec<aoligar::Item> { aoligar::ler() }
#[tauri::command(async)]
pub fn pulso_ao_ligar_mudar(id: String, ligado: bool) -> Resposta<()> {
    // Tenta como a pessoa. Só o que o Windows negar passa pela tela de aprovação.
    match aoligar::mudar(&id, ligado) { Err(e) if e == aoligar::SO_ADMIN => agir::ao_ligar_como_admin(&id, ligado), r => r }
}
/// O arquivo do programa, marcado na pasta dele.
#[tauri::command(async)]
pub fn pulso_mostrar(exe: String) -> Resposta<()> { if crate::acervo::mostrar(&exe) { return Ok(()) } crate::acervo::acervo_executar("explorer".into(), exe).map(|_| ()) }
#[tauri::command(async)]
pub fn pulso_grafico(de: i64, ate: i64, pontos: usize) -> Vec<Option<historico::Ponto>> { historico::grafico(de, ate, pontos) }
#[tauri::command(async)]
pub fn pulso_trecho(de: i64, ate: i64) -> Vec<historico::Programa> { historico::trecho(de, ate) }
#[tauri::command(async)]
pub fn pulso_guardado() -> historico::Guardado { historico::guardado() }
#[tauri::command(async)]
pub fn pulso_apagar() -> Resposta<()> { historico::apagar() }

#[cfg(test)]
mod testes {
    use std::time::{Duration, Instant};
    /// Quanto custa olhar. `cargo test custo -- --ignored --nocapture`
    #[test] #[ignore] fn custo() {
        let mut o = None;
        let q = Instant::now(); super::medir(&mut o); println!("primeira: {:?}", q.elapsed());
        std::thread::sleep(Duration::from_secs(2));
        let mut v = vec![];
        for _ in 0..8 { std::thread::sleep(Duration::from_millis(1000)); let q = Instant::now(); let l = super::medir(&mut o); let t = q.elapsed(); let j = serde_json::to_string(&l).unwrap(); v.push((t, q.elapsed(), j.len(), l.processos.len(), l.grupos.len())); }
        println!("{v:#?}");
        let l = super::medir(&mut o);
        let mut g: Vec<_> = l.grupos.iter().enumerate().map(|(i, g)| (g.tipo, &g.nome, l.processos.iter().filter(|p| p.grupo == i).count(), l.processos.iter().filter(|p| p.grupo == i).map(|p| p.mem).sum::<u64>() >> 20)).collect();
        g.sort_by_key(|x| (x.0, std::cmp::Reverse(x.3)));
        for x in g.iter().take(60) { println!("{x:?}") }
        println!("{:?}", l.pc);
    }
}
