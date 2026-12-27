//! Preferências do usuário, em JSON na pasta de configuração do Windows.
//! Opção nova: um campo aqui com valor padrão, e o mesmo campo em `src/config.ts`.
use std::{fs, path::PathBuf, sync::Mutex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub tema: String,
    /// Ícones dos apps: "originais" ou "tema", nas cores dele.
    pub icones: String,
    pub ilha: Ilha, pub avisos: Avisos, pub topo: Topo, pub dock: Dock, pub bandeja: Bandeja, pub iniciar: Iniciar, pub clima: Clima, pub windows: Windows, pub dash: Dash,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Ilha {
    /// Some sozinha e volta quando o mouse encosta no topo da tela.
    pub retratil: bool,
    /// Aparece por alguns segundos quando a música troca.
    pub avisar_troca: bool,
    /// Notificação nova desce na ilha, e o balão do Windows fica quieto.
    pub recados: bool,
    /// Não perturbe: nem a ilha mostra.
    pub silencio: bool,
}

/// A lista de notificações.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Avisos {
    /// Junta as do mesmo app, com a quantidade.
    pub agrupar: bool,
}

/// Barra de cima.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Topo {
    pub ligada: bool,
    /// Sempre visível, com o topo da tela reservado para ela. Senão, aparece junto com a ilha.
    pub fixa: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Dock {
    pub ligado: bool,
    /// "desviar" sai da frente das janelas, "ocultar" só aparece com o mouse na beirada e "fixo" fica por cima dos apps.
    pub modo: String,
    /// Só no modo fixo: as janelas maximizadas param antes dele.
    pub reservar: bool,
    /// Beirada da tela: "baixo", "esquerda" ou "direita".
    pub lado: String,
    /// Em que ponto dessa beirada: "inicio", "centro" ou "fim".
    pub alinhar: String,
    /// `None` é quem ainda não escolheu e vê os fixados da barra do Windows.
    pub apps: Option<Vec<crate::apps::App>>,
}

/// Ícones dos apps que ficam ao lado do relógio.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Bandeja {
    pub ligada: bool,
    /// Data e hora no fim dela.
    pub hora: bool,
    /// Programas que a pessoa não quer ver.
    pub escondidos: Vec<String>,
    /// A ordem que a pessoa deu arrastando. Quem não está aqui vai para o fim.
    pub ordem: Vec<String>,
}

/// Menu Iniciar.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Iniciar {
    pub ligado: bool,
    /// Win sozinho, Win + S e Win + Q abrem o nosso.
    pub tecla: bool,
    pub recentes: bool,
    /// Procura também nos arquivos.
    pub arquivos: bool,
    /// `None` é quem ainda não escolheu e vê os fixados do Iniciar do Windows.
    pub apps: Option<Vec<crate::apps::App>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Clima { pub usar_windows: bool, pub cidade: Option<Cidade> }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Dash {
    /// Vazio usa o nome da conta do Windows.
    pub nome: String,
    /// `None` é quem ainda não escolheu e vê as sugestões. Lista vazia é escolha.
    pub apps: Option<Vec<crate::apps::App>>,
    pub links: Option<Vec<Link>>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Link { pub nome: String, pub url: String }

/// O que o Vitral substitui no Windows.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Windows {
    /// Clicar no relógio e no volume da barra abre os nossos painéis.
    #[serde(alias = "relogio")]
    pub barra: bool,
    /// A barra de tarefas: "mostrar", "ocultar" (some sozinha) ou "esconder".
    pub barra_tarefas: String,
    /// Como ela estava antes de mexermos.
    pub barra_antes: Option<u32>,
    /// Win + A abre o painel rápido e Win + N a agenda.
    pub atalhos: bool,
    /// O nosso Alt + Tab.
    pub alt_tab: bool,
    /// Letras que uma versão antiga pôs no registro do Windows. Servem só para devolver.
    pub letras: String,
    /// Fomos nós que silenciamos os balões, então somos nós que devolvemos.
    pub silenciamos: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Cidade { pub nome: String, pub regiao: String, pub lat: f64, pub lon: f64 }

impl Default for Config { fn default() -> Self { Self { tema: "vidro".into(), icones: "originais".into(), ilha: Ilha::default(), avisos: Avisos::default(), topo: Topo::default(), dock: Dock::default(), bandeja: Bandeja::default(), iniciar: Iniciar::default(), clima: Clima::default(), windows: Windows::default(), dash: Dash::default() } } }
impl Default for Ilha { fn default() -> Self { Self { retratil: true, avisar_troca: true, recados: true, silencio: false } } }
impl Default for Avisos { fn default() -> Self { Self { agrupar: true } } }
impl Default for Topo { fn default() -> Self { Self { ligada: true, fixa: false } } }
impl Default for Dock { fn default() -> Self { Self { ligado: true, modo: "desviar".into(), reservar: false, lado: "baixo".into(), alinhar: "centro".into(), apps: None } } }
impl Default for Iniciar { fn default() -> Self { Self { ligado: true, tecla: true, recentes: true, arquivos: true, apps: None } } }
impl Default for Bandeja { fn default() -> Self { Self { ligada: true, hora: true, escondidos: vec![], ordem: vec![] } } }
impl Default for Windows { fn default() -> Self { Self { barra: true, barra_tarefas: "mostrar".into(), barra_antes: None, atalhos: false, alt_tab: true, letras: String::new(), silenciamos: false } } }
impl Default for Clima { fn default() -> Self { Self { usar_windows: true, cidade: None } } }

pub struct Guardada { caminho: PathBuf, atual: Mutex<Config> }

impl Guardada {
    /// Arquivo ausente ou estragado volta ao padrão.
    pub fn abrir(caminho: PathBuf) -> Self {
        let atual = fs::read(&caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { caminho, atual: Mutex::new(atual) }
    }
    pub fn ler(&self) -> Config { self.atual.lock().unwrap().clone() }

    /// Recebe só o que mudou, por exemplo `{"ilha":{"retratil":false}}`, e devolve tudo.
    pub fn mudar(&self, parte: Value) -> Result<Config, Box<dyn std::error::Error>> {
        let mut c = self.atual.lock().unwrap();
        let mut tudo = serde_json::to_value(&*c)?;
        juntar(&mut tudo, parte);
        let nova: Config = serde_json::from_value(tudo)?;
        crate::notas::gravar(&self.caminho, &nova)?;
        *c = nova.clone();
        Ok(nova)
    }
}

fn juntar(em: &mut Value, parte: Value) {
    match (em, parte) {
        (Value::Object(a), Value::Object(b)) => for (k, v) in b { juntar(a.entry(k).or_insert(Value::Null), v) },
        (a, b) => *a = b,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;
    #[test]
    fn guarda_so_o_que_mudou_e_sobrevive_a_arquivo_estragado() {
        let p = std::env::temp_dir().join(format!("vitral-teste-{}", std::process::id())).join("config.json");
        let g = Guardada::abrir(p.clone());
        assert_eq!(g.ler(), Config::default());
        g.mudar(json!({"tema": "pixel"})).unwrap();
        g.mudar(json!({"ilha": {"retratil": false}})).unwrap();
        g.mudar(json!({"clima": {"cidade": {"nome": "A", "regiao": "B", "lat": -1.5, "lon": -2.5}}})).unwrap();
        let c = Guardada::abrir(p.clone()).ler();
        assert_eq!((c.tema.as_str(), c.ilha.retratil, c.ilha.avisar_troca, c.clima.usar_windows), ("pixel", false, true, true));
        assert_eq!(c.clima.cidade.unwrap().nome, "A");
        // Valor de tipo errado é recusado e não estraga o que já estava salvo.
        assert!(g.mudar(json!({"ilha": {"retratil": "talvez"}})).is_err());
        assert!(!g.ler().ilha.retratil);
        // Arquivo da versão anterior, só com o tema.
        fs::write(&p, r#"{"tema":"pixel"}"#).unwrap();
        assert!(Guardada::abrir(p.clone()).ler().ilha.retratil);
        fs::write(&p, "{quebrado").unwrap();
        assert_eq!(Guardada::abrir(p.clone()).ler(), Config::default());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
