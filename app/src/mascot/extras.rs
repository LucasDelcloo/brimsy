//! Lo que acompaña a la mascota, a un lado de la cara.

use super::*;

/// Lo que se ve junto a la cara, por donde va en `t` (0 a 1).
pub fn draw(ui: &mut Ui, c: Point, extra: Extra, t: f32, shown: f32) {
    // Aparece y se va sin saltos; la que se queda, con la mascota.
    let alpha = if extra.stays() {
        shown
    } else {
        shown.min((t.min(1.0 - t) * 6.0).clamp(0.0, 1.0))
    };
    // Sus colores, legibles también sobre un notch claro (con el énfasis ya puesto).
    let ink = |ui: &Ui, color: Color| on_ground(ui, ui.c.accented(color));
    let icon = |ui: &mut Ui, icon: Icon, x: f32, y: f32, d: f32, color: Color| {
        let color = ink(ui, color);
        ui.c.icon(icon, Rect::from_center(Point::new(x, y), d, d), color.with_alpha(alpha));
    };
    let glyph = |ui: &mut Ui, s: &str, x: f32, y: f32, color: Color| {
        let st = TextStyle::new(11.0).color(ink(ui, color).with_alpha(alpha)).center();
        ui.c.text(s, Rect::from_center(Point::new(x, y), 16.0, 16.0), &st);
    };
    let up = c.y + 4.0 - 8.0 * t;
    match extra {
        // Cae en arco hasta la boca.
        Extra::Drop => {
            let y = c.y - 4.0 - 6.0 * (std::f32::consts::PI * t).sin() + 10.0 * t * t;
            icon(ui, Icon::Drop, c.x + EXTRA_DX * (1.0 - t), y, EXTRA_D - 3.0 * t, palette::WATER);
        }
        Extra::Star => {
            for side in [-1.0, 1.0] {
                glyph(ui, "\u{2605}", c.x + side * EXTRA_DX, up, Color::hex(0xFFD60A));
            }
        }
        Extra::Sweat => icon(ui, Icon::Drop, c.x + 32.0, c.y - 7.0 + 9.0 * t, 7.0, palette::WATER),
        Extra::Bolt => icon(ui, Icon::Bolt, c.x + EXTRA_DX, c.y, EXTRA_D, Color::hex(0x30D158)),
        Extra::Note => icon(ui, Icon::Music, c.x + EXTRA_DX, up, EXTRA_D, Color::white(0.9)),
        Extra::Heart => glyph(ui, "\u{2665}", c.x + EXTRA_DX, up, Color::hex(0xFF375F)),
        // Tres puntos que se encienden por turnos.
        Extra::Dots => {
            for i in 0..3 {
                let lit = (1.0 - (t * 4.0 - i as f32 - 0.5).abs()).clamp(0.0, 1.0);
                let at = Point::new(c.x + EXTRA_DX - 4.0 + 5.0 * i as f32, c.y - 1.5 * lit);
                ui.c.fill_circle(at, 1.6, Color::white((0.35 + 0.6 * lit) * alpha));
            }
        }
        Extra::Page => icon(ui, Icon::File, c.x + EXTRA_DX, c.y, 13.0, Color::white(0.9)),
        // La raya crece debajo del lápiz.
        Extra::Pencil => {
            let lead = ink(ui, Color::hex(0xFF9F0A)).with_alpha(alpha);
            let tip = Point::new(c.x + EXTRA_DX - 3.0 + 5.0 * t, c.y + 4.5);
            ui.c.line(tip, Point::new(tip.x + 5.0, tip.y - 8.0), lead, 2.4);
            let line = Color::white(0.55 * alpha);
            ui.c.line(Point::new(c.x + EXTRA_DX - 5.0, c.y + 6.5), Point::new(tip.x, c.y + 6.5), line, 1.2);
        }
        Extra::Prompt => {
            let (x, green) = (c.x + EXTRA_DX - 5.0, ink(ui, Color::hex(0x30D158)).with_alpha(alpha));
            ui.c.line(Point::new(x, c.y - 4.0), Point::new(x + 4.0, c.y), green, 1.7);
            ui.c.line(Point::new(x + 4.0, c.y), Point::new(x, c.y + 4.0), green, 1.7);
            if t < 0.6 {
                ui.c.line(Point::new(x + 6.5, c.y + 4.0), Point::new(x + 12.0, c.y + 4.0), green, 1.7);
            }
        }
        Extra::Lens => {
            let (at, glass) = (
                Point::new(c.x + EXTRA_DX - 2.0 + 4.0 * t, c.y - 1.5),
                ink(ui, palette::WATER).with_alpha(alpha),
            );
            ui.c.arc(at, 3.8, 0.0, 1.0, glass, 1.6);
            ui.c.line(Point::new(at.x + 2.8, at.y + 2.8), Point::new(at.x + 6.0, at.y + 6.0), glass, 2.0);
        }
        Extra::Moon => icon(ui, Icon::MoonFill, c.x + 27.0, c.y - 8.0, 9.0, palette::PURPLE),
        Extra::Question => {
            let st = TextStyle::new(15.0).weight(Weight::Semibold);
            let st = st.color(ink(ui, palette::ORANGE).with_alpha(alpha)).center();
            ui.c.text("?", Rect::from_center(Point::new(c.x + EXTRA_DX, c.y), 16.0, 20.0), &st);
        }
    }
}
