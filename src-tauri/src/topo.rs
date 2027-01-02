//! O que os ícones da barra de cima mostram. A janela dela fica em `beirada.rs`.
use serde::Serialize;
use windows::{Devices::Radios::{Radio, RadioKind, RadioState}, Networking::Connectivity::NetworkInformation, Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}};
use crate::{avisos, volume};

#[derive(Serialize, Debug)]
pub struct Rede { pub tipo: &'static str, pub nome: String }
#[derive(Serialize, Debug)]
pub struct Bateria { pub nivel: u8, pub carregando: bool }
/// O que o PC não tem vem nulo, e o ícone não aparece.
#[derive(Serialize, Debug)]
pub struct Estado { pub rede: Rede, pub bluetooth: Option<bool>, pub bateria: Option<Bateria>, pub volume: Option<f32>, pub mudo: bool, pub avisos: u32 }

/// Sem `tudo`, deixa de fora o Bluetooth, que custa mais e só a barra de cima mostra.
pub fn ler(tudo: bool) -> Estado {
    let som = volume::nivel().ok();
    Estado { rede: rede(), bluetooth: tudo.then(bluetooth).flatten(), bateria: bateria(), volume: som.map(|s| s.0), mudo: som.is_some_and(|s| s.1), avisos: avisos::QUANTOS.load(std::sync::atomic::Ordering::Relaxed) }
}

fn rede() -> Rede {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return Rede { tipo: "nenhuma", nome: String::new() } };
    Rede { tipo: if p.IsWlanConnectionProfile().unwrap_or(false) { "wifi" } else { "cabo" }, nome: p.ProfileName().map(|n| n.to_string()).unwrap_or_default() }
}
fn bluetooth() -> Option<bool> {
    let r = Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind() == Ok(RadioKind::Bluetooth))?;
    Some(r.State().ok()? == RadioState::On)
}
fn bateria() -> Option<Bateria> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    ler_bateria(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus)
}
/// No Windows, 128 é "sem bateria" e 255 é "não sei".
fn ler_bateria(marca: u8, nivel: u8, tomada: u8) -> Option<Bateria> {
    (marca != 255 && marca & 128 == 0 && nivel <= 100).then_some(Bateria { nivel, carregando: tomada == 1 })
}

#[cfg(test)]
mod testes {
    use super::ler_bateria;
    #[test]
    fn pc_sem_bateria_nao_mostra() {
        assert!(ler_bateria(128, 255, 1).is_none() && ler_bateria(255, 255, 255).is_none());
        let b = ler_bateria(8, 63, 1).unwrap();
        assert!(b.nivel == 63 && b.carregando);
        assert!(!ler_bateria(1, 90, 0).unwrap().carregando);
    }
}
