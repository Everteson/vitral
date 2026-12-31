//! Os shaders vêm em texto, numa língua entre o GLSL e o HLSL. Aqui eles viram HLSL puro e são compilados pelo Windows.
use std::{collections::{BTreeMap, HashSet}, ffi::c_void};
use serde_json::Value;
use windows::{core::*, Win32::Graphics::{Direct3D::{Fxc::*, *}, Direct3D11::*}};
use crate::pacote::Fonte;

pub type Combos = BTreeMap<String, i64>;
/// O que o texto diz de cada valor: o nome que a cena usa para mudar, e o padrão.
#[derive(Clone, Debug, Default)]
pub struct Anotada { pub nome: String, pub tipo: String, pub material: String, pub rotulo: String, pub padrao: Option<Value>, pub combo: String, /** Os combos de cada canal de uma máscara: metal, aspereza, reflexo, brilho próprio. */ pub partes: Vec<String> }
#[derive(Clone, Debug)]
struct Decl { tipo: String, nome: String, vetor: String }

const PRELUDIO: &str = r#"
#define HLSL 1
#define HLSL_SM40 1
#define SHADERVERSION 50
#define PLATFORM_WINDOWS 1
#define VERSION 1
#define vec2 float2
#define vec3 float3
#define vec4 float4
#define ivec2 int2
#define ivec3 int3
#define ivec4 int4
#define uvec2 uint2
#define uvec3 uint3
#define uvec4 uint4
#define bvec2 bool2
#define bvec3 bool3
#define bvec4 bool4
#define mat2 float2x2
#define mat3 float3x3
#define mat4 float4x4
#define mat4x3 float4x3
#define mat3x4 float3x4
#define CAST2(x) ((float2)(x))
#define CAST3(x) ((float3)(x))
#define CAST4(x) ((float4)(x))
#define CAST3X3(x) ((float3x3)(x))
#define CASTU(x) ((uint)(x))
#define CASTF(x) ((float)(x))
#define CASTI(x) ((int)(x))
#define mix lerp
#define fract frac
#define dFdx ddx
#define dFdy ddy
#define inversesqrt rsqrt
#define highp
#define mediump
#define lowp
#define sample sample_
#define point point_
#define line line_
#define texture texture_
#define mod(x, y) ((x) - (y) * floor((x) / (y)))
#define texSample2D(t, uv) t.Sample(t##S, (uv).xy)
#define texSample2DLod(t, uv, n) t.SampleLevel(t##S, (uv).xy, n)
#define texSample2DBias(t, uv, n) t.SampleBias(t##S, (uv).xy, n)
#define texSample2DGrad(t, uv, x, y) t.SampleGrad(t##S, (uv).xy, x, y)
#define texture2D texSample2D
#define texture2DLod texSample2DLod
#define texLoad2D(t, uv) t.Load(int3(uv, 0))
#define texFetch2D(t, uv, n) t.Load(int3(uv, n))
#define FORMAT_RGBA8888 0
#define FORMAT_DXT5 4
#define FORMAT_DXT3 6
#define FORMAT_DXT1 7
#define FORMAT_RG88 8
#define FORMAT_R8 9
#define FORMAT_RG1616F 10
#define FORMAT_R16F 11
#define FORMAT_BC7 12
"#;
const AJUDAS: &str = r#"
float3x3 inverse(float3x3 m) { float3 a = cross(m[1], m[2]), b = cross(m[2], m[0]), c = cross(m[0], m[1]); return transpose(float3x3(a, b, c)) / dot(m[0], a); }
"#;

pub struct Fontes { vert: String, pub frag: String, pub anotadas: Vec<Anotada>, pub padroes: Combos }
fn juntar(f: &Fonte, nome: &str, t: &str, r: &mut String, ja: &mut HashSet<String>, fundo: u8) {
    let base = std::path::Path::new(nome).parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    for l in t.lines() {
        let s = l.trim_start();
        if let Some(n) = s.strip_prefix("#include").and_then(|x| x.split('"').nth(1)) {
            let _ = ja;
            let achou = [format!("shaders/{n}"), format!("{base}/{n}")].into_iter().find_map(|p| f.texto(&p).map(|t| (p, t)));
            if let Some((p, t)) = achou.filter(|_| fundo < 8) { juntar(f, &p, &t, r, ja, fundo + 1) }
        } else if s.starts_with("#require") { if s.contains("LightingV1") { r.push_str(crate::mundo::LUZES) } }
        else { r.push_str(l); r.push('\n') }
    }
}
/// Lê o par e tudo que ele inclui, com as anotações.
pub fn ler(f: &Fonte, nome: &str) -> std::result::Result<Fontes, String> {
    let mut v = Fontes { vert: String::new(), frag: String::new(), anotadas: vec![], padroes: Combos::new() };
    for (fim, em) in [("vert", &mut v.vert), ("frag", &mut v.frag)] {
        let n = format!("shaders/{nome}.{fim}");
        juntar(f, &n, &f.texto(&n).ok_or(format!("falta {n}"))?, em, &mut HashSet::new(), 0);
    }
    for t in [&v.vert, &v.frag] { for l in t.lines() {
        if let Some(j) = l.split("[COMBO]").nth(1).and_then(|j| serde_json::from_str::<Value>(j.trim()).ok()) { if let (Some(c), Some(p)) = (j["combo"].as_str(), j["default"].as_i64()) { v.padroes.entry(c.to_uppercase()).or_insert(p); } }
        else if let Some((d, c)) = l.trim().strip_prefix("uniform ").and_then(|u| u.split_once(';')) {
            let Some(d) = declarar(d) else { continue };
            let j: Value = c.find('{').and_then(|i| serde_json::from_str(c[i..].trim()).ok()).unwrap_or(Value::Null);
            let t = |n: &str| j[n].as_str().unwrap_or_default().to_string();
            v.anotadas.push(Anotada { nome: d.nome, tipo: d.tipo, material: t("material"), rotulo: t("label"), padrao: j.get("default").cloned(), combo: t("combo"), partes: j["components"].as_array().into_iter().flatten().map(|c| c["combo"].as_str().unwrap_or_default().to_uppercase()).collect() });
        }
    } }
    Ok(v)
}
fn declarar(d: &str) -> Option<Decl> {
    let (d, vetor) = match d.split_once('[') { Some((d, v)) => (d.trim(), format!("[{}", v.trim())), None => (d.trim(), String::new()) };
    let mut p = d.split_whitespace().filter(|x| !matches!(*x, "highp" | "mediump" | "lowp"));
    let (tipo, nome) = (p.next()?.to_string(), p.next()?.to_string());
    Some(Decl { tipo, nome, vetor })
}

unsafe fn preprocessar(t: &str) -> std::result::Result<String, String> {
    let (mut s, mut e) = (None, None);
    let r = D3DPreprocess(t.as_ptr() as _, t.len(), PCSTR::null(), None, None, &mut s, Some(&mut e));
    if r.is_err() { return Err(e.map(|e| bytes(&e)).unwrap_or_else(|| "preprocessador".into())) }
    Ok(s.map(|s| bytes(&s)).unwrap_or_default().lines().filter(|l| !l.starts_with("#line")).collect::<Vec<_>>().join("\n"))
}
unsafe fn bytes(b: &ID3DBlob) -> String { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).trim_end_matches('\0').into() }

#[derive(Default, Debug)]
struct Partes { corpo: String, uniform: Vec<Decl>, entra: Vec<Decl>, varia: Vec<Decl> }
/// Tira do texto as declarações que no HLSL moram em estruturas.
fn separar(t: &str) -> Partes {
    let mut p = Partes::default();
    let mut resto = t;
    // Uma declaração pode não estar sozinha na linha, então vai por ponto e vírgula.
    while !resto.is_empty() {
        let acha = |x: &str| ["uniform ", "attribute ", "varying ", "in vec", "out vec"].iter().take(3).filter_map(|k| x.match_indices(k).find(|(i, _)| *i == 0 || !x.as_bytes()[i - 1].is_ascii_alphanumeric() && x.as_bytes()[i - 1] != b'_').map(|(i, _)| (i, *k))).min();
        let Some((i, k)) = acha(resto) else { p.corpo.push_str(resto); break };
        p.corpo.push_str(&resto[..i]);
        let Some(f) = resto[i..].find(';') else { break };
        if let Some(d) = declarar(&resto[i + k.len()..i + f]) {
            let onde = match k { "uniform " => &mut p.uniform, "attribute " => &mut p.entra, _ => &mut p.varia };
            if !onde.iter().any(|x| x.nome == d.nome) { onde.push(d) }
        }
        resto = &resto[i + f + 1..];
    }
    p.corpo = soltar_const(&p.corpo);
    p
}
fn largura(t: &str) -> usize { t.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1) as usize }
fn numero(t: &str) -> usize { t.trim_matches(['[', ']', ' ']).parse().unwrap_or(1) }
const XYZW: [&str; 5] = ["", ".x", ".xy", ".xyz", ""];

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Valor { pub nome: String, pub onde: usize, pub linhas: usize, pub colunas: usize, pub quantos: usize }
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Etapa { pub codigo: Vec<u8>, pub valores: Vec<Valor>, pub tamanho: usize, pub texturas: Vec<usize> }
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Pronto { pub vs: Etapa, pub ps: Etapa, /** Nome e quantos números, na ordem. */ pub entradas: Vec<(String, usize, bool)> }

/// Onde ficam os já compilados. Sem isto, compila sempre.
pub static GUARDADOS: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// Compilar é a parte lenta de abrir uma cena. O mesmo texto com as mesmas opções dá sempre no mesmo.
pub fn do_disco(f: &Fontes, combos: &Combos) -> std::result::Result<Pronto, String> {
    let Some(d) = GUARDADOS.get() else { return compilar(f, combos) };
    let chave = [0x9E37_79B9_7F4A_7C15u64, 0xC2B2_AE3D_27D4_EB4F].map(|s| { use std::hash::{Hash, Hasher}; #[allow(deprecated)] let mut h = std::hash::SipHasher::new_with_keys(s, !s); (PRELUDIO, AJUDAS, &f.vert, &f.frag, combos).hash(&mut h); h.finish() });
    let p = d.join(format!("{:016x}{:016x}.shader", chave[0], chave[1]));
    if let Some(r) = std::fs::read(&p).ok().and_then(|b| postcard::from_bytes(&b).ok()) { return Ok(r) }
    let r = compilar(f, combos)?;
    if let Ok(b) = postcard::to_stdvec(&r) { let _ = std::fs::create_dir_all(d); let t = p.with_extension(format!("{}.tmp", std::process::id())); if std::fs::write(&t, b).is_ok() { let _ = std::fs::rename(&t, &p); } }
    Ok(r)
}
pub fn compilar(f: &Fontes, combos: &Combos) -> std::result::Result<Pronto, String> {
    let mut cab = String::from(PRELUDIO);
    for (c, v) in combos { if !matches!(c.as_str(), "HLSL" | "VERSION") { cab += &format!("#undef {c}\n#define {c} {v}\n") } }
    unsafe {
        let v = separar(&preprocessar(&format!("{cab}{}", f.vert)).map_err(|e| format!("vert: {e}"))?);
        let mut p = separar(&preprocessar(&format!("{cab}{}", f.frag)).map_err(|e| format!("frag: {e}"))?);
        // Uns usam o que veio da outra etapa sem declarar.
        for d in &v.varia { if !p.varia.iter().any(|x| x.nome == d.nome) && p.corpo.contains(&d.nome) { p.varia.push(d.clone()) } }
        let (av, ap) = (ajuda(&v.corpo), ajuda(&p.corpo));
        // O que passa de uma etapa para a outra tem de ter a mesma ordem e o mesmo tamanho nas duas.
        let mut passa: Vec<(String, usize, usize)> = vec![];
        for d in v.varia.iter().chain(&p.varia) {
            let (l, n) = (largura(&d.tipo), numero(&d.vetor));
            if let Some(x) = passa.iter_mut().find(|x| x.0 == d.nome) { x.1 = x.1.max(l); x.2 = x.2.max(n) } else { passa.push((d.nome.clone(), l, n)) }
        }
        let campos: String = passa.iter().map(|(n, _, q)| format!("  float4 {n}{} : I_{n};\n", if *q > 1 { format!("[{q}]") } else { String::new() })).collect();
        let copia = |d: &Decl, de: &str, para: &str| { let (l, n) = (largura(&d.tipo), numero(&d.vetor)); (0..n).map(|i| { let v = if n > 1 { format!("[{i}]") } else { String::new() }; format!("  {para}{}{v}{} = {de}{}{v}{};\n", d.nome, if para.is_empty() { "" } else { XYZW[l] }, d.nome, if de.is_empty() { "" } else { XYZW[l] }) }).collect::<String>() };
        let soltas = |v: &[Decl]| v.iter().map(|d| format!("static {} {}{};\n", d.tipo, d.nome, d.vetor)).collect::<String>();
        let valores = |v: &[Decl]| {
            let (t, u): (Vec<_>, Vec<_>) = v.iter().partition(|d| d.tipo.starts_with("sampler"));
            let mut r = format!("cbuffer U : register(b0) {{\n  float4 nada_;\n{}}};\n", u.iter().map(|d| format!("  row_major {} {}{};\n", d.tipo, d.nome, d.vetor).replace(if d.tipo.contains('x') { "\0" } else { "row_major " }, "")).collect::<String>());
            for d in t { let n = d.nome.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>().unwrap_or(0); r += &format!("Texture2D {} : register(t{n});\nSamplerState {}S : register(s{n});\n", d.nome, d.nome) }
            r
        };
        let vt = format!("{}{}{}static float4 gl_Position;\n{av}{}\nstruct E_ {{\n{}}};\nstruct S_ {{\n{campos}  float4 lugar_ : SV_Position;\n}};\nS_ principal(E_ e_) {{\n{}  main();\n  S_ s_ = (S_)0;\n{}  s_.lugar_ = gl_Position;\n  return s_;\n}}\n",
            valores(&v.uniform), soltas(&v.entra), soltas(&v.varia), v.corpo, v.entra.iter().map(|d| format!("  {} {} : {};\n", d.tipo, d.nome, d.nome.to_uppercase())).collect::<String>(), v.entra.iter().map(|d| copia(d, "e_.", "")).collect::<String>(), v.varia.iter().map(|d| copia(d, "", "s_.")).collect::<String>());
        let pt = format!("{}{}static float4 gl_FragColor;\nstatic float4 gl_FragCoord;\n{ap}{}\nstruct S_ {{\n{campos}  float4 lugar_ : SV_Position;\n}};\nfloat4 principal(S_ e_) : SV_Target {{\n  gl_FragCoord = e_.lugar_;\n{}  main();\n  return gl_FragColor;\n}}\n",
            valores(&p.uniform), soltas(&p.varia), p.corpo, p.varia.iter().map(|d| copia(d, "e_.", "")).collect::<String>());
        Ok(Pronto { vs: etapa(&vt, s!("vs_5_0")).map_err(|e| format!("vert: {e}"))?, ps: etapa(&pt, s!("ps_5_0")).map_err(|e| format!("frag: {e}"))?, entradas: v.entra.iter().map(|d| (d.nome.to_uppercase(), largura(&d.tipo), d.tipo.starts_with("uint"))).collect() })
    }
}
fn ajuda(corpo: &str) -> &'static str { if corpo.contains("inverse (") && !corpo.contains("mat3 inverse") && !corpo.contains("float3x3 inverse") { AJUDAS } else { "" } }
/// Fora das funções, um `const` tirado de um valor da cena não é aceito.
fn soltar_const(t: &str) -> String {
    let mut fundo = 0i32;
    t.lines().map(|l| { let fora = fundo == 0; fundo += l.matches('{').count() as i32 - l.matches('}').count() as i32; if fora && l.trim_start().starts_with("const ") { l.replacen("const ", "static ", 1) } else { l.into() } }).collect::<Vec<_>>().join("\n")
}
unsafe fn etapa(t: &str, alvo: PCSTR) -> std::result::Result<Etapa, String> {
    let (mut c, mut e) = (None, None);
    let r = D3DCompile(t.as_ptr() as _, t.len(), PCSTR::null(), None, None, s!("principal"), alvo, D3DCOMPILE_OPTIMIZATION_LEVEL1 | D3DCOMPILE_ENABLE_BACKWARDS_COMPATIBILITY, 0, &mut c, Some(&mut e));
    if let Err(x) = r {
        let m = e.map(|e| bytes(&e)).unwrap_or_else(|| x.message());
        let m = m.lines().find(|l| l.contains("error")).unwrap_or(&m).to_string();
        let n = m.split_once('(').and_then(|(_, r)| r.split([',', ')']).next()?.parse::<usize>().ok());
        return Err(format!("{m}\n      | {}", n.and_then(|n| t.lines().nth(n.saturating_sub(1))).unwrap_or_default().trim()));
    }
    let c = c.unwrap();
    let codigo = std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec();
    olhar(codigo).map_err(|e| e.message())
}
/// Pergunta ao Windows onde cada valor ficou.
unsafe fn olhar(codigo: Vec<u8>) -> Result<Etapa> {
    let mut p: *mut c_void = std::ptr::null_mut();
    D3DReflect(codigo.as_ptr() as _, codigo.len(), &ID3D11ShaderReflection::IID, &mut p)?;
    let r = ID3D11ShaderReflection::from_raw(p);
    let mut d = D3D11_SHADER_DESC::default();
    r.GetDesc(&mut d)?;
    let (mut valores, mut tamanho, mut texturas) = (vec![], 0, vec![]);
    for i in 0..d.BoundResources { let mut b = D3D11_SHADER_INPUT_BIND_DESC::default(); r.GetResourceBindingDesc(i, &mut b)?; if b.Type == D3D_SIT_TEXTURE { texturas.push(b.BindPoint as usize) } }
    if d.ConstantBuffers > 0 { if let Some(b) = r.GetConstantBufferByIndex(0) {
        let mut bd = D3D11_SHADER_BUFFER_DESC::default();
        b.GetDesc(&mut bd)?;
        tamanho = bd.Size as usize;
        for i in 0..bd.Variables {
            let Some(v) = b.GetVariableByIndex(i) else { continue };
            let mut vd = D3D11_SHADER_VARIABLE_DESC::default();
            v.GetDesc(&mut vd)?;
            if vd.uFlags & D3D_SVF_USED.0 as u32 == 0 { continue }
            let mut td = D3D11_SHADER_TYPE_DESC::default();
            if let Some(t) = v.GetType() { t.GetDesc(&mut td)? }
            valores.push(Valor { nome: vd.Name.to_string().unwrap_or_default(), onde: vd.StartOffset as usize, linhas: td.Rows as usize, colunas: td.Columns as usize, quantos: td.Elements.max(1) as usize });
        }
    } }
    Ok(Etapa { codigo, valores, tamanho, texturas })
}
impl Fontes { pub fn soltas(vert: &str, frag: &str) -> Self { Self { vert: vert.into(), frag: frag.into(), anotadas: vec![], padroes: Combos::new() } } }
