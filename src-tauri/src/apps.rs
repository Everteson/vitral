//! Apps instalados, com nome e ícone, pela pasta "Aplicativos" do Windows. Vale para programa comum e da loja.
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use base64::Engine;
use serde::{Deserialize, Serialize};
use windows::{core::*, Win32::{Foundation::{PROPERTYKEY, SIZE}, Graphics::Gdi::*, System::Com::*, UI::{Shell::*, WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO, SW_SHOWNORMAL}}}};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct App { pub id: String, pub nome: String }

unsafe fn texto(i: &IShellItem, como: SIGDN) -> Result<String> {
    let p = i.GetDisplayName(como)?;
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    Ok(s)
}

/// App que não está no menu Iniciar é conhecido pelo arquivo dele.
const ARQUIVO: &str = "exe:";
const ALVO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
const ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const DESCRICAO: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0cef7d53_fa64_11d1_a203_0000f81fedee), pid: 3 };

unsafe fn propriedade(i: &IShellItem, qual: PROPERTYKEY) -> Option<String> {
    let p = i.cast::<IShellItem2>().ok()?.GetString(&qual).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s.filter(|s| !s.is_empty())
}

struct Instalado { app: App, alvo: String }
/// Os instalados e o arquivo de cada um. Ler tudo leva meio segundo, então só refaz quando alguém procura e não acha.
fn tabela(refazer: bool) -> Arc<Vec<Instalado>> {
    static TABELA: Mutex<Option<(Instant, Arc<Vec<Instalado>>)>> = Mutex::new(None);
    let mut t = TABELA.lock().unwrap();
    if let Some((quando, v)) = &*t { if !refazer || quando.elapsed() < Duration::from_secs(120) { return v.clone() } }
    let v = Arc::new(todos().unwrap_or_default());
    *t = Some((Instant::now(), v.clone()));
    v
}
fn procurar(certo: impl Fn(&Instalado) -> bool) -> Option<App> {
    [false, true].into_iter().find_map(|r| tabela(r).iter().find(|i| certo(i)).map(|i| i.app.clone()))
}
pub fn por_id(id: &str) -> Option<App> { procurar(|i| i.app.id.eq_ignore_ascii_case(id)) }
pub fn por_alvo(exe: &str) -> Option<App> { if exe.is_empty() { None } else { let e = exe.to_lowercase(); procurar(|i| mesmo_programa(&i.alvo, &e)) } }
/// O atalho pode apontar para `Discord\Discord.exe` e o programa rodar de `Discord\app-1.0.9\Discord.exe`.
fn mesmo_programa(alvo: &str, exe: &str) -> bool {
    if alvo == exe { return true }
    let (Some((pasta, a)), Some((_, e))) = (alvo.rsplit_once('\\'), exe.rsplit_once('\\')) else { return false };
    a == e && exe.strip_prefix(pasta).is_some_and(|r| r.starts_with("\\app-") && r.matches('\\').count() == 2)
}
/// Pelo pacote da loja: o primeiro app dele.
pub fn da_loja(pacote: &str) -> Option<App> { let c = format!("{}!", pacote.to_lowercase()); tabela(false).iter().find(|i| i.app.id.to_lowercase().starts_with(&c)).map(|i| i.app.clone()) }
/// Pelo texto do botão da barra do Windows, que começa com o nome do app: "Steam fixado".
pub fn por_comeco(texto: &str) -> Option<App> { tabela(false).iter().filter(|i| texto.starts_with(&i.app.nome)).max_by_key(|i| i.app.nome.len()).map(|i| i.app.clone()) }
pub fn do_atalho(lnk: &Path) -> Option<App> {
    let i: IShellItem = unsafe { SHCreateItemFromParsingName(&HSTRING::from(lnk.as_os_str()), None) }.ok()?;
    let (id, alvo) = unsafe { (propriedade(&i, ID), propriedade(&i, ALVO)) };
    id.and_then(|i| por_id(&i)).or_else(|| alvo.and_then(|a| por_alvo(&a)))
}
/// O que a pessoa soltou no dock: atalho, programa, pasta ou arquivo. Todos abrem do jeito que o Windows abriria.
pub fn do_que_soltaram(p: &Path) -> Option<App> {
    let tipo = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let nome = p.file_stem()?.to_string_lossy().into_owned();
    if tipo == "exe" { let e = p.to_string_lossy(); return Some(por_alvo(&e).unwrap_or_else(|| do_arquivo(&e))) }
    if tipo == "lnk" { if let Some(a) = do_atalho(p) { return Some(a) } }
    Some(App { id: format!("{ARQUIVO}{}", p.to_string_lossy()), nome })
}
pub fn do_arquivo(exe: &str) -> App {
    let nome = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(exe), None).ok().and_then(|i| propriedade(&i, DESCRICAO)) };
    App { id: format!("{ARQUIVO}{exe}"), nome: nome.unwrap_or_else(|| Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "App".into())) }
}

pub fn id_do_arquivo(caminho: &str) -> String { format!("{ARQUIVO}{caminho}") }
/// Para onde o atalho aponta, seja programa ou documento.
pub fn alvo_do_atalho(lnk: &Path) -> Option<String> { unsafe { propriedade(&SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(lnk.as_os_str()), None).ok()?, ALVO) } }
/// O programa por trás do app. Os da loja não têm.
pub fn arquivo_de(id: &str) -> Option<String> {
    if let Some(c) = id.strip_prefix(ARQUIVO) { return Some(c.into()) }
    tabela(false).iter().find(|i| i.app.id == id).map(|i| i.alvo.clone()).filter(|a| a.contains(":\\"))
}
/// Vem junto na instalação, mas não é app: desinstalador, manual, página na internet.
pub fn sobra(a: &App) -> bool {
    let (nome, id) = (a.nome.to_lowercase(), a.id.to_lowercase());
    ["uninstall", "desinstalar", "remover ", "readme", "leia-me", "release notes"].iter().any(|c| nome.starts_with(c)) || nome.ends_with(" uninstall") || id.starts_with("http") || [".url", ".chm", ".html", ".htm", ".pdf", ".txt"].iter().any(|f| id.ends_with(f))
}
/// Sem as sobras. O que já foi lido vem na hora; `refazer` confere se algo foi instalado.
pub fn para_iniciar(refazer: bool) -> Vec<App> { tabela(refazer).iter().map(|i| &i.app).filter(|a| !sobra(a)).cloned().collect() }

/// Todos, em ordem alfabética.
pub fn listar() -> Result<Vec<App>> { Ok(tabela(true).iter().map(|i| i.app.clone()).collect()) }

#[cfg(test)]
pub fn instalados_para_teste() -> Vec<App> { tabela(false).iter().map(|i| i.app.clone()).collect() }
fn todos() -> Result<Vec<Instalado>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let pasta: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let itens: IEnumShellItems = pasta.BindToHandler(None, &BHID_EnumItems)?;
        let mut v = vec![];
        loop {
            let mut um = [None];
            let mut n = 0;
            if itens.Next(&mut um, Some(&mut n)).is_err() || n == 0 { break }
            let Some(i) = um[0].take() else { break };
            if let (Ok(nome), Ok(id)) = (texto(&i, SIGDN_NORMALDISPLAY), texto(&i, SIGDN_PARENTRELATIVEPARSING)) { v.push(Instalado { app: App { id, nome }, alvo: propriedade(&i, ALVO).unwrap_or_default().to_lowercase() }) }
        }
        v.push(Instalado { app: App { id: crate::pulso::APP.into(), nome: "Pulso".into() }, alvo: String::new() });
        v.sort_by_key(|a| a.app.nome.to_lowercase());
        v.dedup_by(|a, b| a.app.id == b.app.id);
        Ok(v)
    }
}

/// Para quem ainda não escolheu: os conhecidos que existem neste PC. Achou todos os que cabem, não procura mais, porque a lista toda demora.
pub fn sugerir() -> Result<Vec<App>> {
    static ACHADOS: OnceLock<Vec<App>> = OnceLock::new();
    if let Some(v) = ACHADOS.get() { return Ok(v.clone()) }
    const CONHECIDOS: [&str; 10] = ["explorador de arquivos", "file explorer", "google chrome", "visual studio code", "discord", "spotify", "steam", "microsoft edge", "firefox", "bloco de notas"];
    let todos = listar()?;
    let v: Vec<App> = CONHECIDOS.iter().filter_map(|c| todos.iter().find(|a| a.nome.to_lowercase() == *c).cloned()).take(6).collect();
    if v.len() == 6 { let _ = ACHADOS.set(v.clone()); }
    Ok(v)
}

/// O endereço que o Windows entende, para abrir e para pegar o ícone.
fn endereco(id: &str) -> HSTRING { HSTRING::from(id.strip_prefix(ARQUIVO).map(String::from).unwrap_or_else(|| format!("shell:AppsFolder\\{id}"))) }
pub fn abrir(id: &str) { if id == crate::pulso::APP { return crate::pulso::abrir() } if crate::acervo::assumir(id) { return } unsafe { ShellExecuteW(None, w!("open"), &endereco(id), None, None, SW_SHOWNORMAL); } }

static ICONES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
const GRANDE: &str = "grande:";
fn esquecer(id: &str) { if let Some(v) = ICONES.lock().unwrap().as_mut() { v.remove(id); v.remove(&format!("{GRANDE}{id}")); } }
/// PNG em endereço `data:`. Guardado, porque o Windows demora para montar cada um. O que falhou não se guarda: na partida do PC ele falha à toa.
pub fn icone(id: &str) -> Option<String> {
    // O mesmo ícone, para desenhar grande na tela. Quem não tem um desenho grande fica com o comum.
    if let Some(comum) = id.strip_prefix(GRANDE) {
        if let Some(i) = ICONES.lock().unwrap().get_or_insert_default().get(id) { return Some(i.clone()) }
        let feito = if comum.starts_with("tipo:") || comum == crate::pulso::APP || proprio(comum).is_some() { None } else { unsafe { desenhar_grande(comum) }.ok().flatten() };
        let feito = feito.or_else(|| icone(comum))?;
        ICONES.lock().unwrap().get_or_insert_default().insert(id.into(), feito.clone());
        return Some(feito)
    }
    if let Some(i) = ICONES.lock().unwrap().get_or_insert_default().get(id) { return Some(i.clone()) }
    if let Some(i) = proprio(id) { ICONES.lock().unwrap().get_or_insert_default().insert(id.into(), i.clone()); return Some(i) }
    let feito = match id.strip_prefix("tipo:") { Some(t) => crate::acervo::icones::do_tipo(t), None if id == crate::pulso::APP => Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(include_bytes!("../icons/pulso.png")))), None => unsafe { desenhar(id) }.ok() }?;
    ICONES.lock().unwrap().get_or_insert_default().insert(id.into(), feito.clone());
    Some(feito)
}

/// Os ícones que a pessoa escolheu, um PNG para cada app.
static PROPRIOS: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn guardar_icones_em(p: std::path::PathBuf) { let _ = PROPRIOS.set(p); }
/// O nome do arquivo sai do endereço do app, que pode ter barra e dois-pontos. A conta é nossa para não mudar entre versões do Rust.
fn nome_do_proprio(id: &str) -> String { format!("{:016x}.png", id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))) }
/// O `;proprio` avisa a tela para mostrar como veio, sem pintar nas cores do tema.
fn proprio(id: &str) -> Option<String> { std::fs::read(PROPRIOS.get()?.join(nome_do_proprio(id))).ok().map(|b| format!("data:image/png;proprio=1;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))) }
/// Pergunta qual imagem usar. `false` quando a pessoa desiste.
pub fn trocar_icone(id: &str) -> std::result::Result<bool, String> {
    let pasta = PROPRIOS.get().ok_or("A pasta dos ícones não abriu.")?;
    crate::vigia::adiar_foco(900);
    // A janela de escolher precisa de uma thread só dela.
    let png = std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = escolher_imagem();
        CoUninitialize();
        r.map_err(|e| format!("Essa imagem não abriu: {}", e.message()))
    }).join().map_err(|_| "A janela de escolher fechou sozinha.".to_string())??;
    let Some(png) = png else { return Ok(false) };
    let a = pasta.join(nome_do_proprio(id));
    std::fs::create_dir_all(pasta).and_then(|_| std::fs::write(&a, png)).map_err(|e| e.to_string())?;
    esquecer(id);
    Ok(true)
}
pub fn voltar_icone(id: &str) -> std::result::Result<(), String> {
    if let Some(p) = PROPRIOS.get() { match std::fs::remove_file(p.join(nome_do_proprio(id))) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()), _ => {} } }
    esquecer(id);
    Ok(())
}
unsafe fn escolher_imagem() -> Result<Option<Vec<u8>>> {
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM};
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    d.SetTitle(w!("Escolher o ícone"))?;
    d.SetClientGuid(&GUID::from_u128(0x7a1f_52c4_9b0e_4d63_a2c8_51e0_6f3b_9d12))?;
    d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Imagens, ícones e programas"), pszSpec: w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.exe;*.lnk") }])?;
    if d.Show(None).is_err() { return Ok(None) }
    imagem_em_icone(&d.GetResult()?.cast()?).map(Some)
}
/// Qualquer figura vira um quadrado de até 96 pontos, sem esticar.
unsafe fn imagem_em_icone(f: &IShellItemImageFactory) -> Result<Vec<u8>> {
    let mapa = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_RESIZETOFIT)?;
    let mut b = BITMAP::default();
    let r = if GetObjectW(mapa.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 || b.bmWidth <= 0 || b.bmHeight <= 0 { Err(Error::empty()) } else { pontos(mapa, b.bmWidth, b.bmHeight).and_then(|px| { let (q, l) = quadrado(&px, b.bmWidth as usize, b.bmHeight as usize); png_de(&q, l as u32) }) };
    let _ = DeleteObject(mapa.into());
    r
}
fn quadrado(px: &[u8], l: usize, a: usize) -> (Vec<u8>, usize) {
    let lado = l.max(a); let (x, y) = ((lado - l) / 2, (lado - a) / 2); let mut q = vec![0u8; lado * lado * 4];
    for n in 0..a { let de = ((y + n) * lado + x) * 4; q[de..de + l * 4].copy_from_slice(&px[n * l * 4..(n + 1) * l * 4]) }
    (q, lado)
}

unsafe fn desenhar(id: &str) -> Result<String> {
    const LADO: i32 = 48;
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&endereco(id), None)?;
    let mapa = f.GetImage(SIZE { cx: LADO, cy: LADO }, SIIGBF_ICONONLY)?;
    let r = em_png(mapa, LADO);
    let _ = DeleteObject(mapa.into());
    r
}

/// `None` quando o Windows só tem um pequeno e devolve ele perdido no meio do quadrado.
unsafe fn desenhar_grande(id: &str) -> Result<Option<String>> {
    const LADO: i32 = 192;
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&endereco(id), None)?;
    let mapa = f.GetImage(SIZE { cx: LADO, cy: LADO }, SIIGBF_ICONONLY)?;
    let px = pontos(mapa, LADO, LADO);
    let _ = DeleteObject(mapa.into());
    let px = px?;
    if !enche(&px, LADO as usize) { return Ok(None) }
    Ok(Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_de(&px, LADO as u32)?))))
}
/// O desenho ocupa pelo menos metade do quadrado, na largura ou na altura.
fn enche(px: &[u8], lado: usize) -> bool {
    let (mut x, mut y) = ((lado, 0), (lado, 0));
    for (n, p) in px.chunks_exact(4).enumerate() { if p[3] > 20 { let (a, b) = (n % lado, n / lado); x = (x.0.min(a), x.1.max(a)); y = (y.0.min(b), y.1.max(b)); } }
    x.1 >= x.0 && y.1 >= y.0 && (x.1 - x.0).max(y.1 - y.0) * 2 >= lado
}

/// Um ícone que outro programa tem na mão.
pub unsafe fn desenho(icone: HICON) -> Option<String> {
    let mut i = ICONINFO::default();
    GetIconInfo(icone, &mut i).ok()?;
    let mut b = BITMAP::default();
    let r = (!i.hbmColor.is_invalid() && GetObjectW(i.hbmColor.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) > 0 && b.bmWidth == b.bmHeight && (1..=256).contains(&b.bmWidth)).then(|| em_png(i.hbmColor, b.bmWidth).ok()).flatten();
    let _ = DeleteObject(i.hbmColor.into());
    let _ = DeleteObject(i.hbmMask.into());
    r
}

/// As cores de um desenho do Windows, ponto a ponto, em RGBA.
pub unsafe fn pontos(mapa: HBITMAP, largura: i32, altura: i32) -> Result<Vec<u8>> {
    let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: largura, biHeight: -altura, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (largura * altura * 4) as usize];
    let dc = CreateCompatibleDC(None);
    let linhas = GetDIBits(dc, mapa, 0, altura as u32, Some(px.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    if linhas == 0 { return Err(Error::empty()) }
    ajustar_cores(&mut px);
    Ok(px)
}
unsafe fn em_png(mapa: HBITMAP, lado: i32) -> Result<String> { Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_de(&pontos(mapa, lado, lado)?, lado as u32)?))) }
/// O ícone em pontos, para quem desenha fora da tela: vermelho, verde, azul e opacidade, e o lado do quadrado.
pub fn icone_em_pontos(id: &str) -> Option<(Vec<u8>, u32)> {
    let b = base64::engine::general_purpose::STANDARD.decode(icone(id)?.split_once("base64,")?.1).ok()?;
    let i = crate::copiados::imagem::do_png(&b)?;
    (i.l == i.a).then_some((i.px, i.l as u32))
}
fn png_de(px: &[u8], lado: u32) -> Result<Vec<u8>> {
    let mut sai = vec![];
    {
        let mut p = png::Encoder::new(&mut sai, lado, lado);
        p.set_color(png::ColorType::Rgba);
        p.set_depth(png::BitDepth::Eight);
        p.write_header().and_then(|mut w| w.write_image_data(px)).map_err(|_| Error::empty())?;
    }
    Ok(sai)
}

/// O Windows entrega BGRA já multiplicado pela transparência; PNG quer RGBA puro.
fn ajustar_cores(px: &mut [u8]) {
    // Ícone antigo vem sem transparência nenhuma: aí ele é opaco, e não invisível.
    let opaco = px.chunks_exact(4).all(|p| p[3] == 0);
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        if opaco { p[3] = 255; continue }
        let a = p[3] as u32;
        if a > 0 && a < 255 { for c in &mut p[..3] { *c = (*c as u32 * 255 / a).min(255) as u8 } }
    }
}

#[cfg(test)]
mod testes {
    #[test] fn icone_pequeno_no_meio_do_grande_nao_serve() {
        let faz = |de: usize, ate: usize| { let mut p = vec![0u8; 100 * 100 * 4]; for y in de..ate { for x in de..ate { p[(y * 100 + x) * 4 + 3] = 255 } } p };
        assert!(super::enche(&faz(5, 95), 100)); assert!(!super::enche(&faz(38, 62), 100)); assert!(!super::enche(&faz(0, 0), 100));
    }
    #[test] fn icone_escolhido_fica_inteiro_no_quadrado() {
        let (q, l) = super::quadrado(&[9u8; 4 * 2 * 4], 4, 2); assert_eq!(l, 4); assert!(q[..16].iter().all(|x| *x == 0) && q[16..48].iter().all(|x| *x == 9) && q[48..].iter().all(|x| *x == 0));
        assert_eq!(super::nome_do_proprio("a"), "af63dc4c8601ec8c.png"); assert_ne!(super::nome_do_proprio("a"), super::nome_do_proprio("b"));
    }
    #[test] fn programa_e_imagem_viram_icone() { unsafe {
        use windows::{core::*, Win32::{System::Com::*, UI::Shell::*}}; let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "\\icons\\pulso.png");
        for x in ["C:\\Windows\\notepad.exe", p] { let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(x), None).unwrap(); let b = super::imagem_em_icone(&f).unwrap(); assert!(b.starts_with(b"\x89PNG") && b.len() > 200, "{x}"); }
    } }
    #[test]
    fn programa_que_roda_da_pasta_da_versao() {
        let m = super::mesmo_programa;
        assert!(m(r"c:\d\discord.exe", r"c:\d\app-1.0.9\discord.exe") && m(r"c:\d\x.exe", r"c:\d\x.exe"));
        assert!(!m(r"c:\d\discord.exe", r"c:\d\app-1.0.9\update.exe") && !m(r"c:\d\discord.exe", r"c:\outro\app-1\discord.exe") && !m("", r"c:\d\x.exe"));
    }
    #[test]
    fn icone_que_falhou_pode_ser_pedido_de_novo() {
        let id = "vitral.app-que-nao-existe";
        assert!(super::icone(id).is_none());
        assert!(!super::ICONES.lock().unwrap().get_or_insert_default().contains_key(id));
    }
    #[test]
    fn cores_do_icone() {
        let mut p = [10, 20, 30, 255, 0, 0, 64, 128];
        super::ajustar_cores(&mut p);
        assert_eq!(p, [30, 20, 10, 255, 127, 0, 0, 128]);
        let mut sem_alfa = [1, 2, 3, 0];
        super::ajustar_cores(&mut sem_alfa);
        assert_eq!(sem_alfa, [3, 2, 1, 255]);
    }
}
