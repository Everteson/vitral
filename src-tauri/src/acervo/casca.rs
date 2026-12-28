//! O que pedimos à casca do Windows: a Lixeira, o menu do botão direito, fixar no acesso rápido, formatar e ejetar.
use std::{cell::RefCell, collections::HashSet, path::{Path, PathBuf}, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, LibraryLoader::GetModuleHandleW, Ole::{OleInitialize, OleUninitialize}, SystemServices::SFGAO_FILESYSTEM}, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}}};
use super::obra::{self, Falha};
use crate::{vigia, Resposta};

/// Roda numa thread só dela, do jeito que a casca exige, e espera. Programa que se pendura no Windows pode demorar, e a tela não pode esperar junto.
pub fn numa_sta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Resposta<T> {
    thread::spawn(move || unsafe { let ok = OleInitialize(None).is_ok(); let r = f(); if ok { OleUninitialize() } r }).join().map_err(|_| "O Windows não respondeu.".to_string())
}
pub fn item(p: &Path) -> Result<IShellItem> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None) } }
/// Vários de uma vez, mesmo de pastas diferentes.
pub fn itens(v: &[String]) -> Result<IShellItemArray> {
    unsafe {
        let mut ids: Vec<*const ITEMIDLIST> = vec![];
        let mut erro = None;
        for c in v { let mut id = std::ptr::null_mut(); match SHParseDisplayName(&HSTRING::from(c.as_str()), None, &mut id, 0, None) { Ok(()) => ids.push(id), Err(e) => { erro = Some(e); break } } }
        let r = match erro { Some(e) => Err(e), None => SHCreateShellItemArrayFromIDLists(&ids) };
        for id in ids { CoTaskMemFree(Some(id as _)) }
        r
    }
}
pub fn texto(p: Result<PWSTR>) -> Option<String> { let p = p.ok()?; unsafe { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.filter(|s| !s.is_empty()) } }
pub fn caminho(i: &IShellItem) -> Option<String> { unsafe { let a = i.GetAttributes(SFGAO_FILESYSTEM).ok()?; if a.0 & SFGAO_FILESYSTEM.0 == 0 { return None } texto(i.GetDisplayName(SIGDN_FILESYSPATH)) } }

// ---------- Lixeira ----------
type Pares = Vec<(PathBuf, PathBuf)>;
#[derive(Default)]
struct Notas { foram: Pares, falhas: Vec<Falha>, recusados: HashSet<String> }
/// Acompanha cada item. O que não cabe na Lixeira o Windows apagaria de vez, sem avisar: aqui ele é recusado.
#[implement(IFileOperationProgressSink)]
struct Olheiro(Arc<Mutex<Notas>>);
impl IFileOperationProgressSink_Impl for Olheiro_Impl {
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreDeleteItem(&self, sinais: u32, i: Ref<IShellItem>) -> Result<()> {
        if sinais & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 { return Ok(()) }
        if let Some(c) = i.as_ref().and_then(caminho) { self.0.lock().unwrap().recusados.insert(c.to_lowercase()); }
        Err(E_ABORT.into())
    }
    fn PostDeleteItem(&self, _: u32, i: Ref<IShellItem>, r: HRESULT, la: Ref<IShellItem>) -> Result<()> {
        let Some(de) = i.as_ref().and_then(|i| unsafe { texto(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) }) else { return Ok(()) };
        let la = la.as_ref().and_then(|i| unsafe { texto(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) });
        let mut n = self.0.lock().unwrap();
        match (r.is_ok(), la) { (true, Some(la)) => n.foram.push((de.into(), la.into())), (true, None) => {} (false, _) => { let e = Falha::do_windows(Path::new(&de), &r.into()); n.falhas.push(e) } }
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}
pub const SEM_LIXEIRA: &str = "Não cabe na Lixeira ou o disco não tem uma.";
/// Manda para a Lixeira. Devolve de onde saiu e onde ficou lá dentro, para poder voltar.
pub fn lixeira(v: Vec<PathBuf>) -> (Pares, Vec<Falha>) {
    let (mut fica, mut faltam): (Vec<PathBuf>, Vec<PathBuf>) = (vec![], vec![]);
    // Pendrive e rede não têm Lixeira.
    for p in v { let fixo = p.to_str().filter(|s| s.as_bytes().get(1) == Some(&b':')).is_some_and(|s| unsafe { GetDriveTypeW(&HSTRING::from(format!("{}\\", &s[..2]))) } == 3); if fixo { faltam.push(p) } else { fica.push(p) } }
    let (mut foram, mut falhas): (Pares, Vec<Falha>) = (vec![], fica.iter().map(|p| Falha::nova(p, SEM_LIXEIRA)).collect());
    // Um recusado interrompe todos; os outros vão na volta seguinte, sem ele.
    while !faltam.is_empty() {
        let (lista, notas) = (faltam.clone(), Arc::new(Mutex::new(Notas::default())));
        let n = notas.clone();
        let r = numa_sta(move || unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FILEOPERATION_FLAGS(FOFX_RECYCLEONDELETE.0))?;
            let olheiro: IFileOperationProgressSink = Olheiro(n.clone()).into();
            for p in &lista { match item(p) { Ok(i) => op.DeleteItem(&i, &olheiro)?, Err(e) => n.lock().unwrap().falhas.push(Falha::do_windows(p, &e)) } }
            op.PerformOperations()
        });
        let n = std::mem::take(&mut *notas.lock().unwrap());
        let antes = faltam.len();
        let sumiu: HashSet<String> = n.foram.iter().map(|(d, _)| d.to_string_lossy().to_lowercase()).chain(n.falhas.iter().map(|f| f.caminho.to_lowercase())).collect();
        falhas.extend(faltam.iter().filter(|p| n.recusados.contains(&p.to_string_lossy().to_lowercase())).map(|p| Falha::nova(p, SEM_LIXEIRA)));
        faltam.retain(|p| { let c = p.to_string_lossy().to_lowercase(); !sumiu.contains(&c) && !n.recusados.contains(&c) });
        foram.extend(n.foram); falhas.extend(n.falhas);
        if n.recusados.is_empty() || faltam.len() == antes {
            let motivo = match r { Ok(Err(e)) => e.message(), Err(e) => e, _ => "O Windows não disse o motivo.".into() };
            falhas.extend(faltam.iter().filter(|p| obra::atributos(p).is_some()).map(|p| Falha::nova(p, &motivo)));
            break;
        }
    }
    (foram, falhas)
}
/// Volta da Lixeira. Quem ocupou o lugar nesse meio tempo não é trocado.
pub fn restaurar(v: &Pares) -> (Vec<PathBuf>, Vec<Falha>) {
    let (mut voltaram, mut falhas) = (vec![], vec![]);
    for (de, la) in v {
        if let Some(p) = de.parent() { let _ = std::fs::create_dir_all(p); }
        match unsafe { MoveFileExW(&obra::l(la), &obra::l(de), MOVE_FILE_FLAGS(0)) } {
            Ok(()) => {
                // A ficha dele na Lixeira, que diz de onde veio.
                if let Some(r) = la.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R")) { let _ = unsafe { DeleteFileW(&obra::l(&la.with_file_name(format!("$I{r}")))) }; }
                voltaram.push(de.clone());
            }
            Err(e) => falhas.push(Falha::do_windows(de, &e)),
        }
    }
    unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_FLUSHNOWAIT, None, None) }
    (voltaram, falhas)
}

// ---------- com permissão de administrador ----------
/// O próprio Windows faz, com as janelas dele: é ele quem sabe pedir a senha de administrador.
pub enum Pedido { Copiar(Vec<String>, String), Mover(Vec<String>, String), Lixeira(Vec<String>), Apagar(Vec<String>), Renomear(String, String), Pasta(String, String) }
pub fn pelo_windows(dona: isize, p: Pedido) -> Resposta<()> {
    vigia::adiar_foco(1500);
    numa_sta(move || unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        let base = FOF_ALLOWUNDO | FILEOPERATION_FLAGS(FOFX_SHOWELEVATIONPROMPT.0);
        op.SetOperationFlags(match p { Pedido::Lixeira(_) => base | FOF_WANTNUKEWARNING | FILEOPERATION_FLAGS(FOFX_RECYCLEONDELETE.0), Pedido::Apagar(_) => FILEOPERATION_FLAGS(FOFX_SHOWELEVATIONPROMPT.0), _ => base })?;
        let _ = op.SetOwnerWindow(HWND(dona as _));
        match &p {
            Pedido::Copiar(v, d) => op.CopyItems(&itens(v)?, &item(Path::new(d))?)?, Pedido::Mover(v, d) => op.MoveItems(&itens(v)?, &item(Path::new(d))?)?,
            Pedido::Lixeira(v) | Pedido::Apagar(v) => op.DeleteItems(&itens(v)?)?,
            Pedido::Renomear(c, n) => op.RenameItem(&item(Path::new(c))?, &HSTRING::from(n), None)?, Pedido::Pasta(d, n) => op.NewItem(&item(Path::new(d))?, FILE_ATTRIBUTE_DIRECTORY.0, &HSTRING::from(n), None, None)?,
        }
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() { return Err(ERROR_CANCELLED.to_hresult().into()) }
        Ok(())
    })?.map_err(|e: Error| if WIN32_ERROR::from_error(&e) == Some(ERROR_CANCELLED) { "Cancelado.".into() } else { e.message() })
}

// ---------- menu do botão direito do Windows ----------
const UNICODE: u32 = 0x4000;
const SEM_JANELA: u32 = 0x400;
thread_local! { static MENU: RefCell<Option<IContextMenu>> = const { RefCell::new(None) }; }
/// Os submenus com desenho próprio, como o do 7-Zip, precisam destes avisos.
unsafe extern "system" fn trata(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
        if let Some(c) = MENU.with_borrow(|c| c.clone()) {
            if let Ok(c) = c.cast::<IContextMenu3>() { let mut r = LRESULT(0); if c.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() { return if m == WM_MENUCHAR { r } else { LRESULT((m != WM_INITMENUPOPUP) as isize) } } }
            else if let Ok(c) = c.cast::<IContextMenu2>() { if c.HandleMenuMsg(m, w, l).is_ok() { return LRESULT((m != WM_INITMENUPOPUP) as isize) } }
        }
    }
    DefWindowProcW(h, m, w, l)
}
/// Mostra o menu e faz o que a pessoa escolher. O que nós fazemos melhor (copiar, apagar, renomear) volta pelo nome, para passar pelo nosso desfazer.
pub fn menu(alvos: Vec<String>, fundo: bool, x: i32, y: i32, mais: bool, avisar: impl FnOnce(String) + Send + 'static) {
    vigia::adiar_foco(1500);
    thread::spawn(move || unsafe {
        let _ = OleInitialize(None);
        let r = (|| -> Result<Option<String>> {
            let m: IContextMenu = if fundo { item(Path::new(&alvos[0]))?.BindToHandler(None, &BHID_SFViewObject)? } else { itens(&alvos)?.BindToHandler(None, &BHID_SFUIObject)? };
            let inst = GetModuleHandleW(None)?;
            let classe = w!("VitralMenuDoWindows");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(trata), hInstance: inst.into(), lpszClassName: classe, ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, classe, None, WS_POPUP, x, y, 0, 0, None, None, Some(inst.into()), None)?;
            let menu = CreatePopupMenu()?;
            m.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL | if fundo { 0 } else { CMF_CANRENAME } | if mais { CMF_EXTENDEDVERBS } else { 0 }).ok()?;
            MENU.set(Some(m.clone()));
            let _ = SetForegroundWindow(h);
            let n = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, h, None).0;
            let mut volta = None;
            if n > 0 {
                let mut v = [0u16; 128];
                let verbo = m.GetCommandString((n - 1) as usize, GCS_VERBW, None, PSTR(v.as_mut_ptr() as _), 128).ok().map(|_| String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase()).unwrap_or_default();
                if matches!(verbo.as_str(), "rename" | "delete" | "cut" | "copy" | "paste") { volta = Some(verbo) } else {
                    let pasta = HSTRING::from(if fundo { alvos[0].clone() } else { Path::new(&alvos[0]).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() });
                    let i = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: UNICODE | CMIC_MASK_PTINVOKE, hwnd: h, lpVerb: PCSTR((n - 1) as usize as _), lpVerbW: PCWSTR((n - 1) as usize as _), lpDirectoryW: PCWSTR(pasta.as_ptr()), nShow: SW_SHOWNORMAL.0, ptInvoke: POINT { x, y }, ..Default::default() };
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    if let Err(e) = m.InvokeCommand(&i as *const _ as _) { if WIN32_ERROR::from_error(&e) != Some(ERROR_CANCELLED) { eprintln!("menu: {e}") } }
                }
            }
            MENU.set(None);
            let _ = DestroyMenu(menu);
            // Há quem abra janela própria nesta thread: ela ainda vive um pouco.
            if n > 0 && volta.is_none() { bombear(Duration::from_secs(60)) }
            let _ = DestroyWindow(h);
            Ok(volta)
        })();
        match r { Ok(Some(v)) => avisar(v), Ok(None) => {} Err(e) => avisar(format!("erro:{}", e.message())) }
        OleUninitialize();
    });
}
unsafe fn bombear(quanto: Duration) {
    let ate = Instant::now() + quanto;
    let mut m = MSG::default();
    while Instant::now() < ate { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT); }
}
/// Uma ação do menu pelo nome dela, sem mostrar nada.
pub fn verbo(i: &IShellItem, nome: &str) -> Result<()> {
    unsafe {
        let m: IContextMenu = i.BindToHandler(None, &BHID_SFUIObject)?;
        let menu = CreatePopupMenu()?;
        m.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL).ok()?;
        let (a, w) = (std::ffi::CString::new(nome).unwrap(), HSTRING::from(nome));
        let c = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: UNICODE | SEM_JANELA, lpVerb: PCSTR(a.as_ptr() as _), lpVerbW: PCWSTR(w.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        let r = m.InvokeCommand(&c as *const _ as _);
        let _ = DestroyMenu(menu);
        r
    }
}

// ---------- discos ----------
fn letra(c: &str) -> Resposta<u8> { match c.as_bytes() { [l, b':', ..] if l.is_ascii_alphabetic() && c.len() <= 3 => Ok(l.to_ascii_uppercase()), _ => Err("Isso não é um disco.".into()) } }
/// Abre a janela de formatar do Windows, que mostra as opções e pede confirmação. Aqui nada é formatado direto.
pub fn formatar(dona: isize, disco: &str) -> Resposta<()> {
    let l = letra(disco)?;
    if std::env::var("SystemDrive").is_ok_and(|s| s.as_bytes().first().map(u8::to_ascii_uppercase) == Some(l)) { return Err("Esse é o disco do Windows. Ele não pode ser formatado daqui.".into()) }
    vigia::adiar_foco(1500);
    thread::spawn(move || unsafe { let _ = OleInitialize(None); SHFormatDrive(HWND(dona as _), (l - b'A') as u32, SHFMT_ID_DEFAULT, SHFMT_OPT_FULL); OleUninitialize(); });
    Ok(())
}
pub fn ejetar(disco: &str) -> Resposta<()> {
    let l = letra(disco)?;
    let raiz = format!("{}:\\", l as char);
    numa_sta(move || {
        verbo(&item(Path::new(&raiz)).map_err(|e| e.message())?, "eject").map_err(|e| e.message())?;
        // Ele responde na hora e solta o disco depois.
        for _ in 0..40 { thread::sleep(Duration::from_millis(150)); if unsafe { GetDriveTypeW(&HSTRING::from(&raiz)) } == 1 || obra::atributos(Path::new(&raiz)).is_none() { return Ok(()) } }
        Err("O disco continua em uso. Feche o que estiver aberto nele e tente de novo.".to_string())
    })?
}
