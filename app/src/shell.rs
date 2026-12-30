//! Abrir archivos y carpetas del Shelf con su programa (spec del Shelf 6.3,
//! D84), y traer al frente la ventana de lo que suena (D159, al final).
//!
//! `ShellExecuteW` nunca corre en el hilo de UI: un controlador del Shell
//! puede montar ahí un bucle modal que se trague los mensajes del notch, y
//! una ruta UNC puede bloquear muchos segundos mientras la red agota el
//! plazo. Cada llamada va en un hilo `notchi-shell` corto (un STA). Solo se
//! abren rutas absolutas (`C:\…` o `\\servidor\recurso\…`); nada de
//! `ms-settings:`, `http:` ni nombres relativos que se buscarían en `PATH`.
//! El log no lleva rutas.

use notchi_core::nowplaying::{pick_window, WindowInfo};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY};
use windows::Win32::UI::Shell::{
    Common::ITEMIDLIST, ILClone, ILCreateFromPathW, ILFindLastID, ILFree, ILRemoveLastID, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow, GetLastActivePopup, GetWindow,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SetForegroundWindow, SetWindowPos, ShowWindowAsync, ASFW_ANY, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, HWND_NOTOPMOST, HWND_TOPMOST,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_RESTORE, SW_SHOWNORMAL, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// Llamadas al Shell a la vez. Las que se quedan colgadas en un recurso de
/// red que no responde ocupan una cada una; pasado esto, se rechazan las
/// nuevas en vez de amontonar hilos.
const MAX_IN_FLIGHT: usize = 8;
/// La ruta más larga que se acepta (el límite de las rutas extendidas).
const MAX_PATH_CHARS: usize = 32_767;

static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);

/// Si `path` es una ruta absoluta que se puede dar al Shell: una unidad con
/// su separador (`C:\`) o una UNC con servidor y recurso.
fn openable(path: &str) -> bool {
    if path.is_empty() || path.chars().count() > MAX_PATH_CHARS {
        return false;
    }
    let b = path.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        return true;
    }
    if let Some(rest) = path.strip_prefix(r"\\") {
        let mut parts = rest.split('\\');
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        return !server.is_empty() && !share.is_empty() && !server.starts_with('?') && !server.starts_with('.');
    }
    false
}

/// Las páginas y herramientas de Windows que abren los paneles y los menús de
/// la fila; ninguna otra dirección.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uri {
    Network,
    /// La lista de redes de Windows, que es quien pide las contraseñas.
    Networks,
    /// La Wi-Fi en la Configuración, con las propiedades de la red en la que se
    /// está; y las redes guardadas, cada una con las suyas.
    Wifi,
    SavedNetworks,
    Sound,
    Power,
    NotificationAccess,
    Location,
    /// La página donde una red de hotel o de tren pide entrar: Windows la
    /// encuentra pidiendo esta, sin cifrar a propósito.
    SignIn,
    Apps,
    TaskManager,
    Settings,
    Terminal,
    Files,
    Run,
    DeviceManager,
    Disks,
    About,
    Update,
    Bluetooth,
    Vpn,
    Mixer,
    SoundPanel,
    MicAccess,
    BatteryUsage,
    /// El informe de la batería: lo escribe Windows en el momento.
    BatteryReport,
    Display,
    PowerPlans,
    Security,
    DateTime,
    Region,
    Notices,
    Focus,
    /// Buscar una pantalla sin cable: Windows no deja hacerlo a otros.
    Cast,
    Snip,
}

pub fn open_uri(page: Uri) {
    let open = move || unsafe {
        let none = PCWSTR::null();
        let mut report = HSTRING::new();
        if page == Uri::BatteryReport {
            let to = crate::paths::battery_report_path();
            if let Err(e) = crate::services::panels::power::write_report(&to, false) {
                return crate::pwarn!("shell: no battery report: {e}");
            }
            report = HSTRING::from(to.as_path());
        }
        let (uri, args) = match page {
            Uri::BatteryReport => (PCWSTR(report.as_ptr()), none),
            Uri::Network => (w!("ms-settings:network"), none),
            Uri::Networks => (w!("ms-availablenetworks:"), none),
            Uri::Wifi => (w!("ms-settings:network-wifi"), none),
            Uri::SavedNetworks => (w!("ms-settings:network-wifisettings"), none),
            Uri::Sound => (w!("ms-settings:sound"), none),
            Uri::Power => (w!("ms-settings:powersleep"), none),
            Uri::NotificationAccess => (w!("ms-settings:privacy-notifications"), none),
            Uri::Location => (w!("ms-settings:privacy-location"), none),
            Uri::SignIn => (w!("http://www.msftconnecttest.com/redirect"), none),
            Uri::Apps => (w!("ms-settings:appsfeatures"), none),
            Uri::TaskManager => (w!("taskmgr.exe"), none),
            Uri::Settings => (w!("ms-settings:"), none),
            Uri::Terminal => (w!("wt.exe"), none),
            Uri::Files => (w!("explorer.exe"), none),
            // La ventana "Ejecutar", por su número en el Shell.
            Uri::Run => (w!("explorer.exe"), w!("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}")),
            Uri::DeviceManager => (w!("devmgmt.msc"), none),
            Uri::Disks => (w!("diskmgmt.msc"), none),
            Uri::About => (w!("ms-settings:about"), none),
            Uri::Update => (w!("ms-settings:windowsupdate"), none),
            Uri::Bluetooth => (w!("ms-settings:bluetooth"), none),
            Uri::Vpn => (w!("ms-settings:network-vpn"), none),
            Uri::Mixer => (w!("ms-settings:apps-volume"), none),
            Uri::SoundPanel => (w!("control.exe"), w!("mmsys.cpl")),
            Uri::MicAccess => (w!("ms-settings:privacy-microphone"), none),
            Uri::BatteryUsage => (w!("ms-settings:batterysaver-usagedetails"), none),
            Uri::Display => (w!("ms-settings:display"), none),
            Uri::PowerPlans => (w!("control.exe"), w!("powercfg.cpl")),
            Uri::Security => (w!("windowsdefender:"), none),
            Uri::DateTime => (w!("ms-settings:dateandtime"), none),
            Uri::Region => (w!("ms-settings:regionlanguage"), none),
            Uri::Notices => (w!("ms-settings:notifications"), none),
            Uri::Focus => (w!("ms-settings:quiethours"), none),
            Uri::Cast => (w!("ms-settings-connectabledevices:devicediscovery"), none),
            Uri::Snip => (w!("ms-screenclip:"), none),
        };
        if page == Uri::Snip {
            // El notch se cierra antes: si no, saldría abierto en el recorte.
            std::thread::sleep(std::time::Duration::from_millis(450));
        }
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let r = ShellExecuteW(None, w!("open"), uri, args, None, SW_SHOWNORMAL);
        if (r.0 as isize) <= 32 {
            crate::pwarn!("shell: Windows did not open {page:?} ({})", r.0 as isize);
        }
        if com {
            CoUninitialize();
        }
        if (r.0 as isize) > 32 && uri.to_string().is_ok_and(|u| u.starts_with("ms-settings:")) {
            app_to_front(WINDOWS_SETTINGS);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-shell".into()).spawn(open) {
        crate::pwarn!("shell: no thread: {e}");
    }
}

/// Abre la conversación de un ayudante en su app: `link` sale de
/// `agent::talk_link`, que solo deja pasar las suyas. No se apunta cuál.
pub fn open_link(link: String) {
    // Ya, y no en el hilo: Windows solo lo deja mientras el clic es lo último
    // que pasó.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let open = move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let r = ShellExecuteW(None, w!("open"), &HSTRING::from(link), None, None, SW_SHOWNORMAL);
        match r.0 as isize {
            ..=32 => crate::pwarn!("shell: the conversation did not open ({})", r.0 as isize),
            _ => crate::pinfo!("shell: conversation opened"),
        }
        if com {
            CoUninitialize();
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-shell".into()).spawn(open) {
        crate::pwarn!("shell: no thread: {e}");
    }
}

/// La app Configuración de Windows.
const WINDOWS_SETTINGS: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
/// Lo que se espera a que salga: con el disco ocupado tarda varios segundos.
const SETTINGS_WAIT: Duration = Duration::from_secs(8);
const SETTINGS_LOOK: Duration = Duration::from_millis(150);

/// Pone delante la app `id`, a la que se acaba de llamar. Configuración, por
/// ejemplo, si ya estaba abierta, cambia de página donde esté: detrás de
/// otras ventanas parece que el botón no hizo nada. Se espera a que salga y se
/// pone delante. Si mientras tanto alguien pasa a otra ventana, se deja ahí.
pub fn app_to_front(id: &str) {
    let before = unsafe { GetForegroundWindow() };
    let since = Instant::now();
    while since.elapsed() < SETTINGS_WAIT {
        std::thread::sleep(SETTINGS_LOOK);
        let windows = desktop_windows();
        let shown = windows
            .iter()
            .find(|w| !w.aside && w.info.app_id.eq_ignore_ascii_case(id))
            .map(|w| w.hwnd);
        let front = unsafe { GetForegroundWindow() };
        if shown == Some(front) {
            return;
        }
        if front != before && !front.is_invalid() {
            return;
        }
        if let Some(hwnd) = shown {
            if !bring(hwnd) {
                raise(hwnd);
            }
            return;
        }
    }
    crate::pwarn!("shell: the app did not show up");
}

/// Encima de las demás sin darle el teclado, para cuando Windows no deja
/// cambiar la ventana de delante.
fn raise(hwnd: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
    }
}

/// Abre un archivo o una carpeta con su programa, sin esperar.
pub fn open(path: &str) {
    // Una app de la carpeta "Aplicaciones" (`shell:AppsFolder\id`, D131) no
    // es una ruta, pero el Shell la abre igual; nada más fuera de las rutas.
    let shell_app = notchi_core::shell_app::is_shell_app(path);
    if !openable(path) && !shell_app {
        crate::pwarn!("shell: open refused (not an absolute path)");
        return;
    }
    if IN_FLIGHT.fetch_add(1, Ordering::SeqCst) >= MAX_IN_FLIGHT {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        crate::pwarn!("shell: open refused ({MAX_IN_FLIGHT} calls still running)");
        return;
    }
    let target = path.to_string();
    let spawned = std::thread::Builder::new().name("notchi-shell".into()).spawn(move || {
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            if !shell_app && std::fs::metadata(&target).is_err() {
                crate::pwarn!("shell: open refused (not found)");
            } else {
                // El clic fue en el notch, que nunca se activa: sin esto, lo
                // que se abre podría quedar detrás de la ventana de delante.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let r = ShellExecuteW(None, w!("open"), &HSTRING::from(target.as_str()), None, None, SW_SHOWNORMAL);
                if (r.0 as isize) <= 32 {
                    crate::pwarn!("shelf: open failed ({})", r.0 as isize);
                }
            }
            if com {
                CoUninitialize();
            }
        }
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    });
    if let Err(e) = spawned {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        crate::pwarn!("shell: open thread failed to start: {e}");
    }
}

/// Abre la carpeta de la primera con todas las suyas marcadas, sin esperar.
pub fn show_in_folder(paths: Vec<String>) {
    if paths.is_empty() || !paths.iter().all(|p| openable(p)) {
        crate::pwarn!("shell: show refused (not an absolute path)");
        return;
    }
    if IN_FLIGHT.fetch_add(1, Ordering::SeqCst) >= MAX_IN_FLIGHT {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        crate::pwarn!("shell: show refused ({MAX_IN_FLIGHT} calls still running)");
        return;
    }
    let spawned = std::thread::Builder::new().name("notchi-shell".into()).spawn(move || {
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            if let Err(e) = select_in_folder(&notchi_core::shelf::beside_first(&paths)) {
                crate::pwarn!("shelf: show in folder failed ({:#010x})", e.code().0);
            }
            if com {
                CoUninitialize();
            }
        }
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    });
    if let Err(e) = spawned {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
        crate::pwarn!("shell: show thread failed to start: {e}");
    }
}

/// Todas de la misma carpeta. Las que ya no estén se quedan fuera.
unsafe fn select_in_folder(paths: &[&str]) -> windows::core::Result<()> {
    /// Un sitio del Shell, que se libera al soltarse.
    struct Place(*mut ITEMIDLIST);
    impl Drop for Place {
        fn drop(&mut self) {
            unsafe { ILFree(Some(self.0)) }
        }
    }
    let place = |p: &str| {
        let id = unsafe { ILCreateFromPathW(&HSTRING::from(p)) };
        (!id.is_null()).then_some(Place(id))
    };
    let items: Vec<Place> = paths.iter().filter_map(|p| place(p)).collect();
    let Some(folder) = items.first().map(|p| Place(ILClone(p.0))) else {
        return Err(windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.to_hresult().into());
    };
    if folder.0.is_null() || !ILRemoveLastID(Some(folder.0)).as_bool() {
        return Err(windows::Win32::Foundation::E_FAIL.into());
    }
    let names: Vec<*const ITEMIDLIST> = items.iter().map(|p| ILFindLastID(p.0) as *const _).collect();
    SHOpenFolderAndSelectItems(folder.0, Some(&names), 0)
}

/// `System.AppUserModel.ID`: la app a la que pertenece una ventana.
const PKEY_APP_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

/// Trae al frente la ventana de la app `app_id` que reproduce `media_title`
/// (D159). Recorre las ventanas solo aquí, al pulsar el botón, y en el hilo de
/// UI: Windows deja cambiar la ventana de delante a quien recibió el clic. Al
/// log no va ningún título. Con `or_open`, si no tiene ninguna (Spotify
/// guardado junto al reloj) se abre la app.
pub fn show_media_window(app_id: &str, media_title: &str, or_open: bool) {
    if !show_window(app_id, media_title) && or_open && !app_id.is_empty() {
        open(&notchi_core::shell_app::key(app_id));
    }
}

/// Trae al frente la ventana de arriba de esa app y, si no tiene ninguna, la
/// abre: un aviso de un programa abierto no abre otro.
pub fn show_or_open(app_id: &str) {
    if !show_window(app_id, "") {
        open(&notchi_core::shell_app::key(app_id));
    }
}

/// Lo mismo, de un programa por su `.exe`. Los de Windows no se abren: uno como
/// `rundll32` a solas no hace nada.
pub fn show_or_start(exe: &str) {
    let of_windows = std::env::var("SystemRoot").is_ok_and(|w| exe.get(..w.len()).is_some_and(|p| p.eq_ignore_ascii_case(&w)));
    if !show_window(exe, "") && !of_windows {
        open(exe);
    }
}

/// Si había una ventana que traer.
fn show_window(app_id: &str, title: &str) -> bool {
    let mut windows = desktop_windows();
    // Detrás, las que no se ven aquí (otro escritorio, una app suspendida) y
    // las fijadas encima (imagen en imagen): solo si no hay otra mejor.
    windows.sort_by_key(|w| w.aside);
    let infos: Vec<WindowInfo> = windows.iter().map(|w| w.info.clone()).collect();
    let Some(i) = pick_window(&infos, app_id, title) else {
        crate::pinfo!("shell: no window of that app");
        return false;
    };
    bring(windows[i].hwnd);
    true
}

/// Si Windows la puso delante.
fn bring(root: HWND) -> bool {
    let shown = unsafe {
        if IsIconic(root).as_bool() {
            // Sin esperar: la ventana de otro programa puede estar colgada.
            let _ = ShowWindowAsync(root, SW_RESTORE);
        }
        // Con un diálogo abierto, la que atiende es la del diálogo.
        let popup = GetLastActivePopup(root);
        let target = if IsWindowVisible(popup).as_bool() { popup } else { root };
        SetForegroundWindow(target).as_bool()
    };
    if shown {
        crate::pinfo!("shell: window shown");
    } else {
        crate::pwarn!("shell: Windows did not let the window come to the front");
    }
    shown
}

/// Trae al frente la ventana en la que trabaja un ayudante: la que dijo él
/// (`window_of_parents`) o, si ya no está, una de su app (`exe`, sin `.exe`).
pub fn show_agent_window(window: i64, exe: Option<&str>) -> bool {
    if still_there(window) {
        bring(HWND(window as *mut core::ffi::c_void));
        return true;
    }
    exe.is_some_and(|exe| show_window(exe, ""))
}

/// Si la ventana que dijo un ayudante sigue abierta. No espera a su programa.
pub fn still_there(window: i64) -> bool {
    let told = HWND(window as *mut core::ffi::c_void);
    window != 0 && unsafe { IsWindow(told).as_bool() && IsWindowVisible(told).as_bool() }
}

/// Si esa ventana es de la app del paquete `package`, y no una terminal con el
/// mismo ayudante dentro.
pub fn is_app_window(window: i64, package: &str) -> bool {
    let mut pid = 0;
    if still_there(window) {
        unsafe { GetWindowThreadProcessId(HWND(window as *mut core::ffi::c_void), Some(&mut pid)) };
    }
    let id = (pid != 0).then(|| process_identity(pid)).flatten().and_then(|(_, id)| id);
    id.is_some_and(|id| id.starts_with(package))
}

/// Cuáles de esos programas (`exe`, sin `.exe`) tienen una ventana que traer.
/// Recorre el escritorio entero: fuera del hilo de la ventana.
pub fn with_a_window(exes: &[&str]) -> Vec<bool> {
    let infos: Vec<WindowInfo> = desktop_windows().into_iter().map(|w| w.info).collect();
    exes.iter().map(|exe| pick_window(&infos, exe, "").is_some()).collect()
}

/// Más padres no tiene un programa lanzado desde una terminal o una app.
const PARENTS_MAX: usize = 16;

/// La ventana en la que vive quien lanzó este proceso: se sube de padre en padre
/// (el ayudante, su consola, su app) hasta uno que tenga ventana. 0 si ninguno.
pub fn window_of_parents() -> i64 {
    let Some(programs) = programs() else { return 0 };
    let windows = windows_by_process();
    let mut pid = unsafe { GetCurrentProcessId() };
    let mut born = started(pid);
    for _ in 0..PARENTS_MAX {
        let Some((parent, _)) = programs.get(&pid) else { break };
        let Some((_, name)) = programs.get(parent) else { break };
        let its = started(*parent);
        // El número de un padre que ya no está puede ser ahora de otro; y todo
        // cuelga del Explorador, cuyas ventanas no son de nadie de aquí.
        if its > born || name.eq_ignore_ascii_case("explorer.exe") {
            break;
        }
        if let Some((_, w)) = windows.iter().find(|(p, _)| p == parent) {
            return w.0 as i64;
        }
        (pid, born) = (*parent, its);
    }
    0
}

/// Cada proceso, con su padre y su `.exe`.
fn programs() -> Option<HashMap<u32, (u32, String)>> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut at = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut out = HashMap::new();
        let mut more = Process32FirstW(all, &mut at).is_ok();
        while more {
            let n = at.szExeFile.iter().position(|c| *c == 0).unwrap_or(at.szExeFile.len());
            let name = String::from_utf16_lossy(&at.szExeFile[..n]);
            out.insert(at.th32ProcessID, (at.th32ParentProcessID, name));
            more = Process32NextW(all, &mut at).is_ok();
        }
        let _ = CloseHandle(all);
        Some(out)
    }
}

/// Cuándo arrancó un proceso; 0 si Windows no lo dice.
fn started(pid: u32) -> u64 {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let [mut born, mut a, mut b, mut c] = [FILETIME::default(); 4];
        let _ = GetProcessTimes(process, &mut born, &mut a, &mut b, &mut c);
        let _ = CloseHandle(process);
        ((born.dwHighDateTime as u64) << 32) | born.dwLowDateTime as u64
    }
}

/// Las ventanas de cada proceso, de arriba abajo. Un programa dentro de la
/// Terminal de Windows tiene una suya que no se ve, y la dueña de esa es la buena:
/// van primero.
fn windows_by_process() -> Vec<(u32, HWND)> {
    type Owned = Vec<(u32, HWND)>;
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let (inside, plain) = &mut *(out.0 as *mut (Owned, Owned));
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut class = [0u16; 32];
        let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
        if String::from_utf16_lossy(&class[..n]) == "PseudoConsoleWindow" {
            let owner = GetAncestor(hwnd, GA_ROOTOWNER);
            if owner != hwnd && IsWindowVisible(owner).as_bool() {
                inside.push((pid, owner));
            }
            return TRUE;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if IsWindowVisible(hwnd).as_bool() && !owned && style & WS_EX_TOOLWINDOW.0 == 0 && cloaked == 0 && GetWindowTextLengthW(hwnd) > 0 {
            plain.push((pid, hwnd));
        }
        TRUE
    }
    let mut out: (Owned, Owned) = Default::default();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out.0.extend(out.1);
    out.0
}

struct DesktopWindow {
    hwnd: HWND,
    info: WindowInfo,
    aside: bool,
}

/// Las ventanas de otros programas que saldrían en la barra de tareas, de
/// arriba abajo.
fn desktop_windows() -> Vec<DesktopWindow> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let out = &mut *(out.0 as *mut Vec<DesktopWindow>);
        out.extend(describe(hwnd));
        TRUE
    }
    // El almacén de propiedades de una ventana es un objeto COM: sin un
    // apartamento propio usaría el de otro hilo, que puede cerrarse a medias.
    let _com = crate::services::imaging::ComInit::new(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    let mut out: Vec<DesktopWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

unsafe fn describe(hwnd: HWND) -> Option<DesktopWindow> {
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
    if !IsWindowVisible(hwnd).as_bool() || owned || style & WS_EX_TOOLWINDOW.0 != 0 {
        return None;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == GetCurrentProcessId() {
        return None;
    }
    // Entre procesos no manda mensajes: no se queda esperando a una ventana
    // colgada.
    let mut title = [0u16; 512];
    let n = GetWindowTextW(hwnd, &mut title).max(0) as usize;
    if n == 0 {
        return None;
    }
    let (exe_stem, package_id) = process_identity(pid).unwrap_or_default();
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
    Some(DesktopWindow {
        hwnd,
        info: WindowInfo {
            title: String::from_utf16_lossy(&title[..n]),
            exe_stem,
            app_id: window_app_id(hwnd).or(package_id).unwrap_or_default(),
        },
        aside: cloaked != 0 || style & WS_EX_TOPMOST.0 != 0,
    })
}

/// El programa del proceso `pid`, sin carpeta ni extensión, y su
/// identificador de app si viene en un paquete (Spotify de la Store).
pub(crate) fn process_identity(pid: u32) -> Option<(String, Option<String>)> {
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let mut id = [0u16; 256];
    let mut id_len = id.len() as u32;
    let packaged = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let packaged = GetApplicationUserModelId(process, &mut id_len, PWSTR(id.as_mut_ptr())).is_ok();
        let _ = CloseHandle(process);
        read.ok()?;
        packaged
    };
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let stem = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
    // `id_len` cuenta el nulo final.
    let id = packaged.then(|| String::from_utf16_lossy(&id[..id_len.saturating_sub(1) as usize]));
    Some((stem, id))
}

/// El identificador de app que lleva puesto la ventana (las de la Store, que
/// viven todas en `ApplicationFrameHost`, y algunas de escritorio).
unsafe fn window_app_id(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
    let id = store.GetValue(&PKEY_APP_ID).ok()?.to_string();
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_of_this_process_is_never_offered() {
        // Recorre el escritorio de verdad (puede no haber ninguna ventana):
        // las que da son de otros programas, con título y con su exe.
        let (me, _) = process_identity(std::process::id()).expect("el exe de los tests");
        assert!(!me.is_empty() && !me.ends_with(".exe"));
        for w in desktop_windows() {
            assert!(!w.info.title.is_empty());
            assert_ne!(w.info.exe_stem, me);
        }
    }

    /// En este PC, a mano: en qué ventana vive esta terminal, y cuánto cuesta saberlo.
    #[test]
    #[ignore = "reads this PC"]
    fn this_pc_window_of_parents() {
        let t = std::time::Instant::now();
        let w = window_of_parents();
        let took = t.elapsed();
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(w as *mut _), Some(&mut pid)) };
        println!("found {} in {took:?}: {:?}", w != 0, process_identity(pid).map(|p| p.0));
    }

    #[test]
    fn openable_only_absolute_paths() {
        assert!(openable(r"C:\a.txt"));
        assert!(openable(r"c:/Users/x"));
        assert!(openable(r"\\srv\share\a"));
        assert!(!openable("a.txt"));
        assert!(!openable(r"C:a.txt"));
        assert!(!openable("ms-settings:"));
        assert!(!openable("http://x"));
        assert!(!openable(r"\\srv"));
        assert!(!openable(""));
        assert!(!openable(&format!("C:\\{}", "a".repeat(40_000))));
    }

    /// Con Configuración ya abierta detrás de otra ventana, el botón la trae.
    #[test]
    #[ignore = "opens Windows Settings on this PC"]
    fn a_settings_page_comes_out_from_behind() {
        let place = || {
            desktop_windows()
                .iter()
                .filter(|w| !w.aside)
                .position(|w| w.info.app_id.eq_ignore_ascii_case(WINDOWS_SETTINGS))
        };
        println!("before: {:?}", place());
        open_uri(Uri::Power);
        std::thread::sleep(Duration::from_secs(5));
        println!("after: {:?}", place());
        assert_eq!(place(), Some(0));
    }
}
