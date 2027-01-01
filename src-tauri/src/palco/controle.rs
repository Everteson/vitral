//! O controle, lido pelo XInput, que responde mesmo com outra janela na frente. É a peça do próprio Windows, e só olha: nada é
//! instalado nem injetado nos jogos.
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, OnceLock}, time::{Duration, Instant}};
use serde::{Deserialize, Serialize};
use windows::{core::{s, w, PCSTR}, Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW}};

/// O estado como o Windows entrega.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Cru { pub botoes: u16, pub lt: u8, pub rt: u8, pub lx: i16, pub ly: i16, pub rx: i16, pub ry: i16 }
#[repr(C)]
#[derive(Default)]
struct Estado { pacote: u32, cru: Cru, sobra: u32 }

type Ler = unsafe extern "system" fn(u32, *mut Estado) -> u32;
type Pilha = unsafe extern "system" fn(u32, u8, *mut [u8; 2]) -> u32;
type Vibrar = unsafe extern "system" fn(u32, *const [u16; 2]) -> u32;
struct XInput { ler: Ler, pilha: Option<Pilha>, vibrar: Option<Vibrar> }
fn xinput() -> Option<&'static XInput> {
    static X: OnceLock<Option<XInput>> = OnceLock::new();
    X.get_or_init(|| unsafe {
        let d = LoadLibraryW(w!("xinput1_4.dll")).ok()?;
        // A função 100 é a mesma leitura, mas conta também o botão Xbox, que a comum esconde.
        let ler = GetProcAddress(d, PCSTR(100 as _)).or_else(|| GetProcAddress(d, s!("XInputGetState")))?;
        Some(XInput {
            ler: std::mem::transmute::<unsafe extern "system" fn() -> isize, Ler>(ler),
            pilha: GetProcAddress(d, s!("XInputGetBatteryInformation")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Pilha>(f)),
            vibrar: GetProcAddress(d, s!("XInputSetState")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Vibrar>(f)),
        })
    }).as_ref()
}

/// Um controle de mentira, para os testes. Só vale com a variável `VITRAL_TESTE`.
pub static FINGIDO: Mutex<Option<Cru>> = Mutex::new(None);
/// E o contrário: faz de conta que não há nenhum ligado.
pub static SUMIDO: AtomicBool = AtomicBool::new(false);
pub fn em_teste() -> bool { static T: OnceLock<bool> = OnceLock::new(); *T.get_or_init(|| std::env::var_os("VITRAL_TESTE").is_some()) }

pub const LUGARES: u32 = 4;
pub fn ler(i: u32) -> Option<Cru> {
    if em_teste() && SUMIDO.load(Relaxed) { return None }
    if i == 0 && em_teste() { if let Some(c) = *FINGIDO.lock().unwrap() { return Some(c) } }
    let mut e = Estado::default();
    (unsafe { (xinput()?.ler)(i, &mut e) } == 0).then_some(e.cru)
}
/// De 0 (acabando) a 3 (cheia). No cabo não há o que dizer.
pub fn bateria(i: u32) -> Option<u8> {
    let mut b = [0u8; 2];
    let ok = unsafe { (xinput()?.pilha?)(i, 0, &mut b) } == 0;
    (ok && matches!(b[0], 2 | 3)).then_some(b[1])
}
pub fn vibrar(i: u32) {
    let Some(f) = xinput().and_then(|x| x.vibrar) else { return };
    std::thread::spawn(move || unsafe { f(i, &[16000, 16000]); std::thread::sleep(Duration::from_millis(170)); f(i, &[0, 0]); });
}

const DIRECOES: [&str; 4] = ["cima", "baixo", "esquerda", "direita"];
const BOTOES: [(u16, &str); 11] = [(0x1000, "a"), (0x2000, "b"), (0x4000, "x"), (0x8000, "y"), (0x0100, "lb"), (0x0200, "rb"), (0x0010, "menu"), (0x0020, "ver"), (0x0400, "guia"), (0x0040, "l3"), (0x0080, "r3")];
/// Quanto do direcional conta como apertado.
const LONGE: i16 = 18000;
const ESPERA: Duration = Duration::from_millis(400);
const RITMO: Duration = Duration::from_millis(110);

/// Transforma o estado em apertos. Segurar uma direção repete, como no teclado.
#[derive(Default)]
pub struct Leitor { antes: u16, gatilhos: [bool; 2], direcoes: [Option<Instant>; 4] }
impl Leitor {
    pub fn ler(&mut self, c: &Cru, agora: Instant) -> Vec<&'static str> {
        let mut v: Vec<&str> = BOTOES.iter().filter(|(b, _)| c.botoes & b != 0 && self.antes & b == 0).map(|(_, n)| *n).collect();
        self.antes = c.botoes;
        for (i, (g, n)) in [(c.lt, "lt"), (c.rt, "rt")].into_iter().enumerate() { let sim = g > 120; if sim && !self.gatilhos[i] { v.push(n) } self.gatilhos[i] = sim; }
        // Na diagonal vale só o lado mais empurrado: a tela anda em linha reta.
        let (x, y) = (c.lx as i32, c.ly as i32);
        let deitado = x.abs() > y.abs();
        let quais = [c.botoes & 1 != 0 || !deitado && y > LONGE as i32, c.botoes & 2 != 0 || !deitado && y < -(LONGE as i32), c.botoes & 4 != 0 || deitado && x < -(LONGE as i32), c.botoes & 8 != 0 || deitado && x > LONGE as i32];
        for i in 0..4 {
            match (quais[i], self.direcoes[i]) {
                (true, None) => { v.push(DIRECOES[i]); self.direcoes[i] = Some(agora + ESPERA) }
                (true, Some(t)) if agora >= t => { v.push(DIRECOES[i]); self.direcoes[i] = Some(agora + RITMO) }
                (false, _) => self.direcoes[i] = None,
                _ => {}
            }
        }
        v
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn aperto_conta_uma_vez_e_direcao_repete() {
        let (mut l, t) = (Leitor::default(), Instant::now());
        let a = Cru { botoes: 0x1000 | 0x0400, ..Default::default() };
        assert_eq!((l.ler(&a, t), l.ler(&a, t + ESPERA * 2), l.ler(&Cru::default(), t), l.ler(&a, t)), (vec!["a", "guia"], vec![], vec![], vec!["a", "guia"]));
        let (mut l, d) = (Leitor::default(), Cru { lx: 30000, ly: 9000, ..Default::default() });
        let ms = |n| t + Duration::from_millis(n);
        assert_eq!([0, 200, 400, 450, 510].map(|n| l.ler(&d, ms(n)).len()), [1, 0, 1, 0, 1]);
        assert_eq!(l.ler(&Cru { lx: 5000, ly: -32768, ..Default::default() }, ms(600)), vec!["baixo"], "o fim do curso não estoura");
    }
    /// Nenhum controle também é resposta, e a leitura não pode derrubar nada.
    #[test] #[ignore] fn o_windows_responde() { assert!(xinput().is_some()); for i in 0..LUGARES { println!("{i}: {:?} {:?}", ler(i), bateria(i)) } }
}
