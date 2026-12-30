//! Los compañeros del Pomodoro en su página: un temporizador suelto y un
//! cronómetro, con tres iconos arriba para ir de uno a otro. Ocupan los mismos
//! sitios que el Pomodoro (anillo, cuenta, reiniciar, píldoras), así al cambiar
//! solo cambia lo que dicen.

use super::pomodoro::{self, count_style, ring, COUNT, RESET, RESET_ICON};
use crate::commands::{ClockCmd, Command};
use crate::gfx::{ts, Align, TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui, WidgetId};
use notchi_core::datetime::fmt_countdown;
use notchi_core::fade::Glide;
use notchi_core::geom::{lerp, palette, Color, Rect};
use notchi_core::i18n::Text;
use notchi_core::stopclock::{fmt_elapsed, fmt_tenth, Choice, PRESETS};

// Textos de la interfaz.
const FOCUS: Text = Text::new("Enfoque", "Focus");
const TIMER: Text = Text::new("Temporizador", "Timer");
const WATCH: Text = Text::new("Cronómetro", "Stopwatch");
const MINUTES: Text = Text::new("min", "min");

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
/// Lo que tarda en salir o irse el botón de reiniciar.
const STEP_S: f64 = 0.15;
/// Las duraciones a un clic, en una sola tira que acaba en "min".
const STRIP: (f32, f32, f32, f32) = (64.0, 98.0, 238.0, 22.0);
const STRIP_UNIT: f32 = 34.0;
/// Arrancar, a la derecha de la tira; en marcha se va al centro.
const TIMER_PLAY_X: f32 = 310.0;
/// Lo que tarda la página en pasar de elegir a contar.
const START_S: f64 = 0.22;

/// Lo que tarda algo en llegar a su sitio: sin animaciones, nada.
fn pace(ui: &Ui, secs: f64) -> f64 {
    if ui.input.calm {
        0.0
    } else {
        secs
    }
}

/// Lo que se mueve en la página.
#[derive(Debug, Default)]
pub struct ClocksUi {
    /// El resalte de los tres iconos.
    tab: Glide,
    /// 1 mientras se elige la duración, 0 con la cuenta empezada.
    setting: Glide,
    /// El resalte de la tira: dónde está, si se ve y en cuál fue la última.
    preset: Glide,
    preset_seen: Glide,
    preset_last: usize,
    /// El botón de reiniciar, y de cuál de los tres es.
    reset: Glide,
    reset_of: WidgetId,
    /// Lo anchas que son las píldoras de las fases.
    phases: Glide,
}

impl ClocksUi {
    /// El botón de reiniciar, solo si hay algo que reiniciar. Devuelve si se
    /// ha pulsado.
    pub fn reset(&mut self, ui: &mut Ui, id: WidgetId, body: Rect, any: bool) -> bool {
        // El de otra página no se va ni entra: está o no está.
        let same = std::mem::replace(&mut self.reset_of, id) == id;
        let secs = if same { pace(ui, STEP_S) } else { 0.0 };
        let (seen, moving) = self.reset.toward(if any { 1.0 } else { 0.0 }, secs, ui.now);
        if moving {
            ui.request_anim();
        }
        if seen <= 0.0 {
            return false;
        }
        let r = Rect::new(body.x + RESET.0, body.y + RESET.1, RESET.2, RESET.3);
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * seen);
        let hits = ui.hits.len();
        let clicked = ui.icon_button(id, r, Icon::Reset, palette::TEXT_DIM, RESET_ICON).clicked;
        // Yéndose ya no se pulsa.
        if !any {
            ui.hits.truncate(hits);
        }
        ui.c.set_alpha(alpha);
        clicked && any
    }

    /// Lo anchas que van las píldoras de las fases, camino de `to`.
    pub fn phase_width(&mut self, ui: &mut Ui, to: f32) -> f32 {
        let (wide, moving) = self.phases.toward(to, pace(ui, TAB_S), ui.now);
        if moving {
            ui.request_anim();
        }
        wide
    }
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
    let (t, moving) = st.ui.clocks.tab.toward(st.clocks.chosen.index() as f32, pace(ui, TAB_S), ui.now);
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
    if st.ui.clocks.reset(ui, wid("clocks.timer.reset"), body, !free || t.rang()) {
        cmds.push(ClockCmd::ResetTimer);
    }
    // Empezada la cuenta, la duración ya no se toca: los de quitar y poner y la
    // tira se van, y el de pausar se queda solo en el centro.
    let (seen, moving) = st.ui.clocks.setting.toward(if free { 1.0 } else { 0.0 }, pace(ui, START_S), ui.now);
    if moving {
        ui.request_anim();
    }
    if seen > 0.0 {
        let (alpha, hits) = (ui.c.alpha(), ui.hits.len());
        ui.c.set_alpha(alpha * seen);
        for (id, r, icon, to) in [
            ("clocks.timer.less", LESS, Icon::Minus, minutes - 1),
            ("clocks.timer.more", MORE, Icon::Plus, minutes + 1),
        ] {
            if ui.icon_button(wid(id), at(r), icon, palette::TEXT_DIM, STEP_ICON).clicked && free {
                cmds.push(ClockCmd::SetMinutes(to));
            }
        }
        // Se va antes de que el de pausar le pase por encima.
        ui.c.set_alpha(alpha * seen * seen * seen);
        if let Some(m) = strip(ui, &mut st.ui.clocks, at(STRIP), minutes, color) {
            if free {
                cmds.push(ClockCmd::SetMinutes(m));
            }
        }
        ui.c.set_alpha(alpha);
        if !free {
            ui.hits.truncate(hits);
        }
    }
    if free {
        let notches = ui.wheel_in(at(COUNT));
        if notches != 0.0 {
            cmds.push(ClockCmd::Turn(notches));
        }
    }
    let play = if running { Icon::Pause } else { Icon::Play };
    let mut play_at = at(pomodoro::PLAY_PILL);
    play_at.x = lerp(play_at.x, body.x + TIMER_PLAY_X, seen);
    if ui
        .pill(wid("clocks.timer.play"), play_at, "", Some(play), PillStyle::Primary(color))
        .clicked
    {
        cmds.push(ClockCmd::ToggleTimer);
    }
    st.cmds.extend(cmds.into_iter().map(Command::Clock));
}

/// La tira de duraciones, con el resalte en `minutes` si es una de ellas.
/// Devuelve la que se haya pulsado.
fn strip(ui: &mut Ui, s: &mut ClocksUi, r: Rect, minutes: u32, color: Color) -> Option<u32> {
    let cell = (r.w - STRIP_UNIT) / PRESETS.len() as f32;
    let spot = |i: f32| Rect::new(r.x + i * cell, r.y, cell, r.h);
    let chosen = PRESETS.iter().position(|m| *m == minutes);
    // Con otra duración el resalte se apaga donde estaba.
    s.preset_last = chosen.unwrap_or(s.preset_last);
    let (t, sliding) = s.preset.toward(s.preset_last as f32, pace(ui, TAB_S), ui.now);
    let (lit, fading) = s
        .preset_seen
        .toward(if chosen.is_some() { 1.0 } else { 0.0 }, pace(ui, STEP_S), ui.now);
    if sliding || fading {
        ui.request_anim();
    }
    ui.c.fill_rrect(r, r.h / 2.0, palette::SURFACE);
    if lit > 0.0 {
        ui.c.fill_rrect(spot(t).inset(1.5, 1.5), r.h / 2.0 - 1.5, color.with_alpha(0.24 * lit));
    }
    let style = TextStyle::new(ts::FOOTNOTE).weight(Weight::Semibold).center().tabular();
    let mut picked = None;
    for (i, m) in PRESETS.into_iter().enumerate() {
        let at = spot(i as f32);
        let resp = ui.button(wid_n("clocks.timer.preset", m as u64), at);
        if resp.clicked {
            picked = Some(m);
        }
        let on = (1.0 - (t - i as f32).abs()).max(0.0) * lit;
        let rest = if resp.hovered { palette::TEXT } else { palette::TEXT_DIM };
        for (color, seen) in [(rest, 1.0 - on), (color, on)] {
            if seen > 0.0 {
                ui.c.text(&m.to_string(), at, &style.color(color.with_alpha(color.a * seen)));
            }
        }
    }
    // Un poco hacia dentro, que el borde de la tira es redondo.
    let unit = Rect::new(r.right() - STRIP_UNIT, r.y, STRIP_UNIT - 4.0, r.h);
    ui.c.text(
        &MINUTES.to_string(),
        unit,
        &TextStyle::new(ts::FOOTNOTE).color(palette::TEXT_DIM).center(),
    );
    picked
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
    if st.ui.clocks.reset(ui, wid("clocks.watch.reset"), body, elapsed > 0.0) {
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
    fn the_strip_and_the_play_button_stand_in_the_middle_together() {
        let end = TIMER_PLAY_X + pomodoro::PLAY_PILL.2;
        assert!(STRIP.0 + STRIP.2 < TIMER_PLAY_X);
        assert_eq!(PAGE_CENTER - STRIP.0, end - PAGE_CENTER);
        assert_eq!(STRIP.1, pomodoro::PLAY_PILL.1);
        // Por debajo empieza la zona que despliega la barra de iconos.
        assert!(STRIP.1 + STRIP.3 < crate::pages::header::DOTS_TOP);
        assert_eq!(pomodoro::PLAY_PILL.0 + pomodoro::PLAY_PILL.2 / 2.0, PAGE_CENTER);
    }
}
