//! O que só uma cena em 3D tem: modelos, câmera de verdade, luzes e a sombra que elas fazem.
use windows::{core::*, Win32::Graphics::{Direct3D11::*, Dxgi::Common::*}};
use serde_json::Value;
use crate::valor::*;

pub type P3 = [f32; 3];
/// Lugar, para onde aponta, tangente e textura (que pode ter duas): 56 bytes por ponto.
pub const PASSO_MALHA: usize = 56;
pub struct Malha { pub pontos: ID3D11Buffer, pub indices: ID3D11Buffer, passo: u32, pub quantos: u32, pub formato: DXGI_FORMAT, /** O meio, e o ponto mais longe dele. */ pub bola: (P3, f32) }
/// Um pedaço de modelo como está no arquivo: os materiais (um por roupa), o que cada ponto traz, os pontos e os índices, cada um no seu trecho.
#[derive(Debug, PartialEq)]
pub struct Pedaco { pub materiais: Vec<String>, marcas: u32, pub largo: bool, pub pontos: std::ops::Range<usize>, pub indices: std::ops::Range<usize> }
/// O que um ponto pode trazer, na ordem do arquivo: a marca, quantos números, e onde fica no nosso (os ossos não ficam).
const CAMPOS: [(u32, usize, Option<usize>); 7] = [(1, 3, Some(0)), (2, 3, Some(3)), (4, 4, Some(6)), (0x80_0000, 4, None), (0x100_0000, 4, None), (8, 2, Some(10)), (0x20, 4, Some(10))];

/// Lê um modelo. Os ossos, quando tem, vêm depois do último pedaço.
pub fn pedacos(b: &[u8]) -> std::result::Result<Vec<Pedaco>, String> {
    let versao: u32 = std::str::from_utf8(b.get(..8).unwrap_or_default()).ok().and_then(|t| t.strip_prefix("MDLV")?.parse().ok()).ok_or("não é um modelo")?;
    let u = |o: usize| b.get(o..o.wrapping_add(4)).map(|x| u32::from_le_bytes(x.try_into().unwrap())).ok_or("modelo cortado");
    let (todas, roupas, n) = (u(9)?, u(13)?.clamp(1, 64), u(17)? as usize);
    let (mut o, mut r) = (21, vec![]);
    for _ in 0..n.min(4096) {
        // Nas versões novas sobram zeros entre um pedaço e outro.
        while b.get(o) == Some(&0) { o += 1 }
        let mut materiais = vec![];
        for _ in 0..roupas { let fim = b.get(o..).and_then(|b| b.iter().position(|c| *c == 0)).ok_or("modelo cortado")? + o; materiais.push(String::from_utf8_lossy(&b[o..fim]).into_owned()); o = fim + 1 }
        let tipo = u(o)?; o += 4;
        if tipo == 2 { o += 4 }
        let marcas = if versao >= 17 { o += 28; u(o - 4)? } else { todas };
        if marcas & !CAMPOS.iter().fold(0, |a, c| a | c.0) != 0 || marcas & 1 == 0 { return Err(format!("modelo de um tipo que ainda não sei ler ({marcas:x})")) }
        let passo: usize = CAMPOS.iter().filter(|c| marcas & c.0 != 0).map(|c| c.1 * 4).sum();
        let np = u(o)? as usize; let p = o + 4..(o + 4).saturating_add(np);
        let ni = u(p.end)? as usize; let i = p.end + 4..(p.end + 4).saturating_add(ni);
        let (dados, pontos) = (b.get(i.clone()).ok_or("modelo cortado")?, (np / passo) as u32);
        let largo = tipo == 1;
        if np % passo != 0 || ni % if largo { 12 } else { 6 } != 0 { return Err("modelo torto".into()) }
        let fora = if largo { dados.chunks_exact(4).any(|c| u32::from_le_bytes(c.try_into().unwrap()) >= pontos) } else { dados.chunks_exact(2).any(|c| u16::from_le_bytes([c[0], c[1]]) as u32 >= pontos) };
        if fora { return Err("modelo torto".into()) }
        o = i.end;
        r.push(Pedaco { materiais, marcas, largo, pontos: p, indices: i });
    }
    Ok(r)
}
impl Malha {
    /// Os pontos na nossa ordem, e o tamanho de cada um.
    fn arrumar<'a>(b: &'a [u8], p: &Pedaco) -> (std::borrow::Cow<'a, [u8]>, usize) {
        // O mais comum já vem na nossa ordem e sobe como está; os outros são rearrumados.
        let pontos = &b[p.pontos.clone()];
        if p.marcas == 0xF { return (pontos.into(), 48) }
        let de: usize = CAMPOS.iter().filter(|c| p.marcas & c.0 != 0).map(|c| c.1 * 4).sum();
        let mut v = vec![0u8; pontos.len() / de * PASSO_MALHA];
        for (q, x) in v.chunks_exact_mut(PASSO_MALHA).zip(pontos.chunks_exact(de)) {
            let mut o = 0;
            for (marca, n, onde) in CAMPOS { if p.marcas & marca != 0 { if let Some(k) = onde { q[k * 4..(k + n) * 4].copy_from_slice(&x[o..o + n * 4]) } o += n * 4 } }
        }
        (v.into(), PASSO_MALHA)
    }
    pub fn subir(d: &ID3D11Device, b: &[u8], p: &Pedaco) -> Result<Self> {
        let faz = |x: &[u8], tipo: D3D11_BIND_FLAG| unsafe {
            let mut r = None;
            d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: x.len() as u32, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: tipo.0 as u32, ..Default::default() }, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: x.as_ptr() as _, ..Default::default() }), Some(&mut r)).map(|_| r.unwrap())
        };
        let (pontos, passo) = Self::arrumar(b, p);
        let onde = |q: &[u8], i: usize| f32::from_le_bytes(q[i * 4..i * 4 + 4].try_into().unwrap());
        let (mut a, mut z) = ([f32::MAX; 3], [f32::MIN; 3]);
        for q in pontos.chunks_exact(passo) { for i in 0..3 { a[i] = a[i].min(onde(q, i)); z[i] = z[i].max(onde(q, i)) } }
        let meio: P3 = std::array::from_fn(|i| (a[i] + z[i]) / 2.0);
        // O raio vem dos pontos, e não da caixa: numa esfera a caixa sobraria mais da metade.
        let raio = pontos.chunks_exact(passo).map(|q| (0..3).map(|i| (onde(q, i) - meio[i]).powi(2)).sum::<f32>()).fold(0.0, f32::max).sqrt();
        Ok(Self { pontos: faz(&pontos, D3D11_BIND_VERTEX_BUFFER)?, indices: faz(&b[p.indices.clone()], D3D11_BIND_INDEX_BUFFER)?, passo: passo as u32, quantos: (p.indices.len() / if p.largo { 4 } else { 2 }) as u32, formato: if p.largo { DXGI_FORMAT_R32_UINT } else { DXGI_FORMAT_R16_UINT }, bola: (meio, raio) })
    }
    /// `dobrada` é a mesma malha com os ossos no lugar deles agora.
    pub unsafe fn desenhar(&self, c: &ID3D11DeviceContext, dobrada: Option<&Dobra>) {
        c.IASetVertexBuffers(0, 1, Some(&Some(dobrada.map_or(&self.pontos, |d| &d.pontos).clone())), Some(&self.passo), Some(&0));
        c.IASetIndexBuffer(&self.indices, self.formato, 0);
        c.DrawIndexed(self.quantos, 0, 0);
    }
}
/// Um pedaço preso a ossos: como foi feito, quem puxa cada ponto e o quanto, e onde ele está agora.
pub struct Dobra { feito: Vec<[f32; PASSO_MALHA / 4]>, puxa: Vec<([u32; 4], [f32; 4])>, pontos: ID3D11Buffer, agora: std::cell::RefCell<Vec<[f32; PASSO_MALHA / 4]>>, bola: std::cell::Cell<(P3, f32)> }
impl Dobra {
    pub fn nova(d: &ID3D11Device, b: &[u8], p: &Pedaco) -> Option<Self> {
        if p.marcas & 0x180_0000 != 0x180_0000 { return None }
        let (v, _) = Malha::arrumar(b, p);
        let feito: Vec<_> = v.chunks_exact(PASSO_MALHA).map(|q| std::array::from_fn(|i| f32::from_le_bytes(q[i * 4..i * 4 + 4].try_into().unwrap()))).collect();
        let conta = |ate: u32| CAMPOS.iter().filter(|c| p.marcas & c.0 != 0).map(|c| (c.0, c.1 * 4)).take_while(|c| c.0 != ate).map(|c| c.1).sum::<usize>();
        let (de, passo) = (conta(0x80_0000), conta(0));
        let u = |x: &[u8], i: usize| u32::from_le_bytes(x[de + i * 4..de + i * 4 + 4].try_into().unwrap());
        let puxa = b[p.pontos.clone()].chunks_exact(passo).map(|x| (std::array::from_fn(|i| u(x, i)), std::array::from_fn(|i| f32::from_bits(u(x, 4 + i))))).collect();
        let mut r = None;
        unsafe { d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of_val(&feito[..]) as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut r)).ok()? }
        Some(Self { agora: feito.clone().into(), feito, puxa, pontos: r?, bola: Default::default() })
    }
    /// O meio e o ponto mais longe, com os ossos onde estão agora.
    pub fn bola(&self) -> (P3, f32) { self.bola.get() }
    fn contas(&self, pele: &[M4]) {
        let mut agora = self.agora.borrow_mut();
        let (mut a, mut z) = ([f32::MAX; 3], [f32::MIN; 3]);
        for ((q, f), (ossos, pesos)) in agora.iter_mut().zip(&self.feito).zip(&self.puxa) {
            let mut m = [[0.0f32; 3]; 4];
            for k in 0..4 { if pesos[k] > 0.0 { if let Some(o) = pele.get(ossos[k] as usize) { for l in 0..4 { for c in 0..3 { m[l][c] += o[l][c] * pesos[k] } } } } }
            for c in 0..3 {
                q[c] = f[0] * m[0][c] + f[1] * m[1][c] + f[2] * m[2][c] + m[3][c];
                q[3 + c] = f[3] * m[0][c] + f[4] * m[1][c] + f[5] * m[2][c];
                q[6 + c] = f[6] * m[0][c] + f[7] * m[1][c] + f[8] * m[2][c];
                a[c] = a[c].min(q[c]); z[c] = z[c].max(q[c]);
            }
        }
        let meio: P3 = std::array::from_fn(|i| (a[i] + z[i]) / 2.0);
        self.bola.set((meio, agora.iter().map(|q| (0..3).map(|i| (q[i] - meio[i]).powi(2)).sum::<f32>()).fold(0.0, f32::max).sqrt()));
    }
    pub fn dobrar(&self, c: &ID3D11DeviceContext, pele: &[M4]) { self.contas(pele); unsafe { c.UpdateSubresource(&self.pontos, 0, None, self.agora.borrow().as_ptr() as _, 0, 0) } }
}
/// O passeio da câmera: trechos em fila, cada um com seus pontos no tempo.
#[derive(Default)]
pub struct Passeio { pub trechos: Vec<Trecho>, pub sorteia: bool }
pub struct Trecho { pub dura: f32, /** Quando, de onde, para onde, e o que é em cima. */ pub pontos: Vec<(f32, [P3; 3])> }
impl Passeio {
    pub fn ler(&mut self, j: &Value) {
        for p in j["paths"].as_array().into_iter().flatten() {
            let tres = |v: &Value| -> Option<P3> { numeros(v).get(..3)?.try_into().ok() };
            let pontos: Vec<_> = p["transforms"].as_array().into_iter().flatten().filter_map(|x| Some((numeros(&x["timestamp"]).first().copied().unwrap_or(0.0), [tres(&x["eye"])?, tres(&x["center"])?, tres(&x["up"]).unwrap_or([0.0, 1.0, 0.0])]))).collect();
            let dura = numeros(&p["duration"]).first().copied().unwrap_or(0.0).max(pontos.last().map_or(0.0, |p| p.0));
            if !pontos.is_empty() && dura > 0.0 { self.trechos.push(Trecho { dura, pontos }) }
        }
    }
    /// Onde a câmera está, e quanto a imagem aparece: ela apaga na troca de trecho.
    pub fn agora(&self, t: f32) -> Option<([P3; 3], f32)> {
        let total: f32 = self.trechos.iter().map(|x| x.dura).sum();
        if total <= 0.0 { return None }
        let (volta, mut t) = ((t / total) as usize, t % total);
        let mut ordem: Vec<usize> = (0..self.trechos.len()).collect();
        if self.sorteia { let mut s = volta as u32 * 7919 + 13; for i in (1..ordem.len()).rev() { s = s.wrapping_mul(1_103_515_245).wrapping_add(12345); ordem.swap(i, (s >> 16) as usize % (i + 1)) } }
        let k = ordem.into_iter().find(|i| { let d = self.trechos[*i].dura; if t < d { true } else { t -= d; false } })?;
        let x = &self.trechos[k];
        let i = x.pontos.iter().rposition(|p| p.0 <= t).unwrap_or(0); let (a, b) = (&x.pontos[i], &x.pontos[(i + 1).min(x.pontos.len() - 1)]);
        let q = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        let apaga = if self.trechos.len() > 1 { (t / 0.5).min((x.dura - t) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
        Some((std::array::from_fn(|l| std::array::from_fn(|c| a.1[l][c] + (b.1[l][c] - a.1[l][c]) * q)), apaga))
    }
}

pub fn ponto(p: P3, m: &M4) -> P3 { std::array::from_fn(|j| p[0] * m[0][j] + p[1] * m[1][j] + p[2] * m[2][j] + m[3][j]) }
fn menos(a: P3, b: P3) -> P3 { std::array::from_fn(|i| a[i] - b[i]) }
fn dentro(a: P3, b: P3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cruz(a: P3, b: P3) -> P3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn unitario(a: P3) -> P3 { let n = dentro(a, a).sqrt().max(1e-12); a.map(|x| x / n) }
/// De onde se olha, para onde, e o que é em cima.
pub fn olhar(de: P3, para: P3, cima: P3) -> M4 {
    let z = unitario(menos(de, para));
    let x = cruz(cima, z);
    let x = unitario(if dentro(x, x) < 1e-8 { cruz([0.0, 0.0, 1.0], z) } else { x });
    let y = cruz(z, x);
    [[x[0], y[0], z[0], 0.0], [x[1], y[1], z[1], 0.0], [x[2], y[2], z[2], 0.0], [-dentro(x, de), -dentro(y, de), -dentro(z, de), 1.0]]
}
/// A lente. O perto vale 0 e o longe vale 1, que é o que os shaders esperam.
pub fn lente(abertura: f32, aspecto: f32, perto: f32, longe: f32) -> M4 {
    let f = 1.0 / (abertura.to_radians() / 2.0).tan();
    [[f / aspecto, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0], [0.0, 0.0, longe / (perto - longe), -1.0], [0.0, 0.0, perto * longe / (perto - longe), 0.0]]
}
/// Para onde as faces apontam: o modelo só girado. O Engine não corrige quem está achatado, e medido nele é assim que a luz cai.
pub fn normais(m: &M4) -> Vec<f32> { (0..3).flat_map(|l| unitario([m[l][0], m[l][1], m[l][2]])).collect() }
/// Onde um ponto do mundo cai no recorte de uma luz de cone: de -1 a 1 depois de dividir. `aberto` é o cosseno de fora.
pub fn recorte(q: &M4, aberto: f32) -> M4 {
    let eixo = |k: usize| unitario([q[k][0], q[k][1], q[k][2]]);
    let e: P3 = [q[3][0], q[3][1], q[3][2]]; let c = aberto.clamp(0.02, 0.9999); let tg = (1.0 - c * c).sqrt() / c;
    let mut r = [[0.0; 4]; 4];
    for (i, (d, k)) in [(eixo(2), 1.0), (eixo(1), 1.0), ([0.0; 3], 0.0), (eixo(0), tg)].into_iter().enumerate() { for l in 0..3 { r[l][i] = d[l] * k } r[3][i] = -dentro(d, e) * k }
    r
}

/// Uma bola do mundo, em volta de tudo o que foi pedido.
pub fn em_volta(b: &[(P3, f32)]) -> Option<(P3, f32)> {
    let mut r = *b.first()?;
    for (c, q) in &b[1..] {
        let d = menos(*c, r.0); let n = dentro(d, d).sqrt();
        if n + q <= r.1 { continue }
        if n + r.1 <= *q { r = (*c, *q); continue }
        let novo = (n + r.1 + q) / 2.0; let k = (novo - r.1) / n.max(1e-9);
        r = (std::array::from_fn(|i| r.0[i] + d[i] * k), novo);
    }
    Some(r)
}
/// A fatia do que a câmera vê, de uma distância até outra, dentro de uma bola.
pub fn fatia(olho: P3, frente: P3, abertura: f32, aspecto: f32, de: f32, ate: f32) -> (P3, f32) {
    let t = (abertura.to_radians() / 2.0).tan(); let k = t * t * (1.0 + aspecto * aspecto);
    // O ponto à mesma distância dos cantos de perto e dos de longe.
    let m = ((de + ate) / 2.0 * (1.0 + k)).min(ate);
    let r = ((ate - m).powi(2) + ate * ate * k).sqrt();
    (std::array::from_fn(|i| olho[i] + frente[i] * m), r)
}
/// Uma folha da sombra: a cena vista da luz, só no pedaço da bola. `todos` são os que podem tapar.
pub fn da_luz(direcao: P3, bola: (P3, f32), todos: &[(P3, f32)], lado: f32) -> M4 {
    let cima = if direcao[1].abs() > 0.95 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let mut v = olhar([0.0; 3], direcao, cima);
    let c = ponto(bola.0, &v); let r = bola.1.max(1e-4);
    // Anda de ponto em ponto da folha, senão a beira da sombra treme quando a câmera mexe.
    let p = 2.0 * r / lado; let (x, y) = ((c[0] / p).floor() * p, (c[1] / p).floor() * p);
    let (mut perto, mut longe) = (c[2] - r, c[2] + r);
    for (q, s) in todos { let z = ponto(*q, &v)[2]; perto = perto.min(z - s); longe = longe.max(z + s) }
    (v[3][0], v[3][1], v[3][2]) = (-x, -y, -longe);
    vezes(&v, &escalar(1.0 / r, 1.0 / r, -1.0 / (longe - perto).max(1e-4)))
}
/// A bola encosta no quadrado desta folha?
pub fn cabe(b: (P3, f32), folha: &M4) -> bool { let c = ponto(b.0, folha); let k = (folha[0][0].powi(2) + folha[1][0].powi(2) + folha[2][0].powi(2)).sqrt(); c[0].abs() <= 1.0 + b.1 * k && c[1].abs() <= 1.0 + b.1 * k }

/// O que o Wallpaper Engine escreve na hora quando um shader pede as luzes. As contas de cada luz são as do próprio shader.
pub const LUZES: &str = r#"
#if LIGHTING
uniform vec4 v3_Cor[8];
uniform vec4 v3_Onde[8];
uniform vec4 v3_Mais[8];
uniform vec4 v3_Rumo[8];
uniform mat4 v3_Folha[3];
uniform vec4 v3_Grao;
uniform mat4 v3_Recorte;
Texture2D v3_Estampa : register(t11);
SamplerState v3_EstampaS : register(s11);
Texture2D v3_Sombra : register(t10);
SamplerComparisonState v3_SombraS : register(s10);
float v3_NaLuz(vec3 lugar, vec3 normal, vec3 luz) {
	float reto = saturate(dot(normal, luz)); float torto = sqrt(1.0 - reto * reto);
	for (int i = 0; i < 3; ++i) {
		float grao = v3_Grao[i];
		if (grao <= 0.0) continue;
		vec3 p = mul(vec4(lugar + normal * grao * (0.6 + 2.6 * torto), 1.0), v3_Folha[i]).xyz;
		if (max(abs(p.x), abs(p.y)) > 1.0 - 4.0 * v3_Grao.w) continue;
		vec2 uv = vec2((p.x * 0.5 + 0.5 + (float)i) / 3.0, 0.5 - p.y * 0.5);
		vec2 d = vec2(v3_Grao.w / 3.0, v3_Grao.w);
		float s = 0.0;
		for (int x = -2; x <= 2; ++x) for (int y = -2; y <= 2; ++y) s += v3_Sombra.SampleCmpLevelZero(v3_SombraS, uv + d * vec2((float)x, (float)y), p.z);
		return s / 25.0;
	}
	return 1.0;
}
vec3 PerformLighting_V1(vec3 lugar, vec3 albedo, vec3 normal, vec3 olho, vec3 tinta, vec3 f0, float aspero, float metal) {
	vec3 r = CAST3(0.0);
	for (int i = 0; i < 8; ++i) {
		if (v3_Cor[i].w == 1.0) {
			vec3 l = -v3_Rumo[i].xyz;
			float s = v3_Mais[i].y > 0.0 ? v3_NaLuz(lugar, normal, l) : 1.0;
			r += ComputePBRLightShadowInfinite(normal, l, olho, albedo, v3_Cor[i].rgb, tinta, f0, aspero, metal, s);
		} else if (v3_Cor[i].w >= 2.0) {
			vec3 d = v3_Onde[i].xyz - lugar, cor = v3_Cor[i].rgb; float s = 1.0;
			// Com recorte, quem dá a forma do cone é a imagem.
			if (v3_Mais[i].y > 0.0) {
				vec4 q = mul(vec4(lugar, 1.0), v3_Recorte); vec2 uv = q.xy / max(q.w, 0.0001);
				s = q.w > 0.0 && max(abs(uv.x), abs(uv.y)) <= 1.0 ? 1.0 : 0.0;
				cor *= v3_Estampa.SampleLevel(v3_EstampaS, uv * vec2(0.5, -0.5) + 0.5, 0.0).rgb;
			} else if (v3_Cor[i].w == 3.0) s = smoothstep(v3_Mais[i].z, v3_Mais[i].w, dot(normalize(-d), v3_Rumo[i].xyz));
			// Um tubo ilumina a partir do ponto dele mais perto daqui.
			if (v3_Cor[i].w == 4.0) d += v3_Rumo[i].xyz * saturate(-dot(d, v3_Rumo[i].xyz) / max(dot(v3_Rumo[i].xyz, v3_Rumo[i].xyz), 0.0001));
			if (s > 0.0) r += ComputePBRLightShadow(normal, d, olho, albedo, cor * s, v3_Onde[i].w, v3_Mais[i].x, tinta, f0, aspero, metal, 1.0);
		}
	}
	return r;
}
#endif
"#;
/// Só o lugar importa para fazer sombra.
pub const SOMBRA: [&str; 2] = ["uniform mat4 g_ModelViewProjectionMatrix;\nattribute vec3 a_Position;\nvoid main() { gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix); }", "void main() { gl_FragColor = vec4(1.0, 1.0, 1.0, 1.0); }"];

#[cfg(test)]
mod testes {
    use super::*;
    fn perto(a: f32, b: f32) -> bool { (a - b).abs() < 1e-3 }
    #[test] fn le_modelos() {
        let mut b = b"MDLV0023\0".to_vec();
        for x in [15u32, 1, 2] { b.extend(x.to_le_bytes()) }
        for largo in [false, true] {
            b.extend(b"materials/a.json\0"); b.extend((largo as u32).to_le_bytes());
            for x in [-1.0f32, -1.0, 0.0, 1.0, 1.0, 0.0] { b.extend(x.to_le_bytes()) }
            b.extend(15u32.to_le_bytes()); b.extend(144u32.to_le_bytes()); b.extend([7; 144]);
            if largo { b.extend(12u32.to_le_bytes()); for i in 0..3u32 { b.extend(i.to_le_bytes()) } } else { b.extend(6u32.to_le_bytes()); for i in 0..3u16 { b.extend(i.to_le_bytes()) } }
            b.extend([0; 6]);
        }
        let p = pedacos(&b).unwrap();
        assert_eq!((p.len(), p[0].largo, p[1].largo, p[1].pontos.len(), p[1].indices.len()), (2, false, true, 144, 12));
        // Um índice que aponta para fora não pode chegar na placa de vídeo.
        let i = p[0].indices.start; let mut torto = b.clone(); torto[i] = 9;
        assert!(pedacos(&torto).is_err());
        // As versões antigas dizem uma vez só o que cada ponto traz, e podem ter duas roupas.
        let mut v = b"MDLV0004\0".to_vec();
        for x in [9u32, 2, 1] { v.extend(x.to_le_bytes()) }
        v.extend(b"a.json\0b.json\0"); v.extend(0u32.to_le_bytes()); v.extend(60u32.to_le_bytes()); v.extend([0; 60]); v.extend(6u32.to_le_bytes()); v.extend([0, 0, 1, 0, 2, 0]);
        let p = pedacos(&v).unwrap(); assert_eq!((p.len(), p[0].materiais[1].as_str(), p[0].pontos.len()), (1, "b.json", 60));
        v[9] = 0x49; assert!(pedacos(&v).is_err());
        for n in 0..b.len() - 7 { assert!(pedacos(&b[..n]).is_err(), "cortado em {n}") }
    }
    #[test] fn a_lente_poe_cada_coisa_no_lugar() {
        let v = vezes(&olhar([0.0, 0.0, 2.3], [0.0; 3], [0.0, 1.0, 0.0]), &lente(50.0, 16.0 / 9.0, 0.01, 10000.0));
        let q = |p: P3| { let r: [f32; 4] = std::array::from_fn(|j| p[0] * v[0][j] + p[1] * v[1][j] + p[2] * v[2][j] + v[3][j]); [r[0] / r[3], r[1] / r[3], r[2] / r[3]] };
        assert!(q([0.0; 3])[0].abs() < 1e-5 && perto(q([0.0, 1.0725, 0.0])[1], 1.0) && perto(q([1.9067, 0.0, 0.0])[0], 1.0));
        assert!(perto(q([0.0, 0.0, 2.29])[2], 0.0) && q([0.0, 0.0, -100.0])[2] > q([0.0, 0.0, -3.0])[2] && q([0.0, 0.0, -9000.0])[2] < 1.0);
    }
    #[test] fn a_camera_passeia() {
        let mut p = Passeio::default();
        p.ler(&serde_json::json!({ "paths": [{ "duration": 10, "transforms": [{ "timestamp": 0, "eye": "0 0 0", "center": "0 0 -1", "up": "0 1 0" }, { "timestamp": 10, "eye": "10 0 0", "center": "10 0 -1", "up": "0 1 0" }] }, { "duration": 4, "transforms": [{ "timestamp": 0, "eye": "0 5 0", "center": "0 0 0" }] }, { "transforms": [] }] }));
        assert_eq!(p.trechos.len(), 2);
        let (a, luz) = p.agora(5.0).unwrap(); assert!(perto(a[0][0], 5.0) && luz == 1.0);
        assert!(p.agora(10.0).unwrap().1 < 0.01 && perto(p.agora(12.0).unwrap().0[0][1], 5.0) && perto(p.agora(14.0 + 5.0).unwrap().0[0][0], 5.0));
        p.sorteia = true; for i in 0..40 { assert!(p.agora(i as f32 * 1.7).is_some()) }
        assert!(Passeio::default().agora(3.0).is_none());
    }
    #[test] fn a_luz_ve_quem_tapa_antes() {
        let d = unitario([1.0, -0.2, 0.3]); let bola = ([0.5, 0.0, -3.0], 2.0); let planeta = ([-20.0, 0.0, -9.0], 1.5);
        let m = da_luz(d, bola, &[planeta], 2048.0);
        let (a, b) = (ponto(planeta.0, &m), ponto(bola.0, &m));
        assert!(a[2] < b[2] && a[2] > 0.0 && b[2] < 1.0 && b[0].abs() < 0.01 && b[1].abs() < 0.01, "{a:?} {b:?}");
        assert!(cabe(bola, &m) && !cabe(([0.0, 30.0, 0.0], 1.0), &m));
        let v = em_volta(&[([0.0; 3], 1.0), ([4.0, 0.0, 0.0], 1.0)]).unwrap(); assert!(perto(v.0[0], 2.0) && perto(v.1, 3.0));
    }
}
