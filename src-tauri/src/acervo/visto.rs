//! A espiada: foto, vídeo, música, PDF e texto dentro da própria janela.
//! A tela não lê o disco. Ela pede para ver um arquivo e recebe um endereço que só vale para ele (`http://acervo.localhost/<chave>`).
use std::{collections::VecDeque, fs::File, hash::{BuildHasher, Hasher, RandomState}, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::Mutex};
use serde::Serialize;
use tauri::http::{header::*, Request, Response, StatusCode};
use windows::{core::*, Win32::{Foundation::PROPERTYKEY, Globalization::*, System::Com::{CoInitializeEx, StructuredStorage::PropVariantClear, COINIT_MULTITHREADED}, UI::Shell::{PropertiesSystem::*, *}}};
use super::{caixa, casca, obra};
use crate::Resposta;

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Visto { pub tipo: &'static str, pub endereco: String, pub texto: String, /** O texto é maior do que o que veio. */ pub cortado: bool, pub tam: f64, pub data: f64 }
const TEXTO: u64 = 512 << 10;
/// Quanto vai por vez de um vídeo. O navegador pede o resto conforme toca, e pular não carrega o que ficou no meio.
const PEDACO: u64 = 2 << 20;
/// Um pedido sem faixa, como o de uma foto, vem inteiro. Maior que isso não é foto.
const INTEIRO: u64 = 300 << 20;

static VISTOS: Mutex<VecDeque<(String, PathBuf)>> = Mutex::new(VecDeque::new());
pub fn endereco(p: &Path) -> String {
    let mut v = VISTOS.lock().unwrap();
    if let Some((c, _)) = v.iter().find(|(_, q)| q == p) { return format!("http://acervo.localhost/{c}") }
    let chave = format!("{:016x}{:016x}", RandomState::new().build_hasher().finish(), RandomState::new().build_hasher().finish());
    v.push_back((chave.clone(), p.into()));
    if v.len() > 600 { v.pop_front(); }
    format!("http://acervo.localhost/{chave}")
}
fn final_de(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// (tipo na tela, tipo para o navegador)
fn qual(f: &str) -> (&'static str, &'static str) {
    match f {
        "jpg" | "jpeg" | "jfif" => ("imagem", "image/jpeg"), "png" | "apng" => ("imagem", "image/png"), "gif" => ("imagem", "image/gif"), "webp" => ("imagem", "image/webp"), "bmp" => ("imagem", "image/bmp"), "avif" => ("imagem", "image/avif"), "ico" | "cur" => ("imagem", "image/x-icon"), "svg" => ("imagem", "image/svg+xml"),
        "mp4" | "m4v" | "mov" | "3gp" => ("video", "video/mp4"), "webm" => ("video", "video/webm"), "mkv" => ("video", "video/x-matroska"), "ogv" => ("video", "video/ogg"),
        "mp3" => ("audio", "audio/mpeg"), "m4a" | "aac" => ("audio", "audio/mp4"), "flac" => ("audio", "audio/flac"), "ogg" | "opus" | "oga" => ("audio", "audio/ogg"), "wav" => ("audio", "audio/wav"),
        "pdf" => ("pdf", "application/pdf"), "ttf" => ("fonte", "font/ttf"), "otf" => ("fonte", "font/otf"), "woff" => ("fonte", "font/woff"), "woff2" => ("fonte", "font/woff2"),
        _ => ("", "application/octet-stream"),
    }
}

pub fn ver(caminho: &str) -> Resposta<Visto> {
    // De dentro de um compactado ele sai antes para uma pasta temporária.
    if let Some((a, d)) = caixa::separar(caminho).filter(|(_, d)| !d.is_empty()) {
        return match caixa::tamanho_de(&a, &d) { None => Ok(Visto { tipo: "pasta", ..Default::default() }), Some(t) if t > INTEIRO => Err("É grande demais para espiar daqui. Extraia antes.".into()), Some(_) => ver(&caixa::trazer(vec![caminho.into()], false)?[0]) };
    }
    let p = Path::new(caminho);
    let i = obra::olhar(p).map_err(|e| super::pasta::motivo(&e))?;
    let base = Visto { tam: i.tam as f64, data: (i.data as f64 / 1e4) - 11_644_473_600_000.0, ..Default::default() };
    if i.pasta() { return Ok(Visto { tipo: "pasta", ..base }) }
    if caixa::e_caixa(p) { return Ok(Visto { tipo: "caixa", texto: caixa::resumo(p)?, ..base }) }
    let (tipo, _) = qual(&final_de(p));
    if !tipo.is_empty() { return Ok(Visto { tipo, endereco: endereco(p), ..base }) }
    // Sem tipo conhecido: se parece texto, é texto. Senão, a miniatura que o Windows souber fazer.
    let mut f = File::open(obra::l(p).to_os_string()).map_err(|e| super::pasta::motivo(&e.into()))?;
    let mut b = vec![];
    (&mut f).take(TEXTO).read_to_end(&mut b).map_err(|e| e.to_string())?;
    match em_texto(&b) { Some(texto) => Ok(Visto { tipo: "texto", texto, cortado: i.tam > TEXTO, ..base }), None => Ok(Visto { tipo: "miniatura", ..base }) }
}
/// Bytes soltos no começo querem dizer que não é texto. Quem não é UTF-8 costuma ser arquivo antigo do Windows.
fn em_texto(b: &[u8]) -> Option<String> {
    let par = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    if b.starts_with(&[0xff, 0xfe]) { return Some(par(u16::from_le_bytes)) }
    if b.starts_with(&[0xfe, 0xff]) { return Some(par(u16::from_be_bytes)) }
    if b[..b.len().min(8192)].iter().any(|c| *c < 9 || (14..27).contains(c) || (28..32).contains(c)) { return None }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(t) => Some(t.into()),
        // O corte pode ter caído no meio de uma letra.
        Err(e) if e.valid_up_to() + 4 > b.len() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into()),
        Err(_) => unsafe { let mut v = vec![0u16; b.len()]; let n = MultiByteToWideChar(1252, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut v)); Some(String::from_utf16_lossy(&v[..n as usize])) },
    }
}

pub fn nada() -> Response<Vec<u8>> { Response::builder().status(StatusCode::NOT_FOUND).body(vec![]).unwrap() }
/// Entrega o arquivo ao navegador, inteiro ou na faixa que ele pediu.
pub fn atender(pedido: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let nada = |s: StatusCode| Response::builder().status(s).body(vec![]).unwrap();
    let chave = pedido.uri().path().trim_matches('/');
    let Some(p) = VISTOS.lock().unwrap().iter().find(|(c, _)| c == chave).map(|(_, p)| p.clone()) else { return nada(StatusCode::NOT_FOUND) };
    let (Ok(mut f), tipo) = (File::open(obra::l(&p).to_os_string()), qual(&final_de(&p)).1) else { return nada(StatusCode::NOT_FOUND) };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let r = Response::builder().header(CONTENT_TYPE, tipo).header(ACCEPT_RANGES, "bytes").header(CACHE_CONTROL, "no-store").header("X-Content-Type-Options", "nosniff")
        // Letra só carrega com esta licença. Sem a chave do arquivo ela não serve para nada.
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    let mut b = vec![];
    match pedido.headers().get(RANGE).and_then(|v| v.to_str().ok()).map(|v| faixa(v, total)) {
        None if total <= INTEIRO => match f.read_to_end(&mut b) { Ok(_) => r.body(b).unwrap(), Err(_) => nada(StatusCode::INTERNAL_SERVER_ERROR) },
        None => nada(StatusCode::PAYLOAD_TOO_LARGE),
        Some(None) => Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE).header(CONTENT_RANGE, format!("bytes */{total}")).body(vec![]).unwrap(),
        Some(Some((de, ate))) => {
            if f.seek(SeekFrom::Start(de)).and_then(|_| f.take(ate - de + 1).read_to_end(&mut b)).is_err() || b.is_empty() { return nada(StatusCode::INTERNAL_SERVER_ERROR) }
            r.status(StatusCode::PARTIAL_CONTENT).header(CONTENT_RANGE, format!("bytes {de}-{}/{total}", de + b.len() as u64 - 1)).body(b).unwrap()
        }
    }
}
/// "bytes=100-" ou "bytes=-500". Nada quer dizer que a faixa não existe no arquivo.
fn faixa(v: &str, total: u64) -> Option<(u64, u64)> {
    let (a, b) = v.strip_prefix("bytes=")?.split(',').next()?.trim().split_once('-')?;
    let (de, ate) = match (a.parse::<u64>().ok(), b.parse::<u64>().ok()) { (Some(a), Some(b)) => (a, b), (Some(a), None) => (a, total), (None, Some(b)) => (total.saturating_sub(b), total), _ => return None };
    let ate = ate.min(total.checked_sub(1)?).min(de.saturating_add(PEDACO - 1));
    (de <= ate).then_some((de, ate))
}

/// O que o Windows sabe do arquivo, já com o nome de cada coisa em português: duração, artista, dimensões, câmera.
pub fn detalhes(caminho: &str) -> Vec<(String, String)> {
    const QUAIS: [PCWSTR; 16] = [w!("System.Title"), w!("System.Music.Artist"), w!("System.Music.AlbumTitle"), w!("System.Media.Year"), w!("System.Media.Duration"), w!("System.Audio.EncodingBitrate"), w!("System.Image.Dimensions"), w!("System.Video.FrameWidth"), w!("System.Video.FrameHeight"), w!("System.Video.FrameRate"), w!("System.Photo.DateTaken"), w!("System.Photo.CameraModel"), w!("System.Author"), w!("System.Document.PageCount"), w!("System.FileVersion"), w!("System.Company")];
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(i) = casca::item(Path::new(caminho)).and_then(|i| i.cast::<IShellItem2>()) else { return vec![] };
        QUAIS.iter().filter_map(|q| {
            let mut k = PROPERTYKEY::default();
            PSGetPropertyKeyFromName(*q, &mut k).ok()?;
            let mut v = i.GetProperty(&k).ok()?;
            let texto = casca::texto(PSFormatForDisplayAlloc(&k, &v, PDFF_DEFAULT));
            let _ = PropVariantClear(&mut v);
            let mut d: Option<IPropertyDescription> = None;
            let nome = PSGetPropertyDescription(&k, &IPropertyDescription::IID, &mut d as *mut _ as _).ok().and(d).and_then(|d| casca::texto(d.GetDisplayName()))?;
            // O Windows põe marcas invisíveis de direção no meio dos números.
            let texto: String = texto?.chars().filter(|c| !matches!(*c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect();
            (!texto.trim().is_empty()).then_some((nome, texto))
        }).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn faixas() { for (v, t, quer) in [("bytes=0-", 10, Some((0, 9))), ("bytes=3-5", 10, Some((3, 5))), ("bytes=-4", 10, Some((6, 9))), ("bytes=8-99", 10, Some((8, 9))), ("bytes=10-", 10, None), ("bytes=0-", 0, None), ("bytes=5-2", 10, None), ("x", 10, None), ("bytes=0-", PEDACO * 3, Some((0, PEDACO - 1)))] { assert_eq!(faixa(v, t), quer, "{v}") } }
    #[test] fn textos() {
        assert_eq!(em_texto("ação".as_bytes()).as_deref(), Some("ação")); assert_eq!(em_texto(&[0xef, 0xbb, 0xbf, b'a']).as_deref(), Some("a")); assert_eq!(em_texto(&[0xff, 0xfe, b'a', 0, 0xe7, 0]).as_deref(), Some("aç")); assert_eq!(em_texto(&[b'a', 0xe7, 0xe3, b'o', b' ', b' ', b' ']).as_deref(), Some("ação   ")); assert_eq!(em_texto(&[1, 2, 3, 0, 0]), None); assert_eq!(em_texto(b""), Some(String::new())); assert_eq!(em_texto(&"aç".as_bytes()[..2]).as_deref(), Some("a"));
    }
    #[test] fn so_entrega_o_que_foi_pedido() {
        let p = std::env::temp_dir().join(format!("vitral-visto-{}.mp3", std::process::id())); std::fs::write(&p, b"0123456789").unwrap(); let v = ver(p.to_str().unwrap()).unwrap(); assert_eq!((v.tipo, v.tam), ("audio", 10.0));
        let pede = |u: &str, r: Option<&str>| { let mut q = Request::builder().uri(u); if let Some(r) = r { q = q.header(RANGE, r) } let r = atender(&q.body(vec![]).unwrap()); (r.status().as_u16(), r.headers().get(CONTENT_RANGE).map(|v| v.to_str().unwrap().to_string()), String::from_utf8(r.into_body()).unwrap()) };
        assert_eq!(pede(&v.endereco, None), (200, None, "0123456789".into())); assert_eq!(pede(&v.endereco, Some("bytes=2-4")), (206, Some("bytes 2-4/10".into()), "234".into())); assert_eq!(pede(&v.endereco, Some("bytes=50-")).0, 416);
        for u in ["http://acervo.localhost/", "http://acervo.localhost/C:/Windows/win.ini", "http://acervo.localhost/../x"] { assert_eq!(pede(u, None).0, 404, "{u}") } std::fs::remove_file(p).unwrap();
    }
    #[test] fn detalhes_de_uma_imagem() { let p = std::env::current_dir().unwrap().join("icons\\128x128.png"); let d = detalhes(p.to_str().unwrap()); assert!(d.iter().any(|(_, v)| v.contains("128")), "{d:?}") }
}
