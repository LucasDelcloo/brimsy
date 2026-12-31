//! El menú que abre un programa de fondo al pulsar su icono con el botón
//! derecho. Lo dibuja el programa, con la ventana que quiera (la de Windows o
//! una suya), y suele salir del notch: mientras se ve, el notch espera.

use std::collections::HashSet;
use std::ffi::c_void;

use notchi_core::geom::{Point, Rect};
use windows::core::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetClassNameW, GetCursorPos, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    GWL_EXSTYLE, GWL_STYLE, WS_CAPTION, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// Lo que se espera a que salga (s).
const APPEARS_S: f64 = 1.5;
/// Lo lejos que puede quedar de donde se pulsó (px): algunos (Argus) ponen su
/// ventana donde quieren, a un lado.
const NEAR: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// Aún puede salir.
    Waiting,
    Open,
    /// Se cerró, o no salió ninguno.
    Over,
}

pub struct Watch {
    /// Las ventanas que ya se veían.
    before: HashSet<isize>,
    at: Point,
    until: f64,
    /// Con el botón derecho sale un menú casi siempre; con el izquierdo, a
    /// veces una ventanita.
    right: bool,
    menu: Option<isize>,
}

impl Watch {
    /// Justo antes de decirle el clic al programa.
    pub fn start(now: f64, right: bool) -> Self {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        // El clic que lo pide no cuenta.
        pressed();
        Self {
            before: visible().into_iter().collect(),
            at: Point::new(p.x as f32, p.y as f32),
            until: now + APPEARS_S,
            right,
            menu: None,
        }
    }

    /// Si el notch tiene que esperar.
    pub fn holds(&self) -> bool {
        self.right || self.menu.is_some()
    }

    pub fn look(&mut self, now: f64) -> Now {
        if let Some(m) = self.menu {
            if unsafe { IsWindowVisible(hwnd(m)) }.as_bool() && !pressed_beside(hwnd(m)) {
                return Now::Open;
            }
            return Now::Over;
        }
        let new = visible().into_iter().filter(|h| !self.before.contains(h));
        self.menu = new
            .filter_map(|h| Some((h, menu_away(hwnd(h), self.at)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, _)| h);
        match self.menu {
            Some(_) => Now::Open,
            None if now < self.until => Now::Waiting,
            None => Now::Over,
        }
    }
}

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut c_void)
}

/// Si se ha pulsado un botón del ratón desde la última vez.
fn pressed() -> bool {
    let since = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } != 0;
    // Los dos siempre: mirarlo es lo que lo olvida.
    since(VK_LBUTTON) | since(VK_RBUTTON)
}

/// Se pulsó fuera de él: aunque su ventana se quede, ya no se está usando.
fn pressed_beside(h: HWND) -> bool {
    let (mut p, mut r) = (POINT::default(), RECT::default());
    pressed()
        && unsafe { GetCursorPos(&mut p).and_then(|()| GetWindowRect(h, &mut r)) }.is_ok()
        && !((r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y))
}

/// Las ventanas que se ven: todas las de los demás, y de aquí solo los menús
/// (el icono de Brimsy también puede estar en la fila).
fn visible() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        (*(out.0 as *mut Vec<isize>)).push(h.0 as isize);
        true.into()
    }
    let mut all: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        // Los menús de Windows, por si no los cuenta.
        let mut last = HWND::default();
        while let Ok(h) = FindWindowExW(None, last, w!("#32768"), None) {
            if h.is_invalid() || all.len() > 4096 {
                break;
            }
            all.push(h.0 as isize);
            last = h;
        }
    }
    let me = std::process::id();
    all.retain(|h| unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(*h), Some(&mut pid));
        IsWindowVisible(hwnd(*h)).as_bool() && (pid != me || is_windows_menu(hwnd(*h)))
    });
    all
}

fn is_windows_menu(h: HWND) -> bool {
    let mut name = [0u16; 16];
    let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..n]) == "#32768"
}

/// A qué distancia salió, si es un menú.
fn menu_away(h: HWND, at: Point) -> Option<f32> {
    let mut r = RECT::default();
    let (style, ex) = unsafe { (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32) };
    // Algunos programas (Argus) lo dibujan en una ventana con barra de título,
    // aunque no se vea: las de herramientas también valen.
    let titled = style & WS_CAPTION.0 == WS_CAPTION.0 && ex & WS_EX_TOOLWINDOW.0 == 0;
    let plain = !titled && ex & WS_EX_TOPMOST.0 != 0;
    let r = unsafe { GetWindowRect(h, &mut r) }.map(|()| {
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        Rect::new(r.left as f32, r.top as f32, w, h)
    });
    away(r.ok().filter(|_| plain)?, at)
}

/// Un menú sale cerca de donde se pulsó, y las sombras y restos sin tamaño no
/// lo son.
fn away(r: Rect, at: Point) -> Option<f32> {
    let beside = |least: f32, most: f32, x: f32| (least - x).max(x - most).max(0.0);
    let d = beside(r.x, r.right(), at.x).max(beside(r.y, r.bottom(), at.y));
    (r.w >= 24.0 && r.h >= 12.0 && d <= NEAR).then_some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_opens_where_the_icon_was_pressed() {
        let at = Point::new(900.0, 300.0);
        assert_eq!(away(Rect::new(900.0, 300.0, 200.0, 400.0), at), Some(0.0));
        assert_eq!(away(Rect::new(995.0, 290.0, 560.0, 680.0), at), Some(95.0), "el de Argus");
        assert!(
            away(Rect::new(690.0, -90.0, 200.0, 380.0), at).is_some(),
            "hacia arriba y a la izquierda"
        );
        assert_eq!(away(Rect::new(1500.0, 1000.0, 380.0, 150.0), at), None, "un aviso en la esquina");
        assert_eq!(away(Rect::new(900.0, 300.0, 1.0, 1.0), at), None);
    }
}
