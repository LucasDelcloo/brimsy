//! Las versiones nuevas: las filas de "Acerca de" que las buscan. Como
//! complemento de Rusty Files no salen: lo actualiza él.

use super::*;
use crate::services::update::{self, Status};
use crate::services::updater::{self, Step};
use notchi_core::tf;

pub(super) fn updates(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    if crate::addon::layout().is_addon() {
        return;
    }
    let c = ctl.c();
    // Actualizar y la página, solo cuando hay algo que descargar.
    let newer = matches!(update::status(), Status::Newer(_));
    let button = newer && updater::possible();
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 4][..2 + newer as usize + button as usize]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.update.check",
        Some((Icon::Bell, c.text)),
        t!("Avisarme de versiones nuevas", "Tell me about new versions"),
        Some(t!(
            "Pregunta a GitHub cada 6 horas; no envía nada suyo",
            "Asks GitHub every 6 hours, nothing about you is sent"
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
    let slot = row(ui, rows[1], Some((Icon::Reset, c.text)), title, Some(&result), LINK_W, c);
    if link_button(ui, ctl, wid("set.update.now"), slot, t!("Buscar ahora", "Check now")) {
        update::check(true);
    }
    if !newer {
        return;
    }
    if button {
        let step = updater::step();
        let sub = match step {
            Step::Idle => t!(
                "La descarga, la comprueba y reinicia Brimsy",
                "Downloads it, checks it and restarts Brimsy"
            )
            .to_string(),
            Step::Getting(p) => tf!("Descargando… {}", "Downloading… {}", notchi_core::i18n::percent(p)),
            Step::Installing => t!("Instalando… Brimsy se reinicia", "Installing… Brimsy restarts").to_string(),
            Step::Failed => t!("No se pudo. Reintente o use la página", "It failed. Try again or use the page").to_string(),
        };
        let slot = row(
            ui,
            rows[2],
            Some((Icon::Save, c.text)),
            t!("Actualizar Brimsy", "Update Brimsy"),
            Some(&sub),
            LINK_W,
            c,
        );
        let busy = matches!(step, Step::Getting(_) | Step::Installing);
        if !busy && link_button(ui, ctl, wid("set.update.install"), slot, t!("Actualizar", "Update")) {
            update::install();
        }
    }
    let title = t!("Página de descargas", "Release page");
    let sub = t!("Se abre en el navegador", "Opens in your browser");
    let last = rows[rows.len() - 1];
    if link_row(ui, ctl, wid("set.update.page"), last, Icon::Globe, title, Some(sub), Icon::Open) {
        update::open_release();
    }
}
