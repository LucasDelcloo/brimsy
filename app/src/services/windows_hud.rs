//! Quita la barra de volumen y brillo de Windows mientras el notch enseña la
//! suya. Es una ventana de Explorer que vive escondida: Windows avisa cuando
//! sale y se vuelve a esconder, sin tocar nada más; quieto no gasta.
//!
//! La misma clase la usan Alt+Tab y las propuestas de acople: solo se esconde
//! lo que mide como la barra.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, ShowWindowAsync, CHILDID_SELF, EVENT_OBJECT_SHOW, OBJID_WINDOW,
    SW_HIDE, WINEVENT_OUTOFCONTEXT,
};

const CLASS: PCWSTR = w!("XamlExplorerHostIslandWindow");
/// Lo más que mide la barra (dp): la de volumen ronda los 235×63.
const MAX: (f32, f32) = (330.0, 100.0);

/// A pantalla completa el notch no está: que salga la de Windows.
static ACTIVE: AtomicBool = AtomicBool::new(true);

thread_local! {
    static HOOK: Cell<Option<(u32, isize)>> = const { Cell::new(None) };
}

/// Empieza o deja de esconderla. Hay que llamarlo en el hilo de la interfaz,
/// que recibe los avisos, y otra vez si Explorer se reinicia.
pub fn set(on: bool) {
    let want = if on { explorer() } else { None };
    HOOK.with(|h| {
        let now = h.get();
        if now.map(|n| n.0) == want {
            return;
        }
        if let Some((_, hook)) = now {
            unsafe {
                let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
            }
        }
        h.set(want.and_then(|pid| {
            let (first, last) = (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW);
            let hook = unsafe { SetWinEventHook(first, last, HMODULE::default(), Some(on_show), pid, 0, WINEVENT_OUTOFCONTEXT) };
            (!hook.is_invalid()).then_some((pid, hook.0 as isize))
        }));
        if on && h.get().is_none() {
            crate::pwarn!("windows hud: Explorer's volume bar was not found; it stays");
        }
    });
}

pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
}

/// El proceso que tiene la barra.
fn explorer() -> Option<u32> {
    let mut at = HWND::default();
    // `EnumWindows` no da estas ventanas; buscarlas una a una, sí.
    while let Ok(h) = unsafe { FindWindowExW(None, at, CLASS, None) } {
        if h.is_invalid() {
            break;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid != 0 {
            return Some(pid);
        }
        at = h;
    }
    None
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let mut name = [0u16; 40];
    let n = GetClassNameW(hwnd, &mut name) as usize;
    let mut r = RECT::default();
    if name[..n] == *CLASS.as_wide() && GetWindowRect(hwnd, &mut r).is_ok() && is_bar(r, GetDpiForWindow(hwnd)) {
        let _ = ShowWindowAsync(hwnd, SW_HIDE);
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
}
