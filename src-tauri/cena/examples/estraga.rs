//! Estraga cenas de verdade de propósito, um pouco de cada vez, e vê se alguma derruba o motor. `estraga <vezes>`
use std::{panic, path::Path};
use cena::{boneco, cena::{Agora, Cena}, textura};
use windows::Win32::{Foundation::HMODULE, Graphics::{Direct3D::*, Direct3D11::*}, System::Com::*};
fn main() { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).unwrap();
    let (d, c) = (d.unwrap(), c.unwrap());
    let vezes: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(100);
    let (oficina, comuns) = (Path::new(r"C:\Program Files (x86)\Steam\steamapps\workshop\content\431960"), Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\assets"));
    let tmp = std::env::temp_dir().join(format!("cena-estragada-{}", std::process::id())); std::fs::create_dir_all(&tmp).unwrap();
    let _ = cena::shader::GUARDADOS.set(tmp.join("shaders"));
    // As menores, para dar tempo de muitas.
    let mut v: Vec<_> = std::fs::read_dir(oficina).unwrap().flatten().map(|x| x.path()).filter_map(|p| Some((std::fs::metadata(p.join("scene.pkg")).ok()?.len(), p))).collect(); v.sort(); v.truncate(12);
    let (mut s, mut caiu, mut abriu) = (12345u64, vec![], 0);
    let mut n = move |m: usize| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % m.max(1) as u64) as usize };
    panic::set_hook(Box::new(|i| println!("PANICO {}", i.location().map(|l| l.to_string()).unwrap_or_default())));
    for i in 0..vezes {
        let p = &v[i % v.len()].1; let mut b = std::fs::read(p.join("scene.pkg")).unwrap();
        // Metade no começo, onde estão os índices, e metade em qualquer lugar; às vezes cortado no meio.
        for _ in 0..1 + n(30) { let t = b.len(); let k = if n(2) == 0 { n(t.min(20_000)) } else { n(t) }; b[k] = n(256) as u8 }
        if n(6) == 0 { let t = b.len(); b.truncate(n(t)) }
        std::fs::write(tmp.join("scene.pkg"), &b).unwrap(); let _ = std::fs::copy(p.join("project.json"), tmp.join("project.json"));
        let r = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let k = n(b.len()); let _ = textura::abrir(&b[k..]); let _ = boneco::abrir(&b[k..], &serde_json::Value::Null, &serde_json::Value::Null);
            let Ok(mut s) = Cena::abrir(&d, &c, &tmp, comuns, &Default::default(), 320, 180) else { return false };
            for _ in 0..5 { let _ = s.andar(&Agora { dt: 0.1, mouse: [0.3, 0.7], som: vec![0.5; 128] }); } true
        }));
        match r { Ok(true) => abriu += 1, Ok(false) => {} Err(_) => caiu.push(i) }
        c.ClearState();
    }
    let _ = std::fs::remove_dir_all(&tmp);
    println!("{vezes} estragadas: {abriu} ainda abriram, {} derrubariam {caiu:?}", caiu.len());
} }
