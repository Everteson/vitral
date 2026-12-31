//! As texturas: várias cópias menores da mesma imagem, comprimidas, e às vezes quadros de uma animação.
use windows::{core::*, Win32::{Graphics::{Direct3D11::*, Dxgi::Common::*, Imaging::*}, System::Com::*}};

#[derive(Clone, Default, Debug)]
pub struct Quadro { pub imagem: usize, pub tempo: f32, /** Canto, e os dois lados, em pixels: um quadro pode estar deitado. */ pub x: f32, pub y: f32, pub lx: f32, pub ly: f32, pub ax: f32, pub ay: f32 }
pub struct Nivel { pub l: u32, pub a: u32, pub dados: Vec<u8> }
pub struct Bruta { pub formato: u32, pub marcas: u32, /** Com as sobras. */ pub l: u32, pub a: u32, /** A imagem de verdade. */ pub il: u32, pub ia: u32, pub imagens: Vec<Vec<Nivel>>, pub quadros: Vec<Quadro>, pub video: bool }

struct Leitor<'a> { b: &'a [u8], o: usize }
impl<'a> Leitor<'a> {
    fn n(&mut self, n: usize) -> Option<&'a [u8]> { let r = self.b.get(self.o..self.o.checked_add(n)?)?; self.o += n; Some(r) }
    fn i(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.n(4)?.try_into().ok()?)) }
    fn f(&mut self) -> Option<f32> { self.i().map(f32::from_bits) }
    /// Texto que acaba em zero.
    fn t(&mut self) -> Option<&'a str> { let n = self.b.get(self.o..)?.iter().position(|c| *c == 0)?; let r = std::str::from_utf8(self.n(n)?).ok()?; self.o += 1; Some(r) }
}
const LADO: u32 = 16384;
pub fn abrir(b: &[u8]) -> Option<Bruta> {
    let mut r = Leitor { b, o: 0 };
    if !r.t()?.starts_with("TEXV") || !r.t()?.starts_with("TEXI") { return None }
    let (formato, marcas, l, a, il, ia, _) = (r.i()?, r.i()?, r.i()?, r.i()?, r.i()?, r.i()?, r.i()?);
    let versao = r.t()?.strip_prefix("TEXB")?.parse::<u32>().ok()?;
    let quantas = r.i()?;
    let embrulho = if versao >= 3 { r.i()? as i32 } else { -1 };
    let mut video = versao >= 4 && r.i()? == 1;
    // Sem vídeo, a versão 4 é igual à 3.
    let versao = if versao >= 4 && !video { 3 } else { versao };
    let mut t = Bruta { formato, marcas, l, a, il, ia, imagens: vec![], quadros: vec![], video };
    for _ in 0..quantas {
        let mut niveis = vec![];
        for _ in 0..r.i()? {
            if versao >= 4 { r.i()?; r.i()?; r.t()?; r.i()?; }
            let (ml, ma) = (r.i()?, r.i()?);
            let (lz, cheio) = if versao >= 2 { (r.i()? == 1, r.i()? as usize) } else { (false, 0) };
            let n = r.i()? as usize;
            let d = r.n(n)?;
            // A versão 3 já levava vídeo, sem avisar em lugar nenhum: quem conta é o próprio arquivo.
            if d.get(4..8) == Some(b"ftyp") { video = true; t.video = true }
            if ml == 0 || ma == 0 || ml > LADO || ma > LADO || cheio > 1 << 30 { return None }
            if video { niveis.push(Nivel { l: ml, a: ma, dados: d.to_vec() }); continue }
            let d = if lz { lz4_flex::block::decompress(d, cheio).ok()? } else { d.to_vec() };
            niveis.push(if embrulho >= 0 { desembrulhar(&d).ok()? } else { Nivel { l: ml, a: ma, dados: d } });
            // Embrulhada em PNG ou JPG, só a maior vale: as outras a placa faz.
        }
        t.imagens.push(niveis);
    }
    if embrulho >= 0 { t.formato = 0 }
    if let Some(v) = r.t().and_then(|x| x.strip_prefix("TEXS")).and_then(|x| x.parse::<u32>().ok()) {
        let n = r.i()?;
        if v >= 3 { r.i()?; r.i()?; }
        for _ in 0..n.min(10_000) {
            let imagem = r.i()? as usize; let tempo = r.f()?;
            let mut g = || if v == 1 { r.i().map(|x| x as i32 as f32) } else { r.f() };
            t.quadros.push(Quadro { imagem, tempo, x: g()?, y: g()?, lx: g()?, ly: g()?, ax: g()?, ay: g()? });
        }
    }
    (!t.imagens.is_empty() && t.imagens.iter().all(|i| !i.is_empty())).then_some(t)
}
/// PNG ou JPG para pontos RGBA, pelo Windows.
pub fn desembrulhar(b: &[u8]) -> Result<Nivel> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let q = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&q, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut l, mut a) = (0, 0);
        c.GetSize(&mut l, &mut a)?;
        if l == 0 || a == 0 || l > LADO || a > LADO { return Err(Error::empty()) }
        let mut dados = vec![0; (l * a * 4) as usize];
        c.CopyPixels(std::ptr::null(), l * 4, &mut dados)?;
        Ok(Nivel { l, a, dados })
    }
}

/// Na placa de vídeo, pronta para usar.
#[derive(Clone)]
pub struct Textura { pub vistas: Vec<ID3D11ShaderResourceView>, /** O tamanho de cada folha: a última de uma animação costuma ser menor. */ pub medidas: Vec<[f32; 2]>, pub l: f32, pub a: f32, pub il: f32, pub ia: f32, pub formato: u32, pub quadros: Vec<Quadro>, /** Repete fora da beirada? */ pub repete: bool, pub lisa: bool, /** Quais canais de uma máscara foram pintados, um bit para cada. */ pub partes: u32, /** Só nas máscaras: onde o vermelho não é zero, e onde a direção não é a de ficar parado. */ pub mascara: Option<std::rc::Rc<[crate::retalho::Retalho; 2]>>, pub filme: Option<std::rc::Rc<crate::filme::Filme>> }
impl Textura {
    pub fn subir(d: &ID3D11Device, c: &ID3D11DeviceContext, t: &Bruta) -> Result<Self> {
        let (f, bloco, passo) = match t.formato { 4 => (DXGI_FORMAT_BC3_UNORM, true, 16), 6 => (DXGI_FORMAT_BC2_UNORM, true, 16), 7 => (DXGI_FORMAT_BC1_UNORM, true, 8), 8 => (DXGI_FORMAT_R8G8_UNORM, false, 2), 9 => (DXGI_FORMAT_R8_UNORM, false, 1), 10 => (DXGI_FORMAT_R16G16_FLOAT, false, 4), 11 => (DXGI_FORMAT_R16_FLOAT, false, 2), 12 => (DXGI_FORMAT_BC7_UNORM, true, 16), _ => (DXGI_FORMAT_R8G8B8A8_UNORM, false, 4) };
        let mut vistas = vec![];
        for i in &t.imagens {
            let (l, a) = (i[0].l, i[0].a);
            // As cópias menores têm de seguir a conta da placa; as que não seguem ficam de fora.
            let certos = i.iter().enumerate().take_while(|(n, m)| m.l == (l >> n).max(1) && m.a == (a >> n).max(1) && m.dados.len() >= tamanho(m.l, m.a, bloco, passo)).count();
            if certos == 0 || bloco && (l % 4 != 0 || a % 4 != 0) { return Err(Error::new(windows::Win32::Foundation::E_FAIL, format!("textura {l}x{a} formato {} com {} bytes", t.formato, i[0].dados.len()))) }
            let faz = certos == 1 && !bloco;
            let desc = D3D11_TEXTURE2D_DESC { Width: l, Height: a, MipLevels: if faz { 0 } else { certos as u32 }, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | if faz { D3D11_BIND_RENDER_TARGET.0 } else { 0 }) as u32, MiscFlags: if faz { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 }, ..Default::default() };
            let mut x = None;
            unsafe {
                d.CreateTexture2D(&desc, None, Some(&mut x))?;
                let x = x.unwrap();
                for (n, m) in i[..certos].iter().enumerate() { c.UpdateSubresource(&x, n as u32, None, m.dados.as_ptr() as _, if bloco { m.l.div_ceil(4) * passo } else { m.l * passo }, 0) }
                let mut v = None;
                d.CreateShaderResourceView(&x, None, Some(&mut v))?;
                let v = v.unwrap();
                if faz { c.GenerateMips(&v) }
                vistas.push(v);
            }
        }
        // Embrulhada, o tamanho de verdade é o da imagem que saiu.
        let (l, a) = (t.imagens[0][0].l as f32, t.imagens[0][0].a as f32);
        Ok(Self { vistas, medidas: t.imagens.iter().map(|i| [i[0].l.max(1) as f32, i[0].a.max(1) as f32]).collect(), l: l.max(1.0), a: a.max(1.0), il: (t.il.max(1) as f32).min(l), ia: (t.ia.max(1) as f32).min(a), formato: t.formato, quadros: t.quadros.clone(), repete: t.marcas & 2 == 0, lisa: t.marcas & 1 == 0, partes: t.marcas >> 20 & 0xF, mascara: None, filme: None })
    }
    /// Só as sem compressão contam: nas outras, um ponto vazio pode não ser zero.
    pub fn mascarar(&mut self, t: &Bruta) {
        let passo = match t.formato { 0 => 4, 8 => 2, 9 => 1, _ => return };
        if t.video || !t.quadros.is_empty() { return }
        let (n, area) = (&t.imagens[0][0], (self.il as usize, self.ia as usize));
        let faz = |f: fn(&[u8]) -> bool| crate::retalho::Retalho::da_mascara(&n.dados, n.l as usize, passo, area, f);
        self.mascara = Some(std::rc::Rc::new([faz(|p| p[0] != 0), if passo > 1 { faz(|p| p[0] != 127 || p[1] != 127) } else { crate::retalho::Retalho::TUDO }]));
    }
    /// Um vídeo guardado dentro de uma textura.
    pub fn filmar(d: &ID3D11Device, t: &Bruta) -> Result<Self> {
        let i = &t.imagens[0][0]; let (l, a) = (t.il.clamp(1, 8192), t.ia.clamp(1, 8192));
        let f = std::rc::Rc::new(crate::filme::Filme::abrir(d, &i.dados, l, a)?);
        let (l, a) = (l as f32, a as f32);
        Ok(Self { vistas: vec![f.vista.clone()], medidas: vec![[l, a]], l, a, il: l, ia: a, formato: 0, quadros: vec![], repete: t.marcas & 2 == 0, lisa: t.marcas & 1 == 0, partes: t.marcas >> 20 & 0xF, mascara: None, filme: Some(f) })
    }
    /// Uma imagem comum: PNG, JPG, o que o Windows abrir.
    pub fn de_imagem(d: &ID3D11Device, c: &ID3D11DeviceContext, b: &[u8]) -> Result<Self> { let n = desembrulhar(b)?; Self::subir(d, c, &Bruta { formato: 0, marcas: 2, l: n.l, a: n.a, il: n.l, ia: n.a, imagens: vec![vec![n]], quadros: vec![], video: false }) }
    /// O quadro da vez, repetindo.
    pub fn da_vez(&self, tempo: f32) -> Option<&Quadro> {
        let tudo: f32 = self.quadros.iter().map(|q| q.tempo).sum();
        if tudo <= 0.0 { return self.quadros.first() }
        let mut t = tempo.rem_euclid(tudo);
        self.quadros.iter().find(|q| { t -= q.tempo; t < 0.0 }).or(self.quadros.last())
    }
}
fn tamanho(l: u32, a: u32, bloco: bool, passo: u32) -> usize { if bloco { (l.div_ceil(4) * a.div_ceil(4) * passo) as usize } else { (l * a * passo) as usize } }
