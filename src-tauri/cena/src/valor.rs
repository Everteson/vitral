//! Os números da cena: soltos, em texto ("1 0.5 0"), presos a uma opção da pessoa ou animados no tempo.
use std::{cell::RefCell, rc::Rc};
use serde_json::Value;

pub type M4 = [[f32; 4]; 4];
pub const UM: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
/// O ponto vem à esquerda, como nos shaders: `ponto * a * b`.
pub fn vezes(a: &M4, b: &M4) -> M4 { std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum())) }
pub fn mover(x: f32, y: f32, z: f32) -> M4 { let mut m = UM; m[3] = [x, y, z, 1.0]; m }
pub fn escalar(x: f32, y: f32, z: f32) -> M4 { let mut m = UM; (m[0][0], m[1][1], m[2][2]) = (x, y, z); m }
pub fn girar(a: [f32; 3]) -> M4 {
    let (s, c) = (a.map(f32::sin), a.map(f32::cos));
    let x = [[1.0, 0.0, 0.0, 0.0], [0.0, c[0], s[0], 0.0], [0.0, -s[0], c[0], 0.0], UM[3]];
    let y = [[c[1], 0.0, -s[1], 0.0], [0.0, 1.0, 0.0, 0.0], [s[1], 0.0, c[1], 0.0], UM[3]];
    let z = [[c[2], s[2], 0.0, 0.0], [-s[2], c[2], 0.0, 0.0], UM[2], UM[3]];
    vezes(&vezes(&x, &y), &z)
}
pub fn inversa(m: &M4) -> M4 {
    // Gauss com a identidade ao lado.
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| if j < 4 { m[i][j] as f64 } else { (i == j - 4) as i32 as f64 }));
    for i in 0..4 {
        let p = (i..4).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs())).unwrap();
        a.swap(i, p);
        let d = a[i][i];
        if d.abs() < 1e-12 { return UM }
        for x in &mut a[i] { *x /= d }
        for k in 0..4 { if k != i { let f = a[k][i]; for j in 0..8 { a[k][j] -= f * a[i][j] } } }
    }
    std::array::from_fn(|i| std::array::from_fn(|j| a[i][j + 4] as f32))
}

pub fn numeros(v: &Value) -> Vec<f32> {
    match v {
        Value::Number(n) => vec![n.as_f64().unwrap_or(0.0) as f32], Value::Bool(b) => vec![*b as i32 as f32],
        Value::String(s) => s.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).filter_map(|x| x.parse().ok()).collect(),
        Value::Array(a) => a.iter().flat_map(numeros).collect(), Value::Object(o) => o.get("value").map(numeros).unwrap_or_default(), Value::Null => vec![],
    }
}
/// Troca o que está preso a uma opção da pessoa pelo valor dela. `opcoes` é `general.properties` do projeto.
pub fn resolver(v: &Value, opcoes: &Value) -> Value {
    let Value::Object(o) = v else { return v.clone() };
    let padrao = || o.get("value").cloned().unwrap_or(Value::Null);
    let Some(u) = o.get("user").filter(|u| !u.is_null()) else { return padrao() };
    let nome = u.as_str().or(u["name"].as_str()).unwrap_or_default();
    let Some(p) = opcoes[nome].get("value") else { return padrao() };
    match u.get("condition").and_then(|c| c.as_str()) { Some(c) => Value::Bool(p.as_str().map(|p| p == c).unwrap_or_else(|| p.to_string() == c)), None => p.clone() }
}
/// As opções de um roteiro, já com a escolha da pessoa.
pub fn props(v: &Value, opcoes: &Value) -> Value { Value::Object(v["scriptproperties"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), if v.is_object() { resolver(v, opcoes) } else { v.clone() })).collect()) }
pub fn sim(v: &Value, padrao: bool) -> bool { match v { Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.0), Value::String(s) => !matches!(s.as_str(), "" | "0" | "false"), Value::Object(o) => o.get("value").map_or(padrao, |v| sim(v, padrao)), _ => padrao } }

#[derive(Clone, Debug)]
struct Chave { quadro: f32, valor: f32, sai: f32, entra: f32 }
#[derive(Clone, Debug)]
struct Animado { trilhos: Vec<Vec<Chave>>, fps: f32, dura: f32, modo: u8, soma: bool, /** Só anda se um roteiro mandar. */ parado: bool }
/// Um valor que pode mudar com o tempo.
#[derive(Clone, Debug, Default)]
pub struct Vivo { pub base: Vec<f32>, animado: Option<Box<Animado>>, /** Quem manda nele é um roteiro: o código, as opções e o valor da vez. */ pub roteiro: Option<Rc<Mandado>> }
#[derive(Debug, Default)]
pub struct Mandado { pub codigo: String, pub props: Value, /** Os quadros-chave, quando o valor tem os dois. */ pub anim: Value, pub agora: RefCell<Vec<f32>> }
impl Vivo {
    pub fn novo(v: &Value, opcoes: &Value, padrao: &[f32]) -> Self {
        let mut base = numeros(&resolver(v, opcoes));
        if base.is_empty() { base = padrao.to_vec() }
        if base.len() == 1 && padrao.len() > 1 { base = vec![base[0]; padrao.len()] }
        let animado = v.get("animation").and_then(|a| {
            let trilhos: Vec<Vec<Chave>> = (0..4).map_while(|i| a.get(format!("c{i}"))?.as_array().map(|k| k.iter().map(|k| { let n = |v: &Value| v.as_f64().unwrap_or(0.0) as f32; Chave { quadro: n(&k["frame"]), valor: n(&k["value"]), sai: if sim(&k["front"]["enabled"], false) { n(&k["front"]["y"]) } else { 0.0 }, entra: if sim(&k["back"]["enabled"], false) { n(&k["back"]["y"]) } else { 0.0 } } }).collect())).collect();
            let o = &a["options"];
            (!trilhos.is_empty()).then(|| Box::new(Animado { trilhos, fps: o["fps"].as_f64().unwrap_or(30.0) as f32, dura: o["length"].as_f64().unwrap_or(1.0).max(1.0) as f32, modo: match o["mode"].as_str() { Some("mirror") => 1, Some("single") => 2, _ => 0 }, soma: sim(&a["relative"], false), parado: sim(&o["startpaused"], false) }))
        });
        let roteiro = v["script"].as_str().map(|c| Rc::new(Mandado { codigo: c.into(), props: props(v, opcoes), anim: v["animation"].clone(), agora: RefCell::new(base.clone()) }));
        Self { base, animado, roteiro }
    }
    pub fn fixo(v: &[f32]) -> Self { Self { base: v.to_vec(), animado: None, roteiro: None } }
    pub fn vive(&self) -> bool { self.animado.is_some() || self.roteiro.is_some() }
    /// O mesmo, sem pedir memória nova a cada quadro.
    pub fn muda(&mut self, v: &[f32]) { self.base.clear(); self.base.extend_from_slice(v); self.animado = None; self.roteiro = None }
    pub fn por(&mut self, v: Vec<f32>) { self.base = v; self.animado = None; self.roteiro = None }
    pub fn em(&self, t: f32) -> Vec<f32> {
        if let Some(r) = &self.roteiro { return r.agora.borrow().clone() }
        let Some(a) = &self.animado else { return self.base.clone() };
        let q = if a.parado { 0.0 } else { t * a.fps };
        let q = match a.modo { 0 => q.rem_euclid(a.dura), 1 => { let x = q.rem_euclid(a.dura * 2.0); if x > a.dura { a.dura * 2.0 - x } else { x } } _ => q.min(a.dura) };
        let mut r = self.base.clone();
        for (i, k) in a.trilhos.iter().enumerate() {
            let v = no_trilho(k, q);
            if i < r.len() { if a.soma { r[i] += v } else { r[i] = v } }
        }
        r
    }
    pub fn n(&self, t: f32) -> f32 { self.em(t).first().copied().unwrap_or(0.0) }
    pub fn v3(&self, t: f32) -> [f32; 3] { let v = self.em(t); std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.0)) }
}
fn no_trilho(k: &[Chave], q: f32) -> f32 {
    let Some(p) = k.first() else { return 0.0 };
    if q <= p.quadro { return p.valor }
    for j in k.windows(2) {
        let (a, b) = (&j[0], &j[1]);
        if q <= b.quadro {
            let t = (q - a.quadro) / (b.quadro - a.quadro).max(1e-6); let u = 1.0 - t;
            return a.valor * u * u * u + 3.0 * (a.valor + a.sai) * u * u * t + 3.0 * (b.valor + b.entra) * u * t * t + b.valor * t * t * t;
        }
    }
    k.last().unwrap().valor
}
#[cfg(test)]
mod testes {
    use super::*; use serde_json::json;
    #[test] fn contas() {
        let m = vezes(&vezes(&escalar(2.0, 3.0, 1.0), &girar([0.0, 0.0, 0.7])), &mover(5.0, -4.0, 0.0));
        let i = vezes(&m, &inversa(&m));
        for a in 0..4 { for b in 0..4 { assert!((i[a][b] - UM[a][b]).abs() < 1e-4) } }
        let o = json!({"cor": {"value": "1 0 0"}, "modo": {"value": "2"}});
        assert_eq!(numeros(&resolver(&json!({"user": "cor", "value": "0 0 0"}), &o)), [1.0, 0.0, 0.0]);
        assert_eq!(resolver(&json!({"user": {"name": "modo", "condition": "2"}, "value": false}), &o), json!(true));
        let v = Vivo::novo(&json!({"value": 5, "animation": {"c0": [{"frame": 0, "value": 0}, {"frame": 10, "value": 10}], "options": {"fps": 10, "length": 10, "mode": "mirror"}}}), &o, &[0.0]);
        assert!((v.n(0.5) - 5.0).abs() < 1e-4 && (v.n(1.5) - 5.0).abs() < 1e-4 && v.n(1.0) > 9.9);
    }
}
