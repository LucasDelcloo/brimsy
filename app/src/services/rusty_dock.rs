//! El dock de Rusty Files visto desde la fila de la barra de tareas: lo que
//! cuenta (`dock.json`) y pedirle que abra uno de sus paneles. Sin él, o si es
//! uno que no sabe de esto, se abre lo de Windows.

use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use notchi_core::panels::{Kind, Place};
use notchi_core::taskbar_row::{Button, RustyRow};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, FILETIME, HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_A, VK_B, VK_LWIN, VK_N, VK_S,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

use crate::events::{AppEvent, EventSink};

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

/// Lo que cuenta ahora el dock. El archivo se queda cuando el dock se va: solo
/// vale si quien lo escribió sigue en marcha.
pub fn read() -> Option<RustyRow> {
    let file = crate::addon::dock_row_path()?;
    let row = notchi_core::taskbar_row::parse(&std::fs::read_to_string(&file).ok()?)?;
    let written = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    running_since_before(row.pid?, written).then_some(row)
}

/// Pide al dock que cuente su fila: solo escribe su archivo si ya está ahí,
/// aunque esté vacío, para que nadie lo tenga sin haberlo pedido. Un dock que
/// arranca lo ve él solo; al que ya está en marcha se le dice que mire. En un
/// hilo: la tubería puede estar ocupada un momento.
pub fn ask() {
    let Some(file) = crate::addon::dock_row_path() else { return };
    let spawned = std::thread::Builder::new().name("dock-ask".into()).spawn(move || {
        // Sin la carpeta de Rusty Files no hay a quién pedírselo.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&file) {
            Ok(_) => crate::pinfo!("taskbar row: asked the dock for its row"),
            Err(_) if file.exists() => {}
            Err(_) => return,
        }
        for pipe in pipes() {
            tell(&pipe, notchi_core::taskbar_row::ROW_TELL);
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("taskbar row: no thread: {e}");
    }
}

/// Al desinstalar: sin su archivo, el dock deja de contar nada.
pub fn forget() {
    let Some(file) = crate::addon::dock_row_path() else { return };
    for f in [file.with_file_name("dock-tray.json"), file] {
        let _ = std::fs::remove_file(f);
    }
}

struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Si `pid` sigue en marcha y ya lo estaba en `when`: Windows da el número de
/// un proceso que se fue a otro que empieza después.
fn running_since_before(pid: u32, when: SystemTime) -> bool {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let Ok(p) = (unsafe { OpenProcess(access, false, pid) }) else {
        return false;
    };
    let p = Process(p);
    let [mut born, mut a, mut b, mut c] = [FILETIME::default(); 4];
    if unsafe { WaitForSingleObject(p.0, 0) } != WAIT_TIMEOUT || unsafe { GetProcessTimes(p.0, &mut born, &mut a, &mut b, &mut c) }.is_err()
    {
        return false;
    }
    // FILETIME: décimas de microsegundo desde 1601.
    const TO_1970_S: u64 = 11_644_473_600;
    let born = (u64::from(born.dwHighDateTime) << 32) | u64::from(born.dwLowDateTime);
    let when = when.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default() + Duration::from_secs(TO_1970_S);
    u128::from(born) * 100 <= when.as_nanos()
}

/// Avisa (`AppEvent::RustyRow`) cuando ese dock termina. Un hilo que espera al
/// proceso: quieto no gasta nada.
pub fn tell_when_gone(pid: u32, sink: EventSink) {
    let spawned = std::thread::Builder::new().name("dock-gone".into()).spawn(move || {
        if let Ok(p) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
            let p = Process(p);
            unsafe { WaitForSingleObject(p.0, INFINITE) };
        }
        sink.send(AppEvent::RustyRow);
    });
    if let Err(e) = spawned {
        crate::pwarn!("taskbar row: no thread to wait for the dock: {e}");
    }
}

/// Si la tecla de Windows abre ahora el Inicio del dock y él no la presta: así
/// es el dock de quien tiene Rusty Files tal cual.
pub fn opens_start() -> bool {
    crate::addon::rusty_takes_win_key() && !read().is_some_and(|r| r.lends_start) && dock_runs()
}

/// Si hay un dock escuchando, cuente algo o no: su tubería existe.
fn dock_runs() -> bool {
    !pipes().is_empty()
}

/// Las tuberías de los docks en marcha: uno con otra carpeta de ajustes tiene la
/// suya. Mirar la lista no las abre.
fn pipes() -> Vec<String> {
    const ALL: &str = r"\\.\pipe\";
    let names = std::fs::read_dir(ALL).into_iter().flatten().flatten();
    names
        .map(|f| format!("{ALL}{}", f.file_name().to_string_lossy()))
        .filter(|p| p.starts_with(notchi_core::taskbar_row::PIPE))
        .collect()
}

/// Lo que la Configuración enseña de él.
#[derive(Clone, Copy, Default)]
pub struct Standing {
    /// Sabe quitar sus islas de los lados.
    pub puts_sides_away: bool,
    pub opens_start: bool,
}

/// Para la Configuración, que pregunta en cada frame: se mira cada dos segundos
/// como mucho, y solo mientras se dibuja.
pub fn standing() -> Standing {
    static LAST: Mutex<Option<(Instant, Standing)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    match *last {
        Some((at, s)) if at.elapsed() < Duration::from_secs(2) => s,
        _ => {
            let s = Standing {
                puts_sides_away: read().is_some(),
                opens_start: opens_start(),
            };
            *last = Some((Instant::now(), s));
            s
        }
    }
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
