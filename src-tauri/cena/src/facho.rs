//! O facho de luz: o ar aceso em volta de uma lâmpada, somado ao longo do olhar até a primeira coisa cheia que ele encontra.
use windows::{core::*, Win32::Graphics::{Direct3D::Fxc::D3DCompile, Direct3D11::*}};
use crate::valor::M4;

/// Uma lâmpada pronta para o shader. `cone` é o cosseno por fora e por dentro; de ponto, fica em -2, e o sol em -3.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lampada { pub onde: [f32; 3], pub raio: f32, pub frente: [f32; 3], pub expoente: f32, pub cor: [f32; 3], pub densidade: f32, pub cone: [f32; 2], pub sombra: bool, pub estampa: bool }
/// As três folhas de sombra do sol, para o ar também ficar no escuro.
pub struct Sombra<'a> { pub vista: &'a ID3D11ShaderResourceView, pub compara: &'a ID3D11SamplerState, pub folhas: &'a [f32], pub grao: &'a [f32] }
pub struct Facho { vs: ID3D11VertexShader, ps: ID3D11PixelShader, dados: ID3D11Buffer }

const TEXTO: &str = r"
cbuffer C : register(b0) { row_major float4x4 volta; float4 olho, onde, frente, cor, cone, grao; row_major float4x4 folha[3], recorte; };
Texture2D<float> funda : register(t0), escuro : register(t1); Texture2D estampa : register(t2);
SamplerComparisonState compara : register(s1); SamplerState mole : register(s2);
struct P { float4 lugar : SV_Position; float2 q : Q; };
P canto(uint i : SV_VertexID) { P p; float2 u = float2(i & 1, i >> 1); p.q = float2(u.x * 2 - 1, 1 - u.y * 2); p.lugar = float4(p.q, 0, 1); return p; }
float4 sai(float3 r) { float forte = max(r.r, max(r.g, r.b)); return float4(r / max(forte, 1e-4), 1 - exp(-forte)); }
float na_luz(float3 v) {
  for (int i = 0; i < 3; i++) {
    if (grao[i] <= 0) continue;
    float3 q = mul(float4(v, 1), folha[i]).xyz;
    if (max(abs(q.x), abs(q.y)) > 0.99) continue;
    return escuro.SampleCmpLevelZero(compara, float2((q.x * 0.5 + 0.5 + i) / 3, 0.5 - q.y * 0.5), q.z);
  }
  return 1;
}
float4 luz(P p) : SV_Target {
  float4 fim = mul(float4(p.q, funda.Load(int3(p.lugar.xy, 0)), 1), volta);
  if (cone.x < -2.5) {
    // O sol enche o ar todo, até 100 de distância. O que muda de um ponto a outro é quanto do caminho está na sombra.
    float4 de = mul(float4(p.q, 0, 1), volta); float3 v = de.xyz / de.w, r = fim.xyz / fim.w - v; float ate = length(r); r /= max(ate, 1e-6); ate = min(ate, 100);
    float claro = 1;
    if (cone.z > 0) {
      // Só vale a pena olhar até onde há folha de sombra; o resto está claro.
      float curto = min(ate, cone.w), passo = curto / 48, s = 0; v += r * passo * frac(52.9829189 * frac(dot(p.lugar.xy, float2(0.06711056, 0.00583715))));
      for (int k = 0; k < 48; k++) { s += na_luz(v); v += r * passo; }
      claro = pow(saturate((s / 48 * curto + ate - curto) / max(ate, 1e-6)), 1.5);
    }
    return sai((1 - exp(-cor.w * ate * 0.03)) * 0.25 * claro * cor.rgb);
  }
  float3 rumo = fim.xyz / fim.w - olho.xyz; float ate = length(rumo); rumo /= max(ate, 1e-6);
  // Onde o olhar entra na bola de luz e onde sai.
  float3 m = olho.xyz - onde.xyz; float b = dot(m, rumo), d = b * b - dot(m, m) + onde.w * onde.w;
  if (d <= 0) discard;
  d = sqrt(d); float a = max(-b - d, 0), z = min(-b + d, ate);
  if (z <= a) discard;
  // Três passos, ou vinte e quatro com recorte: medido no Engine, ponto a ponto, na qualidade que ele usa de fábrica.
  bool ponto = cone.x < -1.5, corte = cone.z > 0; int n = corte ? 24 : 3; float3 soma = 0;
  if (!ponto) {
    // Dentro do cone, que termina reto na distância do raio.
    float vf = dot(rumo, frente.xyz), mf = dot(m, frente.xyz), k = cone.x * cone.x, a2 = vf * vf - k, b2 = mf * vf - k * dot(m, rumo), c2 = mf * mf - k * dot(m, m), q = b2 * b2 - a2 * c2;
    a = 0; z = ate;
    if (abs(vf) > 1e-6) { float t0 = -mf / vf, t1 = (onde.w - mf) / vf; a = max(a, min(t0, t1)); z = min(z, max(t0, t1)); } else if (mf < 0 || mf > onde.w) discard;
    if (a2 < 0) { if (q <= 0) discard; q = sqrt(q); a = max(a, (-b2 + q) / a2); z = min(z, (-b2 - q) / a2); }
    else if (q > 0) { q = sqrt(q); float t0 = (-b2 - q) / a2, t1 = (-b2 + q) / a2; if (vf > 0) a = max(a, t1); else z = min(z, t0); }
    if (z <= a) discard;
  }
  for (int i = 1; i <= n; i++) {
    float3 v = m + rumo * lerp(a, z, i / (n + 1.0)); float l = length(v);
    float3 c = 1;
    if (corte) { float4 q = mul(float4(v + onde.xyz, 1), recorte); c = estampa.SampleLevel(mole, q.xy / max(q.w, 1e-4) * float2(0.525, -0.525) + 0.5, 0).rgb; }
    else if (!ponto) c = smoothstep(cone.x, cone.y, dot(v / max(l, 1e-6), frente.xyz));
    soma += pow(saturate(1 - l / onde.w), max(frente.w, 1e-3)) * c;
  }
  return sai((1 - exp(-cor.w * (z - a) / onde.w * (ponto ? 0.5 : 1))) * 0.25 * soma / n * cor.rgb);
}";

impl Facho {
    pub fn novo(d: &ID3D11Device) -> Result<Self> {
        unsafe {
            let faz = |nome: PCSTR, alvo: PCSTR| { let mut c = None; D3DCompile(TEXTO.as_ptr() as _, TEXTO.len(), PCSTR::null(), None, None, nome, alvo, 0, 0, &mut c, None)?; let c = c.unwrap(); Ok::<_, Error>(std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec()) };
            let (mut vs, mut ps, mut dados) = (None, None, None);
            d.CreateVertexShader(&faz(s!("canto"), s!("vs_4_0"))?, None, Some(&mut vs))?;
            d.CreatePixelShader(&faz(s!("luz"), s!("ps_4_0"))?, None, Some(&mut ps))?;
            d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 416, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut dados))?;
            Ok(Self { vs: vs.unwrap(), ps: ps.unwrap(), dados: dados.unwrap() })
        }
    }
    /// Quem chama já deixou a folha, a mistura e o corte no lugar. `volta` leva da tela para o mundo.
    pub fn acender(&self, c: &ID3D11DeviceContext, funda: &ID3D11ShaderResourceView, volta: &M4, olho: [f32; 3], l: &Lampada, sombra: Option<&Sombra>, estampa: Option<(&ID3D11ShaderResourceView, &ID3D11SamplerState, &M4)>) {
        let mut x = [0f32; 104];
        for i in 0..4 { x[i * 4..i * 4 + 4].copy_from_slice(&volta[i]) }
        for (i, (v, w)) in [(olho, 0.0), (l.onde, l.raio), (l.frente, l.expoente), (l.cor, l.densidade)].into_iter().enumerate() { x[16 + i * 4..19 + i * 4].copy_from_slice(&v); x[19 + i * 4] = w }
        x[32..34].copy_from_slice(&l.cone);
        let (sombra, estampa) = (sombra.filter(|_| l.sombra), estampa.filter(|_| l.estampa));
        if let Some(s) = sombra {
            x[34] = 1.0; x[36..40].copy_from_slice(s.grao); x[40..88].copy_from_slice(s.folhas);
            // O alcance das folhas a partir do olho: a maior delas, de ponta a ponta.
            x[35] = (0..3).filter(|i| s.grao[*i] > 0.0).map(|i| { let f = &s.folhas[i * 16..]; let k = (f[0] * f[0] + f[4] * f[4] + f[8] * f[8]).sqrt().max(1e-6); let meio = [0, 1].map(|c| f[c] * olho[0] + f[4 + c] * olho[1] + f[8 + c] * olho[2] + f[12 + c]); (1.0 + meio[0].abs().max(meio[1].abs())) * 1.5 / k }).fold(1e-3, f32::max);
        }
        if let Some((_, _, r)) = estampa { x[34] = 1.0; x[88..104].copy_from_slice(r.as_flattened()) }
        unsafe {
            c.UpdateSubresource(&self.dados, 0, None, x.as_ptr() as _, 0, 0);
            c.IASetInputLayout(None); c.VSSetShader(&self.vs, None); c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.dados.clone())])); c.PSSetShaderResources(0, Some(&[Some(funda.clone()), sombra.map(|s| s.vista.clone()), estampa.map(|e| e.0.clone())])); c.PSSetSamplers(1, Some(&[sombra.map(|s| s.compara.clone()), estampa.map(|e| e.1.clone())]));
            c.Draw(4, 0);
            c.PSSetShaderResources(0, Some(&[const { None }; 3]));
        }
    }
}
