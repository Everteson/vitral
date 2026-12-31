//! A cena montada: quem são as camadas, por quais passes cada uma passa, e o desenho de um quadro.
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, rc::Rc};
use serde_json::{json, Value};
use windows::{core::*, Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, IDXGIDevice}}};
use crate::{boneco::{self, Boneco}, mundo::{self, Malha, P3}, pacote::Fonte, particulas::*, retalho::{em_pixels, Retalho}, roteiro::{Campo, Roteiros, Um}, shader::{self, Combos, Fontes, Pronto, Valor}, texto::{Forma, Letra}, textura::{self, Textura}, valor::*};

#[derive(Clone)]
struct Alvo { t: ID3D11Texture2D, rtv: ID3D11RenderTargetView, srv: ID3D11ShaderResourceView, l: u32, a: u32 }
/// De onde um passe lê.
#[derive(Clone)]
enum Le { Fixa(Rc<Textura>), /** O resultado do passe de antes. */ Antes, /** Uma folha de rascunho do efeito. */ Folha(usize), /** O que já foi desenhado da cena. */ Tela, /** O mesmo, com as versões reduzidas: é o reflexo borrado das coisas polidas. */ TelaMole, /** A cena vista por baixo do chão. */ Espelho, /** O resultado de outra camada. */ Camada(i64), Preta, /** A capa do disco: a de agora ou a de antes, e o que o autor pôs no lugar. */ Capa(usize, Option<Rc<Textura>>) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mistura { Tapa, Normal, Soma, /** Texto que ainda vai passar por efeito: o Wallpaper Engine conta a transparência dele duas vezes, e a cor vai inteira até a borda. */ Letra }
fn mistura(t: &str) -> Mistura { match t { "translucent" => Mistura::Normal, "additive" => Mistura::Soma, _ => Mistura::Tapa } }

struct Etapas { /** Só para medir o gasto. */ #[cfg(feature = "medir")] nome: String, /** Desenha a malha de um modelo. */ modelo: bool, /** Faz conta com as luzes. */ acesa: bool, p: Pronto, vs: ID3D11VertexShader, ps: ID3D11PixelShader, forma: Option<ID3D11InputLayout>, bv: Option<ID3D11Buffer>, bp: Option<ID3D11Buffer>, /** Um bit para cada textura que ele lê de verdade. Muitos declaram a tela inteira e não olham para ela. */ olha: u32 }
struct Passe { e: Rc<Etapas>, /** O que ele muda na imagem. Nada é não saber: pode ser tudo. */ mexe: Option<Rc<[Retalho; 2]>>, /** Em que textura está a máscara, e qual dos dois vale. */ rumo: (usize, usize), valores: HashMap<String, Vivo>, /** Como o autor chama cada valor, e como o shader chama. */ apelidos: Rc<Vec<(String, String)>>, le: [Option<Le>; 10], alvo: Option<usize>, mistura: Mistura, /** Olha quem está na frente, e fica na frente dos próximos. Só no 3D. */ fundo: (bool, bool), /** Não desenha o lado de dentro. */ corta: bool, /** É só pôr a imagem na tela, sem conta de cor entre as duas. */ simples: bool }
enum Comando { Passe(Passe), Copia { de: Option<usize>, para: usize }, Troca(usize, usize) }
struct Efeito { nome: String, arquivo: String, visivel: Value, /** Um roteiro que mostra e esconde. */ manda: Option<Rc<Mandado>>, folhas: Vec<Alvo>, passos: Vec<Comando> }
enum Tipo { Imagem { base: Passe, fim: Option<Passe>, efeitos: Vec<Efeito>, /** Vão e volta entre os passes. */ par: Option<[Alvo; 2]>, copia_tela: bool }, Particulas { s: Box<Sistema>, passes: Vec<Option<Passe>> }, Modelo { partes: Vec<(Passe, Rc<Pecas>, usize)>, /** Um por pedaço, só quando os ossos se mexem. */ dobras: Vec<Option<mundo::Dobra>>, sombra: bool, reflete: bool }, Nada }
impl Drop for Cena { fn drop(&mut self) { self.lembrar() } }
impl Camada {
    fn efeitos_para_roteiro(&self) -> Value {
        let Tipo::Imagem { efeitos, .. } = &self.tipo else { return json!([]) };
        Value::Array(efeitos.iter().map(|e| json!({ "nome": e.nome, "arquivo": e.arquivo, "visivel": e.ligado(), "passes": e.passos.iter().filter_map(|p| if let Comando::Passe(p) = p { Some(Value::Object(p.apelidos.iter().filter_map(|(a, n)| Some((a.clone(), json!(p.valores.get(n)?.em(0.0))))).collect())) } else { None }).collect::<Vec<_>>() })).collect())
    }
}
/// Um modelo inteiro na placa de vídeo, com o material de cada pedaço.
type Pecas = Vec<(Vec<String>, Malha)>;
struct Luz { camada: usize, tipo: u8, /** Só nas de cone: por fora e por dentro. */ cone: [f32; 2], /** Só nos tubos: a outra ponta. */ ponta: P3, cor: Vivo, forca: Vivo, raio: f32, expoente: f32, sombra: bool, cortes: [f32; 3], /** Acende o ar em volta: a densidade, o expoente e o brilho. */ facho: Option<[f32; 3]>, /** A imagem que dá forma à luz de cone. */ estampa: Option<Rc<Textura>> }
/// O que a cena em 3D tem a mais.
struct Mundo { camera: Option<usize>, olhar: M4, abertura: f32, perto: f32, longe: f32, luzes: Vec<Luz>, ambiente: [Vec<f32>; 2], prof: ID3D11DepthStencilView, /** O facho das luzes que acendem o ar: o shader, a profundidade para ler, e as lâmpadas deste quadro. */ facho: Option<(crate::facho::Facho, ID3D11ShaderResourceView)>, lampadas: Vec<crate::facho::Lampada>, estados: [ID3D11DepthStencilState; 4], corta: ID3D11RasterizerState, folha: Option<Folha3>, /** Para o que se vê de lado, como um anel ou um chão, não borrar. */ finas: [ID3D11SamplerState; 2], /** As luzes deste quadro, prontas para o shader. */ prontas: [Vec<f32>; 7], estampa: Option<(Rc<Textura>, M4)>, /** As mesmas, como os shaders antigos pedem: onde estão, e cor com raio. */ antigas: [Vec<f32>; 3], tres: bool, /** O autor deixa pôr os vazados em ordem de distância? */ separa: bool, passeio: mundo::Passeio, /** Quanto falta para a câmera terminar de trocar de lugar. */ apagada: f32, apaga: Option<Passe>, neblina: [Vec<f32>; 4], espelho: Option<(Alvo, ID3D11DepthStencilView)>, direita: P3, cima: P3, frente: P3 }
struct Folha3 { prof: ID3D11DepthStencilView, vista: ID3D11ShaderResourceView, estado: ID3D11DepthStencilState, corte: ID3D11RasterizerState, compara: ID3D11SamplerState, passe: Rc<Etapas>, lado: u32 }
struct Camada { id: i64, pai: Option<i64>, nome: String, origem: Vivo, escala: Vivo, giro: Vivo, cor: Vivo, alfa: Vivo, brilho: Vivo, visivel: bool, usada: bool, fundo: [f32; 2], tam: [f32; 2], desvio: [f32; 2], tela_toda: bool, /** O mouse esbarra nela, e para nela. */ solida: bool, barra: bool, texto: Option<Texto>, boneco: Option<Boneco>, /** O lugar do boneco da mãe em que ela se pendura. */ apoio: Option<String>, tipo: Tipo, /** O quadro em que um roteiro a deixou. */ parado: Option<usize>, /** Qual do par ficou com o resultado. */ pronto: usize, /** De que números e texturas saiu o desenho de base que está no par. Zero é não saber. */ base: u64, /** Onde cada um do par já não é o desenho de base. */ fora: [Retalho; 2] }
/// Serve para não refazer o desenho de base quando ele sairia igual.
struct Receita { conta: u64, /** Ninguém desenhou por cima do que está lá. */ inteira: bool, igual: bool }
struct Texto { letra: Letra, forma: Forma, alto: i8, agora: String }
struct Brilho { a: [Alvo; 3], passes: [Passe; 4] }

/// O que muda a cada quadro e a cena não sabe sozinha.
#[derive(Clone, Default)]
pub struct Agora { pub dt: f32, /** De 0 a 1, do canto de cima à esquerda. */ pub mouse: [f32; 2], /** Graves primeiro, esquerda e direita, 64 cada. */ pub som: Vec<f32> }

pub struct Cena { /** Nada quando não interessa. */ receita: Option<Receita>,
    d: ID3D11Device, c: ID3D11DeviceContext, camadas: Vec<Camada>, tela: Alvo, copia: Alvo, l: u32, a: u32, vista: M4, fundo: [f32; 4], paralaxe: Option<(f32, f32, f32)>, /** Tamanho da cena inteira, mesmo o que fica fora da tela. */ inteira: [f32; 2], /** Velocidade, força e aspereza do tremor. */ treme: Option<[f32; 3]>, capas: [Option<Rc<Textura>>; 2], parado: Option<usize>, mouse: [f32; 2], cru: [f32; 2], /** O que os efeitos de água sentem: agora e no quadro de antes. */ agua: [[f32; 2]; 2], /** Quem é desenhado primeiro. */ ordem: Vec<usize>, /** A mesma vista, com profundidade: é a das partículas que voam. */ vista_funda: M4, olho: [f32; 3], brilho: Option<Brilho>, tempo: f32, dt: f32, som: Vec<f32>,
    quadra: ID3D11Buffer, /** Os vértices de tudo, em fila: quanto cabe, e até onde já foi usado. */ pontos: Option<(ID3D11Buffer, usize, usize)>, indices: Option<(ID3D11Buffer, usize, usize)>, mistura: [ID3D11BlendState; 4], amostra: [ID3D11SamplerState; 4], corte: ID3D11RasterizerState, preta: Rc<Textura>,
    /** O que não deu para fazer, para contar a quem usa. */ pub avisos: Vec<String>, pub sons: Vec<Som>, roteiros: Option<Roteiros>, /** Quanto os roteiros custam, o tempo que eles ainda não viram, e se estão no passo econômico. */ folego: (f32, f32, bool), apertado: bool, mandados: Vec<Rc<Mandado>>, ouve: bool, musica: bool, /** Segundos nos roteiros e no quadro inteiro, somados. */ pub gasto: [f32; 2], pais: Vec<Option<usize>>, filmes: Vec<Rc<crate::filme::Filme>>, /** Algum roteiro mexe nos vídeos? */ dirige: bool, /** Atalhos que a pessoa clicou, pelo nome da opção. */ pub abrir_atalhos: Vec<String>, /** Mistura, fundo e corte emprestados do passe final. */ por_cima: Option<(Mistura, (bool, bool), bool)>, /** A camada da vez é de pixels grandes, que não se borram? */ dura: bool, /** Onde os roteiros guardam recordes e afins, e quando foi salvo. */ memoria: Option<PathBuf>, salvou: std::time::Instant, /** Só tocam quando um roteiro manda. */ pub sons_calados: Vec<Som>, /** Sons que os roteiros mandaram tocar ou parar, pela camada do som. */ pub toques: Vec<(usize, bool)>, botao: bool, escutam: Vec<usize>, oficina: Option<Box<Oficina>>, /** Dos modelos, só os pedaços cheios ou só os vazados. */ so_cheios: Option<bool>, mundo: Option<Mundo>, /** A tela com as versões reduzidas, feita quando alguém pede. */ mole: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
}
#[derive(Clone, Debug)]
pub struct Som { /** De que camada é. */ pub camada: usize, calado: bool, /** O primeiro arquivo, como veio: mp3, ogg... */ pub dados: Vec<u8>, pub arquivos: Vec<String>, pub volume: f32, pub repete: bool }

/// O que fica à mão quando os roteiros criam camadas no meio do caminho.
struct Oficina { f: Fonte, opcoes: Value, texturas: HashMap<String, Option<Rc<Textura>>>, textos: HashMap<String, std::result::Result<Rc<Fontes>, String>>, prontos: HashMap<(String, Combos), std::result::Result<Rc<Etapas>, String>>, modelos: HashMap<String, std::result::Result<Rc<Pecas>, String>>, luz: (bool, bool, [(&'static str, i64); 2]), medida: ([f32; 2], f32) }
struct Obra<'a> { /** Tem placa de vídeo de verdade. */ forte: bool, filmes: Vec<Rc<crate::filme::Filme>>, d: &'a ID3D11Device, c: &'a ID3D11DeviceContext, f: &'a Fonte, opcoes: &'a Value, texturas: HashMap<String, Option<Rc<Textura>>>, textos: HashMap<String, std::result::Result<Rc<Fontes>, String>>, prontos: HashMap<(String, Combos), std::result::Result<Rc<Etapas>, String>>, preta: Rc<Textura>, avisos: Vec<String>, modelos: HashMap<String, std::result::Result<Rc<Pecas>, String>>, /** Tem luz, e coisa polida, na cena? */ acesa: bool, reflete: bool, neblina: [(&'static str, i64); 2] }

/// Falso quando quem desenha é o processador, pelo Windows.
fn placa(d: &ID3D11Device) -> bool { unsafe { d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetDesc()).map_or(true, |x| (x.VendorId, x.DeviceId) != (0x1414, 0x8c)) } }
pub fn alvo_novo(d: &ID3D11Device, l: u32, a: u32, f: DXGI_FORMAT) -> Result<(ID3D11Texture2D, ID3D11RenderTargetView, ID3D11ShaderResourceView)> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC { Width: l.max(1), Height: a.max(1), MipLevels: 1, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, ..Default::default() };
        let (mut t, mut r, mut s) = (None, None, None);
        d.CreateTexture2D(&desc, None, Some(&mut t))?;
        let t = t.unwrap();
        d.CreateRenderTargetView(&t, None, Some(&mut r))?;
        d.CreateShaderResourceView(&t, None, Some(&mut s))?;
        Ok((t, r.unwrap(), s.unwrap()))
    }
}
fn alvo_mole(d: &ID3D11Device, l: u32, a: u32) -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
    unsafe {
        let (mut t, mut s) = (None, None);
        d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: l, Height: a, MipLevels: 0, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32, ..Default::default() }, None, Some(&mut t))?;
        let t = t.unwrap(); d.CreateShaderResourceView(&t, None, Some(&mut s))?;
        Ok((t, s.unwrap()))
    }
}
impl Alvo { fn novo(d: &ID3D11Device, l: u32, a: u32, f: DXGI_FORMAT) -> Result<Self> { let (t, rtv, srv) = alvo_novo(d, l, a, f)?;
    // A memória vem com o que a cena anterior deixou: a água e a fumaça partiriam daquele lixo.
    unsafe { if let Ok(c) = d.GetImmediateContext() { c.ClearRenderTargetView(&rtv, &[0.0; 4]) } }
    Ok(Self { t, rtv, srv, l: l.max(1), a: a.max(1) }) } }
fn formato(t: &str) -> DXGI_FORMAT { match t { "rgba16f" | "rgba16161616f" => DXGI_FORMAT_R16G16B16A16_FLOAT, "rg1616f" => DXGI_FORMAT_R16G16_FLOAT, "r16f" => DXGI_FORMAT_R16_FLOAT, "rg88" => DXGI_FORMAT_R8G8_UNORM, "r8" => DXGI_FORMAT_R8_UNORM, "rgba1010102" => DXGI_FORMAT_R10G10B10A2_UNORM, _ => DXGI_FORMAT_R8G8B8A8_UNORM } }
unsafe fn buffer(d: &ID3D11Device, n: usize, tipo: D3D11_BIND_FLAG, dados: Option<&[u8]>) -> Result<ID3D11Buffer> {
    let mut b = None;
    d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: n as u32, Usage: if dados.is_some() { D3D11_USAGE_DEFAULT } else { D3D11_USAGE_DYNAMIC }, BindFlags: tipo.0 as u32, CPUAccessFlags: if dados.is_some() { 0 } else { D3D11_CPU_ACCESS_WRITE.0 as u32 }, ..Default::default() }, dados.map(|x| D3D11_SUBRESOURCE_DATA { pSysMem: x.as_ptr() as _, ..Default::default() }).as_ref().map(|x| x as *const _), Some(&mut b))?;
    Ok(b.unwrap())
}
/// Escreve depois do que já está lá, e diz onde. Só quando enche é que pede um pacote novo.
unsafe fn na_fila<T: Copy>(c: &ID3D11DeviceContext, (b, cabe, usado): &mut (ID3D11Buffer, usize, usize), v: &[T]) -> Result<usize> {
    let novo = *usado == 0 || *usado + v.len() > *cabe; let de = if novo { 0 } else { *usado };
    let mut m = D3D11_MAPPED_SUBRESOURCE::default(); c.Map(&*b, 0, if novo { D3D11_MAP_WRITE_DISCARD } else { D3D11_MAP_WRITE_NO_OVERWRITE }, 0, Some(&mut m))?;
    std::ptr::copy_nonoverlapping(v.as_ptr(), (m.pData as *mut T).add(de), v.len()); c.Unmap(&*b, 0);
    *usado = de + v.len(); Ok(de)
}
/// Um vértice serve para tudo: lugar, textura, cor e o que é das partículas.
const PASSO: usize = 18;
type Vertice = [f32; PASSO];
fn onde_mora(nome: &str) -> usize { match nome { "A_POSITION" | "A_POSITIONVEC4" => 0, "A_TEXCOORD" | "A_TEXCOORDVEC4" => 4, "A_COLOR" => 8, "A_TEXCOORDVEC4C1" => 12, "A_TEXCOORDC2" => 16, _ => 0 } }
/// O mesmo, na malha de um modelo.
fn mundo_mora(nome: &str) -> usize { match nome { "A_NORMAL" => 3, "A_TANGENT4" => 6, "A_TEXCOORD" | "A_TEXCOORDVEC4" => 10, _ => 0 } }
fn floats(v: &[f32]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as _, v.len() * 4) } }

fn de_base64(t: &str) -> Option<Vec<u8>> {
    let (mut r, mut n, mut b) = (Vec::with_capacity(t.len() * 3 / 4), 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' => break, b'\r' | b'\n' => continue, _ => return None };
        n = n << 6 | v as u32; b += 6;
        if b >= 8 { b -= 8; r.push((n >> b) as u8) }
    }
    Some(r)
}
impl Obra<'_> {
    /// A imagem que a pessoa pôs numa opção, ou o ícone do atalho dela.
    fn da_pessoa(&mut self, opcao: &str) -> Option<Rc<Textura>> {
        let k = format!("\0{opcao}");
        if let Some(t) = self.texturas.get(&k) { return t.clone() }
        let o = &self.opcoes[opcao];
        let nome = o["imagem"].as_str().or_else(|| if o["type"] == "usershortcut" { None } else { o["value"].as_str() }).filter(|n| !n.trim().is_empty())?;
        let b = match nome.strip_prefix("data:").and_then(|n| n.split_once("base64,")) { Some((_, n)) => de_base64(n), None if Path::new(nome).is_absolute() => std::fs::read(nome).ok(), None => self.f.ler(nome) };
        let t = b.and_then(|b| Textura::de_imagem(self.d, self.c, &b).ok()).map(Rc::new);
        if t.is_none() { self.avisos.push(format!("{opcao}: a imagem escolhida não abriu")) }
        self.texturas.insert(k, t.clone());
        t
    }
    fn textura(&mut self, nome: &str) -> Option<Rc<Textura>> {
        if let Some(t) = self.texturas.get(nome) { return t.clone() }
        let t = self.f.ler(&format!("materials/{nome}.tex")).and_then(|b| textura::abrir(&b)).and_then(|b| {
            let t = if b.video { Textura::filmar(self.d, &b) } else { Textura::subir(self.d, self.c, &b).map(|mut t| { if nome.contains("masks/") { t.mascarar(&b) } t }) };
            if let Ok(Some(f)) = t.as_ref().map(|t| t.filme.clone()) { self.filmes.push(f) }
            t.map_err(|e| self.avisos.push(format!("{nome}: {}", e.message()))).ok()
        }).map(Rc::new);
        if t.is_none() { self.avisos.push(format!("falta a textura {nome}")) }
        self.texturas.insert(nome.into(), t.clone());
        t
    }
    fn le(&mut self, nome: &str, folhas: &[String], eu: i64) -> Option<Le> {
        if nome == "previous" { return Some(Le::Antes) }
        if let Some(i) = folhas.iter().position(|f| f == nome) { return Some(Le::Folha(i)) }
        if nome == "_rt_FullFrameBuffer" { return Some(Le::Tela) }
        if nome == "_rt_MipMappedFrameBuffer" { return Some(Le::TelaMole) }
        if nome == "_rt_Reflection" { return Some(Le::Espelho) }
        if let Some(r) = nome.strip_prefix("_rt_imageLayerComposite_") { let id = r.split('_').next()?.parse().ok()?; return Some(if id == eu { Le::Antes } else { Le::Camada(id) }) }
        if nome.starts_with("_rt_") || nome.starts_with("_alias_") { return Some(Le::Preta) }
        self.textura(nome).map(Le::Fixa)
    }
    fn etapas(&mut self, nome: &str, combos: Combos) -> std::result::Result<Rc<Etapas>, String> {
        let t = match self.textos.get(nome) { Some(t) => t.clone(), None => { let t = shader::ler(self.f, nome).map(Rc::new); self.textos.insert(nome.into(), t.clone()); t } }?;
        let k = (nome.to_string(), combos);
        if let Some(p) = self.prontos.get(&k) { return p.clone() }
        let r = shader::do_disco(&t, &k.1).and_then(|p| Etapas::subir(self.d, p, k.1.contains_key("MODELO_3D")).map(|#[allow(unused_mut)] mut e| { #[cfg(feature = "medir")] { e.nome = nome.into() } Rc::new(e) }).map_err(|e| e.message()));
        self.prontos.insert(k, r.clone());
        r
    }
    /// Um passe: o do material, com o que a cena muda por cima.
    fn passe(&mut self, m: &Value, extra: &Value, bind: &Value, folhas: &[String], eu: i64, mais: &[(&str, i64)]) -> std::result::Result<Passe, String> {
        // Opções da pessoa presas direto ao material: a opção, e o valor do shader que ela muda.
        let presos = |v: &Value| -> Option<Value> { let p = v["usershadervalues"].as_object().filter(|p| !p.is_empty())?; let mut v = v.clone(); if !v["constantshadervalues"].is_object() { v["constantshadervalues"] = json!({}) } for (opcao, valor) in p { if let (Some(n), Some(x)) = (valor.as_str(), self.opcoes[opcao].get("value")) { v["constantshadervalues"][n] = x.clone(); } } Some(v) };
        let (m2, extra2) = (presos(m), presos(extra)); let (m, extra) = (m2.as_ref().unwrap_or(m), extra2.as_ref().unwrap_or(extra));
        let nome = m["shader"].as_str().ok_or("material sem shader")?;
        let t = match self.textos.get(nome) { Some(t) => t.clone(), None => { let t = shader::ler(self.f, nome).map(Rc::new); self.textos.insert(nome.into(), t.clone()); t } }?;
        let mut le: [Option<Le>; 10] = Default::default();
        let mut combos = t.padroes.clone();
        for a in &t.anotadas { if let Some(i) = qual_textura(&a.nome) {
            let da_cena = |v: &Value| v["textures"][i].as_str().filter(|s| !s.is_empty()).map(str::to_string);
            if let Some(k) = extra["usertextures"][i]["name"].as_str().and_then(|n| match n { "$mediaThumbnail" => Some(0), "$mediaPreviousThumbnail" => Some(1), _ => None }) {
                let senao = da_cena(extra).or_else(|| da_cena(m)).and_then(|n| self.textura(&n));
                le[i] = Some(Le::Capa(k, senao));
                if !a.combo.is_empty() { combos.insert(a.combo.to_uppercase(), 1); }
            } else if let Some(x) = [extra, m].iter().find_map(|v| { let u = &v["usertextures"][i]; u.as_str().or(u["name"].as_str()) }).filter(|n| !n.starts_with('$')).and_then(|n| self.da_pessoa(n)) {
                le[i] = Some(Le::Fixa(x));
                if !a.combo.is_empty() { combos.insert(a.combo.to_uppercase(), 1); }
            } else if let Some(n) = da_cena(extra).or_else(|| da_cena(m)) {
                le[i] = self.le(&n, folhas, eu);
                if le[i].is_some() && !a.combo.is_empty() { combos.insert(a.combo.to_uppercase(), 1); }
            } else if let Some(n) = a.padrao.as_ref().and_then(|p| p.as_str()).filter(|s| !s.is_empty()) { le[i] = self.le(n, folhas, eu) }
        } }
        for a in t.anotadas.iter().filter(|a| !a.partes.is_empty()) { if let Some(Le::Fixa(x)) = qual_textura(&a.nome).and_then(|i| le[i].as_ref()) { for (k, c) in a.partes.iter().enumerate() { if x.partes >> k & 1 == 1 && !c.is_empty() { combos.insert(c.clone(), 1); } } } }
        for b in bind.as_array().into_iter().flatten() { if let (Some(n), Some(i)) = (b["name"].as_str(), b["index"].as_u64()) { if i < 10 { le[i as usize] = self.le(n, folhas, eu) } } }
        for v in [m, extra] { for (c, n) in v["combos"].as_object().into_iter().flatten() { let n = resolver(n, self.opcoes); if let Some(n) = n.as_i64().or(n.as_str().and_then(|s| s.parse().ok())).or(n.as_bool().map(|b| b as i64)) { combos.insert(c.to_uppercase(), n); } } }
        for (c, n) in mais { combos.insert(c.to_string(), *n); }
        // Luz e reflexo pedem peças que o próprio programa escreve na hora.
        let modelo = combos.get("MODELO_3D") == Some(&1);
        for c in ["LIGHTING", "REFLECTION", "FOG", "HDR", "PUPPET_VIRTUAL_DEPTH"] { if !(c == "LIGHTING" && self.acesa || c == "REFLECTION" && self.reflete) { combos.insert(c.into(), 0); } }
        for (c, v) in self.neblina { combos.insert(c.into(), v); }
        if self.neblina.iter().any(|n| n.1 == 1) && t.padroes.get("FOG") == Some(&1) { combos.insert("FOG".into(), 1); }
        for (i, l) in le.iter().enumerate() { if let Some(Le::Fixa(t)) = l { combos.insert(format!("TEX{i}FORMAT"), t.formato as i64); if i == 0 && !t.quadros.is_empty() { combos.insert("SPRITESHEET".into(), 1); } } }
        if !matches!(&le[0], Some(Le::Fixa(t)) if !t.quadros.is_empty()) { combos.insert("SPRITESHEET".into(), 0); }
        let mut valores = HashMap::new();
        for a in t.anotadas.iter().filter(|a| !a.tipo.starts_with("sampler")) {
            // O nome exato ganha: um efeito que mudou de versão guarda sobras com a letra trocada ("Strength" ao lado de "strength").
            let acha = |v: &Value| { let o = v["constantshadervalues"].as_object()?; [&a.material, &a.rotulo].into_iter().filter(|n| !n.is_empty()).find_map(|n| o.get(n.as_str())).or_else(|| o.iter().find(|(k, _)| !a.material.is_empty() && k.eq_ignore_ascii_case(&a.material) || !a.rotulo.is_empty() && k.eq_ignore_ascii_case(&a.rotulo)).map(|x| x.1)).cloned() };
            let p = a.padrao.as_ref().map(numeros).unwrap_or_default();
            if let Some(v) = acha(extra).or_else(|| acha(m)) { valores.insert(a.nome.clone(), Vivo::novo(&v, self.opcoes, &p)); } else if !p.is_empty() { valores.insert(a.nome.clone(), Vivo::fixo(&p)); }
        }
        let apelidos = Rc::new(t.anotadas.iter().filter(|a| !a.tipo.starts_with("sampler")).flat_map(|a| [&a.material, &a.rotulo].into_iter().filter(|n| !n.is_empty()).map(|n| (n.to_lowercase(), a.nome.clone()))).collect());
        let onde = crate::retalho::quem_manda(nome, &t.frag, |c| combos.get(c) == Some(&1));
        let mexe = onde.and_then(|(i, _)| match &le[i] { Some(Le::Fixa(t)) => t.mascara.clone(), _ => None });
        Ok(Passe { mexe, rumo: onde.unwrap_or_default(), e: self.etapas(nome, combos)?, valores, apelidos, simples: false, le, alvo: None, mistura: mistura(m["blending"].as_str().unwrap_or("normal")), fundo: (m["depthtest"].as_str().map_or(modelo, |x| x == "enabled"), m["depthwrite"].as_str().map_or(modelo, |x| x == "enabled")), corta: modelo && m["cullmode"].as_str() != Some("nocull") })
    }
    fn material(&self, nome: &str) -> std::result::Result<Vec<Value>, String> { self.f.json(nome).and_then(|m| m["passes"].as_array().cloned()).filter(|p| !p.is_empty()).ok_or(format!("falta o material {nome}")) }
    fn efeito(&mut self, e: &Value, l: u32, a: u32, eu: i64) -> std::result::Result<Efeito, String> {
        let nome = e["file"].as_str().ok_or("efeito sem arquivo")?;
        let j = self.f.json(nome).ok_or(format!("falta o efeito {nome}"))?;
        let (mut nomes, mut folhas) = (vec![], vec![]);
        for f in j["fbos"].as_array().into_iter().flatten() {
            let esc = f["scale"].as_f64().unwrap_or(1.0).max(0.01);
            let (mut fl, mut fa) = (l as f64 / esc, a as f64 / esc);
            if let Some(m) = f["fit"].as_f64() { let k = (m / fl.max(fa)).min(1.0); fl *= k; fa *= k }
            nomes.push(f["name"].as_str().unwrap_or_default().to_string());
            folhas.push(Alvo::novo(self.d, fl.round() as u32, fa.round() as u32, formato(f["format"].as_str().unwrap_or_default())).map_err(|e| e.message())?);
        }
        let acha = |v: &Value| v.as_str().and_then(|n| nomes.iter().position(|x| x == n));
        let mut passos = vec![];
        let mut n = 0;
        for p in j["passes"].as_array().into_iter().flatten() {
            match p["command"].as_str() {
                Some("copy") => { if let Some(para) = acha(&p["target"]) { passos.push(Comando::Copia { de: acha(&p["source"]), para }) } continue }
                Some("swap") => { if let (Some(a), Some(b)) = (acha(&p["target"]), acha(&p["source"])) { passos.push(Comando::Troca(a, b)) } continue }
                _ => {}
            }
            for m in self.material(p["material"].as_str().unwrap_or_default())? {
                let mut x = self.passe(&m, &e["passes"][n], &p["bind"], &nomes, eu, &[])?;
                n += 1;
                if x.le[0].is_none() && x.e.p.ps.texturas.contains(&0) { x.le[0] = Some(Le::Antes) }
                x.alvo = acha(&p["target"]);
                passos.push(Comando::Passe(x));
            }
        }
        let visivel = resolver(&e["visible"], self.opcoes);
        let manda = e["visible"]["script"].as_str().map(|c| Rc::new(Mandado { codigo: c.into(), props: props(&e["visible"], self.opcoes), anim: Value::Null, agora: vec![sim(&visivel, true) as u8 as f32].into() }));
        Ok(Efeito { nome: e["name"].as_str().unwrap_or_default().into(), arquivo: nome.into(), visivel, manda, folhas, passos })
    }
}
impl Efeito { fn ligado(&self) -> bool { self.manda.as_ref().map_or_else(|| sim(&self.visivel, true), |m| m.agora.borrow().first().is_none_or(|n| *n != 0.0)) } }
fn qual_textura(nome: &str) -> Option<usize> { nome.strip_prefix("g_Texture").and_then(|n| n.parse().ok()).filter(|n| *n < 10) }
impl Etapas {
    fn subir(d: &ID3D11Device, p: Pronto, modelo: bool) -> Result<Self> {
        unsafe {
            let (mut vs, mut ps, mut forma) = (None, None, None);
            d.CreateVertexShader(&p.vs.codigo, None, Some(&mut vs))?;
            d.CreatePixelShader(&p.ps.codigo, None, Some(&mut ps))?;
            // O nome guarda o número do fim à parte: "A_TEXCOORDVEC4C1" é "A_TEXCOORDVEC4C", 1.
            let nomes: Vec<(std::ffi::CString, u32, usize, usize, bool)> = p.entradas.iter().map(|(n, q, inteiro)| { let b = n.trim_end_matches(|c: char| c.is_ascii_digit()); (std::ffi::CString::new(b).unwrap(), n[b.len()..].parse().unwrap_or(0), if modelo { mundo_mora(n) } else { onde_mora(n) }, *q, *inteiro) }).collect();
            let desc: Vec<D3D11_INPUT_ELEMENT_DESC> = nomes.iter().map(|(n, i, o, q, inteiro)| D3D11_INPUT_ELEMENT_DESC { SemanticName: PCSTR(n.as_ptr() as _), SemanticIndex: *i, Format: match (q, inteiro) { (1, _) => DXGI_FORMAT_R32_FLOAT, (2, _) => DXGI_FORMAT_R32G32_FLOAT, (3, _) => DXGI_FORMAT_R32G32B32_FLOAT, (_, true) => DXGI_FORMAT_R32G32B32A32_UINT, _ => DXGI_FORMAT_R32G32B32A32_FLOAT }, InputSlot: 0, AlignedByteOffset: *o as u32 * 4, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, InstanceDataStepRate: 0 }).collect();
            if !desc.is_empty() { d.CreateInputLayout(&desc, &p.vs.codigo, Some(&mut forma))? }
            let b = |n: usize| if n > 0 { buffer(d, n.next_multiple_of(16), D3D11_BIND_CONSTANT_BUFFER, None).map(Some) } else { Ok(None) };
            Ok(Self { #[cfg(feature = "medir")] nome: String::new(), olha: p.vs.texturas.iter().chain(&p.ps.texturas).filter(|i| **i < 32).fold(0, |v, i| v | 1 << i), bv: b(p.vs.tamanho)?, bp: b(p.ps.tamanho)?, vs: vs.unwrap(), ps: ps.unwrap(), forma, modelo, acesa: p.ps.valores.iter().chain(&p.vs.valores).any(|v| v.nome.starts_with("v3_") || v.nome.starts_with("g_Lights")), p })
        }
    }
}

/// O que um passe sabe do lugar onde está.
struct Volta<'a> { fundo: bool, mvp: M4, modelo: M4, cor: [f32; 4], antes: Option<&'a ID3D11ShaderResourceView>, antes_tam: [f32; 2], folhas: &'a [Alvo], alvo: (&'a ID3D11RenderTargetView, u32, u32), var: [[f32; 4]; 2], mvp_de_verdade: M4 }

impl Cena {
    /// `pasta`: a da cena. `comuns`: a `assets` do Wallpaper Engine. `l` e `a`: a tela, em pixels.
    pub fn abrir(d: &ID3D11Device, c: &ID3D11DeviceContext, pasta: &Path, comuns: &Path, escolhas: &serde_json::Map<String, Value>, l: u32, a: u32) -> std::result::Result<Self, String> {
        let f = Fonte::abrir(pasta, comuns)?;
        let projeto = std::fs::read_to_string(pasta.join("project.json")).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        let nome = projeto["file"].as_str().unwrap_or("scene.json");
        let s = f.json(nome).or_else(|| f.json("scene.json")).or_else(|| f.json("gifscene.json")).ok_or("Não achei a cena dentro do pacote.")?;
        // As opções do autor, com o que a pessoa mudou por cima.
        let mut opcoes = projeto["general"]["properties"].clone();
        for (n, x) in escolhas { if let Some(o) = opcoes.get_mut(n).and_then(Value::as_object_mut) { if x["imagem"].is_string() { o.insert("imagem".into(), x["imagem"].clone()); } o.insert("value".into(), if x.is_object() { x["value"].clone() } else { x.clone() }); } }
        let memoria = crate::roteiro::LEMBRA.get().and_then(|d| Some(d.join(format!("{}.json", pasta.file_name()?.to_string_lossy()))));
        let e = |e: Error| e.message();
        let branca = |v: u8| Textura::subir(d, c, &textura::Bruta { formato: 0, marcas: 0, l: 4, a: 4, il: 4, ia: 4, imagens: vec![vec![textura::Nivel { l: 4, a: 4, dados: [v, v, v, 255].repeat(16) }]], quadros: vec![], video: false }).map(Rc::new);
        let mut o = Obra { forte: placa(d), filmes: vec![], d, c, f: &f, opcoes: &opcoes, texturas: HashMap::new(), textos: HashMap::new(), prontos: HashMap::new(), preta: branca(0).map_err(e)?, avisos: vec![], modelos: HashMap::new(), acesa: false, reflete: false, neblina: [("FOG_DIST", 0), ("FOG_HEIGHT", 0)] };
        let g = &s["general"];
        let n = |c: &str, p: f32| numeros(&resolver(&g[c], &opcoes)).first().copied().unwrap_or(p);
        let liga = |c: &str| sim(&resolver(&g[c], &opcoes), false);
        let tres = g["orthogonalprojection"].is_null();
        let tem = |c: &str| s["objects"].as_array().into_iter().flatten().any(|j| !j[c].is_null());
        // Modelo e luz pedem o mundo, mesmo numa cena plana.
        let com_mundo = tres || tem("model") || tem("light");
        (o.acesa, o.reflete) = (com_mundo, com_mundo);
        o.neblina = [("FOG_DIST", (com_mundo && liga("fogdistance")) as i64), ("FOG_HEIGHT", (com_mundo && liga("fogheight")) as i64)];
        let auto = sim(&g["orthogonalprojection"]["auto"], false);
        let tam = if tres { [l as f32, a as f32] } else if auto { s["objects"].as_array().into_iter().flatten().find_map(|j| { let m = f.json(j["image"].as_str()?)?; let q = numeros(&j["size"]); if q.len() > 1 { return Some([q[0], q[1]]) } let mat = f.json(m["material"].as_str()?)?; let t = textura::abrir(&f.ler(&format!("materials/{}.tex", mat["passes"][0]["textures"][0].as_str()?))?)?; Some(t.quadros.first().map_or([t.il as f32, t.ia as f32], |q| [q.lx, q.ay])) }).unwrap_or([l as f32, a as f32]) } else { [numeros(&g["orthogonalprojection"]["width"]).first().copied().unwrap_or(1920.0), numeros(&g["orthogonalprojection"]["height"]).first().copied().unwrap_or(1080.0)] };
        // Enche a tela sem esticar: o que sobra fica de fora, igual dos dois lados.
        // A camada de câmera, quando tem, aproxima ou afasta também.
        let da_camera = s["objects"].as_array().into_iter().flatten().find(|j| !j["camera"].is_null()).and_then(|j| numeros(&resolver(&j["zoom"], o.opcoes)).first().copied()).filter(|z| *z > 0.0).unwrap_or(1.0).max(0.01);
        let k = if tres { 0.0 } else { (tam[0] / l as f32).min(tam[1] / a as f32) / n("zoom", 1.0).max(0.01) / da_camera };
        let (vl, va) = (l as f32 * k, a as f32 * k);
        let vista = vezes(&mover(-tam[0] / 2.0, -tam[1] / 2.0, 0.0), &{ let mut m = escalar(2.0 / vl, 2.0 / va, -0.00005); m[3][2] = 0.5; m });
        // A câmera fica a mil passos, ou onde a lente do autor mandar: no plano da cena, as duas vistas dão no mesmo.
        let longe = match n("perspectiveoverridefov", 0.0) { f if f > 0.0 => tam[1] / 2.0 / (f.to_radians() / 2.0).tan(), _ => 1000.0 };
        let olho = [tam[0] / 2.0, tam[1] / 2.0, longe];
        let vista_funda = vezes(&mover(-tam[0] / 2.0, -tam[1] / 2.0, 0.0), &{ let mut m = escalar(2.0 / vl, 2.0 / va, 0.0); m[2][2] = -0.5 / longe; m[2][3] = -1.0 / longe; m[3][2] = 0.5; m });
        let cor = numeros(&resolver(&g["clearcolor"], &opcoes));
        let mut camadas = vec![]; let mut sons = vec![];
        let vazia = vec![];
        for (i, j) in s["objects"].as_array().unwrap_or(&vazia).iter().enumerate() {
            let id = j["id"].as_i64().unwrap_or(-(i as i64) - 1);
            let mut q = Self::vazia(j, id, &opcoes);
            let feito = if let Some(m) = j["image"].as_str() { Self::imagem(&mut o, &mut q, j, m, tam, [l, a], k) }
                else if !j["text"].is_null() { Self::texto(&mut o, &mut q, j, [l, a], k) }
                else if let Some(p) = j["particle"].as_str() { Self::particula(&mut o, &mut q, j, p) }
                else if let Some(m) = j["model"].as_str() { Self::modelo3(&mut o, &mut q, j, m) }
                else {
                    if let Some(x) = j["sound"].as_array() { if q.visivel { sons.push(Som { camada: i, calado: sim(&j["startsilent"], false), dados: vec![], arquivos: x.iter().filter_map(|s| s.as_str().map(str::to_string)).collect(), volume: numeros(&resolver(&j["volume"], &opcoes)).first().copied().unwrap_or(1.0), repete: j["playbackmode"].as_str() != Some("single") }) } }
                    Ok(())
                };
            if let Err(e) = feito { o.avisos.push(format!("{}: {e}", q.nome)) }
            camadas.push(q);
        }
        // Escondida, mas outra camada lê dela: tem de ser desenhada à parte.
        let mut usadas = vec![];
        for q in &camadas { if let Tipo::Imagem { base, efeitos, .. } = &q.tipo { for p in std::iter::once(base).chain(efeitos.iter().flat_map(|e| e.passos.iter().filter_map(|p| if let Comando::Passe(p) = p { Some(p) } else { None }))) { for x in p.le.iter().flatten() { if let Le::Camada(i) = x { usadas.push(*i) } } } } }
        for q in &mut camadas { q.usada = usadas.contains(&q.id) }
        // Os roteiros: os das camadas, e os pendurados nos valores dos efeitos.
        let (mut roteiros, mut mandados) = (vec![], vec![]);
        for (i, q) in camadas.iter_mut().enumerate() {
            let j = &s["objects"][i];
            for (campo, v) in [("origin", &mut q.origem), ("scale", &mut q.escala), ("angles", &mut q.giro), ("color", &mut q.cor), ("alpha", &mut q.alfa)] { if let Some(m) = v.roteiro.take() { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: campo.into(), num: None, efeito: None, valor: vec![], anim: m.anim.clone() }) } }
            for campo in ["visible", "text"] { if let Some(c) = j[campo]["script"].as_str() { roteiros.push(Um { codigo: c.into(), props: props(&j[campo], &opcoes), camada: i, campo: campo.into(), num: None, efeito: None, valor: vec![], anim: Value::Null }) } }
            if let Tipo::Imagem { efeitos, .. } = &q.tipo { for (k, m) in efeitos.iter().enumerate().filter_map(|(k, e)| Some((k, e.manda.as_ref()?))) { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: "visible".into(), num: Some(mandados.len()), efeito: Some(k), valor: m.agora.borrow().clone(), anim: Value::Null }); mandados.push(m.clone()) } }
            // Os do próprio material, que vêm escritos no arquivo dele.
            let materiais: Vec<&Passe> = match &q.tipo { Tipo::Imagem { base, .. } => vec![base], Tipo::Modelo { partes, .. } => partes.iter().map(|p| &p.0).collect(), _ => vec![] };
            for (n, m) in materiais.iter().flat_map(|p| &p.valores).filter_map(|(n, v)| Some((n, v.roteiro.as_ref()?))) { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: n.clone(), num: Some(mandados.len()), efeito: None, valor: m.agora.borrow().clone(), anim: m.anim.clone() }); mandados.push(m.clone()) }
            if let Tipo::Imagem { efeitos, .. } = &q.tipo { for (k, p) in efeitos.iter().enumerate().flat_map(|(k, e)| e.passos.iter().map(move |p| (k, p))) { if let Comando::Passe(p) = p { for (n, v) in &p.valores { if let Some(m) = &v.roteiro { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: n.clone(), num: Some(mandados.len()), efeito: Some(k), valor: m.agora.borrow().clone(), anim: m.anim.clone() }); mandados.push(m.clone()) } } } } }
        }
        let ouve = roteiros.iter().any(|r| r.codigo.contains("registerAudioBuffers")) || camadas.iter().any(|q| if let Tipo::Imagem { efeitos, .. } = &q.tipo { efeitos.iter().flat_map(|e| &e.passos).any(|p| matches!(p, Comando::Passe(p) if p.e.p.vs.valores.iter().chain(&p.e.p.ps.valores).any(|v| v.nome.starts_with("g_AudioSpectrum")))) } else { false });
        let musica = roteiros.iter().any(|r| r.codigo.contains("export function media"));
        let roteiros = if roteiros.is_empty() { None } else {
            let c: Vec<Value> = camadas.iter().enumerate().map(|(i, q)| { let j = &s["objects"][i]; json!({ "som": j["sound"].is_array(), "efeitos": q.efeitos_para_roteiro(), "nome": q.nome, "id": q.id, "pai": q.pai, "origin": texto_de(&q.origem.v3(0.0)), "scale": texto_de(&q.escala.v3(0.0)), "angles": texto_de(&q.giro.v3(0.0).map(f32::to_degrees)), "color": texto_de(&q.cor.v3(0.0)), "alpha": q.alfa.n(0.0), "visible": q.visivel, "text": q.texto.as_ref().map(|t| t.agora.clone()), "size": texto_de(&q.tam), "fundo": texto_de(&q.fundo), "pointsize": numeros(&j["pointsize"]).first(), "quadros": if let Tipo::Imagem { base, .. } = &q.tipo { if let Some(Le::Fixa(t)) = &base.le[0] { t.quadros.len() } else { 0 } } else { 0 }, "h": j["horizontalalign"].as_str(), "v": j["verticalalign"].as_str() }) }).collect();
            let u: Value = Value::Object(opcoes.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.get("value")?.clone()))).collect());
            Roteiros::novo(&roteiros, Value::Array(c), tam, [l as f32, a as f32], u, memoria.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object).unwrap_or_default()).map_err(|e| o.avisos.push(format!("roteiros: {e}"))).ok()
        };
        // As que os roteiros criam ao começar: barras de som, quase sempre.
        let (novas, ordem, escritos) = roteiros.as_ref().map(|r: &Roteiros| r.criadas()).unwrap_or_default();
        for j in &novas { let q = Self::nascer(&mut o, j, tam, [l, a], k); camadas.push(q) }
        for x in escritos { Self::escrever(&mut camadas, x) }
        let ordem = if ordem.len() == camadas.len() { ordem } else { (0..camadas.len()).collect() };
        let bruto = DXGI_FORMAT_R8G8B8A8_UNORM;
        let mundo = if com_mundo { Some(Mundo::novo(&mut o, &s, &camadas, tres, l, a)?) } else { None };
        let brilho = if liga("bloom") {
            let v = |c: &str, p: f32| (c.to_string(), json!(n(c, p)));
            let extra = json!({ "constantshadervalues": BTreeMap::from([v("bloomstrength", 2.0), v("bloomthreshold", 0.65)]) });
            let mut faz = || -> std::result::Result<Brilho, String> {
                let mut um = |n: &str, folha: &str| { let m = o.material(&format!("materials/util/{n}.json"))?; let mut p = o.passe(&m[0], &extra, &Value::Null, &[folha.into()], 0, &[])?; p.mistura = Mistura::Tapa; Ok::<_, String>(p) };
                let passes = [um("downsample_quarter_bloom", "")?, um("downsample_eighth_blur_v", "_rt_4FrameBuffer")?, um("blur_h_bloom", "_rt_8FrameBuffer")?, um("combine_ldr", "_rt_Bloom")?];
                let al = |k: u32| Alvo::novo(d, l / k, a / k, bruto).map_err(|e| e.message());
                Ok(Brilho { a: [al(4)?, al(8)?, al(8)?], passes })
            };
            faz().map_err(|e| o.avisos.push(format!("brilho: {e}"))).ok()
        } else { None };
        let (preta, avisos, filmes) = (o.preta.clone(), std::mem::take(&mut o.avisos), std::mem::take(&mut o.filmes));
        let cria = s["objects"].to_string().contains("createLayer").then(|| (std::mem::take(&mut o.texturas), std::mem::take(&mut o.textos), std::mem::take(&mut o.prontos), std::mem::take(&mut o.modelos), (o.acesa, o.reflete, o.neblina)));
        drop(o);
        let bl = |m: Mistura| unsafe {
            let mut b = D3D11_BLEND_DESC::default();
            let (s, t, sa, ta) = match m { Mistura::Tapa => (D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_ONE, D3D11_BLEND_ZERO), Mistura::Normal => (D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA), Mistura::Soma => (D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_ONE), Mistura::Letra => (D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ZERO) };
            b.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: (m != Mistura::Tapa).into(), SrcBlend: s, DestBlend: t, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: sa, DestBlendAlpha: ta, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: 15 };
            let mut r = None; d.CreateBlendState(&b, Some(&mut r)).map(|_| r.unwrap())
        };
        let am = |rep: bool, lisa: bool| unsafe {
            let w = if rep { D3D11_TEXTURE_ADDRESS_WRAP } else { D3D11_TEXTURE_ADDRESS_CLAMP };
            let mut r = None; d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: if lisa { D3D11_FILTER_MIN_MAG_MIP_LINEAR } else { D3D11_FILTER_MIN_MAG_MIP_POINT }, AddressU: w, AddressV: w, AddressW: w, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 1, ..Default::default() }, Some(&mut r)).map(|_| r.unwrap())
        };
        unsafe {
            let mut corte = None;
            d.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: false.into(), ..Default::default() }, Some(&mut corte)).map_err(e)?;
            for s in &mut sons { s.dados = s.arquivos.first().and_then(|n| f.ler(n)).unwrap_or_default() }
            sons.retain(|s: &Som| !s.dados.is_empty());
            let (sons_calados, sons) = sons.into_iter().partition(|s| s.calado);
            let dirige = s["objects"].to_string().contains("getVideoTexture");
            let escutam = roteiros.as_ref().map(|r| r.escutam()).unwrap_or_default();
            let oficina = cria.map(|(texturas, textos, prontos, modelos, luz)| Box::new(Oficina { f, opcoes: opcoes.clone(), texturas, textos, prontos, modelos, luz, medida: (tam, k) }));
            Ok(Self { camadas, tela: Alvo::novo(d, l, a, bruto).map_err(e)?, copia: Alvo::novo(d, l, a, bruto).map_err(e)?, l, a, vista, fundo: [cor.first().copied().unwrap_or(0.0), cor.get(1).copied().unwrap_or(0.0), cor.get(2).copied().unwrap_or(0.0), 1.0], inteira: tam, treme: (liga("camerashake") && !tres).then(|| [n("camerashakespeed", 3.0), n("camerashakeamplitude", 0.5), n("camerashakeroughness", 1.0)]), capas: [None, None], parado: None, paralaxe: (liga("cameraparallax") && !tres).then(|| (n("cameraparallaxamount", 0.5), n("cameraparallaxmouseinfluence", 0.5), n("cameraparallaxdelay", 0.1))), mouse: [0.5; 2], cru: [0.5; 2], agua: [[0.5; 2]; 2], ordem, vista_funda, olho, brilho, tempo: 0.0, dt: 0.0, som: vec![0.0; 128],
                quadra: buffer(d, PASSO * 4 * 4, D3D11_BIND_VERTEX_BUFFER, None).map_err(e)?, pontos: None, indices: None, mistura: [bl(Mistura::Tapa).map_err(e)?, bl(Mistura::Normal).map_err(e)?, bl(Mistura::Soma).map_err(e)?, bl(Mistura::Letra).map_err(e)?], amostra: [am(false, true).map_err(e)?, am(true, true).map_err(e)?, am(false, false).map_err(e)?, am(true, false).map_err(e)?], corte: corte.unwrap(), preta, avisos, sons, musica, folego: (0.0, 0.0, false), apertado: false, roteiros, mandados, gasto: [0.0; 2], ouve, mundo, so_cheios: None, mole: None, sons_calados, toques: vec![], pais: vec![], filmes, dirige, abrir_atalhos: vec![], receita: None, por_cima: None, dura: false, memoria, salvou: std::time::Instant::now(), botao: false, escutam, oficina, d: d.clone(), c: c.clone() })
        }
    }
    /// Uma camada que um roteiro pediu.
    fn nascer(o: &mut Obra, j: &Value, tam: [f32; 2], tela: [u32; 2], k: f32) -> Camada {
        let mut q = Self::vazia(j, j["id"].as_i64().unwrap_or(-1), o.opcoes);
        // O caminho que o autor escreve não tem a pasta da Oficina.
        let certo = |o: &Obra, m: &str, pasta: &str| { let da_oficina = m.replacen(pasta, &format!("{pasta}workshop/{}/", j["__de"].as_str().unwrap_or_default()), 1); if o.f.json(m).is_none() && o.f.json(&da_oficina).is_some() { da_oficina } else { m.to_string() } };
        let r = if let Some(m) = j["image"].as_str() { let m = certo(o, m, "models/"); Self::imagem(o, &mut q, j, &m, tam, tela, k) }
            else if let Some(p) = j["particle"].as_str() { let p = certo(o, p, "particles/"); Self::particula(o, &mut q, j, &p) }
            else if j["model"].is_string() { let m = j["model"].as_str().unwrap_or_default().to_string(); Self::modelo3(o, &mut q, j, &m) }
            else if !j["text"].is_null() { Self::texto(o, &mut q, j, tela, k) } else { Ok(()) };
        if let Err(e) = r { if !o.avisos.contains(&e) { o.avisos.push(e) } }
        q
    }
    /// Um roteiro mexeu num valor de material, ou mostrou e escondeu um efeito.
    fn escrever(cs: &mut [Camada], (i, e, m, nome, v): crate::roteiro::Escrito) {
        let Some(Tipo::Imagem { base, efeitos, .. }) = cs.get_mut(i).map(|q| &mut q.tipo) else { return };
        let passe = if e < 0 { Some(base) } else {
            let Some(f) = efeitos.get_mut(e as usize) else { return };
            if m < 0 { f.visivel = json!(v.first().is_some_and(|n| *n != 0.0)); f.manda = None; return }
            f.passos.iter_mut().filter_map(|p| if let Comando::Passe(p) = p { Some(p) } else { None }).nth(m as usize)
        };
        let Some(p) = passe else { return };
        let certo = p.apelidos.iter().find(|a| a.0 == nome.to_lowercase()).map(|a| a.1.clone());
        if let Some(x) = certo { p.valores.insert(x, Vivo::fixo(&v)); }
    }
    fn vazia(j: &Value, id: i64, opcoes: &Value) -> Camada {
        let v = |c: &str, p: &[f32]| Vivo::novo(&j[c], opcoes, p);
        Camada { id, pai: j["parent"].as_i64(), nome: j["name"].as_str().unwrap_or_default().into(), origem: v("origin", &[0.0; 3]), escala: v("scale", &[1.0; 3]), giro: v("angles", &[0.0; 3]), cor: v("color", &[1.0; 3]), alfa: v("alpha", &[1.0]), brilho: v("brightness", &[1.0]), visivel: sim(&resolver(&j["visible"], opcoes), true) || j.get("visible").is_none(), usada: false, fundo: { let p = numeros(&resolver(&j["parallaxDepth"], opcoes)); [p.first().copied().unwrap_or(1.0), p.get(1).or(p.first()).copied().unwrap_or(1.0)] }, tam: [0.0; 2], desvio: [0.0; 2], tela_toda: false, solida: sim(&resolver(&j["solid"], opcoes), true) || j.get("solid").is_none(), barra: sim(&j["disablepropagation"], false), texto: None, boneco: None, apoio: j["attachment"].as_str().filter(|a| !a.is_empty()).map(Into::into), tipo: Tipo::Nada, pronto: 0, base: 0, fora: [Retalho::NADA, Retalho::TUDO], parado: None }
    }
    fn imagem(o: &mut Obra, q: &mut Camada, j: &Value, nome: &str, cena: [f32; 2], tela: [u32; 2], por_ponto: f32) -> std::result::Result<(), String> {
        let m = o.f.json(nome).ok_or(format!("falta {nome}"))?;
        if let Some(n) = m["puppet"].as_str() { q.boneco = o.f.ler(n).and_then(|b| boneco::abrir(&b, &j["animationlayers"], o.opcoes)); if q.boneco.is_none() { o.avisos.push(format!("{}: não entendi o boneco, fica parado", q.nome)) } }
        let mat = o.material(m["material"].as_str().unwrap_or_default())?;
        Self::camada_de(o, q, j, &m, &mat[0], cena, tela, por_ponto)
    }
    #[allow(clippy::too_many_arguments)]
    fn camada_de(o: &mut Obra, q: &mut Camada, j: &Value, m: &Value, mat: &Value, cena: [f32; 2], tela: [u32; 2], por_ponto: f32) -> std::result::Result<(), String> {
        let copia_tela = sim(&m["passthrough"], false);
        q.tela_toda = sim(&m["fullscreen"], false);
        let blend = numeros(&resolver(&j["colorBlendMode"], o.opcoes)).first().copied().unwrap_or(0.0) as i64;
        let vazia = vec![];
        let efeitos: Vec<&Value> = j["effects"].as_array().unwrap_or(&vazia).iter().collect();
        let sozinha = efeitos.is_empty() && !copia_tela;
        let mut base = o.passe(mat, &Value::Null, &Value::Null, &[], q.id, &[("BLENDMODE", if sozinha { blend } else { 0 }), ("PRELIGHTING", (o.acesa && !sozinha) as i64)])?;
        let t = if let Some(Le::Fixa(t)) = &base.le[0] { Some(t.clone()) } else { None };
        let s = numeros(&j["size"]);
        q.tam = if q.tela_toda { cena } else if s.len() > 1 { [s[0], s[1]] } else if let Some(w) = numeros(&m["width"]).first() { [*w, numeros(&m["height"]).first().copied().unwrap_or(*w)] } else { t.as_ref().map_or(cena, |t| t.quadros.first().map_or([t.il, t.ia], |q| [q.lx.abs().max(q.ax.abs()), q.ay.abs().max(q.ly.abs())])) };
        let al = j["alignment"].as_str().unwrap_or("center");
        q.desvio = [if al.contains("left") { 0.5 } else if al.contains("right") { -0.5 } else { 0.0 }, if al.contains("top") { -0.5 } else if al.contains("bottom") { 0.5 } else { 0.0 }];
        let fim_mistura = base.mistura;
        let (mut fim, mut par) = (None, None);
        let mut ef = vec![];
        if !sozinha {
            base.mistura = if q.texto.is_some() { Mistura::Letra } else { Mistura::Tapa };
            // Desenhar maior do que aparece na tela só gasta.
            let e = q.escala.v3(0.0);
            // O dobro do que aparece guarda a nitidez, porque os efeitos passam a imagem de uma folha para outra. Sem placa de vídeo, pesa demais.
            let mais = if o.forte { 2.0 } else { 1.0 };
            let cabe = |n: f32, e: f32| (n * (mais * e.abs() / por_ponto).clamp(0.05, 1.0)).max(n.min(256.0));
            let fixa = q.escala.vive() || q.pai.is_some() || j["scale"].is_object();
            let (l, a) = if q.tela_toda { (tela[0], tela[1]) } else if fixa { (q.tam[0].min(4096.0) as u32, q.tam[1].min(4096.0) as u32) } else { {
                // Encolhe os dois lados por igual: achatar um só borra.
                let (l, a) = (cabe(q.tam[0], e[0]), cabe(q.tam[1], e[1]));
                let k = (1.5 * mais * mais * (tela[0] * tela[1]) as f32 / (l * a).max(1.0)).sqrt().min(1.0).min(16384.0 / l.max(a).max(1.0));
                ((l * k).round().max(1.0) as u32, (a * k).round().max(1.0) as u32)
            } };
            for e in efeitos { match o.efeito(e, l, a, q.id) { Ok(e) => ef.push(e), Err(e) => o.avisos.push(format!("{}: {e}", q.nome)) } }
            let faz = |o: &Obra| Alvo::novo(o.d, l, a, DXGI_FORMAT_R8G8B8A8_UNORM).map_err(|e| e.message());
            par = Some([faz(o)?, faz(o)?]);
            let mut p = o.passe(&json!({"shader": "genericimage2", "blending": "translucent"}), &Value::Null, &json!([{"name": "previous", "index": 0}]), &[], q.id, &[("BLENDMODE", blend)])?;
            p.mistura = fim_mistura; p.fundo = base.fundo; p.simples = blend == 0;
            fim = Some(p);
        }
        q.tipo = Tipo::Imagem { base, fim, efeitos: ef, par, copia_tela };
        Ok(())
    }
    fn texto(o: &mut Obra, q: &mut Camada, j: &Value, tela: [u32; 2], por_ponto: f32) -> std::result::Result<(), String> {
        let nome = j["font"].as_str().unwrap_or("systemfont_arial");
        // O tamanho da letra vem em pontos, para 300 pontos por polegada.
        let alt = numeros(&resolver(&j["pointsize"], o.opcoes)).first().copied().unwrap_or(32.0) * 300.0 / 72.0;
        let m = numeros(&j["padding"]);
        let m = [m.first().copied().unwrap_or(0.0) as i32, m.get(1).or(m.first()).copied().unwrap_or(0.0) as i32];
        let n = |c: &str| numeros(&j[c]).first().copied().unwrap_or(0.0) as i32;
        let lado = |c: &str| match j[c].as_str() { Some("left" | "top") => -1, Some("right" | "bottom") => 1, _ => 0 };
        let agora = match resolver(&j["text"], o.opcoes) { Value::String(s) => s, _ => String::new() };
        let t = Texto { letra: Letra::nova(nome, if nome.starts_with("systemfont") { None } else { o.f.ler(nome) }, alt), forma: Forma { limpa: j["effects"].as_array().is_some_and(|e| !e.is_empty()), margem: m, lado: lado("horizontalalign"), largura: if sim(&j["limitwidth"], false) { n("maxwidth") } else { 0 }, linhas: if sim(&j["limitrows"], false) { n("maxrows") } else { 0 }, contorno: if sim(&resolver(&j["outline"], o.opcoes), false) { numeros(&resolver(&j["outlinethickness"], o.opcoes)).first().copied().unwrap_or(1.0).clamp(0.0, 64.0) } else { 0.0 }, borda: { let (c, b) = (Vivo::novo(&j["outlinecolor"], o.opcoes, &[0.0; 3]).v3(0.0), q.cor.v3(0.0)); std::array::from_fn(|i| ((c[i] / b[i].max(1e-3)).clamp(0.0, 1.0) * 255.0) as u8) } }, alto: lado("verticalalign"), agora };
        let b = t.letra.desenhar(&t.agora, t.forma).ok_or("texto grande demais")?;
        let x = Rc::new(Textura::subir(o.d, o.c, &b).map_err(|e| e.message())?);
        o.texturas.insert("*texto".into(), Some(x));
        // O brilho que alguns arquivos antigos guardam não vale para letra.
        q.brilho = Vivo::fixo(&[1.0]);
        q.desvio = t.puxar([b.l as f32, b.a as f32]); let puxa = q.desvio;
        q.texto = Some(t);
        let mut p = j.clone();
        p["size"] = json!(format!("{} {}", b.l, b.a));
        let r = Self::camada_de(o, q, &p, &json!({}), &json!({"shader": "genericimage2", "blending": "translucent", "textures": ["*texto"]}), [0.0; 2], tela, por_ponto);
        q.desvio = puxa;
        r
    }
    fn particula(o: &mut Obra, q: &mut Camada, j: &Value, nome: &str) -> std::result::Result<(), String> {
        let p = o.f.json(nome).ok_or(format!("falta {nome}"))?;
        let f = o.f;
        let s = Sistema::ler(&p, Ajuste::ler(&j["instanceoverride"], o.opcoes), &|n| f.json(n), 0);
        let mut passes = vec![];
        fn todos<'a>(s: &'a Sistema, v: &mut Vec<&'a Sistema>) { v.push(s); for f in &s.filhos { todos(f, v) } }
        let mut v = vec![]; todos(&s, &mut v);
        for x in v {
            for jeito in std::iter::once(&x.jeito).chain(x.tambem.as_ref()) {
            let r = o.material(&x.material).and_then(|m| {
                let mais: &[(&str, i64)] = match jeito { Jeito::Rastro { .. } => &[("THICKFORMAT", 1), ("TRAILRENDERER", 1)], _ if x.funde => &[("THICKFORMAT", 1), ("SPRITESHEETBLEND", 1)], _ => &[("THICKFORMAT", 1)] };
                let mut p = o.passe(&m[0], &Value::Null, &Value::Null, &[], q.id, mais)?;
                if matches!(jeito, Jeito::Corda | Jeito::Cauda { .. }) { let f = if let Some(Le::Fixa(t)) = &p.le[0] { t.formato } else { 0 }; p.e = o.fita(f)? }
                Ok(p)
            });
            passes.push(r.map_err(|e| o.avisos.push(format!("{}: {e}", q.nome))).ok());
            }
        }
        q.tipo = Tipo::Particulas { s: Box::new(s), passes };
        Ok(())
    }

    // ---------- desenhar ----------
    /// Desenha o próximo quadro. O resultado fica em `vista()`.
    pub fn andar(&mut self, g: &Agora) -> Result<()> {
        self.dt = g.dt; self.tempo += g.dt;
        if g.som.len() == 128 { self.som.clone_from(&g.som) }
        // A câmera vai atrás do mouse: com atraso 2 ela chega em uns três décimos, e perto de 3 quase não sai do lugar.
        let atraso = self.paralaxe.map_or(1.0, |p| if p.2 <= 0.0 { 1.0 } else { (g.dt * 10.0 * (1.0 - p.2 / 3.0).max(0.03)).min(1.0) });
        // A água anda num passo mais mole, que deixa a onda macia.
        let mole = self.paralaxe.map_or(1.0, |p| (g.dt / p.2.max(0.01)).min(1.0));
        self.cru = g.mouse; self.agua[1] = self.agua[0];
        for i in 0..2 { self.mouse[i] += (g.mouse[i] - self.mouse[i]) * atraso; self.agua[0][i] += (g.mouse[i] - self.agua[0][i]) * mole }
        unsafe {
            self.c.ClearRenderTargetView(&self.tela.rtv, &self.fundo);
            self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            self.c.RSSetState(&self.corte);
        }
        let mut cs = std::mem::take(&mut self.camadas);
        let q = std::time::Instant::now();
        for f in &self.filmes { f.andar() }
        if self.pais.len() != cs.len() { self.achar_pais(&cs) }
        if self.dirige { if let Some(r) = &self.roteiros { r.filmes(&(0..cs.len()).filter_map(|i| Some((i, Self::filme(&cs, i)?.agora()))).collect::<Vec<_>>()) } }
        self.roteirizar(&mut cs);
        if self.salvou.elapsed().as_secs() >= 30 { self.lembrar() }
        self.gasto[0] += q.elapsed().as_secs_f32();
        let r = self.preparar_mundo(&cs).and_then(|_| self.camadas_todas(&mut cs));
        self.camadas = cs;
        self.gasto[1] += q.elapsed().as_secs_f32();
        r?;
        if let Some(p) = self.mundo.as_mut().filter(|m| m.apagada > 0.0).and_then(|m| m.apaga.take()) {
            let (tela, forca) = (self.tela.clone(), self.mundo.as_ref().unwrap().apagada);
            let r = self.passe(&[], &p, &quadra([-1.0, -1.0, 1.0, 1.0], [1.0; 2]), &Volta { fundo: false, mvp: UM, modelo: UM, cor: [1.0, 1.0, 1.0, forca], antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: (&tela.rtv, tela.l, tela.a), var: Default::default(), mvp_de_verdade: UM });
            self.mundo.as_mut().unwrap().apaga = Some(p); r?
        }
        if let Some(b) = self.brilho.take() { let r = self.brilhar(&b); self.brilho = Some(b); r? }
        Ok(())
    }
    /// O papel de parede parou de aparecer, ou voltou.
    pub fn dormir(&self, sim: bool) { for f in &self.filmes { f.dormir(sim) } }
    fn filme(cs: &[Camada], i: usize) -> Option<&crate::filme::Filme> { match &cs.get(i)?.tipo { Tipo::Imagem { base, .. } => match &base.le[0] { Some(Le::Fixa(t)) => t.filme.as_deref(), _ => None }, _ => None } }
    fn lembrar(&mut self) {
        self.salvou = std::time::Instant::now();
        if let (Some(p), Some(r)) = (&self.memoria, &self.roteiros) { if let Some(t) = r.guardado() { if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(p, t); } }
    }
    /// O botão esquerdo está apertado, com o mouse na área de trabalho?
    pub fn botao(&mut self, sim: bool) { self.botao = sim }
    /// Alguma camada quer saber de cliques?
    pub fn quer_cliques(&self) -> bool { !self.escutam.is_empty() }
    /// As camadas debaixo do mouse que querem saber dele, da de cima para a de baixo.
    fn debaixo(&self, cs: &[Camada]) -> Vec<usize> {
        let mut r = vec![];
        for i in self.ordem.iter().rev().copied() {
            let Some(q) = cs.get(i) else { continue };
            let ouve = self.escutam.contains(&i);
            if !q.solida || !(ouve || q.barra) || !matches!(q.tipo, Tipo::Imagem { .. }) { continue }
            let (m, v) = self.modelo(cs, i);
            if !v { continue }
            let dentro = q.tela_toda || {
                // Onde o olhar por este ponto da tela atravessa o plano da camada.
                let n = inversa(&vezes(&m, &self.vista)); let (x, y) = (self.cru[0] * 2.0 - 1.0, 1.0 - self.cru[1] * 2.0);
                let p = |z: f32| -> P3 { let r: [f32; 4] = std::array::from_fn(|k| x * n[0][k] + y * n[1][k] + z * n[2][k] + n[3][k]); std::array::from_fn(|k| r[k] / r[3]) };
                let (a, b) = (p(0.0), p(0.9)); let t = if (b[2] - a[2]).abs() > 1e-9 { -a[2] / (b[2] - a[2]) } else { 0.0 };
                (0..2).all(|k| ((a[k] + (b[k] - a[k]) * t) / q.tam[k].max(1e-6) - q.desvio[k]).abs() <= 0.5)
            };
            if dentro { if ouve { r.push(i) } if q.barra { break } }
        }
        r
    }
    fn roteirizar(&mut self, cs: &mut Vec<Camada>) {
        let Some(r) = &self.roteiros else { return };
        // Roteiro pesado roda no máximo umas 30 vezes por segundo; os efeitos e as partículas seguem lisos. Clique nenhum se perde.
        let f = &mut self.folego;
        f.1 += self.dt; f.2 = f.0 > if f.2 { 0.0025 } else { 0.004 };
        if f.2 && f.1 < 0.03 && self.apertado == self.botao { return }
        let (dt, relogio) = (std::mem::take(&mut f.1), std::time::Instant::now()); self.apertado = self.botao;
        let i = inversa(&self.vista); let (x, y) = (self.cru[0] * 2.0 - 1.0, 1.0 - self.cru[1] * 2.0);
        // No 3D, o ponto do mouse é onde o olhar atravessa o plano do meio.
        let mouse = if self.mundo.as_ref().is_some_and(|m| m.tres) { let q = |z: f32| -> P3 { let r: [f32; 4] = std::array::from_fn(|k| x * i[0][k] + y * i[1][k] + z * i[2][k] + i[3][k]); std::array::from_fn(|k| r[k] / r[3]) }; let (a, b) = (q(0.0), q(0.99)); let t = if (b[2] - a[2]).abs() > 1e-9 { -a[2] / (b[2] - a[2]) } else { 0.0 }; [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] } else { std::array::from_fn(|k| x * i[0][k] + y * i[1][k] + i[3][k]) };
        let m = r.quadro(dt, self.tempo, [self.cru[0] * self.l as f32, self.cru[1] * self.a as f32], mouse, &self.som, (!self.escutam.is_empty()).then(|| self.debaixo(cs)).as_deref().map(|a| (a, self.botao)));
        self.folego.0 += (relogio.elapsed().as_secs_f32() - self.folego.0) * 0.1;
        self.toques.extend(m.toques); self.abrir_atalhos.extend(m.atalhos);
        for (i, o, n) in &m.filmes { if let Some(f) = Self::filme(cs, *i) { f.mandar(o, *n) } }
        if let Some(mut f) = if m.novas.is_empty() { None } else { self.oficina.take() } {
            let mut o = Obra { forte: placa(&self.d), filmes: vec![], d: &self.d, c: &self.c, f: &f.f, opcoes: &f.opcoes, texturas: std::mem::take(&mut f.texturas), textos: std::mem::take(&mut f.textos), prontos: std::mem::take(&mut f.prontos), modelos: std::mem::take(&mut f.modelos), preta: self.preta.clone(), avisos: vec![], acesa: f.luz.0, reflete: f.luz.1, neblina: f.luz.2 };
            for (n, j) in m.novas {
                let q = match &j { Some(j) => Self::nascer(&mut o, j, f.medida.0, [self.l, self.a], f.medida.1), None => { let Some(q) = cs.get_mut(n) else { continue }; q.tipo = Tipo::Nada; q.visivel = false; continue } };
                if n < cs.len() { cs[n] = q } else if n == cs.len() { cs.push(q) }
            }
            let Obra { filmes, texturas, textos, prontos, modelos, avisos, .. } = o;
            (f.texturas, f.textos, f.prontos, f.modelos) = (texturas, textos, prontos, modelos); self.avisos.extend(avisos); self.filmes.extend(filmes);
            self.oficina = Some(f);
            self.achar_pais(cs);
        }
        if let Some(o) = m.ordem { if o.iter().all(|i| *i < cs.len()) { self.ordem = o } }
        for x in m.materiais { Self::escrever(cs, x) }
        for (n, v) in m.valores { if let Some(q) = self.mandados.get(n) { *q.agora.borrow_mut() = v } }
        for (n, campo, v) in m.numeros {
            let Some(q) = cs.get_mut(n) else { continue };
            match campo { Campo::Origem => q.origem.muda(&v), Campo::Escala => q.escala.muda(&v), Campo::Giro => q.giro.muda(&v.map(f32::to_radians)), Campo::Cor => q.cor.muda(&v), Campo::Alfa => q.alfa.muda(&v[..1]), Campo::Fundo => q.fundo = [v[0], v[1]] }
        }
        for (n, campo, v) in m.camadas {
            let Some(q) = cs.get_mut(n) else { continue };
            let f = numeros(&v);
            match campo.as_str() {
                "origin" => q.origem.por(f), "scale" => q.escala.por(f), "angles" => q.giro.por(f.iter().map(|x| x.to_radians()).collect()), "color" => q.cor.por(f), "alpha" => q.alfa.por(f), "visible" => q.visivel = v.as_bool().unwrap_or(true), "parallaxDepth" => if f.len() > 1 { q.fundo = [f[0], f[1]] }, "_toca" => if let (Tipo::Particulas { s, .. }, Some(sim)) = (&mut q.tipo, v.as_bool()) { s.tocar(sim) }, "_quadro" => q.parado = v.as_u64().map(|n| n as usize),
                "text" => if let (Some(t), Some(s)) = (&mut q.texto, v.as_str()) { if t.agora != s { t.agora = s.into(); if let Err(e) = Self::reescrever(&self.d, &self.c, q) { self.avisos.push(e.message()) } } },
                _ => {}
            }
        }
        self.avisos.extend(m.avisos.into_iter().map(|a| format!("roteiro em {a}")));
    }
    fn reescrever(d: &ID3D11Device, c: &ID3D11DeviceContext, q: &mut Camada) -> Result<()> {
        let Some(t) = &q.texto else { return Ok(()) };
        let Some(b) = t.letra.desenhar(&t.agora, t.forma) else { return Ok(()) };
        let x = Rc::new(Textura::subir(d, c, &b)?);
        q.tam = [b.l as f32, b.a as f32]; q.desvio = t.puxar(q.tam);
        if let Tipo::Imagem { base, par, .. } = &mut q.tipo {
            base.le[0] = Some(Le::Fixa(x));
            if let Some(p) = par { if (p[0].l, p[0].a) != (b.l, b.a) { let f = || Alvo::novo(d, b.l, b.a, DXGI_FORMAT_R8G8B8A8_UNORM); *p = [f()?, f()?] } }
        }
        Ok(())
    }
    /// O que está tocando no PC. Chamar só quando muda.
    pub fn tocando(&mut self, m: &Midia) {
        let Some(r) = &self.roteiros else { return };
        let mut cores = None;
        if let Some(b) = &m.capa {
            let nova = b.as_ref().and_then(|b| textura::desembrulhar(b).ok()).and_then(|n| {
                cores = Some(cores_da_capa(&n.dados));
                Textura::subir(&self.d, &self.c, &textura::Bruta { formato: 0, marcas: 2, l: n.l, a: n.a, il: n.l, ia: n.a, imagens: vec![vec![n]], quadros: vec![], video: false }).ok()
            }).map(Rc::new);
            self.capas[1] = std::mem::replace(&mut self.capas[0], nova);
        }
        r.midia(&json!({ "titulo": m.titulo, "artista": m.artista, "album": m.album, "estado": m.estado, "posicao": m.posicao, "duracao": m.duracao, "capa": m.capa.as_ref().map(|_| cores) }));
    }
    /// Alguém nela quer saber da música?
    pub fn quer_musica(&self) -> bool { self.musica }
    /// Tem algo que dança com a música?
    pub fn ouve(&self) -> bool { self.ouve }
    pub fn vista(&self) -> &ID3D11ShaderResourceView { &self.tela.srv }
    pub fn textura(&self) -> &ID3D11Texture2D { &self.tela.t }
    /// Quem é a mãe de cada uma, pelo lugar: procurar pelo número a cada conta pesa numa cena com centenas.
    fn achar_pais(&mut self, cs: &[Camada]) { let onde: HashMap<i64, usize> = cs.iter().enumerate().rev().map(|(i, c)| (c.id, i)).collect(); self.pais = cs.iter().map(|c| c.pai.and_then(|p| onde.get(&p).copied())).collect(); }
    fn modelo(&self, cs: &[Camada], i: usize) -> (M4, bool) {
        let (mut m, mut v, mut q, mut n, mut raiz) = (UM, true, Some(i), 0, i);
        while let Some(k) = q {
            let c = &cs[k];
            let (o, e, g) = (c.origem.v3(self.tempo), c.escala.v3(self.tempo), c.giro.v3(self.tempo));
            let l = vezes(&vezes(&escalar(e[0], e[1], e[2]), &girar(g)), &mover(o[0], o[1], o[2]));
            m = vezes(&m, &l); v &= c.visivel;
            if let (Some(a), Some(p)) = (&c.apoio, self.pais.get(k).copied().flatten()) { if let Some(a) = cs[p].boneco.as_ref().and_then(|b| b.apoio(a, self.tempo)) { m = vezes(&m, &a) } } raiz = k;
            n += 1;
            q = if n < 32 { self.pais.get(k).copied().flatten() } else { None };
        }
        // Quem está mais perto da câmera se afasta mais do centro, e as filhas vão junto com a mãe.
        if let Some((quanto, influi, _)) = self.paralaxe {
            let c = &cs[raiz]; let o = c.origem.v3(self.tempo);
            for i in 0..2 { let mouse = (0.5 - self.mouse[i]) * if i == 1 { -1.0 } else { 1.0 } * influi * self.inteira[i]; m[3][i] += (o[i] - self.inteira[i] / 2.0 + mouse) * c.fundo[i] * quanto }
        }
        if let Some([vel, forca, aspera]) = self.treme {
            let t = self.tempo * vel * vel; let (x, y) = (t.cos(), (t * 1.333).sin());
            let k = x.hypot(y).max(1e-3).powf(aspera.powi(3) - 1.0) * forca * self.inteira[1] * 0.01;
            m[3][0] -= x * k; m[3][1] -= y * k;
        }
        (m, v)
    }
    /// O que o chão polido mostra: a cena vista de baixo dele, só com quem o autor marcou.
    fn espelhar(&mut self, cs: &mut [Camada]) -> Result<()> {
        let Some((alvo, prof)) = self.mundo.as_mut().and_then(|m| m.espelho.take()) else { return Ok(()) };
        let (tela, l, a, vista, olho) = (std::mem::replace(&mut self.tela, alvo), self.l, self.a, self.vista, self.olho);
        let m = self.mundo.as_mut().unwrap(); let outra = std::mem::replace(&mut m.prof, prof);
        // Do outro lado do chão e de cabeça para baixo: assim os triângulos continuam virados para o mesmo lado.
        self.vista = vezes(&vezes(&escalar(1.0, -1.0, 1.0), &vista), &escalar(1.0, -1.0, 1.0)); self.olho[1] = -olho[1]; (self.l, self.a) = (self.tela.l, self.tela.a);
        unsafe { self.c.ClearRenderTargetView(&self.tela.rtv, &self.fundo); self.c.ClearDepthStencilView(&self.mundo.as_ref().unwrap().prof, D3D11_CLEAR_DEPTH.0, 1.0, 0) }
        let quem: Vec<usize> = (0..cs.len()).filter(|i| matches!(cs[*i].tipo, Tipo::Modelo { reflete: true, .. })).collect();
        let r = quem.into_iter().try_for_each(|i| self.uma(cs, i, false));
        (self.l, self.a, self.vista, self.olho) = (l, a, vista, olho);
        let alvo = std::mem::replace(&mut self.tela, tela); let m = self.mundo.as_mut().unwrap(); let prof = std::mem::replace(&mut m.prof, outra);
        m.espelho = Some((alvo, prof));
        r
    }
    fn camadas_todas(&mut self, cs: &mut [Camada]) -> Result<()> {
        self.espelhar(cs)?;
        // Quem é lida por outra vem antes, seja qual for a ordem dela.
        for i in 0..cs.len() { if cs[i].usada { self.uma(cs, i, true)? } }
        let ordem = std::mem::take(&mut self.ordem);
        // No mundo, o que é cheio vem antes: assim os vazados têm o que mostrar atrás deles.
        let modelos: Vec<usize> = if self.mundo.is_some() { ordem.iter().copied().filter(|i| matches!(cs[*i].tipo, Tipo::Modelo { .. })).collect() } else { vec![] };
        self.so_cheios = Some(true);
        let mut r = modelos.iter().try_for_each(|i| self.uma(cs, *i, false));
        self.so_cheios = Some(false);
        // E o resto, do mais longe para o mais perto: modelos, imagens, textos e partículas. O que cobre a tela inteira separa um grupo do outro.
        let separa = self.mundo.as_ref().is_some_and(|m| m.separa && m.tres);
        let mut grupo: Vec<usize> = vec![];
        // O ar aceso vem por cima do mundo todo, e antes do que mexe na tela inteira.
        let mundo_ate = ordem.iter().rposition(|i| !cs[*i].tela_toda && !matches!(cs[*i].tipo, Tipo::Nada)).unwrap_or(0);
        let mut aceso = false;
        for (n, i) in ordem.iter().copied().enumerate() {
            let parede = !separa || cs[i].tela_toda;
            // Grupo, luz e câmera não desenham nada: não entram e não separam.
            if !parede && !matches!(cs[i].tipo, Tipo::Nada) { grupo.push(i) }
            if parede || n + 1 == ordem.len() {
                if grupo.len() > 1 {
                    let olho = self.olho;
                    let longe = |i: usize| { let q = self.modelo(cs, i).0[3]; (0..3).map(|k| (q[k] - olho[k]).powi(2)).sum::<f32>() };
                    // Quase à mesma distância, como um planeta e as nuvens dele, vale a ordem do autor.
                    grupo.sort_by_cached_key(|i| -(longe(*i).max(1e-6).ln() * 1e4).round() as i64);
                }
                for g in grupo.drain(..) { if r.is_ok() { r = self.uma(cs, g, false) } }
                if parede {
                    if n > mundo_ate && !aceso { self.fachos(); aceso = true }
                    if r.is_ok() { r = self.uma(cs, i, false) }
                }
            }
        }
        if !aceso { self.fachos() }
        self.so_cheios = None;
        self.ordem = ordem;
        r
    }
    fn fachos(&self) {
        let Some(m) = self.mundo.as_ref().filter(|m| !m.lampadas.is_empty()) else { return };
        let Some((f, funda)) = &m.facho else { return };
        let c = &self.c;
        unsafe {
            c.PSSetShaderResources(0, Some(&[const { None }; 10]));
            c.OMSetRenderTargets(Some(&[Some(self.tela.rtv.clone())]), None);
            c.OMSetBlendState(&self.mistura[Mistura::Normal as usize], None, u32::MAX);
            c.RSSetState(&self.corte);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.l as f32, Height: self.a as f32, MaxDepth: 1.0, ..Default::default() }]));
        }
        let volta = inversa(&self.vista);
        let sombra = m.folha.as_ref().map(|q| crate::facho::Sombra { vista: &q.vista, compara: &q.compara, folhas: &m.prontas[3], grao: &m.prontas[4] });
        let estampa = m.estampa.as_ref().map(|(x, r)| (&x.vistas[0], &self.amostra[0], r));
        for l in &m.lampadas { f.acender(c, funda, &volta, self.olho, l, sombra.as_ref(), estampa) }
    }
    fn uma(&mut self, cs: &mut [Camada], i: usize, so_rascunho: bool) -> Result<()> {
        #[cfg(feature = "medir")] crate::medir::em(&format!("{i} {}", cs[i].nome));
        let (modelo, visivel) = self.modelo(cs, i);
        if !visivel && !so_rascunho { return Ok(()) }
        let t = self.tempo;
        let q = &cs[i];
        self.parado = q.parado;
        self.dura = matches!(&q.tipo, Tipo::Imagem { base, .. } if matches!(&base.le[0], Some(Le::Fixa(t)) if !t.lisa));
        let c = q.cor.v3(t); let b = q.brilho.n(t); let cor = [c[0] * b, c[1] * b, c[2] * b, q.alfa.n(t)];
        // Transparente de tudo não aparece, a não ser que um efeito desenhe por cima com a transparência dele.
        if cor[3] <= 0.0 && !so_rascunho && !matches!(&q.tipo, Tipo::Imagem { efeitos, .. } if efeitos.iter().any(|e| e.ligado())) { return Ok(()) }
        let modelo = if q.tela_toda { UM } else { modelo };
        let mvp = if q.tela_toda { UM } else { vezes(&modelo, &self.vista) };
        let tela = self.tela.clone();
        let no_fim = (&tela.rtv, self.l, self.a);
        let (l, a, d) = (q.tam[0], q.tam[1], q.desvio);
        let inteira = |uv: [f32; 2]| -> [Vertice; 4] { if q.tela_toda { quadra([-1.0, -1.0, 1.0, 1.0], uv) } else { quadra([(d[0] - 0.5) * l, (d[1] - 0.5) * a, (d[0] + 0.5) * l, (d[1] + 0.5) * a], uv) } };
        let folha = |uv: [f32; 2]| quadra([-1.0, -1.0, 1.0, 1.0], uv);
        let malha = q.boneco.as_ref().map(|b| (b.agora(t).into_iter().map(|(p, uv)| { let mut v = [0.0; PASSO]; v[..3].copy_from_slice(&p); v[3] = 1.0; v[4..6].copy_from_slice(&uv); v[8..12].fill(1.0); v }).collect::<Vec<Vertice>>(), b.indices.clone()));
        match &q.tipo {
            Tipo::Nada => Ok(()),
            Tipo::Modelo { partes, dobras, .. } => {
                if so_rascunho { return Ok(()) }
                let v = Volta { fundo: false, mvp, modelo, cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp };
                let so = self.so_cheios;
                for (p, m, k) in partes.iter().filter(|p| so.is_none_or(|c| c == (p.0.mistura == Mistura::Tapa))) { unsafe {
                    self.preparar(cs, p, &v)?;
                    self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    m[*k].1.desenhar(&self.c, dobras.get(*k).and_then(Option::as_ref));
                    self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                } }
                Ok(())
            }
            // Uma camada que só repassa a tela, sem nenhum efeito ligado, não muda nada.
            Tipo::Imagem { efeitos, copia_tela: true, .. } if self.mundo.is_some() && q.tela_toda && !efeitos.iter().any(|e| e.ligado()) => Ok(()),
            Tipo::Imagem { base, fim, efeitos, par, copia_tela } => {
                // A imagem pode ocupar só uma parte da textura.
                let uv = match &base.le[0] { Some(Le::Fixa(t)) if t.quadros.is_empty() => [t.il / t.l, t.ia / t.a], _ => [1.0, 1.0] };
                // Boneco: os efeitos são feitos no desenho parado, onde o autor pintou as máscaras, e só no fim ele se dobra.
                let plano = malha.is_some() && !*copia_tela;
                let mut pronto = q.pronto; let mut trocadas = vec![]; let mut direto = false; let (mut feita, mut fora) = (q.base, q.fora);
                if let (Some(par), Some(_)) = (par, fim) {
                    // Já feita antes, por ser usada por outra.
                    if so_rascunho || !q.usada {
                        let v = Volta { fundo: false, mvp: if *copia_tela { mvp } else { UM }, modelo, cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: (&par[0].rtv, par[0].l, par[0].a), var: Default::default(), mvp_de_verdade: mvp };
                        let mut refeita = None;
                        if *copia_tela { let cor1 = [1.0; 4]; self.passe(cs, base, &inteira([1.0; 2]), &Volta { cor: cor1, ..v })? } else if let (Some((ps, ix)), false) = (&malha, plano) { self.limpar(&par[0]); self.malha(cs, base, ps, ix, &Volta { mvp: escalar(2.0 / l.max(1.0), 2.0 / a.max(1.0), 1.0), ..v })? } else if base.e.acesa {
                            // Com luz, os cantos vão no lugar deles no mundo, e outra matriz os leva para a folha.
                            self.passe(cs, base, &inteira(uv), &Volta { mvp: vezes(&mover(-d[0] * l, -d[1] * a, 0.0), &escalar(2.0 / l.max(1.0), 2.0 / a.max(1.0), 1.0)), ..v })?
                        } else {
                            // Uma imagem parada sai sempre igual: se ninguém desenhou por cima dela, fica a do quadro anterior.
                            let fixa = q.texto.is_none() && base.mistura == Mistura::Tapa && base.le.iter().enumerate().filter(|(i, _)| base.e.olha >> i & 1 == 1).all(|(_, l)| match l { Some(Le::Fixa(t)) => t.filme.is_none(), Some(Le::Preta) | None => true, _ => false });
                            if q.texto.is_some() { self.limpar(&par[0]) }
                            if fixa { self.receita = Some(Receita { conta: q.base, inteira: fora[0].vazio(), igual: false }) }
                            let r = self.passe_em(cs, base, &folha(uv), &v, if fixa { &fora[0] } else { &Retalho::TUDO }); refeita = self.receita.take(); r?
                        }
                        pronto = 0;
                        let igual = refeita.as_ref().is_some_and(|r| r.igual);
                        feita = refeita.map_or(0, |r| r.conta); fora = [Retalho::NADA, if igual { fora[1] } else { Retalho::TUDO }];
                        // Onde os dois do par não são iguais agora.
                        let mut difere = fora[1];
                        // O último efeito desenha direto na tela, na resolução dela: passar por mais uma folha borraria.
                        let ultimo = efeitos.iter().enumerate().rfind(|(_, e)| e.ligado()).map(|(k, e)| (k, e.passos.len().wrapping_sub(1))).filter(|_| !q.usada && !plano && visivel && !so_rascunho && fim.as_ref().is_some_and(|f| f.simples) && (!*copia_tela || cor == [1.0; 4]));
                        let ef = efeitos.iter().enumerate().filter(|(_, e)| e.ligado());
                        for (k, e) in ef { let mut folhas = e.folhas.clone(); for (np, p) in e.passos.iter().enumerate() { match p {
                            Comando::Copia { de, para } => { let s = de.map_or(&par[pronto], |d| &folhas[d]); let t = &folhas[*para]; if (s.l, s.a) == (t.l, t.a) { unsafe { self.c.CopyResource(&t.t, &s.t) } } }
                            // O que se acabou de fazer vira o ponto de partida do próximo quadro.
                            Comando::Troca(x, y) => folhas.swap(*x, *y),
                            Comando::Passe(p) => {
                                // Máscara muito maior do que a folha é lida pelas cópias menores dela, que se espalham.
                                let mexe = p.mexe.as_ref().filter(|_| p.alvo.is_none() && p.mistura == Mistura::Tapa && matches!(p.le[0], Some(Le::Antes)) && matches!(&p.le[p.rumo.0], Some(Le::Fixa(t)) if t.il <= par[0].l as f32 * 2.0 && t.ia <= par[0].a as f32 * 2.0)).map_or(Retalho::TUDO, |m| m[p.rumo.1]);
                                let (al, vira) = match p.alvo { Some(k) => (&folhas[k], false), None => (&par[1 - pronto], true) };
                                // Quem usa a matriz mexe nos cantos contando em pixels da imagem; os outros já vêm no tamanho da folha.
                                let mede = !q.tela_toda && p.e.p.vs.valores.iter().any(|v| v.nome == "g_ModelViewProjectionMatrix");
                                if vira && ultimo == Some((k, np)) && (mede || q.tela_toda) {
                                    let f = fim.as_ref().unwrap();
                                    self.por_cima = Some((f.mistura, f.fundo, f.corta));
                                    let r = self.passe(cs, p, &inteira([1.0; 2]), &Volta { fundo: false, mvp, modelo, cor, antes: Some(&par[pronto].srv), antes_tam: [par[pronto].l as f32, par[pronto].a as f32], folhas: &folhas, alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp });
                                    self.por_cima = None; r?; direto = true;
                                    continue
                                }
                                let (cantos, m, emvp) = if mede { (quadra([-l / 2.0, -a / 2.0, l / 2.0, a / 2.0], [1.0; 2]), escalar(2.0 / l.max(1.0), 2.0 / a.max(1.0), 1.0), mvp) } else { (folha([1.0; 2]), UM, if q.tela_toda { mvp } else { vezes(&escalar(l / 2.0, a / 2.0, 1.0), &mvp) }) };
                                if vira {
                                    if mexe.vazio() { continue }
                                    let falta = difere.menos(&mexe);
                                    for f in falta.faixas() { let [x, y, x2, y2] = em_pixels(&f, al.l, al.a); if x2 > x && y2 > y { unsafe { self.c.CopySubresourceRegion(&al.t, 0, x, y, 0, &par[pronto].t, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x2, bottom: y2, back: 1 })) } } }
                                    difere = mexe; fora[1 - pronto] = fora[pronto].mais(&mexe);
                                }
                                self.passe_em(cs, p, &cantos, &Volta { fundo: false, mvp: m, modelo, cor, antes: Some(&par[pronto].srv), antes_tam: [par[pronto].l as f32, par[pronto].a as f32], folhas: &folhas, alvo: (&al.rtv, al.l, al.a), var: Default::default(), mvp_de_verdade: emvp }, &mexe)?;
                                if vira { pronto = 1 - pronto }
                            }
                        } } if e.passos.iter().any(|p| matches!(p, Comando::Troca(..))) { trocadas.push((k, folhas)) } }
                    }
                    if visivel && !so_rascunho && !direto { let v = Volta { fundo: false, mvp, modelo, cor: if *copia_tela { cor } else { [1.0; 4] }, antes: Some(&par[pronto].srv), antes_tam: [par[pronto].l as f32, par[pronto].a as f32], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp }; if let (Some((ps, ix)), true) = (&malha, plano) { self.malha(cs, fim.as_ref().unwrap(), ps, ix, &v)? } else { self.passe(cs, fim.as_ref().unwrap(), &inteira([1.0; 2]), &v)? } }
                } else if visivel && !so_rascunho {
                    let v = Volta { fundo: false, mvp, modelo, cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp };
                    if let Some((ps, ix)) = &malha { self.malha(cs, base, ps, ix, &v)? } else { self.passe(cs, base, &inteira(uv), &v)? }
                }
                cs[i].pronto = pronto; cs[i].base = feita; cs[i].fora = fora;
                if let Tipo::Imagem { efeitos, .. } = &mut cs[i].tipo { for (k, f) in trocadas { efeitos[k].folhas = f } }
                Ok(())
            }
            Tipo::Particulas { .. } => {
                if so_rascunho { return Ok(()) }
                let mut tipo = std::mem::replace(&mut cs[i].tipo, Tipo::Nada);
                let r = if let Tipo::Particulas { s, passes } = &mut tipo {
                    let inv = inversa(&mvp);
                    let (x, y) = (self.cru[0] * 2.0 - 1.0, 1.0 - self.cru[1] * 2.0);
                    s.andar(self.dt, std::array::from_fn(|k| x * inv[0][k] + y * inv[1][k] + 0.5 * inv[2][k] + inv[3][k]));
                    self.sistema(cs, s, &mut passes.iter(), &Volta { fundo: false, mvp, modelo, cor: [1.0; 4], antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp })
                } else { Ok(()) };
                cs[i].tipo = tipo;
                r
            }
        }
    }
    fn sistema<'p>(&mut self, cs: &[Camada], s: &Sistema, passes: &mut dyn Iterator<Item = &'p Option<Passe>>, v: &Volta) -> Result<()> {
        let p = passes.next().and_then(|p| p.as_ref());
        let outro = s.tambem.as_ref().and_then(|j| Some((j, passes.next()?.as_ref()?)));
        // Os que nasceram dela ficam por baixo.
        for f in &s.filhos { self.sistema(cs, f, passes, v)? }
        if let Some(p) = p { self.semear(cs, s, &s.jeito, p, v)? }
        // Algumas se desenham duas vezes: o floco e o risco dele, por exemplo.
        if let Some((j, p)) = outro { self.semear(cs, s, j, p, v)? }
        Ok(())
    }
    fn semear(&mut self, cs: &[Camada], s: &Sistema, jeito: &Jeito, p: &Passe, v: &Volta) -> Result<()> {
        let t = if let Some(Le::Fixa(t)) = &p.le[0] { Some(t) } else { None };
        let mut var = [[0.0; 4]; 2];
        if let Some((t, q)) = t.and_then(|t| Some((t, t.quadros.first()?))) { var[1] = [q.lx / t.l, q.ay / t.a, t.quadros.len() as f32, q.ay / q.lx.max(1.0)] }
        if let Jeito::Rastro { tamanho, maximo } = jeito { var[0] = [*tamanho, *maximo, 0.0, 0.0] }
        let mvp = if s.fundo { vezes(&v.modelo, &self.vista_funda) } else { v.mvp };
        let mut ps: Vec<Vertice> = vec![]; let mut ix: Vec<u32> = vec![];
        if matches!(jeito, Jeito::Folha | Jeito::Rastro { .. }) {
            for u in &s.vivas {
                // Quem voa e chega rente à câmera se apaga: encostada nela, uma folha viraria um risco de lado a lado.
                let a = if s.fundo { let w = u.p[0] * mvp[0][3] + u.p[1] * mvp[1][3] + u.p[2] * mvp[2][3] + mvp[3][3]; u.a * ((w - 0.08) / 0.17).clamp(0.0, 1.0) } else { u.a };
                if a <= 0.002 || u.t <= 0.0 { continue }
                let b = ps.len() as u32;
                for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] { ps.push([u.p[0], u.p[1], u.p[2], 1.0, x, y, u.g[2], u.t / 2.0, u.cor[0], u.cor[1], u.cor[2], a, u.v[0], u.v[1], u.v[2], s.quadro(u).min(0.9999), u.g[0], u.g[1]]) }
                ix.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        } else {
            for l in s.linhas() {
                if l.len() < 2 { continue }
                for i in 0..l.len() {
                    let (a, b) = (l[i.saturating_sub(1)].0, l[(i + 1).min(l.len() - 1)].0);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let n = (dx * dx + dy * dy).sqrt().max(1e-4);
                    let (p, w, c, k) = l[i];
                    let base = ps.len() as u32;
                    for s in [-1.0f32, 1.0] { ps.push([p[0] - dy / n * w * s, p[1] + dx / n * w * s, p[2], 1.0, s / 2.0 + 0.5, k, 0.0, w, c[0], c[1], c[2], c[3], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]) }
                    if i > 0 { ix.extend([base - 2, base - 1, base, base, base - 1, base + 1]) }
                }
            }
        }
        self.malha(cs, p, &ps, &ix, &Volta { fundo: s.fundo, mvp, modelo: v.modelo, cor: v.cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: v.alvo, var, mvp_de_verdade: v.mvp })
    }
    fn limpar(&self, a: &Alvo) { unsafe { self.c.ClearRenderTargetView(&a.rtv, &[0.0; 4]) } }
    fn malha(&mut self, cs: &[Camada], p: &Passe, ps: &[Vertice], ix: &[u32], v: &Volta) -> Result<()> {
        if ix.is_empty() { return Ok(()) }
        unsafe {
            self.preparar(cs, p, v)?;
            self.tracar(ps, ix)?;
            #[cfg(feature = "medir")] crate::medir::marca(&self.c, || format!("malha {} {}x{}", p.e.nome, v.alvo.1, v.alvo.2));
        }
        Ok(())
    }
    fn brilhar(&mut self, b: &Brilho) -> Result<()> {
        let f = quadra([-1.0, -1.0, 1.0, 1.0], [1.0; 2]);
        let tela = self.tela.clone();
        for (i, (alvo, le)) in [(&b.a[0], None), (&b.a[1], Some(&b.a[0])), (&b.a[2], Some(&b.a[1])), (&tela, Some(&b.a[2]))].into_iter().enumerate() {
            let folhas: Vec<Alvo> = le.into_iter().cloned().collect();
            self.passe(&[], &b.passes[i], &f, &Volta { fundo: false, mvp: UM, modelo: UM, cor: [1.0; 4], antes: None, antes_tam: [1.0; 2], folhas: &folhas, alvo: (&alvo.rtv, alvo.l, alvo.a), var: Default::default(), mvp_de_verdade: UM })?;
        }
        Ok(())
    }
    unsafe fn encher(&self, b: &ID3D11Buffer, d: &[u8]) -> Result<()> { let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.c.Map(b, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?; std::ptr::copy_nonoverlapping(d.as_ptr(), m.pData as *mut u8, d.len()); self.c.Unmap(b, 0); Ok(()) }
    fn passe(&mut self, cs: &[Camada], p: &Passe, v: &[Vertice; 4], g: &Volta) -> Result<()> {
        unsafe {
            if !self.preparar(cs, p, g)? { return Ok(()) }
            self.encher(&self.quadra.clone(), floats(v.as_flattened()))?;
            self.c.IASetVertexBuffers(0, 1, Some(&Some(self.quadra.clone())), Some(&(PASSO as u32 * 4)), Some(&0));
            self.c.Draw(4, 0);
            #[cfg(feature = "medir")] crate::medir::marca(&self.c, || format!("{} {}x{}", p.e.nome, g.alvo.1, g.alvo.2));
        }
        Ok(())
    }
    /// Só nas células pedidas. O desenho de base, se mudou, vai inteiro.
    fn passe_em(&mut self, cs: &[Camada], p: &Passe, v: &[Vertice; 4], g: &Volta, so: &Retalho) -> Result<()> {
        if *so == Retalho::TUDO { return self.passe(cs, p, v, g) }
        unsafe {
            if !self.preparar(cs, p, g)? { return Ok(()) }
            let so = if self.receita.as_ref().is_some_and(|r| !r.igual) { &Retalho::TUDO } else { so };
            let (mut ps, mut ix): (Vec<Vertice>, Vec<u32>) = (vec![], vec![]);
            for f in so.faixas() {
                let q = em_pixels(&f, g.alvo.1, g.alvo.2); let b = ps.len() as u32;
                for (x, y) in [(q[0], q[1]), (q[2], q[1]), (q[0], q[3]), (q[2], q[3])] { let (x, y) = (x as f32 / g.alvo.1 as f32, y as f32 / g.alvo.2 as f32); ps.push(std::array::from_fn(|k| v[0][k] + (v[1][k] - v[0][k]) * x + (v[2][k] - v[0][k]) * y)) }
                ix.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
            }
            self.tracar(&ps, &ix)?;
            #[cfg(feature = "medir")] crate::medir::marca(&self.c, || format!("{} {}x{} em parte", p.e.nome, g.alvo.1, g.alvo.2));
        }
        Ok(())
    }
    /// Os triângulos entram na fila, depois dos que a placa ainda pode estar lendo. Pedir um pacote novo a cada desenho custava até 1 ms.
    unsafe fn tracar(&mut self, ps: &[Vertice], ix: &[u32]) -> Result<()> {
        if ix.is_empty() { return Ok(()) }
        if self.pontos.as_ref().is_none_or(|b| b.1 < ps.len()) { let n = (ps.len() * 2).max(16384); self.pontos = Some((buffer(&self.d, n * PASSO * 4, D3D11_BIND_VERTEX_BUFFER, None)?, n, 0)) }
        if self.indices.as_ref().is_none_or(|b| b.1 < ix.len()) { let n = (ix.len() * 2).max(24576); self.indices = Some((buffer(&self.d, n * 4, D3D11_BIND_INDEX_BUFFER, None)?, n, 0)) }
        let (p, i) = (self.pontos.as_mut().unwrap(), self.indices.as_mut().unwrap());
        let (dp, di) = (na_fila(&self.c, p, ps)?, na_fila(&self.c, i, ix)?);
        self.c.IASetVertexBuffers(0, 1, Some(&Some(p.0.clone())), Some(&(PASSO as u32 * 4)), Some(&0));
        self.c.IASetIndexBuffer(&i.0, DXGI_FORMAT_R32_UINT, 0);
        self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.c.DrawIndexed(ix.len() as u32, di as u32, dp as i32);
        self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        Ok(())
    }
    /// Deixa a placa pronta para desenhar. `false` quando o que ia sair já está lá, igual.
    unsafe fn preparar(&mut self, cs: &[Camada], p: &Passe, g: &Volta) -> Result<bool> {
        let c = &self.c;
        let (mistura, fundo, corta) = self.por_cima.unwrap_or((p.mistura, p.fundo, p.corta));
        // Copiar a tela custa caro, e quase todo shader padrão declara que pode querer.
        let le = |qual: fn(&Le) -> bool| p.le.iter().enumerate().any(|(i, l)| p.e.olha >> i & 1 == 1 && l.as_ref().is_some_and(qual));
        if le(|l| matches!(l, Le::Tela)) { c.CopyResource(&self.copia.t, &self.tela.t) }
        if le(|l| matches!(l, Le::TelaMole)) {
            if self.mole.is_none() { self.mole = Some(alvo_mole(&self.d, self.tela.l, self.tela.a)?) }
            let m = self.mole.as_ref().unwrap(); c.CopySubresourceRegion(&m.0, 0, 0, 0, 0, &self.tela.t, 0, None); c.GenerateMips(&m.1);
        }
        let mut vistas: [Option<ID3D11ShaderResourceView>; 10] = Default::default(); let mut amostras: [Option<ID3D11SamplerState>; 10] = Default::default();
        let mut medidas = [[1.0f32; 4]; 10]; let mut quadro = [[1.0, 0.0, 0.0, 1.0], [0.0; 4]];
        for i in 0..10 {
            let borra = if self.dura { 2 } else { 0 };
            let do_alvo = |a: &Alvo| (a.srv.clone(), [a.l as f32, a.a as f32, a.l as f32, a.a as f32], borra);
            let da_textura = |t: &Textura, k: usize| (t.vistas[k.min(t.vistas.len() - 1)].clone(), [t.l, t.a, t.il, t.ia], t.repete as usize + if t.lisa { 0 } else { 2 });
            let (v, m, s) = match &p.le[i] {
                Some(Le::Fixa(t)) => { let mut k = 0; if i == 0 { if let Some(q) = self.parado.and_then(|n| t.quadros.get(n % t.quadros.len().max(1))).or_else(|| t.da_vez(self.tempo)) { k = q.imagem; let [l, a] = t.medidas[k.min(t.medidas.len() - 1)]; quadro = [[q.lx / l, q.ly / a, q.ax / l, q.ay / a], [q.x / l, q.y / a, 0.0, 0.0]] } } da_textura(t, k) }
                Some(Le::Capa(k, senao)) => match self.capas[*k].as_ref().or(senao.as_ref()) { Some(t) => da_textura(t, 0), None => da_textura(&self.preta, 0) },
                Some(Le::Antes) => match g.antes { Some(s) => (s.clone(), [g.antes_tam[0], g.antes_tam[1], g.antes_tam[0], g.antes_tam[1]], borra), None => da_textura(&self.preta, 0) },
                Some(Le::Folha(k)) => g.folhas.get(*k).map_or_else(|| da_textura(&self.preta, 0), do_alvo), Some(Le::Tela) => do_alvo(&self.copia), Some(Le::TelaMole) => (self.mole.as_ref().map_or_else(|| self.copia.srv.clone(), |m| m.1.clone()), do_alvo(&self.copia).1, 0),
                Some(Le::Espelho) => match self.mundo.as_ref().and_then(|m| m.espelho.as_ref()) { Some(e) => do_alvo(&e.0), None => da_textura(&self.preta, 0) },
                Some(Le::Camada(id)) => cs.iter().find(|c| c.id == *id).and_then(|c| match &c.tipo { Tipo::Imagem { par: Some(p), .. } => Some(do_alvo(&p[c.pronto])), Tipo::Imagem { base, .. } => if let Some(Le::Fixa(t)) = &base.le[0] { Some(da_textura(t, 0)) } else { None }, _ => None }).unwrap_or_else(|| da_textura(&self.preta, 0)),
                Some(Le::Preta) | None => da_textura(&self.preta, 0),
            };
            vistas[i] = Some(v); medidas[i] = m; amostras[i] = Some(match &self.mundo { Some(m) if (p.e.modelo || m.tres) && s < 2 => m.finas[s].clone(), _ => self.amostra[s].clone() });
        }
        let numeros = [&p.e.p.vs, &p.e.p.ps].map(|e| {
            let mut d = vec![0f32; e.tamanho.next_multiple_of(16) / 4];
            for v in &e.valores { let x = self.valor(&v.nome, p, g, &medidas, &quadro); por_no_lugar(&mut d, v, &x) }
            d
        });
        if let Some(antes) = &self.receita {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            numeros.iter().for_each(|d| floats(d).hash(&mut h)); vistas.iter().flatten().for_each(|v| v.as_raw().hash(&mut h));
            let nova = h.finish().max(1); let (igual, inteira) = (nova == antes.conta, antes.inteira);
            self.receita = Some(Receita { conta: nova, inteira, igual });
            if igual && inteira { return Ok(false) }
        }
        // Solta o que ia ser lido antes de escrever nele.
        c.PSSetShaderResources(0, Some(&[const { None }; 10]));
        match self.mundo.as_ref().filter(|_| *g.alvo.0 == self.tela.rtv) {
            Some(m) => {
                c.OMSetRenderTargets(Some(&[Some(g.alvo.0.clone())]), &m.prof);
                // No Engine, o que deixa ver através nunca tapa o que vem depois, mesmo que o material peça.
                let grava = fundo.1 && mistura == Mistura::Tapa;
                c.OMSetDepthStencilState(&m.estados[fundo.0 as usize | (grava as usize) << 1], 0);
                c.RSSetState(if corta { &m.corta } else { &self.corte });
                if let Some((x, _)) = &m.estampa { c.PSSetShaderResources(11, Some(&[Some(x.vistas[0].clone())])); c.PSSetSamplers(11, Some(&[Some(self.amostra[0].clone())])) }
                if let Some(f) = &m.folha { c.PSSetShaderResources(10, Some(&[Some(f.vista.clone())])); c.PSSetSamplers(10, Some(&[Some(f.compara.clone())])) }
            }
            None => { c.OMSetRenderTargets(Some(&[Some(g.alvo.0.clone())]), None); if self.mundo.is_some() { c.RSSetState(&self.corte) } }
        }
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: g.alvo.1 as f32, Height: g.alvo.2 as f32, MaxDepth: 1.0, ..Default::default() }]));
        c.OMSetBlendState(&self.mistura[mistura as usize], None, u32::MAX);
        c.PSSetShaderResources(0, Some(&vistas)); c.PSSetSamplers(0, Some(&amostras)); c.VSSetShaderResources(0, Some(&vistas)); c.VSSetSamplers(0, Some(&amostras));
        for (d, b, vs) in [(&numeros[0], &p.e.bv, true), (&numeros[1], &p.e.bp, false)] {
            let Some(b) = b else { continue };
            self.encher(b, floats(d))?;
            if vs { c.VSSetConstantBuffers(0, Some(&[Some(b.clone())])) } else { c.PSSetConstantBuffers(0, Some(&[Some(b.clone())])) }
        }
        c.VSSetShader(&p.e.vs, None); c.PSSetShader(&p.e.ps, None); c.IASetInputLayout(p.e.forma.as_ref());
        Ok(true)
    }
    fn valor(&self, nome: &str, p: &Passe, g: &Volta, medidas: &[[f32; 4]; 10], quadro: &[[f32; 4]; 2]) -> Vec<f32> {
        if let Some(m) = &self.mundo { match nome {
            "v3_Cor" => return m.prontas[0].clone(), "v3_Onde" => return m.prontas[1].clone(), "v3_Mais" => return m.prontas[2].clone(), "v3_Folha" => return m.prontas[3].clone(), "v3_Grao" => return m.prontas[4].clone(), "v3_Rumo" => return m.prontas[5].clone(), "v3_Recorte" => return m.prontas[6].clone(),
            "g_LightsPosition" => return m.antigas[0].clone(), "g_LightsColorRadius" => return m.antigas[1].clone(), "g_LightsColorPremultiplied" => return m.antigas[2].clone(),
            "g_FogDistanceColor" => return m.neblina[0].clone(), "g_FogDistanceParams" => return m.neblina[1].clone(), "g_FogHeightColor" => return m.neblina[2].clone(), "g_FogHeightParams" => return m.neblina[3].clone(),
            "g_LightAmbientColor" => return m.ambiente[0].clone(), "g_LightSkylightColor" => return m.ambiente[1].clone(),
            "g_NormalModelMatrix" | "g_AltNormalModelMatrix" => return mundo::normais(&g.modelo),
            "g_EyePosition" if m.tres || p.e.modelo || p.e.acesa => return self.olho.to_vec(), "g_ViewUp" | "g_OrientationUp" if m.tres => return m.cima.to_vec(), "g_ViewRight" | "g_OrientationRight" if m.tres => return m.direita.to_vec(), "g_ViewForward" | "g_OrientationForward" if m.tres => return m.frente.to_vec(),
            _ => {}
        } }
        let m = |m: &M4| m.as_flattened().to_vec();
        let m3 = |m: &M4| (0..3).flat_map(|i| m[i][..3].to_vec()).collect::<Vec<f32>>();
        if let Some(r) = nome.strip_prefix("g_Texture") {
            if let Some(i) = r.chars().next().and_then(|c| c.to_digit(10)).map(|i| i as usize) {
                match &r[1..] { "Resolution" => return medidas[i].to_vec(), "Texel" => return vec![1.0 / medidas[i][0], 1.0 / medidas[i][1], medidas[i][0], medidas[i][1]], "Rotation" => return quadro[0].to_vec(), "Translation" => return quadro[1][..2].to_vec(), "MipMapInfo" => return vec![if matches!(p.le[i], Some(Le::TelaMole)) { self.tela.l.max(self.tela.a).ilog2() as f32 } else { 0.0 }], _ => {} }
            }
        }
        if let Some(r) = nome.strip_prefix("g_AudioSpectrum") {
            let n: usize = r.trim_end_matches(|c: char| c.is_alphabetic()).parse().unwrap_or(16);
            let s = &self.som[if r.ends_with("Right") { 64..128 } else { 0..64 }];
            return s.chunks(64 / n.clamp(1, 64)).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
        }
        match nome {
            "g_ModelViewProjectionMatrix" => m(&g.mvp), "g_EffectModelViewProjectionMatrix" => m(&g.mvp_de_verdade), "g_ModelViewProjectionMatrixInverse" => m(&inversa(&g.mvp)), "g_EffectModelViewProjectionMatrixInverse" => m(&inversa(&g.mvp_de_verdade)),
            "g_ModelMatrix" | "g_AltModelMatrix" | "g_EffectModelMatrix" => m(&g.modelo), "g_ModelMatrixInverse" => m(&inversa(&g.modelo)), "g_ViewProjectionMatrix" | "g_AltViewProjectionMatrix" => m(&self.vista), "g_NormalModelMatrix" | "g_AltNormalModelMatrix" => m3(&g.modelo),
            // Do ponto na tela para o ponto na imagem.
            "g_EffectTextureProjectionMatrix" => m(&g.mvp_de_verdade), "g_EffectTextureProjectionMatrixInverse" => m(&inversa(&g.mvp_de_verdade)),
            "g_Time" => vec![self.tempo], "g_Frametime" => vec![self.dt], "g_Daytime" => vec![(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86400) as f32 / 86400.0],
            "g_PointerPosition" => self.agua[0].to_vec(), "g_PointerPositionLast" => self.agua[1].to_vec(), "g_ParallaxPosition" => self.mouse.to_vec(),
            "g_Color4" => g.cor.to_vec(), "g_Color" if !p.valores.contains_key(nome) => g.cor[..3].to_vec(), // Num efeito, a força é a dele; a da camada já entrou na imagem.
            "g_UserAlpha" if g.antes.is_some() && p.valores.contains_key(nome) => p.valores[nome].em(self.tempo),
            // A do material e a da camada se multiplicam.
            "g_UserAlpha" if p.valores.contains_key(nome) => vec![p.valores[nome].n(self.tempo) * g.cor[3]],
            "g_Alpha" | "g_UserAlpha" if !p.valores.contains_key("g_Alpha") => vec![g.cor[3]],
            "g_TexelSize" => vec![1.0 / self.l as f32, 1.0 / self.a as f32], "g_TexelSizeHalf" => vec![0.5 / self.l as f32, 0.5 / self.a as f32], "g_Screen" => vec![self.l as f32, self.a as f32, self.l as f32 / self.a as f32], "g_AspectRatio" => vec![self.l as f32 / self.a as f32],
            "g_EyePosition" => if g.fundo { self.olho.to_vec() } else { vec![0.0, 0.0, 1.0e6] }, "g_ViewUp" | "g_OrientationUp" => vec![0.0, 1.0, 0.0], "g_ViewRight" | "g_OrientationRight" => vec![1.0, 0.0, 0.0], "g_OrientationForward" | "g_ViewForward" => vec![0.0, 0.0, 1.0],
            "g_RenderVar0" => g.var[0].to_vec(), "g_RenderVar1" => g.var[1].to_vec(),
            _ => p.valores.get(nome).map(|v| v.em(self.tempo)).unwrap_or_default(),
        }
    }
}
impl Obra<'_> {
    /// Cordas e caudas: uma fita que nós mesmos dobramos, com a textura ao comprido.
    fn fita(&mut self, formato: u32) -> std::result::Result<Rc<Etapas>, String> {
        // Fumaça costuma vir em dois canais: o claro e o quanto aparece.
        let troca = match formato { 8 | 10 => "c = c.rrrg;", 9 | 11 => "c = vec4(1.0, 1.0, 1.0, c.r);", _ => "" };
        let k = (format!("fita{formato}"), Combos::new());
        if let Some(p) = self.prontos.get(&k) { return p.clone() }
        let f = Fontes::soltas("uniform mat4 g_ModelViewProjectionMatrix;\nattribute vec3 a_Position;\nattribute vec2 a_TexCoord;\nattribute vec4 a_Color;\nvarying vec2 v_TexCoord;\nvarying vec4 v_Color;\nvoid main() { gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix); v_TexCoord = a_TexCoord; v_Color = a_Color; }", "uniform sampler2D g_Texture0;\nvarying vec2 v_TexCoord;\nvarying vec4 v_Color;\nvoid main() { vec4 c = texSample2D(g_Texture0, v_TexCoord); TROCA gl_FragColor = c * v_Color; }".replace("TROCA", troca).as_str());
        let r = shader::compilar(&f, &k.1).and_then(|p| Etapas::subir(self.d, p, false).map(Rc::new).map_err(|e| e.message()));
        self.prontos.insert(k, r.clone());
        r
    }
}
/// O que o Windows conta da música da vez.
#[derive(Default)]
pub struct Midia { pub titulo: String, pub artista: String, pub album: String, /** 0 nada, 1 tocando, 2 pausada. */ pub estado: u8, /** Em segundos. */ pub posicao: f32, pub duracao: f32, /** Trocou? Então a nova, em PNG ou JPG, ou nenhuma. */ pub capa: Option<Option<Vec<u8>>> }
/// A cor que manda na capa, outra bem diferente dela, a média, e as que dão para ler por cima.
fn cores_da_capa(p: &[u8]) -> [[f32; 3]; 5] {
    let mut c = vec![([0.0f32; 3], 0.0f32); 512];
    let passo = (p.len() / 4 / 4096).max(1) * 4;
    let (mut soma, mut n) = ([0.0f32; 3], 0.0f32);
    for x in p.chunks_exact(4).step_by(passo / 4) {
        let v = [x[0] as f32 / 255.0, x[1] as f32 / 255.0, x[2] as f32 / 255.0];
        let vivo = v.iter().copied().fold(0.0, f32::max) - v.iter().copied().fold(1.0, f32::min);
        let g = &mut c[(x[0] as usize >> 5) << 6 | (x[1] as usize >> 5) << 3 | x[2] as usize >> 5];
        let k = 0.15 + vivo; for i in 0..3 { g.0[i] += v[i] * k; soma[i] += v[i] } g.1 += k; n += 1.0;
    }
    c.retain(|g| g.1 > 0.0); c.sort_by(|a, b| b.1.total_cmp(&a.1));
    let cor = |g: &([f32; 3], f32)| g.0.map(|x| x / g.1);
    let media = soma.map(|x| x / n.max(1.0));
    let um = c.first().map_or(media, cor);
    let dois = c.iter().map(cor).find(|b| (0..3).map(|i| (b[i] - um[i]).powi(2)).sum::<f32>() > 0.12).unwrap_or(media);
    let claro = um[0] * 0.3 + um[1] * 0.59 + um[2] * 0.11 > 0.5;
    let forte = if claro { [0.0; 3] } else { [1.0; 3] };
    [um, dois, media, std::array::from_fn(|i| forte[i] * 0.85 + um[i] * 0.15), forte]
}
fn texto_de(v: &[f32]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ") }
impl Texto {
    /// O lado em que o texto está preso fica no lugar, e ele cresce para o outro. A margem não conta.
    /// No meio, quem fica centrado é o que está acima da linha: o rabo do "g" não puxa o texto para cima.
    fn puxar(&self, t: [f32; 2]) -> [f32; 2] { let k = |i: usize| 0.5 - self.forma.margem[i] as f32 / t[i].max(1.0); [-(self.forma.lado as f32) * k(0), self.alto as f32 * k(1) + self.letra.sobe[(self.alto + 1) as usize] / t[1].max(1.0)] }
}
/// Esquerda, baixo, direita, cima. Na textura, o topo é zero.
fn quadra(r: [f32; 4], uv: [f32; 2]) -> [Vertice; 4] { [(r[0], r[3], 0.0, 0.0), (r[2], r[3], uv[0], 0.0), (r[0], r[1], 0.0, uv[1]), (r[2], r[1], uv[0], uv[1])].map(|(x, y, u, v)| { let mut p = [0.0; PASSO]; p[0] = x; p[1] = y; p[3] = 1.0; p[4] = u; p[5] = v; for c in &mut p[8..12] { *c = 1.0 } p }) }
/// Na placa, cada linha de uma matriz e cada item de uma lista começa num múltiplo de quatro.
fn por_no_lugar(d: &mut [f32], v: &Valor, x: &[f32]) {
    let base = v.onde / 4;
    let (linhas, colunas) = (if v.linhas > 1 { v.linhas } else { 1 }, v.colunas.max(1));
    for q in 0..v.quantos { for l in 0..linhas { for c in 0..colunas {
        let (de, para) = (q * linhas * colunas + l * colunas + c, base + (q * linhas + l) * 4 + c);
        // Um número só, para vários lugares, vale para todos.
        if let (Some(d), Some(x)) = (d.get_mut(para), x.get(de).or(if x.len() == 1 && linhas == 1 { x.first() } else { None })) { *d = *x }
    } } }
}

// ---------- em 3D ----------
fn estado(d: &ID3D11Device, olha: bool, marca: bool, compara: D3D11_COMPARISON_FUNC) -> Result<ID3D11DepthStencilState> {
    let mut r = None;
    unsafe { d.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC { DepthEnable: (olha || marca).into(), DepthWriteMask: if marca { D3D11_DEPTH_WRITE_MASK_ALL } else { D3D11_DEPTH_WRITE_MASK_ZERO }, DepthFunc: if olha { compara } else { D3D11_COMPARISON_ALWAYS }, ..Default::default() }, Some(&mut r))?; }
    Ok(r.unwrap())
}
/// Uma folha que guarda só a distância. `ler`: um shader vai olhar para ela depois.
fn folha_funda(d: &ID3D11Device, l: u32, a: u32, ler: bool) -> Result<(ID3D11DepthStencilView, Option<ID3D11ShaderResourceView>)> {
    unsafe {
        let (mut t, mut v, mut s) = (None, None, None);
        d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: l, Height: a, MipLevels: 1, ArraySize: 1, Format: if ler { DXGI_FORMAT_R32_TYPELESS } else { DXGI_FORMAT_D32_FLOAT }, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_DEPTH_STENCIL.0 | if ler { D3D11_BIND_SHADER_RESOURCE.0 } else { 0 }) as u32, ..Default::default() }, None, Some(&mut t))?;
        let t = t.unwrap();
        d.CreateDepthStencilView(&t, Some(&D3D11_DEPTH_STENCIL_VIEW_DESC { Format: DXGI_FORMAT_D32_FLOAT, ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D, ..Default::default() }), Some(&mut v))?;
        if ler { d.CreateShaderResourceView(&t, Some(&D3D11_SHADER_RESOURCE_VIEW_DESC { Format: DXGI_FORMAT_R32_FLOAT, ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D, Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } } }), Some(&mut s))?; }
        Ok((v.unwrap(), s))
    }
}
fn cortador(d: &ID3D11Device, lado: D3D11_CULL_MODE, funde: bool, folga: f32) -> Result<ID3D11RasterizerState> {
    let mut r = None;
    unsafe { d.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: lado, FrontCounterClockwise: true.into(), DepthClipEnable: funde.into(), SlopeScaledDepthBias: folga, ..Default::default() }, Some(&mut r))?; }
    Ok(r.unwrap())
}
impl Mundo {
    fn novo(o: &mut Obra, s: &Value, camadas: &[Camada], tres: bool, l: u32, a: u32) -> std::result::Result<Self, String> {
        let e = |e: Error| e.message();
        let (g, opcoes, d) = (&s["general"], o.opcoes, o.d);
        let n = |v: &Value, p: f32| numeros(&resolver(v, opcoes)).first().copied().unwrap_or(p);
        let tripla = |v: &Value, p: P3| { let q = numeros(&resolver(v, opcoes)); if q.len() > 2 { [q[0], q[1], q[2]] } else { p } };
        let vazia = vec![];
        let objetos = s["objects"].as_array().unwrap_or(&vazia);
        // A câmera da cena é um objeto dela; sem nenhum, vale a do editor.
        let camera = objetos.iter().position(|j| !j["camera"].is_null());
        let c = &s["camera"];
        let abertura = camera.map_or(n(&g["fov"], 50.0), |i| n(&objetos[i]["fov"], n(&g["fov"], 50.0))).clamp(1.0, 170.0);
        let mut luzes = vec![];
        for (i, j) in objetos.iter().enumerate() {
            let Some(t) = j["light"].as_str() else { continue };
            let tipo = match t.trim_start_matches('l') { "directional" => 1, "point" => 2, "spot" => 3, "tube" => 4, _ => { o.avisos.push(format!("luz {t} ainda não acende")); continue } };
            luzes.push(Luz { camada: i, tipo, cone: [n(&j["outercone"], 45.0), n(&j["innercone"], 30.0)].map(|g| g.to_radians().cos()), ponta: tripla(&j["controlpoint"], [1.0, 0.0, 0.0]), cor: Vivo::novo(&j["color"], opcoes, &[1.0; 3]), forca: Vivo::novo(&j["intensity"], opcoes, &[1.0]), raio: n(&j["radius"], 1.0), expoente: n(&j["exponent"], 1.0), sombra: tipo == 1 && sim(&resolver(&j["castshadow"], opcoes), false), cortes: [n(&j["cascadedistance0"], 5.0), n(&j["cascadedistance1"], 20.0), n(&j["cascadedistance2"], 100.0)], facho: (tipo < 4 && sim(&resolver(&j["castvolumetrics"], opcoes), false)).then(|| [n(&j["density"], 1.0), n(&j["volumetricsexponent"], 1.0), n(&j["volumetricsscattering"], 0.5)]),
                estampa: (tipo == 3 && sim(&resolver(&j["usecookie"], opcoes), false)).then(|| { let q = resolver(&j["cookie"], opcoes); o.textura(q.as_str().filter(|q| !q.is_empty()).unwrap_or("cookie/flashlight1")) }).flatten() });
        }
        let (prof, ler) = folha_funda(d, l, a, luzes.iter().any(|l| l.facho.is_some())).map_err(e)?;
        let facho = match ler { Some(v) => Some((crate::facho::Facho::novo(d).map_err(e)?, v)), None => None };
        let folha = if luzes.iter().any(|l| l.sombra) && camadas.iter().any(|q| matches!(q.tipo, Tipo::Modelo { sombra: true, .. })) {
            let lado = 1024;
            let (prof, vista) = folha_funda(d, lado * 3, lado, true).map_err(e)?;
            let mut compara = None;
            unsafe { d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, ComparisonFunc: D3D11_COMPARISON_LESS_EQUAL, MaxLOD: f32::MAX, MaxAnisotropy: 1, ..Default::default() }, Some(&mut compara)).map_err(e)? }
            let p = shader::do_disco(&Fontes::soltas(mundo::SOMBRA[0], mundo::SOMBRA[1]), &Combos::new())?;
            Some(Folha3 { prof, vista: vista.unwrap(), estado: estado(d, true, true, D3D11_COMPARISON_LESS_EQUAL).map_err(e)?, corte: cortador(d, D3D11_CULL_NONE, false, 1.5).map_err(e)?, compara: compara.unwrap(), passe: Rc::new(Etapas::subir(d, p, true).map_err(e)?), lado })
        } else { None };
        let fina = |repete: bool| unsafe {
            let w = if repete { D3D11_TEXTURE_ADDRESS_WRAP } else { D3D11_TEXTURE_ADDRESS_CLAMP };
            let mut r = None; d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_ANISOTROPIC, AddressU: w, AddressV: w, AddressW: w, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 8, ..Default::default() }, Some(&mut r)).map(|_| r.unwrap())
        };
        let mut passeio = mundo::Passeio::default();
        for f in c["paths"].as_array().into_iter().flatten().chain(camera.map(|i| &objetos[i]["path"])).filter_map(Value::as_str) { if let Some(j) = o.f.json(f) { passeio.ler(&j) } }
        passeio.sorteia = camera.is_some_and(|i| objetos[i]["queuemode"].as_str() == Some("random"));
        let apaga = if passeio.trechos.len() > 1 && sim(&resolver(&g["camerafade"], opcoes), true) { o.material("materials/util/fade.json").and_then(|m| o.passe(&m[0], &Value::Null, &Value::Null, &[], 0, &[])).map_err(|e| o.avisos.push(format!("troca de câmera: {e}"))).ok() } else { None };
        // Onde começa, até onde vai crescendo, e quanto tapa no começo e no fim.
        let fumo = |q: &str| { let v = |c: &str, p: f32| n(&g[format!("fog{q}{c}").as_str()], p); let (de, ate, a, b) = (v("start", 0.0), v("end", 100.0), v("startdensity", 0.0), v("enddensity", 1.0)); vec![de, if (ate - de).abs() < 1e-4 { 1e-4 } else { ate - de }, a, b - a] };
        let neblina = [tripla(&g["fogdistancecolor"], [1.0; 3]).to_vec(), fumo("distance"), tripla(&g["fogheightcolor"], [1.0; 3]).to_vec(), fumo("height")];
        let olha = |p: &Passe| p.le.iter().enumerate().any(|(i, l)| p.e.olha >> i & 1 == 1 && matches!(l, Some(Le::Espelho)));
        let espelho = if tres && camadas.iter().any(|q| match &q.tipo { Tipo::Modelo { partes, .. } => partes.iter().any(|p| olha(&p.0)), Tipo::Imagem { base, .. } => olha(base), _ => false }) { let (l, a) = (l.div_ceil(2), a.div_ceil(2)); Some((Alvo::novo(d, l, a, DXGI_FORMAT_R8G8B8A8_UNORM).map_err(e)?, folha_funda(d, l, a, false).map_err(e)?.0)) } else { None };
        let perto = D3D11_COMPARISON_LESS_EQUAL;
        Ok(Self { camera, olhar: mundo::olhar(tripla(&c["eye"], [0.0, 0.0, 1.0]), tripla(&c["center"], [0.0; 3]), tripla(&c["up"], [0.0, 1.0, 0.0])), abertura, perto: n(&g["nearz"], 0.01).max(1e-4), longe: n(&g["farz"], 10000.0), luzes, ambiente: [tripla(&g["ambientcolor"], [0.2; 3]).to_vec(), tripla(&g["skylightcolor"], [0.3; 3]).to_vec()],
            prof, facho, lampadas: vec![], estados: [estado(d, false, false, perto).map_err(e)?, estado(d, true, false, perto).map_err(e)?, estado(d, false, true, perto).map_err(e)?, estado(d, true, true, perto).map_err(e)?], corta: cortador(d, D3D11_CULL_BACK, true, 0.0).map_err(e)?, folha, finas: [fina(false).map_err(e)?, fina(true).map_err(e)?], prontas: Default::default(), estampa: None, direita: [1.0, 0.0, 0.0], cima: [0.0, 1.0, 0.0], frente: [0.0, 0.0, -1.0], tres, separa: sim(&g["transparentsorting"], false), passeio, apagada: 0.0, apaga, neblina, espelho, antigas: Default::default() })
    }
}
impl Cena {
    fn modelo3(o: &mut Obra, q: &mut Camada, j: &Value, nome: &str) -> std::result::Result<(), String> {
        let pecas = match o.modelos.get(nome) { Some(p) => p.clone(), None => {
            let r = o.f.ler(nome).ok_or(format!("falta {nome}")).and_then(|b| mundo::pedacos(&b)?.iter().map(|p| Ok((p.materiais.clone(), Malha::subir(o.d, &b, p).map_err(|e| e.message())?))).collect::<std::result::Result<Vec<_>, String>>()).map(Rc::new);
            o.modelos.insert(nome.into(), r.clone()); r
        } }?;
        let mut partes = vec![];
        let roupa = numeros(&resolver(&j["skin"], o.opcoes)).first().copied().unwrap_or(0.0).max(0.0) as usize;
        for (k, (m, _)) in pecas.iter().enumerate() {
            match o.material(m.get(roupa).or(m.first()).map_or("", String::as_str)).and_then(|m| o.passe(&m[0], &Value::Null, &Value::Null, &[], q.id, &[("MODELO_3D", 1)])) { Ok(p) => partes.push((p, pecas.clone(), k)), Err(e) => o.avisos.push(format!("{}: {e}", q.nome)) }
        }
        // Os ossos só entram na conta quando alguma animação está ligada nesta camada.
        let mut dobras = vec![];
        if j["animationlayers"].as_array().is_some_and(|a| !a.is_empty()) { if let Some(b) = o.f.ler(nome) { if let Ok(ps) = mundo::pedacos(&b) {
            q.boneco = boneco::do_modelo(&b, ps.last().map_or(0, |p| p.indices.end), &j["animationlayers"], o.opcoes);
            if q.boneco.as_ref().is_some_and(Boneco::danca) { dobras = ps.iter().map(|p| mundo::Dobra::nova(o.d, &b, p)).collect() }
        } } }
        q.tipo = Tipo::Modelo { partes, dobras, reflete: sim(&resolver(&j["reflected"], o.opcoes), false), sombra: sim(&resolver(&j["castshadow"], o.opcoes), true) || j.get("castshadow").is_none() };
        Ok(())
    }
    /// Põe a câmera no lugar, conta das luzes ao shader e faz a sombra deste quadro.
    fn preparar_mundo(&mut self, cs: &[Camada]) -> Result<()> {
        let Some(mut m) = self.mundo.take() else { return Ok(()) };
        let r = self.mundo_do_quadro(cs, &mut m);
        self.mundo = Some(m);
        r
    }
    fn mundo_do_quadro(&mut self, cs: &[Camada], m: &mut Mundo) -> Result<()> {
        let t = self.tempo;
        for (i, q) in cs.iter().enumerate() { if let (Tipo::Modelo { dobras, .. }, Some(b)) = (&q.tipo, &q.boneco) { if !dobras.is_empty() && self.modelo(cs, i).1 { let pele = b.pele(t); for d in dobras.iter().flatten() { d.dobrar(&self.c, &pele) } } } }
        m.apagada = 0.0;
        if !m.tres {} else if let Some(([de, para, cima], luz)) = m.passeio.agora(t) { m.olhar = mundo::olhar(de, para, cima); m.apagada = 1.0 - luz }
        else if let Some(i) = m.camera {
            // A câmera olha para trás do próprio eixo, e não se estica com quem a carrega.
            let q = self.modelo(cs, i).0; let e: P3 = [q[3][0], q[3][1], q[3][2]]; let eixo = |k: usize| mundo::unitario([q[k][0], q[k][1], q[k][2]]);
            let z = eixo(2); m.olhar = mundo::olhar(e, std::array::from_fn(|k| e[k] - z[k]), eixo(1));
        }
        let aspecto = self.l as f32 / self.a as f32;
        if m.tres {
        let i = inversa(&m.olhar); let coluna = |k: usize| -> P3 { [m.olhar[0][k], m.olhar[1][k], m.olhar[2][k]] };
        self.olho = [i[3][0], i[3][1], i[3][2]]; (m.direita, m.cima, m.frente) = (coluna(0), coluna(1), coluna(2).map(|x| -x));
        self.vista = vezes(&m.olhar, &mundo::lente(m.abertura, aspecto, m.perto, m.longe)); self.vista_funda = self.vista;
        }
        let mut p: [Vec<f32>; 7] = [vec![0.0; 32], vec![0.0; 32], vec![0.0; 32], vec![0.0; 48], vec![0.0; 4], vec![0.0; 32], vec![0.0; 16]]; m.estampa = None;
        let mut velhas = [vec![0.0; 12], [0.0f32, 0.0, 0.0, 1.0].repeat(4), vec![0.0; 12]]; let mut n_velhas = 0;
        let mut quem_faz = None;
        for (k, (l, (q, _))) in m.luzes.iter().map(|l| (l, self.modelo(cs, l.camada))).filter(|(_, (_, v))| *v).take(8).enumerate() {
            let (c, f) = (l.cor.v3(t).map(|x| x * l.forca.n(t)), l.raio.max(1e-3)); let d = mundo::unitario([q[0][0], q[0][1], q[0][2]]); let e = [q[3][0], q[3][1], q[3][2]];
            p[0][k * 4..k * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], l.tipo as f32]);
            p[1][k * 4..k * 4 + 4].copy_from_slice(&[e[0], e[1], e[2], f]);
            p[2][k * 4..k * 4 + 4].copy_from_slice(&[l.expoente, 0.0, l.cone[0], l.cone[1].max(l.cone[0] + 1e-4)]);
            p[5][k * 4..k * 4 + 3].copy_from_slice(&if l.tipo == 4 { let f = mundo::ponto(l.ponta, &q); std::array::from_fn(|i| f[i] - e[i]) } else { d });
            if l.sombra && m.folha.is_some() && quem_faz.is_none() { quem_faz = Some((d, l.cortes)); p[2][k * 4 + 1] = 1.0 }
            // Uma por cena, como lá.
            if let (Some(x), None) = (&l.estampa, &m.estampa) { let r = mundo::recorte(&q, l.cone[0]); p[6] = r.as_flattened().to_vec(); m.estampa = Some((x.clone(), r)); p[2][k * 4 + 1] = 1.0 }
            // Os shaders antigos só conhecem quatro luzes, todas de ponto.
            if l.tipo != 1 && n_velhas < 4 {
                let i = n_velhas; n_velhas += 1;
                velhas[0][i * 3..i * 3 + 3].copy_from_slice(&e); velhas[1][i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], f]);
                for j in 0..3 { velhas[2][if i < 3 { i * 4 + j } else { j * 4 + 3 }] = c[j] * f * f }
            }
        }
        m.antigas = velhas;
        let lampadas = if m.facho.is_none() { vec![] } else { m.luzes.iter().filter_map(|l| { let f = l.facho?; let (q, v) = self.modelo(cs, l.camada); let k = l.forca.n(t); (v && k > 0.0).then(|| crate::facho::Lampada { onde: [q[3][0], q[3][1], q[3][2]], raio: l.raio.max(1e-3), frente: mundo::unitario([q[0][0], q[0][1], q[0][2]]), expoente: f[1], cor: l.cor.v3(t).map(|x| x * k * f[2]), densidade: f[0], cone: match l.tipo { 1 => [-3.0; 2], 3 => [l.cone[0], l.cone[1].max(l.cone[0] + 1e-4)], _ => [-2.0; 2] }, sombra: l.sombra, estampa: l.estampa.is_some() }) }).collect() };
        m.lampadas = lampadas;
        unsafe { self.c.ClearDepthStencilView(&m.prof, D3D11_CLEAR_DEPTH.0, 1.0, 0) }
        if let (Some((d, cortes)), Some(f)) = (quem_faz, &m.folha) {
            // Quem faz sombra, e a bola que cerca cada um. O que é vazado deixa a luz passar.
            let mut tapam = vec![];
            for (i, q) in cs.iter().enumerate() { if let Tipo::Modelo { partes, dobras, sombra: true, .. } = &q.tipo {
                let (w, v) = self.modelo(cs, i);
                if !v { continue }
                let estica = (0..3).map(|k| (w[k][0].powi(2) + w[k][1].powi(2) + w[k][2].powi(2)).sqrt()).fold(0.0, f32::max);
                for (p, x, k) in partes { if p.mistura != Mistura::Tapa { continue } let d = dobras.get(*k).and_then(Option::as_ref); let b = d.map_or(x[*k].1.bola, |d| d.bola()); tapam.push((w, (&x[*k].1, d), (mundo::ponto(b.0, &w), b.1 * estica))) }
            } }
            let bolas: Vec<(P3, f32)> = tapam.iter().map(|x| x.2).collect();
            let c = &self.c;
            unsafe {
                c.PSSetShaderResources(10, Some(&[None])); c.OMSetRenderTargets(None, &f.prof);
                c.ClearDepthStencilView(&f.prof, D3D11_CLEAR_DEPTH.0, 1.0, 0);
                c.OMSetDepthStencilState(&f.estado, 0); c.RSSetState(&f.corte); c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                c.VSSetShader(&f.passe.vs, None); c.PSSetShader(None, None); c.IASetInputLayout(f.passe.forma.as_ref());
            }
            let mut de = m.perto;
            for (k, ate) in cortes.into_iter().enumerate() {
                if ate <= de { continue }
                let mut b = if m.tres { mundo::fatia(self.olho, m.frente, m.abertura, aspecto, de, ate) } else { ([self.olho[0], self.olho[1], 0.0], self.inteira[0].hypot(self.inteira[1]) / 2.0) }; de = ate;
                // Se tudo o que existe cabe em menos espaço, a folha fica toda para ele.
                if let Some(t) = mundo::em_volta(&bolas) { if t.1 < b.1 { b = t } }
                let folha = mundo::da_luz(d, b, &bolas, f.lado as f32);
                p[3][k * 16..k * 16 + 16].copy_from_slice(folha.as_flattened()); p[4][k] = 2.0 * b.1 / f.lado as f32;
                unsafe {
                    self.c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: (k as u32 * f.lado) as f32, Width: f.lado as f32, Height: f.lado as f32, MaxDepth: 1.0, ..Default::default() }]));
                    for (w, (malha, dobra), b) in &tapam { if mundo::cabe(*b, &folha) { if let Some(u) = &f.passe.bv {
                        let mvp = vezes(w, &folha); let mut x = vec![0f32; f.passe.p.vs.tamanho.next_multiple_of(16) / 4];
                        for v in &f.passe.p.vs.valores { por_no_lugar(&mut x, v, mvp.as_flattened()) }
                        self.encher(u, floats(&x))?; self.c.VSSetConstantBuffers(0, Some(&[Some(u.clone())]));
                        malha.desenhar(&self.c, *dobra);
                    } } }
                }
            }
            p[4][3] = 1.0 / f.lado as f32;
            unsafe { self.c.OMSetRenderTargets(None, None); self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP); self.c.RSSetState(&self.corte) }
        }
        m.prontas = p;
        Ok(())
    }
}
