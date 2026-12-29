//! Elegir la mascota: una para todo y, si se quiere, otra para cada ayudante
//! de IA conectado, con su color y su nombre.

use super::{field_look, switch_row, Panel, FIELD_W};
use crate::gfx::{TextStyle, Weight};
use crate::mascot::{draw_look, tint_color};
use crate::settings_window::controls::{choice_tile, row, Ctl};
use crate::ui::{wid, wid_n, Ui};
use notchi_core::agent::Who;
use notchi_core::agent_hooks::Helper;
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::mascot::Pose;
use notchi_core::settings::{MascotKind, MascotTint, Settings, MASCOT_NAME_MAX};
use notchi_core::settings_layout::RowKind;
use notchi_core::t;
use std::cell::Cell;

const KINDS: [(MascotKind, Text); MascotKind::ALL.len()] = [
    (MascotKind::Bolitas, Text::new("Bolitas", "Bolitas")),
    (MascotKind::Michi, Text::new("Michi", "Michi")),
    (MascotKind::Pixel, Text::new("Pixel", "Pixel")),
    (MascotKind::Buh, Text::new("Buh", "Boo")),
    (MascotKind::Kero, Text::new("Kero", "Kero")),
    (MascotKind::Ollie, Text::new("Ollie", "Ollie")),
    (MascotKind::Nimbi, Text::new("Nimbi", "Nimbi")),
    (MascotKind::Puas, Text::new("Púas", "Spike")),
    (MascotKind::Pinza, Text::new("Pinza", "Pinchy")),
    (MascotKind::Bibi, Text::new("Bibi", "Bibi")),
];

const TINTS: [(MascotTint, Text); 8] = [
    (MascotTint::Own, Text::new("Sus colores de siempre", "Its own colors")),
    (MascotTint::White, Text::new("Blanco", "White")),
    (MascotTint::Orange, Text::new("Naranja", "Orange")),
    (MascotTint::Yellow, Text::new("Amarillo", "Yellow")),
    (MascotTint::Green, Text::new("Verde", "Green")),
    (MascotTint::Blue, Text::new("Azul", "Blue")),
    (MascotTint::Purple, Text::new("Morado", "Purple")),
    (MascotTint::Pink, Text::new("Rosa", "Pink")),
];

/// De un punto de color al siguiente, y lo que mide.
const DOT_STEP: f32 = 28.0;
const DOT: f32 = 16.0;

thread_local! {
    /// De quién es la que se está eligiendo; `None`, la de todo.
    static WHOSE: Cell<Option<Who>> = const { Cell::new(None) };
}

/// Casillas por fila, y lo que baja cada fila de más.
const PER_ROW: usize = 6;
const ROW_STEP: f32 = 78.0;

/// Las mascotas para elegir, en dos filas.
const KINDS_PER_ROW: usize = KINDS.len().div_ceil(2);

/// La próxima vez que se dibuje, la mascota de `who`.
pub fn choose_for(who: Who) {
    WHOSE.set(Some(who));
}

/// Cómo se llama una mascota a la que no se ha puesto nombre.
pub fn kind_name(kind: MascotKind) -> &'static str {
    KINDS.iter().find(|(k, _)| *k == kind).map_or("", |(_, n)| n)
}

/// Cómo se llama un ayudante.
fn who_name(s: &Settings, who: Who) -> String {
    match who {
        Who::Built(h) => h.name().to_string(),
        Who::Own(_) => s.custom(who).map(|c| c.shown_name().to_string()).unwrap_or_default(),
    }
}

pub fn mascots(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Elija su mascota", "Choose your mascot"));
    let built = Helper::ALL.into_iter().filter(|h| s.agent_links.get(*h)).map(Who::Built);
    let tools = s.custom_helpers.iter().filter(|c| c.on).map(|c| c.who());
    let linked: Vec<Who> = built.chain(tools).collect();
    let whose = WHOSE.get().filter(|w| linked.contains(w));
    if !linked.is_empty() {
        strip(ui, ctl, p, s, &linked, whose);
        p.note(
            ui,
            ctl,
            t!(
                "Elija primero de quién es. «Todo» es la mascota de siempre; cada ayudante de IA puede tener la suya.",
                "First pick whose it is. Everything is your usual mascot; each AI helper can have one of its own."
            ),
        );
    }
    if let Some(who) = whose {
        let mut on = s.own_mascot(who).is_some();
        let was = on;
        let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
        switch_row(
            ui,
            ctl,
            rows[0],
            "set.mascot.own",
            None,
            &notchi_core::tf!("Mascota propia para {}", "Own mascot for {}", who_name(s, who)),
            Some(if on {
                t!(
                    "Sale cuando trabaja, y da sus avisos",
                    "It comes when this one works, and brings its notices"
                )
            } else {
                t!("Ahora usa la misma que todo", "It uses the same one as everything now")
            }),
            &mut on,
        );
        if on != was {
            let kind = s.mascot_kind;
            match who {
                Who::Built(h) => s.agent_mascots.turn(h, on, kind),
                Who::Own(_) => {
                    if let Some(c) = s.custom_helpers.iter_mut().find(|c| c.who() == who) {
                        c.turn_mascot(on, kind);
                    }
                }
            }
        }
        if !on {
            return;
        }
    }
    editor(ui, ctl, p, s, whose);
}

/// Una casilla con su mascota dentro y su nombre debajo.
#[allow(clippy::too_many_arguments)]
fn tile(
    ui: &mut Ui,
    ctl: &mut Ctl,
    id: crate::ui::WidgetId,
    r: Rect,
    chosen: bool,
    pose: Pose,
    look: (MascotKind, MascotTint),
    name: &str,
) -> bool {
    let picked = choice_tile(ui, ctl, id, r, chosen);
    ui.c.unthemed(|c| c.fill_rrect(r, 10.0, Color::black(1.0)));
    draw_look(ui, r, pose, look.0, look.1);
    let weight = if chosen { Weight::Semibold } else { Weight::Regular };
    let st = TextStyle::new(12.0).weight(weight).color(ctl.c().text).center();
    ui.c.text(name, Rect::new(r.x - 8.0, r.bottom() + 8.0, r.w + 16.0, 18.0), &st);
    picked
}

/// Los huecos de `n` casillas, centradas en `area`.
fn slots(area: Rect, n: usize, gap: f32) -> impl Iterator<Item = Rect> {
    let w = ((area.w - 36.0 - gap * (n - 1) as f32) / n as f32).min(130.0);
    let x0 = area.center().x - (w * n as f32 + gap * (n - 1) as f32) / 2.0;
    (0..n).map(move |i| Rect::new(x0 + i as f32 * (w + gap), area.y + 18.0, w, 34.0))
}

/// Para qué es: todo, o uno de los ayudantes. Cada uno enseña la que tiene.
fn strip(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &Settings, linked: &[Who], whose: Option<Who>) {
    let all: Vec<Option<Who>> = std::iter::once(None).chain(linked.iter().copied().map(Some)).collect();
    let rows = all.len().div_ceil(PER_ROW);
    let area = p.free_card(ui, ctl, 92.0 + ROW_STEP * (rows - 1) as f32);
    let per_row = all.len().min(PER_ROW);
    for (i, who) in all.iter().copied().enumerate() {
        // Los huecos de una fila llena, para que todas cuadren.
        let Some(mut r) = slots(area, per_row, 14.0).nth(i % PER_ROW) else {
            continue;
        };
        r.y += ROW_STEP * (i / PER_ROW) as f32;
        let look = s.mascot_look(who);
        let name = who.map_or_else(|| t!("Todo", "Everything").to_string(), |w| who_name(s, w));
        let n = match who {
            None => 0,
            Some(Who::Built(h)) => 1 + h as u64,
            Some(Who::Own(key)) => key,
        };
        let id = wid_n("set.mascot.for", n);
        if tile(ui, ctl, id, r, who == whose, Pose::awake(), (look.kind, look.tint), &name) {
            WHOSE.set(who);
        }
    }
}

/// Cuál es, de qué color y cómo se llama.
fn editor(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, whose: Option<Who>) {
    let linked = s.agent_links.any() || s.custom_helpers.iter().any(|c| c.on);
    let own = match whose {
        None => None,
        Some(Who::Built(h)) => s.agent_mascots.at(h).as_mut(),
        Some(who) => s.custom_helpers.iter_mut().find(|c| c.who() == who).and_then(|c| c.mascot.as_mut()),
    };
    let (kind, tint, name) = match own {
        Some(m) => (&mut m.look.kind, &mut m.look.tint, &mut m.look.name),
        None => (&mut s.mascot_kind, &mut s.mascot_tint, &mut s.mascot_name),
    };
    let area = p.free_card(ui, ctl, 92.0 + ROW_STEP);
    for (i, (k, title)) in KINDS.iter().enumerate() {
        let Some(mut r) = slots(area, KINDS_PER_ROW, 14.0).nth(i % KINDS_PER_ROW) else {
            continue;
        };
        r.y += ROW_STEP * (i / KINDS_PER_ROW) as f32;
        let chosen = *kind == *k;
        let pose = if chosen { Pose::happy() } else { Pose::awake() };
        if tile(ui, ctl, wid_n("set.mascot.kind", i as u64), r, chosen, pose, (*k, *tint), title) {
            *kind = *k;
        }
    }
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    let at = TINTS.iter().position(|(t, _)| t == tint).unwrap_or(0);
    let w = DOT_STEP * TINTS.len() as f32;
    let slot = row(ui, rows[0], None, t!("Color", "Color"), Some(&TINTS[at].1), w, ctl.c());
    for (i, (t, _)) in TINTS.iter().enumerate() {
        let x = slot.right() - w + DOT_STEP * (i as f32 + 0.5) + (DOT_STEP - DOT) / 2.0 - 3.5;
        let dot = Rect::from_center(Point::new(x, slot.center().y), DOT, DOT);
        if choice_tile(ui, ctl, wid_n("set.mascot.tint", i as u64), dot, i == at) {
            *tint = *t;
        }
        draw_dot(ui, dot, *t);
    }
    let sub = t!("Vacío, usa el suyo de siempre", "Leave it empty to use its own");
    let slot = row(ui, rows[1], None, t!("Nombre", "Name"), Some(sub), FIELD_W, ctl.c());
    let field = Rect::new(slot.right() - FIELD_W, slot.center().y - 15.0, FIELD_W, 30.0);
    let hint = kind_name(*kind);
    let key = match whose {
        None => "set.mascot.name".to_string(),
        Some(Who::Built(h)) => format!("set.mascot.name.{}", h.id()),
        Some(Who::Own(key)) => format!("set.mascot.name.{key}"),
    };
    ui.text_field_with(wid(&key), field, name, hint, MASCOT_NAME_MAX, &field_look(ctl));
    if whose.is_some() {
        p.note(ui, ctl, t!("Los avisos llevan su nombre.", "The notices carry its name."));
    } else if linked {
        p.note(
            ui,
            ctl,
            t!(
                "Con nombre, da también los avisos de los ayudantes de IA que no tienen la suya.",
                "Give it a name, and it also brings the notices of AI helpers without a mascot of their own."
            ),
        );
    }
}

/// Un punto de color; el de siempre, blanco y azul, porque son varios.
fn draw_dot(ui: &mut Ui, r: Rect, tint: MascotTint) {
    let color = tint_color(tint);
    ui.c.unthemed(|c| {
        c.fill_circle(r.center(), r.w / 2.0, color.unwrap_or(Color::white(0.96)));
        if color.is_none() {
            c.clip(Rect::new(r.center().x, r.y, r.w / 2.0, r.h));
            c.fill_circle(r.center(), r.w / 2.0, Color::hex(0x64D2FF));
            c.unclip();
        }
        // Que el blanco se vea también sobre los ajustes claros.
        c.stroke_circle(r.center(), r.w / 2.0, Color::black(0.18), 1.0);
    });
}
