//! Púas, el erizo: la cara crema dentro de una corona de púas, que se
//! recogen al dormir y cuando se preocupa.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    const SPIKES: usize = 9;
    let dark = Color::hex(0x1E1510);
    let cy = c.y + 3.2;
    let quills = own_or(tint, 0x8D6348);
    let cream = Color::hex(if tint == MascotTint::White { 0xE5D2BA } else { 0xF6E4CC });
    let curl = 0.6 * pose.asleep + 0.45 * pose.brow.max(0.0);
    for i in 0..SPIKES {
        let turn = -1.06 + 1.12 * i as f32 / (SPIKES - 1) as f32;
        let (sin, cos) = (std::f32::consts::PI * turn).sin_cos();
        let len = 15.6 - curl + if i % 2 == 0 { 0.8 } else { -0.4 };
        let tip = (c.x + cos * len, cy + 1.0 + sin * (len - 1.2) + 1.2 * curl);
        let root = (c.x + cos * 9.5, cy + 1.2 + sin * 8.2);
        let (px, py) = (-sin * 3.1, cos * 3.1);
        let quill = [
            Seg::MoveTo(root.0 + px, root.1 + py),
            Seg::LineTo(tip.0, tip.1),
            Seg::LineTo(root.0 - px, root.1 - py),
            Seg::Close,
        ];
        silhouette(ui, Shape::Path(&quill, true, None), quills);
    }
    // El fondo de las púas, para que no quede ningún hueco.
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 0.4), 26.2, 17.6), 8.8),
        quills,
    );
    for side in [-1.0f32, 1.0] {
        let ear = Point::new(c.x + side * 8.8, cy - 4.4 + 1.4 * pose.asleep);
        // La crema de las orejas y la cara también llega al borde.
        silhouette(ui, Shape::Circle(ear, 3.0), cream);
        ui.c.fill_circle(ear, 1.5, palette::FOCUS);
    }
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 1.8), 22.4, 15.0), 7.5),
        cream,
    );
    let face = Point::new(c.x + pose.look * 1.8, cy + 0.2 + pose.look_y);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(face.x + side * 5.0, face.y);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 4.0), side, dark, 0.58);
        draw_bead(ui, &pose, eye, side, (3.4, 4.2), dark);
        let cheek = Rect::from_center(Point::new(face.x + side * 8.2, face.y + 2.8), 3.4, 1.9);
        ui.c.fill_rrect(cheek, 0.95, palette::FOCUS.with_alpha(0.75 * pose.cheeks));
    }
    let nose = Point::new(face.x + pose.look * 0.5, face.y + 2.2);
    ui.c.fill_circle(nose, 2.0, dark);
    ui.c.fill_circle(Point::new(nose.x + 0.6, nose.y - 0.6), 0.55, Color::white(0.65));
    if pose.mouth > 0.05 {
        let (w, h) = (2.8 + 1.8 * pose.mouth, 1.4 + 2.6 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(nose.x, nose.y + 3.2), w, h), w.min(h) / 2.0, dark);
    } else {
        draw_smile(ui, &pose, Point::new(nose.x, nose.y + 0.8), 2.7, dark, 1.15);
    }
}
