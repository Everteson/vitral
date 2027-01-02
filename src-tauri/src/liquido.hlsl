// A janela escorre até o ícone dela no dock, e volta. Aqui o alvo está sempre embaixo; quem chama vira os eixos quando o dock é de lado.
cbuffer C : register(b0) { float4 tela; float4 janela; float4 alvo; float4 tinta; };  // tela: largura, altura, parte do caminho, segundos. alvo: x, y, lado do ícone, e 1 para o tema de pixels. tinta.a: 0 embaixo, 1 à direita, 2 à esquerda
Texture2D foto : register(t0); SamplerState liso : register(s0);
float4 vs(uint i : SV_VertexID) : SV_Position { return float4((i & 1) * 4.0 - 1, 1 - (i >> 1) * 4.0, 0, 1); }

static float n, topo, base;
float suave(float a) { a = saturate(a); return a * a * (3 - 2 * a); }
float sorte(float2 p) { return frac(sin(dot(p, float2(127.1, 311.7))) * 43758.5453); }
/// O meio e a meia largura da forma nesta altura.
void forma(float y, out float cx, out float w) {
    float t = tela.z, s = tela.w, de = janela.y + janela.w * 0.08, f = suave((y - de) / max(alvo.y - de, 1)) * n;
    cx = lerp(janela.x + janela.z * 0.5, alvo.x, f); w = lerp(janela.z * 0.5, alvo.z * 0.36, pow(f, 0.8));
    if (alvo.w < 0.5) {
        float vivo = n * (1 - smoothstep(0.82, 1, t)), e = alvo.z / 46;
        float gota = exp(-pow((y - (base - alvo.z * 0.5)) / (alvo.z * 0.62), 2)), pescoco = exp(-pow((y - lerp(topo, base, 0.68)) / (0.2 * (base - topo) + 20 * e), 2));
        w += gota * alvo.z * 0.34 * vivo * smoothstep(0.15, 0.5, t); w *= 1 - 0.26 * pescoco * vivo;
        cx += sin(y * 0.016 / e - s * 8) * 11 * e * vivo * (1 - gota * 0.6); w += (sin(y * 0.027 / e + s * 9) * 5 + sin(y * 0.051 / e - s * 13) * 2.5) * e * vivo;
    }
}
/// Negativo dentro, positivo fora, em pixels.
float campo(float2 p, out float cx, out float w) {
    forma(clamp(p.y, topo, base), cx, w);
    float r = alvo.w > 0.5 ? 0 : min(lerp(8, w * 0.96, n), max((base - topo) * 0.5, 1));
    float2 q = float2(abs(p.x - cx) - w + r, abs(p.y - (topo + base) * 0.5) - (base - topo) * 0.5 + r);
    return length(max(q, 0)) + min(max(q.x, q.y), 0) - r;
}
float4 ler(float2 uv) { uv = saturate(uv); return foto.SampleLevel(liso, tinta.a < 0.5 ? uv : tinta.a < 1.5 ? uv.yx : float2(1 - uv.y, uv.x), 0); }
float4 ps(float4 onde : SV_Position) : SV_Target {
    float t = tela.z, s = tela.w, e = alvo.z / 46, b = 1;
    float2 o = tinta.a < 0.5 ? onde.xy : tinta.a < 1.5 ? onde.yx : float2(onde.y, tela.x - onde.x), p = o;
    if (alvo.w > 0.5) { b = floor(lerp(4, 22, suave(t * 1.3)) / 2) * 2 * max(1, floor(e)); p = (floor(p / b) + 0.5) * b; }
    n = suave(t / 0.42); base = lerp(janela.y + janela.w, alvo.y + alvo.z * 0.34, suave(t / 0.6)); topo = lerp(janela.y, alvo.y - alvo.z * 0.34, pow(suave((t - 0.22) / 0.78), 1.25));
    float cx, w, a1, a2, d = campo(p, cx, w);
    if (d > 1.5) return 0;
    float2 uv = float2((p.x - cx) / (2 * w) + 0.5, (p.y - topo) / max(base - topo, 1));
    if (alvo.w > 0.5) {
        float4 c = ler(uv);
        c.rgb = lerp(floor(c.rgb * lerp(32, 6, n) + 0.5) / lerp(32, 6, n), tinta.rgb, 0.35 * n);
        float a = step(d, 0) * step(suave((t - 0.45) / 0.55) * 0.9, sorte(floor(o / b))) * (t < 0.98);
        return float4(c.rgb * a, max(c.a, n) * a);
    }
    float2 fora = normalize(float2(campo(p + float2(1.5, 0), a1, a2) - d, campo(p + float2(0, 1.5), a1, a2) - d) + 1e-5);
    float beira = smoothstep(-clamp(w * 0.55, 8 * e, 46 * e), 0, d) * n;
    float2 dobra = -fora * beira * beira * 0.085 + float2(sin(p.y * 0.03 / e + s * 7), cos(p.x * 0.03 / e - s * 6)) * 0.006 * n;
    float4 c = ler(uv + dobra);
    c.r = ler(uv + dobra * 1.1).r; c.b = ler(uv + dobra * 0.9).b;
    // Uma janela de vidro não traz o que estava atrás dela: o líquido preenche.
    c = float4(c.rgb + tinta.rgb * 0.4 * (1 - c.a) * n * 0.6, c.a + (1 - c.a) * n * 0.6);
    c.rgb = lerp(c.rgb, tinta.rgb, n * (0.16 + 0.5 * suave((t - 0.35) / 0.5)));
    float luz = max(dot(fora, normalize(float2(-0.55, -0.85))), 0), volta = max(dot(fora, normalize(float2(0.6, 0.8))), 0);
    c.rgb += pow(beira, 3) * (0.12 + 0.85 * luz * luz + 0.3 * volta * volta) * lerp(1, tinta.rgb + 0.35, 0.3);
    c.rgb += exp(-pow((p.x - cx + w * 0.45) / (w * 0.13 + 2), 2)) * n * 0.2 * smoothstep(0.3, 0.7, t);
    float a = (1 - smoothstep(-0.8, 0.8, d)) * lerp(1, 0.9, n) * (1 - smoothstep(0.95, 1, t));
    return float4(min(c.rgb, 1) * a, c.a * a);
}
