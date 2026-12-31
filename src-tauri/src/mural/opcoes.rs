//! O que o autor deixou a pessoa mudar em cada papel de parede: ler do projeto, juntar com as escolhas dela, e mostrar na tela.
use std::path::Path;
use serde::Serialize;
use serde_json::{json, Map, Value};

pub type Escolhas = Map<String, Value>;
#[derive(Serialize, Debug)]
pub struct Escolha { nome: String, valor: Value }
#[derive(Serialize, Debug)]
pub struct Opcao { nome: String, texto: String, /** "bool", "slider", "combo", "color", "textinput", "file", "imagem", "atalho" ou "group". */ tipo: String, valor: Value, padrao: Value, min: f64, max: f64, passo: f64, escolhas: Vec<Escolha>, /** Quando ela aparece, na escrita do autor. */ condicao: String }

pub fn projeto(raiz: &Path) -> Value { std::fs::read(raiz.join("project.json")).ok().and_then(|b| serde_json::from_slice(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).ok()).unwrap_or(Value::Null) }
/// As opções do projeto com o que a pessoa mudou. Escolha de uma opção que não existe mais fica de fora.
pub fn juntas(projeto: &Value, escolhas: &Escolhas) -> Value {
    let mut v = projeto["general"]["properties"].clone();
    if !v.is_object() { return json!({}) }
    for (n, x) in escolhas { if let Some(o) = v.get_mut(n).and_then(Value::as_object_mut) { o.insert("value".into(), x.clone()); } }
    v
}
/// O que um atalho de cena pode abrir: um endereço da internet, ou algo que existe no PC.
pub fn abre(a: &str) -> bool { let b = a.trim().to_lowercase(); b.starts_with("https://") || b.starts_with("http://") || Path::new(a).is_absolute() && Path::new(a).exists() }
/// As escolhas como o motor das cenas lê: cada atalho vai com o ícone do que ele abre.
pub fn para_cena(raiz: &Path, escolhas: &Escolhas) -> Escolhas {
    if escolhas.is_empty() { return Escolhas::new() }
    let p = projeto(raiz);
    escolhas.iter().map(|(n, v)| (n.clone(), match v.as_str() { Some(a) if p["general"]["properties"][n]["type"] == "usershortcut" => json!({ "value": a, "imagem": if abre(a) { crate::apps::icone(&format!("exe:{a}")).unwrap_or_default() } else { String::new() } }), _ => v.clone() })).collect()
}
/// O texto do autor vem com marcas de página da web, e às vezes é só um apelido.
fn limpo(t: &str, nomes: &Value) -> String {
    let t = ["pt-br", "pt-pt", "en-us"].iter().find_map(|l| nomes[l][t].as_str()).unwrap_or(t);
    if t == "ui_browse_properties_scheme_color" { return "Cor principal".into() }
    let (mut r, mut dentro) = (String::new(), false);
    for c in t.chars() { match c { '<' => { dentro = true; r.push(' ') } '>' if dentro => dentro = false, _ if dentro => {} _ => r.push(c) } }
    let r = r.replace("&nbsp;", " ").replace("&amp;", "&");
    // Os espaços invisíveis que os autores usam para alinhar também saem.
    let r = r.split(|c: char| c.is_whitespace() || c == '\u{2800}' || c == '\u{3164}').filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    let r = r.strip_prefix("ui_").map(|x| { let x = x.replace('_', " "); let mut c = x.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) }).unwrap_or(r);
    r.chars().take(120).collect()
}
pub fn listar(projeto: &Value, escolhas: &Escolhas) -> Vec<Opcao> {
    let (pagina, nomes) = (projeto["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("web")), &projeto["general"]["localization"]);
    let mut v: Vec<(f64, Opcao)> = projeto["general"]["properties"].as_object().into_iter().flatten().filter_map(|(n, x)| {
        let tipo = x["type"].as_str()?.to_lowercase();
        // Numa cena, a pessoa troca uma imagem ou escolhe o que um botão abre.
        let tipo = match tipo.as_str() { "scenetexture" => "imagem".to_string(), "usershortcut" => "atalho".to_string(), _ => tipo };
        // E a cor principal, nela, é da janela do Wallpaper Engine.
        if !matches!(tipo.as_str(), "bool" | "slider" | "combo" | "color" | "textinput" | "file" | "imagem" | "atalho" | "group") || !pagina && (tipo == "file" || n == "schemecolor") { return None }
        let texto = limpo(x["text"].as_str().unwrap_or(n), nomes);
        if texto.is_empty() { return None }
        let (padrao, num) = (x["value"].clone(), |c: &str, p: f64| x[c].as_f64().unwrap_or(p));
        let (min, max) = (num("min", 0.0), num("max", 100.0));
        let passo = x["step"].as_f64().filter(|p| *p > 0.0).unwrap_or(if x["fraction"] == true { 10f64.powf(-num("precision", 2.0).clamp(1.0, 4.0)) } else { 1.0 });
        let escolhas_dela = x["options"].as_array().into_iter().flatten().map(|o| Escolha { nome: limpo(o["label"].as_str().unwrap_or_default(), nomes), valor: o["value"].clone() }).collect();
        Some((x["order"].as_f64().unwrap_or(0.0), Opcao { nome: n.clone(), texto, valor: escolhas.get(n).cloned().unwrap_or_else(|| padrao.clone()), padrao, min, max, passo, escolhas: escolhas_dela, condicao: x["condition"].as_str().unwrap_or_default().into(), tipo }))
    }).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Um título sem nada embaixo não diz nada.
    let v: Vec<Opcao> = v.into_iter().map(|x| x.1).collect();
    let vazio: Vec<bool> = v.iter().enumerate().map(|(i, o)| o.tipo == "group" && v.get(i + 1).is_none_or(|x| x.tipo == "group")).collect();
    v.into_iter().zip(vazio).filter(|x| !x.1).map(|x| x.0).collect()
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn lista_e_junta() {
        let p = json!({ "type": "web", "general": { "localization": { "en-us": { "ui_x": "Bars" } }, "properties": {
            "b": { "type": "slider", "text": "<b>Tamanho</b><br/>  da&nbsp;barra", "order": 2, "value": 5, "min": 1, "max": 9, "fraction": true, "precision": 1 },
            "a": { "type": "bool", "text": "ui_x", "order": 1, "value": false }, "doe": { "text": "<a href='x'>me pague</a>" }, "g": { "type": "group", "text": "Fim", "order": 9 },
            "c": { "type": "combo", "text": "ui_clock_type", "order": 3, "value": 1, "options": [{ "label": "Um", "value": 1 }] } } } });
        let mut e = Escolhas::new(); e.insert("a".into(), json!(true)); e.insert("sumiu".into(), json!(1));
        let l = listar(&p, &e);
        assert_eq!(l.iter().map(|o| (o.texto.as_str(), o.valor.clone(), o.padrao.clone())).collect::<Vec<_>>(), [("Bars", json!(true), json!(false)), ("Tamanho da barra", json!(5), json!(5)), ("Clock type", json!(1), json!(1))]);
        assert!((l[1].passo - 0.1).abs() < 1e-9);
        let j = juntas(&p, &e);
        assert!(j["a"]["value"] == true && j["a"]["type"] == "bool" && j.get("sumiu").is_none());
        assert_eq!(juntas(&Value::Null, &e), json!({}));
    }
    #[test] fn atalhos_e_imagens_de_cena() {
        let d = std::env::temp_dir().join(format!("vitral-atalho-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = json!({ "type": "scene", "general": { "properties": { "b1": { "type": "usershortcut", "text": "Botão", "value": "" }, "foto": { "type": "scenetexture", "text": "Fundo", "value": "" }, "f": { "type": "file", "text": "Arquivo" } } } });
        std::fs::write(d.join("project.json"), p.to_string()).unwrap();
        assert_eq!(listar(&p, &Escolhas::new()).iter().map(|o| o.tipo.as_str()).collect::<Vec<_>>(), ["atalho", "imagem"]);
        let (existe, some) = (d.join("project.json").to_string_lossy().into_owned(), d.join("nada.exe").to_string_lossy().into_owned());
        assert!(abre("https://x.example") && abre(&existe) && !abre(&some) && !abre("cmd /c dir") && !abre("ms-settings:") && !abre("calc.exe"));
        let mut e = Escolhas::new(); e.insert("b1".into(), json!(some)); e.insert("foto".into(), json!("C:/a.png"));
        let r = para_cena(&d, &e);
        assert!(r["b1"] == json!({ "value": some, "imagem": "" }) && r["foto"] == "C:/a.png" && para_cena(&d, &Escolhas::new()).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
