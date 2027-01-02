//! Añadir un dispositivo sin salir de su página: los que hay cerca por
//! Bluetooth, y lo que pide Windows para emparejar el que se elija.

use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_in, PillStyle, Ui};
use notchi_core::devices::DeviceKind;
use notchi_core::geom::{palette, Point, Rect};
use notchi_core::nearby::{Answer, Do, Found, Phase, Question};
use notchi_core::panels::Radio;
use notchi_core::t;

const ROW: f32 = 25.0;
/// A la izquierda, la flecha y cómo va la búsqueda.
const SIDE: f32 = 36.0;
const PILL: f32 = 28.0;
/// Lo que da una vuelta el arco de "buscando" (s), y a cuántas imágenes.
const SPIN_S: f64 = 1.4;
const SPIN_FPS: f64 = 30.0;

/// Lo que la búsqueda recuerda entre fotogramas.
#[derive(Clone, Debug, Default)]
pub struct NearbyUi {
    rows: SoftRows,
    /// El código del dispositivo, a medio escribir.
    code: String,
}

fn strong(size: f32) -> TextStyle {
    TextStyle::new(size).weight(Weight::Semibold).color(palette::TEXT)
}

fn small() -> TextStyle {
    TextStyle::new(11.5).color(palette::TEXT_DIM)
}

/// La búsqueda en `area`; devuelve si hay que volver a los dispositivos.
pub(super) fn draw(ui: &mut Ui, st: &mut AppState, nu: &mut NearbyUi, area: Rect) -> bool {
    let arrow = Rect::new(area.x, area.y + 4.0, 26.0, 26.0);
    let back = ui
        .icon_button(wid("near.back"), arrow, Icon::ChevronLeft, palette::TEXT_DIM, 14.0)
        .clicked;
    let body = Rect::new(area.x + SIDE, area.y, area.w - SIDE, area.h);
    // Ya no se pide: el campo se fue, y el teclado vuelve a su ventana.
    let asks = matches!(st.nearby.chosen, Some((_, Phase::Asked(Question::Give), _)));
    if !asks && ui.input.focused == Some(wid("near.code")) {
        ui.blur();
    }
    if let Some((found, phase, _)) = st.nearby.chosen.clone() {
        one(ui, st, nu, &found, &phase, body);
        if phase == Phase::Done {
            // Se ve que está, y se vuelve solo.
            ui.request_live_fps(10.0);
            return back || st.nearby.over(ui.now);
        }
        if back {
            nu.code.clear();
            ui.blur();
            st.cmd(Command::Nearby(Do::Leave));
        }
        return false;
    }
    match st.nearby.radio {
        Some(None) => say(ui, t!("Este PC no tiene Bluetooth", "This PC has no Bluetooth"), None, body),
        Some(Some(Radio::On)) | None => {
            searching(ui, st, Rect::new(area.x, area.bottom() - 30.0, 26.0, 26.0));
            if st.nearby.list.is_empty() {
                empty(ui, st.nearby.searching, body);
            } else {
                list(ui, st, nu, body);
            }
        }
        Some(Some(radio)) => off(ui, st, radio, body),
    }
    back
}

/// Un arco que da vueltas mientras se busca; después, buscar otra vez.
fn searching(ui: &mut Ui, st: &mut AppState, r: Rect) {
    if !st.nearby.searching {
        let id = wid("near.again");
        if ui.icon_button(id, r, Icon::Reset, palette::TEXT_DIM, 14.0).clicked {
            st.cmd(Command::Nearby(Do::Again));
        }
        return crate::tips::tip(ui, id, r, || t!("Buscar otra vez", "Search again").into());
    }
    let turn = if ui.input.calm {
        0.0
    } else {
        ui.request_live_fps(SPIN_FPS);
        (ui.now / SPIN_S).fract() as f32
    };
    let ink = st.settings.radio_colors.bluetooth();
    ui.c.arc(r.center(), 6.5, turn, 0.65, ink, 1.8);
}

/// Dos líneas en medio.
fn say(ui: &mut Ui, title: &str, more: Option<&str>, r: Rect) {
    let Some(more) = more else {
        return ui.c.text(title, r, &small().center());
    };
    let y = r.center().y;
    ui.c.text(title, Rect::new(r.x, y - 19.0, r.w, 18.0), &strong(12.5).center());
    ui.c.text(more, Rect::new(r.x, y + 1.0, r.w, 18.0), &small().center());
}

fn empty(ui: &mut Ui, searching: bool, r: Rect) {
    let title = if searching {
        t!("Buscando dispositivos…", "Looking for devices…")
    } else {
        t!("No se encontró ninguno", "Nothing found")
    };
    say(ui, title, Some(pairing_mode()), r);
}

fn pairing_mode() -> &'static str {
    t!("Ponga su dispositivo en modo de emparejamiento", "Put your device in pairing mode")
}

fn off(ui: &mut Ui, st: &mut AppState, radio: Radio, r: Rect) {
    let title = t!("El Bluetooth está apagado", "Bluetooth is off");
    if radio == Radio::Locked {
        return say(ui, title, None, r);
    }
    let label = t!("Encender", "Turn on");
    let w = ui.pill_width(label, false, true);
    ui.c.text(title, Rect::new(r.x, r.center().y - 27.0, r.w, 18.0), &strong(12.5).center());
    let b = Rect::new(r.center().x - w / 2.0, r.center().y - 1.0, w, PILL);
    let style = PillStyle::Primary(st.settings.radio_colors.bluetooth());
    if ui.pill(wid("near.on"), b, label, None, style).clicked {
        st.cmd(Command::Nearby(Do::TurnOn));
    }
}

/// De muchos solo se sabe que tienen Bluetooth.
fn icon_of(f: &Found) -> Icon {
    match f.kind {
        DeviceKind::Other => Icon::Bluetooth,
        kind => crate::activities::device_icon(kind),
    }
}

fn list(ui: &mut Ui, st: &mut AppState, nu: &mut NearbyUi, r: Rect) {
    let ids: Vec<u64> = st.nearby.list.iter().map(|f| wid_in(wid("near."), &f.id, 0)).collect();
    let edges = even(ids.len(), ROW);
    nu.rows.arrange(&ids, &edges, ui.now);
    let view = nu.rows.begin(ui, r, ROW, &edges, |_| true);
    let mut picked = None;
    for (i, f) in st.nearby.list.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let resp = ui.button(ids[i], look.seen(look.r));
        let cy = look.r.center().y;
        let icon = icon_of(f);
        let ink = palette::TEXT.mul_alpha(look.alpha);
        ui.c.icon(icon, Rect::from_center(Point::new(look.r.x + 16.0, cy), 15.0, 15.0), ink);
        let label = t!("Emparejar", "Pair");
        let lw = ui.c.measure(label, &small(), 120.0).0;
        let name = Rect::new(look.r.x + 34.0, look.r.y, look.r.w - 34.0 - lw - 20.0, ROW);
        look.text(ui, name, |ui, r| ui.c.text(&f.name, r, &strong(12.5).color(ink)));
        // Lo que hace el clic, solo en la que tiene el puntero.
        let lit = ui.fade_in(wid_in(ids[i], "pair", 0), resp.hovered);
        let at = Rect::new(look.r.right() - lw - 10.0, look.r.y, lw + 2.0, ROW);
        ui.c.text(label, at, &small().color(palette::TEXT.mul_alpha(lit * look.shown)));
        if resp.clicked {
            picked = Some(f.clone());
        }
    }
    view.end(ui);
    if let Some(f) = picked {
        nu.code.clear();
        st.cmd(Command::Nearby(Do::Pair(f)));
        ui.request_repaint();
    }
}

/// El que se eligió: cómo va, y lo que haya que hacer.
fn one(ui: &mut Ui, st: &mut AppState, nu: &mut NearbyUi, f: &Found, phase: &Phase, r: Rect) {
    let cy = r.y + 17.0;
    let done = *phase == Phase::Done;
    let icon = if done { Icon::CheckCircle } else { icon_of(f) };
    let ink = if done { palette::GREEN } else { palette::TEXT };
    ui.c.icon(icon, Rect::from_center(Point::new(r.x + 12.0, cy), 22.0, 22.0), ink);
    let code = match phase {
        Phase::Asked(Question::Type(c) | Question::Same(c)) => c.as_str(),
        _ => "",
    };
    let big = strong(20.0).tabular();
    let cw = if code.is_empty() {
        0.0
    } else {
        ui.c.measure(code, &big, 160.0).0 + 2.0
    };
    ui.c.text(code, Rect::new(r.right() - cw, cy - 14.0, cw, 28.0), &big);
    let (x, w) = (r.x + 32.0, r.w - 32.0 - cw - 8.0);
    ui.c.text(&f.name, Rect::new(x, cy - 18.0, w, 20.0), &strong(14.0));
    let line = match phase {
        Phase::Working => t!("Emparejando…", "Pairing…"),
        Phase::Asked(Question::Type(_)) => t!("Escriba este código en él y pulse Intro", "Type this code on it, then press Enter"),
        Phase::Asked(Question::Same(_)) => t!("¿Enseña el mismo código?", "Does it show the same code?"),
        Phase::Asked(Question::Give) => t!("Escriba su código, a menudo 0000", "Type its code, often 0000"),
        Phase::Done => t!("Añadido", "Added"),
        Phase::Failed => t!(
            "No se pudo. Póngalo en modo de emparejamiento",
            "That didn't work. Put it in pairing mode"
        ),
    };
    ui.c.text(line, Rect::new(x, cy + 2.0, r.right() - cw - x, 16.0), &small());

    let bottom = Rect::new(r.x, r.bottom() - PILL, r.w, PILL);
    let blue = PillStyle::Primary(st.settings.radio_colors.bluetooth());
    let ask = match phase {
        Phase::Asked(Question::Same(_)) => {
            let yes = pill(ui, "near.yes", bottom, t!("Sí, emparejar", "Yes, pair"), blue);
            let no = pill(ui, "near.no", yes.1, t!("No", "No"), PillStyle::Utility);
            match (yes.0, no.0) {
                (true, _) => Some(Do::Answer(Answer::Yes)),
                (_, true) => Some(Do::Answer(Answer::No)),
                _ => None,
            }
        }
        Phase::Asked(Question::Give) => give(ui, nu, bottom, blue),
        Phase::Failed => {
            let again = pill(ui, "near.retry", bottom, t!("Otra vez", "Try again"), blue);
            again.0.then(|| {
                nu.code.clear();
                Do::Pair(f.clone())
            })
        }
        _ => None,
    };
    if let Some(what) = ask {
        st.cmd(Command::Nearby(what));
        ui.request_repaint();
    }
}

/// Una píldora a la derecha de `r`; si se pulsó, y lo que queda a su izquierda.
fn pill(ui: &mut Ui, id: &str, r: Rect, label: &str, style: PillStyle) -> (bool, Rect) {
    let w = ui.pill_width(label, false, true);
    let b = Rect::new(r.right() - w, r.y, w, r.h);
    let clicked = ui.pill(wid(id), b, label, None, style).clicked;
    (clicked, Rect::new(r.x, r.y, r.w - w - 6.0, r.h))
}

fn give(ui: &mut Ui, nu: &mut NearbyUi, r: Rect, style: PillStyle) -> Option<Do> {
    let ready = !nu.code.trim().is_empty();
    let style = if ready { style } else { PillStyle::Disabled };
    let (go, rest) = pill(ui, "near.give", r, t!("Emparejar", "Pair"), style);
    let field = Rect::new(rest.x + 32.0, rest.y, rest.w - 32.0, rest.h);
    let resp = ui.text_field(wid("near.code"), field, &mut nu.code, t!("Código", "Code"), 16);
    if !(go || resp.submitted) || !ready {
        return None;
    }
    ui.blur();
    Some(Do::Answer(Answer::Code(std::mem::take(&mut nu.code).trim().to_string())))
}
