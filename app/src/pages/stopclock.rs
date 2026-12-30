//! Los compañeros del Pomodoro en su página: un temporizador suelto y un
//! cronómetro, con tres iconos arriba para ir de uno a otro. Ocupan los mismos sitios que el Pomodoro (anillo, cuenta,
//! reiniciar, píldoras), así al cambiar solo cambia lo que dicen.

use super::pomodoro::{self, count_style, ring, COUNT, RESET, RESET_ICON};
use crate::commands::{ClockCmd, Command};
use crate::gfx::Align;
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use notchi_core::datetime::fmt_countdown;
use notchi_core::fade::Glide;
use notchi_core::geom::{palette, Color, Rect};
use notchi_core::i18n::Text;
use notchi_core::stopclock::{fmt_elapsed, fmt_tenth, Choice, PRESETS};

// Textos de la interfaz.
const FOCUS: Text = Text::new("Enfoque", "Focus");
const TIMER: Text = Text::new("Temporizador", "Timer");
const WATCH: Text = Text::new("Cronómetro", "Stopwatch");

/// Los tres iconos, en el centro de la página; el nombre sale al dejar el
/// puntero encima.
const TAB_Y: f32 = 32.0;
const TAB: (f32, f32) = (38.0, 22.0);
const TAB_ICON: f32 = 14.0;
const TAB_S: f64 = 0.2;
const PAGE_CENTER: f32 = super::PAGE_W / 2.0;
/// Lo que se corre el contenido al cambiar de uno a otro.
const TAB_SHIFT: f32 = 14.0;

/// Un minuto menos y uno más, a los lados de la cuenta.
const LESS: (f32, f32, f32, f32) = (122.0, 64.0, 28.0, 28.0);
const MORE: (f32, f32, f32, f32) = (270.0, 64.0, 28.0, 28.0);
const STEP_ICON: f32 = 14.0;
const STEP_S: f64 = 0.15;
/// Las duraciones a un clic y, a su derecha, arrancar o pausar.
const PRESET: (f32, f32, f32, f32) = (62.0, 102.0, 47.0, 22.0);
const PRESET_GAP: f32 = 4.0;
const TIMER_PLAY: (f32, f32, f32, f32) = (318.0, 102.0, 44.0, 22.0);

/// Lo que se mueve en la página: el resalte de los tres botones y los de
/// quitar y poner un minuto.
#[derive(Debug, Default)]
pub struct ClocksUi {
    tab: Glide,
    steps: Glide,
}

/// El color de cada uno; el del Pomodoro lo pone su fase.
pub fn accent(c: Choice) -> Color {
    match c {
        Choice::Focus => palette::FOCUS,
        Choice::Timer => palette::TASK_VIOLET,
        Choice::Stopwatch => palette::CYAN,
    }
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let t = tabs(ui, st, body);
    let to = st.clocks.chosen.index() as f32;
    // Lo que entra viene del lado de su botón.
    let here = (1.0 - (t - to).abs()).max(0.0);
    let (outer, alpha) = (ui.c.save_transform(), ui.c.alpha());
    if !ui.input.calm {
        ui.c.translate((to - t).signum() * TAB_SHIFT * (1.0 - here), 0.0);
    }
    ui.c.set_alpha(alpha * here);
    match st.clocks.chosen {
        Choice::Focus => pomodoro::draw(ui, st, body),
        Choice::Timer => draw_timer(ui, st, body),
        Choice::Stopwatch => draw_watch(ui, st, body),
    }
    ui.c.set_alpha(alpha);
    ui.c.restore_transform(outer);
}

/// Los tres iconos. Devuelve dónde está el resalte, de 0 a 2.
fn tabs(ui: &mut Ui, st: &mut AppState, body: Rect) -> f32 {
    let all = Rect::new(body.x + PAGE_CENTER - 1.5 * TAB.0, body.y + TAB_Y, 3.0 * TAB.0, TAB.1);
    let spot = |i: f32| Rect::new(all.x + i * TAB.0, all.y, TAB.0, TAB.1);
    let faces = [
        (Icon::Target, &FOCUS, pomodoro::accent(st.pomodoro.phase)),
        (Icon::Hourglass, &TIMER, accent(Choice::Timer)),
        (Icon::Timer, &WATCH, accent(Choice::Stopwatch)),
    ];
    let mut hot = [false; 3];
    for (i, (_, name, _)) in faces.into_iter().enumerate() {
        let (id, r) = (wid_n("clocks.tab", i as u64), spot(i as f32));
        let resp = ui.button(id, r);
        hot[i] = resp.hovered;
        if resp.clicked {
            st.clocks.chosen = Choice::ALL[i];
        }
        crate::tips::tip(ui, id, r, || name.to_string());
    }
    // El resalte va de uno a otro, y de un color al otro.
    let (t, moving) = st.ui.clocks.tab.toward(st.clocks.chosen.index() as f32, TAB_S, ui.now);
    if moving {
        ui.request_anim();
    }
    ui.c.fill_rrect(all, TAB.1 / 2.0, palette::SURFACE);
    let color = Color::lerp(faces[t.floor() as usize].2, faces[t.ceil() as usize].2, t.fract());
    ui.c.fill_rrect(spot(t).inset(1.5, 1.5), TAB.1 / 2.0 - 1.5, color.with_alpha(0.24));
    for (i, (icon, _, own)) in faces.into_iter().enumerate() {
        let on = (1.0 - (t - i as f32).abs()).max(0.0);
        let rest = if hot[i] { palette::TEXT } else { palette::TEXT_DIM };
        let at = Rect::from_center(spot(i as f32).center(), TAB_ICON, TAB_ICON);
        // Uno sobre otro: a medio camino entre un gris y un color, el notch
        // claro no sabría si darle la vuelta.
        for (color, seen) in [(rest, 1.0 - on), (own, on)] {
            if seen > 0.0 {
                ui.c.icon(icon, at, color.with_alpha(color.a * seen));
            }
        }
    }
    t
}

fn draw_timer(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let t = &st.clocks.timer;
    let color = accent(Choice::Timer);
    let (running, free, minutes) = (t.is_running(), t.can_set(), t.minutes());
    // Cuando se acaba, una campana hasta que se vuelva a tocar.
    let icon = if t.rang() { Icon::Bell } else { Icon::Hourglass };
    ring(ui, body, t.progress(st.wall), color, icon, None);
    ui.c.text(&fmt_countdown(t.remaining(st.wall)), at(COUNT), &count_style());

    let mut cmds = Vec::new();
    if ui
        .icon_button(wid("clocks.timer.reset"), at(RESET), Icon::Reset, palette::TEXT_DIM, RESET_ICON)
        .clicked
    {
        cmds.push(ClockCmd::ResetTimer);
    }
    // Empezada la cuenta, la duración ya no se toca: los de quitar y poner se
    // van, y las píldoras se apagan.
    let (seen, moving) = st.ui.clocks.steps.toward(if free { 1.0 } else { 0.0 }, STEP_S, ui.now);
    if moving {
        ui.request_anim();
    }
    if seen > 0.0 {
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * seen);
        for (id, r, icon, to) in [
            ("clocks.timer.less", LESS, Icon::Minus, minutes - 1),
            ("clocks.timer.more", MORE, Icon::Plus, minutes + 1),
        ] {
            if ui.icon_button(wid(id), at(r), icon, palette::TEXT_DIM, STEP_ICON).clicked {
                cmds.push(ClockCmd::SetMinutes(to));
            }
        }
        ui.c.set_alpha(alpha);
    }
    if free {
        let notches = ui.wheel_in(at(COUNT));
        if notches != 0.0 {
            cmds.push(ClockCmd::Turn(notches));
        }
    }
    for (i, m) in PRESETS.into_iter().enumerate() {
        let mut r = at(PRESET);
        r.x += i as f32 * (PRESET.2 + PRESET_GAP);
        let style = match (free, m == minutes) {
            (false, _) => PillStyle::Disabled,
            (true, true) => PillStyle::Primary(color),
            (true, false) => PillStyle::Neutral,
        };
        let name = notchi_core::tf!("{} min", "{} min", m);
        if ui.pill(wid_n("clocks.timer.preset", m as u64), r, &name, None, style).clicked {
            cmds.push(ClockCmd::SetMinutes(m));
        }
    }
    let play = if running { Icon::Pause } else { Icon::Play };
    if ui
        .pill(wid("clocks.timer.play"), at(TIMER_PLAY), "", Some(play), PillStyle::Primary(color))
        .clicked
    {
        cmds.push(ClockCmd::ToggleTimer);
    }
    st.cmds.extend(cmds.into_iter().map(Command::Clock));
}

fn draw_watch(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let w = &st.clocks.watch;
    let color = accent(Choice::Stopwatch);
    let (elapsed, running) = (w.elapsed(st.wall), w.is_running());
    // Una vuelta del anillo es un minuto.
    ring(ui, body, (elapsed % 60.0 / 60.0) as f32, color, Icon::Timer, None);
    let (count, r) = (fmt_elapsed(elapsed), at(COUNT));
    ui.c.text(&count, r, &count_style());
    if elapsed > 0.0 {
        // También parado: es lo que se midió. Detrás, sin mover la cuenta.
        let wide = ui.c.measure(&count, &count_style(), r.w).0;
        let tenth = Rect::new(r.center().x + wide / 2.0, r.y, 40.0, r.h);
        let style = count_style().align(Align::Left).color(palette::TEXT_DIM);
        ui.c.text(&fmt_tenth(elapsed), tenth, &style);
        if w.moves(st.wall) {
            ui.request_live_fps(10.0);
        }
    }
    let mut cmds = Vec::new();
    if ui
        .icon_button(wid("clocks.watch.reset"), at(RESET), Icon::Reset, palette::TEXT_DIM, RESET_ICON)
        .clicked
    {
        cmds.push(ClockCmd::ResetWatch);
    }
    let play = if running { Icon::Pause } else { Icon::Play };
    if ui
        .pill(
            wid("clocks.watch.play"),
            at(pomodoro::PLAY_PILL),
            "",
            Some(play),
            PillStyle::Primary(color),
        )
        .clicked
    {
        cmds.push(ClockCmd::ToggleWatch);
    }
    st.cmds.extend(cmds.into_iter().map(Command::Clock));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_stand_evenly_beside_the_count() {
        assert_eq!(PAGE_CENTER - (LESS.0 + LESS.2), MORE.0 - PAGE_CENTER);
        assert_eq!(COUNT.0 + COUNT.2 / 2.0, PAGE_CENTER);
        assert!(MORE.0 + MORE.2 <= RESET.0);
    }

    #[test]
    fn the_presets_end_before_the_play_button() {
        let end = PRESET.0 + PRESETS.len() as f32 * (PRESET.2 + PRESET_GAP);
        assert!(end <= TIMER_PLAY.0, "{end}");
        assert_eq!(TIMER_PLAY.0 + TIMER_PLAY.2, RESET.0 + RESET.2, "alineados a la derecha");
    }
}
