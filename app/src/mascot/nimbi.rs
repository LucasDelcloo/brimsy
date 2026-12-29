//! Nimbi, la nube: se pone gris y suelta un rayito si algo va mal.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint, light: bool) {
    let dark = Color::hex(0x1E2636);
    let cy = c.y + 2.2;
    // Sobre un notch claro, una nube casi blanca no se vería.
    let fair = match tint {
        MascotTint::Own | MascotTint::White if light => Color::hex(0xB9CDEE),
        _ => own_or(tint, 0xF2F6FF).with_alpha(1.0),
    };
    let gloom = pose.brow.abs();
    let storm = Color::hex(0x7F93B0);
    let mix = |a: f32, b: f32| a + (b - a) * 0.65 * gloom;
    let cloud = Color {
        r: mix(fair.r, storm.r),
        g: mix(fair.g, storm.g),
        b: mix(fair.b, storm.b),
        a: 1.0,
    };
    if gloom > 0.25 {
        let bolt = [
            Seg::MoveTo(c.x + 1.2, cy + 6.4),
            Seg::LineTo(c.x - 1.4, cy + 9.4),
            Seg::LineTo(c.x + 0.4, cy + 9.4),
            Seg::LineTo(c.x - 1.0, cy + 12.2),
            Seg::LineTo(c.x + 2.4, cy + 8.6),
            Seg::LineTo(c.x + 0.6, cy + 8.6),
            Seg::Close,
        ];
        let gold = Color::hex(0xFFD24A);
        let gold = if light { readable(gold) } else { gold };
        let gold = gold.with_alpha((gloom - 0.25) / 0.75);
        ui.c.path(&bolt, Some(gold), None);
    }
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 3.0), 32.0, 10.2), 5.1),
        cloud,
    );
    for (x, y, r) in [
        (-11.6, 0.8, 7.2),
        (11.6, 0.8, 7.2),
        (-5.2, -3.6, 7.8),
        (5.6, -2.8, 7.0),
        (0.4, -4.6, 7.4),
    ] {
        silhouette(ui, Shape::Circle(Point::new(c.x + x, cy + y), r), cloud);
    }
    let face = Point::new(c.x + pose.look * 2.4, cy + 0.2 + pose.look_y * 1.2);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(face.x + side * 5.8, face.y);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 4.2), side, dark, 0.64);
        draw_bead(ui, &pose, eye, side, (3.6, 4.4), dark);
        let cheek = Rect::from_center(Point::new(face.x + side * 9.8, face.y + 2.8), 4.0, 2.2);
        let pink = match tint {
            MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFD24A),
            _ => Color::hex(0xFF8FA3),
        };
        ui.c.fill_rrect(cheek, 1.1, pink.with_alpha(0.85 * pose.cheeks));
    }
    if pose.mouth > 0.05 {
        let (w, h) = (3.0 + 2.0 * pose.mouth, 1.6 + 3.0 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(face.x, face.y + 3.8), w, h), w.min(h) / 2.0, dark);
    } else {
        draw_smile(ui, &pose, Point::new(face.x, face.y + 1.0), 3.0, dark, 1.25);
    }
}
