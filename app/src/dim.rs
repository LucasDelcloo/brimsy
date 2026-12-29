//! La penumbra de la visita guiada: la pantalla se oscurece tras el notch, y se
//! ve de qué va la cosa. No recibe nada: los clics pasan a lo de debajo, y no
//! sale en las capturas. La ventana solo existe mientras se ve algo de ella.

use crate::clock;
use crate::window::VISUAL_CLASS;
use notchi_core::fade::Fade;
use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{FillRect, GetDC, GetStockObject, ReleaseDC, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lo oscuro que queda, y lo que tarda (s).
const DARK: f32 = 0.5;
const FADE_S: f64 = 0.4;

pub struct Dim {
    hwnd: Option<HWND>,
    at: RECT,
    fade: Fade,
}

impl Default for Dim {
    fn default() -> Self {
        Self {
            hwnd: None,
            at: RECT::default(),
            fade: Fade::still(0.0),
        }
    }
}

impl Dim {
    /// Oscurece `screen` tras `notch`, o lo devuelve con `None`. Dice si aún
    /// cambia: entonces hay que volver a llamar.
    pub fn toward(&mut self, screen: Option<RECT>, notch: HWND, calm: bool) -> bool {
        let now = clock::mono();
        if screen.is_none() && self.hwnd.is_none() {
            return false;
        }
        let secs = if calm { 0.0 } else { FADE_S };
        self.fade.aim(if screen.is_some() { DARK } else { 0.0 }, secs, now);
        if let Some(at) = screen {
            if self.hwnd.is_none() {
                match open() {
                    Ok(h) => self.hwnd = Some(h),
                    Err(e) => {
                        pwarn!("tour: no window for the dimmed screen ({e})");
                        return false;
                    }
                }
                self.at = RECT::default();
            }
            if at != self.at {
                self.at = at;
                self.cover(notch);
            }
        }
        let done = self.fade.done(now);
        let level = self.fade.at(now);
        if done && level == 0.0 {
            self.close();
            return false;
        }
        if let Some(h) = self.hwnd {
            unsafe {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), (level * 255.0).round() as u8, LWA_ALPHA);
            }
        }
        !done
    }

    /// En su sitio, justo debajo del notch.
    fn cover(&self, notch: HWND) {
        let Some(h) = self.hwnd else { return };
        let (w, high) = (self.at.right - self.at.left, self.at.bottom - self.at.top);
        unsafe {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
            let _ = SetWindowPos(h, notch, self.at.left, self.at.top, w, high, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            // Un solo color, de una vez: DWM se lo queda.
            let dc = GetDC(h);
            let all = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: high,
            };
            FillRect(dc, &all, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            ReleaseDC(h, dc);
        }
    }

    /// El notch acaba de subir por encima de otra ventana: detrás de él.
    pub fn stay_under(&self, notch: HWND) {
        if let Some(h) = self.hwnd {
            unsafe {
                let _ = SetWindowPos(h, notch, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn close(&mut self) {
        if let Some(h) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }
}

impl Drop for Dim {
    fn drop(&mut self) {
        self.close();
    }
}

fn open() -> Result<HWND> {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            VISUAL_CLASS,
            w!("Brimsy"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            GetModuleHandleW(None)?,
            None,
        )?;
        // Lo que se recorte mientras tanto sale con su luz.
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        // Cubre la pantalla, pero no es una pantalla completa: la barra de
        // tareas y los avisos de Windows siguen igual.
        let _ = SetPropW(h, w!("NonRudeHWND"), HANDLE(1 as _));
        Ok(h)
    }
}
