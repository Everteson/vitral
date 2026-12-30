//! Os roteiros: pedaços de JavaScript que o autor pendura num valor da cena. Rodam num motor à parte, com memória e tempo contados.
use std::time::{Duration, Instant};
use rquickjs::{Context, Function, Runtime, TypedArray};
use serde_json::{json, Value};

pub struct Um { pub codigo: String, pub props: Value, pub camada: usize, pub campo: String, /** Quando é de um efeito, o número do valor. */ pub num: Option<usize>, pub valor: Vec<f32>, /** Os quadros-chave dele, se tiver. */ pub anim: Value }
#[derive(Default)]
pub struct Mudou { pub valores: Vec<(usize, Vec<f32>)>, pub camadas: Vec<(usize, String, Value)>, pub avisos: Vec<String> }
pub struct Roteiros { c: Context, limite: std::sync::Arc<std::sync::Mutex<Instant>>, _r: Runtime }

impl Roteiros {
    pub fn novo(v: &[Um], camadas: Value, tela: [f32; 2], pontos: [f32; 2], opcoes: Value) -> Result<Self, String> {
        let e = |e: rquickjs::Error| e.to_string();
        let r = Runtime::new().map_err(e)?;
        r.set_memory_limit(64 << 20); r.set_max_stack_size(512 << 10);
        // Um roteiro em laço sem fim não pode levar o Vitral junto.
        let limite = std::sync::Arc::new(std::sync::Mutex::new(Instant::now() + Duration::from_secs(2)));
        let l = limite.clone();
        r.set_interrupt_handler(Some(Box::new(move || Instant::now() > *l.lock().unwrap())));
        let c = Context::full(&r).map_err(e)?;
        let d = json!({ "camadas": camadas, "tela": tela, "pontos": pontos, "opcoes": opcoes, "roteiros": v.iter().map(|u| json!({ "codigo": u.codigo, "props": u.props, "camada": u.camada, "campo": u.campo, "num": u.num, "valor": u.valor, "anim": u.anim })).collect::<Vec<_>>() }).to_string();
        c.with(|c| -> rquickjs::Result<()> { c.eval::<(), _>(include_str!("roteiro.js"))?; c.globals().get::<_, Function>("__comecar")?.call::<_, ()>((d,)) }).map_err(e)?;
        Ok(Self { c, limite, _r: r })
    }
    /// As camadas que eles criaram ao começar, e a ordem em que tudo fica.
    pub fn criadas(&self) -> (Vec<Value>, Vec<usize>) {
        let j = self.c.with(|c| c.globals().get::<_, Function>("__criadas")?.call::<_, String>(())).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
        (j["novas"].as_array().cloned().unwrap_or_default(), j["ordem"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).collect())
    }
    /// Conta aos roteiros o que está tocando no PC.
    pub fn midia(&self, m: &Value) {
        *self.limite.lock().unwrap() = Instant::now() + Duration::from_millis(250);
        let _ = self.c.with(|c| c.globals().get::<_, Function>("__midia")?.call::<_, ()>((m.to_string(),)));
    }
    pub fn quadro(&self, dt: f32, t: f32, mouse: [f32; 2], mundo: [f32; 2], som: &[f32]) -> Mudou {
        *self.limite.lock().unwrap() = Instant::now() + Duration::from_millis(250);
        let r = self.c.with(|c| -> rquickjs::Result<String> { let s = TypedArray::<f32>::new(c.clone(), som)?; c.globals().get::<_, Function>("__quadro")?.call((dt, t, mouse[0], mouse[1], mundo[0], mundo[1], s)) });
        let Some(j) = r.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Mudou::default() };
        let n = |v: &Value| v.as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<f32>>();
        let v = |c: &str| j[c].as_array().cloned().unwrap_or_default();
        Mudou { valores: v("v").iter().map(|x| (x[0].as_u64().unwrap_or(0) as usize, n(&x[1]))).collect(), camadas: v("c").into_iter().filter_map(|x| Some((x[0].as_u64()? as usize, x[1].as_str()?.to_string(), x[2].clone()))).collect(), avisos: v("a").iter().filter_map(|x| x.as_str().map(str::to_string)).collect() }
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    fn um(codigo: &str, campo: &str) -> Um { Um { codigo: codigo.into(), props: json!({"n": 3}), camada: 0, campo: campo.into(), num: None, valor: vec![], anim: Value::Null } }
    #[test] fn roda_e_isola() {
        let c = json!([{"nome": "a", "id": 1, "origin": [1, 2, 3], "text": "x"}, {"nome": "b", "id": 2}]);
        let r = Roteiros::novo(&[um("'use strict';\nexport var scriptProperties = createScriptProperties().addSlider({name: 'n', value: 1}).finish();\nexport function update(v) { v.x += scriptProperties.n; thisScene.getLayer('b').alpha = 0.5; return v; }", "origin"), um("export function update() { while (true) {} }", "text"), um("import * as WEMath from 'WEMath';\nexport function update(v) { return naoTem(); }", "alpha")], c, [100.0, 50.0], [1.0, 1.0], json!({})).unwrap();
        let q = Instant::now();
        let m = r.quadro(0.03, 0.0, [0.0; 2], [0.0; 2], &[0.0; 128]);
        assert!(q.elapsed() < Duration::from_secs(2));
        drop(m);
        let r = Roteiros::novo(&[um("export function update(v) { v.x += scriptProperties.n; thisScene.getLayer('b').alpha = 0.5; return v; }\nexport var scriptProperties = createScriptProperties().addSlider({name: 'n', value: 1}).finish();", "origin"), um("export function update(v) { return naoTem(); }", "alpha")], json!([{"nome": "a", "id": 1, "origin": [1, 2, 3]}, {"nome": "b", "id": 2}]), [100.0, 50.0], [1.0, 1.0], json!({})).unwrap();
        let (mut a, mut org, mut alfa) = (vec![], 0.0, 1.0);
        for i in 0..4 { let m = r.quadro(0.03, i as f32, [0.0; 2], [0.0; 2], &[0.0; 128]); a.extend(m.avisos); for (k, c, v) in m.camadas { if k == 0 && c == "origin" { org = v[0].as_f64().unwrap() } if k == 1 && c == "alpha" { alfa = v[0].as_f64().unwrap() } } }
        assert_eq!((org, alfa, a.len()), (13.0, 0.5, 1));
    }
}
