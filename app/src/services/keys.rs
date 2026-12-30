//! Bloq Mayús y la distribución de teclado (spec de avisos y HUDs, 6.4; D98).
//!
//! Un gancho `WH_KEYBOARD_LL` en su propio hilo, `notchi-keys`, que no hace
//! nada más: así una tecla nunca espera al hilo de UI (un frame pesado, un
//! menú abierto) y Windows no lo da por colgado. El gancho no guarda, no
//! cuenta y no anota ninguna tecla: mira si es Bloq Mayús o un modificador
//! que suelta (o el que aparta el notch), se lo dice a su hilo con un mensaje
//! y llama a `CallNextHookEx` al momento. Nunca se traga una tecla.
//!
//! El hilo lee el estado después (un temporizador de 40 ms deja que Windows
//! procese la pulsación) y manda `AppEvent::CapsLock` o
//! `AppEvent::Language`. Al arrancar manda los valores de ahora, que la app
//! guarda sin avisar.

use crate::events::{AppEvent, EventSink};
use notchi_core::sysnews::{klid_from_hkl, short_lang, KeyEdge, Klid, LayoutWatch};
use notchi_core::win_tap::WinTap;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SENGLISHLANGUAGENAME, LOCALE_SLOCALIZEDLANGUAGENAME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ,
};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, KillTimer,
    PostMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    WH_KEYBOARD_LL, WM_APP, WM_APPCOMMAND, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

/// Del gancho a su hilo: se pulsó Bloq Mayús / se soltó un modificador.
const WM_CAPS: u32 = WM_APP + 20;
const WM_LANG: u32 = WM_APP + 21;
/// Del gancho a su hilo: se pulsó un modificador; mirar la distribución de
/// ahora, antes del posible cambio (si cambió por otra vía, como la barra de
/// tareas, también es noticia).
const WM_LANG_BEFORE: u32 = WM_APP + 22;
/// Del gancho a su hilo: la tecla que aparta el notch, pulsada (1) o no.
const WM_ASIDE: u32 = WM_APP + 23;
/// Del gancho a su hilo: un toque de la tecla de Windows.
const WM_WIN: u32 = WM_APP + 24;
/// Del gancho a su hilo: Escape, si se espera.
const WM_ESCAPE: u32 = WM_APP + 25;
/// Si Escape cierra algo del notch, que no tiene el teclado: solo mientras se
/// ve la visita guiada. La tecla sigue su camino igual.
static WANT_ESCAPE: AtomicBool = AtomicBool::new(false);
/// Si la tecla de Windows abre el Inicio del notch.
static TAKE_WIN: AtomicBool = AtomicBool::new(false);
/// Si las teclas multimedia se le pasan a Spotify (aunque no tenga el foco),
/// como hacía el ayudante SpotifyMediaKeys.
static MEDIA_KEYS: AtomicBool = AtomicBool::new(false);
/// Las teclas multimedia que se cogieron al pulsarlas, para soltarlas igual.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);
/// Las teclas que apartan el notch (`VK_SHIFT`…), 0 si no hay.
static ASIDE: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
/// El tiempo que se deja a Windows para procesar la pulsación.
const SETTLE_MS: u32 = 40;
/// `LOCALE_SISO639LANGNAME2` ("spa", "eng"); windows 0.58 no lo exporta.
const LOCALE_SISO639LANGNAME2: u32 = 0x67;

thread_local! {
    /// El estado del hilo de teclas (solo lo toca ese hilo).
    static KEYS: RefCell<Keys> = RefCell::new(Keys::default());
}

#[derive(Default)]
struct Keys {
    tid: u32,
    caps: KeyEdge,
    caps_timer: usize,
    lang_timer: usize,
    layout: LayoutWatch,
    aside: bool,
    win: WinTap,
}

/// Las teclas que apartan el notch, según los ajustes.
/// Las teclas multimedia van a Spotify aunque no tenga el foco: se le manda
/// el mismo `WM_APPCOMMAND` que le mandaría Windows. Sin Spotify abierto,
/// la tecla sigue su camino.
pub fn set_media_keys(on: bool) {
    MEDIA_KEYS.store(on, Ordering::Relaxed);
    if !on {
        SWALLOWED.store(0, Ordering::Relaxed);
    }
}

/// El `APPCOMMAND` de Windows para una tecla multimedia (0xB0–0xB3), si lo es.
fn media_command(vk: u32) -> Option<usize> {
    match vk {
        0xB0 => Some(11), // siguiente
        0xB1 => Some(12), // anterior
        0xB2 => Some(13), // parar
        0xB3 => Some(14), // reproducir / pausa
        _ => None,
    }
}

/// La ventana de Spotify: la del navegador interno (`Chrome_WidgetWin_1`), o
/// la primera suya si aún no la hay.
fn spotify_window() -> Option<HWND> {
    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snap, &mut e).is_ok();
            while more {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("Spotify.exe") {
                    pids.push(e.th32ProcessID);
                }
                more = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = CloseHandle(snap);
        }
    }
    if pids.is_empty() {
        return None;
    }
    struct Find {
        pids: Vec<u32>,
        widget: isize,
        fallback: isize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp.0 as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !f.pids.contains(&pid) {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if String::from_utf16_lossy(&cls[..n.max(0) as usize]) == "Chrome_WidgetWin_1" {
            f.widget = hwnd.0 as isize;
            return BOOL(0);
        }
        if f.fallback == 0 {
            f.fallback = hwnd.0 as isize;
        }
        BOOL(1)
    }
    let mut f = Find {
        pids,
        widget: 0,
        fallback: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut f as *mut Find as isize));
    }
    let h = if f.widget != 0 { f.widget } else { f.fallback };
    (h != 0).then_some(HWND(h as *mut core::ffi::c_void))
}
pub fn set_aside_keys(mut keys: impl Iterator<Item = i32>) {
    for slot in &ASIDE {
        slot.store(keys.next().unwrap_or(0), Ordering::Relaxed);
    }
}

/// Si se quiere saber de Escape (`AppEvent::Escape`).
pub fn want_escape(on: bool) {
    WANT_ESCAPE.store(on, Ordering::Relaxed);
}

pub fn take_win_key(on: bool) {
    TAKE_WIN.store(on, Ordering::Relaxed);
}

/// Mira si termina un toque de la tecla de Windows y, si es del notch, lo dice
/// y deja cerrado el Inicio de Windows. La tecla pasa siempre: para Windows no
/// fue un toque porque entre pulsarla y soltarla hubo otra, una que ningún
/// teclado tiene. Portado de Rusty Files (MIT, de gelenmedya).
fn win_key(key: &KBDLLHOOKSTRUCT, down: bool) {
    const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    // Lo que manda un programa no es un dedo (tampoco la tecla de arriba).
    if key.flags.0 & LLKHF_INJECTED.0 != 0 {
        return;
    }
    let held = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0 as i32) } < 0;
    let modifier = down && [VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().any(held);
    let (tap, tid) = KEYS.with(|k| {
        let mut k = k.borrow_mut();
        (k.win.key(key.vkCode, down, modifier, key.time), k.tid)
    });
    if !tap || !TAKE_WIN.load(Ordering::Relaxed) {
        return;
    }
    let press = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: NO_KEY,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    unsafe {
        SendInput(
            &[press(KEYBD_EVENT_FLAGS(0)), press(KEYEVENTF_KEYUP)],
            std::mem::size_of::<INPUT>() as i32,
        );
        let _ = PostThreadMessageW(tid, WM_WIN, WPARAM(0), LPARAM(0));
    }
}

fn is_aside_key(vk: u32) -> bool {
    let set = |k: &AtomicI32| k.load(Ordering::Relaxed);
    ASIDE.iter().any(|k| set(k) != 0 && notchi_core::step_aside::same_key(vk, set(k)))
}

pub struct KeysService {
    tid: u32,
    thread: Option<JoinHandle<()>>,
}

impl KeysService {
    pub fn start(sink: EventSink) -> windows::core::Result<Self> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("notchi-keys".into())
            .spawn(move || run(sink, ready_tx))
            .map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, format!("keys thread: {e}")))?;
        match ready_rx.recv() {
            Ok(Ok(tid)) => Ok(Self { tid, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "keys thread died")),
        }
    }
}

impl Drop for KeysService {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(sink: EventSink, ready: mpsc::Sender<windows::core::Result<u32>>) {
    let tid = unsafe { GetCurrentThreadId() };
    // El hilo apenas trabaja, pero cada tecla del sistema lo espera: con la
    // CPU llena (un juego), no debe quedarse sin turno ni pasarse del
    // `LowLevelHooksTimeout`, o Windows quita el gancho sin avisar (D98).
    if let Err(e) = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) } {
        crate::pwarn!("keys: could not raise the hook thread priority ({e})");
    }
    let hook = unsafe {
        let hmod = GetModuleHandleW(None).unwrap_or_default();
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), hmod, 0)
    };
    let hook = match hook {
        Ok(h) => h,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    KEYS.with(|k| k.borrow_mut().tid = tid);
    let _ = ready.send(Ok(tid));
    // Los valores de ahora: la app los guarda sin avisar.
    sink.send(AppEvent::CapsLock(caps_on()));
    if let Some((hwnd, hkl)) = foreground_layout() {
        KEYS.with(|k| k.borrow_mut().layout.update(hwnd, hkl));
        if let Some((short, layout)) = layout_names(hkl) {
            sink.send(AppEvent::Language { short, layout });
        }
    }
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.as_bool() {
        match msg.message {
            WM_CAPS => KEYS.with(|k| {
                let mut k = k.borrow_mut();
                let t = k.caps_timer;
                k.caps_timer = unsafe { SetTimer(HWND::default(), t, SETTLE_MS, None) };
            }),
            WM_LANG => KEYS.with(|k| {
                let mut k = k.borrow_mut();
                let t = k.lang_timer;
                k.lang_timer = unsafe { SetTimer(HWND::default(), t, SETTLE_MS * 4, None) };
            }),
            WM_LANG_BEFORE => lang_check(&sink),
            WM_WIN => sink.send(AppEvent::WinKey),
            WM_ESCAPE => sink.send(AppEvent::Escape),
            WM_ASIDE => sink.send(AppEvent::AsideKey(msg.wParam.0 != 0)),
            WM_TIMER => {
                let id = msg.wParam.0;
                let (caps, lang) = KEYS.with(|k| {
                    let k = k.borrow();
                    (id == k.caps_timer, id == k.lang_timer)
                });
                unsafe {
                    let _ = KillTimer(HWND::default(), id);
                }
                if caps {
                    KEYS.with(|k| k.borrow_mut().caps_timer = 0);
                    sink.send(AppEvent::CapsLock(caps_on()));
                } else if lang {
                    KEYS.with(|k| k.borrow_mut().lang_timer = 0);
                    lang_check(&sink);
                }
            }
            _ => unsafe {
                DispatchMessageW(&msg);
            },
        }
    }
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }
}

/// El gancho: mira la tecla, avisa a su hilo y la deja pasar. Nada más.
unsafe extern "system" fn on_key(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: con HC_ACTION, lParam apunta a un KBDLLHOOKSTRUCT válido
        // mientras dura la llamada.
        let key = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let vk = key.vkCode;
        let down = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(wp.0 as u32, WM_KEYUP | WM_SYSKEYUP);
        if down || up {
            win_key(key, down);
        }
        // Teclas multimedia: con Spotify abierto se le pasan a él y no siguen
        // (si no, la misma pulsación haría dos cosas).
        if down && (0xB0..=0xB3).contains(&vk) && MEDIA_KEYS.load(Ordering::Relaxed) {
            if let (Some(cmd), Some(h)) = (media_command(vk), spotify_window()) {
                unsafe {
                    let _ = PostMessageW(h, WM_APPCOMMAND, WPARAM(h.0 as usize), LPARAM((cmd as isize) << 16));
                }
                SWALLOWED.fetch_or(1 << (vk - 0xB0), Ordering::Relaxed);
                return LRESULT(1);
            }
        }
        if up && (0xB0..=0xB3).contains(&vk) {
            let bit = 1 << (vk - 0xB0);
            if SWALLOWED.fetch_and(!bit, Ordering::Relaxed) & bit != 0 {
                return LRESULT(1);
            }
        }
        if (down || up) && is_aside_key(vk) {
            // Solo los cambios: pulsada, Windows la repite.
            KEYS.with(|k| {
                let mut k = k.borrow_mut();
                if std::mem::replace(&mut k.aside, down) != down {
                    let _ = unsafe { PostThreadMessageW(k.tid, WM_ASIDE, WPARAM(down as usize), LPARAM(0)) };
                }
            });
        }
        if vk == VK_ESCAPE.0 as u32 && down && WANT_ESCAPE.load(Ordering::Relaxed) {
            KEYS.with(|k| {
                let _ = unsafe { PostThreadMessageW(k.borrow().tid, WM_ESCAPE, WPARAM(0), LPARAM(0)) };
            });
        }
        if vk == VK_CAPITAL.0 as u32 && (down || up) {
            KEYS.with(|k| {
                let mut k = k.borrow_mut();
                if k.caps.press(down) {
                    let _ = unsafe { PostThreadMessageW(k.tid, WM_CAPS, WPARAM(0), LPARAM(0)) };
                }
            });
        } else if (up || down) && is_switch_key(vk) {
            let msg = if up { WM_LANG } else { WM_LANG_BEFORE };
            KEYS.with(|k| {
                let _ = unsafe { PostThreadMessageW(k.borrow().tid, msg, WPARAM(0), LPARAM(0)) };
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Mira la distribución de la ventana en primer plano y, si cambió dentro
/// de la misma ventana, la manda.
fn lang_check(sink: &EventSink) {
    if let Some((hwnd, hkl)) = foreground_layout() {
        let news = KEYS.with(|k| k.borrow_mut().layout.update(hwnd, hkl));
        if let Some((short, layout)) = news.then(|| layout_names(hkl)).flatten() {
            sink.send(AppEvent::Language { short, layout });
        }
    }
}

/// Las teclas que, al soltarlas, pueden haber cambiado la distribución
/// (Alt+Mayús, Ctrl+Mayús, Win+Espacio).
fn is_switch_key(vk: u32) -> bool {
    [
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LMENU,
        VK_RMENU,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_LWIN,
        VK_RWIN,
        VK_SPACE,
    ]
    .iter()
    .any(|k| k.0 as u32 == vk)
}

fn caps_on() -> bool {
    let state = unsafe { GetKeyState(VK_CAPITAL.0 as i32) };
    state & 1 != 0
}

/// La ventana en primer plano y la distribución de su hilo.
fn foreground_layout() -> Option<(isize, u64)> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let hkl = unsafe { GetKeyboardLayout(tid) };
    Some((hwnd.0 as isize, hkl.0 as usize as u64))
}

/// "SPA" y el nombre de la distribución ("Spanish", "Latin American").
fn layout_names(hkl: u64) -> Option<(String, String)> {
    let lang = (hkl & 0xFFFF) as u32;
    let mut name = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(lang, Some(&mut name), 0) };
    if n <= 1 {
        return None;
    }
    let locale = PCWSTR(name.as_ptr());
    let info = |kind: u32| -> Option<String> {
        let mut buf = [0u16; 128];
        let n = unsafe { GetLocaleInfoEx(locale, kind, Some(&mut buf)) };
        (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
    };
    let short = short_lang(&info(LOCALE_SISO639LANGNAME2)?);
    // La subclave se busca una vez y sirve para los dos nombres.
    let key = layout_key(klid_from_hkl(hkl));
    let layout = pick_layout_name(
        key.as_deref().and_then(layout_display_name),
        info(LOCALE_SLOCALIZEDLANGUAGENAME),
        key.as_deref()
            .and_then(|k| reg_string(k, "Layout Text"))
            .or_else(|| info(LOCALE_SENGLISHLANGUAGENAME)),
    )?;
    Some((short, layout))
}

const LAYOUTS: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";

/// La subclave de la distribución en el registro.
fn layout_key(klid: Klid) -> Option<String> {
    let key = match klid {
        Klid::Direct(k) => k,
        Klid::LayoutId(id) => find_layout_id(id)?,
    };
    Some(format!("{LAYOUTS}\\{key}"))
}

/// `Layout Display Name` (`@%SystemRoot%\system32\input.dll,-5030`), que
/// Windows resuelve en su idioma: "Español" (D111). `Layout Text` está
/// siempre en inglés.
fn layout_display_name(key: &str) -> Option<String> {
    let raw = reg_string(key, "Layout Display Name")?;
    let mut buf = [0u16; 128];
    unsafe { SHLoadIndirectString(&HSTRING::from(raw.as_str()), &mut buf, None) }.ok()?;
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// La subclave cuyo `Layout Id` vale `id` ("0002").
fn find_layout_id(id: u16) -> Option<String> {
    let want = format!("{id:04x}");
    let mut root = HKEY::default();
    unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(LAYOUTS), 0, KEY_READ, &mut root) }
        .ok()
        .ok()?;
    let mut found = None;
    for i in 0.. {
        let mut buf = [0u16; 16];
        let mut len = buf.len() as u32;
        let r = unsafe {
            RegEnumKeyExW(
                root,
                i,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
        };
        if r.is_err() {
            break;
        }
        let sub = String::from_utf16_lossy(&buf[..len as usize]);
        if reg_string(&format!("{LAYOUTS}\\{sub}"), "Layout Id").is_some_and(|v| v.eq_ignore_ascii_case(&want)) {
            found = Some(sub);
            break;
        }
    }
    unsafe {
        let _ = RegCloseKey(root);
    }
    found
}

fn reg_string(path: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 128];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(path),
            &HSTRING::from(value),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let n = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n])).filter(|s| !s.is_empty())
}

/// El nombre de la distribución que se enseña: el de Windows en su idioma
/// ("Español"); si no lo da, el del idioma en el de Windows; y si tampoco,
/// el `Layout Text` del registro, que siempre está en inglés.
fn pick_layout_name(display: Option<String>, language: Option<String>, layout_text: Option<String>) -> Option<String> {
    [display, language, layout_text]
        .into_iter()
        .flatten()
        .find(|s| !s.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_keys_map_to_appcommands() {
        assert_eq!(media_command(0xB0), Some(11), "siguiente");
        assert_eq!(media_command(0xB1), Some(12), "anterior");
        assert_eq!(media_command(0xB2), Some(13), "parar");
        assert_eq!(media_command(0xB3), Some(14), "reproducir / pausa");
        assert_eq!(media_command(0xB4), None);
    }

    #[test]
    fn the_windows_name_wins_over_the_english_one() {
        let s = |x: &str| Some(x.to_string());
        assert_eq!(pick_layout_name(s("Español"), s("español"), s("Spanish")), s("Español"));
        assert_eq!(pick_layout_name(None, s("español (España)"), s("Spanish")), s("español (España)"));
        assert_eq!(pick_layout_name(None, None, s("Spanish")), s("Spanish"));
        assert_eq!(
            pick_layout_name(Some(String::new()), None, s("Spanish")),
            s("Spanish"),
            "vacío no cuenta"
        );
    }
}
