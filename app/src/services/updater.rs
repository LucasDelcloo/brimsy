//! El botón de actualizar: baja el instalador de la versión nueva, comprueba
//! su SHA-256 y lo lanza en silencio. Solo cuando el usuario lo pulsa.
//!
//! La dirección se compone con la del repositorio y un número ya comprobado
//! (`notchi_core::update`). El instalador cierra esta copia con `--quit`,
//! cambia el exe en su sitio y vuelve a abrir Brimsy (tools/installer.iss).

use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notchi_core::update::{self, Version};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

use super::update::USER_AGENT;
use crate::events::{AppEvent, EventSink};
use crate::services::http::{self, Client};

/// Con una conexión lenta, unos megas tardan.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const EXE: &str = "brimsy.exe";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Idle,
    /// Bajando: cuánto lleva, en tanto por ciento.
    Getting(u8),
    /// El instalador está en marcha y nos cerrará.
    Installing,
    Failed,
}

static STEP: Mutex<Step> = Mutex::new(Step::Idle);

pub fn step() -> Step {
    STEP.lock().map(|s| *s).unwrap_or_default()
}

/// Solo pruebas: el paso, sin bajar nada.
pub fn pretend(got: Option<u8>) {
    if let Ok(mut s) = STEP.lock() {
        *s = got.map_or(Step::Idle, Step::Getting);
    }
}

fn set(sink: &EventSink, to: Step) {
    let changed = STEP.lock().is_ok_and(|mut s| std::mem::replace(&mut *s, to) != to);
    if changed {
        sink.send(AppEvent::UpdateStep);
    }
}

/// La carpeta de este exe, si el instalador puede cambiarlo ahí. Como
/// complemento lo actualiza Rusty Files; con otro nombre quedarían dos.
fn home() -> Option<PathBuf> {
    if crate::addon::layout().is_addon() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let named = exe.file_name()?.to_str()?.eq_ignore_ascii_case(EXE);
    named.then(|| exe.parent().map(Path::to_path_buf)).flatten()
}

pub fn possible() -> bool {
    static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HERE.get_or_init(|| home().is_some())
}

fn folder() -> PathBuf {
    crate::paths::cache_dir().join("update")
}

/// Borra el instalador de la vez anterior. Uno aún abierto se queda hasta el
/// siguiente arranque.
pub fn clean() {
    let _ = std::fs::remove_dir_all(folder());
}

/// Baja e instala `v`. Una segunda pulsación mientras tanto no hace nada.
pub fn start(v: Version, sink: EventSink) {
    if matches!(step(), Step::Getting(_) | Step::Installing) {
        return;
    }
    let Some(home) = home() else { return };
    set(&sink, Step::Getting(0));
    let on_thread = sink.clone();
    let spawned = std::thread::Builder::new().name("update-get".into()).spawn(move || {
        crate::services::background_thread();
        // Solo se vuelve de aquí si algo falló: el instalador nos cierra.
        if let Err(e) = run(v, &home, &on_thread) {
            crate::pwarn!("update: {v} not installed: {e}");
        }
        clean();
        set(&on_thread, Step::Failed);
    });
    if let Err(e) = spawned {
        crate::pwarn!("update: no thread ({e})");
        set(&sink, Step::Failed);
    }
}

fn run(v: Version, home: &Path, sink: &EventSink) -> Result<(), String> {
    let on_pool = sink.clone();
    let bytes = download(v, move |pct| {
        // Uno que llegue tarde no deshace el paso siguiente.
        if matches!(step(), Step::Getting(_)) {
            set(&on_pool, Step::Getting(pct));
        }
    })?;
    clean();
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    let path = folder().join(update::setup_name(v, std::env::consts::ARCH));
    // Abierto sin dejar escribir a nadie hasta el final: lo que se comprobó es
    // lo que se ejecuta.
    let _held = write_checked(&path, &bytes)?;
    // Con desinstalador al lado, lo puso el instalador; si no, es una copia
    // suelta y se queda así.
    let portable = !home.join("unins000.exe").is_file();
    crate::pinfo!("update: installing {v} (portable: {portable})");
    set(sink, Step::Installing);
    let done = std::process::Command::new(&path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"])
        .arg(format!("/DIR={}", home.display()))
        .args(portable.then_some("/PORTABLE=1"))
        .status()
        .map_err(|e| format!("could not start the installer: {e}"))?;
    Err(format!("the installer ended with {done} and Brimsy still runs"))
}

/// El instalador de `v`, ya comprobado contra la lista de la versión.
fn download(v: Version, progress: impl Fn(u8) + Send + Sync + 'static) -> Result<Vec<u8>, String> {
    let _com = http::MtaGuard::new();
    let client = Client::new(USER_AGENT).map_err(|e| e.to_string())?;
    let name = update::setup_name(v, std::env::consts::ARCH);
    let sums = client
        .get(&update::asset_url(v, update::SUMS), http::DEFAULT_TIMEOUT)
        .map_err(|e| format!("checksums: {e}"))?;
    if sums.status != 200 {
        return Err(format!("checksums: HTTP {}", sums.status));
    }
    let want = update::sum_of(&sums.body, &name).ok_or("the release has no checksum for this installer")?;
    let bytes = client
        .get_bytes(&update::asset_url(v, &name), DOWNLOAD_TIMEOUT, update::MAX_SETUP, progress)
        .map_err(|e| format!("installer: {e}"))?;
    if sha256(&bytes) != Some(want) {
        return Err("the installer does not match its checksum".into());
    }
    Ok(bytes)
}

fn write_checked(path: &Path, bytes: &[u8]) -> Result<std::fs::File, String> {
    let text = |e: std::io::Error| e.to_string();
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(text)?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(text)?;
    drop(f);
    let mut held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
        .map_err(text)?;
    let mut back = Vec::with_capacity(bytes.len());
    held.read_to_end(&mut back).map_err(text)?;
    if back != bytes {
        return Err("the installer changed on disk".into());
    }
    Ok(held)
}

fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    // SAFETY: el seudoidentificador de SHA-256 no se abre ni se cierra, y los
    // dos trozos de memoria viven durante la llamada.
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) };
    status.is_ok().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_sha256() {
        let hex: String = sha256(b"abc").unwrap().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn the_checked_file_cannot_be_changed_while_held() {
        let dir = std::env::temp_dir().join(format!("brimsy-updater-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup.exe");
        let held = write_checked(&path, b"good").unwrap();
        assert!(std::fs::write(&path, b"evil").is_err());
        assert!(write_checked(&path, b"evil").is_err(), "no pisa uno que ya está");
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Con red: baja de verdad el instalador de la 0.3.0 y lo comprueba, sin
    /// ejecutarlo.
    #[test]
    #[ignore]
    fn the_real_release_downloads_and_matches() {
        use std::sync::atomic::{AtomicU8, Ordering};
        static LAST: AtomicU8 = AtomicU8::new(0);
        let bytes = download(Version(0, 3, 0), |p| LAST.store(p, Ordering::Relaxed)).unwrap();
        assert!(bytes.starts_with(b"MZ") && bytes.len() > 1_000_000);
        assert_eq!(LAST.load(Ordering::Relaxed), 100);
        assert!(download(Version(0, 0, 1), |_| {}).is_err());
    }
}
