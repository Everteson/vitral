//! O que cada tipo de arquivo mostra: ícone, nome do tipo e miniatura.
use std::collections::HashMap;
use windows::{core::*, Win32::{Foundation::SIZE, Graphics::Gdi::*, Storage::FileSystem::*, System::Com::*, UI::{Controls::{IImageList, ILD_TRANSPARENT}, Shell::*, WindowsAndMessaging::DestroyIcon}}};
use crate::apps;

/// "pasta", ou a terminação com o ponto: ".pdf". Não toca no disco, então serve para a lista inteira.
fn pergunta(tipo: &str, o_que: SHGFI_FLAGS) -> Option<SHFILEINFOW> {
    let (nome, atr) = if tipo == "pasta" { ("pasta".into(), FILE_ATTRIBUTE_DIRECTORY) } else { (format!("arquivo{tipo}"), FILE_ATTRIBUTE_NORMAL) };
    let mut i = SHFILEINFOW::default();
    let r = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); SHGetFileInfoW(&HSTRING::from(nome), atr, Some(&mut i), size_of::<SHFILEINFOW>() as u32, o_que | SHGFI_USEFILEATTRIBUTES) };
    (r != 0).then_some(i)
}
pub fn do_tipo(tipo: &str) -> Option<String> {
    let i = pergunta(tipo, SHGFI_SYSICONINDEX)?;
    unsafe {
        let icone = SHGetImageList::<IImageList>(SHIL_EXTRALARGE as i32).ok()?.GetIcon(i.iIcon, ILD_TRANSPARENT.0).ok()?;
        let d = apps::desenho(icone);
        let _ = DestroyIcon(icone);
        d
    }
}
/// "Documento do Adobe Acrobat", "Imagem PNG", como o Windows chama.
pub fn tipos(finais: Vec<String>) -> HashMap<String, String> {
    finais.into_iter().map(|f| {
        let nome = pergunta(&f, SHGFI_TYPENAME).map(|i| String::from_utf16_lossy(&i.szTypeName[..i.szTypeName.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|s| !s.is_empty());
        (f, nome.unwrap_or_else(|| "Arquivo".into()))
    }).collect()
}

/// A miniatura que o Windows faz e guarda: largura e altura (u16) e as cores, ponto a ponto.
pub fn miniatura(caminho: &str, lado: i32) -> Result<Vec<u8>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(caminho), None)?;
        let mapa = f.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_THUMBNAILONLY)?;
        let mut b = BITMAP::default();
        GetObjectW(mapa.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
        let r = if (1..=1024).contains(&b.bmWidth) && (1..=1024).contains(&b.bmHeight) { apps::pontos(mapa, b.bmWidth, b.bmHeight) } else { Err(Error::empty()) };
        let _ = DeleteObject(mapa.into());
        let mut v = [(b.bmWidth as u16).to_le_bytes(), (b.bmHeight as u16).to_le_bytes()].concat();
        v.extend(r?);
        Ok(v)
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn tipo_sem_arquivo_nenhum() {
        for t in ["pasta", ".txt", ".final-que-ninguem-tem", ""] { assert!(super::do_tipo(t).is_some_and(|i| i.starts_with("data:image/png;base64,")), "{t}") }
        let n = super::tipos(vec![".txt".into(), ".exe".into(), "pasta".into()]);
        assert!(n.values().all(|v| v.len() > 3) && n[".txt"] != n[".exe"], "{n:?}");
    }
    #[test]
    fn miniatura_de_uma_imagem() {
        let p = std::env::temp_dir().join(format!("vitral-mini-{}.png", std::process::id()));
        std::fs::write(&p, include_bytes!("../../icons/128x128.png")).unwrap();
        let v = super::miniatura(&p.to_string_lossy(), 96).unwrap();
        let (l, a) = (u16::from_le_bytes([v[0], v[1]]) as usize, u16::from_le_bytes([v[2], v[3]]) as usize);
        assert!(l > 0 && l <= 96 && v.len() == 4 + l * a * 4, "{l}x{a} {}", v.len());
        std::fs::remove_file(p).unwrap();
        assert!(super::miniatura("C:\\nao-existe.png", 96).is_err());
    }
}
