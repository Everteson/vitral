//! As imagens que vêm numa notificação: a foto de quem mandou e a figura grande. Muitos apps apagam o arquivo logo depois,
//! então ele é lido quando o aviso chega e fica só na memória. Só se abre arquivo de um disco deste PC: nada da rede nem da internet.
use std::{io::Read, sync::Arc};
use base64::Engine;
use windows::{core::*, Graphics::Imaging::*, Storage::Streams::{DataWriter, InMemoryRandomAccessStream}, Win32::Storage::FileSystem::GetDriveTypeW};
use crate::copiados::imagem::{self, Imagem};

const MAIOR_ARQUIVO: u64 = 16 << 20;
const MAIS_PONTOS: u64 = 64_000_000;
pub const ROSTO: (u32, u32) = (96, 96);
pub const FIGURA: (u32, u32) = (640, 480);

/// O endereço que o app escreveu, como um caminho daqui. `pacote` é a família do app da loja, para os arquivos dele.
fn caminho(src: &str, app_id: &str) -> Option<String> {
    let src = src.trim();
    let baixo = src.to_ascii_lowercase();
    let c = if let Some(r) = baixo.strip_prefix("ms-appdata:///") {
        let (qual, resto) = (r.split_once('/')?.0, src[src.len() - r.len()..].split_once('/')?.1);
        let pasta = match qual { "local" => "LocalState", "localcache" => "LocalCache", "roaming" => "RoamingState", "temp" => "TempState", _ => return None };
        let familia = app_id.split_once('!')?.0;
        if familia.is_empty() || familia.contains(['\\', '/', '.', ':']) && !familia.contains('_') { return None }
        format!("{}\\Packages\\{familia}\\{pasta}\\{}", std::env::var("LOCALAPPDATA").ok()?, abrir_escapes(resto))
    } else if baixo.starts_with("file:") { abrir_escapes(src[5..].trim_start_matches(['/', '\\'])) } else { src.to_string() };
    let c = c.replace('/', "\\");
    let b = c.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" && !c.contains("..") && !c[2..].contains(':')).then_some(c)
}
/// `%20` é um espaço. O que não faz sentido fica como está.
fn abrir_escapes(t: &str) -> String {
    let (b, mut v, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let par = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        v.push(par.unwrap_or(b[i])); i += if par.is_some() { 3 } else { 1 };
    }
    String::from_utf8(v).unwrap_or_else(|_| t.into())
}
pub fn ler(src: &str, app_id: &str, cabe: (u32, u32)) -> Option<Arc<str>> {
    let c = caminho(src, app_id)?;
    const FIXO: u32 = 3;
    if unsafe { GetDriveTypeW(&HSTRING::from(&c[..3])) } != FIXO { return None }
    let f = std::fs::File::open(&c).ok()?;
    if !f.metadata().ok().is_some_and(|m| m.is_file() && m.len() <= MAIOR_ARQUIVO) { return None }
    let mut dados = vec![];
    f.take(MAIOR_ARQUIVO).read_to_end(&mut dados).ok()?;
    let png = imagem::em_png(&decifrar(&dados, cabe).ok()?)?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)).into())
}
/// Qualquer formato que o Windows conheça, já no tamanho de mostrar.
fn decifrar(dados: &[u8], cabe: (u32, u32)) -> Result<Imagem> {
    let f = InMemoryRandomAccessStream::new()?;
    let e = DataWriter::CreateDataWriter(&f)?;
    e.WriteBytes(dados)?; e.StoreAsync()?.join()?; e.DetachStream()?; f.Seek(0)?;
    let d = BitmapDecoder::CreateAsync(&f)?.join()?;
    let (l, a) = (d.PixelWidth()?, d.PixelHeight()?);
    if l == 0 || a == 0 || l as u64 * a as u64 > MAIS_PONTOS { return Err(Error::empty()) }
    let (nl, na) = encolher((l, a), cabe);
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(nl)?; t.SetScaledHeight(na)?; t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let px = d.GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::ColorManageToSRgb)?.join()?.DetachPixelData()?.to_vec();
    // Foto deitada pela câmera sai com os lados trocados.
    let virada = d.OrientedPixelWidth()? != l;
    let (nl, na) = if virada { (na, nl) } else { (nl, na) };
    if px.len() != nl as usize * na as usize * 4 { return Err(Error::empty()) }
    Ok(Imagem { l: nl as usize, a: na as usize, px })
}
fn encolher((l, a): (u32, u32), (ml, ma): (u32, u32)) -> (u32, u32) {
    let v = (ml as f64 / l as f64).min(ma as f64 / a as f64).min(1.0);
    (((l as f64 * v).round() as u32).max(1), ((a as f64 * v).round() as u32).max(1))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_arquivo_daqui() {
        assert_eq!(caminho("file:///C:/Users/a%20b/f.png", "").as_deref(), Some("C:\\Users\\a b\\f.png"));
        assert_eq!(caminho("file:///C:%5CTemp%5Cf.png", "").as_deref(), Some("C:\\Temp\\f.png"));
        assert_eq!(caminho("C:\\Temp\\x.tmp", "").as_deref(), Some("C:\\Temp\\x.tmp"));
        assert!(caminho("ms-appdata:///local/Fotos/a.jpg", "Zap_abc!App").unwrap().ends_with("\\Packages\\Zap_abc\\LocalState\\Fotos\\a.jpg"));
        for r in ["\\\\servidor\\x.png", "file://servidor/x.png", "https://a.b/x.png", "//servidor/x.png", "C:x.png", "C:\\a\\..\\b.png", "C:\\a.png:fluxo", "ms-appdata:///local/../../x", "ms-appx:///a.png", ""] { assert_eq!(caminho(r, "Zap_abc!App"), None, "{r}") }
    }
    #[test] fn le_com_final_estranho_e_encolhe() {
        let p = std::env::temp_dir().join(format!("vitral-retrato-{}.tmp", std::process::id()));
        std::fs::write(&p, include_bytes!("../icons/128x128.png")).unwrap();
        let (r, i) = (ler(&p.to_string_lossy(), "", ROSTO), decifrar(&std::fs::read(&p).unwrap(), ROSTO).unwrap());
        std::fs::write(&p, b"nao sou imagem").unwrap(); let ruim = ler(&p.to_string_lossy(), "", ROSTO); let _ = std::fs::remove_file(&p);
        assert!(r.unwrap().starts_with("data:image/png;base64,") && (i.l, i.a) == (96, 96) && ruim.is_none() && ler(&p.to_string_lossy(), "", ROSTO).is_none());
    }
    #[test] fn cabe_sem_esticar() { assert_eq!((encolher((1920, 1080), FIGURA), encolher((40, 40), ROSTO), encolher((10, 9000), FIGURA)), ((640, 360), (40, 40), (1, 480))); }
}
