//! El brillo de los monitores externos, por DDC/CI. Se le pide a cada monitor
//! su mando de luminancia y nada más: leer antes todas sus capacidades, como
//! hacen las llamadas "fáciles" de Windows, reinicia algunos modelos, así que
//! esas quedan para el que no conteste a lo primero. Un monitor tarda decenas
//! de milisegundos y a veces falla sin motivo: se lee una vez por apertura del
//! panel, con algún otro intento, y se escribe sin prisas.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::time::{Duration, Instant};

use notchi_core::panels::{Screen, Show};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, GetMonitorBrightness,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, QueryDisplayConfig,
    SetDisplayConfig, SetMonitorBrightness, SetVCPFeature, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_TOPOLOGY_CLONE,
    DISPLAYCONFIG_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTERNAL, DISPLAYCONFIG_TOPOLOGY_ID, PHYSICAL_MONITOR, QDC_ALL_PATHS,
    QDC_DATABASE_CURRENT, QDC_ONLY_ACTIVE_PATHS, SDC_APPLY, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND, SDC_TOPOLOGY_EXTERNAL,
    SDC_TOPOLOGY_INTERNAL, SDC_VALIDATE,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};

/// El mando de luminancia de DDC/CI.
const LUMINANCE: u8 = 0x10;
/// Lo que se deja entre dos órdenes a un monitor.
const WRITE_GAP: Duration = Duration::from_millis(150);
/// Las lecturas en las que se pregunta al que aún no ha contestado.
const TRIES: u8 = 3;

#[derive(Default)]
pub struct Screens {
    /// `None` hasta la segunda lectura: el panel no espera a los monitores.
    all: Option<Vec<One>>,
    asked_once: bool,
    tries: u8,
}

struct One {
    name: String,
    physical: Vec<PHYSICAL_MONITOR>,
    answer: Option<Answer>,
    written: Option<Instant>,
}

/// Cuál contestó, cómo, y entre qué valores se mueve.
#[derive(Clone, Copy)]
struct Answer {
    which: usize,
    direct: bool,
    min: u32,
    max: u32,
    now: u32,
}

impl Screens {
    /// Los que contestan, con su nivel. La primera vez no pregunta a nadie.
    pub fn read(&mut self) -> Vec<Screen> {
        if !std::mem::replace(&mut self.asked_once, true) {
            return Vec::new();
        }
        let all = self.all.get_or_insert_with(external);
        if self.tries < TRIES {
            self.tries += 1;
            all.iter_mut().filter(|o| o.answer.is_none()).for_each(One::ask);
        }
        let shown = all.iter().filter_map(|o| o.answer.map(|a| (o, a)));
        shown
            .map(|(o, a)| Screen {
                name: o.name.clone(),
                level: to_percent(a.min, a.now, a.max),
            })
            .collect()
    }

    /// Pone el monitor número `i` de los que contestan.
    pub fn set(&mut self, i: usize, level: u8) -> Result<(), String> {
        let mut answering = self.all.iter_mut().flatten().filter(|o| o.answer.is_some());
        answering.nth(i).ok_or("no such monitor")?.write(level)
    }
}

impl One {
    fn ask(&mut self) {
        for (which, m) in self.physical.iter().enumerate() {
            let h = m.hPhysicalMonitor;
            let (mut now, mut max, mut min) = (0u32, 0u32, 0u32);
            let direct = unsafe { GetVCPFeatureAndVCPFeatureReply(h, LUMINANCE, None, &mut now, Some(&mut max)) } != 0 && max > 0;
            let ok = direct || unsafe { GetMonitorBrightness(h, &mut min, &mut now, &mut max) } != 0 && max > min;
            if ok {
                self.answer = Some(Answer {
                    which,
                    direct,
                    min,
                    max,
                    now,
                });
                return;
            }
        }
    }

    fn write(&mut self, level: u8) -> Result<(), String> {
        let a = self.answer.as_mut().ok_or("this monitor does not answer")?;
        if let Some(wait) = self.written.and_then(|t| WRITE_GAP.checked_sub(t.elapsed())) {
            std::thread::sleep(wait);
        }
        a.now = from_percent(a.min, a.max, level);
        let h = self.physical[a.which].hPhysicalMonitor;
        let done = match a.direct {
            true => unsafe { SetVCPFeature(h, LUMINANCE, a.now) },
            false => unsafe { SetMonitorBrightness(h, a.now) },
        };
        self.written = Some(Instant::now());
        match done {
            0 => Err("the monitor did not take it".into()),
            _ => Ok(()),
        }
    }
}

impl Drop for One {
    fn drop(&mut self) {
        let _ = unsafe { DestroyPhysicalMonitors(&self.physical) };
    }
}

fn to_percent(min: u32, now: u32, max: u32) -> u8 {
    let span = max.saturating_sub(min).max(1) as f32;
    ((now.clamp(min, max.max(min)) - min) as f32 / span * 100.0).round() as u8
}

fn from_percent(min: u32, max: u32, level: u8) -> u32 {
    let span = max.saturating_sub(min) as f32;
    min + (span * level.min(100) as f32 / 100.0).round() as u32
}

/// Los monitores que no son la pantalla del propio portátil.
fn external() -> Vec<One> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: es el vector de abajo, vivo durante la llamada.
        (*(list.0 as *mut Vec<HMONITOR>)).push(m);
        TRUE
    }
    let mut found: Vec<HMONITOR> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut found as *mut _ as isize)) };
    let known = outputs();
    let mut out = Vec::new();
    for m in found {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(m, &mut info.monitorInfo) }.as_bool() {
            continue;
        }
        let device = text(&info.szDevice);
        let about = known.iter().find(|o| o.device == device);
        if about.is_some_and(|o| o.own) {
            continue;
        }
        let mut n = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n) }.is_err() || n == 0 {
            continue;
        }
        let mut physical = vec![PHYSICAL_MONITOR::default(); n as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(m, &mut physical) }.is_err() {
            continue;
        }
        out.push(One {
            name: about.map(|o| o.name.clone()).unwrap_or_default(),
            physical,
            answer: None,
            written: None,
        });
    }
    out
}

/// En qué pantallas se ve ahora; `None` si no hay una segunda conectada.
pub fn shown() -> Option<Show> {
    let (mut paths_n, mut modes_n) = (0u32, 0u32);
    let mut topology = DISPLAYCONFIG_TOPOLOGY_ID::default();
    let mut paths;
    unsafe {
        // Todas las salidas, también las que tienen algo enchufado sin usar.
        GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut paths_n, &mut modes_n).ok().ok()?;
        paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_n as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_n as usize];
        let (p, m) = (paths.as_mut_ptr(), modes.as_mut_ptr());
        QueryDisplayConfig(QDC_ALL_PATHS, &mut paths_n, p, &mut modes_n, m, None)
            .ok()
            .ok()?;
        paths.truncate(paths_n as usize);
        let there = paths.iter().filter(|p| p.targetInfo.targetAvailable.as_bool());
        let one = |p: &DISPLAYCONFIG_PATH_INFO| (p.targetInfo.adapterId.HighPart, p.targetInfo.adapterId.LowPart, p.targetInfo.id);
        if there.map(one).collect::<std::collections::HashSet<_>>().len() < 2 {
            return None;
        }
        GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut paths_n, &mut modes_n)
            .ok()
            .ok()?;
        paths.resize(paths_n as usize, Default::default());
        modes.resize(modes_n as usize, Default::default());
        let (p, m) = (paths.as_mut_ptr(), modes.as_mut_ptr());
        QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut paths_n, p, &mut modes_n, m, Some(&mut topology))
            .ok()
            .ok()?;
    }
    Some(match topology {
        DISPLAYCONFIG_TOPOLOGY_CLONE => Show::Same,
        DISPLAYCONFIG_TOPOLOGY_EXTEND => Show::Wide,
        DISPLAYCONFIG_TOPOLOGY_EXTERNAL => Show::Other,
        _ => Show::Pc,
    })
}

/// Lo que hace Win+P; sin `apply`, solo pregunta si se podría.
pub fn show(what: Show, apply: bool) -> Result<(), String> {
    let topology = match what {
        Show::Pc => SDC_TOPOLOGY_INTERNAL,
        Show::Same => SDC_TOPOLOGY_CLONE,
        Show::Wide => SDC_TOPOLOGY_EXTEND,
        Show::Other => SDC_TOPOLOGY_EXTERNAL,
    };
    let how = if apply { SDC_APPLY } else { SDC_VALIDATE };
    match unsafe { SetDisplayConfig(None, None, topology | how) } {
        0 => Ok(()),
        e => Err(format!("Windows did not change the screens: {e}")),
    }
}

/// Una salida de vídeo en uso.
struct Output {
    /// `\\.\DISPLAY1`.
    device: String,
    /// El nombre del monitor, si lo dice.
    name: String,
    /// Es la pantalla del portátil.
    own: bool,
}

fn outputs() -> Vec<Output> {
    let (mut paths_n, mut modes_n) = (0u32, 0u32);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths_n, &mut modes_n).is_err() {
            return Vec::new();
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_n as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_n as usize];
        let read = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths_n,
            paths.as_mut_ptr(),
            &mut modes_n,
            modes.as_mut_ptr(),
            None,
        );
        if read.is_err() {
            return Vec::new();
        }
        paths.truncate(paths_n as usize);
        let named = paths.iter().map(|p| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = p.sourceInfo.adapterId;
            source.header.id = p.sourceInfo.id;
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapterId = p.targetInfo.adapterId;
            target.header.id = p.targetInfo.id;
            // Un fallo deja el nombre vacío: el monitor se enseña igual.
            let _ = DisplayConfigGetDeviceInfo(&mut source.header);
            let _ = DisplayConfigGetDeviceInfo(&mut target.header);
            let kind = p.targetInfo.outputTechnology;
            Output {
                device: text(&source.viewGdiDeviceName),
                name: text(&target.monitorFriendlyDeviceName),
                own: [
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
                ]
                .contains(&kind),
            }
        });
        named.collect()
    }
}

fn text(s: &[u16]) -> String {
    let n = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monitor_counts_in_its_own_numbers() {
        assert_eq!(
            (to_percent(0, 50, 100), to_percent(20, 60, 100), to_percent(0, 255, 255)),
            (50, 50, 100)
        );
        assert_eq!(
            (from_percent(0, 100, 50), from_percent(20, 100, 50), from_percent(0, 255, 100)),
            (50, 60, 255)
        );
        assert_eq!((to_percent(0, 9, 0), from_percent(0, 0, 80)), (0, 0), "uno que no dice su tope");
        for level in 0..=100 {
            assert_eq!(to_percent(0, from_percent(0, 100, level), 100), level);
        }
    }

    #[test]
    fn the_first_reading_waits_for_no_monitor() {
        assert!(Screens::default().read().is_empty());
        assert!(Screens::default().set(0, 50).is_err());
    }
}
