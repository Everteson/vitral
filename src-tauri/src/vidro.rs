//! Vidro nativo: borra de verdade o que está atrás da janela e fica por baixo do WebView2 transparente.
//! A tela diz onde estão os cartões; aqui eles viram peças de vidro que se movem junto com o CSS.
use std::{collections::HashMap, ffi::c_void, mem::size_of, sync::Mutex};
use serde::Deserialize;
use windows::{
    core::*,
    Foundation::TimeSpan,
    Win32::{Foundation::HWND, Graphics::{Dwm::*, Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR}}, System::WinRT::{Composition::ICompositorDesktopInterop, *}},
    UI::Composition::{Desktop::DesktopWindowTarget, *},
};
use windows_numerics::{Vector2, Vector3};

/// Medidas em pixels lógicos (os mesmos do CSS).
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Cartao { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub r: f32 }

struct Peca { visual: SpriteVisual, forma: CompositionRoundedRectangleGeometry }
struct Janela { _alvo: DesktopWindowTarget, raiz: ContainerVisual, pecas: Vec<Peca>, geracao: u64, areas: Vec<Cartao>, px: Option<[i32; 4]> }

pub struct Vidro { comp: Compositor, janelas: Mutex<HashMap<String, Janela>> }

impl Vidro {
    /// Precisa rodar na thread principal, que tem o laço de mensagens.
    pub fn novo() -> Result<Self> {
        let opcoes = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        // Falha se a thread já tiver uma fila, e nesse caso a existente serve.
        if let Ok(fila) = unsafe { CreateDispatcherQueueController(opcoes) } { std::mem::forget(fila) }
        Ok(Self { comp: Compositor::new()?, janelas: Mutex::default() })
    }

    pub fn tem(&self, nome: &str) -> bool { self.janelas.lock().unwrap().contains_key(nome) }
    pub fn soltar(&self, nome: &str) { self.janelas.lock().unwrap().remove(nome); }
    /// Área visível em pixels da tela, dentro da janela: esquerda, topo, direita, base.
    pub fn area(&self, nome: &str) -> Option<[i32; 4]> { self.janelas.lock().unwrap().get(nome)?.px }

    pub fn anexar(&self, nome: &str, hwnd: *mut c_void) -> Result<()> {
        let hwnd = HWND(hwnd);
        let liga = 1i32;
        let alvo = unsafe {
            DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &liga as *const _ as _, 4)?;
            self.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?
        };
        let raiz = self.comp.CreateContainerVisual()?;
        alvo.SetRoot(&raiz)?;
        self.janelas.lock().unwrap().insert(nome.into(), Janela { _alvo: alvo, raiz, pecas: vec![], geracao: 0, areas: vec![], px: None });
        Ok(())
    }

    /// Para janela comum, que a pessoa estica: uma peça só, do tamanho dela, que acompanha sem a tela pedir. Sem `forca`, fica sem vidro.
    pub fn cobrir(&self, nome: &str, forca: Option<f32>) -> Result<()> {
        let mut janelas = self.janelas.lock().unwrap();
        let Some(j) = janelas.get_mut(nome) else { return Ok(()) };
        let toda = Vector2 { X: 1.0, Y: 1.0 };
        j.raiz.SetRelativeSizeAdjustment(toda)?;
        let Some(forca) = forca else { j.raiz.Children()?.RemoveAll()?; j.pecas.clear(); return Ok(()) };
        if j.pecas.is_empty() {
            let visual = self.comp.CreateSpriteVisual()?;
            visual.SetBrush(&self.comp.CreateHostBackdropBrush()?)?;
            visual.SetRelativeSizeAdjustment(toda)?;
            j.raiz.Children()?.InsertAtTop(&visual)?;
            j.pecas.push(Peca { visual, forma: self.comp.CreateRoundedRectangleGeometry()? });
        }
        j.pecas[0].visual.SetOpacity(forca.clamp(0.0, 1.0))
    }

    /// Leva o vidro até os cartões em `ms`. `forca` vai de 0 (só transparente) a 1 (borrão cheio).
    /// Devolve a geração, para `recortar` ignorar um pedido que já ficou velho.
    pub fn mover(&self, nome: &str, escala: f32, cartoes: &[Cartao], forca: f32, ms: u32) -> Result<u64> {
        let mut janelas = self.janelas.lock().unwrap();
        let Some(j) = janelas.get_mut(nome) else { return Ok(0) };
        while j.pecas.len() > cartoes.len() {
            if let Some(p) = j.pecas.pop() { j.raiz.Children()?.Remove(&p.visual)?; }
        }
        for (i, c) in cartoes.iter().enumerate() {
            let nova = i >= j.pecas.len();
            if nova {
                let visual = self.comp.CreateSpriteVisual()?;
                visual.SetBrush(&self.comp.CreateHostBackdropBrush()?)?;
                let forma = self.comp.CreateRoundedRectangleGeometry()?;
                visual.SetClip(&self.comp.CreateGeometricClipWithGeometry(&forma)?)?;
                j.raiz.Children()?.InsertAtTop(&visual)?;
                j.pecas.push(Peca { visual, forma });
            }
            let p = &j.pecas[i];
            let tam = Vector2 { X: c.w * escala, Y: c.h * escala };
            let pos = Vector3 { X: c.x * escala, Y: c.y * escala, Z: 0.0 };
            let raio = Vector2 { X: c.r * escala, Y: c.r * escala };
            p.visual.SetOpacity(forca.clamp(0.0, 1.0))?;
            if nova || ms == 0 {
                for n in ["Size", "Offset"] { p.visual.StopAnimation(&n.into())? }
                for n in ["Size", "CornerRadius"] { p.forma.StopAnimation(&n.into())? }
                p.visual.SetSize(tam)?;
                p.visual.SetOffset(pos)?;
                p.forma.SetSize(tam)?;
                p.forma.SetCornerRadius(raio)?;
            } else {
                // Mesma curva do CSS: cubic-bezier(.32, .72, 0, 1).
                let curva = self.comp.CreateCubicBezierEasingFunction(Vector2 { X: 0.32, Y: 0.72 }, Vector2 { X: 0.0, Y: 1.0 })?;
                let dura = TimeSpan { Duration: ms as i64 * 10_000 };
                let v2 = |v: Vector2| -> Result<Vector2KeyFrameAnimation> {
                    let a = self.comp.CreateVector2KeyFrameAnimation()?;
                    a.InsertKeyFrameWithEasingFunction(1.0, v, &curva)?;
                    a.SetDuration(dura)?;
                    Ok(a)
                };
                let off = self.comp.CreateVector3KeyFrameAnimation()?;
                off.InsertKeyFrameWithEasingFunction(1.0, pos, &curva)?;
                off.SetDuration(dura)?;
                p.visual.StartAnimation(&"Size".into(), &v2(tam)?)?;
                p.visual.StartAnimation(&"Offset".into(), &off)?;
                p.forma.StartAnimation(&"Size".into(), &v2(tam)?)?;
                p.forma.StartAnimation(&"CornerRadius".into(), &v2(raio)?)?;
            }
        }
        j.geracao += 1;
        Ok(j.geracao)
    }

    /// Só as áreas recebidas existem para o mouse; o resto da janela deixa o clique passar.
    /// Durante a animação vale a união do antes e do depois, e no fim só o depois.
    pub fn recortar(&self, nome: &str, hwnd: *mut c_void, escala: f32, areas: &[Cartao], geracao: u64, fim: bool) {
        let mut janelas = self.janelas.lock().unwrap();
        let Some(j) = janelas.get_mut(nome) else { return };
        if j.geracao != geracao { return }
        j.areas = if fim { areas.to_vec() } else { juntar(&j.areas, areas) };
        let px = |v: f32| (v * escala).round() as i32;
        let lados = |a: &Cartao| [px(a.x), px(a.y), px(a.x + a.w), px(a.y + a.h)];
        j.px = j.areas.iter().copied().reduce(unir).map(|a| lados(&a));
        unsafe {
            let tudo = CreateRectRgn(0, 0, 0, 0);
            for [e, t, d, b] in j.areas.iter().map(lados) {
                let r = CreateRectRgn(e - 1, t - 1, d + 1, b + 1);
                CombineRgn(Some(tudo), Some(tudo), Some(r), RGN_OR);
                let _ = DeleteObject(r.into());
            }
            // O Windows passa a ser dono da região.
            SetWindowRgn(HWND(hwnd), Some(tudo), true);
        }
    }
}

/// O caminho de cada cartão durante a animação. Se a quantidade mudou, valem os de antes e os de depois.
fn juntar(antes: &[Cartao], depois: &[Cartao]) -> Vec<Cartao> {
    if antes.len() == depois.len() { antes.iter().zip(depois).map(|(a, b)| unir(*a, *b)).collect() } else { [antes, depois].concat() }
}

pub fn unir(a: Cartao, b: Cartao) -> Cartao {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Cartao { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y, r: a.r.max(b.r) }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn uniao_cobre_os_dois() {
        let u = unir(Cartao { x: 100., y: 10., w: 200., h: 36., r: 18. }, Cartao { x: 40., y: 10., w: 440., h: 136., r: 22. });
        assert_eq!((u.x, u.y, u.w, u.h), (40., 10., 440., 136.));
    }
    #[test]
    fn cada_grupo_anda_no_seu_caminho() {
        let c = |x, y| Cartao { x, y, w: 100., h: 36., r: 18. };
        let v = juntar(&[c(12., -44.), c(900., -44.)], &[c(12., 8.), c(900., 8.)]);
        assert_eq!(v.iter().map(|a| (a.x, a.y, a.w, a.h)).collect::<Vec<_>>(), [(12., -44., 100., 88.), (900., -44., 100., 88.)]);
        assert_eq!(juntar(&[c(0., 0.)], &[c(0., 0.), c(200., 0.)]).len(), 3);
    }
}
