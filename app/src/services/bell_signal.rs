//! La señal con la que Windows cuenta sus avisos (`WNF_SHEL_NOTIFICATIONS`):
//! cambia al llegar uno y también al quitarlo, que en su carpeta no se nota.
//! No está documentada: se pide a `ntdll` en marcha y, si un día no está, queda
//! la carpeta (`bell`). Solo dice que algo cambió; la lista se lee aparte.

use std::ffi::c_void;
use windows::core::{s, w, GUID, PCSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::SetEvent;

const NOTIFICATIONS: u64 = 0x0D83_063E_A3BC_1035;

type Callback = unsafe extern "system" fn(u64, u32, *const GUID, *const c_void, *const c_void, u32) -> i32;
type Subscribe = unsafe extern "system" fn(*mut *mut c_void, u64, u32, Callback, *const c_void, *const GUID, u32, u32) -> i32;
type Unsubscribe = unsafe extern "system" fn(*mut c_void) -> i32;

/// Mientras exista, cada cambio enciende el evento con el que se pidió.
pub struct Signal {
    at: *mut c_void,
    stop: Unsubscribe,
}

impl Signal {
    /// `event` tiene que durar más que la señal.
    pub fn to(event: HANDLE) -> Option<Self> {
        unsafe {
            let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
            let find = |name: PCSTR| GetProcAddress(ntdll, name);
            let start: Subscribe = std::mem::transmute(find(s!("RtlSubscribeWnfStateChangeNotification"))?);
            // La que espera a que termine un aviso a medias.
            let stop: Unsubscribe = std::mem::transmute(find(s!("RtlUnsubscribeWnfNotificationWaitForCompletion"))?);
            let mut at = std::ptr::null_mut();
            let r = start(&mut at, NOTIFICATIONS, 0, on_change, event.0, std::ptr::null(), 0, 0);
            (r >= 0 && !at.is_null()).then_some(Self { at, stop })
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            (self.stop)(self.at);
        }
    }
}

unsafe extern "system" fn on_change(_: u64, _: u32, _: *const GUID, event: *const c_void, _: *const c_void, _: u32) -> i32 {
    let _ = SetEvent(HANDLE(event as *mut _));
    0
}
