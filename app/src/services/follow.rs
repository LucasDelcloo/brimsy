//! Cuándo mirar en qué pantalla está el usuario, para el notch que lo sigue.
//! Nada de esto existe con otra elección, ni con una sola pantalla.
//!
//! * La ventana activa: el aviso de Windows de que otra pasó a primer plano, el
//!   de que se terminó de arrastrar una y el del shell de que una cambió de
//!   monitor (Win+Mayús+flecha no es un arrastre). Los movimientos no se
//!   escuchan: llegan cientos por segundo.
//! * El ratón: Raw Input, con una siesta tras cada aviso (`NAP_MS`). Con el
//!   puntero quieto no llega nada.

use crate::events::{AppEvent, EventSink};
use notchi_core::follow::{Follows, Screen};
use std::cell::RefCell;
use windows::core::{w, Error, Result};
use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND, POINT, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DeregisterShellHookWindow, GetCursorPos, RegisterShellHookWindow, RegisterWindowMessageW, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MOVESIZEEND, HSHELL_MONITORCHANGED, WINEVENT_OUTOFCONTEXT,
};

/// Lo que se deja de escuchar al ratón tras un movimiento: uno de 1000 Hz
/// avisa mil veces por segundo, y con siete basta.
pub const NAP_MS: u32 = 150;

/// La pantalla donde está el usuario ahora. `None`: no se sabe (el escritorio,
/// la barra de tareas o Inicio delante).
pub fn screen_of_user(who: Follows) -> Option<Screen> {
    match who {
        Follows::Mouse => {
            let mut p = POINT::default();
            unsafe { GetCursorPos(&mut p) }.ok()?;
            crate::window::screen_at(p)
        }
        Follows::Work => crate::window::screen_of(super::fullscreen::app_in_front()?),
    }
}

thread_local! {
    static SINK: RefCell<Option<EventSink>> = const { RefCell::new(None) };
}

/// Avisa con `WorkMoved` mientras vive. En el hilo de UI: es quien atiende los
/// avisos.
pub struct WorkWatch {
    hooks: [HWINEVENTHOOK; 2],
    helper: HWND,
    shell_msg: u32,
}

impl WorkWatch {
    pub fn start(helper: HWND, sink: EventSink) -> Result<Self> {
        let hook = |event| unsafe { SetWinEventHook(event, event, HMODULE::default(), Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT) };
        let hooks = [hook(EVENT_SYSTEM_FOREGROUND), hook(EVENT_SYSTEM_MOVESIZEEND)];
        SINK.with(|s| *s.borrow_mut() = Some(sink));
        let shell = unsafe { RegisterShellHookWindow(helper) }.as_bool();
        let me = Self {
            hooks,
            helper,
            shell_msg: if shell {
                unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) }
            } else {
                0
            },
        };
        if !shell {
            crate::pwarn!("follow: no shell hook; Win+Shift+arrow is noticed at the next change of window");
        }
        // Al soltarse aquí quita lo que sí se puso.
        if hooks[0].is_invalid() {
            return Err(Error::new(E_FAIL, "no foreground hook"));
        }
        Ok(me)
    }

    /// Si este mensaje de la ventana auxiliar dice que una ventana cambió de
    /// monitor.
    pub fn is_monitor_change(&self, msg: u32, wp: WPARAM) -> bool {
        self.shell_msg != 0 && msg == self.shell_msg && wp.0 as u32 == HSHELL_MONITORCHANGED
    }
}

impl Drop for WorkWatch {
    fn drop(&mut self) {
        for h in self.hooks {
            if !h.is_invalid() {
                unsafe {
                    let _ = UnhookWinEvent(h);
                }
            }
        }
        if self.shell_msg != 0 {
            unsafe {
                let _ = DeregisterShellHookWindow(self.helper);
            }
        }
        SINK.with(|s| *s.borrow_mut() = None);
    }
}

unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    // Puede llegar dentro de otra llamada a Windows: solo se manda el aviso.
    let _ = SINK.try_with(|s| {
        if let Some(sink) = s.try_borrow().ok().as_ref().and_then(|s| s.as_ref()) {
            sink.send(AppEvent::WorkMoved);
        }
    });
}
