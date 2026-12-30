//! Cómo está la batería del portátil: lo que cabe en ella frente a cuando era
//! nueva. Un botón en su panel lo dice, y al pulsarlo se ve cómo ha ido
//! bajando, en el sitio de los mandos. El informe entero de Windows, que es una
//! página, se abre en el navegador.

use super::{line, strong, PanelsUi, BETWEEN, PILL};
use crate::commands::Command;
use crate::icons::Icon;
use crate::shell::Uri;
use crate::state::AppState;
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::battery_life::Past;
use notchi_core::datetime::Date;
use notchi_core::fade::Glide;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n;
use notchi_core::panels::{Do, Power};
use notchi_core::svgpath::Seg;
use notchi_core::t;
use notchi_core::todo::fmt_month;

const HEAD: f32 = PILL + 8.0;
const BODY: f32 = 88.0;
pub const HEIGHT: f32 = HEAD + BODY;
/// La parte de los números, a la izquierda de la línea.
const NUMBERS: f32 = 0.47;
/// Lo que se desliza una cara al entrar (dp), y lo que tarda (s).
const SHIFT: f32 = 18.0;
const TURN_S: f64 = 0.22;
/// Lo que tarda la línea en dibujarse.
const DRAW_S: f64 = 0.5;
/// Los nombres de los meses, bajo la línea.
const MONTHS: f32 = 16.0;

#[derive(Debug, Default)]
pub struct HealthUi {
    pub open: bool,
    /// Si ya se pidió el informe.
    asked: bool,
    turn: Glide,
    drawn: Glide,
}

impl HealthUi {
    /// El panel se vuelve a abrir: quien lee es otro, y no lo ha leído.
    pub fn again(&mut self) {
        self.asked = false;
    }
}

/// Si se ve esto en lugar de los mandos.
pub fn shown(p: Option<&Power>, ui: &PanelsUi) -> bool {
    ui.health.open && p.is_some_and(|p| p.health().is_some())
}

/// Al pasar de una cara a la otra, la que entra viene de su lado.
pub fn moved(ui: &mut Ui, st: &mut AppState, area: Rect, shown: bool) -> Rect {
    let to = if shown { 1.0 } else { 0.0 };
    let left = to - ui.glide(&mut st.ui.panels.health.turn, to, TURN_S);
    Rect::new(area.x + SHIFT * left, area.y, area.w, area.h)
}

/// De verde a rojo: por debajo de la mitad ya pide otra.
fn color(pct: u8) -> Color {
    match pct {
        0..=49 => palette::RED,
        50..=69 => palette::ORANGE,
        _ => palette::GREEN,
    }
}

/// El botón de abajo a la izquierda. Si el fabricante no dice lo que cabía de
/// nueva, lleva al informe.
pub fn button(ui: &mut Ui, st: &mut AppState, area: Rect, p: &Power) {
    let health = p.health();
    let label = match health {
        Some(pct) => notchi_core::tf!("Salud {}", "Health {}", i18n::percent(pct)),
        None => t!("Informe de batería", "Battery report").to_string(),
    };
    let r = Rect::new(area.x, area.bottom() - PILL, ui.pill_width(&label, false, true), PILL);
    let id = wid("panel.health");
    if ui.pill(id, r, &label, None, PillStyle::Utility).clicked {
        match health {
            Some(_) => st.ui.panels.health.open = true,
            None => st.cmd(Command::OpenUri(Uri::BatteryReport)),
        }
        ui.request_repaint();
    }
    if health.is_none() {
        crate::tips::tip(ui, id, r, in_browser);
    }
}

fn in_browser() -> String {
    t!("Se abre en el navegador", "Opens in your browser").into()
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect, p: &Power) {
    let Some(pct) = p.health() else { return };
    let back = Rect::new(area.x - 6.0, area.y, PILL, PILL);
    let id = wid("panel.health.back");
    if ui.icon_button(id, back, Icon::ChevronLeft, palette::TEXT_DIM, 14.0).clicked {
        st.ui.panels.health.open = false;
        ui.request_repaint();
    }
    let label = t!("Informe completo", "Full report");
    let w = ui.pill_width(label, false, true);
    let full = Rect::new(area.right() - w, area.y, w, PILL);
    let id = wid("panel.health.report");
    if ui.pill(id, full, label, None, PillStyle::Utility).clicked {
        st.cmd(Command::OpenUri(Uri::BatteryReport));
    }
    crate::tips::tip(ui, id, full, in_browser);
    let title = Rect::new(back.right() + BETWEEN, area.y, full.x - back.right() - 2.0 * BETWEEN, PILL);
    ui.c.text(t!("Salud de la batería", "Battery health"), title, &strong(13.0));

    if p.past.is_none() && !st.ui.panels.health.asked {
        st.ui.panels.health.asked = true;
        st.cmd(Command::Panel(Do::BatteryPast));
    }
    let body = Rect::new(area.x, area.y + HEAD, area.w, BODY);
    numbers(ui, Rect::new(body.x, body.y, body.w * NUMBERS, body.h), pct, p.past.as_ref());
    let r = Rect::new(body.x + body.w * NUMBERS + 10.0, body.y, body.w * (1.0 - NUMBERS) - 10.0, body.h);
    let to = if p.past.is_some() { 1.0 } else { 0.0 };
    let drawn = ui.glide(&mut st.ui.panels.health.drawn, to, DRAW_S);
    chart(ui, r, p.past.as_ref(), color(pct), drawn);
}

/// Lo que queda de ella, y lo que dura según Windows.
fn numbers(ui: &mut Ui, r: Rect, pct: u8, past: Option<&Past>) {
    let big = strong(26.0).tabular();
    ui.c.text(&i18n::percent(pct), Rect::new(r.x, r.y - 4.0, r.w, 34.0), &big);
    let what = t!("de lo que cabía de nueva", "of what it held when new");
    ui.c.text(what, Rect::new(r.x, r.y + 29.0, r.w, 16.0), &line(12.0).color(palette::TEXT_DIM));
    let (full, new) = past.map_or((None, None), |p| (p.full_s, p.new_s));
    let rows = [
        full.map(|s| notchi_core::tf!("Llena: unas {}", "Full: about {}", lasts(s))),
        new.map(|s| notchi_core::tf!("Nueva: unas {}", "When new: about {}", lasts(s))),
    ];
    for (i, text) in rows.into_iter().flatten().enumerate() {
        let at = Rect::new(r.x, r.y + 54.0 + i as f32 * 17.0, r.w, 16.0);
        ui.c.text(&text, at, &line(11.5).color(palette::TEXT_FAINT).tabular());
    }
}

/// Redondeado a diez minutos: es un cálculo.
fn lasts(s: u32) -> String {
    let tens = (s + 300) / 600;
    match (tens / 6, tens % 6 * 10) {
        (0, m) => notchi_core::tf!("{} min", "{} min", m),
        (h, 0) => notchi_core::tf!("{} h", "{} h", h),
        (h, m) => notchi_core::tf!("{} h {} min", "{} h {} min", h, m),
    }
}

/// Lo más bajo que se dibuja: con poco gastado, la mitad de arriba, que es
/// donde pasa algo.
fn floor(points: &[(i64, u8)]) -> f32 {
    let low = points.iter().map(|p| p.1).min().unwrap_or(100);
    if low > 55 {
        50.0
    } else {
        0.0
    }
}

/// Los puntos en `r`, y solo la parte `drawn` de la línea (0 a 1).
fn track(points: &[(i64, u8)], r: Rect, drawn: f32) -> Vec<Point> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let days = (last.0 - first.0).max(1) as f32;
    let low = floor(points);
    let all = points.iter().map(|(day, pct)| {
        let x = r.x + r.w * (day - first.0) as f32 / days;
        Point::new(x, r.bottom() - r.h * (*pct as f32 - low) / (100.0 - low))
    });
    let end = r.x + r.w * drawn;
    let mut out: Vec<Point> = Vec::new();
    for p in all {
        if p.x > end {
            if let Some(a) = out.last().copied() {
                let t = (end - a.x) / (p.x - a.x);
                out.push(Point::new(end, a.y + (p.y - a.y) * t));
            }
            break;
        }
        out.push(p);
    }
    out
}

fn chart(ui: &mut Ui, r: Rect, past: Option<&Past>, ink: Color, drawn: f32) {
    let Some(points) = past.and_then(Past::line) else {
        let text = match past {
            None => t!("Leyendo…", "Reading…"),
            Some(_) => t!("Aún no hay historial", "No history yet"),
        };
        return ui.c.text(text, r, &line(12.0).color(palette::TEXT_FAINT).center());
    };
    let plot = Rect::new(r.x, r.y + 6.0, r.w - 4.0, r.h - MONTHS - 10.0);
    // De nueva: contra eso se mide.
    ui.c.line(
        Point::new(plot.x, plot.y),
        Point::new(plot.right(), plot.y),
        Color::white(0.12),
        1.0,
    );
    let line_at = track(points, plot, drawn);
    if let (Some(a), Some(b)) = (line_at.first(), line_at.last()) {
        let to = |p: &Point| Seg::LineTo(p.x, p.y);
        let mut segs = vec![Seg::MoveTo(a.x, a.y)];
        segs.extend(line_at[1..].iter().map(to));
        ui.c.path(&segs, None, Some((ink, 2.0)));
        ui.c.fill_circle(*b, 3.5, ink);
        segs.extend([Seg::LineTo(b.x, plot.bottom()), Seg::LineTo(a.x, plot.bottom()), Seg::Close]);
        ui.c.fill_path_fade(&segs, ink, plot.y, plot.bottom(), 0.22, 0.0);
    }
    let months = Rect::new(plot.x, r.bottom() - MONTHS, plot.w, MONTHS);
    let small = line(11.0).color(palette::TEXT_FAINT);
    let since = Date::from_days(points[0].0);
    ui.c.text(&fmt_month(since.year, since.month), months, &small.clone());
    ui.c.text(t!("hoy", "today"), months, &small.right());
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::battery_life::Capacity;
    use notchi_core::i18n::Lang;
    use notchi_core::panels::Kind;

    fn worn() -> Power {
        Power {
            capacity: Some(Capacity {
                design: 50000,
                full: 41000,
            }),
            ..Default::default()
        }
    }

    fn opened() -> PanelsUi {
        let mut p = PanelsUi::default();
        p.health.open = true;
        p
    }

    #[test]
    fn it_only_takes_the_place_of_the_controls_when_it_knows_something() {
        assert!(shown(Some(&worn()), &opened()));
        assert!(!shown(Some(&worn()), &PanelsUi::default()));
        assert!(!shown(Some(&Power::default()), &opened()), "sin lo que cabía de nueva");
        assert!(!shown(Some(&Power { alone: true, ..worn() }), &opened()), "un sobremesa");
        assert!(!shown(None, &opened()));
    }

    #[test]
    fn the_wireless_devices_make_room_for_it() {
        let mut st = AppState::new(Default::default(), Default::default());
        st.panels.power = Some(worn());
        st.ui.panels = opened();
        let h = super::super::height(Kind::Battery, &st.panels, &st.ui.panels);
        assert_eq!(h, super::super::TOP + HEIGHT + super::super::BOTTOM);
        assert_eq!(super::super::wireless::extra(Kind::Battery, &st), 0.0);
    }

    #[test]
    fn the_line_goes_from_side_to_side() {
        let r = Rect::new(10.0, 0.0, 100.0, 50.0);
        let points = [(0, 100), (50, 90), (100, 75)];
        let all = track(&points, r, 1.0);
        assert_eq!((all[0], all[2]), (Point::new(10.0, 0.0), Point::new(110.0, 25.0)));
        let half = track(&points, r, 0.25);
        assert_eq!((half.len(), half[1]), (2, Point::new(35.0, 5.0)), "a medio dibujar");
        let old = track(&[(0, 100), (10, 40), (20, 30)], r, 1.0);
        assert!(old.iter().all(|p| (0.0..=50.0).contains(&p.y)), "una muy gastada también cabe");
    }

    #[test]
    fn how_long_it_lasts_is_rounded() {
        let _en = i18n::scoped(Lang::En);
        assert_eq!([21_621, 26_373, 2_400].map(lasts), ["6 h", "7 h 20 min", "40 min"]);
    }
}
