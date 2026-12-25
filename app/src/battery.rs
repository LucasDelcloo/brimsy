//! La batería del PC, como la quiera el usuario: el anillo de siempre o una de
//! las tres del dock de Rusty Files (el bloque, la pila, la pila con el
//! porcentaje). La misma en la barra de estado y en el notch cerrado.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::PowerState;
use crate::ui::Ui;
use notchi_core::devices::Device;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::settings::BatteryStyle;
use notchi_core::svgpath::Seg;

/// Diámetro del anillo (dp) y su grosor.
pub const RING_D: f32 = 15.0;
const RING_W: f32 = 2.5;
/// Hasta este porcentaje queda poca: el anillo se pone rojo.
pub const LOW: u8 = 20;
/// Dónde para la carga el límite del fabricante (Acer).
const HELD_AT: u8 = 80;
/// Los dos avisos del bloque y de la pila, como en Rusty Files.
const WARN: u8 = 25;
const CRITICAL: u8 = 15;

const BLOCK: (f32, f32) = (28.0, 13.4);
const BLOCK_RADIUS: f32 = 4.5;
const BLOCK_TEXT: f32 = 9.5;
/// Lo que las cifras quedan por debajo del centro de su línea (Segoe UI), en
/// partes del cuerpo: encima llevan el sitio de los acentos.
const DIGITS_LOW: f32 = 0.064;
/// El dibujito dentro del bloque.
const MARK: f32 = 9.5;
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

/// Cómo está la batería, y con ello su color. Los estados, los colores y los
/// dibujos son los del dock de Rusty Files (MIT, de gelenmedya).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Plain,
    Charging,
    /// Parada en el límite de carga.
    Held,
    Low,
    Critical,
}

/// El dibujito que dice el estado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Bolt,
    Shield,
    Exclamation,
    Leaf,
}

/// El límite de carga la tiene parada. En el 80 %, algún Acer sigue diciendo
/// que carga.
pub fn held(p: &PowerState, pct: u8) -> bool {
    p.limited && p.ac_online && (!p.charging || pct >= HELD_AT)
}

fn tone(p: &PowerState, pct: u8) -> Tone {
    if held(p, pct) {
        Tone::Held
    } else if p.charging {
        Tone::Charging
    } else if p.ac_online || pct > WARN {
        Tone::Plain
    } else if pct > CRITICAL {
        Tone::Low
    } else {
        Tone::Critical
    }
}

/// Casi vacía gana a la hoja: Windows enciende el ahorro solo, al 20 %.
fn mark(p: &PowerState, pct: u8) -> Option<Mark> {
    match tone(p, pct) {
        Tone::Held => Some(Mark::Shield),
        Tone::Charging => Some(Mark::Bolt),
        Tone::Critical => Some(Mark::Exclamation),
        _ => p.saver.then_some(Mark::Leaf),
    }
}

const GREEN: Color = Color::hex(0x3FB950);
const BLUE: Color = Color::hex(0x4A9EFF);

fn color(t: Tone) -> Color {
    match t {
        Tone::Plain => palette::TEXT,
        Tone::Charging => GREEN,
        Tone::Held => BLUE,
        Tone::Low => Color::hex(0xF0A030),
        Tone::Critical => Color::hex(0xF0504A),
    }
}

/// Lo mismo con el 55 % de su saturación: enteros, gritan.
fn soft(c: Color) -> Color {
    let l = (c.r.max(c.g).max(c.b) + c.r.min(c.g).min(c.b)) / 2.0;
    Color::lerp(Color::rgba(l, l, l, c.a), c, 0.55)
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
            // Parada en el límite no es un aviso: el escudo ya lo dice.
            let t = match tone(p, pct) {
                Tone::Held => Tone::Plain,
                t => t,
            };
            pile(ui, p, pct, r, color(t));
            let text = Rect::from_center(Point::new(c.x, c.y + 5.5), LEVEL_W + 4.0, 10.0);
            let st = TextStyle::new(8.0).weight(Weight::Semibold).center().tabular().color(color(t));
            ui.c.text(&notchi_core::i18n::percent(pct as u32), text, &st);
        }
    }
}

/// La de un dispositivo, como la quiera el usuario para la del PC.
fn power_of(d: &Device) -> Option<PowerState> {
    let b = d.battery?;
    let charging = b.charging == Some(true);
    Some(PowerState {
        has_battery: true,
        percent: Some(b.percent),
        charging,
        ac_online: charging,
        ..Default::default()
    })
}

/// Si el dibujo no lleva ya el número.
fn wants_number(style: BatteryStyle) -> bool {
    matches!(style, BatteryStyle::Ring | BatteryStyle::Rusty | BatteryStyle::Symbol)
}

const NUMBER_W: f32 = 32.0;

/// Lo que ocupa con su número al lado, si el dibujo no lo lleva dentro.
pub fn numbered_width(style: BatteryStyle) -> f32 {
    width(style) + if wants_number(style) { 5.0 + NUMBER_W } else { 0.0 }
}

/// La batería de `d` centrada en `c`; una raya si no se sabe.
pub fn draw_device(ui: &mut Ui, d: &Device, style: BatteryStyle, c: Point) {
    let Some(p) = power_of(d) else {
        let st = TextStyle::new(12.0).center().color(palette::TEXT_FAINT);
        return ui.c.text("—", Rect::from_center(c, 28.0, 16.0), &st);
    };
    draw_numbered(ui, &p, style, c);
}

/// La de `d` tal cual, sin número al lado; una raya si no se sabe.
pub fn draw_plain(ui: &mut Ui, d: &Device, style: BatteryStyle, c: Point) {
    match power_of(d) {
        Some(p) => draw(ui, &p, style, c),
        None => draw_device(ui, d, style, c),
    }
}

/// La batería y su número, centrados en `c`: el número al lado, si el dibujo no
/// lo lleva ya.
pub fn draw_numbered(ui: &mut Ui, p: &PowerState, style: BatteryStyle, c: Point) {
    if !wants_number(style) {
        return draw(ui, p, style, c);
    }
    let x = c.x - numbered_width(style) / 2.0;
    draw(ui, p, style, Point::new(x + width(style) / 2.0, c.y));
    let st = TextStyle::new(12.0).weight(Weight::Semibold).tabular().color(palette::TEXT);
    let text = notchi_core::i18n::percent(p.percent.unwrap_or(0) as u32);
    ui.c.text(&text, Rect::new(x + width(style) + 5.0, c.y - 8.0, NUMBER_W + 4.0, 16.0), &st);
}

/// El anillo: verde (rojo si queda poca), con el rayo dentro mientras carga.
fn ring(ui: &mut Ui, p: &PowerState, pct: u8, c: Point) {
    let fill = if is_low(p) { palette::RED } else { palette::GREEN };
    ui.c.ring(c, RING_D / 2.0, RING_W, pct as f32 / 100.0, fill.with_alpha(0.28), fill);
    if p.charging {
        ui.c.icon(Icon::Bolt, Rect::from_center(c, 8.0, 8.0), Color::white(0.95));
    }
}

/// El bloque: se llena de izquierda a derecha, y dentro van el dibujito del
/// estado y el número, oscuros (claros en un notch claro).
fn block(ui: &mut Ui, p: &PowerState, pct: u8, c: Point) {
    // En píxeles enteros: sus bordes salen nítidos y las cifras, centradas.
    let k = ui.c.scale();
    let px = |v: f32| (v * k).round() / k;
    let (w, h) = (px(BLOCK.0), px(BLOCK.1));
    let r = Rect::new(px(c.x - w / 2.0), px(c.y - h / 2.0), w, h);
    let c = r.center();
    let t = tone(p, pct);
    let fill = if t == Tone::Plain { color(t) } else { soft(color(t)) };
    // Un pelo de azul: un gris puro lo repintaría el estilo.
    let ink = if ui.c.look().light {
        palette::ON_ACCENT
    } else {
        Color::hex(0x101011)
    };
    ui.c.fill_rrect(r, BLOCK_RADIUS, palette::TEXT.mul_alpha(0.4));
    ui.c.clip(Rect::new(r.x, r.y, r.w * pct.min(100) as f32 / 100.0, r.h));
    ui.c.fill_rrect(r, BLOCK_RADIUS, fill);
    ui.c.unclip();
    let st = TextStyle::new(BLOCK_TEXT).weight(Weight::Bold).tabular().color(ink);
    let text = pct.to_string();
    let w = ui.c.measure(&text, &st, r.w).0;
    let m = mark(p, pct);
    let mw = match m {
        None => 0.0,
        Some(Mark::Exclamation) => MARK * 10.0 / 24.0 + 1.0,
        Some(_) => MARK + 1.0,
    };
    // El dibujito trae aire a su izquierda (4 de 24): no cuenta al centrar.
    let air = match m {
        None | Some(Mark::Exclamation) => 0.0,
        Some(_) => MARK * 4.0 / 24.0,
    };
    let x = c.x - (w + mw + air) / 2.0;
    if let Some(m) = m {
        draw_mark(ui, m, Point::new(x + (mw - 1.0) / 2.0, c.y), MARK, ink);
    }
    ui.c.text(&text, Rect::new(x + mw, r.y - BLOCK_TEXT * DIGITS_LOW, w + 2.0, r.h), &st);
}

/// Un dibujito de `size` centrado en `c`: el rayo y la exclamación rellenos y
/// el escudo grueso, que a este tamaño un trazo fino es un borrón.
fn draw_mark(ui: &mut Ui, m: Mark, c: Point, size: f32, ink: Color) {
    const BOLT: [(f32, f32); 6] = [(4.0, 14.0), (14.0, 2.0), (12.0, 10.0), (20.0, 10.0), (10.0, 22.0), (12.0, 14.0)];
    const STROKE: [(f32, f32); 4] = [(9.5, 2.0), (14.5, 2.0), (13.5, 15.5), (10.5, 15.5)];
    const DOT: [(f32, f32); 4] = [(9.75, 18.0), (14.25, 18.0), (14.25, 22.0), (9.75, 22.0)];
    const SHIELD: [(f32, f32); 10] = [
        (4.0, 6.0),
        (12.0, 2.5),
        (20.0, 6.0),
        (20.0, 13.0),
        (18.8, 17.0),
        (16.0, 19.8),
        (12.0, 21.9),
        (8.0, 19.8),
        (5.2, 17.0),
        (4.0, 13.0),
    ];
    const CHECK: [(f32, f32); 3] = [(8.6, 12.2), (11.0, 14.6), (15.6, 10.0)];
    let k = size / 24.0;
    let shape = |pts: &[(f32, f32)], closed: bool| {
        let at = |&(x, y): &(f32, f32)| (c.x + (x - 12.0) * k, c.y + (y - 12.0) * k);
        let mut segs: Vec<Seg> = pts.iter().map(at).map(|(x, y)| Seg::LineTo(x, y)).collect();
        if let Some((x, y)) = pts.first().map(at) {
            segs[0] = Seg::MoveTo(x, y);
        }
        if closed {
            segs.push(Seg::Close);
        }
        segs
    };
    match m {
        Mark::Bolt => ui.c.path(&shape(&BOLT, true), Some(ink), None),
        Mark::Exclamation => {
            ui.c.path(&shape(&STROKE, true), Some(ink), None);
            ui.c.path(&shape(&DOT, true), Some(ink), None);
        }
        Mark::Shield => {
            ui.c.path(&shape(&SHIELD, true), None, Some((ink, 3.0 * k)));
            ui.c.path(&shape(&CHECK, false), None, Some((ink, 3.0 * k)));
        }
        Mark::Leaf => ui.c.icon(Icon::Leaf, Rect::from_center(c, size, size), ink),
    }
}

/// Una pila en `r` con lo que le queda: el rayo o la exclamación dentro, y el
/// escudo o la hoja sobre su borde de arriba.
fn pile(ui: &mut Ui, p: &PowerState, pct: u8, r: Rect, color: Color) {
    let nub = 2.0;
    let body = Rect::new(r.x, r.y, r.w - nub - 0.5, r.h);
    let m = mark(p, pct);
    let inside = matches!(m, Some(Mark::Bolt | Mark::Exclamation));
    ui.c.stroke_rrect(body.inset(0.6, 0.6), r.h * 0.3, color.mul_alpha(0.55), 1.2);
    ui.c.fill_rrect(
        Rect::new(r.right() - nub, r.center().y - r.h * 0.2, nub, r.h * 0.4),
        nub / 2.0,
        color.mul_alpha(0.55),
    );
    let inner = body.inset(2.2, 2.2);
    let w = (inner.w * pct as f32 / 100.0).max(1.5);
    // Lo lleno se apaga un poco para que se vea lo de dentro.
    let fill = if inside { color.mul_alpha(0.45) } else { color };
    ui.c.fill_rrect(Rect::new(inner.x, inner.y, w, inner.h), 1.2, fill);
    match m {
        Some(m) if inside => draw_mark(ui, m, body.center(), r.h + 1.0, palette::TEXT),
        Some(m) => {
            let ink = if m == Mark::Shield { BLUE } else { GREEN };
            draw_mark(ui, m, Point::new(body.center().x, r.y), r.h * 0.85, ink);
        }
        None => {}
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
            ..Default::default()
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

    /// Los mismos casos que en Rusty Files.
    #[test]
    fn the_state_and_its_mark_are_those_of_rusty_files() {
        let at = |pct, charging, ac_online, saver, limited| {
            let p = PowerState {
                has_battery: true,
                percent: Some(pct),
                charging,
                ac_online,
                saver,
                limited,
            };
            (tone(&p, pct), mark(&p, pct))
        };
        assert_eq!(at(80, true, true, false, true), (Tone::Held, Some(Mark::Shield)), "dice que carga");
        assert_eq!(at(60, false, true, false, true), (Tone::Held, Some(Mark::Shield)));
        assert_eq!(at(45, true, true, false, true), (Tone::Charging, Some(Mark::Bolt)));
        assert_eq!(at(68, false, false, false, true), (Tone::Plain, None), "sin cargador no hay límite");
        assert_eq!(at(100, false, true, false, false), (Tone::Plain, None));
        assert_eq!(at(30, false, false, true, false), (Tone::Plain, Some(Mark::Leaf)));
        assert_eq!(at(20, false, false, true, false), (Tone::Low, Some(Mark::Leaf)));
        assert_eq!(at(26, false, false, false, false), (Tone::Plain, None));
        assert_eq!(
            at(9, false, false, true, false),
            (Tone::Critical, Some(Mark::Exclamation)),
            "gana a la hoja"
        );
        assert_eq!(at(11, true, true, false, false), (Tone::Charging, Some(Mark::Bolt)));
    }
}
