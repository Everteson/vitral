//! Temas da pessoa: uma pasta para cada um, em `temas`, ao lado das preferências. São só dados e CSS, nunca código.
//! Quem confere se um tema está certo é a tela (`src/temas/ficha.ts`).
use std::{fs, io, path::{Path, PathBuf}, thread, time::{Duration, SystemTime}};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

const GUIA: &str = include_str!("../../TEMAS.md");
const FICHA: &str = "tema.json";
const ESTILO: &str = "tema.css";
/// Cabe fonte e imagem embutidas.
const MAIOR: u64 = 4 * 1024 * 1024;

#[derive(Serialize, Debug, PartialEq)]
pub struct DaPasta { pub id: String, pub ficha: String, pub css: String, pub erro: Option<String> }

pub fn pasta(app: &AppHandle) -> tauri::Result<PathBuf> { Ok(app.path().app_config_dir()?.join("temas")) }

pub fn ler(raiz: &Path) -> Vec<DaPasta> {
    let mut v: Vec<DaPasta> = fs::read_dir(raiz).into_iter().flatten().flatten().filter(|d| d.path().is_dir()).map(|d| {
        let um = |nome: &str| -> Result<String, String> {
            let p = d.path().join(nome);
            if fs::metadata(&p).is_ok_and(|m| m.len() > MAIOR) { return Err(format!("{nome} passa de 4 MB.")) }
            fs::read_to_string(p).map_err(|e| if e.kind() == io::ErrorKind::NotFound { format!("falta o arquivo {nome}.") } else { format!("não li {nome}: {e}") })
        };
        let id = d.file_name().to_string_lossy().into_owned();
        match (um(FICHA), um(ESTILO)) {
            (Ok(ficha), Ok(css)) => DaPasta { id, ficha: ficha.trim_start_matches('\u{feff}').into(), css: css.trim_start_matches('\u{feff}').into(), erro: None },
            (Err(e), _) | (_, Err(e)) => DaPasta { id, ficha: String::new(), css: String::new(), erro: Some(e) },
        }
    }).collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// "Meu Tema Ação" vira "meu-tema-acao".
fn nome_de_pasta(nome: &str) -> String {
    let sem_acento = |c: char| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' | 'ë' => 'e', 'í' | 'î' | 'ì' | 'ï' => 'i', 'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o', 'ú' | 'û' | 'ù' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c };
    let s: String = nome.to_lowercase().chars().map(sem_acento).map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s: String = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(34).collect();
    if s.trim_matches('-').is_empty() { "tema".into() } else { s.trim_matches('-').into() }
}

/// Um tema novo nasce igual à base, com todas as variáveis à mão para mudar.
pub fn criar(raiz: &Path, nome: &str, base: &str, ficha: &serde_json::Value) -> io::Result<String> {
    let modelo = if base == "pixel" { include_str!("../../src/temas/pixel.css") } else { include_str!("../../src/temas/vidro.css") };
    let limpo = nome_de_pasta(nome);
    let id = (1..).map(|n| if n == 1 { limpo.clone() } else { format!("{limpo}-{n}") }).find(|i| !matches!(i.as_str(), "vidro" | "pixel" | crate::camaleao::NOME) && !raiz.join(i).exists()).unwrap();
    let p = raiz.join(&id);
    fs::create_dir_all(&p)?;
    guia(raiz)?;
    fs::write(p.join(ESTILO), modelo.replace(&format!("[data-base=\"{}\"]", if base == "pixel" { "pixel" } else { "vidro" }), &format!("[data-tema=\"{id}\"]")))?;
    fs::write(p.join(FICHA), serde_json::to_string_pretty(ficha)? + "\n")?;
    Ok(id)
}
const EXEMPLOS: [(&str, &str, &str); 4] = [
    ("frieren", include_str!("../../exemplos/temas/frieren/tema.json"), include_str!("../../exemplos/temas/frieren/tema.css")),
    ("matte", include_str!("../../exemplos/temas/matte/tema.json"), include_str!("../../exemplos/temas/matte/tema.css")),
    ("terminal", include_str!("../../exemplos/temas/terminal/tema.json"), include_str!("../../exemplos/temas/terminal/tema.css")),
    ("neon", include_str!("../../exemplos/temas/neon/tema.json"), include_str!("../../exemplos/temas/neon/tema.css")),
];
/// Quais exemplos esta pasta já recebeu, para o apagado não voltar e o novo chegar em quem só atualizou.
const RECEBIDOS: &str = ".exemplos";
fn exemplos(raiz: &Path) -> io::Result<()> {
    // Até a 0.6 não havia a lista: quem já tem a pasta recebeu os dois primeiros.
    let ja = if raiz.exists() { fs::read_to_string(raiz.join(RECEBIDOS)).unwrap_or_else(|_| "frieren\nmatte".into()) } else { String::new() };
    guia(raiz)?;
    for (id, ficha, css) in EXEMPLOS.iter().filter(|e| !ja.lines().any(|x| x == e.0)) {
        // Um tema da pessoa com o mesmo nome fica como está.
        if raiz.join(id).exists() { continue }
        fs::create_dir_all(raiz.join(id))?;
        fs::write(raiz.join(id).join(FICHA), ficha)?;
        fs::write(raiz.join(id).join(ESTILO), css)?;
    }
    let todos = EXEMPLOS.map(|e| e.0).join("\n");
    if ja != todos { fs::write(raiz.join(RECEBIDOS), todos)? }
    Ok(())
}
/// O guia vai junto na pasta, para quem só tem o app instalado.
pub fn guia(raiz: &Path) -> io::Result<()> { fs::create_dir_all(raiz)?; fs::write(raiz.join("TEMAS.md"), GUIA) }

/// Avisa as telas quando um arquivo de tema muda, para quem está criando ver na hora.
pub fn vigiar(app: AppHandle) {
    let Ok(raiz) = pasta(&app) else { return };
    if let Err(e) = exemplos(&raiz) { eprintln!("temas: {e}") }
    let marca = move || -> Vec<(PathBuf, Option<SystemTime>)> {
        let mut v: Vec<_> = fs::read_dir(&raiz).into_iter().flatten().flatten().filter(|d| d.path().is_dir()).flat_map(|d| [FICHA, ESTILO].map(|n| { let p = d.path().join(n); let quando = fs::metadata(&p).and_then(|m| m.modified()).ok(); (p, quando) })).collect();
        v.sort();
        v
    };
    thread::spawn(move || {
        let mut antes = marca();
        loop {
            thread::sleep(Duration::from_secs(2));
            let agora = marca();
            if agora != antes { antes = agora; let _ = app.emit("temas", ()); }
        }
    });
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn exemplos_vao_so_na_primeira_vez() {
        let p = std::env::temp_dir().join(format!("vitral-primeira-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        let nomes = || super::ler(&p).into_iter().map(|t| { assert!(t.erro.is_none(), "{}", t.id); t.id }).collect::<Vec<_>>();
        super::exemplos(&p).unwrap();
        assert_eq!(nomes(), ["frieren", "matte", "neon", "terminal"]);
        fs::remove_dir_all(p.join("frieren")).unwrap();
        super::exemplos(&p).unwrap();
        assert_eq!(nomes(), ["matte", "neon", "terminal"], "o apagado não volta");
        // Quem vem da 0.6: sem a lista, com um tema próprio no nome de um exemplo.
        for x in [".exemplos", "neon/tema.css"] { fs::remove_file(p.join(x)).unwrap() }
        fs::write(p.join("neon/tema.css"), "[data-tema=\"neon\"] { --texto: #fff }").unwrap();
        fs::remove_dir_all(p.join("terminal")).unwrap();
        super::exemplos(&p).unwrap();
        assert_eq!(nomes(), ["matte", "neon", "terminal"], "só os novos chegam");
        assert!(fs::read_to_string(p.join("neon/tema.css")).unwrap().len() < 60, "o da pessoa fica");
        fs::remove_dir_all(&p).unwrap();
    }
    #[test]
    fn cria_le_e_mostra_o_que_falta() {
        let raiz = std::env::temp_dir().join(format!("vitral-temas-{}", std::process::id()));
        let f = serde_json::json!({ "nome": "Pôr do Sol", "base": "vidro" });
        assert_eq!(criar(&raiz, "Pôr do Sol", "vidro", &f).unwrap(), "por-do-sol");
        assert_eq!(criar(&raiz, "Pôr do Sol", "pixel", &f).unwrap(), "por-do-sol-2");
        assert_eq!(criar(&raiz, "Vidro", "vidro", &f).unwrap(), "vidro-2");
        fs::create_dir_all(raiz.join("vazio")).unwrap();
        let v = ler(&raiz);
        assert_eq!(v.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["por-do-sol", "por-do-sol-2", "vazio", "vidro-2"]);
        assert!(v[0].css.contains("[data-tema=\"por-do-sol\"]") && !v[0].css.contains("data-base"));
        assert!(v[1].css.contains("[data-tema=\"por-do-sol-2\"] .mini"));
        assert_eq!(v[2].erro.as_deref(), Some("falta o arquivo tema.json."));
        assert!(raiz.join("TEMAS.md").exists());
        assert_eq!(nome_de_pasta("  !!  "), "tema");
        fs::remove_dir_all(raiz).unwrap();
    }
}
