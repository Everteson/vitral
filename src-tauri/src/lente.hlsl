// A borda do vidro: cada ponto da faixa mostra o que está mais para dentro, como numa lente de borda redonda.
cbuffer Peca : register(b0) { float4 tela; float4 peca; float4 forma; };  // tela: largura, altura, e de onde a folha começa nela. forma: raio do canto, faixa, desvio, tem programas
Texture2D mesa : register(t0); Texture2D programas : register(t1); SamplerState liso : register(s0);

float4 vs(uint i : SV_VertexID) : SV_Position {
    float2 p = peca.xy + peca.zw * float2(i & 1, i >> 1);
    return float4(p.x / tela.x * 2 - 1, 1 - p.y / tela.y * 2, 0, 1);
}
float3 ler(float2 p) {
    float2 uv = (p + tela.zw) / tela.xy;
    float3 c = mesa.SampleLevel(liso, uv, 0).rgb;
    if (forma.w > 0) { float4 j = programas.SampleLevel(liso, uv, 0); c = j.rgb + c * (1 - j.a); }
    return c;
}
float4 ps(float4 onde : SV_Position) : SV_Target {
    float2 meio = peca.zw * 0.5, p = onde.xy - peca.xy - meio, lado = float2(p.x < 0 ? -1 : 1, p.y < 0 ? -1 : 1);
    float raio = min(forma.x, min(meio.x, meio.y));
    float2 q = abs(p) - (meio - raio);
    float fundo = raio - length(max(q, 0)) - min(max(q.x, q.y), 0);
    float f = saturate(fundo / forma.y);
    if (f >= 1) return 0;
    // Para fora da peça: reto nos lados, em leque nos cantos.
    float2 fora = (q.x > 0 && q.y > 0) ? normalize(q) : (q.x > q.y ? float2(1, 0) : float2(0, 1));
    float puxa = forma.z * (1 - sqrt(saturate(1 - (1 - f) * (1 - f))));
    float2 d = fora * lado * puxa;
    // Cada cor dobra um pouco diferente, como no vidro de verdade.
    float3 c = float3(ler(onde.xy - d * 0.94).r, ler(onde.xy - d).g, ler(onde.xy - d * 1.06).b);
    float a = 1 - smoothstep(0.35, 1, f);
    return float4(c * a, a);
}
