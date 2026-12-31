//! El modo avión de Windows, lo ponga quien lo ponga: la tecla del portátil,
//! el centro de acciones o los ajustes. Windows lo apunta en el registro y
//! avisa cuando cambia; un hilo duerme hasta entonces.

use std::sync::Arc;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_READ,
    REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};

use crate::events::{AppEvent, EventSink};

const STATE: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Control\RadioManagement\SystemRadioState");

/// Avisa a la app de cada cambio, hasta que se suelta. El primero dice cómo
/// está al arrancar.
pub struct AirplaneService {
    quit: Arc<Event>,
}

struct Event(HANDLE);
// SAFETY: un evento de Windows se usa desde cualquier hilo.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    fn new() -> windows::core::Result<Self> {
        Ok(Self(unsafe { CreateEventW(None, false, false, None)? }))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl AirplaneService {
    pub fn start(sink: EventSink) -> windows::core::Result<Self> {
        let quit = Arc::new(Event::new()?);
        let stop = quit.clone();
        // Sin `background_thread`: contesta a una tecla.
        let watch = move || {
            if let Err(e) = watch(&stop, |on| sink.send(AppEvent::Airplane(on))) {
                crate::pinfo!("airplane mode: Windows does not tell ({e})");
            }
        };
        std::thread::Builder::new()
            .name("airplane".into())
            .spawn(watch)
            .map_err(|_| windows::core::Error::from(E_FAIL))?;
        Ok(Self { quit })
    }
}

impl Drop for AirplaneService {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.quit.0) };
    }
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn watch(quit: &Event, tell: impl Fn(bool)) -> windows::core::Result<()> {
    let mut key = HKEY::default();
    // Un PC sin nada que emita puede no tenerla.
    unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, STATE, 0, KEY_READ | KEY_NOTIFY, &mut key) }.ok()?;
    let key = Key(key);
    let changed = Event::new()?;
    let mut last = None;
    loop {
        // Primero se arma y luego se lee: un cambio entre medias no se pierde.
        unsafe { RegNotifyChangeKeyValue(key.0, false, REG_NOTIFY_CHANGE_LAST_SET, changed.0, true) }.ok()?;
        let now = read(&key)?;
        if last.replace(now) != Some(now) {
            tell(now);
        }
        match unsafe { WaitForMultipleObjects(&[quit.0, changed.0], false, INFINITE) } {
            WAIT_OBJECT_0 => return Ok(()),
            WAIT_FAILED => return Err(windows::core::Error::from_win32()),
            _ => {}
        }
    }
}

fn read(key: &Key) -> windows::core::Result<bool> {
    let (mut on, mut size) = (0u32, 4u32);
    let out = Some(&mut on as *mut u32 as *mut _);
    unsafe { RegGetValueW(key.0, None, None, RRF_RT_REG_DWORD, None, out, Some(&mut size)) }.ok()?;
    Ok(on != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En este PC, a mano: solo mira cómo está, y que para cuando se le dice.
    #[test]
    #[ignore = "reads this PC's airplane mode"]
    fn this_pc() {
        let quit = Event::new().unwrap();
        unsafe { SetEvent(quit.0) }.unwrap();
        let told = std::cell::Cell::new(None);
        watch(&quit, |on| told.set(Some(on))).unwrap();
        println!("airplane mode: {:?}", told.get());
        assert!(told.get().is_some());
    }
}
