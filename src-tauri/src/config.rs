//! Preferências do usuário, em JSON na pasta de configuração do Windows.
//! Opção nova: um campo aqui com valor padrão, e o mesmo campo em `src/config.ts`.
use std::{fs, path::PathBuf, sync::Mutex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub tema: String,
    /// Ícones dos apps: "originais", "estilo" (pixel art no tema pixel) ou "tema" (nas cores dele).
    pub icones: String,
    /// O que está atrás do vidro dobra na borda, como numa lente.
    pub lente: bool,
    pub ilha: Ilha, pub avisos: Avisos, pub atualizar: Atualizar, pub widgets: Widgets, pub topo: Topo, pub dock: Dock, pub bandeja: Bandeja, pub iniciar: Iniciar, pub clima: Clima, pub agendas: Agendas, pub windows: Windows, pub dash: Dash, pub acervo: Acervo, pub copiados: Copiados, pub captura: Captura, pub indice: Indice, pub encaixe: Encaixe, pub pulso: Pulso, pub descanso: Descanso, pub mural: Mural, pub palco: Palco, pub som: Som, pub janela: Janela,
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
    /// Mostra o volume quando ele muda, e as teclas de volume passam por nós, sem o balão do Windows.
    pub volume: bool,
    /// Acompanha as cópias do Acervo quando ele não está na frente.
    pub copias: bool,
}

/// A lista de notificações.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Avisos {
    /// Junta as do mesmo app, com a quantidade.
    pub agrupar: bool,
    /// A foto de quem mandou e as figuras que vêm no aviso.
    pub imagens: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Atualizar {
    /// Pergunta ao GitHub se saiu versão nova, e conta na ilha.
    pub avisar: bool,
    /// A última que a ilha já contou.
    pub vista: String,
}

/// Os widgets da área de trabalho. Sem nenhum na lista, nada é aberto.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Widgets {
    pub ligado: bool,
    /// Não saem do lugar quando a pessoa arrasta.
    pub travados: bool,
    pub lista: Vec<Widget>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Widget {
    pub id: String,
    /// "relogio", "clima", "musica", "pc", "notas", "calendario" ou "atalhos".
    pub tipo: String,
    /// A principal é a zero.
    pub tela: usize,
    /// O canto dele no espaço livre da tela, em pixels do CSS.
    pub x: f64,
    pub y: f64,
    /// "p", "m" ou "g".
    pub tam: String,
    /// O relógio pode ser de "ponteiros".
    pub estilo: String,
    /// Os dos atalhos. `None` mostra os do dashboard.
    pub apps: Option<Vec<crate::apps::App>>,
}

/// As agendas de fora. Os endereços delas não ficam aqui: valem como senha, e este arquivo não é cifrado.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Agendas {
    pub ligado: bool,
    /// De quanto em quanto tempo pergunta se mudou algo.
    pub minutos: u32,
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
    /// Um dock em cada tela, e não só na principal.
    pub todas: bool,
    /// O mouse em cima de um app mostra as janelas dele ao vivo.
    pub previa: bool,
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
    /// Faz contas, converte medidas e cumpre ordens, como "desligar em 1h".
    pub fazer: bool,
    /// Busca a cotação na internet quando a pessoa procura por dinheiro.
    pub moedas: bool,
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

/// O explorador de arquivos.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Acervo {
    /// Dock, Iniciar e Win + E abrem ele, e não o Explorer.
    pub no_lugar: bool,
    /// Com ele no lugar do Explorer, pega também as pastas que outros programas abrem.
    pub tomar: bool,
    /// Ctrl + G leva a janela "Abrir" ou "Salvar como" para a pasta aberta no Acervo.
    pub saltar: bool,
    pub ocultos: bool,
    /// Mostra ".txt" e afins no fim do nome.
    pub finais: bool,
    /// "lista" ou "grade", para pasta nova.
    pub vista: String,
    /// O painel de detalhes, à direita.
    pub painel: bool,
    /// Soma o que tem em cada pasta à vista, para a coluna do tamanho.
    pub tamanhos: bool,
    /// O tamanho da última janela, em pixels do CSS.
    pub largura: f64,
    pub altura: f64,
}

/// O mixer: o volume de cada app.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Som {
    /// O clique no ícone do som da bandeja abre o mixer. Desligado, abre o painel rápido.
    pub icone: bool,
    /// Ctrl + Alt com M, PgUp, PgDn, O e V.
    pub atalhos: bool,
    /// Os modos que a pessoa tirou do painel.
    pub escondidos: Vec<String>,
    pub modos: Vec<crate::mixer::Modo>,
    /// Os modos e o automático não mexem nestes.
    pub protegidos: Vec<crate::apps::App>,
    pub abaixar: crate::mixer::Abaixar,
    pub regras: crate::mixer::Regras,
}

/// O tamanho da última janela de configurações, em pixels do CSS.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Janela { pub largura: f64, pub altura: f64 }
/// O papel de parede em vídeo.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Mural {
    pub ligado: bool,
    /// O arquivo de cada tela, a principal primeiro. Vazio deixa o papel de parede do Windows.
    pub telas: Vec<String>,
    /// As pastas de vídeos da pessoa.
    pub pastas: Vec<String>,
    /// "janela" para com uma maximizada, "cheia" só com jogo ou tela cheia, "nunca".
    pub pausar: String,
    pub quadros: u32,
    /// Enche a tela, cortando as sobras. Desligado, cabe inteiro, com faixas pretas.
    pub encher: bool,
    pub som: bool,
    /// De 0 a 1.
    pub volume: f32,
    /// As páginas da web podem falar com a internet. De fábrica, não.
    pub internet: bool,
    /// O que a pessoa mudou nas opções de cada arquivo.
    pub opcoes: std::collections::BTreeMap<String, serde_json::Map<String, Value>>,
    /// Cor, encaixe, velocidade e volume de cada arquivo. Só entra o que saiu do padrão.
    pub ajustes: std::collections::BTreeMap<String, Ajuste>,
}
/// A tela de descanso (`descanso.rs`), antes da senha do Windows.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Descanso {
    pub ligado: bool,
    /// Sem ninguém mexer por tanto tempo, ela aparece.
    pub minutos: u32,
    /// Pede a senha do Windows ao voltar.
    pub senha: bool,
    /// O papel de parede dela. Vazio é o mesmo da área de trabalho.
    pub arquivo: String,
    pub clima: bool, pub proximo: bool, pub musica: bool,
    /// A proteção de tela que a pessoa tinha. Existe só enquanto a nossa está no lugar.
    pub antes: Option<crate::descanso::Antes>,
}
impl Default for Descanso { fn default() -> Self { Self { ligado: false, minutos: 10, senha: true, arquivo: String::new(), clima: true, proximo: true, musica: true, antes: None } } }
/// Os ajustes que valem para qualquer papel de parede. Porcentagens, e o matiz em graus.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Ajuste {
    pub brilho: f32, pub contraste: f32, pub saturacao: f32, pub matiz: f32,
    /// "cobrir", "ajustar", "esticar", "centralizar" ou "livre". Vazio segue o "Encher a tela".
    pub encaixe: String,
    pub inverter: bool,
    /// Zoom e posição do encaixe livre.
    pub zoom: f32, pub x: f32, pub y: f32,
    pub velocidade: f32,
    /// Multiplica o volume geral.
    pub volume: f32,
}
impl Default for Ajuste { fn default() -> Self { Self { brilho: 100.0, contraste: 100.0, saturacao: 100.0, matiz: 0.0, encaixe: String::new(), inverter: false, zoom: 100.0, x: 0.0, y: 0.0, velocidade: 100.0, volume: 100.0 } } }
impl Ajuste {
    /// Põe tudo dentro dos limites, venha de onde vier.
    pub fn limitar(mut self) -> Self {
        for (v, min, max) in [(&mut self.brilho, 0.0, 200.0), (&mut self.contraste, 0.0, 200.0), (&mut self.saturacao, 0.0, 200.0), (&mut self.matiz, -180.0, 180.0), (&mut self.zoom, 10.0, 400.0), (&mut self.x, -100.0, 100.0), (&mut self.y, -100.0, 100.0), (&mut self.velocidade, 10.0, 200.0), (&mut self.volume, 0.0, 100.0)] { *v = v.clamp(min, max) }
        if !["cobrir", "ajustar", "esticar", "centralizar", "livre"].contains(&self.encaixe.as_str()) { self.encaixe.clear() }
        self
    }
}
impl Mural {
    /// Guarda o ajuste de um arquivo. `encher` é o que vale para ele sem escolha nenhuma.
    pub fn ajustar(&mut self, arquivo: String, a: Ajuste, encher: bool) {
        let mut a = a.limitar();
        if a.encaixe == if encher { "cobrir" } else { "ajustar" } { a.encaixe.clear() }
        if a == Ajuste::default() { self.ajustes.remove(&arquivo); } else { self.ajustes.insert(arquivo, a); }
    }
}
/// O gerenciador de tarefas.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Pulso {
    /// Ctrl + Shift + Esc abre o nosso.
    pub tecla: bool,
    /// Anota o que pesa a cada 5 segundos, com a janela fechada também.
    pub historico: bool,
    /// Por quantos dias guardar.
    pub dias: u32,
    /// De quantos em quantos segundos a tela se atualiza.
    pub passo: u32,
    /// Colunas que a pessoa escondeu.
    pub colunas: Vec<String>,
    /// Com o modo administrador, a temperatura do processador também com a janela fechada.
    pub sensores: bool,
    pub largura: f64,
    pub altura: f64,
}

/// O encaixe de janelas.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Encaixe {
    pub ligado: bool,
    /// Arrastar com Shift mostra as partes da tela.
    pub arrastar: bool,
    /// Win + Z abre a escolha.
    pub tecla: bool,
    /// Parar o mouse no botão de maximizar mostra as nossas divisões, no lugar das do Windows.
    pub maximizar: bool,
    /// Cada app abre onde foi encaixado da última vez.
    pub lembrar: bool,
    /// O espaço entre as janelas, em pixels do CSS.
    pub vao: u32,
    pub divisoes: Vec<crate::encaixe::Divisao>,
    /// Qual divisão cada tela usa, a principal primeiro.
    pub telas: Vec<usize>,
}

/// A lista dos arquivos do PC inteiro, para a busca.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Indice { pub ligado: bool }

/// A captura de tela.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Captura {
    pub ligada: bool,
    /// Win + Shift + S abre a nossa.
    pub tecla: bool,
    /// Print Screen também.
    pub print: bool,
    /// Além de copiar, deixa um arquivo na pasta de capturas.
    pub salvar: bool,
    /// Vai direto para o editor, em vez do aviso na ilha.
    pub editar: bool,
    /// Win + Shift + R abre direto na gravação.
    pub gravar: bool,
    /// Na gravação: o som que sai do PC.
    pub som: bool,
    /// Na gravação: o microfone. Começa desligado, e só a pessoa liga.
    pub mic: bool,
    /// Quadros por segundo da gravação: 30 ou 60.
    pub quadros: u32,
}

/// O histórico da área de transferência.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Copiados {
    /// Guarda o que for copiado. Começa desligado: é a pessoa que decide se quer histórico.
    pub ligado: bool,
    /// Win + V abre o nosso.
    pub tecla: bool,
    pub imagens: bool,
    /// Por quantos dias. 0 é sem prazo.
    pub dias: u32,
    /// O que sair destes apps não é guardado.
    pub ignorar: Vec<crate::apps::App>,
}

/// O PC pelo controle. Desligado, o controle nem é lido.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Palco {
    pub ligado: bool,
    /// Abre quando o controle liga.
    pub abrir: bool,
    /// Fecha quando ele desliga, se o Palco está na frente.
    pub fechar: bool,
    /// O botão Xbox abre o painel, no lugar da barra de jogos do Windows.
    pub botao: bool,
    /// Como a barra de jogos estava antes de mexermos.
    pub barra_antes: Option<u32>,
    pub vibrar: bool,
    /// O contador de quadros no canto do jogo.
    pub fps: bool,
    /// Em qual tela abre: 0 é a principal.
    pub tela: usize,
    /// Os apps da aba dele. Sem escolha, são os do dock.
    pub apps: Option<Vec<crate::apps::App>>,
    /// Jogos que a pessoa não quer ver.
    pub escondidos: Vec<String>,
    /// O que foi aberto por ele, e quando (segundos desde 1970).
    pub usos: std::collections::BTreeMap<String, u64>,
}
/// O que o Vitral substitui no Windows.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Windows {
    /// Abre por uma tarefa de login, na frente da fila do Windows.
    pub cedo: bool,
    /// Clicar no relógio e no volume da barra abre os nossos painéis.
    #[serde(alias = "relogio")]
    pub barra: bool,
    /// A barra de tarefas: "mostrar", "ocultar" (some sozinha) ou "esconder".
    pub barra_tarefas: String,
    /// Como ela estava antes de mexermos.
    pub barra_antes: Option<u32>,
    /// Dock, ilha e barra de cima com um app em tela cheia: "sumir" ou "mouse" (vêm com ele na beirada).
    pub tela_cheia: String,
    /// Win + A abre o painel rápido e Win + N a agenda.
    pub atalhos: bool,
    /// O nosso Alt + Tab.
    pub alt_tab: bool,
    /// "rolo" gira uma fita de janelas; "grade" mostra todas lado a lado.
    pub alt_tab_jeito: String,
    /// Minimizar e voltar com a janela escorrendo até o dock (`liquido.rs`).
    pub liquido: bool,
    /// O botão direito na área de trabalho abre o nosso menu.
    pub menu_area: bool,
    /// Letras que uma versão antiga pôs no registro do Windows. Servem só para devolver.
    pub letras: String,
    /// Como os balões do Windows estavam antes de a ilha tomar o lugar deles. Existe só enquanto somos nós que calamos.
    pub foco_antes: Option<String>,
    /// De versões antigas, que calavam de outro jeito. Existir já diz que o "não perturbe" que ficou pode ser nosso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub silenciamos: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Cidade { pub nome: String, pub regiao: String, pub lat: f64, pub lon: f64 }

impl Default for Config { fn default() -> Self { Self { tema: "vidro".into(), icones: "estilo".into(), lente: false, ilha: Ilha::default(), avisos: Avisos::default(), atualizar: Atualizar::default(), widgets: Widgets::default(), topo: Topo::default(), dock: Dock::default(), bandeja: Bandeja::default(), iniciar: Iniciar::default(), clima: Clima::default(), agendas: Agendas::default(), windows: Windows::default(), dash: Dash::default(), acervo: Acervo::default(), copiados: Copiados::default(), captura: Captura::default(), indice: Indice::default(), encaixe: Encaixe::default(), pulso: Pulso::default(), descanso: Descanso::default(), mural: Mural::default(), palco: Palco::default(), som: Som::default(), janela: Janela::default() } } }
impl Default for Palco { fn default() -> Self { Self { ligado: false, abrir: true, fechar: true, botao: true, barra_antes: None, vibrar: true, fps: false, tela: 0, apps: None, escondidos: vec![], usos: Default::default() } } }
impl Default for Ilha { fn default() -> Self { Self { retratil: true, avisar_troca: true, recados: true, silencio: false, volume: true, copias: true } } }
impl Default for Widgets { fn default() -> Self { Self { ligado: true, travados: false, lista: vec![] } } }
impl Default for Widget { fn default() -> Self { Self { id: String::new(), tipo: "relogio".into(), tela: 0, x: 40.0, y: 40.0, tam: "p".into(), estilo: String::new(), apps: None } } }
impl Default for Atualizar { fn default() -> Self { Self { avisar: true, vista: String::new() } } }
impl Default for Agendas { fn default() -> Self { Self { ligado: true, minutos: 15 } } }
impl Default for Avisos { fn default() -> Self { Self { agrupar: true, imagens: true } } }
impl Default for Topo { fn default() -> Self { Self { ligada: true, fixa: false } } }
impl Default for Dock { fn default() -> Self { Self { ligado: true, modo: "desviar".into(), reservar: false, todas: true, previa: true, lado: "baixo".into(), alinhar: "centro".into(), apps: None } } }
impl Default for Iniciar { fn default() -> Self { Self { ligado: true, tecla: true, recentes: true, arquivos: true, fazer: true, moedas: true, apps: None } } }
impl Default for Bandeja { fn default() -> Self { Self { ligada: true, hora: true, escondidos: vec![], ordem: vec![] } } }
impl Default for Windows { fn default() -> Self { Self { cedo: true, barra: true, barra_tarefas: "mostrar".into(), barra_antes: None, tela_cheia: "sumir".into(), atalhos: false, alt_tab: true, alt_tab_jeito: "rolo".into(), liquido: true, menu_area: true, letras: String::new(), foco_antes: None, silenciamos: None } } }
impl Default for Acervo { fn default() -> Self { Self { no_lugar: false, tomar: true, saltar: true, ocultos: false, finais: true, vista: "lista".into(), painel: false, tamanhos: false, largura: 1080.0, altura: 680.0 } } }
impl Default for Som { fn default() -> Self { Self { icone: true, atalhos: false, escondidos: vec![], modos: vec![], protegidos: crate::mixer::protegidos(), abaixar: Default::default(), regras: Default::default() } } }
impl Default for Encaixe { fn default() -> Self { Self { ligado: false, arrastar: true, tecla: true, maximizar: true, lembrar: false, vao: 8, divisoes: crate::encaixe::padrao(), telas: vec![] } } }
impl Default for Pulso { fn default() -> Self { Self { tecla: false, historico: false, dias: 30, passo: 1, colunas: vec![], largura: 1240.0, altura: 780.0, sensores: false } } }
impl Default for Janela { fn default() -> Self { Self { largura: 860.0, altura: 700.0 } } }
impl Default for Mural { fn default() -> Self { Self { ligado: false, telas: vec![], pastas: vec![], pausar: "janela".into(), quadros: 30, encher: true, som: false, volume: 0.3, internet: false, opcoes: Default::default(), ajustes: Default::default() } } }
impl Default for Captura { fn default() -> Self { Self { ligada: false, tecla: true, print: true, salvar: true, editar: false, gravar: true, som: true, mic: false, quadros: 30 } } }
impl Default for Copiados { fn default() -> Self { Self { ligado: false, tecla: true, imagens: true, dias: 30, ignorar: vec![] } } }
impl Default for Clima { fn default() -> Self { Self { usar_windows: true, cidade: None } } }

pub struct Guardada { caminho: PathBuf, atual: Mutex<Config> }

impl Guardada {
    /// Arquivo ausente ou estragado volta ao padrão.
    pub fn abrir(caminho: PathBuf) -> Self {
        let atual = fs::read(&caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { caminho, atual: Mutex::new(atual) }
    }
    pub fn ler(&self) -> Config { self.atual.lock().unwrap().clone() }

    /// Para o que some da lista: juntar só sabe pôr e trocar.
    pub fn trocar(&self, f: impl FnOnce(&mut Config)) -> Result<Config, Box<dyn std::error::Error>> {
        let mut c = self.atual.lock().unwrap();
        let mut nova = c.clone();
        f(&mut nova);
        crate::notas::gravar(&self.caminho, &nova)?;
        *c = nova.clone();
        Ok(nova)
    }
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
    fn ajustes_dentro_dos_limites_e_so_o_que_mudou() {
        let a: Ajuste = serde_json::from_value(json!({"brilho": 900, "contraste": -5, "matiz": -999, "encaixe": "torto", "zoom": 1, "x": 500, "velocidade": 0, "volume": 300})).unwrap();
        let a = a.limitar();
        assert_eq!((a.brilho, a.contraste, a.saturacao, a.matiz, a.encaixe.as_str(), a.zoom, a.x, a.velocidade, a.volume), (200.0, 0.0, 100.0, -180.0, "", 10.0, 100.0, 10.0, 100.0));
        let mut m = Mural::default();
        m.ajustar("v.mp4".into(), Ajuste { brilho: 80.0, ..Default::default() }, true);
        assert_eq!(m.ajustes["v.mp4"].brilho, 80.0);
        // Voltar ao padrão tira da lista, mesmo escrevendo o encaixe que já valia.
        m.ajustar("v.mp4".into(), Ajuste { encaixe: "cobrir".into(), ..Default::default() }, true);
        assert!(m.ajustes.is_empty());
        m.ajustar("v.mp4".into(), Ajuste { encaixe: "cobrir".into(), ..Default::default() }, false);
        assert_eq!(m.ajustes["v.mp4"].encaixe, "cobrir");
    }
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
