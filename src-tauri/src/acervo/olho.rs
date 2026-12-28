//! Avisa a tela quando algo muda na pasta aberta. Quem espera é o Windows, então não gasta nada parado.
use std::{collections::HashMap, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter};
use windows::Win32::{Foundation::*, Storage::FileSystem::*, System::Threading::*};

struct Parar(isize);
impl Drop for Parar { fn drop(&mut self) { unsafe { let _ = CloseHandle(HANDLE(self.0 as _)); } } }
type Abertas = Vec<(String, Arc<Parar>)>;
static OLHADAS: Mutex<Option<HashMap<String, Abertas>>> = Mutex::new(None);

/// As pastas à vista numa janela. As que saíram da lista deixam de ser olhadas, o que também libera o pendrive para sair.
pub fn olhar(app: &AppHandle, janela: &str, pastas: Vec<String>) {
    let mut o = OLHADAS.lock().unwrap();
    let minhas = o.get_or_insert_default().entry(janela.into()).or_default();
    minhas.retain(|(p, s)| pastas.contains(p) || { unsafe { let _ = SetEvent(HANDLE(s.0 as _)); } false });
    for p in pastas {
        if minhas.iter().any(|(q, _)| *q == p) { continue }
        let Ok(e) = (unsafe { CreateEventW(None, true, false, None) }) else { continue };
        let parar = Arc::new(Parar(e.0 as isize));
        minhas.push((p.clone(), parar.clone()));
        let (app, janela) = (app.clone(), janela.to_string());
        thread::spawn(move || vigiar(&p, &parar, |sumiu| {
            // Se ela nascer de novo com o mesmo nome, é outra pasta, e precisa de outro vigia.
            if sumiu { if let Some(m) = OLHADAS.lock().unwrap().get_or_insert_default().get_mut(&janela) { m.retain(|(_, s)| !Arc::ptr_eq(s, &parar)) } }
            let _ = app.emit_to(janela.as_str(), "pasta-mudou", &p);
        }));
    }
}
pub fn fechou(janela: &str) { if let Some(l) = OLHADAS.lock().unwrap().get_or_insert_default().remove(janela) { for (_, s) in l { unsafe { let _ = SetEvent(HANDLE(s.0 as _)); } } } }

fn vigiar(pasta: &str, parar: &Parar, avisar: impl Fn(bool)) {
    unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&super::pasta::longo(pasta), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES) else { return };
        let parar = HANDLE(parar.0 as _);
        while WaitForMultipleObjects(&[parar, h], false, INFINITE) == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
            // Copiar mil arquivos avisa mil vezes. Espera acalmar, mas nunca mais de meio segundo, para a lista andar junto.
            let inicio = Instant::now();
            // A pasta foi apagada: avisa pela última vez, para a tela dizer isso.
            let rearmou = loop {
                if FindNextChangeNotification(h).is_err() { break false }
                if inicio.elapsed() > Duration::from_millis(500) { break true }
                match WaitForMultipleObjects(&[parar, h], false, 100) { WAIT_TIMEOUT => break true, WAIT_OBJECT_0 => { let _ = FindCloseChangeNotification(h); return } _ => {} }
            };
            avisar(!rearmou);
            if !rearmou { break }
        }
        let _ = FindCloseChangeNotification(h);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    #[test]
    fn avisa_poucas_vezes_e_para_quando_pedem() {
        let p = std::env::temp_dir().join(format!("vitral-olho-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let parar = Arc::new(Parar(unsafe { CreateEventW(None, true, false, None) }.unwrap().0 as isize));
        let conta = Arc::new(AtomicU32::new(0));
        let (a, b, c) = (p.to_string_lossy().into_owned(), parar.clone(), conta.clone());
        let t = thread::spawn(move || vigiar(&a, &b, |sumiu| { c.fetch_add(if sumiu { 1000 } else { 1 }, Relaxed); }));
        let espera = |ate: u32| { let i = Instant::now(); while conta.load(Relaxed) < ate && i.elapsed() < Duration::from_secs(4) { thread::sleep(Duration::from_millis(20)) } conta.load(Relaxed) };
        thread::sleep(Duration::from_millis(150));
        for i in 0..200 { std::fs::write(p.join(format!("{i}.txt")), "x").unwrap() }
        assert!((1..=8).contains(&espera(1)), "{}", conta.load(Relaxed));
        thread::sleep(Duration::from_millis(700));
        // Depois de acalmar, uma mudança nova ainda é vista.
        let antes = conta.load(Relaxed);
        std::fs::remove_file(p.join("7.txt")).unwrap();
        assert!(espera(antes + 1) > antes);
        assert!(conta.load(Relaxed) < 1000);
        // Apagaram a pasta: diz isso e para sozinho.
        std::fs::remove_dir_all(p).unwrap();
        assert!(espera(1000) >= 1000);
        t.join().unwrap();
    }
}
