//! Acerca de: la versión, las carpetas y las licencias.

use super::*;

pub(super) fn about(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    updates::updates(ui, ctl, p, s);
    let c = ctl.c();
    let rows = p.card(ui, ctl, &[RowKind::Plain; 4]);
    let slot = row(ui, rows[0], None, t!("Versión", "Version"), None, LINK_W, c);
    value_text(ui, slot, env!("CARGO_PKG_VERSION"), c);
    let slot = row(ui, rows[1], None, t!("Carpeta de datos", "Data folder"), None, LINK_W, c);
    if link_button(ui, ctl, wid("set.about.data"), slot, t!("Abrir", "Open")) {
        crate::shell::open(&crate::paths::data_dir().to_string_lossy());
    }
    let slot = row(ui, rows[2], None, t!("Carpeta de registros", "Logs folder"), None, LINK_W, c);
    if link_button(ui, ctl, wid("set.about.log"), slot, t!("Abrir", "Open")) {
        crate::shell::open(&crate::paths::cache_dir().to_string_lossy());
    }
    let slot = row(ui, rows[3], None, t!("Licencias", "Licenses"), None, LINK_W, c);
    if link_button(ui, ctl, wid("set.about.licenses"), slot, t!("Abrir", "Open")) {
        if let Some(path) = license_file() {
            crate::shell::open(&path.to_string_lossy());
        }
    }
}

/// La licencia: `LICENSE.txt` junto al exe (instalador y complemento) o
/// `LICENSE` en el repositorio.
fn license_file() -> Option<std::path::PathBuf> {
    let by_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("LICENSE.txt")));
    let in_repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(|d| d.join("LICENSE"));
    [by_exe, in_repo].into_iter().flatten().find(|p| p.is_file())
}
