//! La página Agentes: cada ayudante de IA conectado con su mascota, lo que
//! hace y lo que lleva gastado. Con uno solo se ve entero; con varios, cada uno
//! en su casilla, y un clic lo abre. Las cifras las busca
//! `services::agent_usage`, solo mientras se mira la página.

use super::devices::{faded, places, AREA, ROW_R, TILE_R, TURN_S, TURN_X};
use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::draw_look;
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, Ui};
use crate::winfmt;
use notchi_core::agent::{took_text, Act, Status, Who};
use notchi_core::agent_hooks::Helper;
use notchi_core::cliphist::age_label;
use notchi_core::fade::Fade;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::{percent, Text};
use notchi_core::mascot::{Pose, MORPH_S};
use notchi_core::settings::DeviceView;
use notchi_core::usage::{tokens_text, Limit, LimitsState, Usage};
use notchi_core::visit::{Visits, STAY_FPS};
use notchi_core::{t, tf};

const EMPTY: Text = Text::new(
    "Conecte sus ayudantes de IA en Configuración > Ayudantes de IA",
    "Connect your AI helpers in Settings > AI helpers",
);
/// Cada cuánto se vuelven a pedir las cifras (s).
pub const AGAIN_S: f64 = 3.0;
/// Los que caben.
const MOST: usize = 6;
/// Lo que sigue contenta la mascota cuando el suyo acaba (s).
const HAPPY_S: f64 = 60.0;
/// El cuerpo sobre el que se dibuja una mascota.
const FACE: (f32, f32) = (150.0, 30.0);
/// De cerca: la columna de la mascota, y las de cada fila.
const LEFT_W: f32 = 108.0;
const LABEL_W: f32 = 68.0;
const VALUE_W: f32 = 98.0;
const BAR_H: f32 = 5.0;
/// Desde cuánto se pone naranja una barra, y roja.
const HIGH: f32 = 0.75;
const FULL: f32 = 0.92;
/// Desde cuándo se dice de hace cuánto son los límites (segundos).
const OLD_S: i64 = 15 * 60;

/// La cara de uno: la de lo que hace, o la de descansar.
#[derive(Debug)]
struct Face {
    who: Who,
    visits: Visits,
    /// Desde cuándo descansa, y la cara que tenía.
    rest: Option<(f64, Pose)>,
}

/// Lo que la página recuerda entre fotogramas.
#[derive(Debug)]
pub struct AgentsUi {
    open: Option<Who>,
    turn: Fade,
    faces: Vec<Face>,
    asked: f64,
}

impl Default for AgentsUi {
    fn default() -> Self {
        Self {
            open: None,
            turn: Fade::still(0.0),
            faces: Vec::new(),
            asked: f64::NEG_INFINITY,
        }
    }
}

impl AgentsUi {
    /// Otra vez todos, sin deslizarse: el notch se acaba de abrir.
    pub fn back(&mut self) {
        *self = Self::default();
    }
}

/// Un ayudante, con lo que se sabe de él.
struct One {
    who: Who,
    name: String,
    status: Option<Status>,
    usage: Option<Usage>,
    /// Claude Code, sin permiso para leer sus límites.
    no_limits: bool,
}

impl One {
    fn act(&self) -> Option<Act> {
        self.status.as_ref()?.act
    }

    fn waits(&self) -> bool {
        self.act() == Some(Act::Wait)
    }

    fn folder(&self) -> &str {
        let seen = self.status.as_ref().map(|s| s.folder.as_str()).filter(|f| !f.is_empty());
        seen.or(self.usage.as_ref().map(|u| u.folder.as_str())).unwrap_or("")
    }

    /// "Escribe", o cuánto hace que descansa. Con `long`, también desde cuándo
    /// trabaja.
    fn doing(&self, now: f64, wall: i64, long: bool) -> String {
        let Some(s) = &self.status else {
            return match self.usage.as_ref().map(|u| u.at).filter(|at| *at > 0) {
                Some(at) => tf!("Inactivo · {}", "Idle · {}", age_label(wall, at)),
                None => t!("Inactivo", "Idle").into(),
            };
        };
        let ago = (now - s.since).max(0.0);
        let Some(act) = s.act else {
            return tf!("Acabó · {}", "Done · {}", age_label(ago as i64, 0));
        };
        let word = match act {
            Act::Read => t!("Lee", "Reading"),
            Act::Write => t!("Escribe", "Writing"),
            Act::Run => t!("Ejecuta", "Running"),
            Act::Web => t!("Busca", "Searching"),
            Act::Wait => t!("Le espera", "Needs you"),
            _ => t!("Piensa", "Thinking"),
        };
        if long && ago >= 1.0 {
            format!("{word} · {}", took_text(ago as u32))
        } else {
            word.into()
        }
    }
}

/// Los conectados, en su orden de siempre.
fn all_of(st: &AppState) -> Vec<One> {
    let s = &st.settings;
    let built = Helper::ALL.into_iter().filter(|h| s.agent_links.get(*h));
    let own = s
        .custom_helpers
        .iter()
        .filter(|c| c.on)
        .map(|c| (c.who(), c.shown_name().to_string()));
    let one = |(who, name): (Who, String)| One {
        who,
        name,
        status: st.agents.status(who, st.now),
        usage: match who {
            Who::Built(h) => st.usage.iter().find(|(u, _)| *u == h).map(|(_, u)| u.clone()),
            Who::Own(_) => None,
        },
        no_limits: who == Who::Built(Helper::Claude) && !s.claude_limits,
    };
    built.map(|h| (Who::Built(h), h.name().to_string())).chain(own).map(one).collect()
}

fn key(who: Who) -> u64 {
    match who {
        Who::Built(h) => h as u64,
        Who::Own(k) => k | 1 << 63,
    }
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let area = Rect::new(area.x + AREA.0, area.y + AREA.1, AREA.2, AREA.3);
    let list = all_of(st);
    if list.is_empty() {
        let style = TextStyle::new(12.0).color(palette::TEXT_DIM).center();
        ui.c.text(&EMPTY, area, &style);
        return;
    }
    let mut au = std::mem::take(&mut st.ui.agents);
    if ui.now - au.asked >= AGAIN_S {
        au.asked = ui.now;
        st.cmd(Command::WantUsage);
    }
    // Para volver a pedirlas, y que "3 min" pase a "4 min".
    ui.request_live_fps(1.0);
    au.faces.retain(|f| list.iter().any(|o| o.who == f.who));
    if let [one] = list.as_slice() {
        detail(ui, st, &mut au, area, one, false);
        st.ui.agents = au;
        return;
    }
    let k = if ui.input.calm { au.turn.at(f64::MAX) } else { au.turn.at(ui.now) };
    if !ui.input.calm && !au.turn.done(ui.now) {
        ui.request_anim();
    }
    // Como en Dispositivos: se va una vista y luego viene la otra.
    match au.open.and_then(|w| list.iter().find(|o| o.who == w)) {
        Some(one) if k > 0.5 => {
            let a = k * 2.0 - 1.0;
            let back = faded(ui, a, TURN_X * (1.0 - a), |ui| detail(ui, st, &mut au, area, one, true));
            if back {
                au.turn.aim(0.0, TURN_S, ui.now);
                ui.request_repaint();
            }
        }
        one => {
            if one.is_none() {
                au.turn = Fade::still(0.0);
            }
            if k <= 0.0 {
                au.open = None;
            }
            let a = 1.0 - k * 2.0;
            let picked = faded(ui, a, -TURN_X * (1.0 - a), |ui| all(ui, st, &mut au, area, &list));
            if let Some(who) = picked {
                au.open = Some(who);
                au.turn = Fade::still(0.0);
                au.turn.aim(1.0, TURN_S, ui.now);
                ui.request_repaint();
            }
        }
    }
    st.ui.agents = au;
}

/// Todos; devuelve el que se pulsa.
fn all(ui: &mut Ui, st: &AppState, au: &mut AgentsUi, area: Rect, list: &[One]) -> Option<Who> {
    let (places, tiles) = places(list.len(), DeviceView::Tiles, area);
    let wall = crate::clock::unix_now();
    let dy = tile_drop(list.iter().map(|o| shown_context(st, o).is_some()));
    let mut picked = None;
    for (one, r) in list.iter().take(MOST).zip(places) {
        let radius = if tiles { TILE_R } else { ROW_R };
        let resp = ui.tile(wid_n("agent.tile", key(one.who)), r, radius, palette::SURFACE, |ui, lit| {
            if tiles {
                tile(ui, st, au, one, r, dy, lit, wall);
            } else {
                row(ui, st, au, one, r, wall);
            }
        });
        if resp.clicked {
            picked = Some(one.who);
        }
    }
    picked
}

/// Cuánto baja lo de las casillas: un poco si ninguna lleva barra debajo. Todas
/// lo mismo; si cada una mirara la suya, no quedarían a la misma altura.
fn tile_drop(bars: impl IntoIterator<Item = bool>) -> f32 {
    if bars.into_iter().any(|bar| bar) {
        0.0
    } else {
        6.0
    }
}

/// Una casilla: la mascota, el nombre, lo que hace y lo lleno que está.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut Ui, st: &AppState, au: &mut AgentsUi, one: &One, r: Rect, dy: f32, lit: f32, wall: i64) {
    let cx = r.center().x;
    face(ui, st, au, one, Point::new(cx, r.y + 16.0 + dy), 0.82);
    let line = |y: f32| Rect::new(r.x + 6.0, r.y + y + dy, r.w - 12.0, 16.0);
    let name = TextStyle::new(11.5).weight(Weight::Semibold).color(palette::TEXT).center();
    ui.c.text(&one.name, line(29.0), &name);
    let small = TextStyle::new(10.5).color(state_ink(one)).center();
    ui.c.text(&one.doing(st.now, wall, false), line(43.5), &small);
    if let Some(share) = shown_context(st, one) {
        let bar = Rect::new(r.x + 12.0, r.bottom() - 11.0, r.w - 24.0 - 26.0, 4.0);
        meter(ui, wid_n("agent.bar", key(one.who)), bar, share);
        let text = percent((share * 100.0).round() as u32);
        let at = Rect::new(r.right() - 12.0 - 30.0, bar.center().y - 7.0, 30.0, 14.0);
        ui.c.text(&text, at, &TextStyle::new(10.0).color(palette::TEXT_DIM).tabular().right());
    }
    let more = Rect::from_center(Point::new(r.right() - 11.0, r.y + 11.0), 9.0, 9.0);
    ui.c.icon(Icon::ChevronRight, more, palette::TEXT_DIM.mul_alpha(lit));
}

/// Una fila, cuando son más: lo mismo, seguido.
fn row(ui: &mut Ui, st: &AppState, au: &mut AgentsUi, one: &One, r: Rect, wall: i64) {
    let cy = r.center().y;
    face(ui, st, au, one, Point::new(r.x + 19.0, cy), 0.5);
    let right = match shown_context(st, one) {
        Some(share) => percent((share * 100.0).round() as u32),
        None => one.doing(st.now, wall, false),
    };
    let style = TextStyle::new(10.5).color(state_ink(one)).tabular().right();
    let w = ui.c.measure(&right, &style, 90.0).0 + 2.0;
    ui.c.text(&right, Rect::new(r.right() - 8.0 - w, r.y, w, r.h), &style);
    let name = TextStyle::new(11.5).weight(Weight::Semibold).color(palette::TEXT);
    ui.c.text(&one.name, Rect::new(r.x + 45.0, r.y, r.w - 45.0 - w - 14.0, r.h), &name);
}

fn state_ink(one: &One) -> Color {
    if one.waits() {
        palette::ORANGE
    } else {
        palette::TEXT_DIM
    }
}

fn shown_context(st: &AppState, one: &One) -> Option<f32> {
    let context = one.usage.as_ref().and_then(|u| u.context);
    context.filter(|_| st.settings.agent_page.context).map(|c| c.share())
}

/// La mascota de `one` con su centro en `at`, a escala `k`.
fn face(ui: &mut Ui, st: &AppState, au: &mut AgentsUi, one: &One, at: Point, k: f32) {
    let now = ui.now;
    let i = match au.faces.iter().position(|f| f.who == one.who) {
        Some(i) => i,
        None => {
            let mut visits = Visits::default();
            visits.here = true;
            au.faces.push(Face {
                who: one.who,
                visits,
                rest: None,
            });
            au.faces.len() - 1
        }
    };
    let f = &mut au.faces[i];
    let pose = match one.act() {
        Some(act) => {
            f.rest = None;
            f.visits.stay(act, now);
            ui.request_live_fps(STAY_FPS);
            f.visits.showing().map_or(Pose::awake(), |v| v.pose(now, (0.0, 0.0)))
        }
        None => {
            let since = one.status.as_ref().map(|s| s.since);
            let rested = if since.is_some_and(|s| st.now - s < HAPPY_S) {
                Pose::happy()
            } else {
                Pose {
                    asleep: 1.0,
                    ..Pose::awake()
                }
            };
            let working = f.visits.showing().map(|v| v.pose(now, (0.0, 0.0)));
            f.visits.clear();
            let (from, was) = *f.rest.get_or_insert((now, working.unwrap_or(rested)));
            let t = ((now - from) / MORPH_S) as f32;
            if t < 1.0 {
                ui.request_anim();
            }
            was.toward(rested, t)
        }
    };
    let look = st.settings.mascot_look(Some(one.who));
    let outer = ui.c.save_transform();
    ui.c.scale_about(at, k);
    draw_look(ui, Rect::from_center(at, FACE.0, FACE.1), pose, look.kind, look.tint);
    ui.c.restore_transform(outer);
}

/// Una barra que se llena: blanca, y de aviso cuando queda poco.
fn meter(ui: &mut Ui, id: crate::ui::WidgetId, r: Rect, share: f32) {
    let k = ui.ease(id, share, share, 0.3).clamp(0.0, 1.0);
    let ink = match share {
        s if s >= FULL => palette::RED,
        s if s >= HIGH => palette::ORANGE,
        _ => Color::white(0.85),
    };
    ui.c.fill_rrect(r, r.h / 2.0, palette::TRACK);
    if k > 0.0 {
        ui.c.fill_rrect(Rect::new(r.x, r.y, (r.w * k).max(r.h), r.h), r.h / 2.0, ink);
    }
}

/// Una fila de cerca.
enum Line {
    /// Un nombre, lo lleno que está, su cifra y lo que la acompaña.
    Meter(&'static str, String, f32, String, String),
    Plain(String, String),
    /// Los límites que no hay, y por qué.
    Quiet(&'static str),
    /// Los que no se leen: un clic lleva a los ajustes.
    Off,
}

fn limit_name(l: &Limit) -> String {
    match l.minutes {
        300 => t!("5 horas", "5 hours").into(),
        10_080 => t!("Semana", "Week").into(),
        1440 => t!("Día", "Day").into(),
        m => tf!("Cada {}", "Every {}", took_text(m * 60)),
    }
}

/// Cuándo vuelve a cero: la hora, o el día si falta más de uno.
fn resets_text(st: &AppState, l: &Limit, wall: i64) -> String {
    let left = l.resets_at - wall;
    let at = st.local.add_minutes((left + st.local.second as i64) / 60);
    if left < 86_400 {
        winfmt::time_short(&at, st.settings.time_format)
    } else {
        winfmt::weekday_short(&at)
    }
}

/// "hace 2 h", corto: va junto a la cifra.
fn ago_text(s: i64) -> String {
    match s {
        s if s < 3600 => tf!("hace {} min", "{} min ago", s / 60),
        s if s < 86_400 => tf!("hace {} h", "{} h ago", s / 3600),
        s => tf!("hace {} d", "{} d ago", s / 86_400),
    }
}

fn lines_of(st: &AppState, one: &One, wall: i64) -> Vec<Line> {
    let show = &st.settings.agent_page;
    let Some(u) = &one.usage else { return Vec::new() };
    let mut lines = Vec::new();
    if let Some(c) = u.context.filter(|_| show.context) {
        let of = format!("/ {}", tokens_text(c.size));
        lines.push(Line::Meter(
            "agent.context",
            t!("Contexto", "Context").into(),
            c.share(),
            tokens_text(c.used),
            of,
        ));
    }
    if show.limits {
        let first = "agent.short";
        for (id, l) in [first, "agent.long"].into_iter().zip(&u.limits) {
            let value = percent(l.used.round().max(0.0) as u32);
            // Si son de hace rato, eso importa más que cuándo vuelven a cero.
            let until = match wall - u.limits_at {
                s if id == first && s >= OLD_S => ago_text(s),
                _ => tf!("hasta {}", "until {}", resets_text(st, l, wall)),
            };
            lines.push(Line::Meter(id, limit_name(l), l.share(), value, until));
        }
        if one.no_limits {
            lines.push(Line::Off);
        } else if one.who == Who::Built(Helper::Claude) && u.limits.is_empty() {
            lines.push(Line::Quiet(match u.limits_state {
                LimitsState::Waiting => t!("Leyendo…", "Reading…"),
                LimitsState::SignedOut => t!("Lance: claude auth login", "Run: claude auth login"),
                LimitsState::NoProgram => t!("Falta Claude Code", "Claude Code not found"),
                LimitsState::Failed => t!("Ahora no se puede", "Not available now"),
                LimitsState::Fine => t!("No se encontró un plan", "No plan found"),
            }));
        }
    }
    if show.tokens {
        let value = tf!(
            "{} hoy · {} en 5 h",
            "{} today · {} in 5 h",
            tokens_text(u.today),
            tokens_text(u.recent)
        );
        lines.push(Line::Plain(t!("Tokens", "Tokens").into(), value));
    }
    lines
}

/// Uno de cerca; devuelve si hay que volver a todos.
fn detail(ui: &mut Ui, st: &mut AppState, au: &mut AgentsUi, area: Rect, one: &One, several: bool) -> bool {
    let wall = crate::clock::unix_now();
    let back = several && {
        let arrow = Rect::new(area.x - 4.0, area.y + 2.0, 26.0, 26.0);
        ui.icon_button(wid("agent.back"), arrow, Icon::ChevronLeft, palette::TEXT_DIM, 14.0)
            .clicked
    };
    // A la izquierda, él: su mascota, su nombre, lo que hace y dónde.
    let cx = area.x + LEFT_W / 2.0;
    let folder = one.folder().to_string();
    let dy = if folder.is_empty() { 5.0 } else { 0.0 };
    face(ui, st, au, one, Point::new(cx, area.y + 15.0 + dy), 1.0);
    let line = |y: f32| Rect::new(area.x, area.y + y + dy, LEFT_W, 16.0);
    let name = TextStyle::new(13.0).weight(Weight::Semibold).color(palette::TEXT).center();
    ui.c.text(&one.name, line(31.0), &name);
    let small = TextStyle::new(11.0).color(state_ink(one)).center();
    ui.c.text(&one.doing(st.now, wall, true), line(46.0), &small);
    if !folder.is_empty() {
        let faint = TextStyle::new(10.5).color(palette::TEXT_FAINT).center();
        ui.c.text(&folder, line(60.0), &faint);
    }

    // A la derecha, lo que lleva gastado.
    let right = Rect::new(area.x + LEFT_W + 14.0, area.y, area.w - LEFT_W - 14.0, area.h);
    let lines = lines_of(st, one, wall);
    if lines.is_empty() {
        let readable = matches!(one.who, Who::Built(h) if crate::services::agent_usage::READABLE.contains(&h));
        let text = if !readable {
            tf!(
                "{} no guarda en este PC cifras que se puedan leer.",
                "{} keeps no figures on this PC that can be read.",
                one.name
            )
        } else if one.usage.is_none() {
            t!("Leyendo…", "Reading…").into()
        } else {
            t!("Nada que enseñar todavía", "Nothing to show yet").into()
        };
        let style = TextStyle::new(12.0).color(palette::TEXT_DIM).wrap().center();
        let h = ui.c.measure(&text, &style, right.w).1.min(right.h);
        ui.c.text(&text, Rect::new(right.x, right.center().y - h / 2.0, right.w, h + 2.0), &style);
        return back;
    }
    let pitch = (right.h / lines.len() as f32).min(23.0);
    let top = right.center().y - pitch * lines.len() as f32 / 2.0;
    let label = TextStyle::new(11.5).color(palette::TEXT_DIM);
    let value = TextStyle::new(11.5).weight(Weight::Semibold).color(palette::TEXT).tabular().right();
    for (i, l) in lines.iter().enumerate() {
        let r = Rect::new(right.x, top + i as f32 * pitch, right.w, pitch);
        let name = Rect::new(r.x, r.y, LABEL_W, r.h);
        let rest = Rect::new(r.x + LABEL_W, r.y, r.w - LABEL_W, r.h);
        match l {
            Line::Meter(id, title, share, text, after) => {
                ui.c.text(title, name, &label);
                let bar = Rect::new(rest.x, r.center().y - BAR_H / 2.0, rest.w - VALUE_W, BAR_H);
                meter(ui, wid_n(id, key(one.who)), bar, *share);
                let quiet = TextStyle::new(11.0).color(palette::TEXT_DIM).tabular().right();
                let w = ui.c.measure(after, &quiet, VALUE_W).0 + 1.0;
                ui.c.text(after, Rect::new(r.right() - w, r.y, w, r.h), &quiet);
                let left = VALUE_W - w - 4.0;
                ui.c.text(text, Rect::new(r.right() - VALUE_W, r.y, left, r.h), &value);
            }
            Line::Plain(title, text) => {
                ui.c.text(title, name, &label);
                ui.c.text(text, rest, &value);
            }
            Line::Quiet(text) => {
                ui.c.text(t!("Límites", "Limits"), name, &label);
                ui.c.text(text, rest, &TextStyle::new(11.5).color(palette::TEXT_DIM).right());
            }
            Line::Off => {
                ui.c.text(t!("Límites", "Limits"), name, &label);
                let resp = ui.interact(wid("agent.limits"), rest, CursorKind::Hand);
                let ink = if resp.hovered { palette::TEXT } else { palette::TEXT_DIM };
                let text = t!("Activar en Configuración", "Turn on in Settings");
                ui.c.text(text, rest, &TextStyle::new(11.5).color(ink).right());
                if resp.clicked {
                    st.cmd(Command::OpenAgentSettings);
                }
            }
        }
    }
    back
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bar_sets_the_height_of_every_tile() {
        assert_eq!(tile_drop([true, true, false]), 0.0);
        assert_eq!(tile_drop([false, true]), 0.0);
        assert!(tile_drop([false, false]) > 0.0, "sin barras, en medio");
    }
}
