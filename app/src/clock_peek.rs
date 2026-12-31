//! El aviso de que se acabó una fase del Pomodoro o el temporizador suelto: la
//! mascota con su despertador, qué se acabó y, a la derecha, lo que toca hacer
//! sin abrir el notch.

use crate::commands::{ClockCmd, Command, PomodoroCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::pages::{pomodoro, stopclock};
use crate::state::{AppState, PeekKind};
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::geom::{palette, Color, Rect};
use notchi_core::i18n::Text;
use notchi_core::pomodoro::Phase;
use notchi_core::stopclock::Choice;
use notchi_core::tf;

const FOCUS_OVER: Text = Text::new("Fin del trabajo", "Focus done");
const BREAK_OVER: Text = Text::new("Fin del descanso", "Break over");
const TIMER_OVER: Text = Text::new("Se acabó el tiempo", "Time's up");
const START_BREAK: Text = Text::new("Descansar", "Start break");
const START_FOCUS: Text = Text::new("Concentrarse", "Start focus");
const SKIP_BREAK: Text = Text::new("Saltar descanso", "Skip break");
const OK: Text = Text::new("Vale", "OK");
/// Lo que añade "Posponer" al temporizador (min).
const MORE_MIN: u32 = 1;

/// El botón de una fase que se acabó: `next` es la que toca, y `runs` si ya
/// arrancó sola.
fn next_step(next: Phase, runs: bool) -> (Text, Option<PomodoroCmd>) {
    match (next.is_break(), runs) {
        (true, false) => (START_BREAK, Some(PomodoroCmd::Toggle)),
        (true, true) => (SKIP_BREAK, Some(PomodoroCmd::SkipBreak)),
        (false, false) => (START_FOCUS, Some(PomodoroCmd::Toggle)),
        (false, true) => (OK, None),
    }
}

pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, k: &PeekKind) {
    if *k == PeekKind::TimerOver {
        return draw_timer(ui, st, body);
    }
    let p = &st.pomodoro;
    let next = p.phase;
    let title = if next.is_break() { FOCUS_OVER } else { BREAK_OVER };
    let min = tf!("{} min", "{} min", (p.phase_duration(next) / 60.0) as u32);
    let sub = format!("{} · {min}", p.name(next));
    let color = pomodoro::accent(next);
    let (label, cmd) = next_step(next, p.is_running());
    let left = button(ui, "peek.phase", body.right() - RIGHT, body, &label, PillStyle::Primary(color));
    if left.1 {
        st.cmds.extend(cmd.map(Command::Pomodoro));
        st.cmds.push(Command::DismissPeek);
    }
    draw_text(ui, st, body, k, (&title, &sub), color, left.0);
}

fn draw_timer(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let color = stopclock::accent(Choice::Timer);
    let (x, ok) = button(ui, "peek.timer_ok", body.right() - RIGHT, body, &OK, PillStyle::Primary(color));
    let more = tf!("+{} min", "+{} min", MORE_MIN);
    let (x, more) = button(ui, "peek.timer_more", x - GAP, body, &more, PillStyle::Neutral);
    if ok || more {
        let cmd = if more { ClockCmd::Snooze(MORE_MIN) } else { ClockCmd::ResetTimer };
        st.cmds.extend([Command::Clock(cmd), Command::DismissPeek]);
    }
    let sub = tf!("{} min", "{} min", st.clocks.timer.minutes());
    draw_text(ui, st, body, &PeekKind::TimerOver, (&TIMER_OVER, &sub), color, x);
}

const RIGHT: f32 = 12.0;
const GAP: f32 = 6.0;

/// Un botón que acaba en `right`, tan ancho como lo que dice. Devuelve dónde
/// empieza, y si se pulsó.
fn button(ui: &mut Ui, id: &str, right: f32, body: Rect, label: &str, style: PillStyle) -> (f32, bool) {
    let w = ui.pill_width(label, false, true);
    let r = Rect::new(right - w, body.y + 19.0, w, 22.0);
    (r.x, ui.pill(wid(id), r, label, None, style).clicked)
}

/// La mascota, o una campana sin ella, y las dos líneas hasta `right`.
fn draw_text(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind, (title, sub): (&str, &str), color: Color, right: f32) {
    let x = if crate::acting::draw_side(ui, st, body, k, (0.0, 0.0)) {
        crate::acting::TASK_X
    } else {
        ui.c.icon(Icon::Bell, Rect::new(body.x + 21.0, body.y + 20.0, 20.0, 20.0), color);
        52.0
    };
    let line = |y: f32, h: f32| Rect::new(body.x + x, body.y + y, right - 8.0 - body.x - x, h);
    ui.c.text(title, line(12.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.c.text(sub, line(31.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_fits_what_comes_next() {
        for next in [Phase::ShortBreak, Phase::LongBreak] {
            assert_eq!(next_step(next, false).1, Some(PomodoroCmd::Toggle));
            assert_eq!(
                next_step(next, true).1,
                Some(PomodoroCmd::SkipBreak),
                "ya corre: no se pausa sin querer"
            );
        }
        assert_eq!(next_step(Phase::Focus, false).1, Some(PomodoroCmd::Toggle));
        assert_eq!(next_step(Phase::Focus, true).1, None);
    }
}
