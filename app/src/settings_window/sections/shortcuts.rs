//! Atajos de teclado: una fila por cada cosa que se puede pedir desde
//! cualquier programa. Un clic en su casilla y las teclas; la cruz lo quita.

use super::super::controls::{CtlKey, Record};
use super::*;
use crate::pages::PageKind;
use notchi_core::shortcuts::{Action, Chord};
use notchi_core::tf;

const FIELD: (f32, f32) = (210.0, 32.0);
const CLEAR_W: f32 = 28.0;

/// Lo que se acaba de pulsar en la casilla que escucha.
pub(super) fn take_recorded(ctl: &mut Ctl, s: &mut Settings) {
    if let Some((a, keys)) = ctl.record.as_mut().and_then(|r| r.done.take().map(|k| (r.action, k))) {
        s.shortcuts.set(a, keys);
        ctl.record = None;
    }
}

pub(super) fn shortcuts(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    take_recorded(ctl, s);
    let list = |ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, rows: &[(Action, Icon, &str, Option<&str>)]| {
        let boxes = p.card(ui, ctl, &vec![RowKind::Plain; rows.len()]);
        for (r, (a, icon, title, hint)) in boxes.into_iter().zip(rows) {
            key_row(ui, ctl, r, *a, "list", Some(*icon), title, *hint, s);
        }
    };
    p.header(ui, ctl, t!("Abrir y cerrar", "Open and close"));
    let again = t!("Otra vez lo cierra", "Press again to close it");
    list(
        ui,
        ctl,
        p,
        s,
        &[
            (Action::Open, Icon::Expand, t!("Abrir el notch", "Open the notch"), Some(again)),
            (
                Action::Close,
                Icon::Collapse,
                t!("Cerrar el notch", "Close the notch"),
                Some(t!("Aunque el puntero siga encima", "Even with the pointer still on it")),
            ),
            (
                Action::Settings,
                Icon::Gear,
                t!("Configuración", "Settings"),
                Some(t!("Abre esta ventana", "Opens this window")),
            ),
        ],
    );
    p.header(ui, ctl, t!("Abrir en una página", "Open on a page"));
    let mut pages: Vec<_> = PageKind::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| (Action::Page(i as u8), crate::pages::header::page_icon(*k), k.title(), None))
        .collect();
    pages.push((
        Action::Planner,
        Icon::Calendar,
        t!("Calendario", "Calendar"),
        Some(t!("El mes entero, con sus tareas", "The whole month, with your tasks")),
    ));
    list(ui, ctl, p, s, &pages);
    p.header(ui, ctl, t!("Acciones", "Actions"));
    list(
        ui,
        ctl,
        p,
        s,
        &[
            (
                Action::Dnd,
                Icon::Moon,
                t!("No molestar", "Do not disturb"),
                Some(t!("Lo activa y lo desactiva", "Turns it on and off")),
            ),
            (
                Action::Timer,
                Icon::Timer,
                t!("Temporizador", "Timer"),
                Some(t!("Lo inicia y lo pausa", "Starts and pauses it")),
            ),
            (
                Action::Minimal,
                Icon::Minus,
                t!("Minimalista", "Minimal"),
                Some(t!("Lo activa y lo desactiva", "Turns it on and off")),
            ),
            (
                Action::Mic,
                Icon::MicOff,
                t!("Silenciar micrófono", "Mute microphone"),
                Some(t!("Lo desactiva y lo activa", "Turns it off and on")),
            ),
            (
                Action::Like,
                Icon::HeartFill,
                t!("Me gusta la canción", "Like the song"),
                Some(t!("Le da al corazón en Spotify", "Gives the heart on Spotify")),
            ),
            (
                Action::Drink,
                Icon::Drop,
                t!("Apuntar un vaso", "Log a drink"),
                Some(t!("Suma un trago en la página Agua", "Adds a sip on the Water page")),
            ),
            (
                Action::NewTask,
                Icon::ListChecks,
                t!("Nueva tarea", "New task"),
                Some(t!("Abre Tareas, listo para escribir", "Opens Tasks, ready to type")),
            ),
        ],
    );
    p.note(
        ui,
        ctl,
        t!(
            "Valen desde cualquier programa. Pulse una casilla y después las teclas: dos de Ctrl, Alt, Mayús o Win con una letra o un número, o una sola con una tecla de función.",
            "They work from any program. Click a box, then press the keys: two of Ctrl, Alt, Shift or Win with a letter or number, or just one with a function key."
        ),
    );
    general::aside(ui, ctl, p, s, "keys");
}

/// Si lo que pide `a` está en una página encendida.
fn page_on(a: Action, s: &Settings) -> bool {
    match a {
        Action::Page(i) => PageKind::ALL.get(i as usize).is_some_and(|p| p.enabled(&s.pages)),
        Action::Planner | Action::NewTask => s.pages.todo,
        Action::Timer => s.pages.pomodoro,
        Action::Drink => s.pages.water,
        _ => true,
    }
}

/// `place` separa los ids de la misma acción en dos secciones: están en una
/// sola página, y con el mismo id una se quedaba los clics de la otra.
#[allow(clippy::too_many_arguments)]
pub(super) fn key_row(
    ui: &mut Ui,
    ctl: &mut Ctl,
    r: Rect,
    a: Action,
    place: &str,
    icon: Option<Icon>,
    title: &str,
    hint: Option<&str>,
    s: &mut Settings,
) {
    let c = ctl.c();
    let on = page_on(a, s);
    let chord = s.shortcuts.get(a);
    let id = wid_n(&format!("set.key.{place}"), a.index() as u64);
    let rec = ctl.record.as_ref().filter(|r| r.field == id);
    let wrong = rec.and_then(|r| r.wrong.clone());
    let said = match &wrong {
        Some(w) => Some(w.as_str()),
        None if !on => Some(t!("Su página está apagada", "Its page is off")),
        None if rec.is_none() && chord.is_some() && ctl.taken.contains(&a) => {
            Some(t!("Otro programa ya usa estas teclas", "Another program already uses these keys"))
        }
        None => hint,
    };
    ctl.enable(ui, on);
    super::super::search::note(title, hint, r);
    if let Some(icon) = icon {
        ui.c.icon(icon, Rect::new(r.x + 18.0, r.center().y - 9.0, 18.0, 18.0), c.text);
    }
    let slot = Rect::new(
        r.right() - if icon.is_some() { 14.0 } else { 18.0 } - FIELD.0,
        r.center().y - FIELD.1 / 2.0,
        FIELD.0,
        FIELD.1,
    );
    let x = r.x + if icon.is_some() { 52.0 } else { 18.0 };
    let w = (slot.x - 12.0 - x).max(40.0);
    let st = TextStyle::new(14.0).color(c.text);
    match said {
        Some(said) => {
            ui.c.text(title, Rect::new(x, r.center().y - 19.0, w, 20.0), &st);
            ui.c.text(
                said,
                Rect::new(x, r.center().y + 1.0, w, 18.0),
                &TextStyle::new(12.0).color(c.text2),
            );
        }
        None => ui.c.text(title, Rect::new(x, r.y, w, r.h), &st),
    }
    keys_field(ui, ctl, slot, (a, id), chord, s);
    ctl.enable(ui, true);
}

/// La casilla con las teclas, una a una; mientras escucha, las que se pulsan.
fn keys_field(ui: &mut Ui, ctl: &mut Ctl, r: Rect, (a, id): (Action, crate::ui::WidgetId), chord: Option<Chord>, s: &mut Settings) {
    let c = ctl.c();
    let listening = ctl.record.as_ref().filter(|r| r.field == id).map(|r| r.held);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, 4.0);
    if resp.clicked || key == Some(CtlKey::Activate) {
        ctl.record = listening.is_none().then(|| Record::new(a, id));
        ui.request_repaint();
    }
    if listening.is_some() || resp.hovered || chord.is_none() {
        ui.c.fill_rrect(r, 4.0, c.hover);
    }
    let (edge, w) = if listening.is_some() { (c.selected, 1.5) } else { (c.border, 1.0) };
    if listening.is_some() || chord.is_none() {
        ui.c.stroke_rrect(r.inset(0.5, 0.5), 3.5, edge, w);
    }
    let caps = match listening {
        Some(0) => Vec::new(),
        Some(held) => Chord { mods: held, vk: 0 }.caps().into_iter().filter(|c| !c.is_empty()).collect(),
        None => chord.map(Chord::caps).unwrap_or_default(),
    };
    if caps.is_empty() {
        let text = if listening.is_some() {
            t!("Pulse las teclas…", "Press the keys…")
        } else {
            t!("Sin atajo", "Not set")
        };
        ui.c.text(text, r, &TextStyle::new(13.0).color(c.text2).center());
        return;
    }
    // Las teclas, juntas y pegadas a la cruz.
    let st = TextStyle::new(12.0).weight(Weight::Semibold).color(c.text).center();
    let wide: Vec<f32> = caps.iter().map(|t| (ui.c.measure(t, &st, 80.0).0 + 14.0).max(24.0)).collect();
    let total = wide.iter().sum::<f32>() + 4.0 * (wide.len() - 1) as f32;
    let mut x = match listening {
        Some(_) => r.center().x - total / 2.0,
        None => r.right() - CLEAR_W - total,
    };
    for (text, w) in caps.iter().zip(wide) {
        let cap = Rect::new(x, r.center().y - 11.0, w, 22.0);
        ui.c.fill_rrect(cap, 4.0, c.hover);
        ui.c.stroke_rrect(cap.inset(0.5, 0.5), 3.5, c.border, 1.0);
        ui.c.text(text, cap, &st);
        x += w + 4.0;
    }
    if listening.is_none() {
        let b = Rect::new(r.right() - CLEAR_W + 2.0, r.y + 4.0, CLEAR_W - 4.0, r.h - 8.0);
        let resp = ui.interact(crate::ui::wid_in(id, ".clear", 0), b, CursorKind::Hand);
        let (_, key) = ctl.focus(b, 4.0);
        let ink = if resp.hovered { c.text } else { c.text2 };
        let at = b.center();
        for d in [-3.5, 3.5] {
            ui.c.line(Point::new(at.x - 3.5, at.y - d), Point::new(at.x + 3.5, at.y + d), ink, 1.4);
        }
        if resp.clicked || key == Some(CtlKey::Activate) {
            s.shortcuts.set(a, None);
        }
    }
}

/// Por qué `c` no puede ser un atajo, o `None` si puede.
pub fn why_not(c: Chord) -> Option<String> {
    if !Chord::known(c.vk) {
        return Some(
            t!(
                "Esa tecla no vale: use una letra o un número",
                "That key won't do: use a letter or number"
            )
            .to_string(),
        );
    }
    if !c.valid() {
        return Some(t!("Añada otra de Ctrl, Alt, Mayús o Win", "Add another of Ctrl, Alt, Shift or Win").to_string());
    }
    crate::services::hotkeys::types(c).map(|ch| tf!("En su teclado, eso escribe {}", "On your keyboard, that types {}", ch))
}
