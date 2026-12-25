//! Quita la barra de volumen y brillo de Windows mientras el notch enseña la
//! suya. Es una ventana de Explorer que vive escondida: Windows avisa cuando
//! sale y se vuelve a esconder; quieto no gasta.
//!
//! Con la tecla mantenida Explorer la vuelve a sacar unas veinte veces por
//! segundo, y entre que sale y se esconde pasa un fotograma: parpadeaba. Por
//! eso, además, se hace transparente hasta que deja de salir.
//!
//! La misma clase la usan Alt+Tab y las propuestas de acople: solo se esconde
//! lo que mide como la barra.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HMODULE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, FindWindowExW, GetClassNameW, GetLayeredWindowAttributes, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, KillTimer, PeekMessageW, PostThreadMessageW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
    ShowWindowAsync, CHILDID_SELF, EVENT_OBJECT_SHOW, GWL_EXSTYLE, LWA_ALPHA, MSG, OBJID_WINDOW, PM_NOREMOVE, SW_HIDE,
    WINEVENT_OUTOFCONTEXT, WM_APP, WM_QUIT, WM_TIMER, WS_EX_LAYERED,
};

const CLASS: PCWSTR = w!("XamlExplorerHostIslandWindow");
/// Lo más que mide la barra (dp): la de volumen ronda los 235×63.
const MAX: (f32, f32) = (330.0, 100.0);
/// Lo que sigue transparente tras salir por última vez.
const REST_MS: u32 = 2500;
/// Pide al hilo que deje la barra como estaba.
const WM_GIVE_BACK: u32 = WM_APP + 1;

/// A pantalla completa el notch no está: que salga la de Windows.
static ACTIVE: AtomicBool = AtomicBool::new(true);

/// Cambiar el estilo de una ventana ajena espera a Explorer, y Explorer puede
/// estar atascado: va en su propio hilo, nunca en el de la interfaz.
struct Watch {
    explorer: u32,
    thread: u32,
    done: Receiver<()>,
}

thread_local! {
    static WATCH: Cell<Option<Watch>> = const { Cell::new(None) };
    /// En el hilo que mira: la barra que está transparente y su reloj.
    static CLEAR: Cell<Option<(HWND, usize)>> = const { Cell::new(None) };
}

/// Empieza o deja de esconderla. Hay que llamarlo siempre desde el mismo hilo,
/// y otra vez si Explorer se reinicia.
pub fn set(on: bool) {
    let want = if on { explorer() } else { None };
    WATCH.with(|w| {
        let now = w.take();
        if now.as_ref().map(|n| n.explorer) == want {
            w.set(now);
            return;
        }
        if let Some(n) = now {
            let _ = unsafe { PostThreadMessageW(n.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
            // Que le dé tiempo a devolverla también al cerrar el programa.
            let _ = n.done.recv_timeout(Duration::from_millis(500));
        }
        w.set(want.and_then(start));
    });
    if on && want.is_none() {
        crate::pwarn!("windows hud: Explorer's volume bar was not found; it stays");
    }
}

pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
    if !on {
        WATCH.with(|w| {
            let now = w.take();
            if let Some(n) = &now {
                let _ = unsafe { PostThreadMessageW(n.thread, WM_GIVE_BACK, WPARAM(0), LPARAM(0)) };
            }
            w.set(now);
        });
    }
}

fn start(explorer: u32) -> Option<Watch> {
    let (ready, started) = channel();
    let (over, done) = channel();
    let run = move || {
        let mut m = MSG::default();
        // Crea la cola antes de que alguien le escriba.
        let _ = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE) };
        let (first, last) = (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW);
        let hook = unsafe { SetWinEventHook(first, last, HMODULE::default(), Some(on_show), explorer, 0, WINEVENT_OUTOFCONTEXT) };
        let _ = ready.send((!hook.is_invalid()).then(|| unsafe { GetCurrentThreadId() }));
        if hook.is_invalid() {
            return;
        }
        // Si la última vez se cerró a la fuerza, pudo quedar transparente.
        bars().into_iter().filter(|h| is_clear(*h)).for_each(give_back);
        while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
            match m.message {
                WM_TIMER | WM_GIVE_BACK => rest(),
                _ => {
                    unsafe { DispatchMessageW(&m) };
                }
            }
        }
        let _ = unsafe { UnhookWinEvent(hook) };
        rest();
        let _ = over.send(());
    };
    if let Err(e) = std::thread::Builder::new().name("windows-hud".into()).spawn(run) {
        crate::pwarn!("windows hud: {e}");
        return None;
    }
    let thread = started.recv().ok().flatten()?;
    Some(Watch { explorer, thread, done })
}

/// `EnumWindows` no da estas ventanas; buscarlas una a una, sí.
fn bars() -> Vec<HWND> {
    let (mut all, mut at) = (Vec::new(), HWND::default());
    while let Ok(h) = unsafe { FindWindowExW(None, at, CLASS, None) } {
        if h.is_invalid() {
            break;
        }
        all.push(h);
        at = h;
    }
    all
}

/// El proceso que tiene la barra.
fn explorer() -> Option<u32> {
    bars().into_iter().find_map(|h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        (pid != 0).then_some(pid)
    })
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let mut name = [0u16; 40];
    let n = GetClassNameW(hwnd, &mut name) as usize;
    if name[..n] != *CLASS.as_wide() {
        return;
    }
    let mut r = RECT::default();
    if ACTIVE.load(Ordering::Relaxed) && GetWindowRect(hwnd, &mut r).is_ok() && is_bar(r, GetDpiForWindow(hwnd)) {
        clear(hwnd);
        let _ = ShowWindowAsync(hwnd, SW_HIDE);
    } else if CLEAR.get().is_some_and(|c| c.0 == hwnd) {
        // La misma ventana, ahora para otra cosa: que se vea.
        rest();
    }
}

/// La hace transparente, o alarga lo que le queda si ya lo está.
fn clear(hwnd: HWND) {
    let (was, timer) = CLEAR.get().unwrap_or_default();
    if was != hwnd {
        if !was.is_invalid() {
            give_back(was);
        }
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_LAYERED.0 as isize);
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
        }
    }
    CLEAR.set(Some((hwnd, unsafe { SetTimer(None, timer, REST_MS, None) })));
}

/// Deja la barra como estaba.
fn rest() {
    if let Some((hwnd, timer)) = CLEAR.take() {
        let _ = unsafe { KillTimer(None, timer) };
        give_back(hwnd);
    }
}

fn is_clear(hwnd: HWND) -> bool {
    let mut alpha = 255;
    unsafe { GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), None) }.is_ok() && alpha == 0
}

fn give_back(hwnd: HWND) {
    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize),
        );
    }
}

fn is_bar(r: RECT, dpi: u32) -> bool {
    let dp = |px: i32| px as f32 * 96.0 / dpi.max(96) as f32;
    dp(r.right - r.left) <= MAX.0 && dp(r.bottom - r.top) <= MAX.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_something_as_small_as_the_bar_is_hidden() {
        let of = |w, h| RECT {
            left: 900,
            top: 900,
            right: 900 + w,
            bottom: 900 + h,
        };
        assert!(is_bar(of(235, 63), 96) && is_bar(of(470, 126), 192));
        assert!(!is_bar(of(1200, 300), 96), "Alt+Tab");
        assert!(!is_bar(of(600, 90), 96) && !is_bar(of(300, 200), 96));
    }

    #[test]
    fn the_bar_is_clear_while_it_keeps_coming_and_then_as_it_was() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
        let own = || unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0x88),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                9,
                9,
                None,
                None,
                HMODULE::default(),
                None,
            )
            .unwrap()
        };
        let style = |h| unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) };
        let (bar, other) = (own(), own());
        let before = style(bar);
        clear(bar);
        clear(bar);
        assert!(is_clear(bar) && !is_clear(other));
        clear(other);
        assert!(is_clear(other) && !is_clear(bar), "only one at a time");
        rest();
        assert!(!is_clear(other) && style(bar) == before && style(other) == before);
        rest();
        unsafe {
            let _ = DestroyWindow(bar);
            let _ = DestroyWindow(other);
        }
    }

    /// A mano, con la barra de verdad: `BRIMSY_HUD_SECS=20` y mantener la tecla.
    #[test]
    #[ignore]
    fn hides_the_real_bar_for_a_while() {
        let secs = std::env::var("BRIMSY_HUD_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
        set(true);
        assert!(WATCH.with(|w| {
            let now = w.take();
            let on = now.is_some();
            w.set(now);
            on
        }));
        std::thread::sleep(Duration::from_secs(secs));
        set(false);
        assert!(bars().into_iter().all(|h| !is_clear(h)));
    }
}
