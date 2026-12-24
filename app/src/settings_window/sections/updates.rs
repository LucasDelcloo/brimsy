//! Las versiones nuevas: las filas de "Acerca de" que las buscan. Como
//! complemento de Rusty Files no salen: lo actualiza él.

use super::*;
use crate::services::update::{self, Status};
use notchi_core::tf;

pub(super) fn updates(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    if crate::addon::layout().is_addon() {
        return;
    }
    let c = ctl.c();
    // La página solo hace falta cuando hay algo que descargar.
    let newer = matches!(update::status(), Status::Newer(_));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3][..2 + newer as usize]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.update.check",
        None,
        t!("Avisarme de versiones nuevas", "Tell me about new versions"),
        Some(t!(
            "Pregunta a GitHub una vez al día; no envía nada suyo",
            "Asks GitHub once a day, nothing about you is sent"
        )),
        &mut s.update_check,
    );
    let result = match update::status() {
        Status::Unknown => t!("Se pregunta a GitHub", "Asks GitHub").to_string(),
        Status::Checking => t!("Mirando…", "Checking…").to_string(),
        Status::Newest => t!("Tiene la versión más nueva", "You have the newest version").to_string(),
        Status::Newer(v) => tf!("Ha salido la versión {}", "Version {} is out", v),
        Status::Failed => t!("No se pudo comprobar", "Could not check").to_string(),
    };
    let title = t!("Versiones nuevas", "New versions");
    let slot = row(ui, rows[1], None, title, Some(&result), LINK_W, c);
    if link_button(ui, ctl, wid("set.update.now"), slot, t!("Buscar ahora", "Check now")) {
        update::check(true);
    }
    if !newer {
        return;
    }
    let title = t!("Página de descargas", "Release page");
    let sub = t!("Se abre en el navegador", "Opens in your browser");
    let slot = row(ui, rows[2], None, title, Some(sub), LINK_W, c);
    if link_button(ui, ctl, wid("set.update.page"), slot, t!("Abrir", "Open")) {
        update::open_release();
    }
}
