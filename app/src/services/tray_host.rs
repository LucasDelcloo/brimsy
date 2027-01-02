//! Los iconos de los programas de fondo, sin nadie más que los cuente.
//!
//! Windows no tiene una lista que se pueda pedir. Cada programa le manda el suyo
//! a la primera ventana de clase `Shell_TrayWnd` que encuentra: la de la barra de
//! tareas. Aquí se pone otra delante, escondida, que pasa cada mensaje tal cual a
//! la de Explorer, contesta lo que él conteste y se queda con lo que oyó. La barra
//! de Windows sigue igual, y al quitarla no falta nada en ella.
//!
//! Si delante hay ya la de otro programa (el dock de Rusty Files hace lo mismo),
//! esta se quita: dos turnándose el sitio no dejarían oír a ninguna.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use notchi_core::taskbar_row::TrayIcon;
use notchi_core::tray_icons::{self, Answer, Click, Icons, Picture, Seen, Verb};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Imaging::{IWICBitmapSource, IWICImagingFactory};
use windows::Win32::System::Com::COINIT_MULTITHREADED;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumPropsExW, EnumWindows, FindWindowExW,
    GetClassNameW, GetCursorPos, GetMessageW, GetPropW, GetWindowRect, GetWindowThreadProcessId, IsWindow, KillTimer, PeekMessageW,
    PostMessageW, PostThreadMessageW, RegisterClassExW, RegisterWindowMessageW, RemovePropW, SendMessageTimeoutW, SendNotifyMessageW,
    SetCoalescableTimer, SetPropW, SetWindowPos, HICON, HWND_MESSAGE, HWND_TOPMOST, MSG, PM_NOREMOVE, SMTO_ABORTIFHUNG, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WINDOW_EX_STYLE, WM_ACTIVATEAPP, WM_COMMAND, WM_COPYDATA, WM_DISPLAYCHANGE, WM_QUIT, WM_TIMER,
    WM_USER, WNDCLASSEXW, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::services::imaging::{fit_within, source_size, to_pbgra, wic_factory, ComInit};

const CLASS: PCWSTR = w!("Shell_TrayWnd");
const AREA: PCWSTR = w!("TrayNotifyWnd");
const TASKBAND: PCWSTR = w!("TaskbandHWND");
/// Lo mismo que espera Windows a su barra: con menos fallarían llamadas que
/// habrían ido bien.
const WAIT_MS: u32 = 4000;
/// Cada cuánto se mira si sigue delante. Lo que pasa justo tras un mensaje no lo
/// espera: se mira ahí mismo.
const LOOK_MS: u32 = 1000;
/// Lo que se copia de la barra de Explorer, cada tantas miradas.
const COPY_EVERY: u32 = 5;
const ICON_PX: u32 = 64;

/// Los iconos oídos, y por qué ventana; `None` mientras no hay ninguna puesta.
/// Una que se quita tarde no se lleva los de la siguiente.
struct Heard {
    by: isize,
    icons: Icons,
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);

fn heard() -> MutexGuard<'static, Option<Heard>> {
    HEARD.lock().unwrap_or_else(|p| p.into_inner())
}

/// Los que hay ahora, o `None` si aquí no se escucha.
pub fn list() -> Option<Vec<TrayIcon>> {
    heard().as_mut().map(|h| h.icons.list(lives))
}

pub fn listening() -> bool {
    heard().is_some()
}

/// Si esa ventana sigue siendo de ese programa: Windows reaprovecha los números.
fn lives(window: u32, pid: u32) -> bool {
    pid != 0 && owner(hwnd(window)) == Some(pid)
}

/// Dos clics seguidos en el mismo icono son un doble clic.
pub fn kind(key: u64, right: bool) -> Click {
    static LAST: Mutex<Option<(u64, Instant)>> = Mutex::new(None);
    if right {
        Click::Right
    } else {
        let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
        let soon = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let twice = last.take().is_some_and(|(k, at)| k == key && at.elapsed() <= soon);
        if !twice {
            *last = Some((key, Instant::now()));
        }
        if twice {
            Click::Double
        } else {
            Click::Left
        }
    }
}

/// Le dice a su programa que se pulsó su icono.
pub fn click(key: u64, click: Click) -> Result<(), String> {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    let press = heard().as_ref().and_then(|h| h.icons.press(key, click, (at.x, at.y)));
    let p = press.ok_or("that icon is gone")?;
    if !lives(p.window, p.pid) {
        return Err("its program is gone".into());
    }
    unsafe {
        // Su menú o su ventana salen delante solo si se le deja.
        let _ = AllowSetForegroundWindow(p.pid);
        for (wp, lp) in p.words {
            // Sin esperarlo: un programa atascado no atasca esto.
            SendNotifyMessageW(hwnd(p.window), p.message, WPARAM(wp), LPARAM(lp)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Mientras vive, escucha. Al soltarlo quita la ventana.
pub struct TrayHost {
    thread: u32,
    over: mpsc::Receiver<()>,
}

impl TrayHost {
    pub fn start() -> Result<Self, String> {
        Self::on(is_explorer, || {})
    }

    /// `real` dice qué proceso es el de la barra de verdad y `first` prepara el
    /// hilo: las pruebas ponen la suya en otro escritorio.
    fn on(real: fn(u32) -> bool, first: impl FnOnce() + Send + 'static) -> Result<Self, String> {
        let (ready, started) = mpsc::channel();
        let (done, over) = mpsc::channel();
        let run = move || {
            first();
            let mut m = MSG::default();
            // Crea la cola antes de que alguien le escriba.
            let _ = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE) };
            let _ = ready.send(unsafe { windows::Win32::System::Threading::GetCurrentThreadId() });
            listen(real);
            let _ = done.send(());
        };
        std::thread::Builder::new()
            .name("tray-host".into())
            .spawn(run)
            .map_err(|e| e.to_string())?;
        let thread = started.recv().map_err(|e| e.to_string())?;
        Ok(Self { thread, over })
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let _ = self.over.recv_timeout(Duration::from_secs(1));
    }
}

/// Lo que sabe el hilo de la ventana. Los mensajes pueden llegar mientras se
/// espera a Explorer, unos dentro de otros: nada queda prestado mientras tanto.
struct Host {
    real: fn(u32) -> bool,
    created: u32,
    wic: Option<IWICImagingFactory>,
    me: Cell<HWND>,
    explorer: Cell<HWND>,
    /// Si lo que mandan los programas no llegaría aquí, cuando ya se sabe.
    deaf: Cell<Option<bool>>,
    looks: Cell<u32>,
    props: RefCell<Vec<Vec<u16>>>,
}

thread_local! {
    static HOST: RefCell<Option<Arc<Host>>> = const { RefCell::new(None) };
}

fn host() -> Option<Arc<Host>> {
    HOST.with_borrow(Clone::clone)
}

#[allow(clippy::arc_with_non_send_sync)]
fn listen(real: fn(u32) -> bool) {
    let _com = ComInit::new(COINIT_MULTITHREADED);
    let host = Arc::new(Host {
        real,
        created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        wic: wic_factory().ok(),
        me: Cell::default(),
        explorer: Cell::default(),
        deaf: Cell::new(None),
        looks: Cell::new(0),
        props: RefCell::default(),
    });
    HOST.set(Some(host.clone()));
    host.look();
    let timer = unsafe { SetCoalescableTimer(None, 0, LOOK_MS, None, LOOK_MS / 2) };
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        if m.message == WM_TIMER && m.hwnd.is_invalid() {
            host.look();
        } else {
            unsafe { DispatchMessageW(&m) };
        }
    }
    let _ = unsafe { KillTimer(None, timer) };
    host.step_back();
    HOST.set(None);
}

impl Host {
    /// Pone la ventana cuando la primera es la de Explorer, la mantiene delante
    /// y la quita si aparece la de otro.
    fn look(&self) {
        let me = self.me.get();
        let first = next_tray(None);
        let theirs = first.filter(|h| *h != me);
        match (me.is_invalid(), theirs) {
            // Al entrar en Windows, Explorer aún puede estar montando la suya.
            (true, Some(h)) if self.is_real(h) && !unsafe { GetPropW(h, TASKBAND) }.is_invalid() && !self.is_deaf(h) => self.step_in(),
            (true, _) => {}
            (false, Some(h)) if !self.is_real(h) => {
                crate::pinfo!("tray icons: another program listens to them; not listening here");
                self.step_back();
            }
            (false, _) => {
                self.keep_first();
                self.looks.set(self.looks.get().wrapping_add(1));
                if self.looks.get().is_multiple_of(COPY_EVERY) {
                    self.copy();
                }
            }
        }
    }

    fn is_real(&self, h: HWND) -> bool {
        owner(h).is_some_and(self.real)
    }

    /// Abierto como administrador y Explorer no: Windows no deja pasar aquí los
    /// mensajes de los demás programas, y delante de Explorer los perdería él.
    fn is_deaf(&self, explorer: HWND) -> bool {
        if let Some(known) = self.deaf.get() {
            return known;
        }
        let Some(theirs) = owner(explorer).and_then(elevated) else {
            return false;
        };
        let deaf = !theirs && elevated(std::process::id()) == Some(true);
        if deaf {
            crate::pinfo!("tray icons: running as administrator; not listening here");
        }
        self.deaf.set(Some(deaf));
        deaf
    }

    fn step_in(&self) {
        let made = unsafe {
            let module = GetModuleHandleW(None).unwrap_or_default();
            for (class, proc) in [(CLASS, on_message as Proc), (AREA, on_nothing as Proc)] {
                // Ya registrada de otra vez: vale igual.
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(proc),
                    hInstance: module.into(),
                    lpszClassName: class,
                    ..Default::default()
                });
            }
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            CreateWindowExW(style, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, module, None).inspect(|me| {
                let _ = CreateWindowExW(WINDOW_EX_STYLE(0), AREA, w!(""), WS_CHILD, 0, 0, 1, 1, *me, None, module, None);
            })
        };
        match made {
            Ok(me) => {
                self.me.set(me);
                *heard() = Some(Heard {
                    by: me.0 as isize,
                    icons: Icons::default(),
                });
                self.copy();
                self.keep_first();
                // Los que ya estaban no lo repiten si no se les pide.
                self.ask_everyone();
                crate::pinfo!("tray icons: listening");
            }
            Err(e) => crate::pwarn!("tray icons: no window ({e})"),
        }
    }

    fn step_back(&self) {
        let me = self.me.take();
        if me.is_invalid() {
            return;
        }
        heard().take_if(|h| h.by == me.0 as isize);
        for name in self.props.take() {
            let _ = unsafe { RemovePropW(me, PCWSTR(name.as_ptr())) };
        }
        let _ = unsafe { DestroyWindow(me) };
    }

    /// Explorer sube la suya al atender un mensaje, y el siguiente ya no pasaría
    /// por aquí.
    fn keep_first(&self) {
        let me = self.me.get();
        let first = next_tray(None);
        if first.is_some_and(|h| h != me && self.is_real(h)) {
            let _ = unsafe { SetWindowPos(me, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }

    /// La barra de Explorer. Se guarda: solo se busca si ya no está.
    fn explorer(&self) -> Option<HWND> {
        let known = self.explorer.get();
        if !known.is_invalid() && is_tray(known) && self.is_real(known) {
            return Some(known);
        }
        let mut after = None;
        // Con un tope: la lista puede cambiar mientras se recorre.
        for _ in 0..32 {
            let h = next_tray(after)?;
            if h != self.me.get() && self.is_real(h) {
                self.explorer.set(h);
                return Some(h);
            }
            after = Some(h);
        }
        None
    }

    /// Lo que otros programas leen de la barra de tareas: dónde está y qué
    /// ventana lleva sus botones (sus avisos y su progreso van a ella).
    fn copy(&self) {
        let (me, Some(theirs)) = (self.me.get(), self.explorer()) else {
            return;
        };
        let place = |from: HWND, to: HWND, origin: (i32, i32)| unsafe {
            let mut r = RECT::default();
            if GetWindowRect(from, &mut r).is_ok() {
                let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
                let _ = SetWindowPos(to, None, r.left - origin.0, r.top - origin.1, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            (r.left, r.top)
        };
        let origin = place(theirs, me, (0, 0));
        let area = |of: HWND| unsafe { FindWindowExW(of, None, AREA, PCWSTR::null()) };
        if let (Ok(from), Ok(to)) = (area(theirs), area(me)) {
            place(from, to, origin);
        }
        let now = props(theirs);
        let mut mine = self.props.borrow_mut();
        // Ninguna no es que las quitara todas: es que no se pudieron leer.
        if !now.is_empty() {
            mine.retain(|name| {
                let stays = now.iter().any(|(n, _)| n == name);
                if !stays {
                    let _ = unsafe { RemovePropW(me, PCWSTR(name.as_ptr())) };
                }
                stays
            });
        }
        for (name, value) in now {
            let key = PCWSTR(name.as_ptr());
            if unsafe { GetPropW(me, key) } != value && unsafe { SetPropW(me, key, value) }.is_ok() && !mine.contains(&name) {
                mine.push(name);
            }
        }
    }

    /// Lo mismo que dice Explorer al arrancar: cada programa vuelve a mandar su
    /// icono. Menos a las ventanas de aquí: Explorer no se ha reiniciado.
    fn ask_everyone(&self) {
        unsafe extern "system" fn each(h: HWND, all: LPARAM) -> BOOL {
            (*(all.0 as *mut Vec<HWND>)).push(h);
            true.into()
        }
        let own = std::process::id();
        unsafe {
            let mut all: Vec<HWND> = Vec::new();
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
            for h in all.into_iter().filter(|h| owner(*h).is_some_and(|pid| pid != own)) {
                let _ = SendNotifyMessageW(h, self.created, WPARAM(0), LPARAM(0));
            }
            // Las de solo mensajes no salen en esa lista.
            let mut after = HWND::default();
            for _ in 0..4096 {
                match FindWindowExW(HWND_MESSAGE, after, PCWSTR::null(), PCWSTR::null()) {
                    Ok(h) if !h.is_invalid() => after = h,
                    _ => break,
                }
                if owner(after).is_some_and(|pid| pid != own) {
                    let _ = SendNotifyMessageW(after, self.created, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    /// Lo pasa a Explorer, sin tocarlo, y espera lo que conteste. También uno que
    /// llega mientras se espera por otro: Explorer atiende los mensajes aunque él
    /// mismo esté esperando a alguien.
    fn pass_on(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Passed {
        // Si se reinició, la que se conocía ya no está: se busca otra vez.
        for _ in 0..2 {
            let Some(to) = self.explorer() else { break };
            let mut said = 0usize;
            let r = unsafe { SendMessageTimeoutW(to, msg, wp, lp, SMTO_ABORTIFHUNG, WAIT_MS, Some(&mut said)) };
            if r.0 != 0 {
                return Passed::Said(said as isize);
            }
            if is_tray(to) {
                return Passed::Silent;
            }
        }
        Passed::Nobody
    }

    fn on_copydata(&self, wp: WPARAM, lp: LPARAM) -> isize {
        // Primero Explorer: nada de lo de aquí puede hacerle perder un mensaje.
        let passed = self.pass_on(WM_COPYDATA, wp, lp);
        // SAFETY: Windows copia los datos a este proceso y valen hasta que se
        // devuelve la respuesta.
        let bytes = unsafe {
            let data = lp.0 as *const COPYDATASTRUCT;
            match data.as_ref() {
                Some(d) if d.dwData == tray_icons::ABOUT_ICONS && !d.lpData.is_null() => {
                    std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize)
                }
                _ => &[],
            }
        };
        let said = match passed {
            Passed::Said(v) => Some(v != 0),
            _ => None,
        };
        let own = tray_icons::parse(bytes).map_or(Answer::default(), |r| self.take(r, said));
        self.keep_first();
        match passed {
            // Explorer dice que no a uno que ya tenía. Para su programa esta barra
            // es nueva y el icono entró; con un no, muchos no llegan a decir cómo
            // quieren oír los clics.
            Passed::Said(0) if own.fresh => 1,
            Passed::Said(v) => v,
            Passed::Silent => 0,
            Passed::Nobody => own.yes.into(),
        }
    }

    fn take(&self, r: tray_icons::Request, said: Option<bool>) -> Answer {
        let changes = matches!(r.verb, Verb::Add | Verb::Modify);
        let whose = owner(hwnd(r.window)).filter(|_| changes);
        // El propio ya está en el notch.
        if whose == Some(std::process::id()) {
            return Answer { yes: true, fresh: false };
        }
        // Su programa sigue esperando: el dibujo aún vale. Si no se puede leer,
        // se queda el que había.
        let picture = match r.icon.filter(|_| changes) {
            None => None,
            Some(0) => Some(None),
            Some(h) => self.read(HICON(handle(h))).map(Some),
        };
        let seen = Seen {
            picture,
            pid: whose,
            windows_said: said,
        };
        let mut all = heard();
        let own = all.as_mut().filter(|h| h.by == self.me.get().0 as isize);
        own.map_or(Answer::default(), |h| h.icons.apply(r, seen))
    }

    fn read(&self, icon: HICON) -> Option<Picture> {
        let wic = self.wic.as_ref()?;
        unsafe {
            let source: IWICBitmapSource = wic.CreateBitmapFromHICON(icon).ok()?.cast().ok()?;
            let size = source_size(&source).ok()?;
            let to = fit_within(size.0, size.1, ICON_PX);
            Some((to.0, to.1, to_pbgra(wic, &source, size, to).ok()?))
        }
    }
}

/// Qué fue de un mensaje pasado a Explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passed {
    Said(isize),
    /// No contestó a tiempo.
    Silent,
    /// No hay barra de Explorer.
    Nobody,
}

/// Si un mensaje que no trata de iconos es para la barra de Windows. Los que se
/// registran por nombre van a todas las ventanas: Explorer ya los recibe.
fn is_for_explorer(msg: u32) -> bool {
    matches!(msg, WM_COMMAND | WM_ACTIVATEAPP) || (WM_USER..0xC000).contains(&msg)
}

/// Este no lo espera nadie: se deja en su cola.
const LEFT_ALONE: u32 = WM_USER + 372;

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

unsafe extern "system" fn on_nothing(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(h, msg, wp, lp)
}

unsafe extern "system" fn on_message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Los de crearla y quitarla llegan cuando aún no es, o ya no es, la puesta.
    let Some(host) = host().filter(|host| host.me.get() == h) else {
        return DefWindowProcW(h, msg, wp, lp);
    };
    match msg {
        WM_COPYDATA => LRESULT(host.on_copydata(wp, lp)),
        LEFT_ALONE => {
            if let Some(to) = host.explorer() {
                let _ = PostMessageW(to, msg, wp, lp);
            }
            LRESULT(0)
        }
        m if is_for_explorer(m) => match host.pass_on(m, wp, lp) {
            Passed::Said(v) => LRESULT(v),
            _ => LRESULT(0),
        },
        // Cerrarla no es cosa de otros.
        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE => LRESULT(0),
        m if m == host.created || m == WM_DISPLAYCHANGE => {
            host.keep_first();
            host.copy();
            DefWindowProcW(h, msg, wp, lp)
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

fn handle(short: u32) -> *mut c_void {
    // Entre procesos van en 32 bits, con signo.
    short as i32 as isize as *mut c_void
}

fn hwnd(short: u32) -> HWND {
    HWND(handle(short))
}

fn owner(h: HWND) -> Option<u32> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// Si ese programa se abrió como administrador; `None` si no se puede saber.
fn elevated(pid: u32) -> Option<bool> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened.ok()?;
        let (mut said, mut len) = (TOKEN_ELEVATION::default(), 0);
        let size = size_of::<TOKEN_ELEVATION>() as u32;
        let read = GetTokenInformation(token, TokenElevation, Some(&mut said as *mut _ as *mut c_void), size, &mut len);
        let _ = CloseHandle(token);
        read.ok().map(|()| said.TokenIsElevated != 0)
    }
}

/// La primera ventana de barra de tareas (o la siguiente a `after`): la misma
/// que encuentra un programa.
fn next_tray(after: Option<HWND>) -> Option<HWND> {
    let h = unsafe { FindWindowExW(None, after.unwrap_or_default(), CLASS, PCWSTR::null()) };
    h.ok().filter(|h| !h.is_invalid())
}

fn is_tray(h: HWND) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    unsafe { IsWindow(h) }.as_bool() && name[..n] == *unsafe { CLASS.as_wide() }
}

fn is_explorer(pid: u32) -> bool {
    crate::services::panels::program_path(pid).is_some_and(|p| {
        let root = std::env::var("SystemRoot").unwrap_or_default();
        p.eq_ignore_ascii_case(&format!(r"{root}\explorer.exe"))
    })
}

/// Las que cuentan algo de la barra; las demás son cosas internas de Explorer.
fn tells_of_the_taskbar(name: &str) -> bool {
    matches!(
        name,
        "TaskbandHWND" | "TaskbarMonitor" | "TaskbarVisible" | "IsAutoHideEnabled" | "LastAutoHideBarStuckMonitor"
    ) || name.starts_with("TaskbarDPI_")
}

/// Esas, con su nombre acabado en cero.
fn props(of: HWND) -> Vec<(Vec<u16>, HANDLE)> {
    unsafe extern "system" fn each(_: HWND, name: PCWSTR, value: HANDLE, all: usize) -> BOOL {
        // Las que no tienen nombre llevan un número en su lugar.
        if name.0 as usize > 0xFFFF {
            let text = name.as_wide();
            if tells_of_the_taskbar(&String::from_utf16_lossy(text)) {
                let all = &mut *(all as *mut Vec<(Vec<u16>, HANDLE)>);
                all.push((text.iter().copied().chain([0]).collect(), value));
            }
        }
        true.into()
    }
    let mut all: Vec<(Vec<u16>, HANDLE)> = Vec::new();
    unsafe { EnumPropsExW(of, Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS, HDESK};
    use windows::Win32::System::Threading::{CreateProcessW, TerminateProcess, CREATE_NO_WINDOW, PROCESS_INFORMATION, STARTUPINFOW};

    /// Si la barra de mentira pasa por la de Windows o por la de otro programa.
    static WINDOWS: AtomicBool = AtomicBool::new(true);

    fn real(pid: u32) -> bool {
        pid == std::process::id() && WINDOWS.load(Ordering::Relaxed)
    }

    /// Lo que oyó la barra de mentira, y lo que contesta.
    static TOLD: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    static HAS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

    unsafe extern "system" fn fake(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg != WM_COPYDATA {
            return DefWindowProcW(h, msg, wp, lp);
        }
        let d = &*(lp.0 as *const COPYDATASTRUCT);
        let bytes = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
        let Some(r) = tray_icons::parse(bytes) else { return LRESULT(0) };
        TOLD.lock().unwrap().push(r.verb as u32);
        let mut has = HAS.lock().unwrap();
        let at = has.iter().position(|i| *i == (r.window, r.uid));
        // Como la de verdad: no a uno que ya tiene, y se pone delante al atender.
        let yes = match r.verb {
            Verb::Add if at.is_some() => false,
            Verb::Add => {
                has.push((r.window, r.uid));
                true
            }
            Verb::Delete => at.map(|at| has.remove(at)).is_some(),
            _ => at.is_some(),
        };
        let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        LRESULT(yes.into())
    }

    fn until(what: &str, mut ok: impl FnMut() -> bool) {
        let from = Instant::now();
        while !ok() {
            assert!(from.elapsed() < Duration::from_secs(20), "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Una barra de tareas de este proceso en el escritorio `desk`; vive hasta
    /// que se suelta lo devuelto.
    fn taskbar(desk: isize, class: PCWSTR) -> (mpsc::Sender<()>, isize) {
        let class = class.0 as usize;
        let (tx, rx) = mpsc::channel::<()>();
        let (made, wait) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            SetThreadDesktop(HDESK(desk as *mut c_void)).unwrap();
            let module = GetModuleHandleW(None).unwrap();
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(
                style,
                PCWSTR(class as *const u16),
                w!(""),
                WS_POPUP,
                40,
                50,
                600,
                48,
                None,
                None,
                module,
                None,
            )
            .unwrap();
            windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                h,
                windows::Win32::UI::WindowsAndMessaging::GWLP_WNDPROC,
                fake as *const () as isize,
            );
            SetPropW(h, TASKBAND, HANDLE(0x1234 as *mut c_void)).unwrap();
            made.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while rx.try_recv() != Err(mpsc::TryRecvError::Disconnected) {
                while PeekMessageW(&mut m, None, 0, 0, windows::Win32::UI::WindowsAndMessaging::PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let _ = RemovePropW(h, TASKBAND);
            let _ = DestroyWindow(h);
        });
        (tx, wait.recv().unwrap())
    }

    /// Un programa de verdad con un icono, en ese escritorio: escribe en un
    /// archivo cada clic que recibe.
    struct Program(PROCESS_INFORMATION);
    impl Program {
        fn start(desk: &str, script: &std::path::Path, out: &std::path::Path, kind: &str) -> Self {
            let line = format!(
                "powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File \"{}\" \"{}\" {kind}",
                script.display(),
                out.display()
            );
            let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
            let mut desk: Vec<u16> = desk.encode_utf16().chain([0]).collect();
            let start = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: windows::core::PWSTR(desk.as_mut_ptr()),
                ..Default::default()
            };
            let mut p = PROCESS_INFORMATION::default();
            let text = windows::core::PWSTR(line.as_mut_ptr());
            unsafe {
                CreateProcessW(
                    PCWSTR::null(),
                    text,
                    None,
                    None,
                    false,
                    CREATE_NO_WINDOW,
                    None,
                    None,
                    &start,
                    &mut p,
                )
            }
            .unwrap();
            Self(p)
        }
    }
    impl Drop for Program {
        fn drop(&mut self) {
            let _ = unsafe { TerminateProcess(self.0.hProcess, 0) };
        }
    }

    const PROGRAM: &str = r#"
param($out, $kind)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$i = New-Object System.Windows.Forms.NotifyIcon
$i.Icon = [System.Drawing.SystemIcons]::Information
$i.Text = 'Sample sync'
$i.add_MouseClick({ param($s, $e) Add-Content $out "click $($e.Button)" })
$i.add_MouseDoubleClick({ param($s, $e) Add-Content $out "double $($e.Button)" })
if ($kind -eq 'native') { $i.ContextMenu = New-Object System.Windows.Forms.ContextMenu(,@((New-Object System.Windows.Forms.MenuItem 'Open'), (New-Object System.Windows.Forms.MenuItem 'Quit'))) }
if ($kind -eq 'own') { $i.ContextMenuStrip = New-Object System.Windows.Forms.ContextMenuStrip; [void]$i.ContextMenuStrip.Items.Add('Open'); [void]$i.ContextMenuStrip.Items.Add('Quit') }
if ($kind -eq 'flyout') {
  # Como el de Argus: una ventana con barra de titulo, aunque no se vea.
  $f = New-Object System.Windows.Forms.Form
  $f.FormBorderStyle = 'FixedToolWindow'; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.StartPosition = 'Manual'
  $i.add_MouseUp({ $p = [System.Windows.Forms.Cursor]::Position; $f.Location = New-Object System.Drawing.Point(($p.X + 95), $p.Y); $f.Show() })
}
Add-Type 'using System.Runtime.InteropServices; public static class M { [DllImport("user32.dll")] public static extern bool EndMenu(); }'
$i.Visible = $true
Add-Content $out 'ready'
$t = New-Object System.Windows.Forms.Timer
$t.Interval = 100
$t.add_Tick({ if (Test-Path "$out.end") { [void][M]::EndMenu(); if ($i.ContextMenuStrip) { $i.ContextMenuStrip.Close() }; if ($f) { $f.Hide() } }; if (Test-Path "$out.tip") { $i.Text = 'Up to date' }; if (Test-Path "$out.off") { $i.Visible = $false } })
$t.Start()
[System.Windows.Forms.Application]::Run()
"#;

    /// En un escritorio aparte, que no se ve: ni la barra de tareas ni los
    /// programas de quien lo prueba se enteran.
    #[test]
    #[ignore = "crea un escritorio y abre un programa en él; a mano"]
    fn a_real_program_is_heard_clicked_and_still_reaches_the_taskbar() {
        let name = format!("BrimsyTest{}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        const GENERIC_ALL: u32 = 0x1000_0000;
        let desk = unsafe { CreateDesktopW(PCWSTR(wide.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL, None) }.unwrap();
        let at = desk.0 as isize;
        let on_desk = move || unsafe { SetThreadDesktop(HDESK(at as *mut c_void)).unwrap() };
        on_desk();
        // La clase: la registra aquí la prueba, y a quien escucha le vale.
        unsafe {
            let module = GetModuleHandleW(None).unwrap();
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(on_message),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..Default::default()
            });
        }
        let (bar, bar_h) = taskbar(at, CLASS);
        let dir = std::env::temp_dir().join(&name);
        std::fs::create_dir_all(&dir).unwrap();
        let (script, out) = (dir.join("program.ps1"), dir.join("out.txt"));
        std::fs::write(&script, PROGRAM).unwrap();
        let said = |what: &str| std::fs::read_to_string(&out).unwrap_or_default().matches(what).count();

        // El programa llega antes que quien escucha, como casi siempre.
        let program = Program::start(&format!("winsta0\\{name}"), &script, &out, "none");
        until("its icon reached the taskbar", || HAS.lock().unwrap().len() == 1);

        let host = TrayHost::on(real, on_desk).unwrap();
        until("heard", || list().is_some_and(|l| l.len() == 1 && l[0].picture.is_some()));
        let icon = list().unwrap().remove(0);
        let (w, h, pixels) = icon.picture.clone().unwrap();
        assert_eq!(icon.tip, "Sample sync");
        assert!(w >= 16 && w == h && pixels.len() == (w * h * 4) as usize);
        assert!(
            pixels.chunks(4).any(|p| p[3] == 0) && pixels.chunks(4).any(|p| p[3] == 255),
            "con sus bordes"
        );
        assert_eq!(HAS.lock().unwrap().len(), 1, "en la barra sigue habiendo uno");

        // Delante, con lo que otros leen de la barra.
        let first = next_tray(None).unwrap();
        assert!(first.0 as isize != bar_h);
        assert_eq!(unsafe { GetPropW(first, TASKBAND) }.0 as usize, 0x1234);
        let mut r = RECT::default();
        unsafe { GetWindowRect(first, &mut r) }.unwrap();
        assert_eq!((r.left, r.top, r.right, r.bottom), (40, 50, 640, 98));

        click(icon.key, kind(icon.key, false)).unwrap();
        until("a click", || said("click Left") == 1);
        click(icon.key, kind(icon.key, false)).unwrap();
        until("a double click", || said("double Left") == 1);
        click(icon.key, kind(icon.key, true)).unwrap();
        until("a right click", || said("click Right") == 1);

        std::fs::write(dir.join("out.txt.tip"), "").unwrap();
        until("its new name", || list().unwrap()[0].tip == "Up to date");
        assert!(TOLD.lock().unwrap().contains(&(Verb::Modify as u32)), "la barra también lo oye");

        // Otro programa se pone delante: se le deja el sitio, y al irse se vuelve.
        WINDOWS.store(false, Ordering::Relaxed);
        let to_front = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe { SetWindowPos(HWND(bar_h as *mut c_void), HWND_TOPMOST, 0, 0, 0, 0, to_front) }.unwrap();
        until("stepped back", || !listening());
        std::thread::sleep(Duration::from_millis(1800));
        assert!(!listening() && next_tray(None).map(|h| h.0 as isize) == Some(bar_h));
        WINDOWS.store(true, Ordering::Relaxed);
        until("heard again", || list().is_some_and(|l| l.len() == 1));
        std::fs::write(dir.join("out.txt.off"), "").unwrap();
        until("gone from both", || {
            list().is_some_and(|l| l.is_empty()) && HAS.lock().unwrap().is_empty()
        });
        drop((host, program, bar));
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = unsafe { CloseDesktop(desk) };
    }

    /// El menú de Windows y uno que dibuja el programa, en un escritorio aparte.
    #[test]
    #[ignore = "crea un escritorio y abre dos programas en él; a mano"]
    fn the_menu_of_a_program_is_followed_until_it_closes() {
        use crate::services::tray_menu::{Now, Watch};
        for kind in ["native", "own", "flyout"] {
            let name = format!("BrimsyMenu{}{kind}", std::process::id());
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let desk = unsafe { CreateDesktopW(PCWSTR(wide.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap();
            let at = desk.0 as isize;
            let on_desk = move || unsafe { SetThreadDesktop(HDESK(at as *mut c_void)).unwrap() };
            let dir = std::env::temp_dir().join(&name);
            std::fs::create_dir_all(&dir).unwrap();
            let (script, out) = (dir.join("program.ps1"), dir.join("out.txt"));
            std::fs::write(&script, PROGRAM).unwrap();
            std::thread::scope(|s| {
                s.spawn(|| {
                    on_desk();
                    unsafe {
                        let module = GetModuleHandleW(None).unwrap();
                        RegisterClassExW(&WNDCLASSEXW {
                            cbSize: size_of::<WNDCLASSEXW>() as u32,
                            lpfnWndProc: Some(on_message),
                            hInstance: module.into(),
                            lpszClassName: CLASS,
                            ..Default::default()
                        });
                    }
                    HAS.lock().unwrap().clear();
                    let (bar, _) = taskbar(at, CLASS);
                    let host = TrayHost::on(real, on_desk).unwrap();
                    let program = Program::start(&format!("winsta0\\{name}"), &script, &out, kind);
                    until("heard", || list().is_some_and(|l| l.len() == 1));
                    let key = list().unwrap()[0].key;
                    let from = Instant::now();
                    let now = || from.elapsed().as_secs_f64();
                    let mut menu = Watch::start(now(), kind != "flyout");
                    assert_eq!(menu.look(now()), Now::Waiting, "{kind}");
                    click(key, super::kind(key, kind != "flyout")).unwrap();
                    until("its menu", || match menu.look(now()) {
                        Now::Over => panic!("{kind}: no menu"),
                        n => n == Now::Open,
                    });
                    std::thread::sleep(Duration::from_millis(1800));
                    assert_eq!(menu.look(now()), Now::Open, "{kind}: sigue abierto");
                    std::fs::write(dir.join("out.txt.end"), "").unwrap();
                    until("closed", || menu.look(now()) == Now::Over);
                    drop((host, program, bar));
                });
            });
            std::thread::sleep(Duration::from_millis(200));
            let _ = std::fs::remove_dir_all(&dir);
            let _ = unsafe { CloseDesktop(desk) };
        }
    }

    /// El de Brimsy: con un dock que lo cuente, su icono también está en la fila.
    #[test]
    #[ignore = "crea un escritorio y abre un menú en él; a mano"]
    fn the_menu_of_brimsy_is_followed_too() {
        use crate::services::tray_menu::{Now, Watch};
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{WINDOW_EX_STYLE, WM_CANCELMODE, WS_POPUP};
        let name: Vec<u16> = format!("BrimsyOwn{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desk = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None) }.unwrap();
        let at = desk.0 as isize;
        let on_desk = move || unsafe { SetThreadDesktop(HDESK(at as *mut c_void)).unwrap() };
        std::thread::scope(|s| {
            s.spawn(|| {
                on_desk();
                let mut menu = Watch::start(0.0, true);
                assert_eq!(menu.look(0.1), Now::Waiting);
                let (tell, told) = std::sync::mpsc::channel();
                let shown = s.spawn(move || {
                    on_desk();
                    let mut p = POINT::default();
                    let _ = unsafe { GetCursorPos(&mut p) };
                    let owner =
                        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None) }
                            .unwrap();
                    tell.send(owner.0 as isize).unwrap();
                    let items = crate::tray::menu_items(&notchi_core::settings::Settings::default(), None, false);
                    crate::tray::show_menu(owner, p, &items)
                });
                let owner = told.recv().unwrap();
                until("its menu", || menu.look(0.2) == Now::Open);
                std::thread::sleep(Duration::from_millis(400));
                assert_eq!(menu.look(9.0), Now::Open);
                unsafe { SendNotifyMessageW(hwnd(owner as u32), WM_CANCELMODE, WPARAM(0), LPARAM(0)) }.unwrap();
                assert!(shown.join().unwrap().is_none());
                assert_eq!(menu.look(9.5), Now::Over);
            });
        });
        let _ = unsafe { CloseDesktop(desk) };
    }

    /// Con la barra de tareas de verdad, un momento. Solo dice cuántos hay.
    #[test]
    #[ignore = "se pone delante de la barra de tareas de este PC; a mano"]
    fn on_this_pc() {
        let host = TrayHost::start().unwrap();
        for _ in 0..4 {
            std::thread::sleep(Duration::from_secs(2));
            let l = list();
            let n = l.as_ref().map(Vec::len);
            let l = l.unwrap_or_default();
            let (seen, named) = (
                l.iter().filter(|i| i.picture.is_some()).count(),
                l.iter().filter(|i| !i.tip.is_empty()).count(),
            );
            println!("{n:?} icons, {seen} with a picture, {named} with a name");
        }
        drop(host);
    }

    #[test]
    fn only_what_is_for_the_taskbar_is_passed_on() {
        assert!(is_for_explorer(WM_COMMAND) && is_for_explorer(WM_USER + 1) && is_for_explorer(0x8001));
        assert!(!is_for_explorer(0xC123) && !is_for_explorer(WM_TIMER));
        assert!(tells_of_the_taskbar("TaskbandHWND") && tells_of_the_taskbar("TaskbarDPI_Deskband"));
        assert!(!tells_of_the_taskbar("OleDropTargetInterface"));
    }
}
