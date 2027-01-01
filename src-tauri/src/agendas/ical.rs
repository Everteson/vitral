//! Lê o iCal (RFC 5545) que o Google Agenda e os outros publicam, e diz o que acontece entre dois dias, já no horário deste PC.
//! Cuida das repetições, das exceções delas, dos fusos e dos convites que a pessoa recusou.
use std::{collections::{BTreeMap, HashMap, HashSet}, rc::Rc};
use jiff::{civil::{Date, DateTime, Time}, tz::{Offset, TimeZone}, SignedDuration, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Evento {
    /// AAAA-MM-DD
    pub dia: String,
    /// HH:MM, ou vazio para o dia todo.
    pub hora: String,
    /// O último dia em que ele ainda acontece.
    pub ate_dia: String,
    /// HH:MM, "24:00" para quem acaba à meia-noite, ou vazio para o dia todo.
    pub ate_hora: String,
    pub texto: String, pub local: String,
}
pub struct Lida { pub nome: String, pub eventos: Vec<Evento> }

// ---------- as linhas ----------
struct Linha { nome: String, extras: Vec<(String, String)>, valor: String }
impl Linha { fn extra(&self, n: &str) -> Option<&str> { self.extras.iter().find(|e| e.0 == n).map(|e| e.1.as_str()) } }
#[derive(Default)]
struct Bloco { nome: String, linhas: Vec<Linha>, dentro: Vec<Bloco> }
impl Bloco {
    fn um(&self, n: &str) -> Option<&Linha> { self.linhas.iter().find(|l| l.nome == n) }
    fn todos<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Linha> { self.linhas.iter().filter(move |l| l.nome == n) }
    fn texto(&self, n: &str) -> String { self.um(n).map(|l| limpar(&l.valor)).unwrap_or_default() }
}
/// Uma linha comprida continua na de baixo, que começa com espaço. Pode partir até uma letra acentuada ao meio, por isso é nos bytes.
fn linhas(b: &[u8]) -> Vec<Linha> {
    let mut v: Vec<Vec<u8>> = vec![];
    for l in b.split(|c| *c == b'\n') {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        match (l.first(), v.last_mut()) { (Some(b' ' | b'\t'), Some(u)) => u.extend_from_slice(&l[1..]), _ => v.push(l.to_vec()) }
    }
    v.iter().filter_map(|l| linha(&String::from_utf8_lossy(l))).collect()
}
/// NOME;EXTRA=valor;OUTRO="com: dois pontos":valor
fn linha(l: &str) -> Option<Linha> {
    let (mut partes, mut agora, mut aspas, mut valor) = (vec![], String::new(), false, None);
    for (i, c) in l.char_indices() { match c { '"' => aspas = !aspas, ';' if !aspas => partes.push(std::mem::take(&mut agora)), ':' if !aspas => { valor = Some(l[i + 1..].to_string()); break } c => agora.push(c) } }
    partes.push(agora);
    let mut p = partes.into_iter();
    Some(Linha { nome: p.next()?.trim_start_matches('\u{feff}').to_uppercase(), extras: p.filter_map(|x| { let (a, b) = x.split_once('=')?; Some((a.to_uppercase(), b.to_string())) }).collect(), valor: valor? })
}
fn limpar(t: &str) -> String {
    let (mut s, mut c) = (String::new(), t.chars());
    while let Some(x) = c.next() { if x != '\\' { s.push(x); continue } match c.next() { Some('n' | 'N') => s.push(' '), Some(y) => s.push(y), None => {} } }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn blocos(v: Vec<Linha>) -> Option<Bloco> {
    let mut pilha: Vec<Bloco> = vec![];
    for l in v {
        match l.nome.as_str() {
            "BEGIN" => pilha.push(Bloco { nome: l.valor.trim().to_uppercase(), ..Default::default() }),
            "END" => { let b = pilha.pop()?; match pilha.last_mut() { Some(p) => p.dentro.push(b), None if b.nome == "VCALENDAR" => return Some(b), None => {} } }
            _ => if let Some(p) = pilha.last_mut() { p.linhas.push(l) },
        }
    }
    None
}

// ---------- os fusos ----------
/// O Google usa os nomes do mundo todo, como America/Sao_Paulo. Outros inventam o nome e mandam as regras junto.
#[derive(Clone)]
enum Fuso { Nome(TimeZone), Regras(Rc<Vec<(DateTime, Offset)>>) }
impl Fuso {
    fn instante(&self, d: DateTime) -> Option<Timestamp> {
        match self {
            Fuso::Nome(t) => t.to_timestamp(d).ok(),
            Fuso::Regras(v) => { let o = v.iter().rev().find(|x| x.0 <= d).or(v.first())?.1; TimeZone::fixed(o).to_timestamp(d).ok() }
        }
    }
}
/// "-0300" ou "+053000".
fn diferenca(t: &str) -> Option<Offset> {
    let t = t.trim(); let (sinal, n) = (if t.starts_with('-') { -1 } else { 1 }, t.trim_start_matches(['+', '-']));
    let p = |i: usize| n.get(i..i + 2).and_then(|x| x.parse::<i32>().ok());
    Offset::from_seconds(sinal * (p(0)? * 3600 + p(2)? * 60 + p(4).unwrap_or(0))).ok()
}
fn regras(b: &Bloco, fim: Date) -> Option<Fuso> {
    let mut v = vec![];
    for s in &b.dentro {
        let (Some(de), Some(para)) = (s.um("DTSTART").and_then(|l| data_hora(&l.valor)), s.um("TZOFFSETTO").and_then(|l| diferenca(&l.valor))) else { continue };
        v.push((de, para));
        for r in s.todos("RRULE").filter_map(|l| Regra::ler(&l.valor)) { let ate = r.ate.clone(); r.expandir(de, fim, |d| ate.as_deref().and_then(data_hora).is_some_and(|a| d > a), |d| v.push((d, para))) }
    }
    v.sort_by_key(|x| x.0);
    (!v.is_empty()).then(|| Fuso::Regras(Rc::new(v)))
}

// ---------- as datas ----------
#[derive(Clone)]
enum Quando { Dia(Date), Hora(DateTime, Fuso) }
#[derive(PartialEq, Eq, Hash, Clone, Copy, PartialOrd, Ord)]
enum Chave { Dia(Date), Hora(Timestamp) }
impl Quando {
    fn chave(&self) -> Option<Chave> { Some(match self { Quando::Dia(d) => Chave::Dia(*d), Quando::Hora(d, f) => Chave::Hora(f.instante(*d)?) }) }
}
fn data(t: &str) -> Option<Date> { let n = |a, b| t.get(a..b).and_then(|x: &str| x.parse::<i16>().ok()); Date::new(n(0, 4)?, n(4, 6)? as i8, n(6, 8)? as i8).ok() }
fn data_hora(t: &str) -> Option<DateTime> {
    let t = t.trim(); let d = data(t)?;
    if t.len() == 8 { return Some(d.to_datetime(Time::midnight())) }
    let n = |a: usize| t.get(a..a + 2).and_then(|x| x.parse::<i8>().ok());
    // O segundo 60 existe no padrão e não existe no relógio.
    Some(d.to_datetime(Time::new(n(9)?, n(11)?, n(13).unwrap_or(0).min(59), 0).ok()?))
}
struct Fusos<'a> { achados: HashMap<String, Fuso>, aqui: &'a TimeZone }
impl Fusos<'_> {
    fn quando(&self, valor: &str, l: &Linha) -> Option<Quando> {
        let v = valor.trim();
        if v.len() == 8 { return data(v).map(Quando::Dia) }
        let d = data_hora(v)?;
        if v.ends_with('Z') { return Some(Quando::Hora(d, Fuso::Nome(TimeZone::UTC))) }
        let f = l.extra("TZID").and_then(|n| TimeZone::get(n.trim_start_matches('/')).ok().map(Fuso::Nome).or_else(|| self.achados.get(n).cloned()));
        Some(Quando::Hora(d, f.unwrap_or_else(|| Fuso::Nome(self.aqui.clone()))))
    }
    /// EXDATE e RDATE trazem várias, separadas por vírgula. RDATE pode vir com a duração junto, que aqui não conta.
    fn varias(&self, b: &Bloco, nome: &str) -> Vec<Quando> { b.todos(nome).flat_map(|l| l.valor.split(',').filter_map(|v| self.quando(v.split('/').next()?, l)).collect::<Vec<_>>()).collect() }
}
/// "P1DT2H30M", "PT45M", "P2W". Em segundos.
fn duracao(t: &str) -> Option<i64> {
    let (mut soma, mut n) = (0, String::new());
    for c in t.trim().trim_start_matches(['+', 'P']).chars() { match c { '0'..='9' => n.push(c), 'T' => {} _ => { soma += std::mem::take(&mut n).parse::<i64>().ok()?.min(1_000_000) * match c { 'W' => 604_800, 'D' => 86_400, 'H' => 3600, 'M' => 60, 'S' => 1, _ => return None } } } }
    Some(soma)
}

// ---------- as repetições ----------
#[derive(PartialEq, Clone, Copy, Debug)]
enum Passo { Dia, Semana, Mes, Ano }
#[derive(Debug)]
struct Regra { passo: Passo, cada: i64, ate: Option<String>, vezes: Option<u32>, /** Qual no mês (0 é todo), e o dia da semana com domingo zero. */ dias: Vec<(i32, i8)>, dias_mes: Vec<i32>, meses: Vec<i32>, posicoes: Vec<i32>, primeiro: i8 }
fn dia_da_semana(t: &str) -> Option<i8> { ["SU", "MO", "TU", "WE", "TH", "FR", "SA"].iter().position(|d| *d == t).map(|n| n as i8) }
fn semana(d: Date) -> i8 { d.weekday().to_sunday_zero_offset() }
impl Regra {
    /// O que ela pede e não sabemos fazer devolve nada: melhor mostrar só a primeira vez do que dias errados.
    fn ler(t: &str) -> Option<Self> {
        let mut r = Self { passo: Passo::Dia, cada: 1, ate: None, vezes: None, dias: vec![], dias_mes: vec![], meses: vec![], posicoes: vec![], primeiro: 1 };
        let (t, mut tem) = (t.trim().to_uppercase(), false);
        for p in t.split(';').filter(|p| !p.is_empty()) {
            let (n, v) = p.split_once('=')?;
            let numeros = || v.split(',').map(|x| x.trim().parse::<i32>().ok()).collect::<Option<Vec<_>>>();
            match n {
                "FREQ" => { tem = true; r.passo = match v { "DAILY" => Passo::Dia, "WEEKLY" => Passo::Semana, "MONTHLY" => Passo::Mes, "YEARLY" => Passo::Ano, _ => return None } }
                "INTERVAL" => r.cada = v.parse::<i64>().ok()?.clamp(1, 10_000),
                "UNTIL" => { data_hora(v)?; r.ate = Some(v.into()) }
                "COUNT" => r.vezes = Some(v.parse().ok()?),
                "BYDAY" => for d in v.split(',') { let d = d.trim(); let corte = d.len().checked_sub(2)?; r.dias.push((match d.get(..corte)? { "" => 0, o => o.parse().ok()? }, dia_da_semana(d.get(corte..)?)?)) },
                "BYMONTHDAY" => r.dias_mes = numeros()?,
                "BYMONTH" => r.meses = numeros()?,
                "BYSETPOS" => r.posicoes = numeros()?,
                "WKST" => r.primeiro = dia_da_semana(v)?,
                // Repetem a hora do começo.
                "BYHOUR" | "BYMINUTE" | "BYSECOND" if !v.contains(',') => {}
                _ => return None,
            }
        }
        tem.then_some(r)
    }
    fn no_mes(&self, d: Date) -> bool { self.meses.is_empty() || self.meses.contains(&(d.month() as i32)) }
    fn no_dia(&self, d: Date) -> bool { self.dias_mes.is_empty() || self.dias_mes.iter().any(|x| *x == d.day() as i32 || *x == d.day() as i32 - d.days_in_month() as i32 - 1) }
    /// `n` é a posição do dia no mês ou no ano, e `de` quantos dias ele tem.
    fn na_semana(&self, d: Date, n: i32, de: i32) -> bool { self.dias.is_empty() || self.dias.iter().any(|(o, s)| *s == semana(d) && (*o == 0 || *o == (n - 1) / 7 + 1 || *o == -((de - n) / 7 + 1))) }
    /// O começo do período de número `n` e os dias que valem nele.
    fn periodo(&self, de: Date, n: i64) -> Option<(Date, Vec<Date>)> {
        let n = n * self.cada;
        let mes = |p: Date| (0..p.days_in_month()).filter_map(|i| p.checked_add((i as i64).days()).ok()).filter(|d| self.no_dia(*d) && self.na_semana(*d, d.day() as i32, d.days_in_month() as i32) && (!self.dias.is_empty() || !self.dias_mes.is_empty() || d.day() == de.day())).collect::<Vec<_>>();
        let (comeco, mut v) = match self.passo {
            Passo::Dia => { let d = de.checked_add(n.days()).ok()?; (d, if self.no_mes(d) && self.no_dia(d) && (self.dias.is_empty() || self.dias.iter().any(|x| x.1 == semana(d))) { vec![d] } else { vec![] }) }
            Passo::Semana => {
                let c = de.checked_sub(((semana(de) - self.primeiro + 7) as i64 % 7).days()).ok()?.checked_add((n * 7).days()).ok()?;
                (c, (0..7i64).filter_map(|i| c.checked_add(i.days()).ok()).filter(|d| self.no_mes(*d) && self.no_dia(*d) && if self.dias.is_empty() { semana(*d) == semana(de) } else { self.dias.iter().any(|x| x.1 == semana(*d)) }).collect())
            }
            Passo::Mes => { let p = de.first_of_month().checked_add(n.months()).ok()?; (p, if self.no_mes(p) { mes(p) } else { vec![] }) }
            Passo::Ano => {
                let p = Date::new(i16::try_from(de.year() as i64 + n).ok()?, 1, 1).ok()?;
                let todo = || (0..p.days_in_year() as i64).filter_map(|i| Some((i as i32 + 1, p.checked_add(i.days()).ok()?)));
                (p, if self.meses.is_empty() && self.dias_mes.is_empty() && !self.dias.is_empty() { todo().filter(|(n, d)| self.na_semana(*d, *n, p.days_in_year() as i32)).map(|x| x.1).collect() }
                    else { (1..=12).filter(|m| if self.meses.is_empty() { !self.dias_mes.is_empty() || *m == de.month() } else { self.meses.contains(&(*m as i32)) }).filter_map(|m| Date::new(p.year(), m, 1).ok()).flat_map(mes).collect() })
            }
        };
        if !self.posicoes.is_empty() { let q = v.len() as i32; v = (1..=q).filter(|i| self.posicoes.iter().any(|p| p == i || *p == i - q - 1)).map(|i| v[i as usize - 1]).collect() }
        Some((comeco, v))
    }
    /// Cada vez, na ordem, até o dia `fim`.
    fn expandir(&self, de: DateTime, fim: Date, acabou: impl Fn(DateTime) -> bool, mut achou: impl FnMut(DateTime)) {
        let mut foram = 0;
        for n in 0.. {
            let Some((comeco, v)) = self.periodo(de.date(), n) else { return };
            if comeco > fim { return }
            for d in v.into_iter().filter(|d| *d >= de.date()) {
                let d = d.to_datetime(de.time());
                if d.date() > fim || acabou(d) || self.vezes.is_some_and(|v| foram >= v) { return }
                foram += 1; achou(d);
            }
            if self.vezes.is_some_and(|v| foram >= v) { return }
        }
    }
}

// ---------- os eventos ----------
/// O que acontece de `de` até `ate`. `eu` é o e-mail do dono, para deixar de fora o que ele recusou.
pub fn ler(b: &[u8], de: Date, ate: Date, aqui: &TimeZone, eu: &str) -> Option<Lida> {
    let c = blocos(linhas(b))?;
    let achados = c.dentro.iter().filter(|b| b.nome == "VTIMEZONE").filter_map(|b| Some((b.um("TZID")?.valor.clone(), regras(b, ate)?))).collect();
    let fusos = Fusos { achados, aqui };
    let todos: Vec<&Bloco> = c.dentro.iter().filter(|b| b.nome == "VEVENT").collect();
    // Uma vez que foi mudada vem como evento à parte, e sai da fila das repetidas.
    let mudadas: HashSet<(&str, Chave)> = todos.iter().filter_map(|b| { let l = b.um("RECURRENCE-ID")?; Some((b.um("UID")?.valor.as_str(), fusos.quando(&l.valor, l)?.chave()?)) }).collect();
    let mut eventos = vec![];
    for b in &todos {
        if b.um("STATUS").is_some_and(|l| l.valor.eq_ignore_ascii_case("CANCELLED")) || recusou(b, eu) { continue }
        let Some((l, inicio)) = b.um("DTSTART").and_then(|l| Some((l, fusos.quando(&l.valor, l)?))) else { continue };
        let _ = l;
        let Some(dura) = quanto_dura(b, &inicio, &fusos) else { continue };
        let mut vezes: BTreeMap<Chave, Quando> = BTreeMap::new();
        let mut por = |q: Quando| { if let Some(c) = q.chave() { vezes.insert(c, q); } };
        let solta = b.um("RECURRENCE-ID").is_some();
        por(inicio.clone());
        if !solta {
            for r in b.todos("RRULE").filter_map(|l| Regra::ler(&l.valor)) {
                let (d, fuso) = match &inicio { Quando::Dia(d) => (d.to_datetime(Time::midnight()), None), Quando::Hora(d, f) => (*d, Some(f.clone())) };
                // O fim vale inclusive. Com Z ele é no horário de Londres; só com o dia, vale o dia inteiro.
                let ultima = r.ate.as_deref().and_then(|a| Some((a.len() == 8, a.ends_with('Z'), data_hora(a)?)));
                let acabou = |d: DateTime| match (&ultima, &fuso) {
                    (None, _) => false,
                    (Some((true, _, a)), _) | (Some((_, _, a)), None) => d.date() > a.date(),
                    (Some((_, true, a)), Some(f)) => f.instante(d).zip(TimeZone::UTC.to_timestamp(*a).ok()).is_some_and(|(d, a)| d > a),
                    (Some((_, _, a)), _) => d > *a,
                };
                // Um dia a mais: lá pode já ser amanhã, e aqui ainda hoje.
                r.expandir(d, ate.tomorrow().unwrap_or(ate), acabou, |d| por(match &fuso { None => Quando::Dia(d.date()), Some(f) => Quando::Hora(d, f.clone()) }));
            }
            fusos.varias(b, "RDATE").into_iter().for_each(&mut por);
            for q in fusos.varias(b, "EXDATE") { if let Some(c) = q.chave() { vezes.remove(&c); } }
            if let Some(u) = b.um("UID") { vezes.retain(|c, _| !mudadas.contains(&(u.valor.as_str(), *c))) }
        }
        let (texto, local) = (Some(b.texto("SUMMARY")).filter(|t| !t.is_empty()).unwrap_or_else(|| "(sem título)".into()), b.texto("LOCATION"));
        for c in vezes.keys() {
            let Some((d, hora, ad, ah)) = aqui_no_pc(*c, dura, aqui) else { continue };
            if d <= ate && ad >= de { eventos.push(Evento { dia: d.to_string(), hora, ate_dia: ad.to_string(), ate_hora: ah, texto: texto.clone(), local: local.clone() }) }
        }
    }
    eventos.sort_by(|a, b| (&a.dia, &a.hora, &a.texto).cmp(&(&b.dia, &b.hora, &b.texto)));
    Some(Lida { nome: c.texto("X-WR-CALNAME"), eventos })
}
fn recusou(b: &Bloco, eu: &str) -> bool { !eu.is_empty() && b.todos("ATTENDEE").any(|l| l.extra("PARTSTAT").is_some_and(|p| p.eq_ignore_ascii_case("DECLINED")) && l.valor.get(7..).is_some_and(|e| e.eq_ignore_ascii_case(eu)) && l.valor[..7].eq_ignore_ascii_case("mailto:")) }
/// Em dias para o dia todo, em segundos para os outros.
fn quanto_dura(b: &Bloco, inicio: &Quando, fusos: &Fusos) -> Option<i64> {
    let fim = b.um("DTEND").and_then(|l| fusos.quando(&l.valor, l)?.chave());
    let dura = b.um("DURATION").and_then(|l| duracao(&l.valor));
    Some(match (inicio.chave()?, fim) {
        (Chave::Dia(a), Some(Chave::Dia(z))) => z.duration_since(a).as_hours() / 24,
        (Chave::Dia(_), _) => dura.unwrap_or(0) / 86_400,
        (Chave::Hora(a), Some(Chave::Hora(z))) => z.duration_since(a).as_secs(),
        _ => dura.unwrap_or(0),
    // Dez anos já é sem fim.
    }.clamp(0, 3650 * 86_400))
}
fn aqui_no_pc(c: Chave, dura: i64, aqui: &TimeZone) -> Option<(Date, String, Date, String)> {
    let hm = |t: Time| format!("{:02}:{:02}", t.hour(), t.minute());
    Some(match c {
        Chave::Dia(d) => (d, String::new(), d.checked_add((dura.clamp(1, 3650) - 1).days()).ok()?, String::new()),
        Chave::Hora(t) => {
            let (a, z) = (aqui.to_datetime(t), aqui.to_datetime(t.checked_add(SignedDuration::from_secs(dura)).ok()?));
            if z.time() == Time::midnight() && z.date() > a.date() { (a.date(), hm(a.time()), z.date().yesterday().ok()?, "24:00".into()) } else { (a.date(), hm(a.time()), z.date(), hm(z.time())) }
        }
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    fn sp() -> TimeZone { TimeZone::get("America/Sao_Paulo").unwrap() }
    fn dia(t: &str) -> Date { data(t).unwrap() }
    fn vezes(regra: &str, de: &str, a: &str, z: &str) -> Vec<String> {
        let t = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART;TZID=America/Sao_Paulo:{de}\r\nRRULE:{regra}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        ler(t.as_bytes(), dia(a), dia(z), &sp(), "").unwrap().eventos.into_iter().map(|e| format!("{} {}", e.dia, e.hora)).collect()
    }
    fn so(c: &str, a: &str, z: &str, aqui: &TimeZone) -> Vec<Evento> { ler(format!("BEGIN:VCALENDAR\nX-WR-CALNAME:Casa\\, praia\n{c}\nEND:VCALENDAR").as_bytes(), dia(a), dia(z), aqui, "eu@x.com").unwrap().eventos }
    #[test] fn repete() {
        for (r, de, certo) in [
            ("FREQ=WEEKLY;BYDAY=MO,WE", "20270104T090000", &["2027-01-04", "2027-01-06", "2027-01-11", "2027-01-13"][..]),
            ("FREQ=MONTHLY;BYDAY=-1FR", "20270129T090000", &["2027-01-29", "2027-02-26", "2027-03-26"]),
            ("FREQ=MONTHLY;BYMONTHDAY=31", "20270131T090000", &["2027-01-31", "2027-03-31", "2027-05-31"]),
            ("FREQ=YEARLY", "20240229T090000", &["2028-02-29", "2032-02-29"]),
            ("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "20270129T090000", &["2027-01-29", "2027-02-26", "2027-03-31"]),
            ("FREQ=WEEKLY;INTERVAL=2;WKST=SU;BYDAY=SU,MO", "20270104T090000", &["2027-01-04", "2027-01-17", "2027-01-18", "2027-01-31"]),
        ] { let v = vezes(r, de, "20270101", "20330101"); assert_eq!(v[..certo.len()], certo.iter().map(|d| format!("{d} 09:00")).collect::<Vec<_>>(), "{r}") }
        assert_eq!(vezes("FREQ=DAILY;COUNT=3", "20261230T090000", "20270101", "20280101"), ["2027-01-01 09:00"], "conta as de antes");
        assert_eq!(vezes("FREQ=DAILY;UNTIL=20270103T120000Z", "20270101T090000", "20270101", "20280101").len(), 3, "até a hora certa, inclusive");
        assert_eq!(vezes("FREQ=DAILY;UNTIL=20270103T115959Z", "20270101T090000", "20270101", "20280101").len(), 2);
        assert_eq!(vezes("FREQ=YEARLY;BYWEEKNO=20", "20270101T090000", "20270101", "20280101").len(), 1, "a que não sabemos mostra a primeira");
        assert!(vezes("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "20270101T090000", "20270102", "20280101").is_empty());
    }
    #[test] fn excecoes_e_convites() {
        let t = "BEGIN:VEVENT\nUID:a\nDTSTART;TZID=America/Sao_Paulo:20270104T090000\nDTEND;TZID=America/Sao_Paulo:20270104T100000\nRRULE:FREQ=WEEKLY;COUNT=5\nEXDATE;TZID=America/Sao_Paulo:20270111T090000\nSUMMARY:Aula\\; de vio\n  lão\nBEGIN:VALARM\nSUMMARY:não é este\nEND:VALARM\nEND:VEVENT
BEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20270118T120000Z\nDTSTART:20270119T180000Z\nDTEND:20270119T190000Z\nSUMMARY:Aula mudada\nEND:VEVENT
BEGIN:VEVENT\nUID:a\nRECURRENCE-ID;TZID=America/Sao_Paulo:20270125T090000\nDTSTART;TZID=America/Sao_Paulo:20270125T090000\nSTATUS:CANCELLED\nEND:VEVENT
BEGIN:VEVENT\nUID:b\nDTSTART:20270105T120000Z\nATTENDEE;CN=\"Eu: eu\";PARTSTAT=DECLINED:mailto:Eu@x.com\nSUMMARY:Recusei\nEND:VEVENT
BEGIN:VEVENT\nUID:c\nDTSTART:20270106T120000Z\nDURATION:PT1H30M\nATTENDEE;PARTSTAT=DECLINED:mailto:outro@x.com\nLOCATION:Rua A\\, 10\nEND:VEVENT";
        let v = so(t, "20270101", "20270301", &sp());
        assert_eq!(v.iter().map(|e| format!("{} {}-{} {}", e.dia, e.hora, e.ate_hora, e.texto)).collect::<Vec<_>>(), ["2027-01-04 09:00-10:00 Aula; de vio lão", "2027-01-06 09:00-10:30 (sem título)", "2027-01-19 15:00-16:00 Aula mudada", "2027-02-01 09:00-10:00 Aula; de vio lão"]);
        assert_eq!(v[1].local, "Rua A, 10");
    }
    #[test] fn o_dia_todo_a_meia_noite_e_os_fusos() {
        let um = |t: &str, aqui: &TimeZone| { let v = so(&format!("BEGIN:VEVENT\nUID:a\n{t}\nEND:VEVENT"), "20270101", "20271231", aqui); let e = &v[0]; format!("{} {} {} {}", e.dia, e.hora, e.ate_dia, e.ate_hora) };
        assert_eq!(um("DTSTART;VALUE=DATE:20270210\nDTEND;VALUE=DATE:20270213", &sp()), "2027-02-10  2027-02-12 ");
        assert_eq!(um("DTSTART;VALUE=DATE:20270210", &sp()), "2027-02-10  2027-02-10 ");
        assert_eq!(um("DTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270103", &sp()), "2026-12-30  2027-01-02 ", "começou antes");
        assert_eq!(um("DTSTART:20270211T010000Z\nDTEND:20270211T030000Z", &sp()), "2027-02-10 22:00 2027-02-10 24:00");
        assert_eq!(um("DTSTART:20270211T010000Z\nDTEND:20270211T050000Z", &sp()), "2027-02-10 22:00 2027-02-11 02:00");
        // Nova York no verão dela está a uma hora daqui, e no inverno a duas.
        assert_eq!(um("DTSTART;TZID=America/New_York:20270115T090000", &sp()), "2027-01-15 11:00 2027-01-15 11:00");
        assert_eq!(um("DTSTART;TZID=America/New_York:20270715T090000", &sp()), "2027-07-15 10:00 2027-07-15 10:00");
        // Nome inventado, com as regras junto.
        let inventado = "BEGIN:VTIMEZONE\nTZID:Escritório\nBEGIN:STANDARD\nDTSTART:16011104T020000\nRRULE:FREQ=YEARLY;BYDAY=1SU;BYMONTH=11\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:16010311T020000\nRRULE:FREQ=YEARLY;BYDAY=2SU;BYMONTH=3\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nEND:DAYLIGHT\nEND:VTIMEZONE\n";
        for (d, h) in [("20270115", "11:00"), ("20270715", "10:00")] { assert_eq!(so(&format!("{inventado}BEGIN:VEVENT\nUID:a\nDTSTART;TZID=Escritório:{d}T090000\nEND:VEVENT"), "20270101", "20271231", &sp())[0].hora, h) }
    }
    #[test] fn lixo_nao_derruba() {
        for t in ["", "<html>", "BEGIN:VCALENDAR", "END:VCALENDAR", "BEGIN:VCALENDAR\nEND:VEVENT\nEND:VCALENDAR"] { assert!(ler(t.as_bytes(), dia("20270101"), dia("20271231"), &sp(), "").is_none_or(|l| l.eventos.is_empty()), "{t}") }
        for l in ["DTSTART:2027ção", "DTSTART:99999999", "DTSTART:20270101T990000", "DTSTART:20270101\nRRULE:FREQ=WEEKLY;BYDAY=ção", "DTSTART:20270101\nRRULE:FREQ=DAILY;INTERVAL=99999999999", "DTSTART:20270101\nDTEND:19990101", "DTSTART:20270101T090000\nDURATION:P999999999999999W", "DTSTART:20270101T090000\nDURATION:P9Ç", "DTSTART:20270101\nATTENDEE;PARTSTAT=DECLINED:çççççççç", "DTSTART:20270101\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-31,0,99;COUNT=4294967295"] { let _ = so(&format!("BEGIN:VEVENT\nUID:a\n{l}\nEND:VEVENT"), "20270101", "20271231", &sp()); }
        assert_eq!(ler("\u{feff}BEGIN:VCALENDAR\nX-WR-CALNAME:Casa\\, praia\nEND:VCALENDAR".as_bytes(), dia("20270101"), dia("20271231"), &sp(), "").unwrap().nome, "Casa, praia");
    }
    /// Confere milhares de regras sorteadas contra outro programa. O arquivo tem linhas "regra|começo|dia,dia,...". `REGRAS=arquivo cargo test regras_sorteadas -- --ignored`
    #[test] #[ignore] fn regras_sorteadas() {
        let t = std::fs::read_to_string(std::env::var("REGRAS").unwrap()).unwrap(); let (mut n, mut erros) = (0, vec![]);
        for l in t.lines() { let p: Vec<_> = l.split('|').collect(); let v = vezes(p[0], p[1], "20270101", "20301231").iter().map(|d| d[..10].to_string()).collect::<Vec<_>>().join(","); n += 1; if v != p[2] { erros.push(format!("{} {}\n  nosso {v}\n  certo {}", p[0], p[1], p[2])) } }
        println!("{n} regras, {} diferentes", erros.len()); assert!(erros.is_empty(), "{}", erros[..erros.len().min(5)].join("\n"));
    }
}
