//! foto <saida> <largura> <altura> <segundos> <id>... : uma foto de cada cena, sem janela nenhuma.
use std::{path::{Path, PathBuf}, time::Instant};
use cena::cena::{Agora, Cena};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*, Imaging::*}, System::Com::*}};
fn main() -> Result<()> { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let v: Vec<String> = std::env::args().skip(1).collect();
    let (saida, l, a, seg) = (PathBuf::from(&v[0]), v[1].parse::<u32>().unwrap(), v[2].parse::<u32>().unwrap(), v[3].parse::<f32>().unwrap());
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, if std::env::var("CPU").is_ok() { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE }, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
    let (d, c) = (d.unwrap(), c.unwrap());
    let comuns = Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\assets");
    if std::env::var("GUARDA").is_ok() { let _ = cena::shader::GUARDADOS.set(saida.join("shaders")); }
    for id in &v[4..] {
        let p = Path::new(r"C:\Program Files (x86)\Steam\steamapps\workshop\content\431960").join(id);
        let q = Instant::now();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> std::result::Result<String, String> {
            let mut s = Cena::abrir(&d, &c, &p, comuns, l, a)?;
            // SOM=1 finge uma música, MOUSE=1 roda o mouse em volta do meio.
            #[allow(non_snake_case)] let GIRO: f32 = std::env::var("MOUSE").ok().and_then(|x| x.parse().ok()).filter(|x| *x > 1.0).unwrap_or(3.0);
            let (toca, gira) = (std::env::var("SOM").is_ok(), std::env::var("MOUSE").is_ok());
            let abriu = q.elapsed().as_millis();
            let t = Instant::now(); let n = (seg * 30.0) as u32;
            // Uma música de mentira, com a capa que vier em CAPA. QUADROS=8 guarda também os últimos oito.
            if let Ok(k) = std::env::var("CAPA") { s.tocando(&cena::cena::Midia { titulo: "Música de teste".into(), artista: "Quem canta".into(), album: "Disco".into(), estado: 1, posicao: 12.0, duracao: 200.0, capa: Some(std::fs::read(k).ok()) }) }
            let ultimos: u32 = std::env::var("QUADROS").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
            for i in 0..n { if i + ultimos >= n { foto(&d, &c, s.textura(), l, a, &saida.join(format!("{id}-{}.jpg", n - i))).map_err(|e| e.message())? } s.andar(&Agora { dt: 1.0 / 30.0, mouse: if gira { let t = i as f32 / 30.0; [0.5 + 0.3 * (t * GIRO).cos(), 0.5 + 0.3 * (t * GIRO).sin()] } else { [0.5, 0.5] }, som: if toca { (0..128).map(|k| 0.15 + 0.75 * ((k % 64) as f32 * 0.9 + i as f32 * 0.2).sin().abs() * (1.0 - (k % 64) as f32 / 80.0)).collect() } else { vec![] } }).map_err(|e| e.message())? }
            foto(&d, &c, s.textura(), l, a, &saida.join(format!("{id}.jpg"))).map_err(|e| e.message())?;
            Ok(format!("abriu em {abriu} ms, {:.1} ms por quadro (roteiros {:.2}, processador {:.2}); {}", t.elapsed().as_secs_f32() * 1000.0 / n as f32, s.gasto[0] * 1000.0 / n as f32, s.gasto[1] * 1000.0 / n as f32, s.avisos.join(" | ")))
        }));
        println!("{id} {}", match r { Ok(Ok(t)) => format!("ok {t}"), Ok(Err(e)) => format!("NAO {e}"), Err(_) => "CAIU".into() });
        c.ClearState(); c.Flush();
    }
    Ok(())
} }
unsafe fn foto(d: &ID3D11Device, c: &ID3D11DeviceContext, t: &ID3D11Texture2D, l: u32, a: u32, p: &Path) -> Result<()> {
    let desc = D3D11_TEXTURE2D_DESC { Width: l, Height: a, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
    let mut s = None; d.CreateTexture2D(&desc, None, Some(&mut s))?; let s = s.unwrap();
    c.CopyResource(&s, t);
    let mut m = D3D11_MAPPED_SUBRESOURCE::default(); c.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
    let mut b = Vec::with_capacity((l * a * 3) as usize);
    for y in 0..a { let q = std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), (l * 4) as usize); for x in q.chunks(4) { b.extend([x[2], x[1], x[0]]) } }
    c.Unmap(&s, 0);
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let r = f.CreateStream()?; r.InitializeFromFilename(&HSTRING::from(p.as_os_str()), GENERIC_WRITE.0)?;
    let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?; e.Initialize(&r, WICBitmapEncoderNoCache)?;
    let mut q = None; e.CreateNewFrame(&mut q, std::ptr::null_mut())?; let q = q.unwrap();
    q.Initialize(None)?; q.SetSize(l, a)?; let mut g = GUID_WICPixelFormat24bppBGR; q.SetPixelFormat(&mut g)?; q.WritePixels(a, l * 3, &b)?; q.Commit()?; e.Commit()
}
