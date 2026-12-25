//! Los avisos que guarda Windows, para el número de la campana y para enseñar en
//! el notch los que llegan. Windows no avisa a una app sin paquete cuando llega
//! uno, pero sí cambia una señal suya (`bell_signal`) y escribe en su carpeta:
//! el hilo espera a eso, y quieto no gasta nada. Los textos no van al log ni a disco.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use notchi_core::panels::Notes;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE};

use super::panels::notes::Reader;
use crate::events::{AppEvent, EventSink};

/// Un aviso son varias escrituras seguidas.
const SETTLE_MS: u32 = 200;
/// Entre dos lecturas. Si la carpeta cambia y la lista no (Windows guarda ahí
/// más cosas), cada vez más, hasta el máximo.
const GAP: Duration = Duration::from_secs(1);
const MAX_GAP: Duration = Duration::from_secs(8);

pub struct BellService {
    stop: Event,
    thread: Option<JoinHandle<()>>,
}

struct Event(HANDLE);
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl BellService {
    pub fn start(sink: EventSink) -> Result<Self, String> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Notifications"))
            .filter(|d| d.is_dir())
            .ok_or("no notifications folder")?;
        let stop = unsafe { CreateEventW(None, true, false, None) }.map_err(|e| e.to_string())?;
        let on = stop.0 as isize;
        let thread = std::thread::Builder::new()
            .name("notchi-bell".into())
            .spawn(move || {
                super::background_thread();
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                if let Err(e) = watch(&dir, HANDLE(on as *mut _), &sink) {
                    crate::pwarn!("bell: no news of the notifications folder ({e})");
                }
                if com {
                    unsafe { CoUninitialize() };
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop: Event(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for BellService {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.stop.0);
        }
        if let Some(t) = self.thread.take() {
            // Una lectura a medias termina antes de cerrar el evento que mira.
            let _ = unsafe { WaitForSingleObject(HANDLE(t.as_raw_handle()), INFINITE) };
        }
        unsafe {
            let _ = CloseHandle(self.stop.0);
        }
    }
}

fn watch(dir: &Path, stop: HANDLE, sink: &EventSink) -> windows::core::Result<()> {
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
    let folder = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir), false, what) }?;
    let told = Event(unsafe { CreateEventW(None, false, false, None) }?);
    let signal = super::bell_signal::Signal::to(told.0);
    if signal.is_none() {
        crate::pwarn!("bell: Windows gives no signal; only its folder is watched");
    }
    let reader = Reader::open();
    let mut last: Option<Notes> = None;
    let mut gap = GAP;
    let ended = loop {
        let now = reader.read();
        // Leer la lista también escribe en la carpeta: eso no es noticia.
        let stopped = unsafe { WaitForSingleObject(stop, 50) } == WAIT_OBJECT_0;
        let mine = stamp(dir);
        let read = Instant::now();
        if now.is_some() && now != last {
            gap = GAP;
            last.clone_from(&now);
            if let Some(notes) = now {
                sink.send(AppEvent::Notes(notes));
            }
        } else {
            gap = (gap * 2).min(MAX_GAP);
        }
        if stopped {
            break Ok(());
        }
        // Hasta un cambio de verdad.
        let news = loop {
            let woke = unsafe { WaitForMultipleObjects(&[stop, told.0, folder], false, INFINITE) };
            if woke == WAIT_OBJECT_0 {
                break Ok(false);
            }
            let sure = woke.0 == WAIT_OBJECT_0.0 + 1;
            if unsafe { WaitForSingleObject(stop, SETTLE_MS) } == WAIT_OBJECT_0 {
                break Ok(false);
            }
            if sure {
                gap = GAP;
                break Ok(true);
            }
            if let Err(e) = unsafe { FindNextChangeNotification(folder) } {
                break Err(e);
            }
            if stamp(dir) != mine {
                break Ok(true);
            }
        };
        match news {
            Ok(true) => {
                let wait = gap.saturating_sub(read.elapsed());
                if unsafe { WaitForSingleObject(stop, wait.as_millis() as u32) } == WAIT_OBJECT_0 {
                    break Ok(());
                }
            }
            Ok(false) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    drop(signal);
    unsafe {
        let _ = CloseHandle(told.0);
        let _ = FindCloseChangeNotification(folder);
    }
    ended
}

type Stamp = [Option<(SystemTime, u64)>; 3];

/// Cuándo se escribió en la base de datos de Windows, y lo que mide.
fn stamp(dir: &Path) -> Stamp {
    ["wpndatabase.db", "wpndatabase.db-wal", "wpndatabase.db-shm"].map(|f| {
        let m = std::fs::metadata(dir.join(f)).ok()?;
        Some((m.modified().ok()?, m.len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En este PC, a mano: cuenta los avisos durante 12 s, mientras se manda y
    /// se quita uno. No escribe ninguno.
    #[test]
    #[ignore = "reads this PC"]
    fn this_pc_bell() {
        let (tx, rx) = std::sync::mpsc::channel();
        let t = Instant::now();
        let bell = BellService::start(EventSink::new(tx, crate::events::SendHwnd(0))).unwrap();
        while let Some(left) = Duration::from_secs(12).checked_sub(t.elapsed()) {
            if let Ok(AppEvent::Notes(Notes::List(l))) = rx.recv_timeout(left) {
                println!("{} ms: {} notifications", t.elapsed().as_millis(), l.len());
            }
        }
        drop(bell);
    }
}
