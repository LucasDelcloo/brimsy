//! El panel de Inicio: un buscador de programas con el cursor ya puesto, los
//! fijados, todos los demás y los botones de apagado.

use super::*;
use crate::ui::{FieldLook, KeyInput};
use notchi_core::start::{find, App, Apps};
use notchi_core::textedit::Motion;

const FIND: f32 = 32.0;
const HEAD: f32 = 24.0;
/// Un programa: su icono y su nombre debajo.
const CELL_W: f32 = 62.0;
const CELL_H: f32 = 60.0;
const GRID: f32 = 3.0 * CELL_H + 2.0 * HEAD;
const POWER: f32 = 30.0;
/// Lo ancho que es donde se coge la barra de desplazamiento.
const BAR_W: f32 = 12.0;
pub const MAX_CHARS: usize = 60;

/// El resultado de una cuenta, encima de los programas, y cuánto dice "Copiado".
const ANSWER: f32 = 32.0;
const ANSWER_GAP: f32 = 6.0;
const COPIED_S: f64 = 1.5;

pub const HEIGHT: f32 = FIND + GAP + GRID + 2.0 * GAP + POWER;

/// El campo del buscador, que tiene el cursor al abrirse.
pub fn field() -> u64 {
    wid("start.find")
}

impl PanelsUi {
    pub fn answer_copied(&mut self, now: f64) {
        self.copied_until = now + COPIED_S;
    }
}

/// El resultado de la cuenta escrita; `chosen`: Enter lo copia. `true` si se
/// pulsó.
fn answer_row(ui: &mut Ui, r: Rect, answer: &str, chosen: bool, copied: bool) -> bool {
    let resp = ui.button(wid("start.answer"), r);
    let fill = match resp {
        r if r.pressed => palette::SURFACE_PRESSED,
        r if r.hovered => palette::SURFACE_HOVER,
        _ if chosen => palette::SURFACE_HOVER,
        _ => palette::SURFACE,
    };
    ui.c.fill_rrect(r, 10.0, fill);
    let (icon, label, ink) = match copied {
        true => (Icon::Check, t!("Copiado", "Copied"), palette::GREEN),
        false => (Icon::Copy, t!("Copiar", "Copy"), palette::TEXT_DIM),
    };
    if copied {
        // Se quita a su hora sin que nada más se mueva.
        ui.request_live_fps(4.0);
    }
    let small = line(11.0);
    let w = ui.c.measure(label, &small, 200.0).0.ceil() + 2.0;
    let words = Rect::new(r.right() - 12.0 - w, r.y, w, r.h);
    ui.c.text(label, words, &small.color(ink));
    let mark = Point::new(words.x - 12.0, r.center().y);
    ui.c.icon(icon, Rect::from_center(mark, 12.0, 12.0), ink);
    let text = Rect::new(r.x + 12.0, r.y, mark.x - 12.0 - r.x - 12.0, r.h);
    ui.c.text(&format!("= {answer}"), text, &strong(14.0));
    resp.clicked
}

/// Lo que lleva una fila de la lista.
enum Line {
    Head(&'static str),
    /// Desde cuál, y cuántos.
    Apps(usize, usize),
}

/// Las filas y sus bordes, con `across` programas en cada una.
fn lay(groups: &[(Option<&'static str>, usize)], across: usize) -> (Vec<Line>, Vec<f32>) {
    let (mut lines, mut edges, mut from) = (Vec::new(), vec![0.0], 0);
    let mut push = |l: Line, h: f32| {
        lines.push(l);
        edges.push(edges[edges.len() - 1] + h);
    };
    for (head, n) in groups {
        if let Some(h) = head.filter(|_| *n > 0) {
            push(Line::Head(h), HEAD);
        }
        for i in (0..*n).step_by(across) {
            push(Line::Apps(from + i, across.min(n - i)), CELL_H);
        }
        from += n;
    }
    (lines, edges)
}

/// A dónde lleva una flecha desde `at`, entre `n`: por la lista seguida.
fn moved(at: Option<usize>, by: isize, n: usize) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(at.map_or(0, |a| a.saturating_add_signed(by).min(last)))
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let apps = st.panels.apps.take();
    if let Some(what) = body(ui, st, area, apps.as_ref()) {
        st.cmd(what);
    }
    st.panels.apps = apps;
    super::super::menu::power(ui, st, Rect::new(area.x, area.bottom() - POWER, area.w, POWER));
}

fn body(ui: &mut Ui, st: &mut AppState, area: Rect, apps: Option<&Apps>) -> Option<Command> {
    let across = ((area.w / CELL_W) as usize).max(1);
    // Las flechas mueven el elegido, también mientras se escribe.
    let mut by = 0isize;
    if ui.input.focused == Some(field()) {
        // Sin programas entre los que ir, como en una cuenta, las de los lados
        // son del texto.
        let sideways = ui
            .input
            .keys
            .iter()
            .any(|k| matches!(k, KeyInput::Move(Motion::Left | Motion::Right, false)));
        let typed = &st.ui.panels.find;
        let in_text = sideways && !typed.trim().is_empty() && apps.is_some_and(|a| find(&a.all, typed).is_empty());
        ui.input.keys.retain(|k| {
            by += match k {
                KeyInput::Move(..) if in_text => return true,
                KeyInput::Down => across as isize,
                KeyInput::Up => -(across as isize),
                KeyInput::Move(Motion::Right, false) => 1,
                KeyInput::Move(Motion::Left, false) => -1,
                _ => return true,
            };
            false
        });
    }
    let bar = Rect::new(area.x, area.y, area.w, FIND);
    ui.c.fill_rrect(bar, 10.0, palette::SURFACE);
    let glass = Point::new(bar.x + 17.0, bar.center().y);
    ui.c.icon(Icon::Search, Rect::from_center(glass, 14.0, 14.0), palette::TEXT_DIM);
    let clear = Color::white(0.0);
    let look = FieldLook {
        bg: clear,
        hover: clear,
        focus: clear,
        border: clear,
        ..FieldLook::NOTCH
    };
    let mut text = std::mem::take(&mut st.ui.panels.find);
    let r = Rect::new(bar.x + 22.0, bar.y, bar.w - 26.0, bar.h);
    let hint = t!("Escribe para buscar un programa", "Type to find an app");
    let typed = ui.text_field_with(field(), r, &mut text, hint, MAX_CHARS, &look);
    st.ui.panels.find = text.clone();
    if typed.cancelled {
        return Some(Command::ShutNotch);
    }
    if typed.changed {
        st.ui.panels.at = None;
        st.ui.panels.rows.reset();
        st.ui.panels.copied_until = 0.0;
    }
    let mut list = Rect::new(area.x, bar.bottom() + GAP, area.w, GRID);
    let mut copy = None;
    if let Some(answer) = notchi_core::calc::answer(&text) {
        // Con programas que respondan a lo mismo, Enter sigue siendo suyo.
        let alone = apps.is_some_and(|a| find(&a.all, &text).is_empty());
        let copied = ui.now < st.ui.panels.copied_until;
        let r = Rect::new(list.x, list.y, list.w, ANSWER);
        if answer_row(ui, r, &answer, alone, copied) || (alone && typed.submitted) {
            copy = Some(Command::CopyAnswer(answer));
        }
        if alone {
            return copy;
        }
        list.y += ANSWER + ANSWER_GAP;
        list.h -= ANSWER + ANSWER_GAP;
    }
    let Some(apps) = apps else {
        let r = Rect::new(list.x, list.y, list.w, ROW);
        let wait = t!("Buscando tus programas…", "Looking for your apps…");
        ui.c.text(wait, r, &line(12.0).color(palette::TEXT_DIM).center());
        return copy;
    };
    let searching = !text.trim().is_empty();
    let shown: Vec<&App> = match searching {
        true => find(&apps.all, &text).into_iter().map(|i| &apps.all[i]).collect(),
        false => apps.pinned.iter().chain(&apps.all).collect(),
    };
    if shown.is_empty() {
        let c = list.center();
        let none = notchi_core::tf!("Ningún programa se llama «{}»", "No app is called “{}”", text.trim());
        let r = Rect::new(list.x, c.y - 34.0, list.w, 22.0);
        ui.c.text(&none, r, &line(12.5).color(palette::TEXT_DIM).center());
        let label = t!("Buscar en el PC", "Search the PC");
        let w = ui.pill_width(label, true, true);
        let r = Rect::new(c.x - w / 2.0, c.y - 4.0, w, PILL);
        let go = ui.pill(wid("start.pc"), r, label, Some(Icon::Search), PillStyle::Neutral).clicked;
        return (go || typed.submitted).then_some(Command::OpenPanel(crate::services::rusty_dock::Panel::Search));
    }
    let groups = match searching {
        true => vec![(None, shown.len())],
        false => vec![
            (Some(t!("Fijados", "Pinned")), apps.pinned.len()),
            (Some(t!("Todos los programas", "All apps")), apps.all.len()),
        ],
    };
    let (lines, edges) = lay(&groups, across);
    if by != 0 {
        let at = moved(st.ui.panels.at.or(searching.then_some(0)), by, shown.len());
        st.ui.panels.at = at;
        let line = at.and_then(|at| {
            lines
                .iter()
                .position(|l| matches!(l, Line::Apps(from, n) if (*from..from + n).contains(&at)))
        });
        if let Some(i) = line {
            st.ui.panels.rows.reveal(&edges, i, list.h);
        }
    }
    let at = st.ui.panels.at.or(searching.then_some(0)).filter(|a| *a < shown.len());
    let mut launch = at.filter(|_| typed.submitted);

    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    // Dentro de la lista: el margen es de la flecha que lleva al panel de al lado.
    let track = Rect::new(list.right() - BAR_W, list.y, BAR_W, list.h);
    if rows.bar(ui, wid("start.bar"), track, CELL_H, &edges, list.h) {
        list.w -= BAR_W;
    }
    let view = rows.begin(ui, list, CELL_H, &edges, |_| false);
    let w = list.w / across as f32;
    for (i, l) in lines.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let (from, n) = match l {
            Line::Head(text) => {
                let s = strong(11.5).color(palette::TEXT_DIM.mul_alpha(look.shown));
                ui.c.text(text, Rect::new(look.r.x + 4.0, look.r.y, look.r.w, look.r.h - 3.0), &s);
                continue;
            }
            Line::Apps(from, n) => (*from, *n),
        };
        for k in from..from + n {
            let cell = Rect::new(look.r.x + (k - from) as f32 * w, look.r.y, w, look.r.h).inset(1.5, 1.5);
            let resp = ui.button(wid_n("start.app", k as u64), look.seen(cell));
            let fill = match resp {
                r if r.pressed => palette::SURFACE_PRESSED,
                r if r.hovered => palette::SURFACE_HOVER,
                _ if at == Some(k) => palette::SURFACE_HOVER,
                _ => clear,
            };
            ui.c.fill_rrect(cell, 10.0, fill.mul_alpha(look.shown));
            let app = shown[k];
            let c = Point::new(cell.center().x, cell.y + 21.0);
            app_icon(ui, st, &app.key(), &app.name, c, 27.0, COLORS[k % COLORS.len()], look.shown);
            let tr = Rect::new(cell.x + 2.0, cell.y + 39.0, cell.w - 4.0, 14.0);
            let s = line(10.0);
            ui.c.text(&app.name, tr, &s.color(palette::TEXT.mul_alpha(0.9 * look.shown)).center());
            if resp.hovered && ui.c.measure(&app.name, &s, 1000.0).0 > tr.w {
                crate::tips::tip(ui, wid_n("start.app", k as u64), look.seen(cell), || app.name.clone());
            }
            if resp.clicked {
                launch = Some(k);
            }
        }
    }
    view.end(ui);
    st.ui.panels.rows = rows;
    launch.map(|k| Command::Launch(shown[k].key())).or(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_group_has_its_title_and_starts_a_row() {
        let (lines, edges) = lay(&[(Some("a"), 7), (Some("b"), 0), (Some("c"), 6)], 6);
        let rows: Vec<(usize, usize)> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Apps(from, n) => Some((*from, *n)),
                Line::Head(_) => None,
            })
            .collect();
        assert_eq!(rows, [(0, 6), (6, 1), (7, 6)]);
        assert_eq!((lines.len(), edges.len()), (5, 6), "un grupo vacío no tiene título");
        assert_eq!(edges[5], 2.0 * HEAD + 3.0 * CELL_H);
    }

    #[test]
    fn the_arrows_stay_in_the_list() {
        assert_eq!(moved(None, 6, 20), Some(0), "la primera flecha elige el primero");
        assert_eq!((moved(Some(3), 6, 20), moved(Some(18), 6, 20)), (Some(9), Some(19)));
        assert_eq!((moved(Some(2), -6, 20), moved(Some(2), 1, 0)), (Some(0), None));
    }
}
