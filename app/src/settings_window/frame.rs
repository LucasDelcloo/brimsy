//! La barra de título que dibuja la propia ventana. Hace falta con el cristal
//! de Rusty Files, que solo llega a donde llega la ventana por dentro: con la
//! barra de Windows, arriba quedaría una franja lisa. Windows sigue moviendo,
//! acoplando y cambiando de tamaño la ventana, y sigue enseñando sus diseños
//! de acople sobre el botón de maximizar.

use super::WM_MOUSELEAVE;
use crate::gfx::{TextStyle, Weight};
use crate::ui::Ui;
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::settings_theme::SettingsColors;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// El alto de la barra y el ancho de cada botón, los de Windows 11 (dp).
const HEIGHT: f32 = 32.0;
const BUTTON: f32 = 46.0;
/// El rojo de cerrar, el de Windows.
const CLOSE: u32 = 0xC42B1C;
/// `WM_NCMOUSELEAVE`; no lo exporta windows-rs 0.58.
const WM_NCMOUSELEAVE: u32 = WM_MOUSELEAVE - 1;

/// La ventana con barra propia. Aparte de la app: Windows pregunta por el
/// marco también mientras la app está ocupada con esa misma ventana.
static OWN: AtomicIsize = AtomicIsize::new(0);
/// El botón bajo el puntero y el pulsado (`HTMINBUTTON`…), o 0.
static OVER: AtomicU32 = AtomicU32::new(0);
static DOWN: AtomicU32 = AtomicU32::new(0);

/// Pone la barra propia, o devuelve la de Windows.
pub fn set_own(hwnd: HWND, on: bool) {
    let id = if on { hwnd.0 as isize } else { 0 };
    if OWN.swap(id, Relaxed) == id {
        return;
    }
    OVER.store(0, Relaxed);
    DOWN.store(0, Relaxed);
    let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe {
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, flags);
    }
}

/// La ventana se ha cerrado: su número puede volver a usarse.
pub fn forget() {
    OWN.store(0, Relaxed);
}

fn own(hwnd: HWND) -> bool {
    !hwnd.is_invalid() && OWN.load(Relaxed) == hwnd.0 as isize
}

/// El alto de la barra propia en píxeles; 0 con la de Windows.
pub fn height(hwnd: HWND) -> i32 {
    if own(hwnd) {
        px(hwnd, HEIGHT)
    } else {
        0
    }
}

fn px(hwnd: HWND, dp: f32) -> i32 {
    (dp * unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0).round() as i32
}

/// Lo que mide el borde de cambiar el tamaño.
fn grip(hwnd: HWND) -> i32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

/// Qué hay en (`x`, `y`) de una ventana de `w` de ancho, en píxeles: arriba del
/// todo, el borde (`grip`, 0 maximizada); a la derecha, los tres botones.
fn zone(x: i32, y: i32, w: i32, height: i32, button: i32, grip: i32) -> u32 {
    if y >= height {
        return HTCLIENT;
    }
    if y < grip {
        return HTTOP;
    }
    match (w - 1 - x) / button.max(1) {
        _ if x >= w => HTCAPTION,
        0 => HTCLOSE,
        1 => HTMAXBUTTON,
        2 => HTMINBUTTON,
        _ => HTCAPTION,
    }
}

fn is_button(ht: u32) -> bool {
    matches!(ht, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
}

/// Los mensajes del marco, con la barra propia; `None`, los demás.
pub fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !own(hwnd) {
        return None;
    }
    let repaint = || unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    };
    let at = wp.0 as u32;
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => unsafe {
            // SAFETY: con wParam distinto de cero, lParam es un NCCALCSIZE_PARAMS.
            let rect = lp.0 as *mut RECT;
            let top = (*rect).top;
            let res = DefWindowProcW(hwnd, msg, wp, lp);
            // Maximizada, Windows la saca de la pantalla lo que mide el borde.
            (*rect).top = top + if IsZoomed(hwnd).as_bool() { grip(hwnd) } else { 0 };
            Some(res)
        },
        WM_NCHITTEST => unsafe {
            let res = DefWindowProcW(hwnd, msg, wp, lp);
            if res.0 as u32 != HTCLIENT {
                return Some(res);
            }
            let mut p = POINT {
                x: (lp.0 & 0xffff) as u16 as i16 as i32,
                y: ((lp.0 >> 16) & 0xffff) as u16 as i16 as i32,
            };
            let mut rc = RECT::default();
            let _ = ScreenToClient(hwnd, &mut p);
            let _ = GetClientRect(hwnd, &mut rc);
            let edge = if IsZoomed(hwnd).as_bool() { 0 } else { grip(hwnd) };
            Some(LRESULT(zone(p.x, p.y, rc.right, height(hwnd), px(hwnd, BUTTON), edge) as isize))
        },
        WM_NCMOUSEMOVE => {
            let now = if is_button(at) { at } else { 0 };
            if OVER.swap(now, Relaxed) != now {
                DOWN.store(0, Relaxed);
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
                repaint();
            }
            None
        }
        WM_NCMOUSELEAVE => {
            DOWN.store(0, Relaxed);
            if OVER.swap(0, Relaxed) != 0 {
                repaint();
            }
            None
        }
        // Si no, Windows dibujaría sus botones de antes mientras se pulsan.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if is_button(at) => {
            DOWN.store(at, Relaxed);
            repaint();
            Some(LRESULT(0))
        }
        WM_NCLBUTTONUP if is_button(at) => {
            if DOWN.swap(0, Relaxed) == at {
                let what = match at {
                    HTCLOSE => SC_CLOSE,
                    HTMINBUTTON => SC_MINIMIZE,
                    _ if unsafe { IsZoomed(hwnd) }.as_bool() => SC_RESTORE,
                    _ => SC_MAXIMIZE,
                };
                // Al volver, que no siga encendido el que se pulsó.
                OVER.store(0, Relaxed);
                unsafe {
                    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0));
                }
            }
            repaint();
            Some(LRESULT(0))
        }
        WM_NCACTIVATE => {
            repaint();
            // -1: que no repinte su marco.
            Some(unsafe { DefWindowProcW(hwnd, msg, wp, LPARAM(-1)) })
        }
        _ => None,
    }
}

/// Dibuja la barra a lo ancho de `w`, de `h` de alto.
pub fn draw(ui: &mut Ui, c: &SettingsColors, hwnd: HWND, w: f32, h: f32) {
    let (over, down) = (OVER.load(Relaxed), DOWN.load(Relaxed));
    let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
    // Sin el foco, más apagada, como las de Windows.
    let ink = if unsafe { GetForegroundWindow() } == hwnd {
        c.text
    } else {
        c.text2
    };
    let name = TextStyle::new(12.0).weight(Weight::Regular).color(ink);
    // La barra mide lo que la de Windows, sin crecer con el texto.
    let k = h / HEIGHT;
    ui.c.text("Brimsy", Rect::new(22.0, 0.0, 200.0, h), &name);
    for (i, ht) in [HTCLOSE, HTMAXBUTTON, HTMINBUTTON].into_iter().enumerate() {
        let r = Rect::new(w - (i + 1) as f32 * BUTTON * k, 0.0, BUTTON * k, h);
        let lit = over == ht;
        let mut line = ink;
        if lit && ht == HTCLOSE {
            ui.c.fill_rect(r, Color::hex(CLOSE).with_alpha(if down == ht { 0.9 } else { 1.0 }));
            line = Color::white(1.0);
        } else if lit {
            ui.c.fill_rect(r, if down == ht { c.hover.mul_alpha(0.6) } else { c.hover });
        }
        let half = 5.0 * k;
        let m = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        let (x0, y0, x1, y1) = (m.x - half, m.y - half, m.x + half, m.y + half);
        match ht {
            HTCLOSE => {
                ui.c.line(Point::new(x0, y0), Point::new(x1, y1), line, k);
                ui.c.line(Point::new(x0, y1), Point::new(x1, y0), line, k);
            }
            HTMINBUTTON => ui.c.line(Point::new(x0, m.y), Point::new(x1, m.y), line, k),
            _ if zoomed => {
                let off = 2.0 * k;
                ui.c.stroke_rrect(Rect::new(x0, y0 + off, 8.0 * k, 8.0 * k), 1.5 * k, line, k);
                ui.c.line(Point::new(x0 + off, y0), Point::new(x1 - k, y0), line, k);
                ui.c.line(Point::new(x1, y0 + k), Point::new(x1, y1 - off), line, k);
            }
            _ => ui.c.stroke_rrect(Rect::new(x0, y0, 10.0 * k, 10.0 * k), 1.5 * k, line, k),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_has_its_edge_its_buttons_and_the_place_to_drag() {
        let at = |x, y, grip| zone(x, y, 1000, 32, 46, grip);
        assert_eq!(at(500, 2, 8), HTTOP);
        assert_eq!(at(500, 2, 0), HTCAPTION, "maximizada no hay borde");
        assert_eq!(at(999, 0, 0), HTCLOSE, "la esquina de la pantalla cierra");
        assert_eq!(at(954, 20, 8), HTCLOSE);
        assert_eq!(at(953, 20, 8), HTMAXBUTTON);
        assert_eq!(at(907, 20, 8), HTMINBUTTON);
        assert_eq!(at(861, 20, 8), HTCAPTION);
        assert_eq!(at(10, 31, 8), HTCAPTION);
        assert_eq!(at(999, 32, 8), HTCLIENT);
    }
}
