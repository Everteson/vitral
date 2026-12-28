//! O navegador embutido é outro processo, e pode ser derrubado por fora: o RivaTuner, por exemplo, se injeta nele para
//! mostrar o FPS. Sem ele todas as telas somem e o Vitral continuaria vivo, invisível. Aqui ele percebe e se reabre.
use std::{process::Command, sync::OnceLock, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler};
use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK}};

const ARG: &str = "--reabrir=";
const LIMITE: u32 = 3;
static COMECO: OnceLock<Instant> = OnceLock::new();

/// Quantas vezes seguidas ele já se reabriu. Zero é quando a pessoa abriu.
pub fn tentativa() -> u32 { ler(std::env::args()) }
fn ler(args: impl Iterator<Item = String>) -> u32 { args.filter_map(|a| a.strip_prefix(ARG).and_then(|n| n.parse().ok())).next().unwrap_or(0) }
/// Quem ficou de pé por mais de um minuto recomeça a conta.
fn proxima(antes: u32, de_pe: Duration) -> u32 { if de_pe < Duration::from_secs(60) { antes + 1 } else { 1 } }

/// Basta vigiar uma janela, porque todas usam o mesmo navegador.
pub fn vigiar(j: &WebviewWindow) -> tauri::Result<()> {
    COMECO.get_or_init(Instant::now);
    let app = j.app_handle().clone();
    j.with_webview(move |w| unsafe {
        let Ok(nucleo) = w.controller().CoreWebView2() else { return };
        let caiu = ProcessFailedEventHandler::create(Box::new(move |_, a| {
            let mut tipo = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = a { a.ProcessFailedKind(&mut tipo)? }
            // O processo da placa de vídeo e os de apoio voltam sozinhos.
            if tipo == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED || tipo == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { reabrir(app.clone()) }
            Ok(())
        }));
        let mut marca = 0i64;
        if let Err(e) = nucleo.add_ProcessFailed(&caiu, &mut marca) { eprintln!("queda: {e}") }
    })
}

fn reabrir(app: AppHandle) {
    static JA: OnceLock<()> = OnceLock::new();
    if JA.set(()).is_err() { return }
    thread::spawn(move || {
        crate::acervo::guardar_abertas(&app);
        let n = proxima(tentativa(), COMECO.get().map_or(Duration::ZERO, |c| c.elapsed()));
        if n > LIMITE {
            let texto = HSTRING::from("O navegador embutido caiu várias vezes seguidas, então o Vitral vai fechar.\n\nIsso costuma ser um programa que mostra FPS por cima da tela, como o RivaTuner (MSI Afterburner). Nele, adicione msedgewebview2.exe e escolha None em Application detection level.");
            unsafe { MessageBoxW(None, &texto, w!("Vitral"), MB_OK | MB_ICONWARNING); }
        } else if let Err(e) = std::env::current_exe().and_then(|exe| Command::new(exe).arg(format!("{ARG}{n}")).spawn()) { eprintln!("queda: {e}") }
        // Fechar do jeito normal devolve os balões e o espaço reservado.
        app.exit(0);
    });
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn conta_as_quedas_seguidas() {
        let a = |v: &[&str]| ler(v.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_iter());
        assert_eq!((a(&["vitral.exe"]), a(&["vitral.exe", "--reabrir=2"]), a(&["vitral.exe", "--reabrir=x"])), (0, 2, 0));
        assert_eq!((proxima(0, Duration::from_secs(4)), proxima(2, Duration::from_secs(4)), proxima(3, Duration::from_secs(600))), (1, 3, 1));
    }
}
