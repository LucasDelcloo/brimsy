//! Vigila el `look.json` de Rusty Files, para que Brimsy cambie de aspecto a
//! la vez que él. Un hilo que espera a que Windows avise de la carpeta: quieto
//! no gasta nada. Dura lo que el proceso.

use crate::events::{AppEvent, EventSink};
use std::path::PathBuf;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE,
};
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};

/// Rusty Files lo escribe aparte y lo pone en su sitio: dos avisos seguidos
/// que se leen como uno.
const SETTLE: Duration = Duration::from_millis(40);

pub fn start(file: PathBuf, sink: EventSink) {
    let spawned = std::thread::Builder::new().name("look".into()).spawn(move || watch(file, sink));
    if let Err(e) = spawned {
        crate::pwarn!("look: no thread to watch it on: {e}");
    }
}

fn watch(file: PathBuf, sink: EventSink) {
    let Some(dir) = file.parent() else { return };
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
    let handle = match unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir), false, what) } {
        Ok(h) => h,
        Err(e) => {
            crate::pwarn!("look: its folder cannot be watched ({e}); it is read when the notch opens");
            return;
        }
    };
    // Después de empezar a vigilar: lo que cambie desde aquí, avisa.
    let read = || notchi_core::rusty_look::parse(&std::fs::read_to_string(&file).ok()?);
    let mut last = read();
    sink.send(AppEvent::RustyLook);
    while unsafe { WaitForSingleObject(handle, INFINITE) } == WAIT_OBJECT_0 {
        std::thread::sleep(SETTLE);
        if let Err(e) = unsafe { FindNextChangeNotification(handle) } {
            crate::pwarn!("look: no more news of its folder ({e})");
            break;
        }
        // En la carpeta también se instalan complementos. Un archivo que ahora
        // no se entiende no borra el aspecto que había.
        let now = read();
        if now.is_some() && now != last {
            last = now;
            sink.send(AppEvent::RustyLook);
        }
    }
    unsafe {
        let _ = FindCloseChangeNotification(handle);
    }
}
