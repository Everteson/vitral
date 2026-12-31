//! Bonecos: uma imagem recortada em triângulos, presa a ossos que se mexem.
use serde_json::Value;
use crate::valor::*;

struct Ponto { p: [f32; 3], ossos: [u32; 4], pesos: [f32; 4], uv: [f32; 2] }
struct Osso { pai: Option<usize>, parado: M4 }
type Pose = [f32; 9];
struct Danca { id: i64, modo: u8, fps: f32, dura: f32, trilhos: Vec<Vec<Pose>> }
struct Camada { danca: usize, ritmo: f32, forca: f32, soma: bool }
pub struct Boneco { pontos: Vec<Ponto>, pub indices: Vec<u32>, ossos: Vec<Osso>, volta: Vec<M4>, dancas: Vec<Danca>, camadas: Vec<Camada>, /** Onde outras camadas se penduram: o nome, o osso e o lugar visto dele. */ apoios: Vec<(String, usize, M4)> }

struct L<'a> { b: &'a [u8], o: usize }
impl L<'_> {
    fn u(&mut self) -> Option<u32> { let r = u32::from_le_bytes(self.b.get(self.o..self.o + 4)?.try_into().ok()?); self.o += 4; Some(r) }
    fn f(&mut self) -> Option<f32> { self.u().map(f32::from_bits) }
    fn fs<const N: usize>(&mut self) -> Option<[f32; N]> { let mut r = [0.0; N]; for x in &mut r { *x = self.f()? } Some(r) }
    fn t(&mut self) -> Option<String> { let n = self.b.get(self.o..)?.iter().position(|c| *c == 0)?; let r = String::from_utf8_lossy(&self.b[self.o..self.o + n]).into_owned(); self.o += n + 1; Some(r) }
    /// Vai para depois da marca de uma parte: "MDLS0001" e um zero.
    fn parte(&mut self, m: &[u8]) -> Option<()> { let i = self.b.get(self.o..)?.windows(4).position(|w| w == m)?; self.o += i + 9; Some(()) }
}
pub fn abrir(b: &[u8], camadas: &Value, opcoes: &Value) -> Option<Boneco> {
    let mut l = L { b, o: 0 };
    let versao: u32 = std::str::from_utf8(b.get(..8)?).ok()?.strip_prefix("MDLV")?.parse().ok()?;
    l.o = 9;
    let mut marcas = l.u()?;
    l.u()?; l.u()?; l.t()?; l.u()?;
    if versao >= 17 { l.o += 24; marcas = l.u()? }
    let (cheio, com_osso) = (versao >= 17, marcas & 0x0180_0000 != 0);
    let passo = 20 + if cheio { 28 } else { 0 } + if com_osso { 32 } else { 0 };
    let n = l.u()? as usize;
    if n % passo != 0 || n > b.len() { return None }
    let mut pontos = Vec::with_capacity(n / passo);
    for _ in 0..n / passo {
        let p = l.fs()?;
        if cheio { l.o += 28 }
        let (mut ossos, mut pesos) = ([0; 4], [0.0; 4]);
        if com_osso { for o in &mut ossos { *o = l.u()? } pesos = l.fs()? }
        pontos.push(Ponto { p, ossos, pesos, uv: l.fs()? });
    }
    let n = l.u()? as usize;
    let indices: Vec<u32> = b.get(l.o..l.o.checked_add(n)?)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect();
    if indices.iter().any(|i| *i as usize >= pontos.len()) { return None }
    l.o += n;
    let mut r = Boneco { pontos, indices, ossos: vec![], volta: vec![], dancas: vec![], camadas: vec![], apoios: vec![] };
    if com_osso { esqueleto(&mut l, &mut r, camadas, opcoes) }
    Some(r)
}
/// Os ossos de um modelo em 3D, que ficam depois da malha. Sem nenhuma dança ligada ele fica na pose em que foi feito, e não há o que fazer.
pub fn do_modelo(b: &[u8], depois: usize, camadas: &Value, opcoes: &Value) -> Option<Boneco> {
    let mut r = Boneco { pontos: vec![], indices: vec![], ossos: vec![], volta: vec![], dancas: vec![], camadas: vec![], apoios: vec![] };
    esqueleto(&mut L { b, o: depois }, &mut r, camadas, opcoes);
    (!r.ossos.is_empty() && (!r.camadas.is_empty() || !r.apoios.is_empty())).then_some(r)
}
fn esqueleto(l: &mut L, r: &mut Boneco, camadas: &Value, opcoes: &Value) {
    if ossos(l, r).is_none() { return }
    let o = l.o; if apoios(l, r).is_none() { l.o = o } dancas(l, r);
    for c in camadas.as_array().into_iter().flatten() {
        if !sim(&resolver(&c["visible"], opcoes), true) { continue }
        let v = |k: &str, p: f32| numeros(&resolver(&c[k], opcoes)).first().copied().unwrap_or(p);
        if let Some(d) = r.dancas.iter().position(|d| Some(d.id) == c["animation"].as_i64()) { r.camadas.push(Camada { danca: d, ritmo: v("rate", 1.0), forca: v("blend", 1.0), soma: sim(&c["additive"], false) }) }
    }
}
fn ossos(l: &mut L, r: &mut Boneco) -> Option<()> {
    l.parte(b"MDLS")?;
    l.u()?;
    let n = l.u()?;
    let mut v = vec![];
    for _ in 0..n.min(512) {
        l.t()?; l.u()?;
        let pai = l.u()?;
        if l.u()? != 64 { return None }
        let m: [f32; 16] = l.fs()?;
        l.t()?;
        v.push(Osso { pai: (pai != u32::MAX && (pai as usize) < v.len()).then_some(pai as usize), parado: std::array::from_fn(|i| std::array::from_fn(|j| m[i * 4 + j])) });
    }
    let mut mundo: Vec<M4> = vec![];
    for o in &v { let m = o.pai.map_or(o.parado, |p| vezes(&o.parado, &mundo[p])); mundo.push(m) }
    r.volta = mundo.iter().map(inversa).collect();
    r.ossos = v;
    Some(())
}
fn apoios(l: &mut L, r: &mut Boneco) -> Option<()> {
    l.parte(b"MDAT")?;
    l.u()?;
    let dois = |l: &mut L| { let v = u16::from_le_bytes(l.b.get(l.o..l.o + 2)?.try_into().ok()?); l.o += 2; Some(v as usize) };
    for _ in 0..dois(l)?.min(512) {
        let (osso, nome) = (dois(l)?, l.t()?); let m: [f32; 16] = l.fs()?;
        r.apoios.push((nome, osso, std::array::from_fn(|i| std::array::from_fn(|j| m[i * 4 + j]))));
    }
    Some(())
}
fn dancas(l: &mut L, r: &mut Boneco) -> Option<()> {
    l.parte(b"MDLA")?;
    l.u()?;
    for _ in 0..l.u()?.min(64) {
        // Entre uma e outra pode ter sobra em zeros.
        let mut id = 0;
        for _ in 0..8 { id = l.u()?; if id != 0 { break } }
        l.u()?; l.t()?;
        let modo = match l.t()?.as_str() { "mirror" => 1, "single" => 2, _ => 0 };
        let (fps, dura) = (l.f()?, l.u()? as f32);
        l.u()?;
        let mut trilhos = vec![];
        for _ in 0..l.u()?.min(512) { l.u()?; let n = l.u()? as usize / 36; let mut t = Vec::with_capacity(n.min(100_000)); for _ in 0..n { t.push(l.fs()?) } trilhos.push(t) }
        r.dancas.push(Danca { id: id as i64, modo, fps, dura: dura.max(1.0), trilhos });
    }
    Some(())
}
impl Danca {
    fn pose(&self, osso: usize, t: f32) -> Option<Pose> {
        let k = self.trilhos.get(osso).filter(|k| !k.is_empty())?;
        let q = t * self.fps;
        let q = match self.modo { 1 => { let x = q.rem_euclid(self.dura * 2.0); if x > self.dura { self.dura * 2.0 - x } else { x } } 2 => q.min(self.dura), _ => q.rem_euclid(self.dura) };
        let (i, f) = (q as usize, q.fract());
        let (a, b) = (k[i.min(k.len() - 1)], k[(i + 1).min(k.len() - 1)]);
        Some(std::array::from_fn(|n| { let mut d = b[n] - a[n]; if (3..6).contains(&n) { d = (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI } a[n] + d * f }))
    }
}
fn montar(p: &Pose) -> M4 { vezes(&vezes(&escalar(p[6], p[7], p[8]), &girar([p[3], p[4], p[5]])), &mover(p[0], p[1], p[2])) }
impl Boneco {
    /// Onde está agora o lugar em que outra camada se pendura.
    pub fn apoio(&self, nome: &str, t: f32) -> Option<M4> { let (_, osso, m) = self.apoios.iter().find(|a| a.0 == nome)?; Some(vezes(m, self.mundo(t).get(*osso)?)) }
    /// Cada osso no lugar dele agora.
    fn mundo(&self, t: f32) -> Vec<M4> {
        let mut mundo: Vec<M4> = Vec::with_capacity(self.ossos.len());
        for (i, o) in self.ossos.iter().enumerate() {
            let mut pose: Option<Pose> = None;
            for c in &self.camadas {
                let d = &self.dancas[c.danca];
                let Some(q) = d.pose(i, t * c.ritmo) else { continue };
                pose = Some(match pose { None if !c.soma => q, None => q, Some(p) if c.soma => { let z = d.trilhos[i][0]; std::array::from_fn(|k| p[k] + (q[k] - z[k]) * c.forca) } Some(p) => std::array::from_fn(|k| p[k] + (q[k] - p[k]) * c.forca) });
            }
            let m = pose.map_or(o.parado, |p| montar(&p));
            mundo.push(o.pai.map_or(m, |p| vezes(&m, &mundo[p])));
        }
        mundo
    }
    /// Tem alguma dança mexendo nele?
    pub fn danca(&self) -> bool { !self.camadas.is_empty() }
    /// Quanto cada osso saiu do lugar em que a malha foi feita.
    pub fn pele(&self, t: f32) -> Vec<M4> { self.volta.iter().zip(&self.mundo(t)).map(|(v, m)| vezes(v, m)).collect() }
    /// Cada ponto no lugar dele agora, com a textura.
    pub fn agora(&self, t: f32) -> Vec<([f32; 3], [f32; 2])> {
        if self.camadas.is_empty() || self.ossos.is_empty() { return self.pontos.iter().map(|p| (p.p, p.uv)).collect() }
        let pele = self.pele(t);
        self.pontos.iter().map(|p| {
            let mut r = [0.0; 3];
            for k in 0..4 { if p.pesos[k] > 0.0 { if let Some(m) = pele.get(p.ossos[k] as usize) { for (j, r) in r.iter_mut().enumerate() { *r += (p.p[0] * m[0][j] + p.p[1] * m[1][j] + p.p[2] * m[2][j] + m[3][j]) * p.pesos[k] } } } }
            (r, p.uv)
        }).collect()
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn estragado_nao_derruba() { let mut b = b"MDLV0013\0".to_vec(); b.extend([9, 0, 128, 1, 1, 0, 0, 0, 1, 0, 0, 0, b'm', 0, 0, 0, 0, 0, 52, 0, 0, 0]); b.extend([0; 60]); for n in 0..b.len() { let _ = abrir(&b[..n], &Value::Null, &Value::Null); } assert!(abrir(&b, &Value::Null, &Value::Null).is_some()); }
}
