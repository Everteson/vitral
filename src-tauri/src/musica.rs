//! O que está tocando, lido dos controles de mídia do Windows (Spotify, navegador, etc.).
//! Funciona por evento: parado, não gasta CPU.
use std::{sync::{mpsc, Mutex}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::Result,
    Foundation::TypedEventHandler,
    Media::Control::{GlobalSystemMediaTransportControlsSession as Sessao, GlobalSystemMediaTransportControlsSessionManager as Gerente, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Estado},
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
};

#[derive(Serialize, Clone, PartialEq, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Musica {
    pub titulo: String,
    pub artista: String,
    pub album: String,
    pub app: String,
    pub tocando: bool,
    /// Milissegundos, já corrigidos para o instante do envio.
    pub posicao: i64,
    pub duracao: i64,
    pub pode_voltar: bool,
    pub pode_avancar: bool,
    pub pode_mover: bool,
}

/// O mesmo, para quem não tem o app à mão: as cenas do Mural. O número sobe a cada mudança.
pub static TOCA: Mutex<(u64, Musica, Option<String>)> = Mutex::new((0, Musica { titulo: String::new(), artista: String::new(), album: String::new(), app: String::new(), tocando: false, posicao: 0, duracao: 0, pode_voltar: false, pode_avancar: false, pode_mover: false }, None));

#[derive(Default)]
pub struct Agora(pub Mutex<(Musica, Option<String>)>);

pub fn iniciar(app: AppHandle) {
    thread::spawn(move || loop {
        if let Err(e) = laco(&app) { eprintln!("musica: {e}") }
        thread::sleep(Duration::from_secs(5));
    });
}

struct Escuta { sessao: Sessao, props: i64, estado: i64, tempo: i64 }

impl Escuta {
    fn nova(sessao: Sessao, tx: &mpsc::Sender<()>) -> Result<Self> {
        let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
        let props = sessao.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(()); Ok(()) }))?;
        let estado = sessao.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(()); Ok(()) }))?;
        let tempo = sessao.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = c.send(()); Ok(()) }))?;
        Ok(Self { sessao, props, estado, tempo })
    }
}
impl Drop for Escuta {
    fn drop(&mut self) {
        let _ = self.sessao.RemoveMediaPropertiesChanged(self.props);
        let _ = self.sessao.RemovePlaybackInfoChanged(self.estado);
        let _ = self.sessao.RemoveTimelinePropertiesChanged(self.tempo);
    }
}

fn laco(app: &AppHandle) -> Result<()> {
    let gerente = Gerente::RequestAsync()?.join()?;
    let (tx, rx) = mpsc::channel::<()>();
    let (a, b) = (tx.clone(), tx.clone());
    gerente.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(()); Ok(()) }))?;
    gerente.SessionsChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(()); Ok(()) }))?;
    let mut escuta: Option<Escuta> = None;
    let mut faixa = String::new();
    let mut capa_ate = Instant::now();
    loop {
        let sessao = escolher(&gerente);
        if sessao.as_ref() != escuta.as_ref().map(|e| &e.sessao) {
            escuta = match sessao.clone() { Some(s) => Escuta::nova(s, &tx).ok(), None => None };
        }
        let nova = sessao.as_ref().and_then(|s| ler(s).ok()).unwrap_or_default();
        let chave = format!("{}|{}|{}", nova.app, nova.titulo, nova.artista);
        let trocou = chave != faixa;
        if trocou {
            faixa = chave;
            // Alguns apps mandam o título antes da capa.
            capa_ate = Instant::now() + Duration::from_secs(4);
        }
        let agora = app.state::<Agora>();
        if trocou || Instant::now() < capa_ate {
            let capa = sessao.as_ref().and_then(|s| ler_capa(s).ok());
            let mut g = agora.0.lock().unwrap();
            if g.1 != capa { g.1 = capa.clone(); drop(g); { let mut t = TOCA.lock().unwrap(); t.0 += 1; t.2 = capa.clone(); } let _ = app.emit("capa", capa); }
        }
        let mudou = { let mut g = agora.0.lock().unwrap(); let m = g.0 != nova; g.0 = nova.clone(); m };
        if mudou { { let mut t = TOCA.lock().unwrap(); t.0 += 1; t.1 = nova.clone(); } let _ = app.emit("musica", nova); }
        let espera = if Instant::now() < capa_ate { 1 } else { 30 };
        let _ = rx.recv_timeout(Duration::from_secs(espera));
        thread::sleep(Duration::from_millis(60));
        while rx.try_recv().is_ok() {}
    }
}

/// Prefere quem está tocando; sem ninguém tocando, fica com a sessão atual do Windows.
fn escolher(g: &Gerente) -> Option<Sessao> {
    let tocando = |s: &Sessao| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == Estado::Playing);
    let atual = g.GetCurrentSession().ok();
    if atual.as_ref().is_some_and(tocando) { return atual }
    g.GetSessions().ok().and_then(|l| l.into_iter().find(tocando)).or(atual)
}

fn ler(s: &Sessao) -> Result<Musica> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let info = s.GetPlaybackInfo()?;
    let tocando = info.PlaybackStatus()? == Estado::Playing;
    let c = info.Controls()?;
    let t = s.GetTimelineProperties()?;
    let inicio = t.StartTime()?.Duration;
    let duracao = (t.EndTime()?.Duration - inicio) / 10_000;
    let mut posicao = (t.Position()?.Duration - inicio) / 10_000;
    if tocando { posicao += atraso_ms(t.LastUpdatedTime()?.UniversalTime, agora_ms()) }
    Ok(Musica {
        titulo: p.Title()?.to_string(),
        artista: p.Artist()?.to_string(),
        album: p.AlbumTitle().map(|x| x.to_string()).unwrap_or_default(),
        app: s.SourceAppUserModelId()?.to_string(),
        tocando,
        posicao: posicao.clamp(0, duracao.max(0)),
        duracao: duracao.max(0),
        pode_voltar: c.IsPreviousEnabled()?,
        pode_avancar: c.IsNextEnabled()?,
        pode_mover: c.IsPlaybackPositionEnabled()? && duracao > 0,
    })
}

fn agora_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

/// Quanto tempo passou desde que o app informou a posição. O relógio do Windows conta desde 1601.
fn atraso_ms(universal: i64, agora: i64) -> i64 {
    let quando = universal / 10_000 - 11_644_473_600_000;
    let d = agora - quando;
    // App que nunca informa a hora manda zero, e aí a conta daria séculos.
    if (0..12 * 3_600_000).contains(&d) { d } else { 0 }
}

fn ler_capa(s: &Sessao) -> Result<String> { ler_imagem(&s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?) }

/// O caminho de volta: do endereço `data:` para o arquivo.
pub fn bytes(capa: &str) -> Option<Vec<u8>> { base64::engine::general_purpose::STANDARD.decode(capa.split_once(",")?.1).ok() }

/// Imagem do Windows em endereço `data:`, pronta para a tela.
pub fn ler_imagem(origem: &IRandomAccessStreamReference) -> Result<String> {
    let fluxo = origem.OpenReadAsync()?.join()?;
    let tam = fluxo.Size()?.min(8 << 20) as u32;
    let leitor = DataReader::CreateDataReader(&fluxo)?;
    let lidos = leitor.LoadAsync(tam)?.join()?;
    let mut dados = vec![0u8; lidos as usize];
    leitor.ReadBytes(&mut dados)?;
    if dados.is_empty() { return Err(windows::core::Error::empty()) }
    let tipo = if dados.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else { "jpeg" };
    Ok(format!("data:image/{tipo};base64,{}", base64::engine::general_purpose::STANDARD.encode(dados)))
}

pub fn comandar(acao: &str, posicao: Option<i64>) -> Result<bool> {
    let g = Gerente::RequestAsync()?.join()?;
    let Some(s) = escolher(&g) else { return Ok(false) };
    match acao {
        "alternar" => s.TryTogglePlayPauseAsync()?.join(),
        "voltar" => s.TrySkipPreviousAsync()?.join(),
        "avancar" => s.TrySkipNextAsync()?.join(),
        "mover" => s.TryChangePlaybackPositionAsync(posicao.unwrap_or(0).max(0) * 10_000)?.join(),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn atraso_conta_so_o_que_faz_sentido() {
        let agora = 1_800_000_000_000;
        let universal = |ms: i64| (ms + 11_644_473_600_000) * 10_000;
        assert_eq!(atraso_ms(universal(agora - 2500), agora), 2500);
        assert_eq!(atraso_ms(0, agora), 0);
        assert_eq!(atraso_ms(universal(agora + 900), agora), 0);
    }
}
