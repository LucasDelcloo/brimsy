//! El modo de energía, lo que queda de batería y el brillo de la pantalla del
//! portátil. El modo se cambia con dos funciones de `powrprof.dll` que Windows
//! usa y no documenta: se buscan por su nombre y, si no están, el panel no lo
//! enseña. El brillo, con las peticiones documentadas del dispositivo `LCD`.

use notchi_core::panels::{Power, PowerMode};
use windows::core::{s, w, GUID, PCSTR};
use windows::Win32::Devices::Display::{DISPLAY_BRIGHTNESS, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::IO::DeviceIoControl;

const SAVER: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const FAST: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);

/// Un plan sin nada encima es el equilibrado, y también uno que no se conoce.
fn mode_of(overlay: &GUID) -> PowerMode {
    match *overlay {
        SAVER => PowerMode::Saver,
        FAST => PowerMode::Fast,
        _ => PowerMode::Balanced,
    }
}

type Call = unsafe extern "system" fn(*mut GUID) -> u32;

fn call(name: PCSTR) -> Option<Call> {
    unsafe {
        let lib = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = GetProcAddress(lib, name)?;
        // SAFETY: las dos toman un puntero a un GUID y devuelven un código Win32.
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Call>(f))
    }
}

pub fn read() -> Power {
    let mode = call(s!("PowerGetEffectiveOverlayScheme")).and_then(|get| {
        let mut overlay = GUID::zeroed();
        (unsafe { get(&mut overlay) } == 0).then(|| mode_of(&overlay))
    });
    let mut s = SYSTEM_POWER_STATUS::default();
    let read = unsafe { GetSystemPowerStatus(&mut s) }.is_ok();
    let known = read && s.ACLineStatus == 0;
    let alone = read && !crate::services::power::from_status(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus).has_battery;
    Power {
        mode,
        left_s: Some(s.BatteryLifeTime).filter(|t| known && *t != u32::MAX),
        brightness: Lcd::open().and_then(|l| l.level()),
        limit: if alone { None } else { crate::services::power::limit() },
        alone,
        screens: Vec::new(),
    }
}

pub fn set_mode(mode: PowerMode) -> Result<(), String> {
    let set = call(s!("PowerSetActiveOverlayScheme")).ok_or("no power modes here")?;
    let mut overlay = match mode {
        PowerMode::Saver => SAVER,
        PowerMode::Balanced => GUID::zeroed(),
        PowerMode::Fast => FAST,
    };
    match unsafe { set(&mut overlay) } {
        0 => Ok(()),
        code => Err(format!("power mode: {code}")),
    }
}

pub fn set_brightness(level: u8) -> Result<(), String> {
    Lcd::open().ok_or("no screen of its own")?.set(level).map_err(|e| e.to_string())
}

/// La pantalla del portátil, tal como la pide el propio Windows. En un
/// sobremesa no contesta.
struct Lcd(HANDLE);

impl Lcd {
    fn open() -> Option<Self> {
        unsafe {
            CreateFileW(
                w!(r"\\.\LCD"),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .ok()
        .map(Lcd)
    }

    fn level(&self) -> Option<u8> {
        let (mut b, mut got) = (DISPLAY_BRIGHTNESS::default(), 0u32);
        let size = std::mem::size_of::<DISPLAY_BRIGHTNESS>() as u32;
        unsafe {
            DeviceIoControl(
                self.0,
                IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
                None,
                0,
                Some(&mut b as *mut _ as *mut _),
                size,
                Some(&mut got),
                None,
            )
        }
        .ok()?;
        // Guarda un nivel enchufado y otro con batería.
        let mut s = SYSTEM_POWER_STATUS::default();
        let battery = unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0;
        (got >= size).then(|| if battery { b.ucDCBrightness } else { b.ucACBrightness }.min(100))
    }

    fn set(&self, level: u8) -> windows::core::Result<()> {
        const BOTH: u8 = 3;
        let level = level.min(100);
        let b = DISPLAY_BRIGHTNESS {
            ucDisplayPolicy: BOTH,
            ucACBrightness: level,
            ucDCBrightness: level,
        };
        let mut got = 0u32;
        unsafe {
            DeviceIoControl(
                self.0,
                IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
                Some(&b as *const _ as *const _),
                std::mem::size_of::<DISPLAY_BRIGHTNESS>() as u32,
                None,
                0,
                Some(&mut got),
                None,
            )
        }
    }
}

impl Drop for Lcd {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_plan_is_the_balanced_one() {
        assert_eq!(mode_of(&SAVER), PowerMode::Saver);
        assert_eq!(mode_of(&FAST), PowerMode::Fast);
        assert_eq!(mode_of(&GUID::zeroed()), PowerMode::Balanced);
        assert_eq!(mode_of(&GUID::from_u128(7)), PowerMode::Balanced);
    }

    /// Solo lee: en un sobremesa no hay brillo, y nada falla.
    #[test]
    fn reading_never_fails() {
        assert!(read().brightness.is_none_or(|b| b <= 100));
    }
}
