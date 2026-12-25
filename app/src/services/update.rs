//! La pregunta a GitHub por una versión más nueva: solo se lee su número. De
//! bajarla e instalarla, cuando el usuario lo pulsa, se ocupa `updater`.
//!
//! Cada consulta va en un hilo que dura lo que ella. Cuándo toca lo decide la
//! app con un solo temporizador (`notchi_core::update`); la petición no lleva
//! nada del usuario, solo `User-Agent: Brimsy/<versión> (Windows)`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use notchi_core::update::{self, State, Version};
use windows::core::{w, HSTRING};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

use crate::events::{AppEvent, EventSink};
use crate::services::http::{self, Client};

pub(super) const USER_AGENT: &str = concat!("Brimsy/", env!("CARGO_PKG_VERSION"), " (Windows)");

/// En qué quedó la última consulta de esta sesión.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    Checking,
    Newest,
    Newer(Version),
    Failed,
}

static STATUS: Mutex<Status> = Mutex::new(Status::Unknown);
static SINK: OnceLock<EventSink> = OnceLock::new();
/// Leer y escribir `update.json`, de uno en uno.
static FILE: Mutex<()> = Mutex::new(());

/// Por dónde contestan los hilos (una vez, al arrancar).
pub fn init(sink: EventSink) {
    let _ = SINK.set(sink);
}

pub fn status() -> Status {
    STATUS.lock().map(|s| *s).unwrap_or_default()
}

fn set_status(s: Status) {
    if let Ok(mut now) = STATUS.lock() {
        *now = s;
    }
}

fn state_path() -> std::path::PathBuf {
    crate::paths::cache_dir().join("update.json")
}

/// Cambia lo recordado y lo devuelve; sin cambios, solo lo lee.
fn state(change: impl FnOnce(&mut State)) -> State {
    let _one = FILE.lock();
    let path = state_path();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let old: State = serde_json::from_str(&text).unwrap_or_default();
    let mut new = old.clone();
    change(&mut new);
    if new != old {
        if let Err(e) = notchi_core::store::write_json_atomic(&path, &new) {
            crate::pwarn!("update: cannot remember the last check: {e}");
        }
    }
    new
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> bool {
    let spawned = std::thread::Builder::new().name(name.into()).spawn(move || {
        crate::services::background_thread();
        work();
    });
    spawned.inspect_err(|e| crate::pwarn!("update: no thread ({e})")).is_ok()
}

/// Mira cuándo se preguntó por última vez y contesta con `UpdateDue`.
pub fn plan() {
    spawn("update-plan", || {
        let last = state(|_| {}).checked_at;
        if let Some(sink) = SINK.get() {
            sink.send(AppEvent::UpdateDue(update::next_check_s(crate::clock::unix_now(), last)));
        }
    });
}

/// Se crearon los ajustes en este arranque: nada es nuevo para quien acaba de
/// instalarlo.
pub static FIRST_RUN: AtomicBool = AtomicBool::new(false);
/// Un poco después de arrancar, que se vea.
const UPDATED_AFTER: std::time::Duration = std::time::Duration::from_secs(4);

/// Si la versión que corre no es la de la última vez, avisa con `Updated`.
pub fn tell_if_updated() {
    spawn("update-note", || {
        super::updater::clean();
        let ran = state(|_| {}).ran;
        if ran == env!("CARGO_PKG_VERSION") {
            return;
        }
        if FIRST_RUN.load(Ordering::Relaxed) {
            return remember_ran();
        }
        std::thread::sleep(UPDATED_AFTER);
        if let Some(sink) = SINK.get() {
            sink.send(AppEvent::Updated);
        }
    });
}

/// Ya se dijo que esta versión es nueva.
pub fn remember_ran() {
    spawn("update-ran", || {
        state(|s| s.ran = env!("CARGO_PKG_VERSION").into());
    });
}

/// Pregunta ahora. `manual`: lo pidió el usuario en los ajustes, así que el
/// notch no avisa.
pub fn check(manual: bool) {
    if status() == Status::Checking {
        return;
    }
    set_status(Status::Checking);
    let started = spawn("update-check", move || {
        let found = fetch();
        // También un fallo cuenta: nunca más de una pregunta automática al día.
        let told = state(|s| s.checked_at = crate::clock::unix_now()).told;
        set_status(match found {
            Some(v) if update::newer(v, env!("CARGO_PKG_VERSION")) => Status::Newer(v),
            Some(_) => Status::Newest,
            None => Status::Failed,
        });
        if let Some(sink) = SINK.get() {
            sink.send(AppEvent::Update { found, told, manual });
        }
    });
    if !started {
        set_status(Status::Failed);
    }
}

/// La versión publicada. Los errores solo van al log.
fn fetch() -> Option<Version> {
    let _com = http::MtaGuard::new();
    let reply = Client::new(USER_AGENT).and_then(|c| c.get(&update::api_url(), http::DEFAULT_TIMEOUT));
    match reply {
        Ok(r) if r.status == 200 => {
            let found = update::parse_release(&r.body);
            if found.is_none() {
                crate::pwarn!("update: unreadable reply");
            }
            found
        }
        Ok(r) => {
            crate::pwarn!("update: GitHub answered HTTP {}", r.status);
            None
        }
        Err(e) => {
            crate::pwarn!("update: request failed: {e}");
            None
        }
    }
}

/// Ya se avisó de `v` en el notch.
pub fn remember_told(v: Version) {
    spawn("update-told", move || {
        state(|s| s.told = v.to_string());
    });
}

/// Solo pruebas: como si GitHub hubiera dicho `v`.
pub fn pretend(v: Version) {
    set_status(Status::Newer(v));
}

/// Se pulsó actualizar a la versión que ha salido.
pub fn install() {
    if let (Status::Newer(v), Some(sink)) = (status(), SINK.get()) {
        super::updater::start(v, sink.clone());
    }
}

/// La página de la versión en el navegador. La dirección se compone aquí, con
/// la del repositorio y un número ya comprobado.
pub fn open_release() {
    let found = match status() {
        Status::Newer(v) => Some(v),
        _ => None,
    };
    let url = update::release_url(found);
    spawn("update-open", move || {
        // SAFETY: las cadenas viven durante la llamada, y COM se suelta en
        // este mismo hilo.
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            // El clic fue en Ajustes: que el navegador salga delante.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let r = ShellExecuteW(None, w!("open"), &HSTRING::from(url.as_str()), None, None, SW_SHOWNORMAL);
            if (r.0 as isize) <= 32 {
                crate::pwarn!("update: could not open the browser ({})", r.0 as isize);
            }
            if com {
                CoUninitialize();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_agent_says_nothing_about_the_user() {
        assert_eq!(USER_AGENT, concat!("Brimsy/", env!("CARGO_PKG_VERSION"), " (Windows)"));
        assert!(USER_AGENT.is_ascii());
    }
}
