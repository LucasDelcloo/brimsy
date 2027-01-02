//! El "No molestar" de Windows. Lo guarda como el perfil de "horas de silencio"
//! elegido, y se llega a él por la interfaz que usa su propia configuración,
//! que Microsoft no documenta: los avisos callan y se siguen guardando.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};

use super::sound::owned;
use notchi_core::quiet::Profile;
use settings::IQuietHoursSettings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

mod settings {
    use windows::core::{interface, HRESULT, PCWSTR, PWSTR};

    /// Solo los dos primeros métodos: a ninguno más se le llama.
    #[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
    pub unsafe trait IQuietHoursSettings: windows::core::IUnknown {
        pub fn get_profile(&self, id: *mut PWSTR) -> HRESULT;
        pub fn set_profile(&self, id: PCWSTR) -> HRESULT;
    }
}

const QUIET_HOURS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);

fn open() -> windows::core::Result<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&QUIET_HOURS, None, CLSCTX_LOCAL_SERVER) }
}

/// Si está puesto; `None` si este Windows no lo dice.
pub fn read() -> Option<bool> {
    profile().map(|p| p != Profile::All)
}

fn profile() -> Option<Profile> {
    let mut id = PWSTR::null();
    unsafe { open().ok()?.get_profile(&mut id) }.ok().ok()?;
    let id = owned(id);
    (!id.is_empty()).then(|| Profile::of(&id))
}

pub fn set(on: bool) -> windows::core::Result<()> {
    put(if on { Profile::Priority } else { Profile::All })
}

fn put(p: Profile) -> windows::core::Result<()> {
    let id = HSTRING::from(p.id());
    unsafe { open()?.set_profile(PCWSTR(id.as_ptr())).ok() }
}

/// Quien lo pone o lo devuelve, de uno en uno.
static ONE: Mutex<()> = Mutex::new(());
static WANT: AtomicBool = AtomicBool::new(false);

/// Que Windows calle mientras el notch enseña los avisos, o que quede como
/// estaba. En un hilo: contesta otro proceso.
pub fn hold(on: bool) {
    WANT.store(on, Ordering::SeqCst);
    let spawned = std::thread::Builder::new().name("notchi-hold".into()).spawn(|| {
        let _one = ONE.lock();
        // Lo último que se pidió, aunque los hilos no lleguen en orden.
        if WANT.load(Ordering::SeqCst) {
            let _com = crate::services::http::MtaGuard::new();
            hush();
        } else {
            give_back();
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("notes: no thread to hold Windows' banners ({e})");
    }
}

/// Al irse Brimsy, o al desinstalarlo: al volver, está como estaba. También al
/// caerse, y entonces sin esperar turno: quien lo tenía puede ser el que cae.
pub fn give_back_now(crashed: bool) {
    WANT.store(false, Ordering::SeqCst);
    if note().is_none() && crashed {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    // En su hilo: contesta otro proceso, y quien se va no espera más que esto.
    let spawned = std::thread::Builder::new().name("notchi-hold".into()).spawn(move || {
        let _one = (!crashed).then(|| ONE.lock());
        give_back();
        let _ = tx.send(());
    });
    if spawned.is_ok() {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    }
}

fn note() -> Option<Profile> {
    Profile::parse(&std::fs::read_to_string(crate::paths::quiet_note_path()).ok()?)
}

fn forget() {
    let _ = std::fs::remove_file(crate::paths::quiet_note_path());
}

fn hush() {
    let noted = note();
    let known = noted.is_some();
    let (before, needed) = notchi_core::quiet::hold(noted, profile());
    // Primero el apunte: si se cae justo después, sabe qué devolver.
    if let Err(e) = std::fs::write(crate::paths::quiet_note_path(), before.word()) {
        crate::pwarn!("notes: how Windows' do not disturb was is not written down ({e}); left as it is");
        return;
    }
    if !needed {
        crate::pinfo!("notes: Windows' own banners were held back already ({} before)", before.word());
        return;
    }
    match put(Profile::Alarms) {
        Ok(()) => crate::pinfo!("notes: Windows' own banners held back"),
        Err(e) => {
            crate::pwarn!("notes: Windows' do not disturb did not change ({e})");
            // Uno de antes sigue valiendo: dice cómo lo tenía el usuario.
            if !known {
                forget();
            }
        }
    }
}

fn give_back() {
    let note = note();
    if note.is_none() {
        return;
    }
    let _com = crate::services::http::MtaGuard::new();
    if let Some(p) = notchi_core::quiet::gives_back(note, profile()) {
        if let Err(e) = put(p) {
            crate::pwarn!("notes: Windows' do not disturb stays as it is ({e})");
            return;
        }
        crate::pinfo!("notes: Windows' own banners are back");
    }
    forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con el Windows de verdad: lo calla y lo deja como estaba. A mano:
    /// `STABAR_HOME=<carpeta vacía> cargo test -p brimsy quiet -- --ignored`.
    #[test]
    #[ignore = "toca el No molestar de este PC"]
    fn windows_is_left_as_it_was() {
        assert!(std::env::var_os("STABAR_HOME").is_some(), "el apunte, en una carpeta de prueba");
        let _com = crate::services::http::MtaGuard::new();
        let before = profile();
        hush();
        assert_eq!(profile(), Some(Profile::Alarms));
        assert!(note().is_some());
        // Otra vez, como tras una caída: el apunte sigue siendo el de antes.
        hush();
        give_back_now(false);
        assert_eq!((profile(), note()), (before, None));
    }
}
