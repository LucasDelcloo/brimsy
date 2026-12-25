//! Si este PC tiene panel táctil de precisión, y hacia dónde desplaza. Se
//! mira al arrancar, al abrir un panel y cuando Windows avisa de un cambio:
//! nada se queda escuchando.

use notchi_core::pull::Touchpad;
use windows::core::w;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICEINFO, RID_DEVICE_INFO, RIM_TYPEHID,
};

/// Digitalizador, y dentro el panel táctil (uso HID).
const DIGITIZER: u16 = 0x0D;
const TOUCH_PAD: u16 = 0x05;

pub fn look() -> Touchpad {
    Touchpad {
        present: present(),
        natural: natural(),
    }
}

fn present() -> bool {
    let each = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut n = 0u32;
    unsafe {
        GetRawInputDeviceList(None, &mut n, each);
        let mut all = vec![RAWINPUTDEVICELIST::default(); n as usize];
        // Puede llegar otro entre las dos llamadas: entonces falla y no hay.
        let got = GetRawInputDeviceList(Some(all.as_mut_ptr()), &mut n, each);
        if got == u32::MAX {
            return false;
        }
        all.truncate(got as usize);
        all.iter().any(|d| d.dwType == RIM_TYPEHID && is_touchpad(d.hDevice))
    }
}

fn is_touchpad(device: HANDLE) -> bool {
    let mut info = RID_DEVICE_INFO {
        cbSize: std::mem::size_of::<RID_DEVICE_INFO>() as u32,
        ..Default::default()
    };
    let mut size = info.cbSize;
    // SAFETY: `info` mide lo que se dice, y es de un HID: se lee esa parte.
    unsafe {
        let got = GetRawInputDeviceInfoW(device, RIDI_DEVICEINFO, Some((&mut info as *mut RID_DEVICE_INFO).cast()), &mut size);
        got != u32::MAX && got > 0 && info.dwType == RIM_TYPEHID && {
            let hid = info.Anonymous.hid;
            (hid.usUsagePage, hid.usUsage) == (DIGITIZER, TOUCH_PAD)
        }
    }
}

/// "Dirección de desplazamiento": 0 (o sin decir) es que lo que se ve sigue a
/// los dedos.
fn natural() -> bool {
    let (mut v, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad"),
            w!("ScrollDirection"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read.is_err() || v == 0
}
