//! Los botones rápidos que cambian algo por sí mismos: el modo oscuro de
//! Windows y no dejar que el PC se duerma. Los demás solo abren lo de Windows.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const THEME: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const APPS: PCWSTR = w!("AppsUseLightTheme");
const SYSTEM: PCWSTR = w!("SystemUsesLightTheme");

/// Si los programas van en oscuro. Sin el valor, Windows va en claro.
pub fn is_dark() -> bool {
    let (mut v, mut size) = (1u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            THEME,
            APPS,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && v == 0
}

/// Lo que escribe la propia configuración de Windows: los programas y el
/// sistema a la vez, y el aviso a los que están abiertos.
pub fn set_dark(on: bool) -> windows::core::Result<()> {
    let light = u32::from(!on);
    for name in [APPS, SYSTEM] {
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, THEME, name, REG_DWORD.0, Some((&light as *const u32).cast()), 4) }.ok()?;
    }
    // En un hilo aparte: uno que no contesta retrasaría el panel.
    let _ = std::thread::Builder::new().name("theme".into()).spawn(|| unsafe {
        let what = w!("ImmersiveColorSet");
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        )
    });
    Ok(())
}

/// El hilo que lo mantiene despierto suelta cuando se suelta esto.
static AWAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// Ni la pantalla se apaga ni el PC se duerme solo, hasta que se quite o
/// Brimsy se cierre; en Windows no queda nada escrito. Devuelve cómo queda.
pub fn keep_awake(on: bool) -> bool {
    let Ok(mut hold) = AWAKE.lock() else { return false };
    if !on {
        *hold = None;
    } else if hold.is_none() {
        let (tx, rx) = channel::<()>();
        // La petición es del hilo que la hace: este no hace otra cosa.
        let stay = move || unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
            let _ = rx.recv();
            SetThreadExecutionState(ES_CONTINUOUS);
        };
        match std::thread::Builder::new().name("awake".into()).spawn(stay) {
            Ok(_) => *hold = Some(tx),
            Err(e) => crate::pwarn!("awake: no thread: {e}"),
        }
    }
    hold.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_awake_until_told_otherwise() {
        assert!(keep_awake(true) && keep_awake(true));
        assert!(!keep_awake(false) && !keep_awake(false));
    }
}
