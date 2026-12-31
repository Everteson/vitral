//! Os ajustes da pessoa em cada papel de parede: a conta do encaixe e da cor, e a cópia para a janela que aplica os dois.
use windows::{core::*, Win32::{Foundation::E_FAIL, Graphics::{Direct3D::{Fxc::*, *}, Direct3D11::*, Dxgi::Common::*}}};
use crate::config::Ajuste;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo { Cobrir, Ajustar, Esticar, Centralizar, Livre }
/// Sem escolha da pessoa, vale o "Encher a tela" de sempre.
pub fn modo(a: &Ajuste, encher: bool) -> Modo {
    match a.encaixe.as_str() { "cobrir" => Modo::Cobrir, "ajustar" => Modo::Ajustar, "esticar" => Modo::Esticar, "centralizar" => Modo::Centralizar, "livre" => Modo::Livre, _ if encher => Modo::Cobrir, _ => Modo::Ajustar }
}
/// Onde a imagem inteira fica na janela: [esquerda, topo, largura, altura], podendo passar das bordas.
pub fn encaixar(a: &Ajuste, encher: bool, (vl, va): (u32, u32), (l, al): (i32, i32)) -> [f32; 4] {
    let (vl, va, l, al) = (vl.max(1) as f32, va.max(1) as f32, l.max(1) as f32, al.max(1) as f32);
    let (cobrir, m) = ((l / vl).max(al / va), modo(a, encher));
    let (w, h) = match m { Modo::Cobrir => (vl * cobrir, va * cobrir), Modo::Ajustar => { let e = (l / vl).min(al / va); (vl * e, va * e) } Modo::Esticar => (l, al), Modo::Centralizar => (vl, va), Modo::Livre => { let e = cobrir * a.zoom / 100.0; (vl * e, va * e) } };
    // Na posição, 100 leva o meio da imagem até a borda da tela, ou anda metade dela quando é maior que a tela.
    let (dx, dy) = if m == Modo::Livre { (a.x / 100.0 * w.max(l) / 2.0, a.y / 100.0 * h.max(al) / 2.0) } else { (0.0, 0.0) };
    [(l - w) / 2.0 + dx, (al - h) / 2.0 + dy, w, h]
}
/// O ponto da janela em que o mouse está, na imagem (de 0 a 1).
pub fn voltar([x, y, w, h]: [f32; 4], inverter: bool, (px, py): (f32, f32)) -> [f32; 2] {
    let (u, v) = (((px - x) / w).clamp(0.0, 1.0), ((py - y) / h).clamp(0.0, 1.0));
    [if inverter { 1.0 - u } else { u }, v]
}
pub fn cor_neutra(a: &Ajuste) -> bool { a.brilho == 100.0 && a.contraste == 100.0 && a.saturacao == 100.0 && a.matiz == 0.0 }
/// Brilho, contraste, saturação e matiz numa conta só, igual aos filtros do CSS na mesma ordem. Cada linha: vermelho, verde, azul e soma.
pub fn matriz(a: &Ajuste) -> [[f32; 4]; 3] {
    let depois = |m: [[f32; 3]; 3], x: [[f32; 4]; 3]| -> [[f32; 4]; 3] { std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| m[i][k] * x[k][j]).sum())) };
    let (b, k, s) = (a.brilho / 100.0, a.contraste / 100.0, a.saturacao / 100.0);
    let base: [[f32; 4]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| if j == i { b * k } else if j == 3 { (1.0 - k) / 2.0 } else { 0.0 }));
    let sat = [[0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s], [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s]];
    let (n, c) = a.matiz.to_radians().sin_cos();
    let gira = [[0.213 + c * 0.787 - n * 0.213, 0.715 - c * 0.715 - n * 0.715, 0.072 - c * 0.072 + n * 0.928], [0.213 - c * 0.213 + n * 0.143, 0.715 + c * 0.285 + n * 0.140, 0.072 - c * 0.072 - n * 0.283], [0.213 - c * 0.213 - n * 0.787, 0.715 - c * 0.715 + n * 0.715, 0.072 + c * 0.928 + n * 0.072]];
    depois(gira, depois(sat, base))
}
/// Numa página, os mesmos ajustes em CSS: o filtro, a escala e quanto ela anda. A página tem o tamanho da tela.
pub fn css(a: &Ajuste, (l, al): (i32, i32)) -> serde_json::Value {
    let [x, y, w, h] = encaixar(a, true, (l as u32, al as u32), (l, al));
    let filtro = [("brightness", a.brilho, 100.0, "%"), ("contrast", a.contraste, 100.0, "%"), ("saturate", a.saturacao, 100.0, "%"), ("hue-rotate", a.matiz, 0.0, "deg")].iter().filter(|f| f.1 != f.2).map(|f| format!("{}({}{})", f.0, f.1, f.3)).collect::<Vec<_>>().join(" ");
    serde_json::json!({ "filtro": filtro, "sx": w / l.max(1) as f32 * if a.inverter { -1.0 } else { 1.0 }, "sy": h / al.max(1) as f32, "dx": x + w / 2.0 - l as f32 / 2.0, "dy": y + h / 2.0 - al as f32 / 2.0 })
}

// ---------- a cópia ----------
const SHADER: &str = "cbuffer C : register(b0) { float4 r, g, b, vira; };
Texture2D t : register(t0); SamplerState s : register(s0);
struct V { float4 p : SV_Position; float2 uv : TEXCOORD0; };
V vertice(uint i : SV_VertexID) { float2 q = float2(i & 1, i >> 1); V o; o.p = float4(q.x * 2 - 1, 1 - q.y * 2, 0, 1); o.uv = float2(vira.x > 0 ? 1 - q.x : q.x, q.y); return o; }
float4 ponto(V v) : SV_Target { float4 c = float4(t.Sample(s, v.uv).rgb, 1); return float4(saturate(float3(dot(r, c), dot(g, c), dot(b, c))), 1); }";
unsafe fn compilar(entrada: PCSTR, alvo: PCSTR) -> Result<Vec<u8>> {
    let mut c = None;
    D3DCompile(SHADER.as_ptr() as _, SHADER.len(), PCSTR::null(), None, None, entrada, alvo, 0, 0, &mut c, None)?;
    let c = c.ok_or(E_FAIL)?;
    Ok(std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec())
}
/// Desenha uma textura num retângulo da janela, com a cor acertada. Só nasce quando algum ajuste pede.
pub struct Passe { v: ID3D11VertexShader, p: ID3D11PixelShader, amostra: ID3D11SamplerState, contas: ID3D11Buffer, /** Grava à parte, para não mexer no estado que a cena deixou na placa. */ a_parte: ID3D11DeviceContext }
impl Passe {
    pub unsafe fn novo(d: &ID3D11Device) -> Result<Self> {
        let (mut v, mut p, mut amostra, mut contas, mut a_parte) = (None, None, None, None, None);
        d.CreateVertexShader(&compilar(s!("vertice"), s!("vs_4_0"))?, None, Some(&mut v))?;
        d.CreatePixelShader(&compilar(s!("ponto"), s!("ps_4_0"))?, None, Some(&mut p))?;
        d.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut amostra))?;
        d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 64, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut contas))?;
        d.CreateDeferredContext(0, Some(&mut a_parte))?;
        Ok(Self { v: v.ok_or(E_FAIL)?, p: p.ok_or(E_FAIL)?, amostra: amostra.ok_or(E_FAIL)?, contas: contas.ok_or(E_FAIL)?, a_parte: a_parte.ok_or(E_FAIL)? })
    }
    /// O que sobra da janela fica preto.
    pub unsafe fn desenhar(&self, d: &ID3D11Device, c: &ID3D11DeviceContext, fonte: &ID3D11Texture2D, tela: &ID3D11Texture2D, [x, y, w, h]: [f32; 4], a: &Ajuste) -> Result<()> {
        let (mut de, mut para, mut lista) = (None, None, None);
        d.CreateShaderResourceView(fonte, None, Some(&mut de))?;
        d.CreateRenderTargetView(tela, None, Some(&mut para))?;
        let m = matriz(a);
        let contas = [m[0], m[1], m[2], [a.inverter as u8 as f32, 0.0, 0.0, 0.0]];
        let q = &self.a_parte;
        q.UpdateSubresource(&self.contas, 0, None, contas.as_ptr() as _, 0, 0);
        q.ClearRenderTargetView(para.as_ref().ok_or(E_FAIL)?, &[0.0, 0.0, 0.0, 1.0]);
        q.OMSetRenderTargets(Some(&[para]), None);
        q.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]));
        q.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        q.VSSetShader(&self.v, None);
        q.VSSetConstantBuffers(0, Some(&[Some(self.contas.clone())]));
        q.PSSetShader(&self.p, None);
        q.PSSetConstantBuffers(0, Some(&[Some(self.contas.clone())]));
        q.PSSetShaderResources(0, Some(&[de]));
        q.PSSetSamplers(0, Some(&[Some(self.amostra.clone())]));
        q.Draw(4, 0);
        q.FinishCommandList(false, Some(&mut lista))?;
        c.ExecuteCommandList(lista.as_ref().ok_or(E_FAIL)?, true);
        Ok(())
    }
}
/// O que a cópia precisa guardar de um quadro para o outro.
#[derive(Default)]
pub struct Copia { pub a: Ajuste, pub(super) passe: Option<Passe>, pub(super) meio: Option<(ID3D11Texture2D, (u32, u32))> }
impl Copia {
    /// Onde o vídeo é decodificado, no tamanho dele, antes de ir para a janela.
    pub unsafe fn meio(&mut self, d: &ID3D11Device, (l, a): (u32, u32)) -> Result<ID3D11Texture2D> {
        if let Some((t, _)) = self.meio.as_ref().filter(|m| m.1 == (l, a)) { return Ok(t.clone()) }
        let mut t = None;
        d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: l.max(1), Height: a.max(1), MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, ..Default::default() }, None, Some(&mut t))?;
        let t = t.ok_or(E_FAIL)?;
        self.meio = Some((t.clone(), (l, a)));
        Ok(t)
    }
    pub unsafe fn desenhar(&mut self, d: &ID3D11Device, c: &ID3D11DeviceContext, fonte: &ID3D11Texture2D, tela: &ID3D11Texture2D, onde: [f32; 4]) -> Result<()> {
        if self.passe.is_none() { self.passe = Some(Passe::novo(d)?) }
        self.passe.as_ref().ok_or(E_FAIL)?.desenhar(d, c, fonte, tela, onde, &self.a)
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    fn com(f: impl FnOnce(&mut Ajuste)) -> Ajuste { let mut a = Ajuste::default(); f(&mut a); a }
    fn perto(a: &[f32], b: &[f32]) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01) }
    #[test] fn conta_do_encaixe() {
        let (v, t) = ((1000, 1000), (1920, 1080));
        let r = |m: &str| encaixar(&com(|a| a.encaixe = m.into()), true, v, t);
        assert!(perto(&r(""), &[0.0, -420.0, 1920.0, 1920.0]) && perto(&r("cobrir"), &r("")));
        assert!(perto(&r("ajustar"), &[420.0, 0.0, 1080.0, 1080.0]) && perto(&encaixar(&Ajuste::default(), false, v, t), &r("ajustar")));
        assert!(perto(&r("esticar"), &[0.0, 0.0, 1920.0, 1080.0]) && perto(&r("centralizar"), &[460.0, 40.0, 1000.0, 1000.0]));
        // Livre no padrão é o mesmo que cobrir; a posição só vale nele.
        assert!(perto(&r("livre"), &r("cobrir")));
        let l = com(|a| { a.encaixe = "livre".into(); a.zoom = 50.0; a.x = 100.0; a.y = -100.0 });
        assert!(perto(&encaixar(&l, true, t_u(t), t), &[1440.0, -270.0, 960.0, 540.0]));
        assert!(perto(&encaixar(&com(|a| { a.x = 100.0; a.zoom = 300.0 }), true, t_u(t), t), &[0.0, 0.0, 1920.0, 1080.0]));
        encaixar(&Ajuste::default(), true, (0, 0), (0, 0));
    }
    fn t_u((l, a): (i32, i32)) -> (u32, u32) { (l as u32, a as u32) }
    #[test] fn o_mouse_volta_para_a_imagem() {
        let cheio = [0.0, 0.0, 1920.0, 1080.0];
        assert!(perto(&voltar(cheio, false, (480.0, 540.0)), &[0.25, 0.5]) && perto(&voltar(cheio, true, (480.0, 540.0)), &[0.75, 0.5]));
        // Na sobra preta, fica na beirada.
        assert!(perto(&voltar([420.0, 0.0, 1080.0, 1080.0], false, (100.0, 1080.0)), &[0.0, 1.0]));
        // Zoom de 200%: o canto da tela é um quarto da imagem.
        assert!(perto(&voltar([-960.0, -540.0, 3840.0, 2160.0], false, (0.0, 0.0)), &[0.25, 0.25]));
    }
    #[test] fn cor() {
        let m = |a: &Ajuste, c: [f32; 3]| matriz(a).map(|l| l[0] * c[0] + l[1] * c[1] + l[2] * c[2] + l[3]);
        let c = [0.8, 0.4, 0.2];
        assert!(perto(&m(&Ajuste::default(), c), &c) && cor_neutra(&Ajuste::default()));
        assert!(perto(&m(&com(|a| a.brilho = 50.0), c), &[0.4, 0.2, 0.1]) && perto(&m(&com(|a| a.contraste = 0.0), c), &[0.5; 3]));
        let cinza = m(&com(|a| a.saturacao = 0.0), c);
        assert!((cinza[0] - cinza[1]).abs() < 1e-4 && (cinza[1] - cinza[2]).abs() < 1e-4);
        assert!(perto(&m(&com(|a| a.matiz = 180.0), [0.5; 3]), &[0.5; 3]));
    }
    #[test] fn em_css() {
        let v = css(&Ajuste::default(), (1920, 1080));
        assert_eq!(v, serde_json::json!({ "filtro": "", "sx": 1.0, "sy": 1.0, "dx": 0.0, "dy": 0.0 }));
        let v = css(&com(|a| { a.inverter = true; a.matiz = -30.0; a.brilho = 120.0 }), (1920, 1080));
        assert!(v["filtro"] == "brightness(120%) hue-rotate(-30deg)" && v["sx"] == -1.0);
    }
    #[test] fn o_shader_compila() { unsafe { compilar(s!("vertice"), s!("vs_4_0")).unwrap(); compilar(s!("ponto"), s!("ps_4_0")).unwrap(); } }
}
