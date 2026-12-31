//! O tema Camaleão: acha as cores do papel de parede da tela principal e monta com elas a paleta do Vitral.
//! As contas são em OKLCH, em que a claridade é a que o olho vê: por isso o texto continua legível com qualquer imagem.
use std::{sync::Mutex, thread, time::{Duration, SystemTime}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::{Graphics::Gdi::{GetSysColor, COLOR_BACKGROUND}, UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER}};
use crate::{acervo::icones::miniatura, config::{Config, Guardada}, mural};

pub const NOME: &str = "camaleao";
/// Tudo em `#rrggbb`.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Paleta { /** O que está ligado ou escolhido. */ destaque: String, /** O que se escreve em cima do destaque. */ no_destaque: String, /** A outra cor da imagem, para o fio da borda. */ segunda: String, texto: String, texto2: String, /** A tinta do vidro, mais clara em cima. */ alta: String, baixa: String, icone_escuro: String, icone_claro: String }

fn linear(c: u8) -> f32 { let c = c as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn em_oklab(p: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = p.map(linear);
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b).cbrt(); let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt(); let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
fn da_oklch(l: f32, c: f32, h: f32) -> [f32; 3] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3); let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3); let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z, -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z, -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z]
}
/// A cor mais viva que a tela mostra nesta claridade: tira cor, nunca muda o tom.
fn cor(l: f32, mut c: f32, h: f32) -> [u8; 3] {
    while c > 0.002 && da_oklch(l, c, h).iter().any(|v| !(-0.0005..=1.0005).contains(v)) { c *= 0.94 }
    da_oklch(l, c, h).map(|v| { let v = v.clamp(0.0, 1.0); ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8 })
}
fn hex([r, g, b]: [u8; 3]) -> String { format!("#{r:02x}{g:02x}{b:02x}") }

/// `(tom, quanta cor)` da principal e da segunda. Nada quando a imagem é cinza.
fn achar(px: &[u8]) -> Option<((f32, f32), (f32, f32))> {
    const N: usize = 36;
    let (mut peso, mut soma, mut todos) = ([0f32; N], [[0f32; 2]; N], 0f32);
    for p in px.as_chunks::<4>().0.iter().filter(|p| p[3] > 127) {
        let [l, a, b] = em_oklab([p[0], p[1], p[2]]); let c = a.hypot(b);
        todos += 1.0;
        // Quase cinza, quase preto e quase branco não têm cor que se veja.
        if c < 0.025 || !(0.12..0.98).contains(&l) { continue }
        let i = (b.atan2(a).to_degrees().rem_euclid(360.0) / 360.0 * N as f32) as usize % N;
        // O pedaço vivo chama mais o olho do que o fundo apagado, mesmo sendo menor.
        let w = c * c.sqrt() * (0.4 + l); peso[i] += w; soma[i][0] += a * w; soma[i][1] += b * w;
    }
    let junto = |i: usize| [N - 1, 0, 1].map(|d| (i + d) % N);
    let grupo = |i: usize| junto(i).iter().map(|k| peso[*k]).sum::<f32>();
    let maior = (0..N).max_by(|a, b| grupo(*a).total_cmp(&grupo(*b)))?;
    if todos == 0.0 || grupo(maior) / todos < 0.0006 { return None }
    let tom = |i: usize| { let (mut a, mut b, mut w) = (0.0, 0.0, 0.0); for k in junto(i) { a += soma[k][0]; b += soma[k][1]; w += peso[k] } let (a, b) = (a / w, b / w); (b.atan2(a).to_degrees().rem_euclid(360.0), a.hypot(b)) };
    let longe = |i: usize| { let d = i.abs_diff(maior); d.min(N - d) >= 5 };
    let outra = (0..N).filter(|i| longe(*i)).max_by(|a, b| grupo(*a).total_cmp(&grupo(*b))).filter(|i| grupo(*i) > grupo(maior) * 0.18);
    let um = tom(maior);
    Some((um, outra.map_or(um, tom)))
}
fn montar(px: &[u8]) -> Paleta {
    // Imagem cinza dá um tema de prata, com um nada de azul para não parecer desligado.
    let ((h, c), (h2, c2)) = achar(px).unwrap_or(((265.0, 0.012), (265.0, 0.012)));
    let viva = |c: f32| if c < 0.02 { c } else { (c * 1.25).clamp(0.075, 0.15) };
    let tinta = if c < 0.02 { 0.008 } else { 0.045 };
    Paleta { destaque: hex(cor(0.84, viva(c), h)), no_destaque: hex(cor(0.22, tinta, h)), segunda: hex(cor(0.86, viva(c2), h2)), texto: hex(cor(0.985, tinta * 0.15, h)), texto2: hex(cor(0.88, tinta * 0.6, h)), alta: hex(cor(0.3, tinta * 1.3, h)), baixa: hex(cor(0.17, tinta * 0.8, h)), icone_escuro: hex(cor(0.4, tinta * 1.8, h)), icone_claro: hex(cor(0.95, tinta * 0.7, h)) }
}

/// De onde tirar as cores: um arquivo que o Windows sabe mostrar em miniatura, ou a cor lisa do fundo.
#[derive(PartialEq, Clone, Debug)]
enum Fonte { Imagem(String, Option<SystemTime>), Lisa(u32) }
fn fonte(c: &Config) -> Fonte {
    let imagem = |p: String| { let q = std::fs::metadata(&p).and_then(|m| m.modified()).ok(); q.map(|_| Fonte::Imagem(p, q)) };
    // Só na tela principal; sem nada nossa nela, vale o papel de parede do Windows.
    let nosso = c.mural.telas.first().filter(|a| c.mural.ligado && !a.is_empty()).and_then(|a| imagem(mural::miniatura_de(a)));
    nosso.or_else(|| { let mut b = [0u16; 520]; unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as _), Default::default()) }.ok()?; imagem(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?])) })
        .unwrap_or_else(|| Fonte::Lisa(unsafe { GetSysColor(COLOR_BACKGROUND) }))
}
fn paleta(f: &Fonte) -> Option<Paleta> {
    Some(match f { Fonte::Imagem(p, _) => montar(miniatura(p, 128).ok()?.get(4..)?), Fonte::Lisa(c) => montar(&[*c as u8, (*c >> 8) as u8, (*c >> 16) as u8, 255]) })
}

static ATUAL: Mutex<Option<(Fonte, Paleta)>> = Mutex::new(None);
/// Relê se o papel de parede mudou. `true` quando a paleta é outra.
fn acertar(c: &Config) -> bool {
    let f = fonte(c);
    if ATUAL.lock().unwrap().as_ref().is_some_and(|a| a.0 == f) { return false }
    // Sem miniatura fica a paleta de antes, e tenta de novo na próxima volta.
    let Some(p) = paleta(&f) else { return false };
    let mut a = ATUAL.lock().unwrap(); let outra = a.as_ref().is_none_or(|a| a.1 != p); *a = Some((f, p)); outra
}
pub fn vigiar(app: AppHandle) {
    thread::spawn(move || loop {
        let c = app.state::<Guardada>().ler();
        // Só trabalha para quem usa o tema.
        if c.tema == NOME && acertar(&c) { let _ = app.emit("camaleao", ler_atual()); }
        thread::sleep(Duration::from_secs(2));
    });
}
fn ler_atual() -> Paleta { ATUAL.lock().unwrap().as_ref().map(|a| a.1.clone()).unwrap_or_else(|| montar(&[])) }
#[tauri::command(async)]
pub fn camaleao_ler(app: AppHandle) -> Paleta { acertar(&app.state::<Guardada>().ler()); ler_atual() }

#[cfg(test)]
mod testes {
    use super::*;
    fn de(h: &str) -> [u8; 3] { [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()) }
    fn luz(p: [u8; 3]) -> f32 { let [r, g, b] = p.map(linear); 0.2126 * r + 0.7152 * g + 0.0722 * b }
    fn contraste(a: &str, b: &str) -> f32 { let (a, b) = (luz(de(a)), luz(de(b))); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
    fn tom(h: &str) -> f32 { let [_, a, b] = em_oklab(de(h)); b.atan2(a).to_degrees().rem_euclid(360.0) }
    fn lisa(c: [u8; 3], n: usize) -> Vec<u8> { [c[0], c[1], c[2], 255].repeat(n) }
    #[test] fn vai_e_volta() { for p in [[255, 0, 0], [12, 200, 90], [128, 128, 128]] { let [l, a, b] = em_oklab(p); let v = cor(l, a.hypot(b), b.atan2(a).to_degrees()); assert!(v.iter().zip(p).all(|(x, y)| x.abs_diff(y) <= 2), "{p:?} {v:?}") } }
    #[test] fn le_se_com_qualquer_cor() {
        for h in 0..36 { for c in [0.02f32, 0.08, 0.2] { for l in [0.2f32, 0.5, 0.9] {
            let p = montar(&lisa(cor(l, c, h as f32 * 10.0), 50));
            // Texto na tinta do vidro, e o que se escreve em cima do destaque.
            assert!(contraste(&p.texto, &p.alta) > 9.0 && contraste(&p.texto2, &p.alta) > 6.0 && contraste(&p.destaque, &p.no_destaque) > 7.0 && contraste(&p.destaque, &p.alta) > 5.0, "{h} {c} {l} {p:?}");
        } } }
    }
    #[test] fn acha_a_cor_que_chama() {
        // Muito azul apagado e um pedaço laranja vivo: o laranja manda, e o azul é a segunda.
        let (azul, laranja) = (cor(0.35, 0.05, 260.0), cor(0.7, 0.17, 55.0)); let p = montar(&[lisa(azul, 700), lisa(laranja, 300)].concat());
        assert!((tom(&p.destaque) - 55.0).abs() < 12.0 && (tom(&p.segunda) - 260.0).abs() < 15.0, "{p:?}");
        let cinza = montar(&lisa([90, 90, 90], 100)); let [_, a, b] = em_oklab(de(&cinza.destaque)); assert!(a.hypot(b) < 0.02, "{cinza:?}");
        assert_eq!(montar(&[]), montar(&lisa([0, 0, 0], 9)), "sem imagem nenhuma não quebra");
    }
    /// As cores de arquivos de verdade: `VITRAL_CORES=pasta cargo test as_cores -- --ignored --nocapture`
    #[test] #[ignore] fn as_cores_de_verdade() {
        for d in std::fs::read_dir(std::env::var("VITRAL_CORES").unwrap()).unwrap().flatten() { let p = d.path(); let Some(a) = ["preview.jpg", "preview.gif", "preview.png"].iter().map(|n| p.join(n)).find(|a| a.exists()) else { continue }; let t = std::time::Instant::now(); if let Some(x) = paleta(&Fonte::Imagem(a.to_string_lossy().into(), None)) { println!("COR {}|{}|{}", a.display(), serde_json::to_string(&x).unwrap(), t.elapsed().as_millis()) } }
    }
}
