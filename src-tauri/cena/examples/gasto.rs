//! gasto <largura> <altura> <id>... : milissegundos da placa de vídeo por quadro, e em que passo eles vão. `cargo run --release --features medir --example gasto`
use std::{collections::HashMap, path::Path};
use cena::{cena::{Agora, Cena}, medir};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*}, System::Com::*}};
fn main() -> Result<()> { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let v: Vec<String> = std::env::args().skip(1).collect();
    let (l, a) = (v[0].parse::<u32>().unwrap(), v[1].parse::<u32>().unwrap());
    medir::CURTO.set(std::env::var("CURTO").is_ok());
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
    let (d, c) = (d.unwrap(), c.unwrap());
    // Enquanto a placa não termina, a resposta fica como estava: zerada.
    let ler = |q: &ID3D11Query, p: *mut u64, n: u32| while c.GetData(q, Some(p as _), n, 0).is_err() || *p == 0 { std::thread::yield_now() };
    for id in &v[2..] {
        let p = Path::new(r"C:\Program Files (x86)\Steam\steamapps\workshop\content\431960").join(id);
        let mut s = match Cena::abrir(&d, &c, &p, Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\assets"), &Default::default(), l, a) { Ok(s) => s, Err(e) => { println!("{id} NAO {e}"); continue } };
        let g = Agora { dt: 1.0 / 60.0, mouse: [0.5; 2], som: vec![] };
        for _ in 0..90 { s.andar(&g)? }
        let (mut junto, mut quadros, mut total, mut cpu) = (HashMap::<String, (u32, f64)>::new(), 0, 0.0, 0.0);
        for _ in 0..60 {
            let mut q = None; d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_TIMESTAMP_DISJOINT, MiscFlags: 0 }, Some(&mut q))?; let q = q.unwrap(); c.Begin(&q);
            medir::comecar(); medir::ponta(&c, || "inicio".into()); let t = std::time::Instant::now(); s.andar(&g)?; cpu += t.elapsed().as_secs_f64(); medir::ponta(&c, || "fim".into()); c.End(&q); c.Flush();
            let mut x = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(); ler(&q, &mut x as *mut _ as *mut u64, size_of_val(&x) as u32);
            if x.Disjoint.as_bool() { medir::tirar(); continue }
            let h: Vec<(String, u64)> = medir::tirar().into_iter().map(|(n, q)| { let mut t = 0u64; ler(&q, &mut t, 8); (n, t) }).collect();
            for w in h.windows(2) { let e = junto.entry(w[1].0.clone()).or_default(); e.0 += 1; e.1 += (w[1].1 - w[0].1) as f64 / x.Frequency as f64 * 1000.0 }
            total += (h.last().unwrap().1 - h[0].1) as f64 / x.Frequency as f64 * 1000.0; quadros += 1;
        }
        let n = quadros.max(1) as f64; println!("{id} {l}x{a}: placa {:.2} ms, processador {:.2} ms, roteiros {:.2} ms", total / n, cpu / 60.0 * 1000.0, s.gasto[0] / 150.0 * 1000.0);
        if std::env::var("CURTO").is_err() { let mut j: Vec<_> = junto.into_iter().collect(); j.sort_by(|a, b| b.1.1.total_cmp(&a.1.1)); for (k, (q, t)) in j.into_iter().take(80) { println!("   {:6.3} ms  {:4.1}x  {k}", t / n, q as f64 / n) } }
        drop(s); c.ClearState(); c.Flush();
    }
    Ok(())
} }
