//! Bibi, la abeja: rayas de miel, dos antenas rizadas y unas alas que baten
//! con lo que hace.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint, light: bool) {
    let dark = Color::hex(0x231D16);
    let cy = c.y + 1.9;
    let gold = own_or(tint, 0xFFD24A);
    let wing = match tint {
        MascotTint::White => accent(tint),
        // Sobre un notch claro, un ala casi blanca no se vería.
        _ if light => Color::hex(0xA9D3EC),
        _ => Color::hex(0xE8F7FF),
    };
    // Quietas si no hace nada.
    let beat = pose
        .extra
        .map_or(0.0, |(_, t)| (t * std::f32::consts::TAU * 3.0).sin() * pose.extra_on);
    for side in [-1.0f32, 1.0] {
        let turn = side * (-0.32 + 0.35 * pose.asleep + 0.18 * beat * (1.0 - pose.asleep));
        let (sin, cos) = turn.sin_cos();
        let (rx, ry) = (6.4, 4.0);
        let (dx, dy) = (side * 6.2, -1.2);
        let at = (
            c.x + side * 12.2 + dx * cos - dy * sin,
            cy - 1.5 + 1.8 * pose.asleep + dx * sin + dy * cos,
        );
        let (from, to) = ((at.0 - rx * cos, at.1 - rx * sin), (at.0 + rx * cos, at.1 + rx * sin));
        let shape = [
            Seg::MoveTo(from.0, from.1),
            Seg::ArcTo(rx, ry, turn.to_degrees(), false, true, to.0, to.1),
            Seg::ArcTo(rx, ry, turn.to_degrees(), false, true, from.0, from.1),
            Seg::Close,
        ];
        silhouette(ui, Shape::Path(&shape, true, None), wing.with_alpha(0.84));
        let tip = Point::new(
            c.x + side * (7.2 + 1.2 * pose.asleep) - pose.look,
            cy - 11.8 - 0.6 * pose.wide + 2.4 * pose.asleep,
        );
        let feeler = [
            Seg::MoveTo(c.x + side * 4.0, cy - 8.2),
            Seg::QuadTo(c.x + side * 4.8, cy - 11.8, tip.x, tip.y),
        ];
        silhouette(ui, Shape::Path(&feeler, false, Some(1.4)), gold);
        silhouette(ui, Shape::Circle(tip, 1.4), gold);
    }
    const R: f32 = 9.6;
    const HALF: f32 = 13.0;
    let mid = cy + 0.4;
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, mid), 2.0 * HALF, 2.0 * R), R),
        gold,
    );
    // Cada raya, tan ancha como el cuerpo a su altura.
    let wide = |dy: f32| HALF - R + (R * R - dy * dy).max(0.0).sqrt();
    for (top, bottom) in [(3.95f32, 6.45f32), (7.6, 9.3)] {
        let (a, m, b) = (wide(top), wide((top + bottom) / 2.0), wide(bottom));
        // El punto de control que hace pasar la curva por el borde.
        let bulge = 2.0 * m - (a + b) / 2.0;
        let y = (top + bottom) / 2.0;
        let stripe = [
            Seg::MoveTo(c.x - a, mid + top),
            Seg::LineTo(c.x + a, mid + top),
            Seg::QuadTo(c.x + bulge, mid + y, c.x + b, mid + bottom),
            Seg::LineTo(c.x - b, mid + bottom),
            Seg::QuadTo(c.x - bulge, mid + y, c.x - a, mid + top),
            Seg::Close,
        ];
        ui.c.path(&stripe, Some(dark), None);
    }
    let face = Point::new(c.x + pose.look * 2.0, cy - 2.0 + pose.look_y * 1.2);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(face.x + side * 5.0, face.y);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 4.2), side, dark, 0.62);
        draw_bead(ui, &pose, eye, side, (3.8, 4.6), dark);
        let cheek = Rect::from_center(Point::new(face.x + side * 8.2, face.y + 2.8), 3.6, 2.0);
        ui.c.fill_rrect(cheek, 1.0, blush(tint).with_alpha(0.75 * pose.cheeks));
    }
    if pose.mouth > 0.05 {
        let (w, h) = (2.8 + 1.8 * pose.mouth, 1.6 + 2.8 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(face.x, face.y + 3.4), w, h), w.min(h) / 2.0, dark);
    } else {
        draw_smile(ui, &pose, Point::new(face.x, face.y + 0.8), 3.0, dark, 1.25);
    }
}
