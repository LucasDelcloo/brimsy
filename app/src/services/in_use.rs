//! Qué programas usan ahora el micrófono o la cámara. Windows apunta en el
//! registro del usuario cuándo empezó y cuándo paró cada uno; un hilo duerme
//! hasta que eso cambia, así que mientras nadie los usa no gasta nada.
//!
//! Portado de Rusty Files (MIT, de gelenmedya), que lo mira cada pocos
//! segundos con su panel abierto.

use std::collections::HashSet;
use std::sync::Arc;

use notchi_core::panels::InUse;
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ,
    REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RRF_RT_REG_QWORD,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};

use crate::events::{AppEvent, EventSink};

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Un programa que se cayó no apunta que ha parado: mientras hay alguno, se
/// vuelve a mirar cada tanto.
const RECHECK_MS: u32 = 10_000;

/// Avisa a la app de cada cambio, hasta que se suelta.
pub struct InUseService {
    quit: Arc<Event>,
}

struct Event(HANDLE);
// SAFETY: un evento de Windows se usa desde cualquier hilo.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl InUseService {
    pub fn start(sink: EventSink) -> windows::core::Result<Self> {
        let quit = Arc::new(Event(unsafe { CreateEventW(None, false, false, None)? }));
        let stop = quit.clone();
        let watch = move || {
            super::background_thread();
            if let Err(e) = watch(&sink, &stop) {
                crate::pwarn!("in use: Windows does not tell: {e}");
            }
        };
        std::thread::Builder::new()
            .name("in-use".into())
            .spawn(watch)
            .map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        Ok(Self { quit })
    }
}

impl Drop for InUseService {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.quit.0) };
    }
}

fn watch(sink: &EventSink, quit: &Event) -> windows::core::Result<()> {
    let store = Key::open(HKEY_CURRENT_USER, STORE).ok_or_else(windows::core::Error::from_win32)?;
    let changed = Event(unsafe { CreateEventW(None, false, false, None)? });
    let mut last = None;
    let mut armed = false;
    loop {
        // Primero se arma y luego se lee: un cambio entre medias no se pierde.
        if !armed {
            let what = REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME;
            unsafe { RegNotifyChangeKeyValue(store.0, true, what, changed.0, true) }.ok()?;
        }
        let now = read(&store);
        let wait = if now.any() { RECHECK_MS } else { INFINITE };
        if last.as_ref() != Some(&now) {
            last = Some(now.clone());
            sink.send(AppEvent::InUse(now));
        }
        match unsafe { WaitForMultipleObjects(&[quit.0, changed.0], false, wait) } {
            WAIT_OBJECT_0 => return Ok(()),
            // Nada nuevo: el aviso sigue armado.
            WAIT_TIMEOUT => armed = true,
            WAIT_FAILED => return Err(windows::core::Error::from_win32()),
            _ => armed = false,
        }
    }
}

fn read(store: &Key) -> InUse {
    let mut running = None;
    InUse {
        microphone: users(store, "microphone", &mut running),
        camera: users(store, "webcam", &mut running),
    }
}

fn users(store: &Key, what: &str, running: &mut Option<HashSet<String>>) -> Vec<String> {
    let Some(root) = Key::open(store.0, what) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for name in root.keys() {
        if name != "NonPackaged" {
            if root.in_use(&name) {
                out.push(InUse::package_name(&name));
            }
            continue;
        }
        let Some(classic) = Key::open(root.0, &name) else { continue };
        for key in classic.keys().iter().filter(|k| classic.in_use(k)) {
            let path = InUse::path_of(key);
            let file = path.rsplit('\\').next().unwrap_or(&path).to_string();
            if running.get_or_insert_with(running_files).contains(&file.to_lowercase()) {
                let stem = file.rsplit_once('.').map_or(file.as_str(), |f| f.0).to_string();
                out.push(super::panels::described(&path).unwrap_or(stem));
            }
        }
    }
    out.retain(|n| !n.trim().is_empty());
    out.sort();
    out.dedup();
    out
}

/// Una clave del registro, que se cierra al soltarla.
struct Key(HKEY);

impl Key {
    fn open(parent: HKEY, path: &str) -> Option<Self> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), 0, KEY_READ | KEY_NOTIFY, &mut k) }
            .ok()
            .ok()?;
        Some(Self(k))
    }

    fn keys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0.. {
            // Un nombre de clave no pasa de 255.
            let (mut buf, mut len) = ([0u16; 256], 256u32);
            let r = unsafe { RegEnumKeyExW(self.0, i, PWSTR(buf.as_mut_ptr()), &mut len, None, PWSTR::null(), None, None) };
            if r.is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    /// Empezó y no ha parado.
    fn in_use(&self, name: &str) -> bool {
        let value = |v| {
            let (mut n, mut size) = (0u64, 8u32);
            let r = unsafe {
                RegGetValueW(
                    self.0,
                    &HSTRING::from(name),
                    v,
                    RRF_RT_REG_QWORD,
                    None,
                    Some((&mut n as *mut u64).cast()),
                    Some(&mut size),
                )
            };
            r.is_ok().then_some(n)
        };
        value(w!("LastUsedTimeStart")).is_some_and(|t| t != 0) && value(w!("LastUsedTimeStop")) == Some(0)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Los archivos de los programas en marcha, en minúsculas.
fn running_files() -> HashSet<String> {
    let mut out = HashSet::new();
    unsafe {
        let Ok(snap): windows::core::Result<HANDLE> = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.insert(String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase());
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_test_is_among_the_running_programs() {
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(running_files().contains(&me));
    }

    /// Solo cuenta; no escribe nombres.
    #[test]
    #[ignore = "reads this PC"]
    fn this_pc_in_use() {
        let store = Key::open(HKEY_CURRENT_USER, STORE).expect("the store");
        let t = std::time::Instant::now();
        let now = read(&store);
        println!(
            "in use {} ms: {} microphone, {} camera",
            t.elapsed().as_millis(),
            now.microphone.len(),
            now.camera.len()
        );
    }
}
