//! Pixel, el robot.

use super::*;

/// Pixel, el robot: los ojos son la pantalla, y la luz de la antena dice lo
/// que hay.
pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let cy = c.y + 1.6;
    let white = on_ground(ui, tint_color(tint).unwrap_or(Color::white(0.92)));
    // Sobre claro la cabeza va llena, del mismo gris frío que los cuerpos
    // blancos (hueca se pierde), y los ojos se oscurecen contra ella.
    let pale = ui.c.look().light;
    let screen = if pale {
        readable_on(accent(tint), Color::hex(FAIR))
    } else {
        accent(tint)
    };
    let head = Rect::from_center(Point::new(c.x, cy), 42.0, 18.0);
    if pale {
        // Hasta la mitad del trazo, para no asomar por fuera.
        ui.c.fill_rrect(head.inset(0.8, 0.8), 6.0, Color::hex(FAIR));
    }
    ui.c.stroke_rrect(head, 6.0, white, 1.6);
    let light = match pose.extra.filter(|_| pose.lamp.is_none()) {
        Some((Extra::Question, _)) => palette::ORANGE,
        Some((Extra::Heart, _)) => Color::hex(0xFF375F),
        Some((Extra::Sweat, _)) => palette::RED,
        Some((Extra::Bolt | Extra::Prompt, _)) => Color::hex(0x30D158),
        _ => pose.lamp.map_or(accent(tint), Color::hex),
    };
    let tip = Point::new(c.x - pose.look * 1.2, head.y - 3.6);
    ui.c.line(Point::new(c.x, head.y), tip, white, 1.4);
    ui.c.fill_circle(
        tip,
        1.9 + 0.5 * pose.wide,
        on_ground(ui, light).with_alpha(1.0 - 0.65 * pose.asleep),
    );
    let ink = screen.with_alpha(1.0 - 0.35 * pose.asleep);
    // De par en par, los ojos le hacen sitio a la boca.
    let gape = (pose.mouth - 1.0).max(0.0);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(c.x + side * 9.0 + pose.look * 2.4, cy - 0.8 + pose.look_y * 1.6 - 2.2 * gape);
        let (open, bend) = pose.lids_of(side);
        draw_brow(ui, &pose, Point::new(eye.x, cy - 6.2), side, ink, 0.85);
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, ink, 0.9 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            // ^ si sonríe, casi una raya si duerme.
            let (mid, end) = if bend > 0.0 {
                (-2.2 * bend, 1.6 * bend)
            } else {
                (-0.7 * bend, 0.7 * bend)
            };
            for s in [-1.0, 1.0] {
                ui.c.line(Point::new(eye.x + s * 4.0, eye.y + end), Point::new(eye.x, eye.y + mid), ink, 2.0);
            }
        } else {
            let k = pose.eyes(0.14);
            let at = Rect::from_center(eye, 7.6 * k, (8.6 * k * open * (1.0 - 0.2 * gape)).max(2.0));
            ui.c.fill_rrect(at, (at.h / 2.0).min(2.2 * pose.pupils()), ink);
        }
        let bolt = Rect::from_center(Point::new(c.x + side * 23.6, cy), 2.6, 7.0);
        ui.c.fill_rrect(bolt, 1.3, on_ground(ui, spark(tint)).with_alpha(pose.cheeks));
    }
    let talk = Rect::from_center(
        Point::new(c.x + pose.look, cy + 5.9 - 0.9 * gape),
        5.0 + 2.0 * pose.mouth,
        1.2 + 2.2 * pose.mouth,
    );
    ui.c.fill_rrect(talk, talk.h / 2.0, ink.with_alpha((0.55 + 0.4 * pose.mouth).min(0.95)));
}
