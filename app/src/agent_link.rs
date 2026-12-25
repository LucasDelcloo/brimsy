//! Los ayudantes de IA, lo que necesita Windows: `notchi --helper`, que un
//! ayudante lanza en cada paso y pasa el recado a la instancia en marcha, y
//! los hooks de cada uno en su archivo. Lo que se decide está en
//! `notchi_core::agent` y `notchi_core::agent_hooks`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notchi_core::agent::{NoticeKind, Signal};
use notchi_core::agent_hooks::{is_blank, linked_exe, outdated, rewrite, rewrite_status, status_exe, Helper, Links};
use notchi_core::usage::{status_limits, Limit};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{FILETIME, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{GetLongPathNameW, GetShortPathNameW};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_COPYDATA};

use crate::events::{AppEvent, EventSink};
use crate::window::HELPER_CLASS;

/// "AGNT": la etiqueta del `COPYDATASTRUCT` de un ayudante.
const TAG: usize = 0x4147_4E54;
/// Un recado son un nombre, un número y una carpeta.
const MESSAGE_MAX: usize = 1024;
/// Lo que se lee de un hook: puede traer un archivo entero.
const HOOK_MAX: u64 = 32 * 1024 * 1024;

/// `--helper <nombre>`, antes que nada en `main`: sin log, sin ventana y sin
/// contar nada de vuelta, porque el ayudante leería lo que se escriba. Siempre sale
/// con 0: un fallo aquí no es asunto suyo.
pub fn run(args: &[String]) -> Option<i32> {
    if args.first().is_some_and(|a| a == "--status-line") {
        status_line(args.get(1).is_some_and(|a| a == "pass"));
        return Some(0);
    }
    let who = notchi_core::addon::launch_value(args, "--helper");
    if who.is_none() && !args.iter().any(|a| a == "--helper") {
        return (args.is_empty() && lost_hook()).then_some(0);
    }
    let who = who.unwrap_or("agent");
    let signal = match notchi_core::addon::launch_value(args, "--event") {
        Some(event) => {
            let arg = |name| notchi_core::addon::launch_value(args, name);
            // Sin `--folder`, la carpeta en la que se lanzó.
            let here = || std::env::current_dir().ok().map(|d| d.display().to_string());
            let folder = arg("--folder").map(str::to_string).or_else(here).unwrap_or_default();
            Signal::from_event(who, event, arg("--session"), &folder)
        }
        None => {
            let mut json = Vec::new();
            let read = std::io::stdin().lock().take(HOOK_MAX).read_to_end(&mut json);
            read.ok().and_then(|_| Signal::from_hook(who, &json))
        }
    };
    if let Some(s) = signal {
        send(&Signal { at: started_ms(), ..s });
    }
    if who == Helper::Antigravity.id() {
        // Quiere un objeto de vuelta; vacío es "sigue como ibas".
        let _ = std::io::stdout().write_all(b"{}");
    }
    Some(0)
}

/// Lo que Claude Code cuenta a su línea de estado: se apuntan los límites y, si
/// el usuario tenía la suya, se le pasa todo tal cual (`pass`).
fn status_line(pass: bool) {
    let mut json = Vec::new();
    let _ = std::io::stdin().lock().take(HOOK_MAX).read_to_end(&mut json);
    let limits = status_limits(&json);
    // Aunque digan lo mismo, la fecha del archivo es la de cuándo se dijeron.
    let old = crate::clock::unix_now() - limits_said_at() >= 60;
    if !limits.is_empty() && (old || limits != saved_limits()) {
        let path = crate::paths::claude_limits_path();
        let _ = path.parent().map(std::fs::create_dir_all);
        let _ = notchi_core::store::write_bytes_atomic(&path, &serde_json::to_vec(&limits).unwrap_or_default());
    }
    let text = if pass {
        json
    } else {
        let part = |l: &Limit| {
            let name = if l.minutes == 300 { "5h" } else { "week" };
            format!("{name} {:.0}%", l.used)
        };
        limits.iter().map(part).collect::<Vec<_>>().join(" · ").into_bytes()
    };
    let _ = std::io::stdout().write_all(&text);
}

/// Cuándo los dijo por última vez (segundos Unix); 0, nunca.
pub fn limits_said_at() -> i64 {
    let at = std::fs::metadata(crate::paths::claude_limits_path())
        .and_then(|m| m.modified())
        .ok();
    at.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}

/// Los límites de Claude Code, de la última vez que los dijo.
pub fn saved_limits() -> Vec<Limit> {
    let text = std::fs::read(crate::paths::claude_limits_path()).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

/// Si esto es un hook que perdió sus argumentos: Cursor lanza los de Claude
/// Code sin ellos, y Notchi creería que lo abre el usuario. Se nota en que
/// llega un objeto JSON por la entrada, que al abrirlo de verdad no hay.
fn lost_hook() -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut start = [0u8; 16];
        let n = std::io::stdin().lock().read(&mut start).unwrap_or(0);
        let text = start[..n].strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&start[..n]);
        let _ = tx.send(text.trim_ascii_start().starts_with(b"{"));
    });
    // Una entrada abierta en la que nadie escribe no retrasa el arranque.
    rx.recv_timeout(Duration::from_millis(500)).unwrap_or(false)
}

/// Cuándo lanzó el ayudante este proceso (ms): el orden de los pasos, aunque
/// uno llegue antes que el anterior.
fn started_ms() -> u64 {
    let [mut born, mut a, mut b, mut c] = [FILETIME::default(); 4];
    // SAFETY: las cuatro viven durante la llamada, y el proceso es este.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut born, &mut a, &mut b, &mut c) }.is_err() {
        return 0;
    }
    (((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64) / 10_000
}

fn send(s: &Signal) {
    let text = s.encode();
    let data = COPYDATASTRUCT {
        dwData: TAG,
        cbData: text.len() as u32,
        lpData: text.as_ptr() as *mut core::ffi::c_void,
    };
    // SAFETY: `text` y `data` viven hasta que vuelve la llamada, y Windows
    // copia el texto al otro proceso.
    unsafe {
        let Ok(hwnd) = FindWindowW(HELPER_CLASS, PCWSTR::null()) else {
            return;
        };
        let lp = LPARAM(&data as *const COPYDATASTRUCT as isize);
        SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), lp, SMTO_ABORTIFHUNG, 1000, None);
    }
}

/// Un "ya terminé" de prueba de una herramienta del usuario, por el mismo
/// camino que los de verdad. En otro hilo: la ventana que lo recibe es la de
/// quien lo pide.
pub fn test(id: &str, folder: &str) {
    let Some(s) = Signal::from_event(id, "done", Some("test"), folder) else {
        return;
    };
    let spawned = std::thread::Builder::new().name("agent-test".into()).spawn(move || send(&s));
    if let Err(e) = spawned {
        pwarn!("agents: no thread for the test notice: {e}");
    }
}

/// La orden que una herramienta del usuario lanza al acabar, para PowerShell.
pub fn command_line(id: &str) -> String {
    let exe = crate::autostart::wanted_target().display().to_string();
    notchi_core::agent_hooks::event_command(&exe, id)
}

/// Si un `WM_COPYDATA` es de un ayudante.
pub fn is_ours(lp: LPARAM) -> bool {
    // SAFETY: como en `received`.
    unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }.is_some_and(|d| d.dwData == TAG)
}

/// El recado de un `WM_COPYDATA`, si se entiende.
pub fn received(lp: LPARAM) -> Option<Signal> {
    // SAFETY: WM_COPYDATA trae un COPYDATASTRUCT válido mientras dura el
    // mensaje; el texto se lee antes de volver.
    let bytes = unsafe {
        let data = (lp.0 as *const COPYDATASTRUCT).as_ref()?;
        if data.dwData != TAG || data.lpData.is_null() || data.cbData as usize > MESSAGE_MAX {
            return None;
        }
        std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize)
    };
    Signal::decode(bytes)
}

/// Los ayudantes que hay en este PC, como se vieron la última vez.
static FOUND: Mutex<Option<Links>> = Mutex::new(None);

/// Los que se enseñan en los ajustes: los que están en este PC.
pub fn found() -> Links {
    FOUND.lock().ok().and_then(|f| *f).unwrap_or_default()
}

/// Conecta o desconecta un ayudante (si `set` es Some), mira cómo está y lo
/// manda como `AppEvent::AgentLinks`, en un hilo propio. Sin `set`, los mira
/// todos.
pub fn report(sink: EventSink, set: Option<(Helper, bool)>) {
    let spawned = std::thread::Builder::new().name("agent-link".into()).spawn(move || {
        crate::services::background_thread();
        let is_on = |h| (h, current(h).is_some_and(|(_, text)| linked_exe(h, &text).is_some()));
        let mut problem = None;
        let on = match set {
            Some((h, on)) => {
                if let Err(p) = change(h, on) {
                    pwarn!("agents: {}'s settings were not changed ({p:?})", h.name());
                    problem = Some(p);
                }
                vec![is_on(h)]
            }
            None => {
                let mut here = Links::default();
                for h in Helper::ALL {
                    *here.at(h) = folder(h).is_some();
                    heal(h);
                }
                if let Ok(mut f) = FOUND.lock() {
                    *f = Some(here);
                }
                let on = Helper::ALL.map(is_on).to_vec();
                let had = crate::paths::notchi_settings_path().and_then(|p| std::fs::read_to_string(p).ok());
                let mut missing = notchi_core::agent_hooks::links_in(&had.unwrap_or_default());
                for &(h, linked) in &on {
                    *missing.at(h) &= here.get(h) && !linked;
                }
                if missing.any() {
                    sink.send(AppEvent::NotchiLinks(missing));
                }
                on
            }
        };
        sink.send(AppEvent::AgentLinks {
            on,
            problem,
            limits: reads_limits(),
        });
    });
    if let Err(e) = spawned {
        pwarn!("agents: no thread to look at the AI helpers on: {e}");
    }
}

fn reads_limits() -> bool {
    current(Helper::Claude).is_some_and(|(_, text)| status_exe(&text).is_some())
}

/// Se pone en la línea de estado de Claude Code, o la deja como estaba, y manda
/// cómo quedó.
pub fn set_limits(sink: EventSink, on: bool) {
    let spawned = std::thread::Builder::new().name("agent-link".into()).spawn(move || {
        let problem = change_status(on).err();
        if problem.is_some() {
            pwarn!("agents: Claude Code's status line was not changed");
        }
        let linked = current(Helper::Claude).is_some_and(|(_, text)| linked_exe(Helper::Claude, &text).is_some());
        sink.send(AppEvent::AgentLinks {
            on: vec![(Helper::Claude, linked)],
            problem,
            limits: reads_limits(),
        });
    });
    if let Err(e) = spawned {
        pwarn!("agents: no thread to change the status line on: {e}");
    }
}

fn change_status(on: bool) -> Result<(), NoticeKind> {
    let (path, text) = current(Helper::Claude).ok_or(NoticeKind::NotFound)?;
    if !on && status_exe(&text).is_none() {
        return Ok(());
    }
    // La lanza Git Bash o PowerShell: sin espacios ni barras invertidas.
    let exe = on.then(|| {
        let exe = crate::autostart::wanted_target().display().to_string();
        let exe = if exe.contains(' ') {
            other_name(&exe, GetShortPathNameW)
        } else {
            exe
        };
        exe.replace('\\', "/")
    });
    let new = rewrite_status(&text, exe.as_deref()).ok_or(NoticeKind::StatusLine)?;
    if on {
        keep_first(&path, &text);
    }
    save(&path, new)?;
    pinfo!("agents: Claude Code's limits {}", if on { "are read" } else { "are left alone" });
    Ok(())
}

/// La carpeta de un ayudante, si está en este PC.
pub fn folder(h: Helper) -> Option<PathBuf> {
    let (var, usual) = h.folder();
    let own = var.and_then(std::env::var_os).filter(|d| !d.is_empty()).map(PathBuf::from);
    own.or_else(|| std::env::var_os("USERPROFILE").map(|home| Path::new(&home).join(usual)))
        .filter(|d| d.is_dir())
}

/// Su archivo de hooks y lo que dice (vacío si aún no existe).
fn current(h: Helper) -> Option<(PathBuf, String)> {
    let path = folder(h)?.join(h.file());
    match std::fs::read_to_string(&path) {
        Ok(text) => Some((path, text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some((path, String::new())),
        Err(_) => None,
    }
}

fn change(h: Helper, on: bool) -> Result<(), NoticeKind> {
    if folder(h).is_none() {
        return if on { Err(NoticeKind::NotFound) } else { Ok(()) };
    }
    let (path, text) = current(h).ok_or(NoticeKind::Unreadable)?;
    let linked = linked_exe(h, &text).is_some();
    let limits = h == Helper::Claude && status_exe(&text).is_some();
    if !on && !linked && !limits {
        return Ok(());
    }
    let mut exe = on.then(|| crate::autostart::wanted_target().display().to_string());
    if h == Helper::Antigravity {
        // Lo lanza con `cmd` y no se sabe qué hace con las comillas: mejor un
        // camino que no las necesite.
        exe = exe.map(|e| if e.contains(' ') { other_name(&e, GetShortPathNameW) } else { e });
    }
    let mut new = rewrite(h, &text, exe.as_deref()).ok_or(NoticeKind::Unreadable)?;
    if !on && limits {
        // Desconectado, tampoco se queda en su línea de estado.
        new = rewrite_status(&new, None).ok_or(NoticeKind::Unreadable)?;
    }
    if on && !linked && h != Helper::Copilot {
        keep_first(&path, &text);
    }
    if !on && h != Helper::Claude && is_blank(&new) {
        // Solo tenía lo de Notchi.
        std::fs::remove_file(real(&path)).map_err(|_| NoticeKind::Unreadable)?;
    } else {
        save(&path, new)?;
    }
    pinfo!("agents: {} {}", h.name(), if on { "connected" } else { "disconnected" });
    Ok(())
}

/// Un enlace (ajustes en un repositorio propio) sigue siendo un enlace.
fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.into())
}

/// Guarda cómo estaba antes de la primera vez, por si acaso. En la carpeta de
/// hooks de Copilot no: leería también la copia.
fn keep_first(path: &Path, text: &str) {
    let real = real(path);
    let name = real.file_stem().unwrap_or_default().to_string_lossy();
    let keep = real.with_file_name(format!("{name}.before-brimsy.json"));
    if !is_blank(text) && !keep.exists() {
        let _ = std::fs::write(&keep, text);
    }
}

fn save(path: &Path, new: String) -> Result<(), NoticeKind> {
    let real = real(path);
    let name = real.file_stem().unwrap_or_default().to_string_lossy();
    let saved = {
        let tmp = real.with_file_name(format!(".{name}.brimsy.tmp"));
        let dir = real.parent().map_or(Ok(()), std::fs::create_dir_all);
        let saved = dir
            .and_then(|_| std::fs::write(&tmp, new))
            .and_then(|_| std::fs::rename(&tmp, &real));
        saved.inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    };
    saved.map_err(|_| NoticeKind::Unreadable)
}

/// `path` con sus nombres cortos (8.3) o largos, o tal cual si no tiene.
fn other_name(path: &str, get: unsafe fn(PCWSTR, Option<&mut [u16]>) -> u32) -> String {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let mut out = [0u16; 1024];
    // SAFETY: `wide` acaba en cero y vive durante la llamada; `out` lleva su
    // largo.
    let n = unsafe { get(PCWSTR(wide.as_ptr()), Some(&mut out)) } as usize;
    if n == 0 || n >= out.len() {
        return path.into();
    }
    String::from_utf16_lossy(&out[..n])
}

/// Conectado, pero a un Notchi que ya no está (otra versión, otra carpeta):
/// se apunta a este. Una compilación de desarrollo no se apropia del enlace
/// de otro Notchi que sí existe. Y si lo conectó una versión que miraba menos
/// momentos, se ponen los que faltan.
fn heal(h: Helper) {
    let Some((_, text)) = current(h) else { return };
    if h == Helper::Claude && status_exe(&text).is_some_and(|exe| !Path::new(&exe).is_file()) {
        let _ = change_status(true);
    }
    let Some(exe) = linked_exe(h, &text) else { return };
    if !Path::new(&exe).is_file() {
        let _ = change(h, true);
    } else if crate::addon::layout().is_addon() {
        // El lanzador, al día: es el que se lanza en cada paso.
        crate::autostart::wanted_target();
        if outdated(h, &text) {
            let _ = change(h, true);
        }
    }
}

/// Al desinstalar: fuera las entradas que apuntan dentro de `root`.
pub fn forget_inside(root: &Path) {
    for h in Helper::ALL {
        let limits = |text: &str| status_exe(text).filter(|_| h == Helper::Claude);
        let ours = current(h).and_then(|(_, text)| linked_exe(h, &text).or_else(|| limits(&text)));
        let ours = ours.map(|exe| exe.replace('/', "\\"));
        let ours = ours.map(|exe| other_name(&exe, GetLongPathNameW));
        if ours.is_some_and(|exe| notchi_core::addon::run_value_inside(&format!("\"{exe}\""), root)) {
            let _ = change(h, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_name_goes_back_to_the_long_one() {
        let dir = std::env::temp_dir().join(format!("brimsy short {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let long = other_name(&dir.display().to_string(), GetLongPathNameW);
        let short = other_name(&long, GetShortPathNameW);
        assert_eq!(other_name(&short, GetLongPathNameW), long);
        assert_eq!(other_name(r"C:\no such\file.exe", GetShortPathNameW), r"C:\no such\file.exe");
        std::fs::remove_dir(&dir).unwrap();
    }
}
