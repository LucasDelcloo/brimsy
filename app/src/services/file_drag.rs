//! Cuándo se empieza a arrastrar algo desde un gestor de archivos, para que el
//! notch enseñe dónde soltarlo antes de llegar a él.
//!
//! Mientras dura un arrastre de OLE, una ventana suya tiene el ratón. Se escucha
//! solo quién lo coge y quién lo suelta: con el ratón quieto no llega nada, y
//! moverlo tampoco avisa. Qué se arrastra no se puede saber desde fuera, así que
//! cuentan los programas que arrastran archivos (`is_file_manager`); lo de los
//! demás se acepta igual, al llegar al notch.

use crate::events::{AppEvent, EventSink};
use std::cell::{Cell, RefCell};
use windows::core::{Error, Result};
use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetWindowThreadProcessId, EVENT_SYSTEM_CAPTUREEND, EVENT_SYSTEM_CAPTURESTART, WINEVENT_OUTOFCONTEXT,
};

/// La clase de la ventana con la que OLE se queda el ratón.
const OLE_CLASS: &str = "CLIPBRDWNDCLASS";

thread_local! {
    static SINK: RefCell<Option<EventSink>> = const { RefCell::new(None) };
    /// Se avisó de que empezaba uno y no de que acababa.
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Avisa con `FileDrag` mientras vive. En el hilo de UI: es quien atiende los
/// avisos.
pub struct FileDragWatch(HWINEVENTHOOK);

impl FileDragWatch {
    pub fn start(sink: EventSink) -> Result<Self> {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_CAPTURESTART,
                EVENT_SYSTEM_CAPTUREEND,
                HMODULE::default(),
                Some(on_capture),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            return Err(Error::new(E_FAIL, "no capture hook"));
        }
        SINK.with(|s| *s.borrow_mut() = Some(sink));
        Ok(Self(hook))
    }
}

impl Drop for FileDragWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
        SINK.with(|s| *s.borrow_mut() = None);
        ON.set(false);
    }
}

/// Si esa ventana es la de un arrastre de otro programa.
fn drags_files(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    if String::from_utf16_lossy(&class[..n]) != OLE_CLASS {
        return false;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return false;
    }
    crate::shell::process_identity(pid).is_some_and(|(name, _)| notchi_core::shelf::is_file_manager(&name))
}

unsafe extern "system" fn on_capture(_: HWINEVENTHOOK, event: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    let begins = event == EVENT_SYSTEM_CAPTURESTART && drags_files(hwnd);
    // Que otro coja o suelte el ratón también lo acaba: solo lo tiene uno.
    if begins == ON.get() {
        return;
    }
    // Puede llegar dentro de otra llamada a Windows: solo se manda el aviso.
    let _ = SINK.try_with(|s| {
        if let Some(sink) = s.try_borrow().ok().as_ref().and_then(|s| s.as_ref()) {
            ON.set(begins);
            sink.send(AppEvent::FileDrag(begins));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, MSG, PM_REMOVE};

    #[test]
    #[ignore = "needs a file manager that starts a drag meanwhile"]
    fn a_drag_of_a_file_manager_is_told_when_it_starts_and_when_it_ends() {
        let (tx, rx) = std::sync::mpsc::channel();
        let _watch = FileDragWatch::start(EventSink::new(tx, crate::events::SendHwnd(0))).unwrap();
        let start = std::time::Instant::now();
        let mut told = Vec::new();
        while told.len() < 2 && start.elapsed().as_secs() < 20 {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, HWND::default(), 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            while let Ok(AppEvent::FileDrag(on)) = rx.try_recv() {
                println!("{} ms: {on}", start.elapsed().as_millis());
                told.push(on);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(told, [true, false]);
    }
}
