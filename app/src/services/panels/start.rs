//! Los programas para el panel de Inicio: la carpeta "Aplicaciones" de Windows
//! (los clásicos y los de la Tienda) y los fijados en Rusty Files. Listarla
//! tarda unas décimas: se enseña primero lo de la última vez.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::sync::Mutex;

use notchi_core::start::{listed, pins, App, Apps};
use windows::core::HSTRING;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

static LAST: Mutex<Vec<App>> = Mutex::new(Vec::new());

#[derive(Default)]
pub struct Programs {
    asked_once: bool,
}

impl Programs {
    pub fn read(&mut self) -> Option<Apps> {
        let known = LAST.lock().map(|l| l.clone()).unwrap_or_default();
        let all = if !std::mem::replace(&mut self.asked_once, true) {
            known
        } else {
            match installed() {
                Ok(raw) => {
                    let all = listed(raw);
                    if let Ok(mut l) = LAST.lock() {
                        l.clone_from(&all);
                    }
                    all
                }
                Err(e) => {
                    crate::pwarn!("start: Windows did not list the apps: {e}");
                    known
                }
            }
        };
        // Aún nada que enseñar: la segunda lectura llega enseguida.
        (!all.is_empty()).then(|| Apps { pinned: pinned(), all })
    }
}

fn pinned() -> Vec<App> {
    let file = crate::addon::rusty_files_dir().map(|d| d.join("start-pins.json"));
    file.and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| pins(&s))
        .unwrap_or_default()
}

fn installed() -> windows::core::Result<Vec<App>> {
    let mut all = Vec::new();
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            let mut n = 0u32;
            // Al acabar da S_FALSE y ninguno.
            if items.Next(&mut next, Some(&mut n)).is_err() || n == 0 {
                break;
            }
            let Some(item) = next[0].take() else { break };
            if let (Some(name), Some(id)) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING)) {
                all.push(App { name, id });
            }
        }
    }
    Ok(all)
}

unsafe fn text(item: &IShellItem, what: SIGDN) -> Option<String> {
    let p = item.GetDisplayName(what).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}
