//! Brilho dos monitores externos, pelo cabo (DDC/CI). É lento por natureza: dezenas de milissegundos por pedido.
use std::sync::Mutex;
use serde::Serialize;
use windows::{core::BOOL, Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*}};

#[derive(Serialize, Debug)]
pub struct Monitor { pub id: usize, pub brilho: f32 }
/// Dois pedidos ao mesmo tempo confundem alguns monitores.
static CABO: Mutex<()> = Mutex::new(());

unsafe extern "system" fn juntar(m: HMONITOR, _: HDC, _: *mut RECT, lista: LPARAM) -> BOOL { (*(lista.0 as *mut Vec<HMONITOR>)).push(m); TRUE }

/// Chama `f` com cada monitor físico, sempre na mesma ordem.
fn cada(mut f: impl FnMut(usize, HANDLE)) {
    let _vez = CABO.lock().unwrap();
    let mut telas: Vec<HMONITOR> = vec![];
    let mut id = 0;
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(juntar), LPARAM(&mut telas as *mut _ as isize));
        for t in telas {
            let mut n = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(t, &mut n).is_err() || n == 0 { continue }
            let mut fisicos = vec![PHYSICAL_MONITOR::default(); n as usize];
            if GetPhysicalMonitorsFromHMONITOR(t, &mut fisicos).is_err() { continue }
            for p in &fisicos { f(id, p.hPhysicalMonitor); id += 1 }
            let _ = DestroyPhysicalMonitors(&fisicos);
        }
    }
}
unsafe fn faixa(h: HANDLE) -> Option<(u32, u32, u32)> {
    let (mut min, mut atual, mut max) = (0, 0, 0);
    (GetMonitorBrightness(h, &mut min, &mut atual, &mut max) != 0 && max > min).then_some((min, atual, max))
}

/// Só os monitores que aceitam o controle.
pub fn ler() -> Vec<Monitor> {
    let mut v = vec![];
    cada(|id, h| if let Some((min, atual, max)) = unsafe { faixa(h) } { v.push(Monitor { id, brilho: atual.saturating_sub(min) as f32 / (max - min) as f32 }) });
    v
}
pub fn mudar(qual: usize, b: f32) {
    cada(|id, h| if id == qual { unsafe { if let Some((min, _, max)) = faixa(h) { SetMonitorBrightness(h, min + ((max - min) as f32 * b.clamp(0.0, 1.0)).round() as u32); } } });
}
