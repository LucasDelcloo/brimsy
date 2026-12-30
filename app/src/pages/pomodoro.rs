//! El Pomodoro de su página (sección 5.6 del diseño; los iconos de arriba y
//! sus compañeros, en `stopclock.rs`): anillo de progreso con el icono de la
//! fase y la sesión del ciclo, la cuenta atrás sola en el centro, reiniciar, y
//! las píldoras Short break / reproducir-pausar / Focus, que dicen en qué fase
//! va. Dibuja sobre el cuerpo entero (la cabecera va encima). Con la cuenta en
//! marcha, los frames los da `TIMER_POMODORO`, uno por segundo.

use crate::commands::{Command, PomodoroCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::datetime::fmt_countdown;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::pomodoro::{Phase, RunState};

/// Anillo: centro, radio y grosor.
pub const RING_C: (f32, f32) = (90.0, 69.0);
pub const RING_R: f32 = 26.0;
pub const RING_W: f32 = 5.0;
/// El icono de dentro, solo o con algo escrito debajo.
const RING_ICON: f32 = 18.0;
const NOTED_ICON: f32 = 15.0;
const NOTED_UP: f32 = 6.0;
const NOTE_DOWN: f32 = 9.0;
const NOTE_SIZE: f32 = 10.0;
/// La cuenta, en el centro de la página, entre los iconos y las píldoras. Las
/// cifras quedan algo por debajo del centro de su caja: de ahí esos 2 dp.
pub const COUNT: (f32, f32, f32, f32) = (122.0, 56.0, 176.0, 40.0);
pub const COUNT_SIZE: f32 = 33.0;
/// Botón reiniciar y su icono, a la altura de la cuenta.
pub const RESET: (f32, f32, f32, f32) = (334.0, 64.0, 28.0, 28.0);
pub const RESET_ICON: f32 = 15.0;
/// Píldoras: arrancar en el centro y una fase a cada lado, las dos igual de
/// anchas: lo que pida el nombre más largo ("Descansa la vista"). Uno que ni
/// así quepa se recorta con "…".
pub const PLAY_PILL: (f32, f32, f32, f32) = (187.0, 102.0, 46.0, 22.0);
const PHASE_GAP: f32 = 8.0;
const PHASE_W: (f32, f32) = (56.0, 115.0);

/// El color de la fase: concentración o descanso.
pub fn accent(phase: Phase) -> Color {
    if phase.is_break() {
        palette::BREAK
    } else {
        palette::FOCUS
    }
}

/// El anillo con su icono y, si hay `note`, eso debajo del icono.
pub fn ring(ui: &mut Ui, body: Rect, progress: f32, color: Color, icon: Icon, note: Option<&str>) {
    let c = Point::new(body.x + RING_C.0, body.y + RING_C.1);
    ui.c.ring(c, RING_R, RING_W, progress, palette::TRACK, color);
    let (side, up) = if note.is_some() { (NOTED_ICON, NOTED_UP) } else { (RING_ICON, 0.0) };
    ui.c.icon(icon, Rect::from_center(Point::new(c.x, c.y - up), side, side), color);
    if let Some(note) = note {
        let style = TextStyle::new(NOTE_SIZE).weight(Weight::Semibold).color(palette::TEXT_DIM);
        let at = Rect::from_center(Point::new(c.x, c.y + NOTE_DOWN), 2.0 * RING_R - 12.0, 14.0);
        ui.c.text(note, at, &style.center().tabular());
    }
}

/// La cuenta de los tres.
pub fn count_style() -> TextStyle {
    TextStyle::new(COUNT_SIZE).weight(Weight::Bold).center().tabular()
}

/// Dibuja el Pomodoro sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let p = &st.pomodoro;
    let wall = st.wall;
    let color = accent(p.phase);

    let icon = if p.phase.is_break() { Icon::Coffee } else { Icon::Target };
    // Con descanso largo, en qué concentración del ciclo va.
    let turn = match (p.phase, p.cycle_position()) {
        (Phase::Focus, Some((i, n))) => Some(format!("{i}/{n}")),
        _ => None,
    };
    ring(ui, body, p.progress(wall), color, icon, turn.as_deref());
    ui.c.text(&fmt_countdown(p.remaining(wall)), at(COUNT), &count_style());

    let mut cmds = Vec::new();
    if st.ui.clocks.reset(ui, wid("pomodoro.reset"), body, p.run != RunState::Idle) {
        cmds.push(PomodoroCmd::Reset);
    }
    let short_style = if p.phase.is_break() {
        PillStyle::Primary(palette::BREAK)
    } else {
        PillStyle::Neutral
    };
    // La píldora de la fase en curso dice su nombre (D126), también el del
    // descanso largo, y no hace nada: reiniciar es el otro botón.
    let rest = if p.phase.is_break() { p.phase } else { Phase::ShortBreak };
    let play_at = at(PLAY_PILL);
    let wide = ui
        .pill_width(p.name(rest), false, true)
        .max(ui.pill_width(p.name(Phase::Focus), false, true));
    let wide = st.ui.clocks.phase_width(ui, wide.clamp(PHASE_W.0, PHASE_W.1));
    let short_at = Rect::new(play_at.x - PHASE_GAP - wide, play_at.y, wide, play_at.h);
    let focus_at = Rect::new(play_at.right() + PHASE_GAP, play_at.y, wide, play_at.h);
    if ui.pill(wid("pomodoro.short"), short_at, p.name(rest), None, short_style).clicked && !p.phase.is_break() {
        cmds.push(PomodoroCmd::SetPhase(Phase::ShortBreak));
    }
    let play = if p.is_running() { Icon::Pause } else { Icon::Play };
    if ui
        .pill(wid("pomodoro.play"), play_at, "", Some(play), PillStyle::Primary(color))
        .clicked
    {
        cmds.push(PomodoroCmd::Toggle);
    }
    let focus_style = if p.phase.is_break() {
        PillStyle::Neutral
    } else {
        PillStyle::Primary(palette::FOCUS)
    };
    let focus_name = p.name(Phase::Focus).to_string();
    if ui.pill(wid("pomodoro.focus"), focus_at, &focus_name, None, focus_style).clicked && p.phase != Phase::Focus {
        cmds.push(PomodoroCmd::SetPhase(Phase::Focus));
    }
    st.cmds.extend(cmds.into_iter().map(Command::Pomodoro));
}
