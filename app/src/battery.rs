//! La batería del PC, como la quiera el usuario: el anillo de siempre o una de
//! las tres del dock de Rusty Files (el bloque, la pila, la pila con el
//! porcentaje). La misma en la barra de estado y en el notch cerrado.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::PowerState;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::settings::BatteryStyle;

/// Diámetro del anillo (dp) y su grosor.
pub const RING_D: f32 = 15.0;
const RING_W: f32 = 2.5;
/// Hasta este porcentaje queda poca: el anillo se pone rojo.
pub const LOW: u8 = 20;
/// Los dos avisos del bloque y de la pila, como en Rusty Files.
const WARN: u8 = 25;
const CRITICAL: u8 = 15;

const BLOCK: (f32, f32) = (31.0, 15.0);
const BLOCK_RADIUS: f32 = 5.0;
const SYMBOL: (f32, f32) = (21.0, 10.5);
/// La pila con el porcentaje debajo: la pila, y el ancho de todo.
const LEVEL: (f32, f32) = (17.0, 8.5);
const LEVEL_W: f32 = 25.0;

/// Si queda poca batería y no está cargando.
pub fn is_low(p: &PowerState) -> bool {
    p.has_battery && !p.charging && p.percent.is_some_and(|pct| pct <= LOW)
}

/// Lo que ocupa a lo ancho.
pub fn width(style: BatteryStyle) -> f32 {
    match style {
        BatteryStyle::Ring | BatteryStyle::Rusty => RING_D,
        BatteryStyle::Block => BLOCK.0,
        BatteryStyle::Symbol => SYMBOL.0,
        BatteryStyle::Level => LEVEL_W,
    }
}

/// Verde, naranja o rojo; con el cargador puesto, siempre verde.
fn tone(p: &PowerState, pct: u8) -> Color {
    if p.charging || p.ac_online || pct > WARN {
        palette::GREEN
    } else if pct > CRITICAL {
        palette::ORANGE
    } else {
        palette::RED
    }
}

/// La batería centrada en `c`. Nada en un PC sin batería.
pub fn draw(ui: &mut Ui, p: &PowerState, style: BatteryStyle, c: Point) {
    let Some(pct) = p.percent.filter(|_| p.has_battery) else { return };
    match style {
        BatteryStyle::Ring | BatteryStyle::Rusty => ring(ui, p, pct, c),
        BatteryStyle::Block => block(ui, p, pct, c),
        BatteryStyle::Symbol => pile(ui, p, pct, Rect::from_center(c, SYMBOL.0, SYMBOL.1), palette::TEXT),
        BatteryStyle::Level => {
            let r = Rect::from_center(Point::new(c.x, c.y - 4.5), LEVEL.0, LEVEL.1);
            pile(ui, p, pct, r, tone(p, pct));
            let text = Rect::from_center(Point::new(c.x, c.y + 5.5), LEVEL_W + 4.0, 10.0);
            let st = TextStyle::new(8.0).weight(Weight::Semibold).center().tabular();
            ui.c.text(&notchi_core::i18n::percent(pct as u32), text, &st);
        }
    }
}

/// El anillo: verde (rojo si queda poca), con el rayo dentro mientras carga.
fn ring(ui: &mut Ui, p: &PowerState, pct: u8, c: Point) {
    let fill = if is_low(p) { palette::RED } else { palette::GREEN };
    ui.c.ring(c, RING_D / 2.0, RING_W, pct as f32 / 100.0, fill.with_alpha(0.28), fill);
    if p.charging {
        ui.c.icon(Icon::Bolt, Rect::from_center(c, 8.0, 8.0), Color::white(0.95));
    }
}

/// El bloque: se llena de izquierda a derecha, con el número encima y el rayo
/// al lado mientras carga.
fn block(ui: &mut Ui, p: &PowerState, pct: u8, c: Point) {
    let r = Rect::from_center(c, BLOCK.0, BLOCK.1);
    let fill = tone(p, pct);
    ui.c.fill_rrect(r, BLOCK_RADIUS, fill.with_alpha(0.32));
    ui.c.clip(Rect::new(r.x, r.y, r.w * pct as f32 / 100.0, r.h));
    ui.c.fill_rrect(r, BLOCK_RADIUS, fill);
    ui.c.unclip();
    let st = TextStyle::new(10.5).weight(Weight::Bold).tabular().color(palette::ON_ACCENT);
    let text = pct.to_string();
    let w = ui.c.measure(&text, &st, r.w).0;
    let bolt = if p.charging { 8.0 } else { 0.0 };
    let x = c.x - (w + bolt) / 2.0;
    ui.c.text(&text, Rect::new(x, r.y, w + 2.0, r.h), &st);
    if p.charging {
        let at = Rect::from_center(Point::new(x + w + 4.0, c.y), 9.0, 9.0);
        ui.c.icon(Icon::Bolt, at, palette::ON_ACCENT);
    }
}

/// Una pila en `r` con lo que le queda, y el rayo encima mientras carga.
fn pile(ui: &mut Ui, p: &PowerState, pct: u8, r: Rect, color: Color) {
    let nub = 2.0;
    let body = Rect::new(r.x, r.y, r.w - nub - 0.5, r.h);
    ui.c.stroke_rrect(body.inset(0.6, 0.6), r.h * 0.3, color.mul_alpha(0.55), 1.2);
    ui.c.fill_rrect(
        Rect::new(r.right() - nub, r.center().y - r.h * 0.2, nub, r.h * 0.4),
        nub / 2.0,
        color.mul_alpha(0.55),
    );
    let inner = body.inset(2.2, 2.2);
    let w = (inner.w * pct as f32 / 100.0).max(1.5);
    // Cargando, lo lleno se apaga un poco para que se vea el rayo.
    let fill = if p.charging { color.mul_alpha(0.45) } else { color };
    ui.c.fill_rrect(Rect::new(inner.x, inner.y, w, inner.h), 1.2, fill);
    if p.charging {
        let d = r.h + 1.0;
        ui.c.icon(Icon::Bolt, Rect::from_center(body.center(), d, d), palette::TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(percent: Option<u8>, charging: bool) -> PowerState {
        PowerState {
            has_battery: true,
            charging,
            percent,
            ac_online: charging,
        }
    }

    #[test]
    fn it_is_low_only_off_the_charger() {
        assert!(is_low(&power(Some(LOW), false)));
        assert!(!is_low(&power(Some(LOW), true)), "cargando");
        assert!(!is_low(&power(Some(LOW + 1), false)));
        assert!(!is_low(&power(None, false)), "sin porcentaje no se sabe");
        assert!(!is_low(&PowerState::default()), "un PC sin batería");
    }

    #[test]
    fn the_tone_warns_twice_and_never_on_the_charger() {
        let at = |pct, charging| tone(&power(Some(pct), charging), pct);
        assert_eq!(at(26, false), palette::GREEN);
        assert_eq!(at(25, false), palette::ORANGE);
        assert_eq!(at(15, false), palette::RED);
        assert_eq!(at(5, true), palette::GREEN);
    }
}
