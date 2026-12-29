//! Kero, la rana: los ojos encima de la cabeza y la boca de lado a lado.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let dark = Color::hex(0x0D1A12);
    let cy = c.y + 3.2;
    let skin = own_or(tint, 0x58D678);
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 1.4), 34.0, 15.2), 7.6),
        skin,
    );
    // La barbilla, más clara.
    ui.c.fill_rrect(Rect::from_center(Point::new(c.x, cy + 5.6), 20.0, 4.6), 2.3, Color::white(0.28));
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(c.x + side * 10.2, cy - 6.0 - 0.8 * pose.wide - 1.4 * pose.big + 1.1 * pose.asleep);
        silhouette(ui, Shape::Circle(eye, 6.2 * pose.eyes(0.0)), skin);
        draw_white_eye(ui, &pose, eye, side, 4.3, 2.2, dark, tint);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 7.6), side, skin, 0.8);
        let cheek = Rect::from_center(Point::new(c.x + side * 11.8, cy + 2.4), 5.0, 2.6);
        ui.c.fill_rrect(cheek, 1.3, spark(tint).with_alpha(pose.cheeks));
    }
    let x = c.x + pose.look * 0.8;
    if pose.mouth > 0.05 {
        // Con la lengua dentro.
        let (w, h) = (5.6 + 3.4 * pose.mouth, 2.0 + 4.4 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(x, cy + 2.5), w, h), h / 2.0, dark);
        let tongue = Rect::from_center(Point::new(x, cy + 2.7 + 0.9 * pose.mouth), w * 0.62, (1.6 * pose.mouth).max(0.8));
        ui.c.fill_rrect(tongue, tongue.h / 2.0, palette::FOCUS);
    } else {
        draw_smile(ui, &pose, Point::new(x, cy - 2.4), 6.8, dark, 1.4);
    }
}
