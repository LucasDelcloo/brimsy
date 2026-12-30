//! Estado de batería y carga (`GetSystemPowerStatus`) y avisos de cambio.

use crate::state::PowerState;
use notchi_core::panels::care_center_limit;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::GUID;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Power::{
    GetSystemPowerStatus, RegisterPowerSettingNotification, RegisterSuspendResumeNotification, POWERBROADCAST_SETTING, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS};
use windows::Win32::UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_WINDOW_HANDLE, PBT_POWERSETTINGCHANGE};

/// `GUID_ENERGY_SAVER_STATUS`: el ahorro de energía de Windows 11 (0, apagado).
/// No sale en `SYSTEM_POWER_STATUS`; solo llega por su aviso.
const ENERGY_SAVER_STATUS: GUID = GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);
static ENERGY_SAVER: AtomicBool = AtomicBool::new(false);

pub fn query() -> PowerState {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return PowerState::default();
    }
    let mut p = from_status(s.BatteryFlag, s.BatteryLifePercent, s.ACLineStatus);
    if p.has_battery {
        p.saver = s.SystemStatusFlag & 1 != 0 || ENERGY_SAVER.load(Ordering::Relaxed);
        p.limited = limit() == Some(true);
    }
    p
}

/// Si el portátil para la carga en el 80 % para cuidar la batería. En un Acer
/// lo guarda su Care Center, que se lee sin permisos de administrador; Rusty
/// Files lo deja al día al cambiarlo.
/// `None` si este portátil no lo tiene.
pub fn limit() -> Option<bool> {
    care_center_limit(&std::fs::read_to_string(care_center()?).ok()?)
}

/// El archivo de ajustes de Acer Care Center, lo haya o no. La carpeta se la
/// dice Windows y no una variable: aquí también escribe quien tiene permiso.
pub fn care_center() -> Option<std::path::PathBuf> {
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        dir.ok()?
    };
    Some(std::path::Path::new(&dir).join(r"Acer\CC\settings.json"))
}

/// Un `WM_POWERBROADCAST`: si trae el ahorro de energía, se apunta.
pub fn setting_changed(wp: WPARAM, lp: LPARAM) {
    if wp.0 != PBT_POWERSETTINGCHANGE as usize || lp.0 == 0 {
        return;
    }
    // SAFETY: con PBT_POWERSETTINGCHANGE, Windows pasa un POWERBROADCAST_SETTING
    // con `DataLength` bytes, vivo mientras dura el mensaje.
    unsafe {
        let s = lp.0 as *const POWERBROADCAST_SETTING;
        if (*s).PowerSetting == ENERGY_SAVER_STATUS && (*s).DataLength >= 4 {
            let v = std::ptr::addr_of!((*s).Data).cast::<u32>().read_unaligned();
            ENERGY_SAVER.store(v != 0, Ordering::Relaxed);
        }
    }
}

/// `BatteryFlag`: 128 = sin batería, 255 = desconocido, bit 8 = cargando.
/// `ACLineStatus`: 1 = cargador enchufado (0 sin él, 255 desconocido).
pub fn from_status(flag: u8, percent: u8, ac_line: u8) -> PowerState {
    let has_battery = flag != 128 && flag != 255 && percent <= 100;
    PowerState {
        has_battery,
        percent: has_battery.then_some(percent),
        charging: has_battery && (flag & 8) != 0,
        ac_online: ac_line == 1,
        ..PowerState::default()
    }
}

/// Pide a Windows que envíe `WM_POWERBROADCAST` a `hwnd` cuando cambie la
/// fuente de energía o el porcentaje de batería, y al dormirse y despertar: con
/// el modo de espera moderno solo lo dice a quien lo pide.
pub fn register(hwnd: HWND) {
    unsafe {
        if let Err(e) = RegisterSuspendResumeNotification(HANDLE(hwnd.0), DEVICE_NOTIFY_WINDOW_HANDLE) {
            crate::pwarn!("RegisterSuspendResumeNotification failed: {e}");
        }
        for guid in [
            &GUID_ACDC_POWER_SOURCE,
            &GUID_BATTERY_PERCENTAGE_REMAINING,
            &GUID_POWER_SAVING_STATUS,
            &ENERGY_SAVER_STATUS,
        ] {
            if let Err(e) = RegisterPowerSettingNotification(HANDLE(hwnd.0), guid, DEVICE_NOTIFY_WINDOW_HANDLE) {
                crate::pwarn!("RegisterPowerSettingNotification failed: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac_line_is_the_charger_not_the_charge_bit() {
        // Cargador puesto y batería llena: Windows apaga el bit de "cargando"
        // (o lo enciende y apaga con un límite de carga al 80 %), pero el
        // cargador sigue enchufado.
        let full = from_status(1, 100, 1);
        assert!(full.ac_online && !full.charging);
        let charging = from_status(1 | 8, 64, 1);
        assert!(charging.ac_online && charging.charging);
        let battery = from_status(1, 64, 0);
        assert!(!battery.ac_online && !battery.charging);
        // ACLineStatus 255: desconocido, como sin cargador.
        assert!(!from_status(1, 64, 255).ac_online);
    }

    #[test]
    fn battery_flags_decode() {
        assert_eq!(
            from_status(128, 255, 0),
            PowerState {
                has_battery: false,
                percent: None,
                charging: false,
                ac_online: false,
                ..Default::default()
            }
        );
        assert_eq!(
            from_status(255, 255, 0),
            PowerState {
                has_battery: false,
                percent: None,
                charging: false,
                ac_online: false,
                ..Default::default()
            }
        );
        assert_eq!(
            from_status(1, 70, 0),
            PowerState {
                has_battery: true,
                percent: Some(70),
                charging: false,
                ac_online: false,
                ..Default::default()
            }
        );
        assert_eq!(
            from_status(8 | 1, 70, 0),
            PowerState {
                has_battery: true,
                percent: Some(70),
                charging: true,
                ac_online: false,
                ..Default::default()
            }
        );
        assert_eq!(
            from_status(0, 101, 0),
            PowerState {
                has_battery: false,
                percent: None,
                charging: false,
                ac_online: false,
                ..Default::default()
            }
        );
    }
}
