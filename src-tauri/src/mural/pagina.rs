//! Uma página da web atrás dos ícones. Ela roda num navegador embutido só dela, longe das telas do Vitral: enxerga a própria pasta e mais nada.
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc, sync::{atomic::Ordering::Relaxed, OnceLock}, time::{Duration, Instant}};
use serde_json::{json, Value};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{core::*, Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};
use windows::core::{Error, Result};
use super::{ajuste::css, opcoes::Escolhas, tocador::{a_toa, janela, na_area, tampada, Controle, Pedido, Ritmo}};

/// Onde os navegadores das páginas guardam o que é deles.
pub static PASTA: OnceLock<PathBuf> = OnceLock::new();
pub fn e_pagina(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")) }
fn falha(t: &str) -> Error { Error::new(E_FAIL, t) }

/// A pasta do projeto, que pode estar acima da página. Sem projeto, é a da própria página.
pub fn raiz(arquivo: &Path) -> &Path { arquivo.ancestors().skip(1).take(3).find(|d| d.join("project.json").is_file()).unwrap_or_else(|| arquivo.parent().unwrap_or(arquivo)) }
/// As opções prontas para a página: com valor, e com os arquivos da pessoa onde ela alcança.
fn opcoes(raiz: &Path, escolhas: &Escolhas, dela: &Path) -> Value {
    let v = super::opcoes::juntas(&super::opcoes::projeto(raiz), escolhas);
    // Sem valor é só um texto da tela de opções.
    v.as_object().into_iter().flatten().filter(|(_, x)| x.get("value").is_some_and(|x| !x.is_null()) || x["type"] == "file").map(|(n, x)| {
        let mut x = x.clone();
        if x["value"].is_null() { x["value"] = json!("") }
        if x["type"] == "file" { if let Some(a) = x["value"].as_str().map(PathBuf::from).filter(|a| a.is_absolute()) { x["value"] = json!(emprestar(&a, dela).map_or(String::new(), |n| format!("VITRAL/{n}"))) } }
        (n.clone(), x)
    }).collect::<serde_json::Map<_, _>>().into()
}
/// Só este arquivo vai para a pasta que a página enxerga, e não os vizinhos dele.
fn emprestar(a: &Path, dela: &Path) -> Option<String> {
    let nome = format!("{:016x}.{}", conta(&a.to_string_lossy()), a.extension()?.to_string_lossy().to_lowercase());
    let para = dela.join(&nome);
    std::fs::create_dir_all(dela).ok()?;
    let _ = std::fs::remove_file(&para);
    // No mesmo disco é só outro nome para ele, sem ocupar mais espaço.
    std::fs::hard_link(a, &para).or_else(|_| std::fs::copy(a, &para).map(|_| ())).ok()?;
    Some(nome)
}
fn conta(t: &str) -> u64 { t.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }
/// Cada página tem o seu endereço, para uma não ler o que a outra guardou.
fn casa(raiz: &Path) -> String { format!("p{:016x}.mural.example", conta(&raiz.to_string_lossy())) }
fn endereco(casa: &str, raiz: &Path, arquivo: &Path) -> String {
    let resto = arquivo.strip_prefix(raiz).unwrap_or(arquivo).to_string_lossy().replace('\\', "/");
    let certo: String = resto.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("https://{casa}/{certo}")
}

struct Pagina { c: ICoreWebView2Controller, w: ICoreWebView2, /** O que ela pediu ou o que deu errado. */ recados: Rc<RefCell<Vec<Recado>>>, /** Onde ficam os arquivos que a pessoa escolheu para ela. */ dela: PathBuf, opcoes: RefCell<Value> }
#[derive(Debug, PartialEq)]
enum Recado { Abriu, NaoAbriu, Caiu, Som, Musica }
impl Drop for Pagina { fn drop(&mut self) { unsafe { let _ = self.c.Close(); } } }
impl Pagina {
    unsafe fn abrir(j: HWND, p: &Pedido) -> Result<Self> {
        let (raiz, l, a) = (raiz(&p.arquivo), p.area.right - p.area.left, p.area.bottom - p.area.top);
        let casa = casa(raiz);
        let pasta = PASTA.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("Vitral paginas"));
        let dela = pasta.join("arquivos").join(casa.split('.').next().unwrap_or_default());
        let guarda = pasta.join(if p.internet { "com internet" } else { "sem internet" });
        let ops = CoreWebView2EnvironmentOptions::default();
        // Sem internet nenhum nome existe, então também não há por onde a página mandar nada.
        let mut args = format!("--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion --disable-background-timer-throttling{}", if p.internet { "" } else { " --host-resolver-rules=\"MAP * ~NOTFOUND\"" });
        if cfg!(debug_assertions) { if let Ok(n) = std::env::var("PORTA_PAGINA") { args += &format!(" --remote-debugging-port={n}") } }
        ops.set_additional_browser_arguments(args);
        let ops: ICoreWebView2EnvironmentOptions = ops.into();
        let (manda, recebe) = std::sync::mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |h| CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &HSTRING::from(guarda.as_os_str()), &ops, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |r, e| { r?; let _ = manda.send(e); Ok(()) })).map_err(|_| falha("O navegador embutido do Windows não abriu."))?;
        let e: ICoreWebView2Environment = recebe.recv().ok().flatten().ok_or(E_FAIL)?;
        let (manda, recebe) = std::sync::mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |h| e.CreateCoreWebView2Controller(j, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |r, c| { r?; let _ = manda.send(c); Ok(()) })).map_err(|_| falha("O navegador embutido do Windows não abriu."))?;
        let c: ICoreWebView2Controller = recebe.recv().ok().flatten().ok_or(E_FAIL)?;
        let w = c.CoreWebView2()?;
        let _ = std::fs::create_dir_all(&dela);
        let prontas = opcoes(raiz, &p.opcoes, &dela);
        let eu = Self { c, w, recados: Default::default(), dela, opcoes: RefCell::new(prontas.clone()) };
        let (c, w) = (&eu.c, &eu.w);
        // Um ponto da página é um ponto da tela, como o autor viu.
        let c3: ICoreWebView2Controller3 = c.cast()?;
        c3.SetShouldDetectMonitorScaleChanges(false)?;
        c3.SetRasterizationScale(1.0)?;
        c3.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;
        c.SetBounds(RECT { left: 0, top: 0, right: l, bottom: a })?;

        let s = w.Settings()?;
        s.SetAreDevToolsEnabled(false)?;
        s.SetAreDefaultContextMenusEnabled(false)?;
        s.SetAreDefaultScriptDialogsEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsStatusBarEnabled(false)?;
        s.SetIsZoomControlEnabled(false)?;
        let _ = s.cast::<ICoreWebView2Settings3>().and_then(|s| s.SetAreBrowserAcceleratorKeysEnabled(false));
        let _ = s.cast::<ICoreWebView2Settings4>().and_then(|s| { s.SetIsPasswordAutosaveEnabled(false)?; s.SetIsGeneralAutofillEnabled(false) });
        w.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(&HSTRING::from(&casa), &HSTRING::from(raiz.as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)?;
        w.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(&HSTRING::from(format!("dela-{casa}")), &HSTRING::from(eu.dela.as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW)?;
        w.cast::<ICoreWebView2_8>()?.SetIsMuted(p.volume <= 0.0)?;

        // Não sai da pasta, não abre janela, não baixa e não pede câmera, microfone nem local.
        let mut m = 0i64;
        let inicio = format!("https://{casa}/");
        w.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, a| { if let Some(a) = a { let mut u = PWSTR::null(); a.Uri(&mut u)?; if !take_pwstr(u).starts_with(&inicio) { a.SetCancel(true)? } } Ok(()) })), &mut m)?;
        w.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetHandled(true)? } Ok(()) })), &mut m)?;
        w.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? } Ok(()) })), &mut m)?;
        w.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetCancel(true)?; a.SetHandled(true)? } Ok(()) })), &mut m)?;
        let r = eu.recados.clone();
        w.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, a| {
            let mut t = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = a { a.ProcessFailedKind(&mut t)? }
            if matches!(t, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED) { r.borrow_mut().push(Recado::Caiu) }
            Ok(())
        })), &mut m)?;
        let r = eu.recados.clone();
        w.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, a| { let mut ok = BOOL(0); if let Some(a) = a { a.IsSuccess(&mut ok)? } r.borrow_mut().push(if ok.as_bool() { Recado::Abriu } else { Recado::NaoAbriu }); Ok(()) })), &mut m)?;
        let r = eu.recados.clone();
        w.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
            let mut t = PWSTR::null();
            // A página fala o que quiser; só estas duas palavras valem.
            if let Some(a) = a { if a.TryGetWebMessageAsString(&mut t).is_ok() { match take_pwstr(t).as_str() { "som" => r.borrow_mut().push(Recado::Som), "musica" => r.borrow_mut().push(Recado::Musica), _ => {} } } }
            Ok(())
        })), &mut m)?;

        let dados = json!({ "quadros": p.quadros.clamp(5, 120), "volume": p.volume.clamp(0.0, 1.0) * p.ajuste.volume / 100.0, "ajuste": css(&p.ajuste, (l, a)), "opcoes": prontas, "arquivos": format!("https://dela-{casa}/") });
        let codigo = HSTRING::from(format!("(DADOS => {{{}}})({dados})", include_str!("pagina.js")));
        // Só navega depois que o Windows confirmar, senão a página abriria sem as funções.
        let w2 = w.clone();
        AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(Box::new(move |h| w2.AddScriptToExecuteOnDocumentCreated(&codigo, &h).map_err(webview2_com::Error::WindowsError)), Box::new(|r, _| r)).map_err(|_| E_FAIL)?;
        w.Navigate(&HSTRING::from(endereco(&casa, raiz, &p.arquivo)))?;
        c.SetIsVisible(true)?;
        Ok(eu)
    }
    unsafe fn mandar(&self, v: Value) { let _ = self.w.PostWebMessageAsJson(&HSTRING::from(v.to_string())); }
    /// Só o que mudou vai para a página, como o Wallpaper Engine faz.
    unsafe fn mudar(&self, raiz: &Path, escolhas: &Escolhas) {
        let (novas, mut v) = (opcoes(raiz, escolhas, &self.dela), self.opcoes.borrow_mut());
        let mudou: serde_json::Map<_, _> = novas.as_object().into_iter().flatten().filter(|(n, x)| v.get(n.as_str()) != Some(x)).map(|(n, x)| (n.clone(), x.clone())).collect();
        if !mudou.is_empty() { self.mandar(json!({ "opcoes": mudou })) }
        *v = novas;
    }
    unsafe fn ordem(&self, nome: PCWSTR, v: Value) { let _ = self.w.CallDevToolsProtocolMethod(nome, &HSTRING::from(v.to_string()), None); }
    unsafe fn pausar(&self, sim: bool) {
        // Congelada, ela para também os relógios e as figuras animadas, e fica com a última imagem.
        // Descongelada, ela ainda se acha escondida e não desenha: fingir que tem o foco acorda ela. Fingindo, ela não congela.
        let (foco, vida) = (|v: bool| self.ordem(w!("Emulation.setFocusEmulationEnabled"), json!({ "enabled": v })), |v: &str| self.ordem(w!("Page.setWebLifecycleState"), json!({ "state": v })));
        if sim { self.mandar(json!({ "parar": true })); foco(false); vida("frozen") } else { vida("active"); foco(true); self.mandar(json!({ "parar": false })) }
    }
}
/// O mouse está sobre a área de trabalho, e não numa janela?
pub unsafe fn rodar(p: &Pedido, k: &Controle) -> Result<()> {
    if !p.arquivo.is_file() { return Err(falha("O arquivo não existe mais.")) }
    let j = janela(p)?;
    let g = Pagina::abrir(j.0, p)?;
    let nome = format!("mural-{}-{}", p.area.left, p.area.top);
    struct Ouve(String); impl Drop for Ouve { fn drop(&mut self) { crate::onda::ligar(&self.0, false) } }
    let (nome, mut ouve, mut quer_musica) = (Ouve(nome), false, false);
    let mut musica = u64::MAX;
    let (mut olhou, mut parado, mut mostrou, comeco) = (Instant::now(), false, false, Instant::now());
    let (mut mouse, mut apertado) = (POINT { x: i32::MIN, y: 0 }, false);
    let mut ritmo = Ritmo::novo(p.quadros)?;
    while !k.parar.load(Relaxed) {
        if !IsWindow(Some(j.0)).as_bool() { std::mem::forget(j); return Err(Error::new(E_ABORT, "")) }
        for r in std::mem::take(&mut *g.recados.borrow_mut()) { match r {
            Recado::Abriu if !mostrou => { mostrou = true; olhou = Instant::now(); SetWindowPos(j.0, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?; k.pronto.store(true, Relaxed) }
            Recado::NaoAbriu if !mostrou => return Err(falha("Esta página não abriu.")),
            Recado::Caiu => return Err(falha("O navegador embutido caiu.")),
            Recado::Som => { ouve = true; if !parado { crate::onda::ligar(&nome.0, true) } }
            Recado::Musica => { quer_musica = true; musica = u64::MAX }
            _ => {}
        } }
        if !mostrou && comeco.elapsed() > Duration::from_secs(20) { return Err(falha("Esta página não abriu a tempo.")) }
        if olhou.elapsed() > Duration::from_millis(500) {
            olhou = Instant::now();
            let agora = mostrou && (a_toa() || p.pausar != "nunca" && tampada(p.area, p.util, p.pausar == "cheia"));
            if agora != parado { parado = agora; k.parado.store(parado, Relaxed); g.pausar(parado); if ouve { crate::onda::ligar(&nome.0, !parado) } }
        }
        if mostrou { if let Some(o) = k.opcoes.lock().unwrap().take() { g.mudar(raiz(&p.arquivo), &o) } }
        if mostrou { if let Some(a) = k.ajuste.lock().unwrap().take() { g.mandar(json!({ "volume": p.volume.clamp(0.0, 1.0) * a.volume / 100.0, "ajuste": css(&a, (p.area.right - p.area.left, p.area.bottom - p.area.top)) })) } }
        if mostrou && !parado {
            if ouve {
                let o = crate::onda::AGORA.lock().unwrap().clone();
                let um: Vec<f32> = (0..64).map(|i| if o.is_empty() { 0.0 } else { (o[i * o.len() / 64] * 1000.0).round() / 1000.0 }).collect();
                let dois = [um.clone(), um].concat();
                g.mandar(json!({ "som": dois }));
            }
            if quer_musica {
                let t = crate::musica::TOCA.lock().unwrap();
                if t.0 != musica {
                    let (n, m, capa) = (t.0, t.1.clone(), t.2.clone());
                    drop(t);
                    musica = n;
                    g.mandar(json!({ "musica": { "titulo": m.titulo, "artista": m.artista, "album": m.album, "estado": if m.tocando { 1 } else if m.titulo.is_empty() { 0 } else { 2 }, "posicao": m.posicao / 1000, "duracao": m.duracao / 1000, "capa": capa } }));
                }
            }
            let mut o = POINT::default();
            if GetCursorPos(&mut o).is_ok() && o.x >= p.area.left && o.x < p.area.right && o.y >= p.area.top && o.y < p.area.bottom {
                let (x, y, baixo) = (o.x - p.area.left, o.y - p.area.top, GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0);
                let evento = |t: &str, n: i32| g.ordem(w!("Input.dispatchMouseEvent"), json!({ "type": t, "x": x, "y": y, "button": if n > 0 || t == "mouseReleased" { "left" } else { "none" }, "buttons": n, "clickCount": if t == "mouseMoved" { 0 } else { 1 } }));
                if o != mouse { mouse = o; evento("mouseMoved", apertado as i32) }
                // O clique vale também para o ícone que estiver ali: são duas coisas atrás do mesmo mouse.
                if baixo && !apertado && na_area(o) { apertado = true; evento("mousePressed", 1) } else if !baixo && apertado { apertado = false; evento("mouseReleased", 0) }
            }
        }
        ritmo.esperar(parado)?;
    }
    drop(g);
    Ok(())
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn endereco_e_opcoes() {
        let d = std::env::temp_dir().join(format!("vitral-pagina-{}", std::process::id()));
        std::fs::create_dir_all(d.join("dist")).unwrap();
        std::fs::write(d.join("project.json"), "\u{FEFF}{\"general\":{\"properties\":{\"cor\":{\"type\":\"color\",\"value\":\"0 0 0\"},\"dica\":{\"text\":\"oi\"},\"foto\":{\"type\":\"file\"}}}}").unwrap();
        let a = d.join("dist").join("a b#é.html");
        assert_eq!(raiz(&a), d);
        assert!(endereco("x.example", &d, &a) == "https://x.example/dist/a%20b%23%C3%A9.html");
        let mut e = Escolhas::new(); e.insert("foto".into(), json!(d.join("project.json"))); e.insert("cor".into(), json!("1 0 0"));
        let com = opcoes(&d, &e, &d.join("dela"));
        let n = com["foto"]["value"].as_str().unwrap().strip_prefix("VITRAL/").unwrap();
        assert!(com["cor"]["value"] == "1 0 0" && n.ends_with(".json") && d.join("dela").join(n).is_file());
        let o = opcoes(&d, &Escolhas::new(), &d.join("dela"));
        assert!(o["cor"]["value"] == "0 0 0" && o.get("dica").is_none() && o["foto"]["value"] == "", "{o}");
        assert!(casa(&d) != casa(&d.join("dist")) && e_pagina(&a) && !e_pagina(Path::new("a.pkg")));
        std::fs::remove_dir_all(d).unwrap();
    }
}
