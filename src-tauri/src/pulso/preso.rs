//! Quem está usando um arquivo ou uma pasta. O próprio Windows responde, pasta também, e sem administrador.
use std::{collections::BTreeMap, path::{Path, PathBuf}, time::{Duration, Instant}};
use serde::Serialize;
use super::{acordo::{Pedido, Volta}, cru::de_um, processos, servico};

#[derive(Serialize, Debug)]
pub struct Quem { pub pid: u32, pub criado: i64, pub nome: String, pub exe: String, /** Até alguns dos arquivos que ele tem abertos ali. */ pub arquivos: Vec<String>, pub quantos: usize }
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Achado { pub caminho: String, pub quem: Vec<Quem>, pub olhados: usize, /** Parou antes do fim: a pasta é grande. */ pub parcial: bool, /** O que nem o modo administrador deixou olhar, ou faltou ele. */ pub sem_acesso: usize }

pub fn ler(caminho: &str) -> Result<Achado, String> {
    let raiz = PathBuf::from(caminho.trim().trim_matches('"'));
    if !raiz.is_absolute() { return Err("Escreva o caminho inteiro, como C:\\pasta\\arquivo.txt.".into()) }
    let m = std::fs::symlink_metadata(&raiz).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "Não achei esse arquivo ou pasta.".to_string() } else { format!("Não deu para olhar: {e}") })?;
    let (mut quem, mut fila, mut olhados, mut parcial, comeco): (BTreeMap<u32, (Vec<String>, usize)>, Vec<PathBuf>, usize, bool, Instant) = (BTreeMap::new(), vec![], 0, false, Instant::now());
    let mut anotar = |p: &Path, v: Vec<u32>| for x in v { let e = quem.entry(x).or_default(); e.1 += 1; if e.0.len() < 5 { e.0.push(p.to_string_lossy().into_owned()) } };
    let (mut negados, mut fechadas) = (vec![], 0usize);
    let negou = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;
    let mut olhar = |p: &Path| match de_um(p) { Ok(v) => anotar(p, v), Err(e) if negou(&e) => negados.push(p.to_string_lossy().into_owned()), Err(_) => {} };
    olhar(&raiz);
    if m.is_dir() { fila.push(raiz.clone()) }
    'tudo: while let Some(d) = fila.pop() {
        let dentro = match std::fs::read_dir(&d) { Ok(x) => x, Err(e) => { if negou(&e) { fechadas += 1 } continue } };
        for x in dentro.flatten() {
            if olhados >= 60_000 || comeco.elapsed() > Duration::from_secs(8) { parcial = true; break 'tudo }
            olhados += 1;
            let p = x.path();
            olhar(&p);
            // Atalho de pasta pode dar a volta para sempre.
            if x.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()) { fila.push(p) }
        }
    }
    // O que a pessoa não abre, o serviço olha: só estes caminhos, um por um, e só responde os números.
    let mut resto = &negados[..];
    let (mut sem_acesso, pedindo) = (fechadas, Instant::now());
    while !resto.is_empty() {
        // Cada um leva uns 30 ms: de poucos em poucos, para o serviço não ficar mudo, e com um limite no total.
        if pedindo.elapsed() > Duration::from_secs(12) { sem_acesso += resto.len(); parcial = true; break }
        let mut bytes = 0;
        let n = resto.iter().take(20).take_while(|p| { bytes += p.len() * 2 + 8; bytes < 40_000 }).count().max(1);
        let (agora, depois) = resto.split_at(n);
        resto = depois;
        match servico::pedir_se_novo(&Pedido::Preso { caminhos: agora.to_vec() }) { Some(Volta::Presos(v)) if v.len() == n => for (p, v) in agora.iter().zip(v) { match v { Some(v) => anotar(Path::new(p), v), None => sem_acesso += 1 } }, _ => { sem_acesso += n + resto.len(); break } }
    }
    let vivos = processos::todos();
    let quem = quem.into_iter().filter_map(|(pid, (arquivos, quantos))| { let p = vivos.iter().find(|p| p.pid == pid)?; Some(Quem { pid, criado: p.criado, nome: p.nome.clone(), exe: processos::exe_de(pid).unwrap_or_default(), arquivos, quantos }) }).collect();
    Ok(Achado { caminho: raiz.to_string_lossy().into_owned(), quem, olhados, parcial, sem_acesso })
}

#[cfg(test)]
mod testes {
    use std::{io::Write, process::{Command, Stdio}};
    /// `OLHAR=caminho cargo test olha_de_verdade -- --ignored --nocapture`
    #[test] #[ignore] fn olha_de_verdade() { let a = super::ler(&std::env::var("OLHAR").unwrap()).unwrap(); println!("olhados {} sem acesso {}", a.olhados, a.sem_acesso); for q in a.quem { println!("{} {} {} {:?}", q.pid, q.nome, q.exe, q.arquivos.first()) } }
    #[test] fn acha_quem_prende_arquivo_e_pasta() {
        let d = std::env::temp_dir().join(format!("vitral-preso-{}", std::process::id()));
        std::fs::create_dir_all(d.join("dentro")).unwrap();
        let a = d.join("dentro").join("preso.txt");
        std::fs::File::create(&a).unwrap().write_all(b"oi").unwrap();
        // Segura o arquivo aberto até a entrada fechar.
        let mut c = Command::new("powershell").args(["-NoProfile", "-Command", &format!("$f=[IO.File]::Open('{}','Open','Read','None'); 'pronto'; [Console]::In.ReadLine(); $f.Close()", a.display())]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut l = String::new(); std::io::BufRead::read_line(&mut std::io::BufReader::new(c.stdout.as_mut().unwrap()), &mut l).unwrap();
        let (um, pasta) = (super::ler(&a.to_string_lossy()), super::ler(&d.to_string_lossy()));
        drop(c.stdin.take()); let id = c.id(); let _ = c.wait();
        let (um, pasta) = (um.unwrap(), pasta.unwrap());
        assert!(um.quem.iter().any(|q| q.pid == id), "{um:?}");
        assert!(pasta.quem.iter().any(|q| q.pid == id && q.arquivos.iter().any(|x| x.ends_with("preso.txt"))) && !pasta.parcial, "{pasta:?}");
        assert!(super::ler(&a.to_string_lossy()).unwrap().quem.iter().all(|q| q.pid != id));
        assert!(super::ler("preso.txt").is_err() && super::ler("C:\\nao-existe-mesmo-123").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
