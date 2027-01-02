//! Los iconos de los programas de fondo (la bandeja del sistema). Si hay un
//! dock de Rusty Files que los tenga, los cuenta él: los escribe en su
//! `dock-tray.json` cuando se le pide y le pasa los clics a cada programa. Si
//! no, los que oye Brimsy (`tray_host`).

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

use notchi_core::panels::Tray;
use notchi_core::taskbar_row::{self, TrayIcon};

use crate::events::{AppEvent, EventSink};
use crate::gfx::ImageData;
use crate::services::{rusty_dock, tray_host};

pub struct Programs {
    sink: EventSink,
    /// Los dibujos que la app ya tiene.
    sent: HashSet<String>,
}

impl Programs {
    pub fn new(sink: EventSink) -> Self {
        Self {
            sink,
            sent: HashSet::new(),
        }
    }

    /// `None` si nadie los cuenta.
    pub fn read(&mut self) -> Option<Vec<Tray>> {
        let all = tray_host::list().or_else(of_the_dock)?;
        let now: Vec<Tray> = all.into_iter().map(|i| self.shown(i)).collect();
        // La app olvida los que ya no están (`keep_tray_icons`): si uno vuelve,
        // se le manda de nuevo.
        self.sent.retain(|k| now.iter().any(|t| t.icon == *k));
        Some(now)
    }

    /// El mismo dibujo lleva el mismo nombre: así se ven los repetidos.
    fn shown(&mut self, i: TrayIcon) -> Tray {
        let icon = i.picture.map(|(w, h, pixels)| {
            let mut of = DefaultHasher::new();
            pixels.hash(&mut of);
            let key = format!("tray:{w}x{h}:{:x}", of.finish());
            if self.sent.insert(key.clone()) {
                let image = Some(ImageData::new(w, h, pixels));
                self.sink.send(AppEvent::AppIcon {
                    key: key.clone(),
                    px: 0,
                    image,
                });
            }
            key
        });
        Tray {
            key: i.key,
            tip: i.tip,
            icon: icon.unwrap_or_default(),
        }
    }
}

/// Los que tiene el dock, si hay uno que los cuente.
fn of_the_dock() -> Option<Vec<TrayIcon>> {
    let row = rusty_dock::read().filter(|r| r.tells_tray)?;
    let pid = row.pid?;
    if !rusty_dock::tell(&row.pipe, taskbar_row::TRAY_TELL) {
        return None;
    }
    let file = crate::addon::dock_row_path()?.with_file_name("dock-tray.json");
    let read = || taskbar_row::tray(&std::fs::read_to_string(&file).ok()?, pid);
    // La primera vez aún lo está escribiendo.
    (0..12).find_map(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        read()
    })
}

pub fn click(key: u64, right: bool) -> Result<(), String> {
    // Los de aquí no se confunden con los del dock: con él delante aquí no se oye.
    let click = tray_host::kind(key, right);
    if tray_host::listening() {
        return tray_host::click(key, click);
    }
    let row = rusty_dock::read().ok_or("the dock is gone")?;
    rusty_dock::let_in_front();
    match rusty_dock::tell(&row.pipe, &taskbar_row::tray_click(key, click)) {
        true => Ok(()),
        false => Err("the dock does not answer".into()),
    }
}
