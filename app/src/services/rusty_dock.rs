//! El dock de Rusty Files visto desde la fila de la barra de tareas: lo que
//! cuenta (`dock.json`) y pedirle que abra uno de sus paneles. Sin él, o si es
//! uno que no sabe de esto, se abre lo de Windows.

use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

use notchi_core::panels::{Kind, Place};
use notchi_core::taskbar_row::{Button, RustyRow};
use windows::core::w;
use windows::Win32::Foundation::ERROR_PIPE_BUSY;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_A, VK_B, VK_LWIN, VK_N, VK_S,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

/// Lo que se puede abrir desde la fila.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Start,
    Search,
    Tray,
    Button(notchi_core::taskbar_row::Button),
    Calendar,
    Notifications,
}

impl Panel {
    /// El que se abre dentro del notch; los demás son del dock.
    pub fn own(self) -> Option<Kind> {
        match self {
            Panel::Button(Button::Network) => Some(Kind::Network),
            Panel::Button(Button::Volume) => Some(Kind::Volume),
            Panel::Button(Button::Battery) => Some(Kind::Battery),
            Panel::Calendar => Some(Kind::Calendar),
            Panel::Notifications => Some(Kind::Notifications),
            Panel::Start => Some(Kind::Start),
            Panel::Tray => Some(Kind::More),
            _ => None,
        }
    }

    /// Su menú, con el clic derecho.
    pub fn menu(self) -> Option<Place> {
        Some(match self {
            Panel::Start => Place::Start,
            Panel::Calendar => Place::Clock,
            Panel::Notifications => Place::Bell,
            Panel::Button(Button::Network) => Place::Network,
            Panel::Button(Button::Volume) => Place::Volume,
            Panel::Button(Button::Battery) => Place::Battery,
            Panel::Button(Button::Security) => Place::Security,
            Panel::Button(Button::Eject) => Place::Eject,
            Panel::Search | Panel::Tray => return None,
        })
    }

    /// Como lo llama la tubería del dock.
    fn word(self) -> &'static str {
        match self {
            Panel::Start => "start",
            Panel::Search => "search",
            Panel::Tray => "tray",
            Panel::Button(b) => b.key(),
            Panel::Calendar => "calendar",
            Panel::Notifications => "notifications",
        }
    }
}

/// Lo que cuenta ahora el dock.
pub fn read() -> Option<RustyRow> {
    notchi_core::taskbar_row::parse(&std::fs::read_to_string(crate::addon::dock_row_path()?).ok()?)
}

/// Lo abre (o lo cierra, si es el que está abierto), en un hilo: la tubería
/// puede estar ocupada un momento.
pub fn open(panel: Panel, row: Option<&RustyRow>) {
    let pipe = row.map(|r| r.pipe.clone());
    let spawned = std::thread::Builder::new().name("dock-panel".into()).spawn(move || {
        let_in_front();
        let told = pipe.is_some_and(|p| tell(&p, &format!("open {}\n", panel.word())));
        crate::pinfo!("taskbar row: {} ({})", panel.word(), if told { "Rusty Files" } else { "Windows" });
        if !told {
            windows_own(panel);
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("taskbar row: no thread: {e}");
    }
}

/// El clic fue aquí: lo que abra otro programa solo puede ponerse delante si se
/// le deja.
pub fn let_in_front() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Le dice al dock que quite sus islas de los lados mientras este programa siga
/// en marcha (`line`), o que las devuelva.
///
/// Todo lo que se queda puesto va por un solo hilo: dicho a la vez, "fuera" y
/// "de vuelta" podrían llegar cambiados.
pub fn tell_in_turn(pipe: String, line: String) {
    static TURN: OnceLock<Option<mpsc::Sender<(String, String)>>> = OnceLock::new();
    let turn = TURN.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, String)>();
        let run = move || {
            for (pipe, line) in rx {
                // Un dock que arranca escribe su archivo antes de escuchar.
                let told = (0..10).any(|i| {
                    if i > 0 {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    tell(&pipe, &line)
                });
                let what = line.split(' ').take(2).collect::<Vec<_>>().join(" ");
                crate::pinfo!("taskbar row: {} ({})", what.trim(), if told { "told" } else { "no answer" });
            }
        };
        match std::thread::Builder::new().name("dock-tell".into()).spawn(run) {
            Ok(_) => Some(tx),
            Err(e) => {
                crate::pwarn!("taskbar row: no thread: {e}");
                None
            }
        }
    });
    if let Some(tx) = turn {
        let _ = tx.send((pipe, line));
    }
}

pub fn tell(pipe: &str, line: &str) -> bool {
    // Quien escuche no puede hacerse pasar por este usuario.
    const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
    for _ in 0..10 {
        match std::fs::OpenOptions::new()
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(pipe)
        {
            Ok(mut f) => return f.write_all(line.as_bytes()).is_ok(),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return false,
        }
    }
    false
}

/// Lo mismo en Windows: sus atajos, y la app de Seguridad.
fn windows_own(panel: Panel) {
    match panel {
        Panel::Start => win_and(None),
        Panel::Search => win_and(Some(VK_S)),
        Panel::Tray => win_and(Some(VK_B)),
        Panel::Button(Button::Security) => unsafe {
            ShellExecuteW(None, w!("open"), w!("windowsdefender:"), None, None, SW_SHOWNORMAL);
        },
        Panel::Button(_) => win_and(Some(VK_A)),
        Panel::Calendar | Panel::Notifications => win_and(Some(VK_N)),
    }
}

fn win_and(key: Option<VIRTUAL_KEY>) {
    let press = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    let mut keys = vec![press(VK_LWIN, false)];
    if let Some(k) = key {
        keys.extend([press(k, false), press(k, true)]);
    }
    keys.push(press(VK_LWIN, true));
    unsafe {
        SendInput(&keys, std::mem::size_of::<INPUT>() as i32);
    }
}
