//! Dónde guarda Brimsy sus archivos.
//!
//! - Ajustes y datos: `%APPDATA%\Brimsy\` (viaja con el perfil del usuario)
//! - Caché y log:     `%LOCALAPPDATA%\Brimsy\`
//!
//! `STABAR_HOME` sustituye a ambos (para pruebas aisladas). Las variables de
//! prueba conservan el prefijo `STABAR_` de Notchi, de donde viene Brimsy.
//! La primera vez se copian los ajustes de Notchi, si los hay (`import_from_notchi`).

use std::path::PathBuf;

const APP_DIR: &str = "Brimsy";

fn home_override() -> Option<PathBuf> {
    std::env::var_os("STABAR_HOME").map(PathBuf::from)
}

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    home_override().unwrap_or_else(|| env_dir("APPDATA").join(APP_DIR))
}

pub fn cache_dir() -> PathBuf {
    home_override()
        .map(|h| h.join("cache"))
        .unwrap_or_else(|| env_dir("LOCALAPPDATA").join(APP_DIR))
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn store_path() -> PathBuf {
    data_dir().join("data.json")
}

/// El historial del portapapeles, solo con "Guardar el historial" (D142).
pub fn clipboard_path() -> PathBuf {
    data_dir().join("clipboard.json")
}

/// La carpeta Descargas del usuario; en una prueba aislada, una suya.
pub fn downloads_dir() -> Option<PathBuf> {
    user_dir(&windows::Win32::UI::Shell::FOLDERID_Downloads, "Downloads")
}

/// La de las capturas de pantalla, donde las deja Windows. Puede no existir aún.
pub fn screenshots_dir() -> Option<PathBuf> {
    user_dir(&windows::Win32::UI::Shell::FOLDERID_Screenshots, "Screenshots")
}

fn user_dir(id: &windows::core::GUID, name: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY};
    if let Some(home) = home_override() {
        return Some(home.join(name));
    }
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let dir = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        dir.ok().map(PathBuf::from)
    }
}

/// Los PNG de las imágenes copiadas.
pub fn clip_images_dir() -> PathBuf {
    cache_dir().join("clips")
}

/// Cómo estaba el "No molestar" de Windows antes de que Brimsy lo pusiera.
pub fn quiet_note_path() -> PathBuf {
    data_dir().join("windows-dnd.txt")
}

/// Con cuánta batería ahorraba Windows antes de pedirle que ahorre siempre.
pub fn saver_note_path() -> PathBuf {
    data_dir().join("windows-saver.txt")
}

/// El informe de la batería que se abre en el navegador; el siguiente lo pisa.
pub fn battery_report_path() -> PathBuf {
    cache_dir().join("battery-report.html")
}

pub fn log_path() -> PathBuf {
    cache_dir().join("brimsy.log")
}

#[allow(dead_code)] // usado por el plan de letras
pub fn lyrics_cache_dir() -> PathBuf {
    cache_dir().join("lyrics")
}

/// Los ajustes de Notchi, que siguen siendo suyos.
pub fn notchi_settings_path() -> Option<PathBuf> {
    home_override()
        .is_none()
        .then(|| env_dir("APPDATA").join("Notchi").join("settings.json"))
}

/// Lo que se copia de Notchi. Los ayudantes de IA conectados y el arranque
/// con Windows no viajan: se leen de donde están de verdad, y allí Brimsy
/// tiene lo suyo.
const IMPORTED: [&str; 3] = ["settings.json", "data.json", "clipboard.json"];

/// Copia los archivos de `old` a `new` si `new` no existe; dice cuántos.
/// Primero a una carpeta al lado, para que una copia a medias no cuente.
fn import_dir(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<usize> {
    if new.exists() || !IMPORTED.iter().any(|f| old.join(f).is_file()) {
        return Ok(0);
    }
    let part = new.with_extension("importing");
    std::fs::create_dir_all(&part)?;
    let mut n = 0;
    for f in IMPORTED.iter().filter(|f| old.join(f).is_file()) {
        std::fs::copy(old.join(f), part.join(f))?;
        n += 1;
    }
    // Contestó si arrancaba Notchi: por Brimsy aún no se le ha preguntado.
    let settings = part.join("settings.json");
    let json = std::fs::read_to_string(&settings).ok().and_then(|t| serde_json::from_str(&t).ok());
    if let Some(serde_json::Value::Object(mut all)) = json {
        let mut gone = ["autostart_asked", "links_asked"].map(|k| all.remove(k).is_some()).contains(&true);
        // En Notchi, seguir a Rusty Files venía apagado: solo fue una elección
        // si además eligió un estilo.
        if all.get("style").is_none_or(|s| s == "Classic") {
            gone |= all.remove("follow_rusty_skin").is_some();
        }
        if gone {
            std::fs::write(&settings, serde_json::Value::Object(all).to_string())?;
        }
    }
    std::fs::rename(&part, new)?;
    Ok(n)
}

/// La primera vez, los ajustes y datos de Notchi, que se queda con los suyos.
/// Se llama antes de abrir el log; devuelve qué anotar en él.
pub fn import_from_notchi() -> Option<String> {
    if home_override().is_some() {
        return None;
    }
    match import_dir(&env_dir("APPDATA").join("Notchi"), &data_dir()) {
        Ok(0) => None,
        Ok(n) => Some(format!("copied {n} files from Notchi")),
        Err(e) => Some(format!("Notchi's settings could not be copied: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notchis_settings_are_copied_once_and_left_alone() {
        let base = std::env::temp_dir().join(format!("brimsy-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (old, new) = (base.join("Notchi"), base.join("Brimsy"));
        assert_eq!(import_dir(&old, &new).unwrap(), 0, "sin Notchi, nada");
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(import_dir(&old, &new).unwrap(), 0, "vacía, nada");
        assert!(!new.exists(), "la primera vez sigue siendo la primera");
        std::fs::write(
            old.join("settings.json"),
            r#"{"minimal":true,"autostart_asked":true,"follow_rusty_skin":false,"style":"Classic"}"#,
        )
        .unwrap();
        std::fs::write(old.join("data.json"), "1").unwrap();
        std::fs::write(old.join("otro.txt"), "x").unwrap();
        assert_eq!(import_dir(&old, &new).unwrap(), 2);
        assert!(new.join("settings.json").is_file() && !new.join("otro.txt").exists());
        let copied = std::fs::read_to_string(new.join("settings.json")).unwrap();
        let copied: serde_json::Value = serde_json::from_str(&copied).unwrap();
        let want = serde_json::json!({"minimal": true, "style": "Classic"});
        assert_eq!(copied, want, "el arranque con Windows se pregunta otra vez");
        assert!(old.join("settings.json").is_file(), "Notchi conserva lo suyo");
        std::fs::write(old.join("data.json"), "2").unwrap();
        assert_eq!(import_dir(&old, &new).unwrap(), 0, "una sola vez");
        assert_eq!(std::fs::read_to_string(new.join("data.json")).unwrap(), "1");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn folders_carry_the_product_name() {
        assert_eq!(APP_DIR, "Brimsy");
    }

    #[test]
    fn default_dirs_end_with_app_folder() {
        // Sin STABAR_HOME (los tests no la definen), las rutas cuelgan de la carpeta de la app.
        if std::env::var_os("STABAR_HOME").is_some() {
            return;
        }
        assert!(data_dir().ends_with(APP_DIR), "{:?}", data_dir());
        assert!(cache_dir().ends_with(APP_DIR), "{:?}", cache_dir());
        assert_eq!(settings_path().file_name().unwrap(), "settings.json");
        assert_eq!(store_path().file_name().unwrap(), "data.json");
        assert_eq!(log_path().file_name().unwrap(), "brimsy.log");
        assert_eq!(lyrics_cache_dir().file_name().unwrap(), "lyrics");
    }
}
