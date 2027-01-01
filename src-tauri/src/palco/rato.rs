//! O modo mouse: o controle anda com a seta, clica, rola e digita nos programas que não foram feitos para ele.
use std::{mem::size_of, time::Duration};
use windows::{core::*, Win32::{Foundation::{HWND, POINT}, System::Com::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::{GetCursorPos, GetDesktopWindow, SetCursorPos}}}};
use super::controle::Cru;

/// De -1 a 1, sem o tremor do meio, e mais fino perto dele.
fn eixo(v: i16) -> f32 { const MORTO: f32 = 0.18; let v = v as f32 / 32768.0; if v.abs() < MORTO { 0.0 } else { let n = ((v.abs() - MORTO) / (1.0 - MORTO)).min(1.0); n.powf(1.8) * v.signum() } }

#[derive(Default)]
pub struct Rato { antes: u16, resto: (f32, f32), roda: (f32, f32) }
impl Rato {
    pub fn andar(&mut self, c: &Cru, dt: Duration, apertos: &[&str]) {
        let s = dt.as_secs_f32().min(0.05);
        // Com o gatilho da esquerda, anda devagar para acertar coisa pequena.
        let veloz = if c.lt > 120 { 380.0 } else { 1700.0 } * s;
        self.resto = (self.resto.0 + eixo(c.lx) * veloz, self.resto.1 - eixo(c.ly) * veloz);
        let (x, y) = (self.resto.0.trunc(), self.resto.1.trunc());
        if x != 0.0 || y != 0.0 {
            self.resto = (self.resto.0 - x, self.resto.1 - y);
            let mut p = POINT::default();
            unsafe { if GetCursorPos(&mut p).is_ok() { let _ = SetCursorPos(p.x + x as i32, p.y + y as i32); } }
        }
        self.roda = (self.roda.0 + eixo(c.rx) * 1500.0 * s, self.roda.1 + eixo(c.ry) * 1500.0 * s);
        for (v, f) in [(&mut self.roda.1, MOUSEEVENTF_WHEEL), (&mut self.roda.0, MOUSEEVENTF_HWHEEL)] { if v.abs() >= 20.0 { mandar(f, v.trunc() as i32); *v -= v.trunc(); } }
        for (b, desce, sobe) in [(0x1000, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP), (0x2000, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)] {
            if (c.botoes ^ self.antes) & b != 0 { mandar(if c.botoes & b != 0 { desce } else { sobe }, 0) }
        }
        self.antes = c.botoes;
        for a in apertos {
            match *a {
                "cima" if c.botoes & 1 != 0 => tecla(VK_UP), "baixo" if c.botoes & 2 != 0 => tecla(VK_DOWN), "esquerda" if c.botoes & 4 != 0 => tecla(VK_LEFT), "direita" if c.botoes & 8 != 0 => tecla(VK_RIGHT),
                "x" => tecla(VK_BACK), "menu" => tecla(VK_RETURN), "lb" => tecla(VK_BROWSER_BACK), "rb" => tecla(VK_TAB), "ver" => tecla(VK_ESCAPE),
                "y" => { std::thread::spawn(teclado); }
                _ => {}
            }
        }
    }
    /// Saindo do modo com o botão apertado, o clique não pode ficar preso.
    pub fn soltar(&mut self) {
        if self.antes & 0x1000 != 0 { mandar(MOUSEEVENTF_LEFTUP, 0) }
        if self.antes & 0x2000 != 0 { mandar(MOUSEEVENTF_RIGHTUP, 0) }
        *self = Self::default();
    }
}
fn mandar(f: MOUSE_EVENT_FLAGS, dado: i32) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, mouseData: dado as u32, ..Default::default() } } }; unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } }
fn tecla(k: VIRTUAL_KEY) { crate::dock::teclar(&[k]) }

#[interface("37c994e7-432b-4834-a2f7-dce1f13b834b")]
unsafe trait ITecladoNaTela: IUnknown { fn alternar(&self, janela: HWND) -> HRESULT; }
/// Mostra ou esconde o teclado na tela do próprio Windows.
fn teclado() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let abrir = || CoCreateInstance::<_, ITecladoNaTela>(&GUID::from_u128(0x4ce576fa_83dc_4f88_951c_9d0782b4e376), None, CLSCTX_ALL);
        let t = abrir().or_else(|_| {
            // O programa dele ainda não subiu desde que o PC ligou.
            let p = std::env::var("CommonProgramFiles").unwrap_or_default();
            crate::apps::abrir(&crate::apps::id_do_arquivo(&format!(r"{p}\microsoft shared\ink\TabTip.exe")));
            std::thread::sleep(Duration::from_millis(500));
            abrir()
        });
        match t { Ok(t) => { let _ = t.alternar(GetDesktopWindow()); } Err(e) => eprintln!("teclado na tela: {e}") }
        CoUninitialize();
    }
}

#[cfg(test)]
mod testes {
    use super::eixo;
    #[test]
    fn parado_nao_anda_e_o_fim_e_inteiro() {
        assert_eq!((eixo(0), eixo(4000), eixo(-4000)), (0.0, 0.0, 0.0));
        assert!((eixo(i16::MAX) - 1.0).abs() < 0.001 && (eixo(i16::MIN) + 1.0).abs() < 0.001 && eixo(16000) < 0.3);
    }
}
