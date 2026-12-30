//! Lê uma pasta inteira e já entrega em ordem, num bloco só que a tela usa sem converter.
//! A leitura em lotes e a chave de ordenação pronta vêm do estudo do RustyFiles (MIT); ver `docs/acervo.md`.
use std::{path::Path, thread};
use windows::{core::*, Win32::{Foundation::*, Globalization::*, Storage::FileSystem::*, System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS}}};

pub struct Item { pub nome: Vec<u16>, pub tam: u64, pub data: u64, pub atr: u32, pub tag: u32 }
impl Item {
    pub fn pasta(&self) -> bool { self.atr & FILE_ATTRIBUTE_DIRECTORY.0 != 0 }
    /// Aponta para outro lugar: quem copia ou apaga não pode entrar nele. Pasta do OneDrive também tem marca, mas não aponta para fora.
    pub fn aponta(&self) -> bool { self.atr & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && self.tag & 0x2000_0000 != 0 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ordem { Nome, Data, Tipo, Tamanho }
impl Ordem { pub fn de(t: &str) -> Self { match t { "data" => Self::Data, "tipo" => Self::Tipo, "tamanho" => Self::Tamanho, _ => Self::Nome } } }

/// Caminho de mais de 260 letras só abre com este começo.
pub fn longo(p: &str) -> HSTRING { let p = &p.replace('/', "\\"); HSTRING::from(if p.starts_with("\\\\?\\") { p.to_string() } else if let Some(r) = p.strip_prefix("\\\\") { format!("\\\\?\\UNC\\{r}") } else { format!("\\\\?\\{p}") }) }

pub fn listar(pasta: &str, ocultos: bool) -> std::result::Result<Vec<Item>, String> { varrer(pasta, |atr| a_mostra(atr, ocultos)).map_err(|e| motivo(&e)) }
/// Para na primeira pasta que achar.
pub fn tem_pasta(p: &str, ocultos: bool) -> bool {
    let mut achou = false;
    let _ = varrer_ate(p, |atr| atr & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && a_mostra(atr, ocultos), || { achou = true; true });
    achou
}
/// Tudo o que tem na pasta e passa pelo filtro. Parar no meio é erro: quem copia não pode achar que o resto não existia.
pub fn varrer(pasta: &str, quer: impl Fn(u32) -> bool) -> Result<Vec<Item>> { varrer_ate(pasta, quer, || false) }
fn varrer_ate(pasta: &str, quer: impl Fn(u32) -> bool, mut chega: impl FnMut() -> bool) -> Result<Vec<Item>> {
    let mut v = Vec::with_capacity(256);
    unsafe {
        // Sem isto, um leitor de cartão vazio abre uma janela de erro do Windows.
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
        let mut d = WIN32_FIND_DATAW::default();
        let h = match FindFirstFileExW(&longo(&format!("{}\\*", pasta.trim_end_matches('\\'))), FindExInfoBasic, &mut d as *mut _ as _, FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH) {
            Ok(h) => h,
            // A raiz de um disco vazio não tem nem o ".".
            Err(e) if WIN32_ERROR::from_error(&e) == Some(ERROR_FILE_NOT_FOUND) && pasta.trim_end_matches('\\').len() == 2 => return Ok(v),
            Err(e) => return Err(e),
        };
        loop {
            let n = &d.cFileName[..d.cFileName.iter().position(|c| *c == 0).unwrap_or(d.cFileName.len())];
            if n != [46] && n != [46, 46] && quer(d.dwFileAttributes) {
                v.push(Item { nome: n.to_vec(), tam: (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, data: (d.ftLastWriteTime.dwHighDateTime as u64) << 32 | d.ftLastWriteTime.dwLowDateTime as u64, atr: d.dwFileAttributes, tag: d.dwReserved0 });
                if chega() { let _ = FindClose(h); return Ok(v) }
            }
            if FindNextFileW(h, &mut d).is_err() { break }
        }
        let fim = GetLastError();
        let _ = FindClose(h);
        if fim != ERROR_NO_MORE_FILES { return Err(fim.to_hresult().into()) }
    }
    Ok(v)
}
/// Um só, pelo caminho.
pub fn um(caminho: &str) -> Option<Item> {
    unsafe {
        let mut d = WIN32_FIND_DATAW::default();
        let h = FindFirstFileExW(&longo(caminho), FindExInfoBasic, &mut d as *mut _ as _, FindExSearchNameMatch, None, FIND_FIRST_EX_FLAGS(0)).ok()?;
        let _ = FindClose(h);
        Some(Item { nome: vec![], tam: (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, data: (d.ftLastWriteTime.dwHighDateTime as u64) << 32 | d.ftLastWriteTime.dwLowDateTime as u64, atr: d.dwFileAttributes, tag: d.dwReserved0 })
    }
}
/// Oculto e do sistema ao mesmo tempo é o que o próprio Windows protege, e não aparece nunca.
pub fn a_mostra(atr: u32, ocultos: bool) -> bool {
    let (o, s) = (atr & FILE_ATTRIBUTE_HIDDEN.0 != 0, atr & FILE_ATTRIBUTE_SYSTEM.0 != 0);
    !o || ocultos && !s
}
pub fn motivo(e: &Error) -> String {
    match WIN32_ERROR::from_error(e) {
        Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_INVALID_NAME | ERROR_DIRECTORY) => "Essa pasta não existe.".into(),
        Some(ERROR_ACCESS_DENIED) => "Você não tem permissão para abrir essa pasta.".into(),
        Some(ERROR_NOT_READY | ERROR_NO_MEDIA_IN_DRIVE) => "Não tem nada nesse leitor.".into(),
        Some(ERROR_BAD_NETPATH | ERROR_BAD_NET_NAME | ERROR_NETNAME_DELETED | ERROR_NETWORK_UNREACHABLE) => "Não achei esse lugar na rede.".into(),
        _ => e.message(),
    }
}

/// Uma chave que se compara byte a byte e dá a mesma ordem do Windows: "foto 2" antes de "foto 10", sem ligar para maiúscula e acento no lugar.
fn chave(nome: &[u16]) -> Vec<u8> {
    const COMO: u32 = LCMAP_SORTKEY | LINGUISTIC_IGNORECASE.0 | SORT_DIGITSASNUMBERS.0 | NORM_IGNOREKANATYPE.0 | NORM_IGNOREWIDTH.0;
    unsafe {
        // Para chaves, a função conta o espaço em bytes, embora receba letras de dois.
        let mut v = vec![0u16; nome.len() * 6 + 32];
        loop {
            let n = LCMapStringEx(PCWSTR::null(), COMO, nome, Some(&mut v), None, None, LPARAM(0));
            if n > 0 { return std::slice::from_raw_parts(v.as_ptr() as *const u8, n as usize).to_vec() }
            if GetLastError() != ERROR_INSUFFICIENT_BUFFER { return nome.iter().flat_map(|c| c.to_be_bytes()).collect() }
            v.resize(v.len() * 2, 0);
        }
    }
}
/// Resultado de busca vem com a pasta na frente, e o da Lixeira ainda leva onde está agora depois de um zero. A ordem é pelo nome mesmo.
fn so_o_nome(n: &[u16]) -> &[u16] { let n = &n[..n.iter().position(|c| *c == 0).unwrap_or(n.len())]; &n[n.iter().rposition(|c| *c == 92).map_or(0, |p| p + 1)..] }
fn final_de(nome: &[u16]) -> Vec<u16> { let nome = so_o_nome(nome); nome.iter().rposition(|c| *c == 46).filter(|p| *p > 0).map_or(vec![], |p| nome[p..].iter().map(|c| if (65..=90).contains(c) { c + 32 } else { *c }).collect()) }

/// Pastas sempre primeiro. Empate vai pelo nome.
pub fn ordenar(itens: Vec<Item>, ordem: Ordem, desce: bool) -> Vec<Item> {
    // Medir o nome é a parte cara, então cada núcleo faz um pedaço e já o ordena. Juntar pedaços prontos é rápido.
    let nucleos = if itens.len() < 2000 { 1 } else { thread::available_parallelism().map_or(4, |n| n.get()).min(8) };
    let comparar = |a: &(Vec<u8>, Item), b: &(Vec<u8>, Item)| {
        let valor = match ordem { Ordem::Nome => a.0.cmp(&b.0), Ordem::Data => a.1.data.cmp(&b.1.data), Ordem::Tamanho => a.1.tam.cmp(&b.1.tam), Ordem::Tipo => final_de(&a.1.nome).cmp(&final_de(&b.1.nome)) };
        b.1.pasta().cmp(&a.1.pasta()).then(if desce { valor.reverse() } else { valor }).then_with(|| a.0.cmp(&b.0))
    };
    let por = itens.len().div_ceil(nucleos).max(1);
    let mut pedacos: Vec<Vec<Item>> = vec![];
    let mut resto = itens;
    while resto.len() > por { let r = resto.split_off(por); pedacos.push(std::mem::replace(&mut resto, r)) }
    pedacos.push(resto);
    let mut v: Vec<(Vec<u8>, Item)> = thread::scope(|s| {
        let l: Vec<_> = pedacos.into_iter().map(|p| s.spawn(move || { let mut p: Vec<_> = p.into_iter().map(|i| (chave(so_o_nome(&i.nome)), i)).collect(); p.sort_by(comparar); p })).collect();
        l.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    if nucleos > 1 { v.sort_by(comparar) }
    v.into_iter().map(|(_, i)| i).collect()
}

/// O bloco: quantos, quantas pastas, bytes dos nomes e as marcas (1 compactado, 2 busca, 4 ainda procurando, 8 Lixeira), em u32; depois datas e tamanhos (f64), atributos e o fim de cada nome (u32) e os nomes em UTF-8.
/// Quem lê é `src/acervo/pasta.ts`.
pub fn empacotar(itens: &[Item]) -> Vec<u8> {
    let (mut nomes, mut fins) = (Vec::with_capacity(itens.len() * 24), Vec::with_capacity(itens.len()));
    for i in itens { nomes.extend_from_slice(String::from_utf16_lossy(&i.nome).as_bytes()); fins.push(nomes.len() as u32) }
    let mut b = Vec::with_capacity(16 + itens.len() * 24 + nomes.len());
    for n in [itens.len(), itens.iter().filter(|i| i.pasta()).count(), nomes.len(), 0] { b.extend((n as u32).to_le_bytes()) }
    for i in itens { b.extend(data_js(i.data).to_le_bytes()) }
    for i in itens { b.extend((i.tam as f64).to_le_bytes()) }
    for i in itens { b.extend(i.atr.to_le_bytes()) }
    for f in fins { b.extend(f.to_le_bytes()) }
    b.extend(nomes);
    b
}
/// O Windows conta centenas de nanossegundos desde 1601; a tela, milissegundos desde 1970.
fn data_js(d: u64) -> f64 { (d / 10_000) as f64 - 11_644_473_600_000.0 }

/// O que a pessoa digitou, ou o que outro programa pediu: devolve a pasta e, se era um arquivo, o nome dele. Vazio é a página inicial.
pub fn resolver(texto: &str, de: &str) -> std::result::Result<(String, Option<String>), String> {
    let t = crate::iniciar::sem_variaveis(texto.trim().trim_matches('"').trim()).replace('/', "\\");
    if t.is_empty() || ["início", "inicio", "este pc", "este computador"].contains(&t.to_lowercase().as_str()) { return Ok((String::new(), None)) }
    let t = match t.strip_prefix('~') { Some(r) if r.is_empty() || r.starts_with('\\') => std::env::var("USERPROFILE").unwrap_or_default() + r, _ => t };
    let b = t.as_bytes();
    let inteiro = t.starts_with("\\\\") || b.len() > 2 && b[1] == b':' && b[2] == b'\\';
    let t = if inteiro { t } else if b.len() == 2 && b[1] == b':' { t + "\\" } else if t.starts_with('\\') { format!("{}{t}", de.get(..2).unwrap_or("C:")) } else if de.is_empty() { return Err("Digite o caminho inteiro, como C:\\Pasta.".into()) } else { format!("{}\\{t}", de.trim_end_matches('\\')) };
    let c = limpo(&t);
    if super::caixa::separar(&c).is_some() { return Ok((c, None)) }
    match std::fs::metadata(longo(&c).to_string()) {
        Ok(m) if m.is_dir() => Ok((c, None)),
        Ok(_) => { let p = Path::new(&c); Ok((p.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), p.file_name().map(|n| n.to_string_lossy().into_owned()))) }
        Err(e) => Err(match e.raw_os_error() { Some(n) => motivo(&WIN32_ERROR(n as u32).to_hresult().into()), None => e.to_string() }),
    }
}
/// Resolve ".." e barras dobradas. Só a raiz do disco termina em barra.
fn limpo(c: &str) -> String {
    let (h, mut v) = (HSTRING::from(c), vec![0u16; 32_768]);
    let n = unsafe { GetFullPathNameW(&h, Some(&mut v), None) } as usize;
    let c = if n > 0 && n < v.len() { String::from_utf16_lossy(&v[..n]) } else { c.into() };
    let s = c.trim_end_matches('\\');
    if s.len() == 2 { format!("{}\\", s.to_uppercase()) } else { s.into() }
}

#[cfg(test)]
mod testes {
    use super::*;
    use windows::Win32::UI::Shell::StrCmpLogicalW;
    fn item(n: &str, tam: u64, atr: u32) -> Item { Item { nome: n.encode_utf16().collect(), tam, data: tam, atr, tag: 0 } }
    fn nomes(v: &[Item]) -> Vec<String> { v.iter().map(|i| String::from_utf16_lossy(&i.nome)).collect() }

    #[test]
    fn ordem_igual_a_do_windows() {
        let l = ["foto 10.jpg", "foto 2.jpg", "Foto 1.jpg", "ÁRVORE.txt", "arvore.txt", "azul", "Zebra", "_oculto", "-traço", "(1) a", "a (2)", "a (10)", "a.b", "a b", "a-b", "a_b", "001", "1", "01", "v1.10", "v1.9", "v1.9.1", "café", "cafe", "CAFE 2", "ção", "çb", "ca", "日本", "Ωmega", "ß", "ss", "x'y", "xy", "10%", "9%", "file.tar.gz", "file.tar", "file", "#1", "$a", "~a", "[a]", "a1b2", "a1b10", "A1B3"];
        let c = |a: &str, b: &str| unsafe { StrCmpLogicalW(&HSTRING::from(a), &HSTRING::from(b)) }.signum();
        let k = |a: &str| chave(&a.encode_utf16().collect::<Vec<_>>());
        let mut fora = vec![];
        for a in l { for b in l { let meu = k(a).cmp(&k(b)) as i32; if meu != c(a, b) { fora.push(format!("{a} | {b}: {meu} e não {}", c(a, b))) } } }
        assert!(fora.is_empty(), "{} diferenças: {:?}", fora.len(), &fora[..fora.len().min(12)]);
    }
    #[test]
    fn pastas_primeiro_em_qualquer_ordem() {
        const P: u32 = FILE_ATTRIBUTE_DIRECTORY.0;
        let l = || vec![item("b.txt", 5, 0), item("a10.png", 9, 0), item("a2.png", 1, 0), item("pasta z", 0, P), item("Pasta b", 0, P)];
        assert_eq!(nomes(&ordenar(l(), Ordem::Nome, false)), ["Pasta b", "pasta z", "a2.png", "a10.png", "b.txt"]);
        assert_eq!(nomes(&ordenar(l(), Ordem::Nome, true)), ["pasta z", "Pasta b", "b.txt", "a10.png", "a2.png"]);
        assert_eq!(nomes(&ordenar(l(), Ordem::Tamanho, true)), ["Pasta b", "pasta z", "a10.png", "b.txt", "a2.png"]);
        assert_eq!(nomes(&ordenar(l(), Ordem::Tipo, false)), ["Pasta b", "pasta z", "a2.png", "a10.png", "b.txt"]);
    }
    #[test]
    fn muitos_saem_na_mesma_ordem_dos_poucos() {
        let l = || (0..5000).map(|i| item(&format!("Foto {}.jpg", i * 7919 % 5000), i, 0)).collect::<Vec<_>>();
        let v = nomes(&ordenar(l(), Ordem::Nome, false));
        assert_eq!((v.len(), v[0].as_str(), v[10].as_str(), v[4999].as_str()), (5000, "Foto 0.jpg", "Foto 10.jpg", "Foto 4999.jpg"));
    }
    #[test]
    fn bloco_da_tela() {
        let b = empacotar(&[item("Pasta", 0, FILE_ATTRIBUTE_DIRECTORY.0), item("ação.txt", 7, 32)]);
        let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        assert_eq!((u(0), u(4), u(8)), (2, 1, 15));
        // Dois f64 de data, dois de tamanho, dois atributos, dois fins e os nomes.
        assert_eq!((f64::from_le_bytes(b[40..48].try_into().unwrap()), u(48), u(52), u(56), u(60)), (7.0, 16, 32, 5, 15));
        assert_eq!(std::str::from_utf8(&b[64..]).unwrap(), "Pastaação.txt");
        assert_eq!(data_js(116_444_736_000_000_000), 0.0);
    }
    #[test]
    fn le_de_verdade_e_explica_o_erro() {
        let p = std::env::temp_dir().join(format!("vitral-pasta-{}", std::process::id()));
        std::fs::create_dir_all(p.join("dentro")).unwrap();
        std::fs::write(p.join("um.txt"), "oi").unwrap();
        // Mais de 260 letras no caminho.
        let fundo = longo(&p.to_string_lossy()).to_string() + &format!("\\{}\\{}", "a".repeat(140), "b".repeat(140));
        std::fs::create_dir_all(&fundo).unwrap();
        std::fs::write(format!("{fundo}\\fim.txt"), "x").unwrap();
        let s = p.to_string_lossy().into_owned();
        assert_eq!(nomes(&ordenar(listar(&s, false).unwrap(), Ordem::Nome, false)), ["a".repeat(140), "dentro".into(), "um.txt".into()]);
        assert_eq!(nomes(&listar(&fundo["\\\\?\\".len()..], false).unwrap()), ["fim.txt"]);
        assert_eq!(listar(&format!("{s}\\nada"), false).err().unwrap(), "Essa pasta não existe.");
        // O que a pessoa digita.
        assert_eq!(resolver("um.txt", &s).unwrap(), (s.clone(), Some("um.txt".into())));
        assert_eq!(resolver("dentro\\..\\dentro\\", &s).unwrap().0, format!("{s}\\dentro"));
        assert_eq!(resolver(&format!("\"{s}\""), "").unwrap(), (s.clone(), None));
        assert_eq!(resolver("c:", "").unwrap().0, "C:\\");
        assert_eq!(resolver("%SystemRoot%/System32", "").unwrap().0.to_lowercase(), "c:\\windows\\system32");
        assert_eq!(resolver("Este PC", &s).unwrap().0, "");
        assert!(resolver("solto", "").is_err() && resolver("nao-tem", &s).is_err());
        std::fs::remove_dir_all(longo(&s).to_string()).unwrap();
    }
    #[test]
    fn ocultos_so_quando_pedem() {
        let (o, s) = (FILE_ATTRIBUTE_HIDDEN.0, FILE_ATTRIBUTE_SYSTEM.0);
        assert!(a_mostra(0, false) && a_mostra(s, false) && !a_mostra(o, false) && a_mostra(o, true) && !a_mostra(o | s, true));
    }
}
