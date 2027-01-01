//! Vidro nativo: borra de verdade o que está atrás da janela e fica por baixo do WebView2 transparente.
//! A tela diz onde estão os cartões; aqui eles viram peças de vidro que se movem junto com o CSS.
use std::{collections::HashMap, ffi::c_void, mem::size_of, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use serde::Deserialize;
use windows::{
    core::*,
    Foundation::TimeSpan,
    Win32::{Foundation::HWND, Graphics::{Dwm::*, Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR}}, System::WinRT::{Composition::ICompositorDesktopInterop, *}, UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, IsZoomed}},
    UI::Composition::{Desktop::DesktopWindowTarget, *},
};
use windows_numerics::{Vector2, Vector3};
use crate::lente::{Anda, Borda, Fonte, Lente, Lugar, Quem};

/// Medidas em pixels lógicos (os mesmos do CSS).
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Cartao { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub r: f32 }

/// Com a borda curva, a peça tem outra por cima, `borda`, e o caminho dela em pixels da janela.
struct Peca { visual: SpriteVisual, forma: CompositionRoundedRectangleGeometry, borda: Option<SpriteVisual>, anda: Option<Anda> }
struct Janela { comp: Compositor, fonte: Option<Fonte>, lisa: bool, toda: Option<f32>, pediu: Option<Instant>, escala: f32, _alvo: DesktopWindowTarget, raiz: ContainerVisual, pecas: Vec<Peca>, geracao: u64, areas: Vec<Cartao>, px: Option<[i32; 4]> }

pub struct Vidro { comp: Compositor, lente: Mutex<Option<Lente>>, janelas: Mutex<HashMap<String, Janela>> }

impl Vidro {
    /// Precisa rodar na thread principal, que tem o laço de mensagens.
    pub fn novo() -> Result<Self> {
        let opcoes = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        // Falha se a thread já tiver uma fila, e nesse caso a existente serve.
        if let Ok(fila) = unsafe { CreateDispatcherQueueController(opcoes) } { std::mem::forget(fila) }
        Ok(Self { comp: Compositor::new()?, lente: Mutex::default(), janelas: Mutex::default() })
    }

    pub fn tem(&self, nome: &str) -> bool { self.janelas.lock().unwrap().contains_key(nome) }
    pub fn soltar(&self, nome: &str) { self.janelas.lock().unwrap().remove(nome); }

    /// Liga ou desliga a borda curva. As janelas perdem o vidro e pedem de novo, já do outro jeito. Diz se mudou.
    pub fn curvar(&self, sim: bool) -> Result<bool> {
        let mut l = self.lente.lock().unwrap();
        if l.is_some() == sim { return Ok(false) }
        let nova = if sim { Some(Lente::nova()?) } else { None };
        self.janelas.lock().unwrap().retain(|_, j| j.lisa);
        *l = nova;
        Ok(true)
    }
    /// As janelas com a borda curva andaram, apareceram ou sumiram, ou o Explorer reabriu. `descansar` para de olhar o que ninguém mais mostra.
    pub fn acertar_lentes(&self, descansar: bool, refazer: bool) {
        // Mexer numa janela pode trazer o aviso de que ela andou no meio do nosso próprio trabalho: aí fica para a próxima volta.
        let (Ok(mut l), Ok(mut janelas)) = (self.lente.try_lock(), self.janelas.try_lock()) else { return };
        let Some(l) = l.as_mut() else { return };
        let (mut usam, mut existem, mut foras, mut bordas) = (vec![], vec![], vec![], vec![]);
        for (nome, j) in janelas.iter_mut() {
            let Some(f) = &mut j.fonte else { continue };
            match l.acompanhar(f) {
                Ok(true) => for p in &mut j.pecas { if let Err(e) = vestir(l, f, &j.raiz, p, j.toda.is_some()) { eprintln!("lente em {nome}: {e}") } },
                Ok(false) => {}
                Err(e) => eprintln!("lente em {nome}: {e}"),
            }
            existem.extend(f.quais());
            if f.por_cima() { foras.push(f.janela()) }
            let (l, a) = f.tamanho();
            // Quem acabou de pedir o vidro ainda vai aparecer: a imagem já fica pronta.
            let aparece = unsafe { IsWindowVisible(f.janela()) }.as_bool() || j.pediu.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
            // Embaixo de uma tela cheia ninguém vê os widgets. Só vale para a tela dela: nas outras, o vidro continua.
            if !aparece || f.da_mesa() && crate::vigia::tomada(f.janela()) || !crate::widgets::a_vista(nome) { continue }
            // A comum pode estar na barra, atrás de outra, ou tomar a tela toda, e aí não há borda para dobrar.
            if f.propria() && unsafe { IsIconic(f.janela()).as_bool() || IsZoomed(f.janela()).as_bool() || crate::lente::tampada(f.janela()) } { continue }
            if let (Some(raio), Some(p)) = (j.toda, j.pecas.first_mut()) {
                let ate = [0.0, 0.0, l, a, raio];
                if p.anda.is_none_or(|x| x.ate != ate) { p.anda = Some(Anda::parada(ate)) }
            }
            let (agora, escala) = (Instant::now(), j.escala);
            // Na folha da tela toda, a peça vai para o lugar dela; na folha própria, só a imagem de trás é que sabe onde a janela está.
            let (canto, de) = if f.propria() { ((0.0, 0.0), f.canto()) } else { (f.canto(), (0.0, 0.0)) };
            let dentro = |c: &Lugar| c[0] < l && c[1] < a && c[0] + c[2] > 0.0 && c[1] + c[3] > 0.0;
            let antes = bordas.len();
            bordas.extend(j.pecas.iter().filter_map(|p| p.anda).filter(|p| dentro(&p.ate) || !p.chegou(agora) && dentro(&p.de)).map(|mut p| {
                for c in [&mut p.de, &mut p.ate] { c[0] += canto.0; c[1] += canto.1 }
                (f.folha(), Borda { anda: p, faixa: (crate::lente::faixa(p.ate[2].min(p.ate[3]) / escala) * escala).round(), canto: de })
            }));
            if bordas.len() > antes { usam.extend(f.quais()) }
        }
        foras.sort_by_key(|h| h.0 as isize);
        if let Err(e) = l.olhar(&usam, &existem, &foras, descansar, refazer) { eprintln!("lente: {e}") }
        l.pintar(bordas);
    }
    /// Área visível em pixels da tela, dentro da janela: esquerda, topo, direita, base.
    pub fn area(&self, nome: &str) -> Option<[i32; 4]> { self.janelas.lock().unwrap().get(nome)?.px }

    /// `lisa` é a que nunca tem borda curva, como a tela da captura.
    pub fn anexar(&self, nome: &str, hwnd: *mut c_void, lisa: bool) -> Result<()> {
        let hwnd = HWND(hwnd);
        let lente = self.lente.lock().unwrap();
        let fonte = lente.as_ref().filter(|_| !lisa).and_then(|l| l.fonte(hwnd, quem_ve(nome, hwnd)).map_err(|e| eprintln!("lente em {nome}: {e}")).ok());
        let comp = match (&*lente, &fonte) { (Some(l), Some(_)) => l.comp.clone(), _ => self.comp.clone() };
        let liga = 1i32;
        let alvo = unsafe {
            DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &liga as *const _ as _, 4)?;
            comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?
        };
        let raiz = comp.CreateContainerVisual()?;
        alvo.SetRoot(&raiz)?;
        self.janelas.lock().unwrap().insert(nome.into(), Janela { comp, fonte, lisa, toda: None, pediu: None, escala: 1.0, _alvo: alvo, raiz, pecas: vec![], geracao: 0, areas: vec![], px: None });
        Ok(())
    }

    /// Para janela comum, que a pessoa estica: uma peça só, do tamanho dela, que acompanha sem a tela pedir. Sem `forca`, fica sem vidro.
    /// `raio` é o canto que o Windows dá a ela, em pixels.
    pub fn cobrir(&self, nome: &str, forca: Option<f32>, raio: f32, escala: f32) -> Result<()> {
        let mut lente = self.lente.lock().unwrap();
        let mut janelas = self.janelas.lock().unwrap();
        let Some(j) = janelas.get_mut(nome) else { return Ok(()) };
        let toda = Vector2 { X: 1.0, Y: 1.0 };
        j.raiz.SetRelativeSizeAdjustment(toda)?;
        (j.escala, j.pediu) = (escala, Some(Instant::now()));
        let Some(forca) = forca else { j.raiz.Children()?.RemoveAll()?; j.pecas.clear(); j.toda = None; return Ok(()) };
        j.toda = Some(raio);
        if j.pecas.is_empty() {
            let visual = j.comp.CreateSpriteVisual()?;
            visual.SetBrush(&j.comp.CreateHostBackdropBrush()?)?;
            visual.SetRelativeSizeAdjustment(toda)?;
            j.raiz.Children()?.InsertAtTop(&visual)?;
            j.pecas.push(Peca { visual, forma: j.comp.CreateRoundedRectangleGeometry()?, borda: None, anda: None });
        }
        let p = &mut j.pecas[0];
        p.visual.SetOpacity(forca.clamp(0.0, 1.0))?;
        if let (Some(l), Some(f)) = (&mut *lente, &j.fonte) { if p.borda.is_none() { vestir(l, f, &j.raiz, p, true)? } l.gravar() }
        Ok(())
    }

    /// Leva o vidro até os cartões em `ms`. `forca` vai de 0 (só transparente) a 1 (borrão cheio).
    /// Devolve a geração, para `recortar` ignorar um pedido que já ficou velho.
    pub fn mover(&self, nome: &str, escala: f32, cartoes: &[Cartao], forca: f32, ms: u32) -> Result<u64> {
        let mut lente = self.lente.lock().unwrap();
        let mut janelas = self.janelas.lock().unwrap();
        let Some(j) = janelas.get_mut(nome) else { return Ok(0) };
        j.pediu = Some(Instant::now());
        j.escala = escala;
        let comp = j.comp.clone();
        while j.pecas.len() > cartoes.len() {
            if let Some(p) = j.pecas.pop() { j.raiz.Children()?.Remove(&p.visual)?; if let Some(g) = p.borda { j.raiz.Children()?.Remove(&g)?; } }
        }
        for (i, c) in cartoes.iter().enumerate() {
            let nova = i >= j.pecas.len();
            if nova {
                let visual = comp.CreateSpriteVisual()?;
                visual.SetBrush(&comp.CreateHostBackdropBrush()?)?;
                let forma = comp.CreateRoundedRectangleGeometry()?;
                visual.SetClip(&comp.CreateGeometricClipWithGeometry(&forma)?)?;
                j.raiz.Children()?.InsertAtTop(&visual)?;
                j.pecas.push(Peca { visual, forma, borda: None, anda: None });
            }
            let p = &mut j.pecas[i];
            let tam = Vector2 { X: c.w * escala, Y: c.h * escala };
            let pos = Vector3 { X: c.x * escala, Y: c.y * escala, Z: 0.0 };
            let raio = Vector2 { X: c.r * escala, Y: c.r * escala };
            p.visual.SetOpacity(forca.clamp(0.0, 1.0))?;
            if let (Some(l), Some(f)) = (&mut *lente, &j.fonte) {
                if p.borda.is_none() { vestir(l, f, &j.raiz, p, false)? }
                let (ate, agora) = ([pos.X, pos.Y, tam.X, tam.Y, raio.X], Instant::now());
                p.anda = Some(match p.anda { Some(a) if !nova && ms > 0 => Anda { de: a.em(agora), ate, comeco: agora, dura: Duration::from_millis(ms as u64) }, _ => Anda::parada(ate) });
            }
            if nova || ms == 0 {
                for n in ["Size", "Offset"] { p.visual.StopAnimation(&n.into())? }
                for n in ["Size", "CornerRadius"] { p.forma.StopAnimation(&n.into())? }
                p.visual.SetSize(tam)?;
                p.visual.SetOffset(pos)?;
                p.forma.SetSize(tam)?;
                p.forma.SetCornerRadius(raio)?;
            } else {
                // Mesma curva do CSS: cubic-bezier(.32, .72, 0, 1).
                let curva = comp.CreateCubicBezierEasingFunction(Vector2 { X: 0.32, Y: 0.72 }, Vector2 { X: 0.0, Y: 1.0 })?;
                let dura = TimeSpan { Duration: ms as i64 * 10_000 };
                let v2 = |v: Vector2| -> Result<Vector2KeyFrameAnimation> {
                    let a = comp.CreateVector2KeyFrameAnimation()?;
                    a.InsertKeyFrameWithEasingFunction(1.0, v, &curva)?;
                    a.SetDuration(dura)?;
                    Ok(a)
                };
                let off = comp.CreateVector3KeyFrameAnimation()?;
                off.InsertKeyFrameWithEasingFunction(1.0, pos, &curva)?;
                off.SetDuration(dura)?;
                p.visual.StartAnimation(&"Size".into(), &v2(tam)?)?;
                p.visual.StartAnimation(&"Offset".into(), &off)?;
                p.forma.StartAnimation(&"Size".into(), &v2(tam)?)?;
                p.forma.StartAnimation(&"CornerRadius".into(), &v2(raio)?)?;
            }
        }
        j.geracao += 1;
        if let (Some(l), true) = (&*lente, j.fonte.is_some()) { l.gravar() }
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

/// O que cada janela vê atrás dela.
fn quem_ve(nome: &str, h: HWND) -> Quem {
    if crate::widgets::qual(nome).is_some() { Quem::Mesa }
    else if crate::acervo::e_nossa(nome) || matches!(nome, "config" | crate::captura::EDITOR | crate::pulso::NOME) { Quem::Atras(h.0 as isize) }
    else { Quem::Programas }
}
/// Põe a borda curva numa peça, ou troca a que ela tem: a janela foi para outra tela, e a folha de lá é outra.
fn vestir(l: &mut Lente, f: &Fonte, raiz: &ContainerVisual, p: &mut Peca, toda: bool) -> Result<()> {
    if let Some(velha) = p.borda.take() { raiz.Children()?.Remove(&velha)?; }
    let b = l.vestir(f, &p.visual, (!toda).then_some(&p.forma))?;
    raiz.Children()?.InsertAbove(&b, &p.visual)?;
    p.borda = Some(b);
    Ok(())
}

/// Para quem só sabe que uma janela de vidro apareceu, de dentro de um aviso do Windows.
static APP: OnceLock<AppHandle> = OnceLock::new();
pub fn vigiar(app: AppHandle) {
    let _ = APP.set(app.clone());
    let app2 = app.clone();
    std::thread::spawn(move || {
        let app3 = app2.clone();
        crate::lente::escutar(move || app2.state::<crate::config::Guardada>().ler().lente, move || { let a = app3.clone(); let _ = app3.run_on_main_thread(move || a.state::<Vidro>().acertar_lentes(false, true)); })
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        if !app.state::<crate::config::Guardada>().ler().lente { continue }
        let (a, refazer) = (app.clone(), crate::lente::quebrou());
        let _ = app.run_on_main_thread(move || {
            let v = a.state::<Vidro>();
            if refazer { let _ = v.curvar(false); if let Err(e) = v.curvar(true) { eprintln!("lente: {e}") } let _ = a.emit("vidro", ()); } else { v.acertar_lentes(true, false) }
        });
    });
}
pub fn apareceu() { if let Some(app) = APP.get() { let a = app.clone(); let _ = app.run_on_main_thread(move || a.state::<Vidro>().acertar_lentes(false, false)); } }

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
