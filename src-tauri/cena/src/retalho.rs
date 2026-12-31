//! Que pedaços de uma imagem um efeito mexe. Quase todo efeito tem uma máscara pintada pelo autor, e fora dela só copia o que já estava.
//! A imagem é dividida em 64 por 64 células; o que não tem máscara não precisa ser desenhado de novo.
const LADO: usize = 64;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Retalho([u64; LADO]);
/// Colunas e linhas, a segunda de fora.
pub type Faixa = [usize; 4];
impl Retalho {
    pub const NADA: Self = Self([0; LADO]);
    pub const TUDO: Self = Self([!0; LADO]);
    /// Marca toda célula que tem um ponto que mexe, com uma folga em volta: a placa mistura os vizinhos. A folga é menor do que a célula, salvo em máscara pequena.
    pub fn da_mascara(dados: &[u8], linha: usize, passo: usize, (l, a): (usize, usize), mexe: impl Fn(&[u8]) -> bool) -> Self {
        let mut r = Self::NADA; const FOLGA: usize = 8;
        if l < LADO * FOLGA || a < LADO * FOLGA || linha < l || dados.len() < ((a - 1) * linha + l) * passo { return Self::TUDO }
        // Na beirada, a placa mistura com o outro lado da imagem, ou com a sobra da textura, quando há.
        let tem = (dados.len() / passo / linha).max(a);
        let perto = |i: usize, n: usize| { let c = move |i: usize| i % n * LADO / n; if i >= n { (LADO - 1, LADO - 1, LADO - 1) } else { (c(i + n - FOLGA), c(i), c(i + FOLGA)) } };
        let (l2, a2) = ((l + FOLGA).min(linha), (a + FOLGA).min(tem));
        for y in 0..a2 {
            let mut m = 0u64;
            let Some(pontos) = dados.get(y * linha * passo..(y * linha + l2) * passo) else { break };
            for (x, p) in pontos.chunks_exact(passo).enumerate() { if mexe(p) { let (i, j, k) = perto(x, l); m |= 1 << i | 1 << j | 1 << k } }
            let (i, j, k) = perto(y, a);
            for q in [i, j, k] { r.0[q] |= m }
        }
        r
    }
    pub fn vazio(&self) -> bool { self.0.iter().all(|l| *l == 0) }
    pub fn mais(&self, o: &Self) -> Self { Self(std::array::from_fn(|i| self.0[i] | o.0[i])) }
    pub fn menos(&self, o: &Self) -> Self { Self(std::array::from_fn(|i| self.0[i] & !o.0[i])) }
    /// Em poucos retângulos, sem um pisar no outro.
    pub fn faixas(&self) -> Vec<Faixa> {
        let (mut prontas, mut abertas): (Vec<Faixa>, Vec<Faixa>) = (vec![], vec![]);
        for y in 0..=LADO {
            let mut l = if y < LADO { self.0[y] } else { 0 }; let mut agora = vec![];
            while l != 0 { let x = l.trailing_zeros() as usize; let n = (l >> x).trailing_ones() as usize; agora.push((x, x + n)); if x + n >= LADO { break } l &= !0 << (x + n) }
            abertas.retain_mut(|f| { if let Some(i) = agora.iter().position(|(a, b)| f[0] == *a && f[2] == *b) { agora.swap_remove(i); f[3] = y + 1; true } else { prontas.push(*f); false } });
            abertas.extend(agora.into_iter().map(|(a, b)| [a, y, b, y + 1]));
        }
        prontas
    }
}
/// Em que textura está a máscara, e o que nela é "não mexe": zero, ou a direção parada. Nada quando não dá para garantir.
/// Vale para os efeitos que só tiram a imagem do lugar. Cada cena traz a versão do dia em que foi feita, então quem decide é a conta que está escrita.
pub fn quem_manda(nome: &str, desenho: &str, liga: impl Fn(&str) -> bool) -> Option<(usize, usize)> {
    if !["waterwaves", "waterripple", "foliagesway", "iris", "shake", "waterflow"].iter().any(|n| nome.strip_prefix("effects/") == Some(n)) { return None }
    let t: String = desenho.lines().map(|l| l.split("//").next().unwrap_or("")).flat_map(str::chars).filter(|c| !c.is_whitespace()).collect();
    let tem = |x: &str| t.contains(x);
    match &nome[8..] {
        "shake" | "waterflow" => (tem("flowColors=texSample2D(g_Texture1,v_TexCoord.zw).rg;") && tem("flowMask=(flowColors.rg-vec2(0.498,0.498))*2.0;")).then_some((1, 1)),
        "foliagesway" => (liga("MASK") && !liga("MODE") && (tem("amp*=texSample2D(g_Texture1,v_TexCoord.zw).r;") || tem("amplitude*=texSample2D(g_Texture1,v_TexCoord.zw).r;"))).then_some((1, 0)),
        "iris" => (liga("MASK") && !liga("BACKGROUND") && tem("mask*=texSample2D(g_Texture1,v_TexCoord.zw).r;") && tem("v_TexCoordIris.xy*mask);")).then_some((1, 0)),
        _ => (!liga("SPECULAR") && (!tem("#ifMASK") || liga("MASK")) && tem("*mask;") && tem("gl_FragColor=texSample2D(g_Texture0,texCoord);")).then(|| [1, 2].into_iter().find(|i| t.contains(&format!("mask=texSample2D(g_Texture{i},v_TexCoord.zw).r;")))).flatten().map(|i| (i, 0)),
    }
}
/// A mesma faixa em pixels inteiros de uma folha.
pub fn em_pixels(f: &Faixa, l: u32, a: u32) -> [u32; 4] { let k = |c: usize, n: u32| ((c as u64 * n as u64 + LADO as u64 / 2) / LADO as u64) as u32; [k(f[0], l), k(f[1], a), k(f[2], l), k(f[3], a)] }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cobre_tudo_que_mexe() {
        let (l, a) = (900usize, 600usize); let mut d = vec![0u8; l * a];
        for y in 270..330 { for x in 300..420 { d[y * l + x] = 9 } } d[a * l - 1] = 1;
        let r = Retalho::da_mascara(&d, l, 1, (l, a), |p| p[0] != 0); let f = r.faixas();
        // Em qualquer tamanho de folha, nenhum ponto da máscara fica de fora e as faixas não se pisam.
        for (tl, ta) in [(900u32, 600u32), (977, 613), (450, 300)] {
            let mut vezes = vec![0u8; (tl * ta) as usize];
            for q in f.iter().map(|f| em_pixels(f, tl, ta)) { for y in q[1]..q[3] { for x in q[0]..q[2] { vezes[(y * tl + x) as usize] += 1 } } }
            assert!(vezes.iter().all(|v| *v <= 1));
            for y in 0..ta { for x in 0..tl { let p = d[(y as usize * a / ta as usize) * l + x as usize * l / tl as usize]; assert!(p == 0 || vezes[(y * tl + x) as usize] == 1, "{x} {y}") } }
            assert!(vezes[0] == 1, "a volta pela beirada");
            assert!(vezes.iter().filter(|v| **v > 0).count() < (tl * ta) as usize / 6);
        }
    }
    #[test] fn reconhece_pela_conta() {
        let ondas = |usa: &str| format!("void main() {{ // nota\n float mask = {usa};\n texCoord += sin(d) * offset * mask;\n gl_FragColor = texSample2D(g_Texture0, texCoord); }}");
        let m = "texSample2D(g_Texture1, v_TexCoord.zw).r"; let sim = |c: &str| c == "MASK"; let nao = |_: &str| false;
        assert_eq!(quem_manda("effects/waterwaves", &ondas(m), nao), Some((1, 0)));
        assert_eq!(quem_manda("effects/waterripple", &ondas("texSample2D(g_Texture2, v_TexCoord.zw).r"), nao), Some((2, 0)));
        // Com a máscara opcional e desligada, mexe em tudo. E o que não é conhecido, também.
        let opcional = format!("#if MASK\n{}", ondas(m)); assert_eq!((quem_manda("effects/waterwaves", &opcional, nao), quem_manda("effects/waterwaves", &opcional, sim)), (None, Some((1, 0))));
        assert_eq!(quem_manda("effects/waterripple", &ondas(m), |c| c == "SPECULAR"), None);
        assert_eq!((quem_manda("workshop/1/effects/waterwaves", &ondas(m), sim), quem_manda("effects/waterwaves", "gl_FragColor = vec4(1);", sim), quem_manda("effects/pulse", &ondas(m), sim)), (None, None, None));
    }
    #[test] fn contas() {
        assert_eq!(Retalho::TUDO.faixas(), [[0, 0, 64, 64]]); assert!(Retalho::NADA.faixas().is_empty() && Retalho::NADA.vazio());
        let mut a = Retalho::NADA; a.0[3] = 0b1011; a.0[4] = 0b0011;
        let mut f = a.faixas(); f.sort(); assert_eq!(f, [[0, 3, 2, 5], [3, 3, 4, 4]]);
        assert!(Retalho::TUDO.menos(&a).mais(&a) == Retalho::TUDO && a.menos(&Retalho::TUDO).vazio());
        // Máscara menor do que as células, ou estragada: mexe em tudo.
        assert!(Retalho::da_mascara(&[0; 100], 10, 1, (10, 10), |_| false) == Retalho::TUDO && Retalho::da_mascara(&[0; 100], 900, 1, (900, 600), |_| false) == Retalho::TUDO);
    }
}
