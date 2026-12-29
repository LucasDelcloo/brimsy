//! Pulsar un aviso hace lo mismo que pulsarlo en Windows: abre esa captura, ese
//! correo o esa conversación, y no solo el programa.
//!
//! Windows no lo ofrece a otras apps, pero guarda cada aviso entero
//! (`note_store`). De ahí se lee lo que el aviso quiere que pase: una dirección que abrir, o un texto para la clase
//! que su programa dejó registrada, que es como se lo entrega Windows. Si nada de
//! eso vale, sale la ventana del programa.
//!
//! Todo en un hilo: contestan otros procesos. Qué se abre no va al log.

use std::ffi::c_void;
use std::path::PathBuf;

use notchi_core::shell_app::APPS_FOLDER;
use notchi_core::toast::{self, Toast};
use windows::core::{Result as WinResult, GUID, HSTRING};
use windows::ApplicationModel::AppInfo;
use windows::Foundation::Uri;
use windows::Storage::StorageFile;
use windows::System::{Launcher, LauncherOptions};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{
    CLSIDFromString, CoAllowSetForegroundWindow, CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, IApplicationActivationManager, IShellItem2, SHCreateItemFromParsingName, SHGetKnownFolderPath, AO_NONE,
    KF_FLAG_DEFAULT,
};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

use super::panels::notes::Reader;

/// `System.AppUserModel.ToastActivatorCLSID`: la clase que un programa de
/// escritorio pone en su acceso directo para atender sus avisos.
const PKEY_ACTIVATOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 26,
};

/// Abre lo que dice el aviso `id` de la app `app`, y después lo quita.
pub fn open(id: u32, app: String) {
    // El clic fue en el notch, que nunca se activa: sin esto, lo que se abre
    // podría quedar detrás de la ventana de delante.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let run = move || {
        let _com = super::http::MtaGuard::new();
        // Antes de quitarlo: con él se va lo que dice.
        let how = match stored(id, &app).and_then(|t| activate(&app, &t)) {
            Some(how) => how,
            None => program(&app),
        };
        crate::pinfo!("notes: one opened ({how})");
        if let Err(e) = Reader::open().dismiss(&[id]) {
            crate::pwarn!("notes: {e}");
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-note".into()).spawn(run) {
        crate::pwarn!("notes: no thread to open one ({e})");
    }
}

/// Quita el aviso `id`: lo que decía ya se ha visto.
pub fn seen(id: u32) {
    let run = move || {
        let _com = super::http::MtaGuard::new();
        if let Err(e) = Reader::open().dismiss(&[id]) {
            crate::pwarn!("notes: {e}");
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-note".into()).spawn(run) {
        crate::pwarn!("notes: no thread to clear one ({e})");
    }
}

/// Como lo haría Windows. `None` si no se pudo, o si no dice nada que hacer.
fn activate(app: &str, t: &Toast) -> Option<&'static str> {
    let tried = |how: &'static str, r: WinResult<()>| match r {
        Ok(()) => Some(how),
        Err(e) => {
            crate::pwarn!("notes: {how} did not work ({:#010x})", e.code().0);
            None
        }
    };
    if t.address && !t.launch.is_empty() {
        return tried("its address", launch(&t.launch));
    }
    if app.is_empty() {
        return None;
    }
    let manifest = manifest(app);
    if let Some(class) = activator(app, manifest.as_deref()) {
        if let Some(how) = tried("its program", unsafe { tell(&class, app, &t.launch) }) {
            return Some(how);
        }
    }
    // A un programa de escritorio le llegaría como un argumento suelto, y
    // abriría otra vez el programa.
    let store = manifest.is_some_and(|m| !toast::is_desktop(&m, app));
    if store && !t.launch.is_empty() {
        return tried("its app", unsafe { start(app, &t.launch) });
    }
    None
}

/// Sin nada mejor: la ventana del programa, o el programa.
fn program(app: &str) -> &'static str {
    if toast::tray_icon(app).is_some() {
        if let Some(exe) = tray_program(app) {
            crate::shell::show_or_start(&exe);
        }
        return "the program of a tray icon";
    }
    if let Some(page) = toast::windows_page(app) {
        if let Err(e) = launch(page) {
            crate::pwarn!("notes: the settings page did not open ({:#010x})", e.code().0);
        }
        return "a page of Windows";
    }
    if !app.is_empty() {
        crate::shell::show_or_open(app);
    }
    "its window"
}

/// Con el `Launcher` y no con el Shell: abre direcciones, nunca un archivo ni un
/// programa.
fn launch(address: &str) -> WinResult<()> {
    let uri = Uri::CreateUri(&HSTRING::from(address))?;
    match Launcher::LaunchUriAsync(&uri)?.get()? {
        true => Ok(()),
        false => Err(E_FAIL.into()),
    }
}

/// Windows arranca el programa si hace falta, y se lo entrega.
unsafe fn tell(class: &GUID, app: &str, launch: &str) -> WinResult<()> {
    let to: INotificationActivationCallback = CoCreateInstance(class, None, CLSCTX_LOCAL_SERVER)?;
    let _ = CoAllowSetForegroundWindow(&to, None);
    to.Activate(&HSTRING::from(app), &HSTRING::from(launch), &[])
}

unsafe fn start(app: &str, launch: &str) -> WinResult<()> {
    let to: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_INPROC_SERVER)?;
    let _ = CoAllowSetForegroundWindow(&to, None);
    to.ActivateApplication(&HSTRING::from(app), &HSTRING::from(launch), AO_NONE)
        .map(|_| ())
}

/// Abre una imagen en el Recortes de Windows, para retocarla; sin él, con su
/// programa.
pub fn edit_image(path: PathBuf) {
    const FAMILY: &str = "Microsoft.ScreenSketch_8wekyb3d8bbwe";
    let run = move || {
        let _com = super::http::MtaGuard::new();
        match open_in(FAMILY, &path) {
            Ok(()) => crate::shell::app_to_front(&format!("{FAMILY}!App")),
            Err(e) => {
                crate::pwarn!("snip: the Snipping Tool did not open it ({:#010x})", e.code().0);
                crate::shell::open(&path.to_string_lossy());
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-edit".into()).spawn(run) {
        crate::pwarn!("snip: no thread to edit it ({e})");
    }
}

/// Con el `Launcher`: `IApplicationActivationManager::ActivateForFile` no vale
/// para las apps de escritorio en paquete, como Recortes (0x80270254).
fn open_in(family: &str, path: &std::path::Path) -> WinResult<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
    let options = LauncherOptions::new()?;
    options.SetTargetApplicationPackageFamilyName(&HSTRING::from(family))?;
    // El clic fue en el notch, que nunca se activa.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    match Launcher::LaunchFileWithOptionsAsync(&file, &options)?.get()? {
        true => Ok(()),
        false => Err(E_FAIL.into()),
    }
}

/// La clase que atiende los avisos de `app`: del registro, del manifiesto de su
/// paquete o de su acceso directo en Inicio.
fn activator(app: &str, manifest: Option<&str>) -> Option<GUID> {
    let text = registered(app, "CustomActivator").or_else(|| toast::activator(manifest?, app));
    if let Some(text) = text {
        return class_id(&text);
    }
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("{APPS_FOLDER}{app}")), None).ok()?;
        item.GetCLSID(&PKEY_ACTIVATOR).ok().filter(|c| *c != GUID::zeroed())
    }
}

/// Con llaves o sin ellas: los manifiestos no las llevan.
fn class_id(text: &str) -> Option<GUID> {
    let bare = text.trim().trim_start_matches('{').trim_end_matches('}');
    unsafe { CLSIDFromString(&HSTRING::from(format!("{{{bare}}}"))) }.ok()
}

/// El manifiesto del paquete de `app`, si viene en uno.
fn manifest(app: &str) -> Option<String> {
    if !app.contains('!') {
        return None;
    }
    let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(app)).ok()?;
    let dir = info.Package().ok()?.InstalledPath().ok()?;
    std::fs::read_to_string(PathBuf::from(dir.to_os_string()).join("AppxManifest.xml")).ok()
}

/// Lo que un programa sin paquete dejó escrito para sus avisos (`IconUri`,
/// `CustomActivator`).
pub(super) fn registered(app: &str, value: &str) -> Option<String> {
    // Una barra sería otra clave.
    let plain = !app.is_empty() && !app.contains('\\');
    plain
        .then(|| reg_text(HKEY_CLASSES_ROOT, &format!(r"AppUserModelId\{app}"), value))
        .flatten()
}

/// El `.exe` del icono junto al reloj que mandó el aviso.
pub(super) fn tray_program(app: &str) -> Option<String> {
    let key = format!(r"Control Panel\NotifyIconSettings\{}", toast::tray_icon(app)?);
    let path = reg_text(HKEY_CURRENT_USER, &key, "ExecutablePath")?;
    // `{carpeta conocida}\resto`.
    let Some((folder, rest)) = path.strip_prefix('{').and_then(|p| p.split_once('}')) else {
        return Some(path);
    };
    unsafe {
        let dir = SHGetKnownFolderPath(&class_id(folder)?, KF_FLAG_DEFAULT, None).ok()?;
        let text = dir.to_string();
        CoTaskMemFree(Some(dir.0 as *const c_void));
        Some(format!("{}{rest}", text.ok()?))
    }
}

fn reg_text(root: HKEY, path: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(path),
            &HSTRING::from(value),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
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

/// Lo que Windows guarda del aviso `id`, si es de `app`: de otro no se abre nada.
fn stored(id: u32, app: &str) -> Option<Toast> {
    let found = super::note_store::payload(id, app).as_deref().and_then(toast::read);
    if found.is_none() {
        crate::pinfo!("notes: what a click does was not found");
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::panels::Notes;

    /// `BRIMSY_EDIT`: la imagen que abrir.
    #[test]
    #[ignore = "opens a window of the Snipping Tool"]
    fn a_picture_opens_in_the_snipping_tool_in_front() {
        let path = PathBuf::from(std::env::var("BRIMSY_EDIT").unwrap());
        edit_image(path);
        std::thread::sleep(std::time::Duration::from_secs(5));
        let mut pid = 0u32;
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        }
        let front = crate::shell::process_identity(pid).unwrap().0;
        assert_eq!(front, "SnippingTool");
    }

    #[test]
    fn a_class_is_read_with_and_without_braces() {
        let id = GUID::from_u128(0x53e31837_6600_4a81_9395_75cffe746f94);
        assert_eq!(class_id("{53E31837-6600-4A81-9395-75CFFE746F94}"), Some(id));
        assert_eq!(class_id(" 53e31837-6600-4a81-9395-75cffe746f94"), Some(id));
        assert_eq!(class_id("none"), None);
    }

    #[test]
    fn the_name_of_another_key_is_not_looked_up() {
        assert_eq!(registered(r"..\CLSID", "x"), None);
        assert_eq!(registered("", "x"), None);
    }

    /// Una clase de mentira en este mismo proceso: le llega lo que dice el aviso.
    #[test]
    fn the_program_is_told_what_the_notification_says() {
        use std::sync::mpsc::{channel, Sender};
        use windows::core::{implement, IUnknown, PCWSTR};
        use windows::Win32::Foundation::BOOL;
        use windows::Win32::System::Com::{
            CoRegisterClassObject, CoRevokeClassObject, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
        };
        use windows::Win32::UI::Notifications::{INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};

        #[implement(INotificationActivationCallback)]
        struct Program(Sender<(String, String)>);
        impl INotificationActivationCallback_Impl for Program_Impl {
            fn Activate(&self, app: &PCWSTR, said: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, _: u32) -> WinResult<()> {
                let _ = self.0.send(unsafe { (app.to_string().unwrap(), said.to_string().unwrap()) });
                Ok(())
            }
        }
        #[implement(IClassFactory)]
        struct Maker(Sender<(String, String)>);
        impl IClassFactory_Impl for Maker_Impl {
            fn CreateInstance(&self, _: Option<&IUnknown>, iid: *const GUID, out: *mut *mut c_void) -> WinResult<()> {
                use windows::core::Interface;
                let made: INotificationActivationCallback = Program(self.0.clone()).into();
                unsafe { made.query(iid, out).ok() }
            }
            fn LockServer(&self, _: BOOL) -> WinResult<()> {
                Ok(())
            }
        }

        let _com = crate::services::http::MtaGuard::new();
        // Una de cada vez: la ve todo Windows, y otra prueba en marcha la cogería.
        let class = GUID::new().unwrap();
        let (tx, rx) = channel();
        let maker: IClassFactory = Maker(tx).into();
        unsafe {
            let here = CoRegisterClassObject(&class, &maker, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            tell(&class, "Some.App", "chat=7&at=\"x\"").unwrap();
            CoRevokeClassObject(here).unwrap();
        }
        assert_eq!(rx.try_recv().unwrap(), ("Some.App".into(), "chat=7&at=\"x\"".into()));
    }

    /// A mano: pulsa de verdad el aviso que se titula `BRIMSY_NOTE`.
    #[test]
    #[ignore = "opens a program"]
    fn clicks_a_real_one() {
        let title = std::env::var("BRIMSY_NOTE").expect("the title of the notification");
        let _com = crate::services::http::MtaGuard::new();
        let Some(Notes::List(all)) = Reader::open().read() else {
            panic!("no access")
        };
        let n = all.into_iter().find(|n| n.title == title).expect("that notification");
        let said = stored(n.id, &n.app_id);
        println!("how: {:?}", said.and_then(|t| activate(&n.app_id, &t)));
        Reader::open().dismiss(&[n.id]).unwrap();
    }

    /// Con los avisos de este PC, a mano. No abre ninguno ni escribe sus textos:
    /// solo de qué app son y qué camino seguiría.
    #[test]
    #[ignore = "reads this PC"]
    fn what_a_click_would_do_here() {
        let _com = crate::services::http::MtaGuard::new();
        let Some(Notes::List(all)) = Reader::open().read() else {
            panic!("no access")
        };
        for n in all {
            let t = stored(n.id, &n.app_id);
            let manifest = manifest(&n.app_id);
            println!(
                "{}: stored {} address {} launch {} class {} desktop {} icon {}",
                n.app_id,
                t.is_some(),
                t.as_ref().is_some_and(|t| t.address),
                t.as_ref().is_some_and(|t| !t.launch.is_empty()),
                activator(&n.app_id, manifest.as_deref()).is_some(),
                manifest.is_some_and(|m| toast::is_desktop(&m, &n.app_id)),
                crate::services::app_icons::has_icon(&format!("{APPS_FOLDER}{}", n.app_id)),
            );
        }
    }
}
