//! El modo de energía, lo que queda de batería y el brillo de la pantalla del
//! portátil. El modo se cambia con dos funciones de `powrprof.dll` que Windows
//! usa y no documenta: se buscan por su nombre y, si no están, el panel no lo
//! enseña. El brillo, con las peticiones documentadas del dispositivo `LCD`.

use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use notchi_core::battery_life::{Capacity, Past};
use notchi_core::panels::{Power, PowerMode};
use windows::core::{s, w, GUID, PCSTR};
use windows::Devices::Power::Battery;
use windows::Foundation::IReference;
use windows::Win32::Devices::Display::{DISPLAY_BRIGHTNESS, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS};
use windows::Win32::Foundation::{CloseHandle, LocalFree, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL, HMODULE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, PowerGetActiveScheme, PowerReadDCValueIndex, PowerSetActiveScheme, PowerWriteDCValueIndex, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::System::IO::DeviceIoControl;

const SAVER: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const SAVER_GROUP: GUID = GUID::from_u128(0xde830923_a562_41af_a086_e3a2c6bad2da);
const SAVER_FROM: GUID = GUID::from_u128(0xe69653ca_cf7f_4f05_aa73_cb833fa90ad4);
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
        // Una vez: cada carga suma una al contador de la DLL.
        static LIB: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        let load = || Some(LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?.0 as usize);
        let lib = HMODULE((*LIB.get_or_init(load))? as *mut _);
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
        saver: if alone { None } else { saver() },
        alone,
        capacity: if alone { None } else { capacity() },
        ..Default::default()
    }
}

/// Lo que cabe en la batería (o en todas, si hay dos) y lo que cabía de nueva.
fn capacity() -> Option<Capacity> {
    let report = Battery::AggregateBattery().and_then(|b| b.GetReport()).ok()?;
    let value = |v: windows::core::Result<IReference<i32>>| u32::try_from(v.ok()?.Value().ok()?).ok();
    Some(Capacity {
        design: value(report.DesignCapacityInMilliwattHours())?,
        full: value(report.FullChargeCapacityInMilliwattHours())?,
    })
}

/// Lo que se espera al informe: tarda cerca de un segundo.
const PATIENCE: Duration = Duration::from_secs(20);

/// El informe de la batería que hace Windows, en `to`: como página, o como
/// datos (`xml`). No pide permisos ni enseña una ventana.
pub fn write_report(to: &Path, xml: bool) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut order = Command::new(crate::services::shelf_zip::system_dir()?.join("powercfg.exe"));
    order.arg("/batteryreport").arg("/output").arg(to);
    if xml {
        order.arg("/xml");
    }
    order.creation_flags(CREATE_NO_WINDOW.0);
    order.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = order.spawn()?;
    let start = Instant::now();
    loop {
        match child.try_wait()? {
            Some(s) if s.success() => return Ok(()),
            Some(s) => return Err(io::Error::other(format!("powercfg: {s}"))),
            None if start.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(40)),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
    }
}

/// Lee el informe y no lo deja en el disco: lleva el nombre del PC y cuándo se
/// usó.
pub fn past() -> io::Result<Past> {
    // El panel que se cierra puede estar aún con el suyo: es el mismo archivo.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    let file = crate::paths::cache_dir().join("battery-report.xml");
    let read = write_report(&file, true).and_then(|()| std::fs::read(&file));
    let _ = std::fs::remove_file(&file);
    Ok(Past::parse(&String::from_utf8_lossy(&read?)))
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

/// El ahorro de batería de Windows empieza por debajo de un porcentaje, que se
/// guarda en el plan de energía. No hay otro interruptor para un programa: con
/// 100 ahorra siempre que no esté enchufado.
fn plan() -> Option<Plan> {
    let mut p = std::ptr::null_mut();
    (unsafe { PowerGetActiveScheme(None, &mut p) }.is_ok() && !p.is_null()).then_some(Plan(p))
}

struct Plan(*mut GUID);

impl Drop for Plan {
    fn drop(&mut self) {
        unsafe {
            let _ = LocalFree(HLOCAL(self.0.cast()));
        }
    }
}

fn saver() -> Option<u8> {
    let plan = plan()?;
    let mut v = 0u32;
    let r = unsafe { PowerReadDCValueIndex(None, Some(plan.0), Some(&SAVER_GROUP), Some(&SAVER_FROM), &mut v) };
    (r == 0).then_some(v.min(100) as u8)
}

/// Lo de antes se apunta para devolverlo; sin apunte, lo de serie en Windows.
pub fn set_saver(on: bool) -> Result<(), String> {
    const USUAL: u8 = 30;
    let note = crate::paths::saver_note_path();
    let now = saver().ok_or("no battery saver here")?;
    let to = if on {
        if now < 100 {
            std::fs::write(&note, now.to_string()).map_err(|e| e.to_string())?;
        }
        100
    } else {
        let before = std::fs::read_to_string(&note).ok().and_then(|t| t.trim().parse::<u8>().ok());
        before.filter(|b| *b < 100).unwrap_or(USUAL)
    };
    let plan = plan().ok_or("no power plan")?;
    unsafe {
        let r = PowerWriteDCValueIndex(None, plan.0, Some(&SAVER_GROUP), Some(&SAVER_FROM), to as u32);
        if r != 0 {
            return Err(format!("battery saver: {r}"));
        }
        // Windows lo lee al volver a poner el plan.
        PowerSetActiveScheme(None, Some(plan.0)).ok().map_err(|e| e.to_string())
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

    /// Con el Windows de verdad: lo pone y lo deja como estaba. A mano:
    /// `STABAR_HOME=<carpeta vacía> cargo test -p brimsy saver -- --ignored`.
    #[test]
    #[ignore = "toca el ahorro de batería de este PC"]
    fn the_saver_goes_back_to_what_it_was() {
        assert!(std::env::var_os("STABAR_HOME").is_some(), "el apunte, en una carpeta de prueba");
        let before = saver().unwrap();
        set_saver(true).unwrap();
        let on = saver();
        // Otra vez no pisa el apunte.
        set_saver(true).unwrap();
        set_saver(false).unwrap();
        assert_eq!((on, saver()), (Some(100), Some(before)));
    }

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

    /// En este portátil, a mano: los dos informes, sin decir de quién es.
    #[test]
    #[ignore = "reads this PC"]
    fn the_battery_of_this_pc() {
        let t = Instant::now();
        println!("{:?} in {} ms", capacity(), t.elapsed().as_millis());
        let t = Instant::now();
        let past = past().unwrap();
        let ends = (past.points.first(), past.points.last());
        println!("{} points {ends:?} in {} ms", past.points.len(), t.elapsed().as_millis());
        println!("{:?} s full, {:?} s new", past.full_s, past.new_s);
        let page = std::env::temp_dir().join("brimsy battery test.html");
        write_report(&page, false).unwrap();
        println!("the page: {} bytes", std::fs::metadata(&page).unwrap().len());
        std::fs::remove_file(&page).unwrap();
    }
}
