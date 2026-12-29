//! Los calendarios del usuario, por su dirección iCal, y el aviso antes de una
//! cita. La dirección es un secreto: al apuntarla se va del campo, y aquí solo
//! se ve el nombre del calendario o su servidor.

use super::{field_look, Panel, FIELD_W, SEGMENTED_W};
use crate::services::calendars::{self, State};
use crate::settings_window::controls::{dropdown, link_button, row, Ctl};
use crate::ui::{wid, wid_n, Ui, WidgetId};
use notchi_core::appointments::{accept_address, id_of, Refusal, LEAD_OPTIONS, MAX_ADDRESS, MAX_CALENDARS};
use notchi_core::geom::Rect;
use notchi_core::settings::Settings;
use notchi_core::settings_layout::RowKind;
use notchi_core::{t, tf};
use std::cell::{Cell, RefCell};

const ADD_W: f32 = 90.0;
const REMOVE_W: f32 = 110.0;

/// Por qué no se apuntó la última.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    Address(Refusal),
    Twice,
}

thread_local! {
    /// La dirección que se está pegando.
    static NEW: RefCell<String> = const { RefCell::new(String::new()) };
    static WRONG: Cell<Option<Wrong>> = const { Cell::new(None) };
}

/// El campo de la dirección: aquí Enter la apunta, no suelta el campo.
pub(in crate::settings_window) fn new_field() -> WidgetId {
    wid("set.calendar.new")
}

/// Una dirección a medias no espera a la próxima vez que se abra la ventana.
pub(in crate::settings_window) fn forget() {
    NEW.with_borrow_mut(notchi_core::panels::wipe);
    WRONG.set(None);
}

pub(super) fn calendar(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let list = calendars::rows();
    let room = list.len() < MAX_CALENDARS;
    let kinds = vec![RowKind::TwoLine; list.len() + room as usize];
    let mut more = vec![""; list.len()];
    more.push(t!("Google Calendar: en la web, Configuración, elija el calendario, Integrar el calendario, y copie la dirección secreta en formato iCal.\nOutlook: en la web, Configuración, Calendario, Calendarios compartidos, Publicar un calendario, y copie el vínculo ICS.\niCloud: comparta el calendario como público y copie su enlace.\nQuien tenga esa dirección puede leer el calendario: no la comparta. Los que ya enseña el dock de Rusty Files salen solos.", "Google Calendar: on the web, open Settings, pick the calendar, go to Integrate calendar and copy the secret address in iCal format.\nOutlook: on the web, open Settings, Calendar, Shared calendars, Publish a calendar, and copy the ICS link.\niCloud: share the calendar as a public calendar and copy its link.\nAnyone with that address can read the calendar, so keep it to yourself. Calendars shown by Rusty Files' dock appear on their own."));
    let rows = p.card_told(ui, ctl, &kinds, &more[..kinds.len()]);
    for (c, r) in list.iter().zip(&rows) {
        let sub = match c.state {
            State::Waiting => t!("Leyendo…", "Reading…"),
            State::Fine => t!("Se renueva cada media hora", "Renewed every half hour"),
            State::Failed { copy: true } => t!("No se pudo leer; se ve la última copia", "Could not be read; showing the last copy"),
            State::Failed { copy: false } => t!(
                "No se pudo leer. ¿Es su dirección iCal?",
                "Could not be read. Is this its iCal address?"
            ),
        };
        let slot = row(ui, *r, None, &c.name, Some(sub), REMOVE_W, ctl.c());
        if link_button(ui, ctl, wid_n("set.calendar.remove", c.id), slot, t!("Quitar", "Remove")) {
            calendars::remove(c.id);
            ui.request_repaint();
        }
    }
    if room {
        add_row(ui, ctl, rows[list.len()], &list);
    }
    notice(ui, ctl, p, s);
    p.note(
        ui,
        ctl,
        t!(
            "El calendario se abre con un clic en la hora, arriba en el notch abierto.",
            "The calendar opens with a click on the time, at the top of the open notch."
        ),
    );
}

fn add_row(ui: &mut Ui, ctl: &mut Ctl, r: Rect, list: &[calendars::Row]) {
    let sub = match WRONG.get() {
        None => t!("Dirección iCal, guardada cifrada", "iCal address, stored encrypted"),
        Some(Wrong::Address(Refusal::NotAnAddress)) => t!("Eso no es una dirección iCal", "That is not an iCal address"),
        Some(Wrong::Address(Refusal::NotSafe)) => t!("Solo direcciones https o webcal", "Only https or webcal addresses"),
        Some(Wrong::Twice) => t!("Ese calendario ya está", "That calendar is already here"),
    };
    let slot = row(
        ui,
        r,
        None,
        t!("Añadir un calendario", "Add a calendar"),
        Some(sub),
        FIELD_W + 8.0 + ADD_W,
        ctl.c(),
    );
    let field = Rect::new(slot.right() - ADD_W - 8.0 - FIELD_W, slot.center().y - 15.0, FIELD_W, 30.0);
    let mut add = false;
    NEW.with_borrow_mut(|text| {
        // Una más: la que no cabe se rechaza entera, no se guarda cortada.
        let resp = ui.text_field_with(new_field(), field, text, "https://…", MAX_ADDRESS + 1, &field_look(ctl));
        if resp.changed {
            WRONG.set(None);
        }
        add |= resp.submitted;
    });
    let right = Rect::new(slot.right() - ADD_W, slot.y, ADD_W, slot.h);
    add |= link_button(ui, ctl, wid("set.calendar.add"), right, t!("Añadir", "Add"));
    if !add {
        return;
    }
    NEW.with_borrow_mut(|text| {
        if text.trim().is_empty() {
            return;
        }
        match accept_address(text) {
            Err(why) => WRONG.set(Some(Wrong::Address(why))),
            Ok(address) if list.iter().any(|c| c.id == id_of(&address)) => WRONG.set(Some(Wrong::Twice)),
            Ok(address) => {
                calendars::add(address);
                notchi_core::panels::wipe(text);
                WRONG.set(None);
            }
        }
    });
    ui.request_repaint();
}

fn notice(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Antes de una cita", "Before an appointment"),
        Some(t!("Un aviso con la hora y el sitio", "A notice with the time and place")),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = LEAD_OPTIONS.map(|m| match m {
        0 => t!("Desactivado", "Off").to_string(),
        m => tf!("{} min", "{} min", m),
    });
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let at = LEAD_OPTIONS.iter().position(|m| *m == s.appointment_notice).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.calendar.notice"), slot, &names, at) {
        s.appointment_notice = LEAD_OPTIONS[i];
    }
}
