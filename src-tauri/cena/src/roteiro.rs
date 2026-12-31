//! Os roteiros: pedaços de JavaScript que o autor pendura num valor da cena. Rodam num motor à parte, com memória e tempo contados.
use std::time::{Duration, Instant};
use rquickjs::{Context, Function, Runtime, TypedArray};
use serde_json::{json, Value};

pub struct Um { pub codigo: String, pub props: Value, pub camada: usize, pub campo: String, /** Quando é de um efeito, o número do valor. */ pub num: Option<usize>, /** E qual efeito da camada. */ pub efeito: Option<usize>, pub valor: Vec<f32>, /** Os quadros-chave dele, se tiver. */ pub anim: Value }
#[derive(Default)]
pub struct Mudou { pub valores: Vec<(usize, Vec<f32>)>, pub camadas: Vec<(usize, String, Value)>, /** Os números que mudaram: a camada, o campo e os valores. */ pub numeros: Vec<(usize, Campo, [f32; 3])>, pub avisos: Vec<String>, /** Camadas que nasceram agora, no lugar dado; sem nada, a que estava lá saiu. */ pub novas: Vec<(usize, Option<Value>)>, pub ordem: Option<Vec<usize>>, /** Sons que mandou tocar ou parar, pela camada. */ pub toques: Vec<(usize, bool)>, pub materiais: Vec<Escrito>, /** Ordens para os vídeos: a camada, o quê, e um número. */ pub filmes: Vec<(usize, String, f64)>, /** Atalhos da pessoa que um clique pediu para abrir. */ pub atalhos: Vec<String> }
/// A pasta onde fica o que os roteiros pedem para lembrar. Sem ela, esquecem ao fechar.
pub static LEMBRA: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// Na ordem em que o roteiro.js conta os campos.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Campo { Fundo, Origem, Escala, Giro, Cor, Alfa }
/// Um valor de material escrito por um roteiro: camada, efeito (-1 é ela mesma), passe (-1 é se aparece), nome e valor.
pub type Escrito = (usize, i64, i64, String, Vec<f32>);
fn escritos(j: &Value) -> Vec<Escrito> { j.as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_i64()?, x[2].as_i64()?, x[3].as_str()?.to_string(), x[4].as_array()?.iter().map(|n| n.as_f64().unwrap_or(0.0) as f32).collect()))).collect() }
pub struct Roteiros { c: Context, limite: std::sync::Arc<std::sync::Mutex<Instant>>, _r: Runtime }

impl Roteiros {
    pub fn novo(v: &[Um], camadas: Value, tela: [f32; 2], pontos: [f32; 2], opcoes: Value, lembra: Value) -> Result<Self, String> {
        let e = |e: rquickjs::Error| e.to_string();
        let r = Runtime::new().map_err(e)?;
        r.set_memory_limit(64 << 20); r.set_max_stack_size(512 << 10);
        // Um roteiro em laço sem fim não pode levar o Vitral junto.
        let limite = std::sync::Arc::new(std::sync::Mutex::new(Instant::now() + Duration::from_secs(2)));
        let l = limite.clone();
        r.set_interrupt_handler(Some(Box::new(move || Instant::now() > *l.lock().unwrap())));
        let c = Context::full(&r).map_err(e)?;
        let d = json!({ "camadas": camadas, "tela": tela, "pontos": pontos, "opcoes": opcoes, "lembra": lembra, "roteiros": v.iter().map(|u| json!({ "codigo": u.codigo, "props": u.props, "camada": u.camada, "campo": u.campo, "num": u.num, "efeito": u.efeito, "valor": u.valor, "anim": u.anim })).collect::<Vec<_>>() }).to_string();
        c.with(|c| -> rquickjs::Result<()> { c.eval::<(), _>(include_str!("roteiro.js"))?; c.globals().get::<_, Function>("__comecar")?.call::<_, ()>((d,)) }).map_err(e)?;
        Ok(Self { c, limite, _r: r })
    }
    /// As camadas que eles criaram ao começar, e a ordem em que tudo fica.
    pub fn criadas(&self) -> (Vec<Value>, Vec<usize>, Vec<Escrito>) {
        let j = self.c.with(|c| c.globals().get::<_, Function>("__criadas")?.call::<_, String>(())).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
        (j["novas"].as_array().cloned().unwrap_or_default(), j["ordem"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).collect(), escritos(&j["materiais"]))
    }
    /// As camadas que querem saber do mouse.
    pub fn escutam(&self) -> Vec<usize> { self.c.with(|c| c.globals().get::<_, Function>("__escutam")?.call::<_, String>(())).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    /// Em que ponto está o vídeo de cada camada: a camada, o tempo, a duração, e se toca.
    pub fn filmes(&self, f: &[(usize, (f64, f64, bool))]) { let _ = self.c.with(|c| c.globals().get::<_, Function>("__filmes")?.call::<_, ()>((json!(f).to_string(),))); }
    /// O que eles pediram para lembrar, se mudou.
    pub fn guardado(&self) -> Option<String> { *self.limite.lock().unwrap() = Instant::now() + Duration::from_millis(250); self.c.with(|c| c.globals().get::<_, Function>("__guardado")?.call::<_, String>(())).ok().filter(|t| !t.is_empty() && t.len() < 256 << 10) }
    /// Conta aos roteiros o que está tocando no PC.
    pub fn midia(&self, m: &Value) {
        *self.limite.lock().unwrap() = Instant::now() + Duration::from_millis(250);
        let _ = self.c.with(|c| c.globals().get::<_, Function>("__midia")?.call::<_, ()>((m.to_string(),)));
    }
    pub fn quadro(&self, dt: f32, t: f32, mouse: [f32; 2], mundo: [f32; 2], som: &[f32], alvos: Option<(&[usize], bool)>) -> Mudou {
        *self.limite.lock().unwrap() = Instant::now() + Duration::from_millis(250);
        let r = self.c.with(|c| -> rquickjs::Result<String> { let s = TypedArray::<f32>::new(c.clone(), som)?; let f = c.globals().get::<_, Function>("__quadro")?; let mut a = rquickjs::function::Args::new(c.clone(), 9); for x in [dt, t, mouse[0], mouse[1], mundo[0], mundo[1]] { a.push_arg(x)? } a.push_arg(s)?; a.push_arg(alvos.map_or(String::new(), |a| json!(a.0).to_string()))?; a.push_arg(alvos.is_some_and(|a| a.1))?; a.apply(&f) });
        let mut m = Mudou::default();
        // As linhas da tabela, sem passar por texto.
        let _ = self.c.with(|c| -> rquickjs::Result<()> {
            let t: TypedArray<f32> = c.globals().get("__saida")?; let s: &[f32] = t.as_ref();
            for l in s[1..].chunks_exact(6).take(s[0] as usize) {
                if l[1] < 0.0 { m.valores.push((l[0] as usize, l[2..2 + (-l[1] as usize).min(4)].to_vec())); continue }
                let campo = match l[1] as usize { 0 => Campo::Fundo, 2 => Campo::Origem, 3 => Campo::Escala, 4 => Campo::Giro, 5 => Campo::Cor, 6 => Campo::Alfa, _ => continue };
                m.numeros.push((l[0] as usize, campo, [l[2], l[3], l[4]]));
            }
            Ok(())
        });
        let Some(j) = r.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return m };
        let n = |v: &Value| v.as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>();
        let v = |c: &str| j[c].as_array().cloned().unwrap_or_default();
        m.valores.extend(v("v").iter().map(|x| (x[0].as_u64().unwrap_or(0) as usize, n(&x[1]))));
        Mudou { valores: m.valores, numeros: m.numeros, camadas: v("c").into_iter().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_str()?.to_string(), x[2].clone()))).collect(), avisos: v("a").iter().filter_map(|x| x.as_str().map(str::to_string)).collect(), novas: v("n").iter().filter_map(|x| Some((x[0].as_u64()? as usize, Some(x[1].clone()).filter(|j| !j.is_null())))).collect(), ordem: j["o"].as_array().map(|o| o.iter().filter_map(|n| n.as_u64().map(|n| n as usize)).collect()), toques: v("s").iter().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_bool()?))).collect(), materiais: escritos(&j["m"]), filmes: v("f").iter().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_str()?.to_string(), x[2].as_f64().unwrap_or(0.0)))).collect(), atalhos: v("u").iter().filter_map(|x| x.as_str().map(str::to_string)).collect() }
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    fn um(codigo: &str, campo: &str) -> Um { Um { codigo: codigo.into(), props: json!({"n": 3}), camada: 0, campo: campo.into(), num: None, efeito: None, valor: vec![], anim: Value::Null } }
    #[test] fn roda_e_isola() {
        let c = json!([{"nome": "a", "id": 1, "origin": [1, 2, 3], "text": "x"}, {"nome": "b", "id": 2}]);
        let r = Roteiros::novo(&[um("'use strict';\nexport var scriptProperties = createScriptProperties().addSlider({name: 'n', value: 1}).finish();\nexport function update(v) { v.x += scriptProperties.n; thisScene.getLayer('b').alpha = 0.5; return v; }", "origin"), um("export function update() { while (true) {} }", "text"), um("import * as WEMath from 'WEMath';\nexport function update(v) { return naoTem(); }", "alpha")], c, [100.0, 50.0], [1.0, 1.0], json!({}), Value::Null).unwrap();
        let q = Instant::now();
        let m = r.quadro(0.03, 0.0, [0.0; 2], [0.0; 2], &[0.0; 128], None);
        assert!(q.elapsed() < Duration::from_secs(2));
        drop(m);
        let r = Roteiros::novo(&[um("export function update(v) { v.x += scriptProperties.n; thisScene.getLayer('b').alpha = 0.5; return v; }\nexport var scriptProperties = createScriptProperties().addSlider({name: 'n', value: 1}).finish();", "origin"), um("export function update(v) { return naoTem(); }", "alpha")], json!([{"nome": "a", "id": 1, "origin": [1, 2, 3]}, {"nome": "b", "id": 2}]), [100.0, 50.0], [1.0, 1.0], json!({}), Value::Null).unwrap();
        let (mut a, mut org, mut alfa) = (vec![], 0.0, 1.0);
        for i in 0..4 { let m = r.quadro(0.03, i as f32, [0.0; 2], [0.0; 2], &[0.0; 128], None); a.extend(m.avisos); for (k, c, v) in m.numeros { if k == 0 && c == Campo::Origem { org = v[0] as f64 } if k == 1 && c == Campo::Alfa { alfa = v[0] as f64 } } }
        // Errar no começo é perdoado, porque o que falta pode chegar depois; quem erra sem parar é desligado, com um aviso só.
        assert_eq!((org, alfa, a.len()), (13.0, 0.5, 0));
        for i in 4..200 { a.extend(r.quadro(0.03, i as f32, [0.0; 2], [0.0; 2], &[0.0; 128], None).avisos) }
        assert_eq!(a.len(), 1);
    }
    #[test] fn matrizes() {
        // A filha roda e cresce com a mãe; ida e volta dá no mesmo lugar.
        let codigo = "export function update() { const m = thisScene.getLayer('b').getTransformMatrix(), v = m.inverse().transformPoint(m.transformPoint(new Vec3(3, 4, 5))); const e = Mat4.compose(new Vec3(1, 2, 3), new Vec3(10, 20, 30), new Vec3(2, 2, 2)).extractEuler(); thisLayer.color = e; thisLayer.scale = v; return new Vec3(m.m[12], m.m[13], m.determinant()); }";
        let c = json!([{"nome": "a", "id": 1}, {"nome": "b", "id": 2, "pai": 3, "origin": [10, 0, 0]}, {"nome": "c", "id": 3, "origin": [100, 50, 0], "scale": [2, 2, 1], "angles": [0, 0, 90]}]);
        let r = Roteiros::novo(&[um(codigo, "origin")], c, [100.0, 50.0], [1.0, 1.0], json!({}), Value::Null).unwrap();
        let m = r.quadro(0.03, 0.0, [0.0; 2], [0.0; 2], &[0.0; 128], None); assert!(m.avisos.is_empty(), "{:?}", m.avisos);
        let perto = |k: Campo, q: [f32; 3]| { let v = m.numeros.iter().find(|x| x.0 == 0 && x.1 == k).unwrap_or_else(|| panic!("{k:?}")).2; assert!((0..3).all(|i| (v[i] - q[i]).abs() < 1e-3), "{k:?} {v:?} {q:?}") };
        perto(Campo::Origem, [100.0, 70.0, 4.0]); perto(Campo::Escala, [3.0, 4.0, 5.0]); perto(Campo::Cor, [10.0, 20.0, 30.0]);
    }
    #[test] fn so_conta_o_que_mudou() {
        // Um objeto comum vale como vetor; quem ninguém mexeu não aparece, senão a animação dele pararia.
        let c = json!([{"nome": "a", "id": 1}, {"nome": "b", "id": 2, "alpha": 0.3}]);
        let r = Roteiros::novo(&[um("export function update() { thisScene.getLayer('b').origin; return { x: 1, y: 2, z: 3 }; }", "origin")], c, [100.0, 50.0], [1.0, 1.0], json!({}), Value::Null).unwrap();
        let q = || r.quadro(0.03, 0.0, [0.0; 2], [0.0; 2], &[0.0; 128], None);
        let m = q(); assert!(m.avisos.is_empty() && m.camadas.is_empty(), "{:?} {:?}", m.avisos, m.camadas);
        assert_eq!(m.numeros, vec![(0, Campo::Origem, [1.0, 2.0, 3.0])]);
        assert!(q().numeros.is_empty());
    }
    #[test] fn ouve_o_mouse_e_cria() {
        let codigo = "let n = 0, l = [];\nexport function cursorEnter() { thisLayer.alpha = 0.5; }\nexport function cursorLeave() { thisLayer.alpha = 1; }\nexport function cursorClick(e) { n++; l.push(thisScene.createLayer('models/moeda.json')); thisScene.getLayer('som').play(); thisLayer.getEffect('brilho').getMaterial(0).forca = 0.7; }\nexport function update(v) { if (n === 2) { n = 0; for (const x of l) thisScene.destroyLayer(x); l = []; } return v; }";
        let c = json!([{"nome": "botao", "id": 1, "efeitos": [{"nome": "brilho", "visivel": true, "passes": [{"forca": [0.1]}]}]}, {"nome": "som", "id": 2, "som": true}]);
        let r = Roteiros::novo(&[um(codigo, "visible")], c, [100.0, 50.0], [1.0, 1.0], json!({}), Value::Null).unwrap();
        assert_eq!(r.escutam(), vec![0]);
        let q = |alvos: &[usize], b: bool| r.quadro(0.03, 0.0, [0.0; 2], [0.0; 2], &[0.0; 128], Some((alvos, b)));
        let alfa = |m: &Mudou| m.numeros.iter().find(|c| c.0 == 0 && c.1 == Campo::Alfa).map(|c| c.2[0] as f64);
        assert_eq!(alfa(&q(&[0], false)), Some(0.5));
        // Apertar fora, ou soltar fora, não é clique.
        q(&[], true); assert!(q(&[0], false).novas.is_empty());
        q(&[0], true); let m = q(&[0], false);
        assert_eq!((m.novas.len(), m.novas[0].0, m.toques.clone(), m.materiais[0].clone(), m.ordem.map(|o| o.len())), (1, 2, vec![(1, true)], (0, 0, 0, "forca".into(), vec![0.7]), Some(3)));
        q(&[0], true); let m = q(&[0], false);
        assert_eq!(m.novas.iter().filter(|n| n.1.is_none()).count(), 2);
        // O lugar das que saíram é usado de novo.
        q(&[0], true); assert!([2, 3].contains(&q(&[0], false).novas[0].0));
        assert_eq!(alfa(&q(&[], false)), Some(1.0));
    }
}
