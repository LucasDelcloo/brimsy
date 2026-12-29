//! Los compañeros del Pomodoro en su página: un temporizador suelto y un
//! cronómetro, con tres botones arriba para ir de uno a otro, como los del
//! Portapapeles. Ocupan los mismos sitios que el Pomodoro (anillo, cuenta,
//! reiniciar, píldoras), así al cambiar solo cambia lo que dicen.

use super::pomodoro::{self, COUNT, COUNT_SIZE, LABEL, LABEL_SIZE, PHASE_ICON, RESET, RESET_ICON, RING_C, RING_R, RING_W};
use crate::activities::{TIMER_OFF, TIMER_ON, WATCH_OFF, WATCH_ON};
use crate::commands::{ClockCmd, Command};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use notchi_core::datetime::fmt_countdown;
use notchi_core::fade::Glide;
use notchi_core::geom::{lerp, palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::stopclock::{fmt_elapsed, fmt_tenth, Choice, PRESETS};

// Textos de la interfaz.
const FOCUS: Text = Text::new("Enfoque", "Focus");
const TIMER: Text = Text::new("Temporizador", "Timer");
const WATCH: Text = Text::new("Cronómetro", "Stopwatch");
const RANG: Text = Text::new("Se acabó el tiempo", "Time's up");

/// Los tres botones: a la altura de los del Portapapeles, en el centro de la
/// página o, si no caben, todo lo que dejan el anillo y el botón de reiniciar.
const TAB_Y: f32 = 33.0;
const TAB_H: f32 = 20.0;
const TAB_PAD: f32 = 10.0;
const TAB_SIZE: f32 = 10.5;
const TAB_S: f64 = 0.2;
const TABS_X: (f32, f32) = (122.0, 362.0);
const PAGE_CENTER: f32 = super::PAGE_W / 2.0;
/// Lo que se corre el contenido al cambiar de uno a otro.
const TAB_SHIFT: f32 = 14.0;

/// Un minuto menos y uno más.
const LESS: (f32, f32, f32, f32) = (266.0, 54.0, 28.0, 28.0);
const MORE: (f32, f32, f32, f32) = (298.0, 54.0, 28.0, 28.0);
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

/// El aire a cada lado de un nombre y dónde empiezan los tres, para que
/// quepan en cualquier idioma. `names` es lo que miden juntos.
fn tabs_fit(names: f32) -> (f32, f32) {
    let n = Choice::ALL.len() as f32;
    let (left, right) = TABS_X;
    let pad = TAB_PAD.min((right - left - names) / (2.0 * n)).max(2.0);
    let w = names + 2.0 * n * pad;
    (pad, (PAGE_CENTER - w / 2.0).min(right - w).max(left))
}

/// Los tres botones. Devuelve dónde está el resalte, de 0 a 2.
fn tabs(ui: &mut Ui, st: &mut AppState, body: Rect) -> f32 {
    let style = TextStyle::new(TAB_SIZE).weight(Weight::Semibold).center();
    let names = [&FOCUS, &TIMER, &WATCH];
    let wide = names.map(|l| ui.c.measure(l, &style, 200.0).0.ceil());
    let (pad, left) = tabs_fit(wide.iter().sum());
    let mut x = body.x + left;
    let spots = wide.map(|w| {
        let r = Rect::new(x, body.y + TAB_Y, w + 2.0 * pad, TAB_H);
        x += r.w;
        r
    });
    let mut hot = [false; 3];
    for (i, r) in spots.into_iter().enumerate() {
        let resp = ui.button(wid_n("clocks.tab", i as u64), r);
        hot[i] = resp.hovered;
        if resp.clicked {
            st.clocks.chosen = Choice::ALL[i];
        }
    }
    // El resalte va de uno a otro.
    let (t, moving) = st.ui.clocks.tab.toward(st.clocks.chosen.index() as f32, TAB_S, ui.now);
    if moving {
        ui.request_anim();
    }
    let all = Rect::new(spots[0].x, spots[0].y, spots[2].right() - spots[0].x, TAB_H);
    ui.c.fill_rrect(all, TAB_H / 2.0, palette::SURFACE);
    let (a, b) = (spots[t.floor() as usize], spots[t.ceil() as usize]);
    let part = t.fract();
    let thumb = Rect::new(lerp(a.x, b.x, part), all.y, lerp(a.w, b.w, part), TAB_H);
    ui.c.fill_rrect(thumb.inset(1.5, 1.5), TAB_H / 2.0 - 1.5, palette::SURFACE_PRESSED);
    for (i, label) in names.into_iter().enumerate() {
        let on = (1.0 - (t - i as f32).abs()).max(0.0);
        let lit = if hot[i] { 1.0 } else { on };
        ui.c.text(label, spots[i], &style.color(Color::lerp(palette::TEXT_DIM, palette::TEXT, lit)));
    }
    t
}

/// El anillo con el icono, la cuenta y lo que dice debajo. Devuelve lo que
/// mide la cuenta.
fn face(ui: &mut Ui, body: Rect, progress: f32, color: Color, count: &str, label: &str) -> f32 {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let c = Point::new(body.x + RING_C.0, body.y + RING_C.1);
    ui.c.ring(c, RING_R, RING_W, progress, palette::TRACK, color);
    ui.c.icon(Icon::Timer, Rect::from_center(c, PHASE_ICON, PHASE_ICON), color);
    let style = count_style();
    ui.c.text(count, at(COUNT), &style);
    ui.c.text(label, at(LABEL), &TextStyle::new(LABEL_SIZE).color(palette::TEXT_DIM));
    ui.c.measure(count, &style, COUNT.2).0
}

fn count_style() -> TextStyle {
    TextStyle::new(COUNT_SIZE).weight(Weight::Bold).tabular()
}

fn draw_timer(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let t = &st.clocks.timer;
    let color = accent(Choice::Timer);
    let (running, free, minutes) = (t.is_running(), t.can_set(), t.minutes());
    let label = match (running, free) {
        (true, _) => &TIMER_ON,
        (_, false) => &TIMER_OFF,
        _ if t.rang() => &RANG,
        _ => &TIMER,
    };
    face(ui, body, t.progress(st.wall), color, &fmt_countdown(t.remaining(st.wall)), label);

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
    let label = match (running, *w == Default::default()) {
        (true, _) => &WATCH_ON,
        (_, false) => &WATCH_OFF,
        _ => &WATCH,
    };
    // Una vuelta del anillo es un minuto.
    let count_w = face(ui, body, (elapsed % 60.0 / 60.0) as f32, color, &fmt_elapsed(elapsed), label);
    if elapsed > 0.0 {
        // También parado: es lo que se midió.
        let mut r = at(COUNT);
        r.x += count_w;
        ui.c.text(&fmt_tenth(elapsed), r, &count_style().color(palette::TEXT_DIM));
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
    fn the_three_names_fit_between_the_ring_and_the_edge() {
        // Cortos: con su aire y en el centro de la página.
        assert_eq!(tabs_fit(110.0), (TAB_PAD, 125.0));
        // Largos: menos aire, y nunca sobre el anillo ni más allá del borde.
        for names in [150.0, 180.0, 200.0, 225.0] {
            let (pad, x) = tabs_fit(names);
            assert!(pad >= 2.0 && x >= TABS_X.0, "{names}");
            assert!(x + names + 6.0 * pad <= TABS_X.1 + 0.01, "{names}");
        }
    }

    #[test]
    fn the_presets_end_before_the_play_button() {
        let end = PRESET.0 + PRESETS.len() as f32 * (PRESET.2 + PRESET_GAP);
        assert!(end <= TIMER_PLAY.0, "{end}");
        assert_eq!(TIMER_PLAY.0 + TIMER_PLAY.2, RESET.0 + RESET.2, "alineados a la derecha");
    }
}
