//! Lo que se pone la mascota: unas gafas de sol, unos auriculares, un antifaz,
//! un gorro de fiesta o un aspa en la boca. Cada una
//! tiene los ojos y la cabeza en su sitio, y de ahí salen sus medidas.

use super::*;
use notchi_core::mascot::Wear;

/// Dónde tiene cada una lo que hace falta, desde el centro de la cara (dp).
pub struct Frame {
    /// Los ojos: a qué distancia del centro, a qué altura y lo que se mueven
    /// al mirar a un lado y abajo.
    eye: (f32, f32),
    turn: (f32, f32),
    /// Media lente, de ancho y de alto.
    lens: (f32, f32),
    /// Las orejas: a qué distancia y a qué altura.
    ear: (f32, f32),
    /// Lo más alto de la cabeza, y la boca.
    pub top: f32,
    pub mouth: f32,
}

pub fn frame_of(kind: MascotKind) -> Frame {
    let f = |eye, turn, lens, ear, top, mouth| Frame {
        eye,
        turn,
        lens,
        ear,
        top,
        mouth,
    };
    match kind {
        MascotKind::Bolitas => f((12.0, -1.0), (0.0, 0.0), (7.2, 5.2), (23.4, 1.0), -9.4, 6.5),
        MascotKind::Michi => f((9.8, 2.8), (0.0, 0.0), (6.4, 4.8), (17.5, 2.6), -8.4, 9.0),
        MascotKind::Pixel => f((9.0, 0.8), (2.4, 1.6), (6.2, 4.6), (22.6, 1.6), -8.0, 7.5),
        MascotKind::Buh => f((4.7, -2.0), (2.6, 1.8), (4.3, 3.4), (12.6, -1.0), -11.4, 3.4),
        MascotKind::Kero => f((10.2, -2.8), (0.0, 0.0), (6.4, 4.8), (17.0, 4.0), -9.0, 5.7),
        MascotKind::Ollie => f((6.2, 1.2), (2.1, 1.1), (5.6, 4.6), (14.6, 2.4), -7.4, 6.4),
        MascotKind::Nimbi => f((5.8, 2.4), (2.4, 1.2), (5.0, 3.8), (18.2, 2.8), -9.8, 6.2),
        MascotKind::Puas => f((5.0, 3.4), (1.8, 1.0), (4.5, 3.6), (13.4, 3.6), -10.6, 8.8),
        MascotKind::Pinza => f((6.6, -4.2), (1.4, 0.0), (5.4, 4.0), (13.2, 4.0), -8.4, 6.0),
        MascotKind::Bibi => f((5.0, -0.1), (2.0, 1.2), (4.5, 3.6), (13.2, 0.8), -7.4, 3.3),
    }
}

/// Dónde está a medio poner: baja desde encima de la cabeza (`k` 0) a su sitio
/// (`k` 1). Y cuánto se ve.
fn coming(c: Point, k: f32) -> (Point, f32) {
    let k = k.clamp(0.0, 1.0);
    (Point::new(c.x, c.y - 12.0 * (1.0 - k)), (k * 2.5).min(1.0))
}

/// Lo que lleva, sobre la cara. `c` es el centro de la cara, con lo que se mueva.
/// `light`: el notch es claro.
pub fn draw(ui: &mut Ui, c: Point, pose: &Pose, kind: MascotKind, (wear, k): (Wear, f32), light: bool) {
    let f = frame_of(kind);
    // El aspa no baja: se traza en su sitio.
    if wear == Wear::Cross {
        // Más pequeña donde los ojos quedan cerca de la boca.
        let half = (0.5 * (f.mouth - f.eye.1)).clamp(2.6, 3.4);
        return draw_cross(ui, Point::new(c.x, c.y + f.mouth), half, k);
    }
    let (c, shown) = coming(c, k);
    match wear {
        Wear::Shades => {
            let c = Point::new(c.x + pose.look * f.turn.0, c.y + pose.look_y * f.turn.1);
            draw_shades(ui, c, &f, shown, light);
        }
        Wear::Headphones => {
            // Los ojos de Pinza están en alto: la diadema les pasa por encima.
            let lift = if kind == MascotKind::Pinza { 2.6 } else { 0.0 };
            draw_band(ui, c, &f, lift, shown);
            draw_cups(ui, c, &f, shown);
        }
        Wear::SleepMask => draw_mask(ui, Point::new(c.x, c.y + f.eye.1), mask_size(kind, &f), shown),
        Wear::PartyHat => draw_hat(ui, Point::new(c.x + 2.0, c.y + f.top - hat_up(kind)), shown),
        Wear::Cross => {}
    }
}

/// El aspa, un trazo y después el otro. Un borde oscuro la separa de la cara.
fn draw_cross(ui: &mut Ui, c: Point, half: f32, k: f32) {
    let stroke = |i: f32| (2.0 * k - i).clamp(0.0, 1.0);
    for (color, width) in [(Color::hex(0x17171A), 4.4), (palette::RED, 2.3)] {
        for (side, on) in [(1.0, stroke(0.0)), (-1.0, stroke(1.0))] {
            if on > 0.0 {
                let from = Point::new(c.x - side * half, c.y - half);
                let to = Point::new(from.x + side * 2.0 * half * on, from.y + 2.0 * half * on);
                ui.c.line(from, to, color, width);
            }
        }
    }
}

/// El antifaz, lo que mide: tapa los dos ojos.
fn mask_size(kind: MascotKind, f: &Frame) -> (f32, f32) {
    match kind {
        MascotKind::Bolitas | MascotKind::Michi | MascotKind::Pixel => (34.0, 11.5),
        MascotKind::Kero => (33.0, 11.5),
        _ => (2.0 * (f.eye.0 + f.lens.0) + 2.0, 8.5),
    }
}

fn draw_mask(ui: &mut Ui, c: Point, (w, h): (f32, f32), shown: f32) {
    let strap = Color::hex(0xBF5AF2).with_alpha(0.7 * shown);
    let half = w / 2.0 + 3.0;
    ui.c.line(Point::new(c.x - half, c.y), Point::new(c.x + half, c.y), strap, 1.8);
    let r = Rect::from_center(c, w, h);
    ui.c.fill_rrect(r, h / 2.3, Color::hex(0x6E38B8).with_alpha(shown));
    ui.c.stroke_rrect(r, h / 2.3, Color::hex(0xC59AFF).with_alpha(shown), 1.0);
    let moon = Rect::from_center(c, 0.63 * h, 0.63 * h);
    ui.c.icon(Icon::MoonFill, moon, Color::hex(0xFFD60A).with_alpha(shown));
}

/// Lo que sube el gorro sobre la cabeza: entre las orejas de Michi y detrás de
/// la antena de Pixel, más.
fn hat_up(kind: MascotKind) -> f32 {
    match kind {
        MascotKind::Michi => 2.9,
        MascotKind::Pixel => 2.4,
        _ => 0.2,
    }
}

/// El gorro, ladeado; `at` es el centro de su borde.
fn draw_hat(ui: &mut Ui, at: Point, shown: f32) {
    // Quien lo lleva salta a mayor tamaño: aquí es algo menor.
    crate::props::placed(ui, at, 0.16, 0.87, |ui| {
        let cone = [Seg::MoveTo(-7.0, 2.0), Seg::LineTo(0.0, -13.0), Seg::LineTo(7.0, 2.0), Seg::Close];
        ui.c.path(&cone, Some(palette::BLUE.with_alpha(shown)), Some((Color::white(shown), 0.8)));
        let band = Color::hex(0xFFD60A).with_alpha(shown);
        ui.c.line(Point::new(-4.0, -3.0), Point::new(4.0, -3.0), band, 1.6);
        ui.c.fill_circle(Point::new(0.0, -13.5), 2.5, palette::FOCUS.with_alpha(shown));
    });
}

fn draw_shades(ui: &mut Ui, c: Point, f: &Frame, shown: f32, light: bool) {
    let dark = Color::hex(0x17171A).with_alpha(shown);
    // Una montura clara no se vería sobre un notch claro.
    let rim = if light { dark } else { Color::hex(0xF2F2F7).with_alpha(shown) };
    let (w, h) = f.lens;
    let y = c.y + f.eye.1;
    // El puente, de un ojo a otro.
    let in_x = f.eye.0 - w;
    ui.c.line(
        Point::new(c.x - in_x - 0.6, y - 0.55 * h),
        Point::new(c.x + in_x + 0.6, y - 0.55 * h),
        rim,
        1.6,
    );
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * f.eye.0;
        // Recta por arriba y redonda por abajo.
        let lens = [
            Seg::MoveTo(x - w, y - 0.8 * h),
            Seg::LineTo(x + w, y - 0.8 * h),
            Seg::QuadTo(x + w, y + h, x, y + h),
            Seg::QuadTo(x - w, y + h, x - w, y - 0.8 * h),
            Seg::Close,
        ];
        ui.c.path(&lens, Some(dark), Some((rim, 1.1)));
        // El brillo, el mismo en las dos.
        ui.c.line(
            Point::new(x - 0.5 * w, y + 0.1 * h),
            Point::new(x - 0.1 * w, y - 0.45 * h),
            Color::white(0.75 * shown),
            1.2,
        );
    }
}

/// Blanco roto, y un borde oscuro que lo separa de la cara.
const SHELL: Color = Color::hex(0xE5E5EA);

/// La diadema, por encima de lo más alto.
fn draw_band(ui: &mut Ui, c: Point, f: &Frame, lift: f32, shown: f32) {
    let (x, y) = (f.ear.0, c.y + f.ear.1);
    let rise = y - (c.y + f.top - 1.6 - lift);
    let band = [Seg::MoveTo(c.x - x, y), Seg::ArcTo(x, rise, 0.0, false, true, c.x + x, y)];
    ui.c.path(&band, None, Some((Color::black(shown), 4.6)));
    ui.c.path(&band, None, Some((SHELL.with_alpha(shown), 2.4)));
}

fn draw_cups(ui: &mut Ui, c: Point, f: &Frame, shown: f32) {
    const CUP: (f32, f32) = (5.6, 10.5);
    let (x, y) = (f.ear.0, c.y + f.ear.1);
    for side in [-1.0f32, 1.0] {
        let cup = Rect::from_center(Point::new(c.x + side * x, y), CUP.0, CUP.1);
        ui.c.fill_rrect(cup.inset(-1.1, -1.1), 3.7, Color::black(shown));
        ui.c.fill_rrect(cup, 2.7, SHELL.with_alpha(shown));
        let pad = Rect::from_center(Point::new(c.x + side * (x + 0.9), y), 1.8, 5.4);
        ui.c.fill_rrect(pad, 0.9, palette::BLUE.with_alpha(shown));
    }
}
