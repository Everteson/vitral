//! O que pesava enquanto ninguém olhava. Uma linha a cada 5 segundos: os totais, e os programas que mais pesavam, só pelo nome.
//! Um arquivo por dia. Cada nome é escrito uma vez por arquivo, e as linhas usam o número dele.
use std::{collections::{BTreeMap, HashMap}, fs, io::{Seek, SeekFrom, Write}, path::PathBuf, sync::{Mutex, OnceLock}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use crate::{config::Guardada, Resposta};
use super::{maquina::Olho, processos::Medidor};

pub const PASSO: i64 = 5;
const DIA: i64 = 86_400;
const NOME: u8 = 1;
const LINHA: u8 = 2;
/// Vem antes da linha a que pertence, e só quando há o que dizer.
const SENSOR: u8 = 3;
const MAIORES: usize = 20;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Linha { /** Segundos desde 1970. */ pub t: i64, /** Os três de 0 a 1000. */ pub cpu: u16, pub mem: u16, pub gpu: u16, /** KB por segundo. */ pub disco: u32, pub desce: u32, pub sobe: u32, /** Graus do processador e da placa de vídeo, e watts do processador. Zero é que não se sabe. */ pub sensores: (u8, u8, u16), /** Número do nome, processador (0 a 1000) e memória em MB. */ pub quem: Vec<(u16, u16, u16)> }

fn escrever_nome(b: &mut Vec<u8>, id: u16, nome: &str) { let mut n = nome.len().min(255); while !nome.is_char_boundary(n) { n -= 1 } b.push(NOME); b.extend(id.to_le_bytes()); b.push(n as u8); b.extend(&nome.as_bytes()[..n]) }
fn escrever(b: &mut Vec<u8>, l: &Linha) {
    let (c, g, w) = l.sensores;
    if l.sensores != (0, 0, 0) { b.extend([SENSOR, c, g]); b.extend(w.to_le_bytes()) }
    b.push(LINHA); b.extend(((l.t.rem_euclid(DIA)) as u32).to_le_bytes());
    for x in [l.cpu, l.mem, l.gpu] { b.extend(x.to_le_bytes()) }
    for x in [l.disco, l.desce, l.sobe] { b.extend(x.to_le_bytes()) }
    b.push(l.quem.len() as u8);
    for (i, c, m) in &l.quem { b.extend(i.to_le_bytes()); b.extend(c.to_le_bytes()); b.extend(m.to_le_bytes()) }
}
/// Lê até onde está inteiro, e diz até que byte foi: o PC pode ter desligado no meio de uma escrita.
fn ler(b: &[u8], dia: i64, nomes: &mut Vec<String>, mut cada: impl FnMut(Linha)) -> usize {
    let (mut i, u2, u4) = (0, |i: usize| u16::from_le_bytes([b[i], b[i + 1]]), |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]));
    // Um sensor sem a linha dele não conta como inteiro.
    let (mut sensores, mut certo) = ((0, 0, 0), 0);
    while i < b.len() {
        match b[i] {
            NOME if i + 4 <= b.len() && i + 4 + b[i + 3] as usize <= b.len() => {
                let (id, n) = (u2(i + 1) as usize, b[i + 3] as usize);
                if id != nomes.len() { break }
                nomes.push(String::from_utf8_lossy(&b[i + 4..i + 4 + n]).into_owned());
                i += 4 + n;
                certo = i;
            }
            SENSOR if i + 5 <= b.len() => { sensores = (b[i + 1], b[i + 2], u2(i + 3)); i += 5 }
            LINHA if i + 24 <= b.len() && i + 24 + b[i + 23] as usize * 6 <= b.len() => {
                let n = b[i + 23] as usize;
                let quem: Vec<_> = (0..n).map(|k| { let j = i + 24 + k * 6; (u2(j), u2(j + 2), u2(j + 4)) }).collect();
                if quem.iter().any(|q| q.0 as usize >= nomes.len()) { break }
                cada(Linha { t: dia * DIA + u4(i + 1) as i64, cpu: u2(i + 5), mem: u2(i + 7), gpu: u2(i + 9), disco: u4(i + 11), desce: u4(i + 15), sobe: u4(i + 19), sensores: std::mem::take(&mut sensores), quem });
                i += 24 + n * 6;
                certo = i;
            }
            _ => break,
        }
    }
    certo
}

// ---------- guardar ----------
static PASTA: OnceLock<PathBuf> = OnceLock::new();
fn arquivo(dia: i64) -> Option<PathBuf> { PASTA.get().map(|p| p.join(format!("{dia}.pulso"))) }
#[derive(Default)]
struct Caderno { dia: i64, nomes: HashMap<String, u16>, /** O que ainda não foi para o disco. */ falta: Vec<u8> }
static CADERNO: Mutex<Option<Caderno>> = Mutex::new(None);
fn agora() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

/// Disco cheio no meio da escrita: volta ao tamanho de antes, senão o pedaço estragaria o resto do dia.
fn acrescentar(a: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
    // Sem o modo de acrescentar do sistema, que não deixa voltar o tamanho.
    let mut f = fs::OpenOptions::new().create(true).write(true).truncate(false).open(a)?;
    let antes = f.seek(SeekFrom::End(0))?;
    f.write_all(b).inspect_err(|_| { let _ = f.set_len(antes); })
}
impl Caderno {
    /// Nada quando o arquivo existe mas não abriu agora: recomeçar os números dos nomes estragaria o que já está nele.
    fn do_dia(dia: i64) -> Option<Self> {
        let mut nomes = vec![];
        if let Some(a) = arquivo(dia) { match fs::read(&a) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return None, Err(_) => {} Ok(b) => { let ate = ler(&b, dia, &mut nomes, |_| {}); if ate < b.len() { let _ = fs::OpenOptions::new().write(true).open(&a).and_then(|f| f.set_len(ate as u64)); } } } }
        Some(Self { dia, nomes: nomes.into_iter().enumerate().map(|(i, n)| (n, i as u16)).collect(), falta: vec![] })
    }
    fn anotar(&mut self, mut l: Linha, quem: &[(String, u16, u16)]) {
        for (n, c, m) in quem {
            let id = match self.nomes.get(n) { Some(i) => *i, None => { let i = self.nomes.len(); if i >= u16::MAX as usize { continue } escrever_nome(&mut self.falta, i as u16, n); self.nomes.insert(n.clone(), i as u16); i as u16 } };
            l.quem.push((id, *c, *m));
        }
        escrever(&mut self.falta, &l);
    }
    fn guardar(&mut self) {
        if self.falta.is_empty() { return }
        let Some(a) = arquivo(self.dia) else { return };
        if let Some(p) = a.parent() { let _ = fs::create_dir_all(p); }
        match acrescentar(&a, &self.falta) { Ok(()) => self.falta.clear(), Err(e) => { eprintln!("histórico: {e}"); if self.falta.len() > 1 << 20 { if let Some(c) = Self::do_dia(self.dia) { *self = c } } } }
    }
}
/// Na saída do Vitral.
pub fn guardar() { if let Ok(mut c) = CADERNO.lock() { if let Some(c) = c.as_mut() { c.guardar() } } }
fn dias_guardados() -> Vec<(i64, PathBuf, u64)> {
    let mut v: Vec<_> = PASTA.get().and_then(|p| fs::read_dir(p).ok()).into_iter().flatten().flatten().filter_map(|f| { let p = f.path(); (p.extension()? == "pulso").then_some(())?; Some((p.file_stem()?.to_str()?.parse().ok()?, p, f.metadata().ok()?.len())) }).collect();
    v.sort();
    v
}
fn faxina(dias: u32) { let corte = agora() / DIA - dias.max(1) as i64; for (d, p, _) in dias_guardados() { if d <= corte { let _ = fs::remove_file(p); } } }

pub fn iniciar(app: AppHandle) {
    let Ok(p) = app.path().app_local_data_dir() else { return };
    let _ = PASTA.set(p.join("pulso"));
    thread::spawn(move || {
        let mut medidores: Option<(Medidor, Olho)> = None;
        let mut volta = 0u32;
        loop {
            // No compasso do relógio: as linhas caem sempre nos múltiplos de 5.
            let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            thread::sleep(Duration::from_millis(PASSO as u64 * 1000 - ms % (PASSO as u64 * 1000)));
            let c = app.state::<Guardada>().ler().pulso;
            super::servico::faxina();
            if !c.historico { if medidores.take().is_some() { guardar(); *CADERNO.lock().unwrap() = None } continue }
            let primeira = medidores.is_none();
            let (m, o) = medidores.get_or_insert_default();
            let ((pc, gpu), t) = (o.medir(), agora() / PASSO * PASSO);
            let (ums, grupos) = m.medir(&gpu, false);
            // A primeira leitura ainda não tem com o que comparar.
            if primeira { faxina(c.dias); continue }
            let mut soma = vec![(0f32, 0u64); grupos.len()];
            for u in &ums { soma[u.grupo].0 += u.cpu; soma[u.grupo].1 += u.mem }
            let quem = maiores(grupos.iter().map(|g| g.nome.clone()).zip(soma).collect());
            let mil = |x: f32| (x * 10.0).round().clamp(0.0, 1000.0) as u16;
            let kb = |x: f64| (x / 1024.0) as u32;
            let (g, w) = super::servico::sensores(c.sensores);
            let grau = |x: Option<f32>| x.map_or(0, |g| g.round().clamp(0.0, 255.0) as u8);
            let sensores = (grau(g), grau(pc.gpu.as_ref().and_then(|g| g.graus).map(|g| g as f32)), w.map_or(0, |w| w.round().clamp(0.0, 65535.0) as u16));
            let l = Linha { t, cpu: mil(pc.cpu), mem: (pc.mem * 1000 / pc.mem_total.max(1)) as u16, gpu: mil(pc.gpu.as_ref().map_or(0.0, |g| g.uso)), disco: kb(pc.discos.iter().map(|d| d.le + d.grava).sum()), desce: kb(pc.desce), sobe: kb(pc.sobe), sensores, quem: vec![] };
            let mut caderno = CADERNO.lock().unwrap();
            if caderno.as_ref().is_none_or(|x| x.dia != t / DIA) { if let Some(x) = caderno.as_mut() { x.guardar() } faxina(c.dias); *caderno = Caderno::do_dia(t / DIA) }
            let Some(x) = caderno.as_mut() else { continue };
            x.anotar(l, &quem);
            volta += 1;
            if volta % 12 == 0 { x.guardar() }
        }
    });
}
/// Os que mais usam o processador, e o que sobrar para os que mais ocupam memória.
fn maiores(mut v: Vec<(String, (f32, u64))>) -> Vec<(String, u16, u16)> {
    v.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    let mut resto = v.split_off(v.len().min(12));
    resto.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
    // Quem está parado e quase não ocupa memória não conta história nenhuma.
    v.into_iter().chain(resto).filter(|(_, (c, m))| *c >= 0.1 || *m > 100 << 20).take(MAIORES).map(|(n, (c, m))| (n, (c * 10.0).round().clamp(0.0, 1000.0) as u16, (m >> 20).min(65535) as u16)).collect()
}

// ---------- olhar ----------
fn entre(de: i64, ate: i64, mut cada: impl FnMut(&[String], Linha)) {
    // O que falta gravar vai antes, e a leitura é sempre do arquivo.
    guardar();
    for dia in de.div_euclid(DIA)..=ate.div_euclid(DIA) {
        let Some(b) = arquivo(dia).and_then(|a| fs::read(a).ok()) else { continue };
        let (mut nomes, mut linhas) = (vec![], vec![]);
        ler(&b, dia, &mut nomes, |l| if l.t >= de && l.t < ate { linhas.push(l) });
        for l in linhas { cada(&nomes, l) }
    }
}
/// Um ponto do gráfico: processador, memória e placa de vídeo de 0 a 100; disco e rede em KB por segundo; o maior uso do processador ali; graus do processador e da placa de vídeo, e watts do processador, nulos quando não se sabe.
pub type Ponto = [Option<f32>; 9];
pub fn grafico(de: i64, ate: i64, pontos: usize) -> Vec<Option<Ponto>> {
    let (n, passo) = (pontos.clamp(2, 2000), ((ate - de).max(1) as f64 / pontos.clamp(2, 2000) as f64).max(0.001));
    let mut v = vec![([0f64; 5], 0f32, 0u32, [(0f64, 0u32); 3]); n];
    entre(de, ate, |_, l| { let p = &mut v[(((l.t - de) as f64 / passo) as usize).min(n - 1)]; for (s, x) in p.0.iter_mut().zip([l.cpu as f64 / 10.0, l.mem as f64 / 10.0, l.gpu as f64 / 10.0, l.disco as f64, (l.desce + l.sobe) as f64]) { *s += x } p.1 = p.1.max(l.cpu as f32 / 10.0); p.2 += 1; let (c, g, w) = l.sensores; for (s, x) in p.3.iter_mut().zip([c as f64, g as f64, w as f64]) { if x > 0.0 { s.0 += x; s.1 += 1 } } });
    v.into_iter().map(|(s, m, q, e)| (q > 0).then(|| { let f = |i: usize| Some((s[i] / q as f64) as f32); let g = |i: usize| (e[i].1 > 0).then(|| (e[i].0 / e[i].1 as f64) as f32); [f(0), f(1), f(2), f(3), f(4), Some(m), g(0), g(1), g(2)] })).collect()
}
#[derive(Serialize, Debug)]
pub struct Programa { pub nome: String, /** De 0 a 100. */ pub cpu: f32, /** O maior uso no trecho. */ pub pico: f32, /** Em MB. */ pub mem: f32 }
/// Quem pesava neste trecho, na média dele.
pub fn trecho(de: i64, ate: i64) -> Vec<Programa> {
    let (mut v, mut q): (BTreeMap<String, (f64, u16, f64, u32)>, u32) = (BTreeMap::new(), 0);
    entre(de, ate, |nomes, l| { q += 1; for (i, c, m) in l.quem { let e = v.entry(nomes[i as usize].clone()).or_default(); e.0 += c as f64; e.1 = e.1.max(c); e.2 += m as f64; e.3 += 1 } });
    let mut v: Vec<Programa> = v.into_iter().map(|(nome, (c, p, m, n))| Programa { nome, cpu: (c / 10.0 / q.max(1) as f64) as f32, pico: p as f32 / 10.0, mem: (m / n as f64) as f32 }).collect();
    v.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    v.truncate(30);
    v
}
#[derive(Serialize)]
pub struct Guardado { pub dias: usize, pub bytes: u64, /** Segundos desde 1970. */ pub desde: Option<i64> }
pub fn guardado() -> Guardado { let v = dias_guardados(); Guardado { dias: v.len(), bytes: v.iter().map(|x| x.2).sum(), desde: v.first().map(|x| x.0 * DIA) } }
pub fn apagar() -> Resposta<()> {
    let mut c = CADERNO.lock().unwrap();
    for (_, p, _) in dias_guardados() { fs::remove_file(p).map_err(crate::texto)? }
    *c = None;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn escreve_e_le_igual() {
        let mut b = vec![];
        escrever_nome(&mut b, 0, "Chrome"); escrever_nome(&mut b, 1, "Código é ótimo");
        let l = Linha { t: 3 * DIA + 7205, cpu: 123, mem: 456, gpu: 1000, disco: 70_000, desce: 5, sobe: 6, sensores: (54, 51, 66), quem: vec![(1, 100, 2048), (0, 3, 65535)] };
        escrever(&mut b, &l);
        let inteiro = b.len();
        escrever(&mut b, &l);
        let (mut n, mut v) = (vec![], vec![]);
        // Cortado no meio da segunda: a primeira vale, e diz onde parou.
        assert_eq!(ler(&b[..b.len() - 3], 3, &mut n, |x| v.push(x)), inteiro);
        assert!(v == [l] && n == ["Chrome", "Código é ótimo"]);
        assert_eq!(ler(&[9, 9, 9], 0, &mut vec![], |_| panic!()), 0);
        // O nome comprido corta entre letras, nunca no meio de uma.
        let mut b = vec![]; escrever_nome(&mut b, 0, &"é".repeat(200)); let mut n = vec![]; ler(&b, 0, &mut n, |_| {}); assert_eq!(n[0], "é".repeat(127));
    }
    #[test] fn dia_inteiro_cabe_e_volta() {
        let d = std::env::temp_dir().join(format!("vitral-pulso-{}", std::process::id()));
        PASTA.set(d.clone()).unwrap();
        let dia = 20_000i64;
        let mut c = Caderno::do_dia(dia).unwrap();
        let quem: Vec<_> = (0..20).map(|i| (format!("Programa {i}"), 10 * i as u16, 100)).collect();
        for k in 0..DIA / PASSO { if (3600..7200).contains(&(k * PASSO)) { continue } c.anotar(Linha { t: dia * DIA + k * PASSO, cpu: 500, mem: 250, sensores: (if k < 60 { 50 } else { 0 }, 40, 0), ..Default::default() }, &quem); }
        c.guardar();
        let tam = guardado();
        assert!(tam.dias == 1 && tam.bytes * 30 < 100 << 20, "{} por dia", tam.bytes);
        let q = std::time::Instant::now();
        let g = grafico(dia * DIA, (dia + 1) * DIA, 24);
        println!("um dia: {} bytes, lido em {:?}", tam.bytes, q.elapsed());
        // A hora em que nada foi escrito é um buraco, e não zero.
        assert!(g[1].is_none() && g[0].unwrap()[..2] == [Some(50.0), Some(25.0)] && g[0].unwrap()[6..] == [Some(50.0), Some(40.0), None] && g[2].unwrap()[6..] == [None, Some(40.0), None] && g.iter().flatten().count() == 23);
        let t = trecho(dia * DIA, dia * DIA + 60);
        assert!(t[0].nome == "Programa 19" && t[0].cpu == 19.0 && t[0].mem == 100.0 && t.len() == 20);
        // Reabrir no mesmo dia continua com os mesmos números.
        assert_eq!(Caderno::do_dia(dia).unwrap().nomes.len(), 20);
        apagar().unwrap(); assert_eq!(guardado().dias, 0);
        let x = d.join("x"); acrescentar(&x, b"ab").unwrap(); acrescentar(&x, b"cd").unwrap(); assert_eq!(fs::read(&x).unwrap(), b"abcd");
        fs::remove_dir_all(d).unwrap();
    }
    #[test] fn escolhe_os_que_pesam() {
        let mut v: Vec<_> = (0..40).map(|i| (format!("p{i}"), (0.0, (i as u64) << 20))).collect();
        v.push(("gordo".into(), (0.0, 5 << 30))); v.push(("agitado".into(), (30.0, 1 << 20)));
        let m = maiores(v);
        assert_eq!(m.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["agitado", "gordo"]);
    }
}
