//! Dock: os apps fixados e os abertos, com as janelas de cada um.
use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex, OnceLock}, thread, time::{Duration, Instant}};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::{core::*, Win32::{
    Foundation::*, Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS}, Storage::Packaging::Appx::GetApplicationUserModelId, System::{Com::*, Threading::*},
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::{PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}}, WindowsAndMessaging::*},
}};
use crate::{alternador, apps::{self, App}, barra, beirada::{self, Beira, Lado}, config::Guardada, liquido, vigia};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Janela { pub h: i64, pub titulo: String, pub ativa: bool }
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Item { pub id: String, pub nome: String, pub fixo: bool, pub janelas: Vec<Janela> }

static ITENS: Mutex<Vec<Item>> = Mutex::new(vec![]);
const N: usize = Lado::DOCKS.len();
/// O menu está aberto: não some debaixo do mouse. Um por tela, como os outros dois.
static SEGURO: [AtomicBool; N] = [const { AtomicBool::new(false) }; N];
static VISIVEL: [AtomicBool; N] = [const { AtomicBool::new(false) }; N];
/// Os ícones da bandeja ficam no canto, e só se escondem se uma janela passar por cima deles.
static CANTO: AtomicBool = AtomicBool::new(false);
pub fn bandeja_visivel() -> bool { CANTO.load(Relaxed) }
pub fn segurar(l: Lado, v: bool) { SEGURO[l.qual()].store(v, Relaxed) }
pub fn ler(l: Lado) -> (Vec<Item>, bool, bool) { (ITENS.lock().unwrap().clone(), VISIVEL[l.qual()].load(Relaxed), l == Lado::Dock && CANTO.load(Relaxed)) }

/// Onde o dock e a bandeja ficam quando estão à vista, em pixels do CSS dentro da janela. Quem desenha é que sabe (`Dock.vue`).
type Area = Option<[f64; 4]>;
static AREAS: Mutex<[[Area; 2]; N]> = Mutex::new([[None, None]; N]);
pub fn lugares(l: Lado, dock: Area, canto: Area) { AREAS.lock().unwrap()[l.qual()] = [dock, canto] }
unsafe fn na_tela(l: Lado, h: HWND) -> [Option<RECT>; 2] {
    let (e, mut r) = (GetDpiForWindow(h) as f64 / 96.0, RECT::default());
    let _ = GetWindowRect(h, &mut r);
    AREAS.lock().unwrap()[l.qual()].map(|a| a.map(|[x, y, w, a]| RECT { left: r.left + (x * e) as i32, top: r.top + (y * e) as i32, right: r.left + ((x + w) * e) as i32, bottom: r.top + ((y + a) * e) as i32 }))
}

pub fn area_do_dock(l: Lado) -> Option<RECT> { let h = beirada::janela(l)?; let [dock, _] = unsafe { na_tela(l, h) }; dock }
/// Um painel que nasce embaixo, entre `e` e `d`, precisa parar em cima da bandeja. Em pixels da tela.
pub fn topo_da_bandeja(e: i32, d: i32) -> Option<i32> {
    let area = unsafe { na_tela(Lado::Dock, beirada::janela(Lado::Dock)?) }[1]?;
    (bandeja_visivel() && area.left < d && e < area.right).then_some(area.top)
}

/// Onde está o ícone de cada app, em cada tela: as janelas dele e o lugar, em pixels da janela do dock.
pub type Icones = Vec<(Vec<i64>, [f64; 4])>;
static ICONES: Mutex<[Icones; N]> = Mutex::new([const { vec![] }; N]);
pub fn icones(l: Lado, v: Icones) { ICONES.lock().unwrap()[l.qual()] = v }
/// O meio do ícone de uma janela e o lado dele, na tela pedida. Com o dock escondido, é o lugar em que ele sumiu.
pub fn lugar_do_icone(h: i64, tela: &RECT) -> Option<(f32, f32, f32)> {
    let v = ICONES.lock().unwrap();
    Lado::DOCKS.into_iter().find_map(|l| {
        let (j, t) = (beirada::janela(l)?, beirada::tela(l)?);
        if t.toda != *tela { return None }
        let (_, [x, y, w, a]) = v[l.qual()].iter().find(|(hs, _)| hs.contains(&h))?;
        let (mut r, e) = (RECT::default(), unsafe { GetDpiForWindow(j) } as f64 / 96.0);
        unsafe { GetWindowRect(j, &mut r) }.ok()?;
        Some((r.left as f32 + ((x + w / 2.0) * e) as f32, r.top as f32 + ((y + a / 2.0) * e) as f32, (w.min(*a) * e) as f32))
    })
}
/// O app da janela que está na frente.
pub fn da_frente() -> Option<App> { unsafe { let h = GetForegroundWindow(); if h.is_invalid() { return None } let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); Some(app_da_janela(h, pid)) } }
/// Uma das que o dock mostra.
pub fn e_de_programa(h: i64) -> bool { nossas(h) }
/// As imagens ao vivo no balão de cada dock.
static PREVIAS: Mutex<[Vec<alternador::Viva>; N]> = Mutex::new([const { vec![] }; N]);
/// O caminho do balão entre dois apps, igual ao que a tela faz. `degraus` é o passo do tema de pixels.
#[derive(Deserialize)]
pub struct Anda { de: [f64; 4], ate: [f64; 4], dura: u64, degraus: u32 }
impl Anda {
    fn em(&self, passou: f64) -> [f64; 4] {
        let t = (passou * 1000.0 / self.dura.max(1) as f64).min(1.0);
        let t = if self.degraus > 0 { (t * self.degraus as f64).floor() / self.degraus as f64 } else { crate::lente::curva(t as f32) as f64 };
        std::array::from_fn(|i| self.de[i] + (self.ate[i] - self.de[i]) * t)
    }
}
fn nossas(h: i64) -> bool { ITENS.lock().unwrap().iter().any(|i| i.janelas.iter().any(|j| j.h == h)) }
/// Largura dividida pela altura de cada janela.
pub fn previa(dona: HWND, janelas: &[i64]) -> Vec<f64> { janelas.iter().map(|h| if nossas(*h) { unsafe { alternador::proporcao(dona, HWND(*h as isize as _)) } } else { 1.6 }).collect() }
/// Troca as imagens pelas destes lugares. Sem nenhum, só tira as que estavam.
pub fn miniaturas(l: Lado, dona: HWND, escala: f64, lugares: Vec<alternador::Lugar>, anda: Option<Anda>) {
    static VEZ: [AtomicU32; N] = [const { AtomicU32::new(0) }; N];
    let (mut p, q) = (PREVIAS.lock().unwrap(), l.qual());
    let vez = VEZ[q].fetch_add(1, Relaxed) + 1;
    let anda = anda.filter(|a| a.dura > 0 && !lugares.is_empty());
    // As novas entram antes de as velhas saírem, para não piscar.
    let caixa = |a: &Anda, t: f64| Some((a.em(t), [a.ate[0], a.ate[1]]));
    let novas = unsafe { alternador::desenhar(dona, escala, lugares.into_iter().filter(|x| nossas(x.h)), anda.as_ref().and_then(|a| caixa(a, 0.0))) };
    p[q].clear();
    p[q] = novas;
    let Some(a) = anda else { return };
    let comeco = Instant::now();
    thread::spawn(move || loop {
        unsafe { let _ = DwmFlush(); }
        let (p, t) = (PREVIAS.lock().unwrap(), comeco.elapsed().as_secs_f64());
        if VEZ[q].load(Relaxed) != vez { return }
        for v in &p[q] { v.por(escala, caixa(&a, t)) }
        if t * 1000.0 >= a.dura as f64 { return }
    });
}

const PASSO: Duration = Duration::from_millis(80);

/// O que o vigia sabe do dock de uma tela.
#[derive(Clone, Copy, Default)]
struct Olho { seguidas: u32, longe: u32, sumindo: u32, perto: bool, livre: bool, livre_canto: bool }

/// Guarda o que passou a valer e diz se algo mudou. Os dois podem mudar na mesma volta, e isso ainda é uma mudança.
fn trocou(dock: &AtomicBool, canto: &AtomicBool, tem_canto: bool, v: bool, vc: bool) -> bool {
    let (a, b) = (dock.swap(v, Relaxed) != v, tem_canto && canto.swap(vc, Relaxed) != vc);
    a || b
}

pub fn iniciar(app: AppHandle) {
    thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let (mut volta, mut olhos, mut fixo, mut beira) = (0u32, [Olho::default(); N], false, Beira::Baixo);
        let dizer = |l: Lado, v: bool, vc: bool| {
            let q = l.qual();
            if trocou(&VISIVEL[q], &CANTO, l == Lado::Dock, v, vc) { let _ = app.emit_to(l.nome(), "dock-visivel", (v, vc)); }
        };
        loop {
            thread::sleep(PASSO);
            // Em tela cheia a janela dele nem aparece: descansa, e a tela para de ler também.
            // A não ser que a pessoa queira chamar o dock com o mouse: aí ele fica de olho só na beirada.
            let chama = vigia::chama_na_cheia(&app);
            for l in Lado::DOCKS { if beirada::janela(l).is_none() || vigia::tapada(l) && !chama { olhos[l.qual()] = Olho::default(); dizer(l, false, false); } }
            let vivos: Vec<(Lado, HWND, RECT)> = Lado::DOCKS.into_iter().filter(|l| chama || !vigia::tapada(*l)).filter_map(|l| Some((l, beirada::janela(l)?, beirada::tela(l)?.toda))).collect();
            if vivos.is_empty() { volta = 0; thread::sleep(PASSO * 5); continue }
            let parado = vivos.iter().all(|(l, ..)| vigia::tapada(*l) && !olhos[l.qual()].perto);
            if parado { volta = 0 } else if volta % 4 == 0 {
                let brutas = unsafe { abertas() };
                let c = app.state::<Guardada>().ler();
                for (l, h, _) in &vivos {
                    let areas = unsafe { na_tela(*l, *h) };
                    let sobra = |a: Option<RECT>| c.dock.modo != "ocultar" && a.is_none_or(|a| !brutas.iter().any(|b| !b.minimizada && cruzam(b.area, a)));
                    let o = &mut olhos[l.qual()];
                    (o.livre, o.livre_canto) = (sobra(areas[0]), sobra(areas[1]));
                }
                fixo = c.dock.modo == "fixo";
                beira = beirada::beira(Lado::Dock, &c);
                let novos = montar(&fixados(&app), &CONHECIDAS.lock().unwrap().reconhecer(brutas), vigia::ultimo());
                let mudou = { let mut i = ITENS.lock().unwrap(); let m = *i != novos; if m { *i = novos.clone() } m };
                // Todos, mesmo o que está escondido: quando ele voltar já mostra o certo.
                if mudou { for l in Lado::DOCKS { if beirada::janela(l).is_some() { let _ = app.emit_to(l.nome(), "dock-itens", novos.clone()); } } }
            }
            if !parado { volta = volta.wrapping_add(1) }
            for (l, h, t) in vivos {
                let (o, cheia) = (&mut olhos[l.qual()], vigia::tapada(l));
                let dentro = unsafe { mouse(t, beira, na_tela(l, h), o.perto) } || o.perto && l == Lado::Dock && crate::painel_de_baixo(&app);
                o.seguidas = if dentro { o.seguidas + 1 } else { 0 };
                o.longe = if dentro { 0 } else { o.longe + 1 };
                o.perto = if o.perto { o.longe < 8 } else { o.seguidas >= 3 && (!cheia || vigia::pode_chamar()) };
                let fica = fixo && !cheia || o.perto || SEGURO[l.qual()].load(Relaxed) || crate::iniciar::aberto_em(l);
                // Em tela cheia a janela só existe enquanto é chamada, e espera a saída dele terminar para se esconder.
                o.sumindo = if fica { 0 } else { o.sumindo.saturating_add(1) };
                if cheia { unsafe { match IsWindowVisible(h).as_bool() { false if fica => vigia::trazer_por_cima(h), true if o.sumindo == 8 => { let _ = ShowWindowAsync(h, SW_HIDE); } _ => {} } } }
                dizer(l, fica || o.livre && !cheia, fica || o.livre_canto && !cheia);
            }
        }
    });
}

fn cruzam(a: RECT, b: RECT) -> bool { a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom }

unsafe fn mouse(t: RECT, beira: Beira, areas: [Option<RECT>; 2], perto: bool) -> bool {
    let mut p = POINT::default();
    GetCursorPos(&mut p).is_ok() && chama(p, t, beira, areas, perto)
}
/// Escondido, responde na beirada inteira da tela. À vista, também dele até a beirada, para o mouse poder passar por cima da barra do Windows.
/// Vale também segurando um ícone, que é como se põe um app novo nele.
fn chama(p: POINT, t: RECT, beira: Beira, areas: [Option<RECT>; 2], perto: bool) -> bool {
    const FOLGA: i32 = 16;
    let dentro = |r: RECT| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
    let faixa = match beira { Beira::Cima => RECT { bottom: t.top + 2, ..t }, Beira::Baixo => RECT { top: t.bottom - 2, ..t }, Beira::Esquerda => RECT { right: t.left + 2, ..t }, Beira::Direita => RECT { left: t.right - 2, ..t } };
    dentro(t) && (dentro(faixa) || perto && areas.into_iter().flatten().any(|a| {
        let a = RECT { left: a.left - FOLGA, top: a.top - FOLGA, right: a.right + FOLGA, bottom: a.bottom + FOLGA };
        dentro(match beira { Beira::Cima => RECT { top: t.top, ..a }, Beira::Baixo => RECT { bottom: t.bottom, ..a }, Beira::Esquerda => RECT { left: t.left, ..a }, Beira::Direita => RECT { right: t.right, ..a } })
    }))
}

// ---------- janelas abertas ----------
pub struct Bruta { pub h: isize, pid: u32, pub titulo: String, pub area: RECT, pub minimizada: bool }

/// As mesmas janelas que a barra do Windows mostraria.
unsafe fn abertas() -> Vec<Bruta> {
    unsafe extern "system" fn uma(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<Bruta>);
        if !IsWindowVisible(h).as_bool() { return TRUE }
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let dona = GetWindow(h, GW_OWNER).is_ok_and(|d| !d.is_invalid());
        if !entra(ex, dona) { return TRUE }
        let (mut escondida, mut t, mut c, mut pid) = (0u32, [0u16; 256], [0u16; 64], 0u32);
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut escondida as *mut _ as _, 4);
        let n = GetWindowTextW(h, &mut t) as usize;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let classe = GetClassNameW(h, &mut c) as usize;
        if escondida != 0 || n == 0 || pid == GetCurrentProcessId() && !crate::acervo::e_janela(h) && !crate::pulso::e_janela(h) || matches!(String::from_utf16_lossy(&c[..classe]).as_str(), "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow") { return TRUE }
        let mut area = RECT::default();
        let _ = GetWindowRect(h, &mut area);
        v.push(Bruta { h: h.0 as isize, pid, titulo: String::from_utf16_lossy(&t[..n]), area, minimizada: IsIconic(h).as_bool() });
        TRUE
    }
    let mut v = vec![];
    let _ = EnumWindows(Some(uma), LPARAM(&mut v as *mut _ as isize));
    v
}
/// De quem é cada uma, para o Pulso.
pub fn janelas_e_donos() -> Vec<(u32, isize, String)> { unsafe { abertas() }.into_iter().map(|b| (b.pid, b.h, b.titulo)).collect() }
/// Só os números das janelas.
pub fn abertas_simples() -> Vec<isize> { unsafe { abertas() }.into_iter().map(|b| b.h).collect() }
/// Onde estão, da frente para trás, sem a borda invisível que o Windows põe em volta. Para a captura.
pub fn areas_abertas() -> Vec<RECT> {
    unsafe { abertas() }.into_iter().filter(|b| !b.minimizada).map(|b| { let mut r = RECT::default(); if unsafe { DwmGetWindowAttribute(HWND(b.h as _), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32) }.is_ok() { r } else { b.area } }).collect()
}
/// Janela que não aceita foco é enfeite (como a nossa ilha), e não um app.
fn entra(ex: WINDOW_EX_STYLE, tem_dona: bool) -> bool {
    !ex.contains(WS_EX_TOOLWINDOW) && !ex.contains(WS_EX_NOACTIVATE) && (!tem_dona || ex.contains(WS_EX_APPWINDOW))
}

/// Descobrir o app de uma janela custa; feito uma vez, fica guardado até ela fechar. A ordem é a de chegada.
static CONHECIDAS: Mutex<Conhecidas> = Mutex::new(Conhecidas { quem: None, conta: 0 });
/// Para o Alt + Tab, na ordem em que estão empilhadas na tela.
pub fn abertas_com_app() -> Vec<(Bruta, App)> {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let brutas = unsafe { abertas() };
    let mut c = CONHECIDAS.lock().unwrap();
    brutas.into_iter().map(|b| { let (_, app, _) = c.de(b.h, b.pid); let app = app.clone(); (b, app) }).collect()
}
struct Conhecidas { quem: Option<HashMap<isize, (u32, App, u64)>>, conta: u64 }
struct Aberta { h: isize, titulo: String, app: App }
impl Conhecidas {
    fn de(&mut self, h: isize, pid: u32) -> &(u32, App, u64) {
        let conta = &mut self.conta;
        self.quem.get_or_insert_default().entry(h).or_insert_with(|| { *conta += 1; (pid, unsafe { app_da_janela(HWND(h as _), pid) }, *conta) })
    }
    fn reconhecer(&mut self, brutas: Vec<Bruta>) -> Vec<Aberta> {
        self.quem.get_or_insert_default().retain(|h, (pid, ..)| brutas.iter().any(|b| b.h == *h && b.pid == *pid));
        let mut v: Vec<(u64, Aberta)> = brutas.into_iter().map(|b| {
            let (_, app, n) = self.de(b.h, b.pid);
            (*n, Aberta { h: b.h, titulo: b.titulo, app: app.clone() })
        }).collect();
        v.sort_by_key(|(n, _)| *n);
        v.into_iter().map(|(_, a)| a).collect()
    }
}

const ID_DO_APP: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

unsafe fn app_da_janela(h: HWND, pid: u32) -> App {
    if crate::pulso::e_janela(h) { if let Some(a) = apps::por_id(crate::pulso::APP) { return a } }
    if crate::acervo::e_janela(h) { if let Some(a) = apps::por_id(crate::acervo::EXPLORER) { return a } }
    let da_janela = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|p| p.GetValue(&ID_DO_APP)).map(|v| v.to_string()).ok().filter(|s| !s.is_empty());
    let (mut pacote, mut exe) = (None, String::new());
    if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let (mut b, mut n) = ([0u16; 512], 512u32);
        if GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))).is_ok() { pacote = Some(String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)])) }
        n = 512;
        if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { exe = String::from_utf16_lossy(&b[..n as usize]) }
        let _ = CloseHandle(p);
    }
    let explorador = exe.to_lowercase().ends_with("\\explorer.exe").then(|| "Microsoft.Windows.Explorer".to_string());
    for id in [da_janela, pacote, explorador].into_iter().flatten() { if let Some(a) = apps::por_id(&id) { return a } }
    apps::por_alvo(&exe).unwrap_or_else(|| apps::do_arquivo(&exe))
}

/// Fixados na ordem da pessoa, e depois os outros abertos, por ordem de chegada.
fn montar(fixos: &[App], abertas: &[Aberta], ativa: isize) -> Vec<Item> {
    let mut v: Vec<Item> = fixos.iter().map(|a| Item { id: a.id.clone(), nome: a.nome.clone(), fixo: true, janelas: vec![] }).collect();
    for a in abertas {
        let j = Janela { h: a.h as i64, titulo: a.titulo.clone(), ativa: a.h == ativa };
        match v.iter_mut().find(|i| i.id.eq_ignore_ascii_case(&a.app.id)) { Some(i) => i.janelas.push(j), None => v.push(Item { id: a.app.id.clone(), nome: a.app.nome.clone(), fixo: false, janelas: vec![j] }) }
    }
    v
}

// ---------- fixados ----------
/// Quem ainda não escolheu começa com os mesmos da barra do Windows, na mesma ordem.
pub fn fixados(app: &AppHandle) -> Vec<App> {
    static PADRAO: OnceLock<Vec<App>> = OnceLock::new();
    if let Some(a) = app.state::<Guardada>().ler().dock.apps { return a }
    PADRAO.get_or_init(|| {
        let v = unsafe { da_barra_do_windows() }.unwrap_or_default();
        if v.is_empty() { apps::sugerir().unwrap_or_default() } else { v }
    }).clone()
}
/// A barra mostra juntos os fixados e os que só estão abertos. Fixado é o que tem atalho na pasta dela, ou o que está lá sem janela.
unsafe fn da_barra_do_windows() -> Result<Vec<App>> {
    let pasta = std::env::var("APPDATA").unwrap_or_default() + "\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar";
    let atalhos: Vec<App> = std::fs::read_dir(pasta).into_iter().flatten().flatten().filter_map(|f| apps::do_atalho(&f.path())).collect();
    let abertos: Vec<App> = abertas().iter().map(|b| app_da_janela(HWND(b.h as _), b.pid)).collect();
    let mut v: Vec<App> = vec![];
    for (id, nome) in barra::apps_do_windows()? {
        let Some(a) = apps::por_id(&id).or_else(|| apps::por_comeco(&nome)) else { continue };
        if !v.contains(&a) && (atalhos.contains(&a) || !abertos.contains(&a)) { v.push(a) }
    }
    Ok(v)
}

// ---------- ações ----------
pub fn agir(acao: &str, id: &str, janela: i64) -> std::result::Result<(), String> {
    // Só mexe em janela que o próprio dock listou.
    let h = HWND(janela as isize as _);
    if janela != 0 && !ITENS.lock().unwrap().iter().any(|i| i.janelas.iter().any(|j| j.h == janela)) { return Err("Essa janela já fechou.".into()) }
    // O próximo a ganhar o foco é quem a pessoa escolheu, e não a janela de antes.
    vigia::adiar_foco(900);
    unsafe {
        match acao {
            "abrir" => { let _ = AllowSetForegroundWindow(ASFW_ANY); apps::abrir(id) }
            "alternar" if vigia::ultimo() == h.0 as isize && !IsIconic(h).as_bool() => { if !liquido::minimizar(h) { let _ = ShowWindowAsync(h, SW_MINIMIZE); } }
            "alternar" | "focar" => trazer_vivo(h),
            "fechar" => { let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); }
            "iniciar" => teclar(&[VK_LWIN]),
            "busca" => teclar(&[VK_LWIN, VK_S]),
            _ => return Err(format!("ação desconhecida: {acao}")),
        }
    }
    Ok(())
}
/// Da barra, ela volta escorrendo, se a pessoa quer assim.
pub unsafe fn trazer_vivo(h: HWND) { if !(IsIconic(h).as_bool() && liquido::trazer(h)) { trazer(h) } }
pub unsafe fn trazer(h: HWND) {
    if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
    if !SetForegroundWindow(h).as_bool() {
        // O Windows só deixa trocar o foco quem acabou de receber uma tecla ou clique.
        teclar(&[VIRTUAL_KEY(0xE8)]);
        let _ = SetForegroundWindow(h);
    }
}
pub fn teclar(teclas: &[VIRTUAL_KEY]) {
    let t = |k: &VIRTUAL_KEY, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: f, ..Default::default() } } };
    let v: Vec<INPUT> = teclas.iter().map(|k| t(k, KEYBD_EVENT_FLAGS(0))).chain(teclas.iter().rev().map(|k| t(k, KEYEVENTF_KEYUP))).collect();
    unsafe { SendInput(&v, size_of::<INPUT>() as i32); }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn app(id: &str) -> App { App { id: id.into(), nome: id.to_uppercase() } }
    #[test]
    fn avisa_quando_os_dois_somem_juntos() {
        let (d, c) = (AtomicBool::new(false), AtomicBool::new(false));
        let dizer = |v, vc| trocou(&d, &c, true, v, vc);
        assert_eq!([dizer(true, true), dizer(true, true), dizer(false, false), dizer(false, false), dizer(false, true), dizer(true, false)], [true, false, true, false, true, true]);
    }
    #[test]
    fn fixados_primeiro_e_janelas_no_seu_app() {
        let abertas = [Aberta { h: 7, titulo: "a".into(), app: app("solto") }, Aberta { h: 8, titulo: "b".into(), app: app("CHROME") }, Aberta { h: 9, titulo: "c".into(), app: app("chrome") }];
        let v = montar(&[app("steam"), app("chrome")], &abertas, 9);
        assert_eq!(v.iter().map(|i| (i.id.as_str(), i.fixo, i.janelas.len())).collect::<Vec<_>>(), [("steam", true, 0), ("chrome", true, 2), ("solto", false, 1)]);
        assert!(v[1].janelas[1].ativa && !v[1].janelas[0].ativa);
    }
    #[test]
    fn enfeite_nao_e_app() {
        assert!(entra(WINDOW_EX_STYLE(0), false) && entra(WS_EX_APPWINDOW, true));
        assert!(!entra(WS_EX_TOOLWINDOW, false) && !entra(WS_EX_NOACTIVATE | WS_EX_APPWINDOW, false) && !entra(WINDOW_EX_STYLE(0), true));
    }
    #[test]
    fn mouse_chama_na_beirada_e_segura_ate_o_dock() {
        let d = RECT { left: 1000, top: 1332, right: 1560, bottom: 1384 };
        let (t, p) = (RECT { left: 0, top: 0, right: 2560, bottom: 1440 }, |x, y| POINT { x, y });
        let baixo = |q, perto| chama(q, t, Beira::Baixo, [Some(d), None], perto);
        assert!(baixo(p(1280, 1439), false) && baixo(p(5, 1439), false) && !baixo(p(1280, 1420), false), "a beirada inteira chama");
        assert!(baixo(p(1280, 1410), true) && baixo(p(1280, 1320), true) && !baixo(p(1280, 1200), true) && !baixo(p(300, 1410), true));
        assert!(!baixo(p(1280, 1440), false) && !baixo(p(2560, 1439), false), "outro monitor");
        let e = RECT { left: 8, top: 400, right: 60, bottom: 1000 };
        let lado = |q, perto| chama(q, t, Beira::Esquerda, [None, Some(e)], perto);
        assert!(lado(p(0, 20), false) && !lado(p(3, 600), false) && lado(p(3, 600), true) && lado(p(70, 600), true) && !lado(p(120, 600), true));
        assert!(cruzam(RECT { left: 0, top: 0, right: 2560, bottom: 1392 }, d) && !cruzam(RECT { left: 0, top: 0, right: 900, bottom: 1392 }, d));
    }
}
