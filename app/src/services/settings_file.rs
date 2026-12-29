//! Guardar los ajustes en un archivo y cargarlos de uno, con los diálogos de
//! Windows. Qué lleva y qué se acepta lo decide `notchi_core::settings_file`.
//!
//! Cada cosa va en un hilo que dura lo que ella: el diálogo espera al usuario,
//! y el disco (o una carpeta de red) a lo que haga falta. El diálogo no tiene
//! ventana dueña: la de ajustes vive en el hilo del notch, y Windows ataría la
//! entrada de los dos hilos. El log no lleva rutas.

use std::ffi::c_void;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use notchi_core::settings_file::{self, Incoming, Refusal, MAX_BYTES};
use notchi_core::store;
use notchi_core::t;
use windows::core::{s, w, Error, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, E_POINTER};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IClassFactory, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    SIGDN_FILESYSPATH,
};

use crate::events::{AppEvent, EventSink};

/// En qué quedó lo último que se pidió, para decirlo en su fila.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Idle,
    /// El diálogo está abierto, o se está leyendo o escribiendo.
    Busy,
    Saved,
    NotSaved,
    Loaded,
    Refused(Refusal),
    NotRead,
    /// No se pudo guardar la copia de los de ahora: no se cargó nada.
    NoCopy,
}

/// Lo que cuentan los hilos a la app.
#[derive(Clone, Debug)]
pub enum News {
    /// Cambió `step`.
    Step,
    /// Un archivo que vale: falta guardar una copia de los ajustes de ahora.
    Read(Incoming),
    /// La copia está en disco: ya se pueden cambiar.
    Kept(Incoming),
}

static STEP: Mutex<Step> = Mutex::new(Step::Idle);
static SINK: OnceLock<EventSink> = OnceLock::new();

/// Por dónde contestan los hilos (una vez, al arrancar).
pub fn init(sink: EventSink) {
    let _ = SINK.set(sink);
}

pub fn step() -> Step {
    STEP.lock().map(|s| *s).unwrap_or_default()
}

pub fn set_step(to: Step) {
    if let Ok(mut s) = STEP.lock() {
        *s = to;
    }
}

/// La ventana de ajustes se abre de nuevo: lo de la otra vez ya no dice nada.
pub fn forget() {
    if step() != Step::Busy {
        set_step(Step::Idle);
    }
}

/// Lo que cuenta un hilo al terminar, también si se cae: si no, los botones se
/// quedarían esperando.
struct Answer {
    step: Step,
    news: News,
}

impl Drop for Answer {
    fn drop(&mut self) {
        set_step(self.step);
        if let Some(sink) = SINK.get() {
            sink.send(AppEvent::SettingsFile(std::mem::replace(&mut self.news, News::Step)));
        }
    }
}

fn spawn(on_failure: Step, work: impl FnOnce(&mut Answer) + Send + 'static) {
    set_step(Step::Busy);
    let answer = Answer {
        step: on_failure,
        news: News::Step,
    };
    let run = move || {
        // Entera: contesta al soltarse, cuando acaba el hilo.
        let mut answer = answer;
        work(&mut answer);
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-settings-file".into()).spawn(run) {
        crate::pwarn!("settings file: no thread: {e}");
    }
}

/// Pregunta dónde, y guarda ahí `bytes`.
pub fn save(bytes: Vec<u8>) {
    if step() == Step::Busy {
        return;
    }
    let words = Words::now();
    spawn(Step::NotSaved, move |answer| {
        answer.step = match ask(Kind::Save, &words) {
            Ok(None) => Step::Idle,
            Ok(Some(path)) if in_folder(&path, &crate::paths::data_dir()) => {
                crate::pinfo!("settings file: not saved among Brimsy's own files");
                Step::NotSaved
            }
            Ok(Some(path)) => match store::write_bytes_atomic(&path, &bytes) {
                Ok(()) => {
                    crate::pinfo!("settings file: saved");
                    Step::Saved
                }
                Err(e) => {
                    crate::pwarn!("settings file: not saved ({:?}, {:?})", e.kind(), e.raw_os_error());
                    Step::NotSaved
                }
            },
            Err(e) => {
                crate::pwarn!("settings file: no dialog ({:#x})", e.code().0);
                Step::NotSaved
            }
        };
    });
}

/// Pregunta cuál, lo lee y contesta `News::Read` si vale.
pub fn load() {
    if step() == Step::Busy {
        return;
    }
    let words = Words::now();
    spawn(Step::NotRead, move |answer| {
        let path = match ask(Kind::Load, &words) {
            Ok(Some(path)) => path,
            Ok(None) => {
                answer.step = Step::Idle;
                return;
            }
            Err(e) => return crate::pwarn!("settings file: no dialog ({:#x})", e.code().0),
        };
        match read(&path).map(|bytes| settings_file::read(&bytes)) {
            Ok(Ok(incoming)) => {
                answer.step = Step::Busy;
                answer.news = News::Read(incoming);
            }
            Ok(Err(why)) => {
                crate::pinfo!("settings file: refused ({why:?})");
                answer.step = Step::Refused(why);
            }
            Err(e) => crate::pwarn!("settings file: not read ({:?}, {:?})", e.kind(), e.raw_os_error()),
        }
    });
}

/// Guarda una copia de `now`, los ajustes de ahora, y contesta `News::Kept`.
pub fn keep(now: Vec<u8>, incoming: Incoming) {
    spawn(Step::NoCopy, move |answer| {
        match store::keep_copy(&crate::paths::settings_path(), &now) {
            Ok(_) => {
                answer.step = Step::Busy;
                answer.news = News::Kept(incoming);
            }
            Err(e) => crate::pwarn!(
                "settings file: no copy of the present ones ({:?}, {:?})",
                e.kind(),
                e.raw_os_error()
            ),
        }
    });
}

/// Si `path` está en `folder`, lo escriba como lo escriba. En la de datos no se
/// guarda: encima de `settings.json`, que tiene otra forma, Brimsy arrancaría
/// con todo de fábrica.
fn in_folder(path: &Path, folder: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok();
    match (path.parent().and_then(real), real(folder)) {
        (Some(dir), Some(folder)) => dir.starts_with(folder),
        _ => false,
    }
}

/// Uno de más que el límite, que ya lo dice: un archivo enorme no se lee.
fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Save,
    Load,
}

/// Los textos del diálogo, en el idioma del notch.
struct Words {
    kind: HSTRING,
    name: HSTRING,
}

impl Words {
    fn now() -> Self {
        let kind = t!("Ajustes de Brimsy", "Brimsy settings");
        Self {
            kind: kind.into(),
            name: format!("{kind}.json").into(),
        }
    }
}

/// El archivo elegido; `None` si se cerró sin elegir.
fn ask(kind: Kind, words: &Words) -> Result<Option<PathBuf>> {
    // SAFETY: COM se abre y se cierra en este hilo, con todo soltado antes; las
    // cadenas viven hasta que el diálogo se cierra.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        let path = show(kind, words);
        CoUninitialize();
        path
    }
}

/// El diálogo del propio Windows, sin pasar por el registro: Rusty Files pone
/// ahí el suyo, y si su DLL ya no está, crear cualquiera de los dos falla.
unsafe fn from_windows(class: &GUID) -> Result<IFileDialog> {
    type GetClass = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
    // No se suelta: el diálogo es suyo mientras viva.
    let dll = LoadLibraryExW(w!("comdlg32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
    let get = GetProcAddress(dll, s!("DllGetClassObject")).ok_or_else(Error::from_win32)?;
    // SAFETY: es la firma que COM fija para esa función.
    let get = std::mem::transmute::<unsafe extern "system" fn() -> isize, GetClass>(get);
    let mut factory: Option<IClassFactory> = None;
    get(class, &IClassFactory::IID, &mut factory as *mut _ as *mut *mut c_void).ok()?;
    factory.ok_or_else(|| Error::from(E_POINTER))?.CreateInstance(None)
}

/// El diálogo, listo para enseñarlo.
unsafe fn dialog(kind: Kind, words: &Words) -> Result<IFileDialog> {
    let class = match kind {
        Kind::Save => &FileSaveDialog,
        Kind::Load => &FileOpenDialog,
    };
    let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER).or_else(|e| {
        crate::pwarn!("settings file: the registered dialog fails ({:#x}); using Windows' own", e.code().0);
        from_windows(class)
    })?;
    let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT;
    if kind == Kind::Load {
        options |= FOS_FILEMUSTEXIST;
    }
    dialog.SetOptions(options)?;
    dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
        pszName: PCWSTR(words.kind.as_ptr()),
        pszSpec: w!("*.json"),
    }])?;
    dialog.SetDefaultExtension(w!("json"))?;
    if kind == Kind::Save {
        dialog.SetFileName(&words.name)?;
    }
    Ok(dialog)
}

unsafe fn show(kind: Kind, words: &Words) -> Result<Option<PathBuf>> {
    let dialog = dialog(kind, words)?;
    if let Err(e) = dialog.Show(None) {
        return if e.code() == ERROR_CANCELLED.to_hresult() {
            Ok(None)
        } else {
            Err(e)
        };
    }
    let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let path = PathBuf::from(HSTRING::from_wide(name.as_wide())?.to_os_string());
    CoTaskMemFree(Some(name.0.cast()));
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_makes_both_dialogs() {
        // Sin enseñarlos.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).unwrap();
            for kind in [Kind::Save, Kind::Load] {
                let d = dialog(kind, &Words::now()).unwrap();
                assert!(d.GetOptions().unwrap().contains(FOS_FORCEFILESYSTEM));
                let class = if kind == Kind::Save { &FileSaveDialog } else { &FileOpenDialog };
                assert!(from_windows(class).is_ok());
            }
            CoUninitialize();
        }
    }

    #[test]
    fn a_copy_never_goes_among_our_own_files() {
        let base = std::env::temp_dir().join(format!("brimsy-settings-file-{}", std::process::id()));
        let (ours, other) = (base.join("data"), base.join("other"));
        std::fs::create_dir_all(&ours).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        assert!(in_folder(&ours.join("settings.json"), &ours));
        assert!(in_folder(&other.join("..").join("DATA").join("new.json"), &ours));
        assert!(!in_folder(&other.join("settings.json"), &ours));
        // Ni en lo de dentro: en la de los calendarios se barre lo que sobra.
        let inside = ours.join("calendars");
        std::fs::create_dir_all(&inside).unwrap();
        assert!(in_folder(&inside.join("mine.json"), &ours));
        assert!(!in_folder(&base.join("settings.json"), &ours));
        assert!(!in_folder(Path::new("settings.json"), &base.join("missing")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_huge_file_is_not_read_whole() {
        let path = std::env::temp_dir().join(format!("brimsy-huge-{}.json", std::process::id()));
        std::fs::File::create(&path).unwrap().set_len(3 * MAX_BYTES as u64).unwrap();
        let bytes = read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(bytes.len(), MAX_BYTES + 1);
        assert_eq!(settings_file::read(&bytes), Err(Refusal::TooLarge));
    }
}
