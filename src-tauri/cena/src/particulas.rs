//! As partículas: chuva, poeira, folhas, brasas. Cada sistema diz onde nascem, como nascem, o que as move e como aparecem.
use serde_json::Value;
use crate::valor::*;

type V3 = [f32; 3];
fn mais(a: V3, b: V3) -> V3 { std::array::from_fn(|i| a[i] + b[i]) }
fn por(a: V3, n: f32) -> V3 { a.map(|x| x * n) }
fn tam(a: V3) -> f32 { a.iter().map(|x| x * x).sum::<f32>().sqrt() }
fn ponto(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cruz(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

/// Sorteio rápido, sem nada de segredo.
pub struct Sorte(u32);
impl Sorte {
    fn u(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16_777_216.0 }
    fn entre(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.u() }
    fn curvo(&mut self, a: f32, b: f32, e: f32) -> f32 { a + (b - a) * self.u().powf(e) }
    fn entre3(&mut self, a: V3, b: V3) -> V3 { std::array::from_fn(|i| self.entre(a[i], b[i])) }
}
/// Ruído suave, de -1 a 1.
fn ruido(p: V3) -> f32 {
    let h = |x: i32, y: i32, z: i32| { let mut n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(1_274_126_177)) as u32; n = (n ^ n >> 13).wrapping_mul(1_274_126_177); (n >> 8) as f32 / 8_388_608.0 - 1.0 };
    let i = p.map(f32::floor); let f: V3 = std::array::from_fn(|k| { let t = p[k] - i[k]; t * t * (3.0 - 2.0 * t) }); let i = i.map(|x| x as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c = |y, z| l(h(i[0], i[1] + y, i[2] + z), h(i[0] + 1, i[1] + y, i[2] + z), f[0]);
    l(l(c(0, 0), c(1, 0), f[1]), l(c(0, 1), c(1, 1), f[1]), f[2])
}
/// Um vento que gira sem juntar nem espalhar.
fn redemoinho(p: V3) -> V3 {
    const E: f32 = 0.1;
    let n = |q: V3, k: f32| ruido(mais(q, [k * 31.4, k * 17.7, k * 9.1]));
    let d = |k: f32, e: usize| { let (mut a, mut b) = (p, p); a[e] += E; b[e] -= E; (n(a, k) - n(b, k)) / (2.0 * E) };
    [d(3.0, 1) - d(2.0, 2), d(1.0, 2) - d(3.0, 0), d(2.0, 0) - d(1.0, 1)]
}

#[derive(Clone, Copy, PartialEq)]
pub enum Jeito { Folha, Rastro { tamanho: f32, maximo: f32 }, Corda, Cauda { tamanho: f32, partes: usize } }
/// Uma curva macia que passa por todos os pontos: poucos deles, ligados por retas, viram um raio em vez de fumaça.
fn macia(l: Vec<(V3, f32, [f32; 4], f32)>, partes: usize) -> Vec<(V3, f32, [f32; 4], f32)> {
    if l.len() < 3 || partes < 2 { return l }
    let mut r = Vec::with_capacity(l.len() * partes);
    for i in 0..l.len() - 1 {
        let (a, b, c, d) = (&l[i.saturating_sub(1)], &l[i], &l[i + 1], &l[(i + 2).min(l.len() - 1)]);
        for k in 0..partes {
            let t = k as f32 / partes as f32;
            let p = std::array::from_fn(|e| { let (a, b, c, d) = (a.0[e], b.0[e], c.0[e], d.0[e]); b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a))) });
            let m = |x: f32, y: f32| x + (y - x) * t;
            r.push((p, m(b.1, c.1), std::array::from_fn(|e| m(b.2[e], c.2[e])), m(b.3, c.3)));
        }
    }
    r.extend(l.last().copied());
    r
}
struct Emissor { caixa: bool, origem: V3, direcoes: V3, min: V3, max: V3, sinal: V3, rate: f32, de_uma: u32, vel: (f32, f32), ponto: usize, dura: f32, conta: f32 }
enum Nasce { Vida(f32, f32, f32), Tamanho(f32, f32, f32), Cor(V3, V3), Alfa(f32, f32, f32), Vel(V3, V3), Giro(V3, V3), GiroVel(V3, V3), Turbulenta { vel: (f32, f32), fase: (f32, f32), escala: f32, tempo: f32, desvio: f32, frente: V3, direita: V3 }, Roda { quantas: f32, vel: (V3, V3) } }
enum Move { Anda { gravidade: V3, freio: f32 }, Gira { forca: V3, freio: f32 }, Some(f32, f32), Tamanho(f32, f32, f32, f32), Alfa(f32, f32, f32, f32), Cor(f32, f32, V3, V3), Pulsa { o_que: u8, freq: (f32, f32), escala: (f32, f32), fase: (f32, f32), mascara: V3 }, Turbulencia { escala: f32, tempo: f32, vel: (f32, f32), fase: (f32, f32), mascara: V3 }, Atrai { ponto: usize, origem: V3, forca: f32, ate: f32 }, Vortice { eixo: V3, desvio: V3, dentro: f32, fora: f32, vd: f32, vf: f32, ponto: usize } }
#[derive(Clone, Default)]
pub struct Uma { pub p: V3, pub v: V3, pub g: V3, gv: V3, cor0: V3, pub cor: V3, a0: f32, pub a: f32, t0: f32, pub t: f32, pub idade: f32, pub vida: f32, /** Quatro sortes só dela. */ s: [f32; 4], pub quadro: f32, passado: Vec<V3>, desde: f32, /** De qual da mãe ela nasceu. */ num: u32 }

#[derive(Clone, Debug)]
pub struct Ajuste { pub alfa: f32, pub ritmo: f32, pub quantas: f32, pub vel: f32, pub tamanho: f32, pub vida: f32, /** Troca a que foi sorteada. */ pub cor: Option<V3>, /** Pontos-guia que a cena muda de lugar. */ pub guias: [Option<V3>; 8] }
impl Default for Ajuste { fn default() -> Self { Self { alfa: 1.0, ritmo: 1.0, quantas: 1.0, vel: 1.0, tamanho: 1.0, vida: 1.0, cor: None, guias: [None; 8] } } }
impl Ajuste {
    pub fn ler(v: &Value, o: &Value) -> Self {
        let n = |c: &str| v.get(c).map(|x| numeros(&resolver(x, o))).filter(|x| !x.is_empty());
        let u = |c: &str| n(c).map_or(1.0, |x| x[0]);
        let tres = |c: &str, k: f32| n(c).filter(|c| c.len() == 3).map(|c| [c[0] * k, c[1] * k, c[2] * k]);
        Self { alfa: u("alpha"), ritmo: u("rate"), quantas: u("count"), vel: u("speed"), tamanho: u("size"), vida: u("lifetime"), cor: tres("color", 1.0 / 255.0).or_else(|| tres("colorn", 1.0)), guias: std::array::from_fn(|i| tres(&format!("controlpoint{i}"), 1.0)) }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Laco { Livre, Segue, Nasce, Morre }
pub struct Sistema { pub material: String, pub jeito: Jeito, /** O segundo desenho, só de folha ou de risco. */ pub tambem: Option<Jeito>, pub ajuste: Ajuste, pub vivas: Vec<Uma>, pub filhos: Vec<Sistema>, laco: Laco, de: V3, emissores: Vec<Emissor>, nasce: Vec<Nasce>, mexe: Vec<Move>, pontos: [V3; 8], no_mouse: [bool; 8], maximo: usize, comeco: f32, parada: bool, relogio: f32, sorte: Sorte, conta: u32, /** 0 pela vida, 1 sorteado, 2 nenhum. */ animacao: u8, repete: f32, /** Voa em três dimensões: o que vem para perto cresce. */ pub fundo: bool, /** Um quadro some no outro, em vez de trocar de uma vez. */ pub funde: bool, /** Por onde o vento anda sorteando a direção de quem nasce. */ vento: V3 }

impl Sistema {
    pub fn ler(j: &Value, ajuste: Ajuste, abrir: &dyn Fn(&str) -> Option<Value>, fundo: u8) -> Self {
        let n = |v: &Value, c: &str, p: f32| v.get(c).map(numeros).and_then(|x| x.first().copied()).unwrap_or(p);
        let v3 = |v: &Value, c: &str, p: V3| v.get(c).map(numeros).filter(|x| !x.is_empty()).map_or(p, |x| std::array::from_fn(|i| *x.get(i).unwrap_or(if x.len() == 1 { &x[0] } else { &0.0 })));
        let vazia = vec![]; let lista = |c: &str| j[c].as_array().unwrap_or(&vazia).iter();
        let emissores = lista("emitter").map(|e| Emissor { caixa: e["name"] == "boxrandom", origem: v3(e, "origin", [0.0; 3]), direcoes: v3(e, "directions", [1.0, 1.0, 0.0]), min: v3(e, "distancemin", [0.0; 3]), max: v3(e, "distancemax", [256.0; 3]), sinal: v3(e, "sign", [0.0; 3]), rate: n(e, "rate", 5.0), de_uma: n(e, "instantaneous", 0.0) as u32, vel: (n(e, "speedmin", 0.0), n(e, "speedmax", 0.0)), ponto: n(e, "controlpoint", 0.0) as usize % 8, dura: n(e, "duration", 0.0), conta: 0.0 }).collect();
        let nasce = lista("initializer").filter_map(|i| Some(match i["name"].as_str()? {
            "lifetimerandom" => Nasce::Vida(n(i, "min", 0.0), n(i, "max", 1.0), n(i, "exponent", 1.0)), "sizerandom" => Nasce::Tamanho(n(i, "min", 0.0), n(i, "max", 20.0), n(i, "exponent", 1.0)), "alpharandom" => Nasce::Alfa(n(i, "min", 0.05), n(i, "max", 1.0), n(i, "exponent", 1.0)),
            "colorrandom" => Nasce::Cor(por(v3(i, "min", [0.0; 3]), 1.0 / 255.0), por(v3(i, "max", [255.0; 3]), 1.0 / 255.0)), "velocityrandom" => Nasce::Vel(v3(i, "min", [-32.0, -32.0, 0.0]), v3(i, "max", [32.0, 32.0, 0.0])),
            // Um número só é o giro no plano da tela.
            "rotationrandom" => Nasce::Giro(eixo(i, "min", [0.0; 3]), eixo(i, "max", [0.0, 0.0, 6.2831855])), "angularvelocityrandom" => Nasce::GiroVel(eixo(i, "min", [0.0, 0.0, -5.0]), eixo(i, "max", [0.0, 0.0, 5.0])),
            "turbulentvelocityrandom" => Nasce::Turbulenta { vel: (n(i, "speedmin", 100.0), n(i, "speedmax", 250.0)), fase: (n(i, "phasemin", 0.0), n(i, "phasemax", 0.1)), escala: n(i, "scale", 1.0), tempo: n(i, "timescale", 1.0), desvio: n(i, "offset", 0.0), frente: v3(i, "forward", [0.0, 1.0, 0.0]), direita: v3(i, "right", [0.0, 0.0, 1.0]) },
            "mapsequencearoundcontrolpoint" => Nasce::Roda { quantas: n(i, "count", 1.0).max(1.0), vel: (v3(i, "speedmin", [0.0; 3]), v3(i, "speedmax", [0.0, 100.0, 0.0])) }, _ => return None,
        })).collect();
        let pulsa = |o: &Value, o_que: u8, e: (f32, f32), f: f32| Move::Pulsa { o_que, freq: { let a = n(o, "frequencymin", 0.0); let b = n(o, "frequencymax", f); (a, if b == 0.0 { a } else { b }) }, escala: (n(o, "scalemin", e.0), n(o, "scalemax", e.1)), fase: (n(o, "phasemin", 0.0), n(o, "phasemax", 6.2831855)), mascara: v3(o, "mask", [1.0, 1.0, 0.0]) };
        let mexe = lista("operator").filter_map(|o| Some(match o["name"].as_str()? {
            "movement" => Move::Anda { gravidade: v3(o, "gravity", [0.0; 3]), freio: n(o, "drag", 0.0) }, "angularmovement" => Move::Gira { forca: v3(o, "force", [0.0; 3]), freio: n(o, "drag", 0.0) },
            "alphafade" => Move::Some(n(o, "fadeintime", 0.5), n(o, "fadeouttime", 0.5)), "sizechange" => Move::Tamanho(n(o, "starttime", 0.0), n(o, "endtime", 1.0), n(o, "startvalue", 1.0), n(o, "endvalue", 0.0)), "alphachange" => Move::Alfa(n(o, "starttime", 0.0), n(o, "endtime", 1.0), n(o, "startvalue", 1.0), n(o, "endvalue", 0.0)),
            /* Quem escolheu a cor fica com ela o tempo todo. */ "colorchange" if ajuste.cor.is_some() => return None, "colorchange" => Move::Cor(n(o, "starttime", 0.0), n(o, "endtime", 1.0), v3(o, "startvalue", [1.0; 3]), v3(o, "endvalue", [0.0; 3])),
            "oscillatealpha" => pulsa(o, 0, (0.0, 1.0), 10.0), "oscillatesize" => pulsa(o, 1, (0.8, 1.2), 10.0), "oscillateposition" => pulsa(o, 2, (0.0, 10.0), 5.0),
            "turbulence" => Move::Turbulencia { escala: n(o, "scale", 0.01), tempo: n(o, "timescale", 20.0), vel: (n(o, "speedmin", 500.0), n(o, "speedmax", 1000.0)), fase: (n(o, "phasemin", 0.0), n(o, "phasemax", 0.0)), mascara: v3(o, "mask", [1.0, 1.0, 0.0]) },
            "controlpointattract" => Move::Atrai { ponto: n(o, "controlpoint", 0.0) as usize % 8, origem: v3(o, "origin", [0.0; 3]), forca: n(o, "scale", 512.0), ate: n(o, "threshold", 512.0) },
            "vortex" => Move::Vortice { eixo: v3(o, "axis", [0.0, 0.0, 1.0]), desvio: v3(o, "offset", [0.0; 3]), dentro: n(o, "distanceinner", 500.0), fora: n(o, "distanceouter", 650.0), vd: n(o, "speedinner", 2500.0), vf: n(o, "speedouter", 0.0), ponto: n(o, "controlpoint", 0.0) as usize % 8 }, _ => return None,
        })).collect();
        let marcas = n(j, "flags", 0.0) as u32;
        let qual = |r: &Value| match r["name"].as_str() { Some("spritetrail") => Jeito::Rastro { tamanho: n(r, "length", 0.05), maximo: n(r, "maxlength", 10.0) }, Some("rope") => Jeito::Corda, Some("ropetrail") => Jeito::Cauda { tamanho: n(r, "length", 0.05).max(0.01), partes: (n(r, "segments", 4.0) as usize).clamp(2, 64) }, _ => Jeito::Folha };
        let jeito = qual(&j["renderer"][0]);
        let tambem = j["renderer"].get(1).map(qual).filter(|t| matches!(t, Jeito::Folha | Jeito::Rastro { .. }) && matches!(jeito, Jeito::Folha | Jeito::Rastro { .. }));
        let (mut pontos, mut no_mouse) = ([[0.0; 3]; 8], [false; 8]);
        for (i, c) in lista("controlpoint").enumerate().take(8) { let k = n(c, "id", i as f32) as usize % 8; pontos[k] = v3(c, "offset", [0.0; 3]); no_mouse[k] = n(c, "flags", 0.0) as u32 & 1 != 0 }
        // Os da cena valem para ela, e não para as que nascem dela.
        if fundo == 0 { for (p, g) in pontos.iter_mut().zip(&ajuste.guias) { if let Some(g) = g { *p = *g } } }
        let filhos = if fundo > 4 { vec![] } else { lista("children").filter_map(|c| { let q = abrir(c["name"].as_str()?)?; let mut s = Self::ler(&q, ajuste.clone(), abrir, fundo + 1); s.de = v3(c, "origin", [0.0; 3]); s.laco = match c["type"].as_str() { Some("eventfollow") => Laco::Segue, Some("eventspawn") => Laco::Nasce, Some("eventdeath") => Laco::Morre, _ => Laco::Livre }; Some(s) }).collect() };
        Self { material: j["material"].as_str().unwrap_or_default().into(), jeito, tambem, maximo: ((n(j, "maxcount", 100.0) * ajuste.quantas) as usize).clamp(1, 20_000), ajuste, vivas: vec![], filhos, laco: Laco::Livre, de: [0.0; 3], emissores, nasce, mexe, pontos, no_mouse, comeco: n(j, "starttime", 0.0), parada: false, relogio: -1.0, sorte: Sorte(0x9E37_79B9 ^ (fundo as u32 + 1) * 7919), conta: 0, animacao: match j["animationmode"].as_str() { Some("randomframe") => 1, _ => 0 }, repete: n(j, "sequencemultiplier", 1.0).max(0.0), fundo: marcas & 4 != 0, funde: marcas & 2 == 0 && j["animationmode"].as_str() != Some("randomframe"), vento: { let mut s = Sorte(0x51ED_270B ^ (j["material"].as_str().unwrap_or_default().len() as u32 + 1) * 7907); s.entre3([0.0; 3], [10.0; 3]) } }
    }
    fn parir(&mut self, e: usize, em: V3, num: u32) {
        let q = &self.emissores[e]; let s = &mut self.sorte;
        let mut u = Uma { cor0: [1.0; 3], a0: 1.0, t0: 20.0, vida: 1.0, num, ..Default::default() };
        let mut dir = [0.0; 3];
        if q.caixa { for i in 0..3 { let v = s.entre(q.min[i], q.max[i]) * if s.u() < 0.5 { -1.0 } else { 1.0 }; u.p[i] = v * q.direcoes[i]; } dir = por(u.p, 1.0 / tam(u.p).max(1e-4)); }
        else { // Só sorteia nas direções que existem: achatar uma esfera amontoaria todo mundo no meio.
            let usa = q.direcoes.map(|x| (x.abs() > 1e-6) as u8 as f32); let quantas = usa.iter().sum::<f32>();
            if quantas == 0.0 { dir = [1.0, 0.0, 0.0] } else { while tam(dir) < 0.05 || tam(dir) > 1.0 { dir = s.entre3([-1.0; 3], [1.0; 3]); for i in 0..3 { dir[i] *= usa[i] } } dir = por(dir, 1.0 / tam(dir)) }
            let g = quantas.max(1.0); let d = s.entre(q.min[0].abs().powf(g), q.max[0].abs().powf(g)).max(0.0).powf(1.0 / g); for i in 0..3 { dir[i] *= q.direcoes[i]; if q.sinal[i] != 0.0 { dir[i] = dir[i].abs() * q.sinal[i].signum() } } u.p = por(dir, d); }
        // O raio da roda se conta do ponto, onde quer que ele esteja, e não do meio da cena.
        let raio = tam(u.p).max(1.0);
        u.p = mais(mais(u.p, q.origem), mais(em, self.pontos[q.ponto]));
        u.v = por(dir, s.entre(q.vel.0, q.vel.1));
        for i in &self.nasce { match i {
            Nasce::Vida(a, b, e) => u.vida = s.curvo(*a, *b, *e), Nasce::Tamanho(a, b, e) => u.t0 = s.curvo(*a, *b, *e), Nasce::Alfa(a, b, e) => u.a0 = s.curvo(*a, *b, *e),
            Nasce::Cor(a, b) => { let t = s.u(); u.cor0 = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) } Nasce::Vel(a, b) => u.v = mais(u.v, s.entre3(*a, *b)), Nasce::Giro(a, b) => u.g = s.entre3(*a, *b), Nasce::GiroVel(a, b) => u.gv = s.entre3(*a, *b),
            Nasce::Turbulenta { vel, fase, escala, tempo, desvio, frente, direita } => {
                let d = por(*direita, 1.0 / tam(*direita).max(1e-4));
                let f = mais(*frente, por(d, -ponto(*frente, d))); let f = por(f, 1.0 / tam(f).max(1e-4));
                // O vento passeia por um campo de redemoinhos: quem nasce junto vai quase para o mesmo lado.
                let passos = (1.0 / (q.rate * self.ajuste.quantas).max(0.1) * 100.0).clamp(1.0, 1000.0); let voltas = passos.min(8.0);
                let em = por(d, s.entre(fase.0, fase.1)); let mut r = f;
                for _ in 0..voltas as u32 {
                    r = redemoinho(mais(self.vento, em)); r = mais(r, por(d, -ponto(r, d)));
                    r = if tam(r) > 1e-4 { por(r, 1.0 / tam(r)) } else { f };
                    self.vento = mais(self.vento, por(r, 0.005 * tempo * passos / voltas));
                }
                let g = ponto(d, cruz(f, r)).atan2(ponto(r, f)) * (escala * 0.5).max(0.0) + desvio;
                u.v = mais(u.v, por(mais(por(f, g.cos()), por(cruz(d, f), g.sin())), s.entre(vel.0, vel.1)));
            }
            Nasce::Roda { quantas, vel } => { let g = self.conta as f32 / quantas * 6.2831855; u.p = mais(self.pontos[0], [g.cos() * raio, g.sin() * raio, 0.0]); let v = s.entre3(vel.0, vel.1); u.v = mais(u.v, [g.cos() * v[1] - g.sin() * v[0], g.sin() * v[1] + g.cos() * v[0], 0.0]) }
        } }
        if let Some(c) = self.ajuste.cor { u.cor0 = c }
        
        u.vida = (u.vida * self.ajuste.vida).max(0.01); u.t0 *= self.ajuste.tamanho; u.a0 *= self.ajuste.alfa; u.v = por(u.v, self.ajuste.vel); u.gv = por(u.gv, self.ajuste.vel);
        u.s = std::array::from_fn(|_| s.u()); u.quadro = s.u();
        (u.cor, u.a, u.t) = (u.cor0, u.a0, u.t0);
        self.conta += 1;
        self.vivas.push(u);
    }
    /// `mouse`: onde ele está, no espaço deste sistema.
    pub fn andar(&mut self, dt: f32, mouse: V3) {
        if self.parada { return }
        if self.relogio < 0.0 {
            // Já começa com a cena cheia.
            self.relogio = 0.0;
            for _ in 0..(self.comeco.clamp(0.0, 40.0) * 15.0) as u32 { self.passo(1.0 / 15.0, mouse, &[], &[], &[]) }
        }
        // O ritmo mexe no tempo inteiro dela, e não só em quantas nascem: fumaça a 0,3 sobe devagar e vive mais.
        let dt = dt.min(0.1) * self.ajuste.ritmo.clamp(0.0, 20.0); let vezes = (dt / 0.1).ceil().max(1.0);
        for _ in 0..vezes as u32 { self.passo(dt / vezes, mouse, &[], &[], &[]) }
    }
    /// Um roteiro mandou parar ou voltar. Parada, some na hora.
    pub fn tocar(&mut self, sim: bool) { self.parada = !sim; if !sim { self.esvaziar() } }
    fn esvaziar(&mut self) { self.vivas.clear(); for f in &mut self.filhos { f.esvaziar() } }
    fn passo(&mut self, dt: f32, mouse: V3, seguir: &[(V3, u32)], nasceram: &[V3], morreram: &[V3]) {
        for i in 0..8 { if self.no_mouse[i] { self.pontos[i] = mouse } }
        let antes = self.vivas.len();
        let livre = matches!(self.laco, Laco::Livre);
        let de = self.de;
        for e in 0..self.emissores.len() {
            if livre {
                let q = &mut self.emissores[e];
                if q.dura > 0.0 && self.relogio > q.dura { continue }
                // A leva única se repete sempre que a anterior acaba.
                let mut n = if self.vivas.is_empty() { q.de_uma } else { 0 };
                q.conta += q.rate * self.ajuste.quantas * dt;
                n += q.conta as u32; q.conta = q.conta.fract();
                for _ in 0..n { if self.vivas.len() >= self.maximo { break } self.parir(e, de, 0) }
            } else if self.laco == Laco::Segue {
                for (p, k) in seguir {
                    let q = &self.emissores[e];
                    let mut n = q.rate * dt;
                    // Quem segue uma só, com uma leva única, nasce junto dela.
                    if q.de_uma > 0 && !self.vivas.iter().any(|u| u.num == *k) { n += q.de_uma as f32 }
                    let n = n as u32 + (self.sorte.u() < n.fract()) as u32;
                    for _ in 0..n { if self.vivas.len() >= self.maximo { break } self.parir(e, mais(de, *p), *k) }
                }
            } else {
                for p in if self.laco == Laco::Nasce { nasceram } else { morreram } { for _ in 0..self.emissores[e].de_uma.max(1) { if self.vivas.len() >= self.maximo { break } self.parir(e, mais(de, *p), 0) } }
            }
        }
        self.relogio += dt;
        let novas: Vec<V3> = self.vivas[antes..].iter().map(|u| u.p).collect();
        let (dv, tempo, partes) = (dt * self.ajuste.vel, self.relogio, if let Jeito::Cauda { tamanho, partes } = self.jeito { Some((tamanho / partes as f32, partes)) } else { None });
        let mut mortas = vec![];
        let (mexe, pontos) = (&self.mexe, &self.pontos);
        self.vivas.retain_mut(|u| {
            u.idade += dt;
            if u.idade >= u.vida { mortas.push(u.p); return false }
            let t = u.idade / u.vida;
            (u.a, u.t, u.cor) = (u.a0, u.t0, u.cor0);
            let sorte = |f: &(f32, f32), k: usize| f.0 + (f.1 - f.0) * u.s[k];
            let entre = |a: f32, b: f32| ((t - a) / (b - a).max(1e-5)).clamp(0.0, 1.0);
            for m in mexe { match m {
                Move::Anda { gravidade, freio } => { u.v = mais(u.v, por(*gravidade, dv)); u.p = mais(u.p, por(u.v, dt)); u.v = por(u.v, (1.0 - freio * dt).max(0.0)) }
                Move::Gira { forca, freio } => { u.gv = por(mais(u.gv, por(*forca, dt)), (1.0 - freio * dt).max(0.0)); u.g = mais(u.g, por(u.gv, dt)) }
                Move::Some(e, s) => u.a *= if t < *e { t / e } else if t > *s { (1.0 - t) / (1.0 - s).max(1e-5) } else { 1.0 },
                Move::Tamanho(a, b, x, y) => u.t *= x + (y - x) * entre(*a, *b), Move::Alfa(a, b, x, y) => u.a *= x + (y - x) * entre(*a, *b),
                Move::Cor(a, b, x, y) => { let k = entre(*a, *b); for i in 0..3 { u.cor[i] *= x[i] + (y[i] - x[i]) * k } }
                Move::Pulsa { o_que, freq, escala, fase, mascara } => {
                    let (w, f) = (sorte(freq, 0), sorte(fase, 1));
                    let k = escala.0 + (escala.1 - escala.0) * ((w * u.idade + f).cos() + 1.0) / 2.0;
                    match o_que { 0 => u.a *= k, 1 => u.t *= k, _ => for i in 0..3 {
                            if mascara[i].abs() < 0.01 { continue }
                            // Cada lado balança no seu tempo; juntos, iriam e voltariam numa linha só.
                            let q = |f: &(f32, f32), k: usize| f.0 + (f.1 - f.0) * (u.s[k] * (1.0 + i as f32 * 97.0) + i as f32 * 0.37).fract();
                            let w = q(freq, 0);
                            u.p[i] -= (w * u.idade + q(fase, 1)).sin() * w * q(escala, 2) * dt
                        } }
                }
                Move::Turbulencia { escala, tempo: tt, vel, fase, mascara } => { let f = sorte(fase, 3) + tempo * tt; let [x, y, z] = u.p.map(|c| (c + f) * escala); let r = [ruido([x, y, z]), ruido([z, x, y]), ruido([y, z, x])]; for i in 0..3 { u.v[i] += r[i] * sorte(vel, 3) * mascara[i] * dv } }
                // O ajuste de velocidade da cena vale para toda força, e não só para o impulso de nascer.
                Move::Atrai { ponto, origem, forca, ate } => { let d = mais(mais(pontos[*ponto], *origem), por(u.p, -1.0)); let l = tam(d); if l < *ate && l > 1e-3 { u.v = mais(u.v, por(d, (forca * dv * (1.0 - l / ate)).min(l) / l)) } }
                Move::Vortice { eixo, desvio, dentro, fora, vd, vf, ponto } => { let d = mais(u.p, por(mais(pontos[*ponto], *desvio), -1.0)); let l = tam(d); let k = ((l - dentro) / (fora - dentro).max(1e-4)).clamp(0.0, 1.0); let c = cruz(*eixo, d); u.v = mais(u.v, por(c, (vd + (vf - vd) * k) / tam(c).max(1e-4) * -0.5 * dv)) }
            } }
            if let Some((cada, n)) = partes { u.desde += dt; if u.passado.is_empty() || u.desde >= cada { u.desde = 0.0; u.passado.insert(0, u.p); u.passado.truncate(n + 1) } }
            true
        });
        let mortas: &[V3] = &mortas;
        if !self.filhos.is_empty() {
            let vivas: Vec<(V3, u32)> = self.vivas.iter().enumerate().map(|(i, u)| (u.p, u.s[0].to_bits() ^ if i > 1 << 30 { 1 } else { 0 })).collect();
            for f in &mut self.filhos { f.passo(dt, mouse, &vivas, &novas, mortas) }
        }
    }
    /// Que parte da folha de quadros ela mostra, de 0 a 1.
    pub fn quadro(&self, u: &Uma) -> f32 { if self.animacao == 1 { u.quadro } else { (u.idade / u.vida * self.repete.max(0.0001)).fract() } }
    /// As linhas a desenhar, para corda e cauda: ponto, meia largura, cor e quanto da linha já passou.
    pub fn linhas(&self) -> Vec<Vec<(V3, f32, [f32; 4], f32)>> {
        let c = |u: &Uma| [u.cor[0], u.cor[1], u.cor[2], u.a];
        match self.jeito {
            Jeito::Corda => { let n = self.vivas.len().max(2) - 1; vec![macia(self.vivas.iter().enumerate().map(|(i, u)| (u.p, u.t / 2.0, c(u), i as f32 / n as f32)).collect(), (256 / n).clamp(2, 8))] }
            Jeito::Cauda { .. } => self.vivas.iter().filter(|u| u.passado.len() > 1).map(|u| { let n = u.passado.len(); std::iter::once(&u.p).chain(&u.passado).enumerate().map(|(i, p)| (*p, u.t / 2.0, c(u), i as f32 / n as f32)).collect() }).collect(),
            _ => vec![],
        }
    }
}
fn eixo(v: &Value, c: &str, p: V3) -> V3 { match v.get(c).map(numeros) { Some(x) if x.len() == 1 => [0.0, 0.0, x[0]], Some(x) if x.len() > 1 => std::array::from_fn(|i| *x.get(i).unwrap_or(&0.0)), _ => p } }
#[cfg(test)]
mod testes {
    use super::*; use serde_json::json;
    #[test] fn nasce_anda_e_morre() {
        let j = json!({"maxcount": 50, "starttime": 3, "emitter": [{"name": "boxrandom", "rate": 20, "distancemax": "10 10 0"}], "initializer": [{"name": "lifetimerandom", "min": 1, "max": 1}, {"name": "velocityrandom", "min": "0 -100 0", "max": "0 -100 0"}], "operator": [{"name": "movement"}, {"name": "alphafade", "fadeintime": 0.1, "fadeouttime": 0.9}], "children": [{"name": "f", "type": "eventfollow"}]});
        let f = json!({"maxcount": 30, "emitter": [{"name": "sphererandom", "rate": 5, "distancemax": 1}], "initializer": [{"name": "lifetimerandom", "min": 1, "max": 1}]});
        let mut s = Sistema::ler(&j, Ajuste::default(), &|_| Some(f.clone()), 0);
        s.andar(0.03, [0.0; 3]);
        assert!((15..=21).contains(&s.vivas.len()), "{}", s.vivas.len());
        assert!(s.vivas.iter().all(|u| u.p[1] < 11.0 && u.a <= 1.0 && u.a >= 0.0 && u.p.iter().all(|x| x.is_finite())));
        assert!(!s.filhos[0].vivas.is_empty() && s.filhos[0].vivas.len() <= 30);
    }
    #[test] fn ritmo_mexe_no_tempo_e_parar_esvazia() {
        let j = json!({"emitter": [{"name": "boxrandom", "rate": 10, "distancemax": "0 0 0"}], "initializer": [{"name": "lifetimerandom", "min": 100, "max": 100}, {"name": "velocityrandom", "min": "0 100 0", "max": "0 100 0"}], "operator": [{"name": "movement"}]});
        let alto = |ritmo: f32| { let mut s = Sistema::ler(&j, Ajuste { ritmo, ..Default::default() }, &|_| None, 0); for _ in 0..60 { s.andar(1.0 / 30.0, [0.0; 3]) } (s.vivas[0].p[1], s.vivas.len(), s) };
        let (a, n, mut s) = alto(1.0); let (b, m, _) = alto(0.5);
        assert!((a / b - 2.0).abs() < 0.15 && n > m, "{a} {b} {n} {m}");
        s.tocar(false); s.andar(0.1, [0.0; 3]); assert!(s.vivas.is_empty());
        s.tocar(true); s.andar(0.1, [0.0; 3]); assert!(!s.vivas.is_empty());
        assert_eq!(numeros(&json!("0.0, 1.0")), [0.0, 1.0]);
    }
    #[test] fn a_roda_nasce_no_mouse() {
        let j = json!({"emitter": [{"name": "sphererandom", "rate": 100, "distancemin": 1, "distancemax": 1}], "initializer": [{"name": "lifetimerandom", "min": 9, "max": 9}, {"name": "mapsequencearoundcontrolpoint", "count": 5, "speedmin": "0 0 0", "speedmax": "0 0 0"}], "controlpoint": [{"id": 0, "flags": 1}]});
        let mut s = Sistema::ler(&j, Ajuste::default(), &|_| None, 0); s.andar(0.1, [900.0, 400.0, 0.0]);
        assert!(s.vivas.len() > 5 && s.vivas.iter().all(|u| tam(mais(u.p, [-900.0, -400.0, 0.0])) < 2.0));
    }
    #[test] fn velocidade_da_cena_vale_para_a_forca() {
        // Com ajuste pequeno, quem o mouse deixou para trás quase não volta para ele: é isso que faz o rastro.
        let j = json!({"emitter": [{"name": "boxrandom", "rate": 10, "distancemax": "0 0 0"}], "initializer": [{"name": "lifetimerandom", "min": 100, "max": 100}], "controlpoint": [{"id": 0, "flags": 1}], "operator": [{"name": "movement"}, {"name": "controlpointattract", "controlpoint": 0, "scale": 500, "threshold": 5000}]});
        let anda = |vel: f32| { let mut s = Sistema::ler(&j, Ajuste { vel, ..Default::default() }, &|_| None, 0); for _ in 0..4 { s.andar(1.0 / 30.0, [0.0; 3]) } for _ in 0..15 { s.andar(1.0 / 30.0, [1000.0, 0.0, 0.0]) } s.vivas[0].p[0] };
        let (a, b) = (anda(1.0), anda(0.1)); assert!(a > 30.0 && (a / b - 10.0).abs() < 1.5, "{a} {b}");
    }
}
