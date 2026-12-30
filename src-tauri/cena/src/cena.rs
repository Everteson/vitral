//! A cena montada: quem são as camadas, por quais passes cada uma passa, e o desenho de um quadro.
use std::{collections::{BTreeMap, HashMap}, path::Path, rc::Rc};
use serde_json::{json, Value};
use windows::{core::*, Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*}};
use crate::{boneco::{self, Boneco}, pacote::Fonte, particulas::*, roteiro::{Roteiros, Um}, shader::{self, Combos, Fontes, Pronto, Valor}, texto::{Forma, Letra}, textura::{self, Textura}, valor::*};

#[derive(Clone)]
struct Alvo { t: ID3D11Texture2D, rtv: ID3D11RenderTargetView, srv: ID3D11ShaderResourceView, l: u32, a: u32 }
/// De onde um passe lê.
#[derive(Clone)]
enum Le { Fixa(Rc<Textura>), /** O resultado do passe de antes. */ Antes, /** Uma folha de rascunho do efeito. */ Folha(usize), /** O que já foi desenhado da cena. */ Tela, /** O resultado de outra camada. */ Camada(i64), Preta, /** A capa do disco: a de agora ou a de antes, e o que o autor pôs no lugar. */ Capa(usize, Option<Rc<Textura>>) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mistura { Tapa, Normal, Soma }
fn mistura(t: &str) -> Mistura { match t { "translucent" => Mistura::Normal, "additive" => Mistura::Soma, _ => Mistura::Tapa } }

struct Etapas { p: Pronto, vs: ID3D11VertexShader, ps: ID3D11PixelShader, forma: Option<ID3D11InputLayout>, bv: Option<ID3D11Buffer>, bp: Option<ID3D11Buffer> }
struct Passe { e: Rc<Etapas>, valores: HashMap<String, Vivo>, le: [Option<Le>; 10], alvo: Option<usize>, mistura: Mistura }
enum Comando { Passe(Passe), Copia { de: Option<usize>, para: usize }, Troca(usize, usize) }
struct Efeito { visivel: Value, /** Um roteiro que mostra e esconde. */ manda: Option<Rc<Mandado>>, folhas: Vec<Alvo>, passos: Vec<Comando> }
enum Tipo { Imagem { base: Passe, fim: Option<Passe>, efeitos: Vec<Efeito>, /** Vão e volta entre os passes. */ par: Option<[Alvo; 2]>, copia_tela: bool }, Particulas { s: Box<Sistema>, passes: Vec<Option<Passe>> }, Nada }
struct Camada { id: i64, pai: Option<i64>, nome: String, origem: Vivo, escala: Vivo, giro: Vivo, cor: Vivo, alfa: Vivo, brilho: Vivo, visivel: bool, usada: bool, fundo: [f32; 2], tam: [f32; 2], desvio: [f32; 2], tela_toda: bool, texto: Option<Texto>, boneco: Option<Boneco>, tipo: Tipo, /** O quadro em que um roteiro a deixou. */ parado: Option<usize>, /** Qual do par ficou com o resultado. */ pronto: usize }
struct Texto { letra: Letra, forma: Forma, alto: i8, agora: String }
struct Brilho { a: [Alvo; 3], passes: [Passe; 4] }

/// O que muda a cada quadro e a cena não sabe sozinha.
#[derive(Clone, Default)]
pub struct Agora { pub dt: f32, /** De 0 a 1, do canto de cima à esquerda. */ pub mouse: [f32; 2], /** Graves primeiro, esquerda e direita, 64 cada. */ pub som: Vec<f32> }

pub struct Cena {
    d: ID3D11Device, c: ID3D11DeviceContext, camadas: Vec<Camada>, tela: Alvo, copia: Alvo, l: u32, a: u32, vista: M4, fundo: [f32; 4], paralaxe: Option<(f32, f32, f32)>, /** Tamanho da cena inteira, mesmo o que fica fora da tela. */ inteira: [f32; 2], /** Velocidade, força e aspereza do tremor. */ treme: Option<[f32; 3]>, capas: [Option<Rc<Textura>>; 2], parado: Option<usize>, mouse: [f32; 2], cru: [f32; 2], /** O que os efeitos de água sentem: agora e no quadro de antes. */ agua: [[f32; 2]; 2], /** Quem é desenhado primeiro. */ ordem: Vec<usize>, /** A mesma vista, com profundidade: é a das partículas que voam. */ vista_funda: M4, olho: [f32; 3], brilho: Option<Brilho>, tempo: f32, dt: f32, som: Vec<f32>,
    quadra: ID3D11Buffer, pontos: Option<(ID3D11Buffer, usize)>, indices: Option<(ID3D11Buffer, usize)>, mistura: [ID3D11BlendState; 3], amostra: [ID3D11SamplerState; 4], corte: ID3D11RasterizerState, preta: Rc<Textura>,
    /** O que não deu para fazer, para contar a quem usa. */ pub avisos: Vec<String>, pub sons: Vec<Som>, roteiros: Option<Roteiros>, mandados: Vec<Rc<Mandado>>, ouve: bool, musica: bool, /** Segundos nos roteiros e no quadro inteiro, somados. */ pub gasto: [f32; 2],
}
#[derive(Clone, Debug)]
pub struct Som { /** O primeiro arquivo, como veio: mp3, ogg... */ pub dados: Vec<u8>, pub arquivos: Vec<String>, pub volume: f32, pub repete: bool }

struct Obra<'a> { d: &'a ID3D11Device, c: &'a ID3D11DeviceContext, f: &'a Fonte, opcoes: &'a Value, texturas: HashMap<String, Option<Rc<Textura>>>, textos: HashMap<String, std::result::Result<Rc<Fontes>, String>>, prontos: HashMap<(String, Combos), std::result::Result<Rc<Etapas>, String>>, preta: Rc<Textura>, avisos: Vec<String> }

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
impl Alvo { fn novo(d: &ID3D11Device, l: u32, a: u32, f: DXGI_FORMAT) -> Result<Self> { let (t, rtv, srv) = alvo_novo(d, l, a, f)?; Ok(Self { t, rtv, srv, l: l.max(1), a: a.max(1) }) } }
fn formato(t: &str) -> DXGI_FORMAT { match t { "rgba16f" | "rgba16161616f" => DXGI_FORMAT_R16G16B16A16_FLOAT, "rg1616f" => DXGI_FORMAT_R16G16_FLOAT, "r16f" => DXGI_FORMAT_R16_FLOAT, "rg88" => DXGI_FORMAT_R8G8_UNORM, "r8" => DXGI_FORMAT_R8_UNORM, "rgba1010102" => DXGI_FORMAT_R10G10B10A2_UNORM, _ => DXGI_FORMAT_R8G8B8A8_UNORM } }
unsafe fn buffer(d: &ID3D11Device, n: usize, tipo: D3D11_BIND_FLAG, dados: Option<&[u8]>) -> Result<ID3D11Buffer> {
    let mut b = None;
    d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: n as u32, Usage: if dados.is_some() || tipo == D3D11_BIND_CONSTANT_BUFFER { D3D11_USAGE_DEFAULT } else { D3D11_USAGE_DYNAMIC }, BindFlags: tipo.0 as u32, CPUAccessFlags: if dados.is_some() || tipo == D3D11_BIND_CONSTANT_BUFFER { 0 } else { D3D11_CPU_ACCESS_WRITE.0 as u32 }, ..Default::default() }, dados.map(|x| D3D11_SUBRESOURCE_DATA { pSysMem: x.as_ptr() as _, ..Default::default() }).as_ref().map(|x| x as *const _), Some(&mut b))?;
    Ok(b.unwrap())
}
/// Um vértice serve para tudo: lugar, textura, cor e o que é das partículas.
const PASSO: usize = 18;
type Vertice = [f32; PASSO];
fn onde_mora(nome: &str) -> usize { match nome { "A_POSITION" | "A_POSITIONVEC4" => 0, "A_TEXCOORD" | "A_TEXCOORDVEC4" => 4, "A_COLOR" => 8, "A_TEXCOORDVEC4C1" => 12, "A_TEXCOORDC2" => 16, _ => 0 } }
fn floats(v: &[f32]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as _, v.len() * 4) } }

impl Obra<'_> {
    fn textura(&mut self, nome: &str) -> Option<Rc<Textura>> {
        if let Some(t) = self.texturas.get(nome) { return t.clone() }
        let t = self.f.ler(&format!("materials/{nome}.tex")).and_then(|b| textura::abrir(&b)).and_then(|b| {
            if b.video { self.avisos.push(format!("{nome}: textura em vídeo ainda não toca")); return None }
            Textura::subir(self.d, self.c, &b).map_err(|e| self.avisos.push(format!("{nome}: {}", e.message()))).ok()
        }).map(Rc::new);
        if t.is_none() { self.avisos.push(format!("falta a textura {nome}")) }
        self.texturas.insert(nome.into(), t.clone());
        t
    }
    fn le(&mut self, nome: &str, folhas: &[String], eu: i64) -> Option<Le> {
        if nome == "previous" { return Some(Le::Antes) }
        if let Some(i) = folhas.iter().position(|f| f == nome) { return Some(Le::Folha(i)) }
        if matches!(nome, "_rt_FullFrameBuffer" | "_rt_MipMappedFrameBuffer") { return Some(Le::Tela) }
        if let Some(r) = nome.strip_prefix("_rt_imageLayerComposite_") { let id = r.split('_').next()?.parse().ok()?; return Some(if id == eu { Le::Antes } else { Le::Camada(id) }) }
        if nome.starts_with("_rt_") || nome.starts_with("_alias_") { return Some(Le::Preta) }
        self.textura(nome).map(Le::Fixa)
    }
    fn etapas(&mut self, nome: &str, combos: Combos) -> std::result::Result<Rc<Etapas>, String> {
        let t = match self.textos.get(nome) { Some(t) => t.clone(), None => { let t = shader::ler(self.f, nome).map(Rc::new); self.textos.insert(nome.into(), t.clone()); t } }?;
        let k = (nome.to_string(), combos);
        if let Some(p) = self.prontos.get(&k) { return p.clone() }
        let r = shader::do_disco(&t, &k.1).and_then(|p| Etapas::subir(self.d, p).map(Rc::new).map_err(|e| e.message()));
        self.prontos.insert(k, r.clone());
        r
    }
    /// Um passe: o do material, com o que a cena muda por cima.
    fn passe(&mut self, m: &Value, extra: &Value, bind: &Value, folhas: &[String], eu: i64, mais: &[(&str, i64)]) -> std::result::Result<Passe, String> {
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
            } else if let Some(n) = da_cena(extra).or_else(|| da_cena(m)) {
                le[i] = self.le(&n, folhas, eu);
                if le[i].is_some() && !a.combo.is_empty() { combos.insert(a.combo.to_uppercase(), 1); }
            } else if let Some(n) = a.padrao.as_ref().and_then(|p| p.as_str()).filter(|s| !s.is_empty()) { le[i] = self.le(n, folhas, eu) }
        } }
        for b in bind.as_array().into_iter().flatten() { if let (Some(n), Some(i)) = (b["name"].as_str(), b["index"].as_u64()) { if i < 10 { le[i as usize] = self.le(n, folhas, eu) } } }
        for v in [m, extra] { for (c, n) in v["combos"].as_object().into_iter().flatten() { let n = resolver(n, self.opcoes); if let Some(n) = n.as_i64().or(n.as_str().and_then(|s| s.parse().ok())).or(n.as_bool().map(|b| b as i64)) { combos.insert(c.to_uppercase(), n); } } }
        for (c, n) in mais { combos.insert(c.to_string(), *n); }
        // Luz e reflexo pedem peças que o próprio programa escreve na hora.
        for c in ["LIGHTING", "REFLECTION", "FOG", "HDR", "PUPPET_VIRTUAL_DEPTH"] { combos.insert(c.into(), 0); }
        for (i, l) in le.iter().enumerate() { if let Some(Le::Fixa(t)) = l { combos.insert(format!("TEX{i}FORMAT"), t.formato as i64); if i == 0 && !t.quadros.is_empty() { combos.insert("SPRITESHEET".into(), 1); } } }
        if !matches!(&le[0], Some(Le::Fixa(t)) if !t.quadros.is_empty()) { combos.insert("SPRITESHEET".into(), 0); }
        let mut valores = HashMap::new();
        for a in t.anotadas.iter().filter(|a| !a.tipo.starts_with("sampler")) {
            // O nome exato ganha: um efeito que mudou de versão guarda sobras com a letra trocada ("Strength" ao lado de "strength").
            let acha = |v: &Value| { let o = v["constantshadervalues"].as_object()?; [&a.material, &a.rotulo].into_iter().filter(|n| !n.is_empty()).find_map(|n| o.get(n.as_str())).or_else(|| o.iter().find(|(k, _)| !a.material.is_empty() && k.eq_ignore_ascii_case(&a.material) || !a.rotulo.is_empty() && k.eq_ignore_ascii_case(&a.rotulo)).map(|x| x.1)).cloned() };
            let p = a.padrao.as_ref().map(numeros).unwrap_or_default();
            if let Some(v) = acha(extra).or_else(|| acha(m)) { valores.insert(a.nome.clone(), Vivo::novo(&v, self.opcoes, &p)); } else if !p.is_empty() { valores.insert(a.nome.clone(), Vivo::fixo(&p)); }
        }
        Ok(Passe { e: self.etapas(nome, combos)?, valores, le, alvo: None, mistura: mistura(m["blending"].as_str().unwrap_or("normal")) })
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
        Ok(Efeito { visivel, manda, folhas, passos })
    }
}
fn qual_textura(nome: &str) -> Option<usize> { nome.strip_prefix("g_Texture").and_then(|n| n.parse().ok()).filter(|n| *n < 10) }
impl Etapas {
    fn subir(d: &ID3D11Device, p: Pronto) -> Result<Self> {
        unsafe {
            let (mut vs, mut ps, mut forma) = (None, None, None);
            d.CreateVertexShader(&p.vs.codigo, None, Some(&mut vs))?;
            d.CreatePixelShader(&p.ps.codigo, None, Some(&mut ps))?;
            // O nome guarda o número do fim à parte: "A_TEXCOORDVEC4C1" é "A_TEXCOORDVEC4C", 1.
            let nomes: Vec<(std::ffi::CString, u32, usize, usize, bool)> = p.entradas.iter().map(|(n, q, inteiro)| { let b = n.trim_end_matches(|c: char| c.is_ascii_digit()); (std::ffi::CString::new(b).unwrap(), n[b.len()..].parse().unwrap_or(0), onde_mora(n), *q, *inteiro) }).collect();
            let desc: Vec<D3D11_INPUT_ELEMENT_DESC> = nomes.iter().map(|(n, i, o, q, inteiro)| D3D11_INPUT_ELEMENT_DESC { SemanticName: PCSTR(n.as_ptr() as _), SemanticIndex: *i, Format: match (q, inteiro) { (1, _) => DXGI_FORMAT_R32_FLOAT, (2, _) => DXGI_FORMAT_R32G32_FLOAT, (3, _) => DXGI_FORMAT_R32G32B32_FLOAT, (_, true) => DXGI_FORMAT_R32G32B32A32_UINT, _ => DXGI_FORMAT_R32G32B32A32_FLOAT }, InputSlot: 0, AlignedByteOffset: *o as u32 * 4, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, InstanceDataStepRate: 0 }).collect();
            if !desc.is_empty() { d.CreateInputLayout(&desc, &p.vs.codigo, Some(&mut forma))? }
            let b = |n: usize| if n > 0 { buffer(d, n.next_multiple_of(16), D3D11_BIND_CONSTANT_BUFFER, None).map(Some) } else { Ok(None) };
            Ok(Self { bv: b(p.vs.tamanho)?, bp: b(p.ps.tamanho)?, vs: vs.unwrap(), ps: ps.unwrap(), forma, p })
        }
    }
}

/// O que um passe sabe do lugar onde está.
struct Volta<'a> { fundo: bool, mvp: M4, modelo: M4, cor: [f32; 4], antes: Option<&'a ID3D11ShaderResourceView>, antes_tam: [f32; 2], folhas: &'a [Alvo], alvo: (&'a ID3D11RenderTargetView, u32, u32), var: [[f32; 4]; 2], mvp_de_verdade: M4 }

impl Cena {
    /// `pasta`: a da cena. `comuns`: a `assets` do Wallpaper Engine. `l` e `a`: a tela, em pixels.
    pub fn abrir(d: &ID3D11Device, c: &ID3D11DeviceContext, pasta: &Path, comuns: &Path, l: u32, a: u32) -> std::result::Result<Self, String> {
        let f = Fonte::abrir(pasta, comuns)?;
        let projeto = std::fs::read_to_string(pasta.join("project.json")).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        let nome = projeto["file"].as_str().unwrap_or("scene.json");
        let s = f.json(nome).or_else(|| f.json("scene.json")).or_else(|| f.json("gifscene.json")).ok_or("Não achei a cena dentro do pacote.")?;
        let opcoes = projeto["general"]["properties"].clone();
        let e = |e: Error| e.message();
        let branca = |v: u8| Textura::subir(d, c, &textura::Bruta { formato: 0, marcas: 0, l: 4, a: 4, il: 4, ia: 4, imagens: vec![vec![textura::Nivel { l: 4, a: 4, dados: [v, v, v, 255].repeat(16) }]], quadros: vec![], video: false }).map(Rc::new);
        let mut o = Obra { d, c, f: &f, opcoes: &opcoes, texturas: HashMap::new(), textos: HashMap::new(), prontos: HashMap::new(), preta: branca(0).map_err(e)?, avisos: vec![] };
        let g = &s["general"];
        let n = |c: &str, p: f32| numeros(&resolver(&g[c], &opcoes)).first().copied().unwrap_or(p);
        let liga = |c: &str| sim(&resolver(&g[c], &opcoes), false);
        if g["orthogonalprojection"].is_null() { return Err("Esta cena é em 3D, e ainda não sei desenhar essas.".into()) }
        let auto = sim(&g["orthogonalprojection"]["auto"], false);
        let tam = if auto { s["objects"].as_array().into_iter().flatten().find_map(|j| { let m = f.json(j["image"].as_str()?)?; let q = numeros(&j["size"]); if q.len() > 1 { return Some([q[0], q[1]]) } let mat = f.json(m["material"].as_str()?)?; let t = textura::abrir(&f.ler(&format!("materials/{}.tex", mat["passes"][0]["textures"][0].as_str()?))?)?; Some(t.quadros.first().map_or([t.il as f32, t.ia as f32], |q| [q.lx, q.ay])) }).unwrap_or([l as f32, a as f32]) } else { [numeros(&g["orthogonalprojection"]["width"]).first().copied().unwrap_or(1920.0), numeros(&g["orthogonalprojection"]["height"]).first().copied().unwrap_or(1080.0)] };
        // Enche a tela sem esticar: o que sobra fica de fora, igual dos dois lados.
        let k = (tam[0] / l as f32).min(tam[1] / a as f32) / n("zoom", 1.0).max(0.01);
        let (vl, va) = (l as f32 * k, a as f32 * k);
        let vista = vezes(&mover(-tam[0] / 2.0, -tam[1] / 2.0, 0.0), &{ let mut m = escalar(2.0 / vl, 2.0 / va, 0.00005); m[3][2] = 0.5; m });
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
                else {
                    if let Some(x) = j["sound"].as_array() { if q.visivel && !sim(&j["startsilent"], false) { sons.push(Som { dados: vec![], arquivos: x.iter().filter_map(|s| s.as_str().map(str::to_string)).collect(), volume: numeros(&resolver(&j["volume"], &opcoes)).first().copied().unwrap_or(1.0), repete: j["playbackmode"].as_str() != Some("single") }) } }
                    else if !j["model"].is_null() { o.avisos.push(format!("{}: modelo 3D ainda não aparece", q.nome)) }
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
            for (campo, v) in [("origin", &mut q.origem), ("scale", &mut q.escala), ("angles", &mut q.giro), ("color", &mut q.cor), ("alpha", &mut q.alfa)] { if let Some(m) = v.roteiro.take() { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: campo.into(), num: None, valor: vec![], anim: m.anim.clone() }) } }
            for campo in ["visible", "text"] { if let Some(c) = j[campo]["script"].as_str() { roteiros.push(Um { codigo: c.into(), props: props(&j[campo], &opcoes), camada: i, campo: campo.into(), num: None, valor: vec![], anim: Value::Null }) } }
            if let Tipo::Imagem { efeitos, .. } = &q.tipo { for m in efeitos.iter().filter_map(|e| e.manda.as_ref()) { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: "visible".into(), num: Some(mandados.len()), valor: m.agora.borrow().clone(), anim: Value::Null }); mandados.push(m.clone()) } }
            if let Tipo::Imagem { efeitos, .. } = &q.tipo { for p in efeitos.iter().flat_map(|e| &e.passos) { if let Comando::Passe(p) = p { for (n, v) in &p.valores { if let Some(m) = &v.roteiro { roteiros.push(Um { codigo: m.codigo.clone(), props: m.props.clone(), camada: i, campo: n.clone(), num: Some(mandados.len()), valor: m.agora.borrow().clone(), anim: m.anim.clone() }); mandados.push(m.clone()) } } } } }
        }
        let ouve = roteiros.iter().any(|r| r.codigo.contains("registerAudioBuffers")) || camadas.iter().any(|q| if let Tipo::Imagem { efeitos, .. } = &q.tipo { efeitos.iter().flat_map(|e| &e.passos).any(|p| matches!(p, Comando::Passe(p) if p.e.p.vs.valores.iter().chain(&p.e.p.ps.valores).any(|v| v.nome.starts_with("g_AudioSpectrum")))) } else { false });
        let musica = roteiros.iter().any(|r| r.codigo.contains("export function media"));
        let roteiros = if roteiros.is_empty() { None } else {
            let c: Vec<Value> = camadas.iter().enumerate().map(|(i, q)| { let j = &s["objects"][i]; json!({ "nome": q.nome, "id": q.id, "pai": q.pai, "origin": texto_de(&q.origem.v3(0.0)), "scale": texto_de(&q.escala.v3(0.0)), "angles": texto_de(&q.giro.v3(0.0).map(f32::to_degrees)), "color": texto_de(&q.cor.v3(0.0)), "alpha": q.alfa.n(0.0), "visible": q.visivel, "text": q.texto.as_ref().map(|t| t.agora.clone()), "size": texto_de(&q.tam), "fundo": texto_de(&q.fundo), "pointsize": numeros(&j["pointsize"]).first(), "quadros": if let Tipo::Imagem { base, .. } = &q.tipo { if let Some(Le::Fixa(t)) = &base.le[0] { t.quadros.len() } else { 0 } } else { 0 }, "h": j["horizontalalign"].as_str(), "v": j["verticalalign"].as_str() }) }).collect();
            let u: Value = Value::Object(opcoes.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.get("value")?.clone()))).collect());
            Roteiros::novo(&roteiros, Value::Array(c), tam, [l as f32, a as f32], u).map_err(|e| o.avisos.push(format!("roteiros: {e}"))).ok()
        };
        // As que os roteiros criam ao começar: barras de som, quase sempre.
        let (novas, ordem) = roteiros.as_ref().map(|r: &Roteiros| r.criadas()).unwrap_or_default();
        for j in &novas {
            let mut q = Self::vazia(j, j["id"].as_i64().unwrap_or(-1), &opcoes);
            if let Some(m) = j["image"].as_str() {
                // O caminho que o autor escreve não tem a pasta da Oficina.
                let da_oficina = m.replacen("models/", &format!("models/workshop/{}/", j["__de"].as_str().unwrap_or_default()), 1);
                let m = if f.json(m).is_none() && f.json(&da_oficina).is_some() { da_oficina.as_str() } else { m };
                if let Err(e) = Self::imagem(&mut o, &mut q, j, m, tam, [l, a], k) { if !o.avisos.contains(&e) { o.avisos.push(e) } }
            }
            camadas.push(q);
        }
        let ordem = if ordem.len() == camadas.len() { ordem } else { (0..camadas.len()).collect() };
        let bruto = DXGI_FORMAT_R8G8B8A8_UNORM;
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
        let (preta, avisos) = (o.preta.clone(), std::mem::take(&mut o.avisos));
        drop(o);
        let bl = |m: Mistura| unsafe {
            let mut b = D3D11_BLEND_DESC::default();
            let (s, t, sa, ta) = match m { Mistura::Tapa => (D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_ONE, D3D11_BLEND_ZERO), Mistura::Normal => (D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_INV_SRC_ALPHA), Mistura::Soma => (D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_ONE) };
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
            Ok(Self { camadas, tela: Alvo::novo(d, l, a, bruto).map_err(e)?, copia: Alvo::novo(d, l, a, bruto).map_err(e)?, l, a, vista, fundo: [cor.first().copied().unwrap_or(0.0), cor.get(1).copied().unwrap_or(0.0), cor.get(2).copied().unwrap_or(0.0), 1.0], inteira: tam, treme: liga("camerashake").then(|| [n("camerashakespeed", 3.0), n("camerashakeamplitude", 0.5), n("camerashakeroughness", 1.0)]), capas: [None, None], parado: None, paralaxe: liga("cameraparallax").then(|| (n("cameraparallaxamount", 0.5), n("cameraparallaxmouseinfluence", 0.5), n("cameraparallaxdelay", 0.1))), mouse: [0.5; 2], cru: [0.5; 2], agua: [[0.5; 2]; 2], ordem, vista_funda, olho, brilho, tempo: 0.0, dt: 0.0, som: vec![0.0; 128],
                quadra: buffer(d, PASSO * 4 * 4, D3D11_BIND_VERTEX_BUFFER, None).map_err(e)?, pontos: None, indices: None, mistura: [bl(Mistura::Tapa).map_err(e)?, bl(Mistura::Normal).map_err(e)?, bl(Mistura::Soma).map_err(e)?], amostra: [am(false, true).map_err(e)?, am(true, true).map_err(e)?, am(false, false).map_err(e)?, am(true, false).map_err(e)?], corte: corte.unwrap(), preta, avisos, sons, musica, roteiros, mandados, gasto: [0.0; 2], ouve, d: d.clone(), c: c.clone() })
        }
    }
    fn vazia(j: &Value, id: i64, opcoes: &Value) -> Camada {
        let v = |c: &str, p: &[f32]| Vivo::novo(&j[c], opcoes, p);
        Camada { id, pai: j["parent"].as_i64(), nome: j["name"].as_str().unwrap_or_default().into(), origem: v("origin", &[0.0; 3]), escala: v("scale", &[1.0; 3]), giro: v("angles", &[0.0; 3]), cor: v("color", &[1.0; 3]), alfa: v("alpha", &[1.0]), brilho: v("brightness", &[1.0]), visivel: sim(&resolver(&j["visible"], opcoes), true) || j.get("visible").is_none(), usada: false, fundo: { let p = numeros(&resolver(&j["parallaxDepth"], opcoes)); [p.first().copied().unwrap_or(1.0), p.get(1).or(p.first()).copied().unwrap_or(1.0)] }, tam: [0.0; 2], desvio: [0.0; 2], tela_toda: false, texto: None, boneco: None, tipo: Tipo::Nada, pronto: 0, parado: None }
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
        let mut base = o.passe(mat, &Value::Null, &Value::Null, &[], q.id, &[("BLENDMODE", if sozinha { blend } else { 0 })])?;
        let t = if let Some(Le::Fixa(t)) = &base.le[0] { Some(t.clone()) } else { None };
        let s = numeros(&j["size"]);
        q.tam = if q.tela_toda { cena } else if s.len() > 1 { [s[0], s[1]] } else if let Some(w) = numeros(&m["width"]).first() { [*w, numeros(&m["height"]).first().copied().unwrap_or(*w)] } else { t.as_ref().map_or(cena, |t| t.quadros.first().map_or([t.il, t.ia], |q| [q.lx.abs().max(q.ax.abs()), q.ay.abs().max(q.ly.abs())])) };
        let al = j["alignment"].as_str().unwrap_or("center");
        q.desvio = [if al.contains("left") { 0.5 } else if al.contains("right") { -0.5 } else { 0.0 }, if al.contains("top") { -0.5 } else if al.contains("bottom") { 0.5 } else { 0.0 }];
        let fim_mistura = base.mistura;
        let (mut fim, mut par) = (None, None);
        let mut ef = vec![];
        if !sozinha {
            // Os pedaços de um boneco se cobrem: o vazio de um não pode apagar o outro.
            base.mistura = if q.boneco.is_some() { Mistura::Normal } else { Mistura::Tapa };
            // Desenhar maior do que aparece na tela só gasta.
            let e = q.escala.v3(0.0);
            let cabe = |n: f32, e: f32, lim: u32| (n * (e.abs() / por_ponto).clamp(0.05, 1.0)).max(n.min(256.0)).min(lim as f32 * 2.0).round().max(1.0) as u32;
            let fixa = q.escala.vive() || q.pai.is_some() || j["scale"].is_object();
            let (l, a) = if q.tela_toda { (tela[0], tela[1]) } else if fixa { (q.tam[0].min(4096.0) as u32, q.tam[1].min(4096.0) as u32) } else { (cabe(q.tam[0], e[0], tela[0]), cabe(q.tam[1], e[1], tela[1])) };
            for e in efeitos { match o.efeito(e, l, a, q.id) { Ok(e) => ef.push(e), Err(e) => o.avisos.push(format!("{}: {e}", q.nome)) } }
            let faz = |o: &Obra| Alvo::novo(o.d, l, a, DXGI_FORMAT_R8G8B8A8_UNORM).map_err(|e| e.message());
            par = Some([faz(o)?, faz(o)?]);
            let mut p = o.passe(&json!({"shader": "genericimage2", "blending": "translucent"}), &Value::Null, &json!([{"name": "previous", "index": 0}]), &[], q.id, &[("BLENDMODE", blend)])?;
            p.mistura = fim_mistura;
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
        let t = Texto { letra: Letra::nova(nome, if nome.starts_with("systemfont") { None } else { o.f.ler(nome) }, alt), forma: Forma { margem: m, lado: lado("horizontalalign"), largura: if sim(&j["limitwidth"], false) { n("maxwidth") } else { 0 }, linhas: if sim(&j["limitrows"], false) { n("maxrows") } else { 0 } }, alto: lado("verticalalign"), agora };
        let b = t.letra.desenhar(&t.agora, t.forma).ok_or("texto grande demais")?;
        let x = Rc::new(Textura::subir(o.d, o.c, &b).map_err(|e| e.message())?);
        o.texturas.insert("*texto".into(), Some(x));
        let mut p = j.clone();
        p["size"] = json!(format!("{} {}", b.l, b.a));
        let r = Self::camada_de(o, q, &p, &json!({}), &json!({"shader": "genericimage2", "blending": "translucent", "textures": ["*texto"]}), [0.0; 2], tela, por_ponto);
        q.desvio = t.puxar([b.l as f32, b.a as f32]);
        q.texto = Some(t);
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
            let r = o.material(&x.material).and_then(|m| {
                let mais: &[(&str, i64)] = match x.jeito { Jeito::Rastro { .. } => &[("THICKFORMAT", 1), ("TRAILRENDERER", 1)], _ if x.funde => &[("THICKFORMAT", 1), ("SPRITESHEETBLEND", 1)], _ => &[("THICKFORMAT", 1)] };
                let mut p = o.passe(&m[0], &Value::Null, &Value::Null, &[], q.id, mais)?;
                if matches!(x.jeito, Jeito::Corda | Jeito::Cauda { .. }) { let f = if let Some(Le::Fixa(t)) = &p.le[0] { t.formato } else { 0 }; p.e = o.fita(f)? }
                Ok(p)
            });
            passes.push(r.map_err(|e| o.avisos.push(format!("{}: {e}", q.nome))).ok());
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
        self.roteirizar(&mut cs);
        self.gasto[0] += q.elapsed().as_secs_f32();
        let r = self.camadas_todas(&mut cs);
        self.camadas = cs;
        self.gasto[1] += q.elapsed().as_secs_f32();
        r?;
        if let Some(b) = self.brilho.take() { let r = self.brilhar(&b); self.brilho = Some(b); r? }
        Ok(())
    }
    fn roteirizar(&mut self, cs: &mut [Camada]) {
        let Some(r) = &self.roteiros else { return };
        let i = inversa(&self.vista); let (x, y) = (self.cru[0] * 2.0 - 1.0, 1.0 - self.cru[1] * 2.0);
        let m = r.quadro(self.dt, self.tempo, [self.cru[0] * self.l as f32, self.cru[1] * self.a as f32], std::array::from_fn(|k| x * i[0][k] + y * i[1][k] + i[3][k]), &self.som);
        for (n, v) in m.valores { if let Some(q) = self.mandados.get(n) { *q.agora.borrow_mut() = v } }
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
    fn modelo(&self, cs: &[Camada], i: usize) -> (M4, bool) {
        let (mut m, mut v, mut q, mut n, mut raiz) = (UM, true, Some(i), 0, i);
        while let Some(k) = q {
            let c = &cs[k];
            let (o, e, g) = (c.origem.v3(self.tempo), c.escala.v3(self.tempo), c.giro.v3(self.tempo));
            let l = vezes(&vezes(&escalar(e[0], e[1], e[2]), &girar(g)), &mover(o[0], o[1], o[2]));
            m = vezes(&m, &l); v &= c.visivel; raiz = k;
            n += 1;
            q = c.pai.filter(|_| n < 32).and_then(|p| cs.iter().position(|x| x.id == p));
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
    fn camadas_todas(&mut self, cs: &mut [Camada]) -> Result<()> {
        // Quem é lida por outra vem antes, seja qual for a ordem dela.
        for i in 0..cs.len() { if cs[i].usada { self.uma(cs, i, true)? } }
        let ordem = std::mem::take(&mut self.ordem);
        let r = ordem.iter().try_for_each(|i| self.uma(cs, *i, false));
        self.ordem = ordem;
        r
    }
    fn uma(&mut self, cs: &mut [Camada], i: usize, so_rascunho: bool) -> Result<()> {
        let (modelo, visivel) = self.modelo(cs, i);
        if !visivel && !so_rascunho { return Ok(()) }
        let t = self.tempo;
        let q = &cs[i];
        self.parado = q.parado;
        let c = q.cor.v3(t); let b = q.brilho.n(t); let cor = [c[0] * b, c[1] * b, c[2] * b, q.alfa.n(t)];
        if cor[3] <= 0.0 && !so_rascunho { return Ok(()) }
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
            Tipo::Imagem { base, fim, efeitos, par, copia_tela } => {
                // A imagem pode ocupar só uma parte da textura.
                let uv = match &base.le[0] { Some(Le::Fixa(t)) if t.quadros.is_empty() => [t.il / t.l, t.ia / t.a], _ => [1.0, 1.0] };
                let mut pronto = q.pronto; let mut trocadas = vec![];
                if let (Some(par), Some(_)) = (par, fim) {
                    // Já feita antes, por ser usada por outra.
                    if so_rascunho || !q.usada {
                        let v = Volta { fundo: false, mvp: if *copia_tela { mvp } else { UM }, modelo, cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: (&par[0].rtv, par[0].l, par[0].a), var: Default::default(), mvp_de_verdade: mvp };
                        if *copia_tela { let cor1 = [1.0; 4]; self.passe(cs, base, &inteira([1.0; 2]), &Volta { cor: cor1, ..v })? } else if let Some((ps, ix)) = &malha { self.limpar(&par[0]); self.malha(cs, base, ps, ix, &Volta { mvp: escalar(2.0 / l.max(1.0), 2.0 / a.max(1.0), 1.0), ..v })? } else { self.passe(cs, base, &folha(uv), &v)? }
                        pronto = 0;
                        let ef = efeitos.iter().enumerate().filter(|(_, e)| e.manda.as_ref().map_or_else(|| sim(&e.visivel, true), |m| m.agora.borrow().first().is_none_or(|n| *n != 0.0)));
                        for (k, e) in ef { let mut folhas = e.folhas.clone(); for p in &e.passos { match p {
                            Comando::Copia { de, para } => { let s = de.map_or(&par[pronto], |d| &folhas[d]); let t = &folhas[*para]; if (s.l, s.a) == (t.l, t.a) { unsafe { self.c.CopyResource(&t.t, &s.t) } } }
                            // O que se acabou de fazer vira o ponto de partida do próximo quadro.
                            Comando::Troca(x, y) => folhas.swap(*x, *y),
                            Comando::Passe(p) => {
                                let (al, vira) = match p.alvo { Some(k) => (&folhas[k], false), None => (&par[1 - pronto], true) };
                                // Quem usa a matriz mexe nos cantos contando em pixels da imagem; os outros já vêm no tamanho da folha.
                                let mede = !q.tela_toda && p.e.p.vs.valores.iter().any(|v| v.nome == "g_ModelViewProjectionMatrix");
                                let (cantos, m, emvp) = if mede { (quadra([-l / 2.0, -a / 2.0, l / 2.0, a / 2.0], [1.0; 2]), escalar(2.0 / l.max(1.0), 2.0 / a.max(1.0), 1.0), mvp) } else { (folha([1.0; 2]), UM, if q.tela_toda { mvp } else { vezes(&escalar(l / 2.0, a / 2.0, 1.0), &mvp) }) };
                                self.passe(cs, p, &cantos, &Volta { fundo: false, mvp: m, modelo, cor, antes: Some(&par[pronto].srv), antes_tam: [par[pronto].l as f32, par[pronto].a as f32], folhas: &folhas, alvo: (&al.rtv, al.l, al.a), var: Default::default(), mvp_de_verdade: emvp })?;
                                if vira { pronto = 1 - pronto }
                            }
                        } } if e.passos.iter().any(|p| matches!(p, Comando::Troca(..))) { trocadas.push((k, folhas)) } }
                    }
                    if visivel && !so_rascunho { self.passe(cs, fim.as_ref().unwrap(), &inteira([1.0; 2]), &Volta { fundo: false, mvp, modelo, cor: if *copia_tela { cor } else { [1.0; 4] }, antes: Some(&par[pronto].srv), antes_tam: [par[pronto].l as f32, par[pronto].a as f32], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp })? }
                } else if visivel && !so_rascunho {
                    let v = Volta { fundo: false, mvp, modelo, cor, antes: None, antes_tam: [1.0; 2], folhas: &[], alvo: no_fim, var: Default::default(), mvp_de_verdade: mvp };
                    if let Some((ps, ix)) = &malha { self.malha(cs, base, ps, ix, &v)? } else { self.passe(cs, base, &inteira(uv), &v)? }
                }
                cs[i].pronto = pronto;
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
        // Os que nasceram dela ficam por baixo.
        for f in &s.filhos { self.sistema(cs, f, passes, v)? }
        let Some(p) = p else { return Ok(()) };
        let t = if let Some(Le::Fixa(t)) = &p.le[0] { Some(t) } else { None };
        let mut var = [[0.0; 4]; 2];
        if let Some((t, q)) = t.and_then(|t| Some((t, t.quadros.first()?))) { var[1] = [q.lx / t.l, q.ay / t.a, t.quadros.len() as f32, q.ay / q.lx.max(1.0)] }
        if let Jeito::Rastro { tamanho, maximo } = s.jeito { var[0] = [tamanho, maximo, 0.0, 0.0] }
        let mvp = if s.fundo { vezes(&v.modelo, &self.vista_funda) } else { v.mvp };
        let mut ps: Vec<Vertice> = vec![]; let mut ix: Vec<u32> = vec![];
        if matches!(s.jeito, Jeito::Folha | Jeito::Rastro { .. }) {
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
            if self.pontos.as_ref().is_none_or(|b| b.1 < ps.len()) { let n = (ps.len() * 3 / 2).max(1024); self.pontos = Some((buffer(&self.d, n * PASSO * 4, D3D11_BIND_VERTEX_BUFFER, None)?, n)) }
            if self.indices.as_ref().is_none_or(|b| b.1 < ix.len()) { let n = (ix.len() * 3 / 2).max(1536); self.indices = Some((buffer(&self.d, n * 4, D3D11_BIND_INDEX_BUFFER, None)?, n)) }
            let (pb, ib) = (self.pontos.as_ref().unwrap().0.clone(), self.indices.as_ref().unwrap().0.clone());
            self.encher(&pb, std::slice::from_raw_parts(ps.as_ptr() as _, ps.len() * PASSO * 4))?;
            self.encher(&ib, std::slice::from_raw_parts(ix.as_ptr() as _, ix.len() * 4))?;
            self.preparar(cs, p, v)?;
            self.c.IASetVertexBuffers(0, 1, Some(&Some(pb)), Some(&(PASSO as u32 * 4)), Some(&0));
            self.c.IASetIndexBuffer(&ib, DXGI_FORMAT_R32_UINT, 0);
            self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.c.DrawIndexed(ix.len() as u32, 0, 0);
            self.c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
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
            self.encher(&self.quadra.clone(), floats(v.as_flattened()))?;
            self.preparar(cs, p, g)?;
            self.c.IASetVertexBuffers(0, 1, Some(&Some(self.quadra.clone())), Some(&(PASSO as u32 * 4)), Some(&0));
            self.c.Draw(4, 0);
        }
        Ok(())
    }
    unsafe fn preparar(&mut self, cs: &[Camada], p: &Passe, g: &Volta) -> Result<()> {
        let c = &self.c;
        if p.le.iter().flatten().any(|l| matches!(l, Le::Tela)) { c.CopyResource(&self.copia.t, &self.tela.t) }
        let mut vistas: [Option<ID3D11ShaderResourceView>; 10] = Default::default(); let mut amostras: [Option<ID3D11SamplerState>; 10] = Default::default();
        let mut medidas = [[1.0f32; 4]; 10]; let mut quadro = [[1.0, 0.0, 0.0, 1.0], [0.0; 4]];
        for i in 0..10 {
            let do_alvo = |a: &Alvo| (a.srv.clone(), [a.l as f32, a.a as f32, a.l as f32, a.a as f32], 0);
            let da_textura = |t: &Textura, k: usize| (t.vistas[k.min(t.vistas.len() - 1)].clone(), [t.l, t.a, t.il, t.ia], t.repete as usize + if t.lisa { 0 } else { 2 });
            let (v, m, s) = match &p.le[i] {
                Some(Le::Fixa(t)) => { let mut k = 0; if i == 0 { if let Some(q) = self.parado.and_then(|n| t.quadros.get(n % t.quadros.len().max(1))).or_else(|| t.da_vez(self.tempo)) { k = q.imagem; let [l, a] = t.medidas[k.min(t.medidas.len() - 1)]; quadro = [[q.lx / l, q.ly / a, q.ax / l, q.ay / a], [q.x / l, q.y / a, 0.0, 0.0]] } } da_textura(t, k) }
                Some(Le::Capa(k, senao)) => match self.capas[*k].as_ref().or(senao.as_ref()) { Some(t) => da_textura(t, 0), None => da_textura(&self.preta, 0) },
                Some(Le::Antes) => match g.antes { Some(s) => (s.clone(), [g.antes_tam[0], g.antes_tam[1], g.antes_tam[0], g.antes_tam[1]], 0), None => da_textura(&self.preta, 0) },
                Some(Le::Folha(k)) => g.folhas.get(*k).map_or_else(|| da_textura(&self.preta, 0), do_alvo), Some(Le::Tela) => do_alvo(&self.copia),
                Some(Le::Camada(id)) => cs.iter().find(|c| c.id == *id).and_then(|c| match &c.tipo { Tipo::Imagem { par: Some(p), .. } => Some(do_alvo(&p[c.pronto])), Tipo::Imagem { base, .. } => if let Some(Le::Fixa(t)) = &base.le[0] { Some(da_textura(t, 0)) } else { None }, _ => None }).unwrap_or_else(|| da_textura(&self.preta, 0)),
                Some(Le::Preta) | None => da_textura(&self.preta, 0),
            };
            vistas[i] = Some(v); medidas[i] = m; amostras[i] = Some(self.amostra[s].clone());
        }
        // Solta o que ia ser lido antes de escrever nele.
        c.PSSetShaderResources(0, Some(&[const { None }; 10]));
        c.OMSetRenderTargets(Some(&[Some(g.alvo.0.clone())]), None);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: g.alvo.1 as f32, Height: g.alvo.2 as f32, MaxDepth: 1.0, ..Default::default() }]));
        c.OMSetBlendState(&self.mistura[p.mistura as usize], None, u32::MAX);
        c.PSSetShaderResources(0, Some(&vistas)); c.PSSetSamplers(0, Some(&amostras)); c.VSSetShaderResources(0, Some(&vistas)); c.VSSetSamplers(0, Some(&amostras));
        for (e, b, vs) in [(&p.e.p.vs, &p.e.bv, true), (&p.e.p.ps, &p.e.bp, false)] {
            let Some(b) = b else { continue };
            let mut d = vec![0f32; e.tamanho.next_multiple_of(16) / 4];
            for v in &e.valores { let x = self.valor(&v.nome, p, g, &medidas, &quadro); por_no_lugar(&mut d, v, &x) }
            c.UpdateSubresource(b, 0, None, d.as_ptr() as _, 0, 0);
            if vs { c.VSSetConstantBuffers(0, Some(&[Some(b.clone())])) } else { c.PSSetConstantBuffers(0, Some(&[Some(b.clone())])) }
        }
        c.VSSetShader(&p.e.vs, None); c.PSSetShader(&p.e.ps, None); c.IASetInputLayout(p.e.forma.as_ref());
        Ok(())
    }
    fn valor(&self, nome: &str, p: &Passe, g: &Volta, medidas: &[[f32; 4]; 10], quadro: &[[f32; 4]; 2]) -> Vec<f32> {
        let m = |m: &M4| m.as_flattened().to_vec();
        let m3 = |m: &M4| (0..3).flat_map(|i| m[i][..3].to_vec()).collect::<Vec<f32>>();
        if let Some(r) = nome.strip_prefix("g_Texture") {
            if let Some(i) = r.chars().next().and_then(|c| c.to_digit(10)).map(|i| i as usize) {
                match &r[1..] { "Resolution" => return medidas[i].to_vec(), "Texel" => return vec![1.0 / medidas[i][0], 1.0 / medidas[i][1], medidas[i][0], medidas[i][1]], "Rotation" => return quadro[0].to_vec(), "Translation" => return quadro[1][..2].to_vec(), "MipMapInfo" => return vec![0.0], _ => {} }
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
        let r = shader::compilar(&f, &k.1).and_then(|p| Etapas::subir(self.d, p).map(Rc::new).map_err(|e| e.message()));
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
    fn puxar(&self, t: [f32; 2]) -> [f32; 2] { let k = |i: usize| 0.5 - self.forma.margem[i] as f32 / t[i].max(1.0); [-(self.forma.lado as f32) * k(0), self.alto as f32 * k(1)] }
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
