//! Quanto a placa de vídeo gasta em cada passo do desenho. Só existe com `--features medir`, para o exemplo `gasto`.
use std::cell::RefCell;
use windows::Win32::Graphics::Direct3D11::*;
thread_local!(static MARCAS: RefCell<Option<Vec<(String, ID3D11Query)>>> = const { RefCell::new(None) });
thread_local!(static CAMADA: RefCell<String> = const { RefCell::new(String::new()) });
/// A camada que vai desenhar agora.
pub fn em(nome: &str) { CAMADA.with(|c| *c.borrow_mut() = nome.into()) }
pub fn comecar() { MARCAS.with(|m| *m.borrow_mut() = Some(vec![])) }
pub fn tirar() -> Vec<(String, ID3D11Query)> { MARCAS.with(|m| m.borrow_mut().take()).unwrap_or_default() }
/// Anota a hora em que a placa chegou aqui. Cada marca faz a placa esperar um pouco: para o total de verdade, só as pontas (`CURTO`).
pub fn marca(c: &ID3D11DeviceContext, nome: impl FnOnce() -> String) { if !CURTO.get() { ponta(c, nome) } }
thread_local!(pub static CURTO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
pub fn ponta(c: &ID3D11DeviceContext, nome: impl FnOnce() -> String) {
    MARCAS.with(|m| if let Some(v) = m.borrow_mut().as_mut() { unsafe {
        let (mut q, Ok(d)) = (None, c.GetDevice()) else { return };
        if d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_TIMESTAMP, MiscFlags: 0 }, Some(&mut q)).is_ok() { let q = q.unwrap(); c.End(&q); v.push((format!("{} [{}]", nome(), CAMADA.with(|c| c.borrow().clone())), q)) }
    } })
}
