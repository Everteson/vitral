//! Lê todas as cenas da oficina e diz o que não abre: texturas e shaders.
use std::{collections::BTreeMap, path::Path};
use cena::{pacote::Fonte, shader, textura};
fn main() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let (o, c) = (Path::new(r"C:\Program Files (x86)\Steam\steamapps\workshop\content\431960"), Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\assets"));
    let (mut tex, mut ruim, mut sh, mut erros) = (0, 0, 0, BTreeMap::<String, usize>::new());
    for d in std::fs::read_dir(o).unwrap().flatten() {
        if !["scene.pkg", "gifscene.pkg"].iter().any(|n| d.path().join(n).exists()) { continue }
        let f = match Fonte::abrir(&d.path(), c) { Ok(f) => f, Err(e) => { println!("{:?} {e}", d.file_name()); continue } };
        for n in f.nomes().cloned().collect::<Vec<_>>() {
            if n.ends_with(".tex") { tex += 1; match textura::abrir(&f.ler(&n).unwrap()) { None => { ruim += 1; println!("textura {:?} {n}", d.file_name()) } Some(t) if t.video => println!("video {:?} {n}", d.file_name()), _ => {} } }
            if let Some(b) = n.strip_prefix("shaders/").and_then(|x| x.strip_suffix(".frag")) {
                let r = shader::ler(&f, b).and_then(|s| { let mut c = s.padroes.clone(); for a in &s.anotadas { if !a.combo.is_empty() { c.insert(a.combo.to_uppercase(), 1); } } shader::compilar(&s, &s.padroes).and_then(|_| shader::compilar(&s, &c)) });
                sh += 1;
                if let Err(e) = r { *erros.entry(format!("{b}: {e}")).or_default() += 1 }
            }
        }
    }
    println!("{tex} texturas, {ruim} ruins; {sh} shaders, {} erros diferentes", erros.len());
    for (e, n) in erros { println!("{n}x {e}") }
}
