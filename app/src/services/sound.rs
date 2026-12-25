//! El aviso sonoro de los temporizadores: los sonidos de Notchi
//! (`notchi_core::chime`) o, si se prefiere, el de Windows (D48). Los dos
//! siguen el volumen de Windows y callan con su esquema "Sin sonidos".

use notchi_core::chime::{wav, Chime, Voice};
use notchi_core::settings::AlertSound;
use std::sync::OnceLock;
use windows::core::{w, PCWSTR};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

pub fn play(which: Chime, sound: AlertSound) {
    match sound.voice() {
        None if sound == AlertSound::Windows => windows_reminder(),
        None => {}
        Some(_) if no_sounds() => {}
        Some(voice) => {
            // Calculadas una vez y guardadas, solo las del que suena: con
            // `SND_ASYNC` la memoria tiene que seguir ahí mientras suena.
            static WAVS: [OnceLock<[Vec<u8>; Chime::ALL.len()]>; Voice::ALL.len()] = [const { OnceLock::new() }; Voice::ALL.len()];
            let at = Voice::ALL.iter().position(|v| *v == voice).unwrap_or(0);
            let wavs = WAVS[at].get_or_init(|| Chime::ALL.map(|c| wav(c, voice)));
            let i = Chime::ALL.iter().position(|c| *c == which).unwrap_or(0);
            unsafe {
                let _ = PlaySoundW(PCWSTR(wavs[i].as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
            }
        }
    }
}

/// "Recordatorio" de Windows; si el esquema no lo tiene, la notificación genérica.
fn windows_reminder() {
    unsafe {
        if !PlaySoundW(w!("Notification.Reminder"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT).as_bool() {
            let _ = PlaySoundW(w!("SystemNotification"), None, SND_ALIAS | SND_ASYNC);
        }
    }
}

/// Si el esquema de sonidos de Windows es "Sin sonidos".
fn no_sounds() -> bool {
    let mut buf = [0u16; 32];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("AppEvents\\Schemes"),
            None,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    read.is_ok() && String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case(".None")
}
