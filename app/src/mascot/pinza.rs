//! Pinza, el cangrejo: los ojos en alto y dos pinzas que se abren y se
//! cierran con lo que hace.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let dark = Color::hex(0x1A0D0C);
    let cy = c.y + 3.6;
    let shell = own_or(tint, 0xFF594F);
    // Al compás de lo que la acompaña, y quietas si no hace nada.
    let beat = pose
        .extra
        .map_or(0.0, |(_, t)| (t * std::f32::consts::TAU).sin().abs() * pose.extra_on);
    let gape = (1.0 - pose.asleep) * (0.37 + 0.26 * beat + 0.34 * pose.wide);
    for side in [-1.0f32, 1.0] {
        for ((x0, y0), (x1, y1)) in [((10.5, 4.4), (14.8, 7.2)), ((12.2, 2.2), (16.5, 4.6))] {
            let (a, b) = (Point::new(c.x + side * x0, cy + y0), Point::new(c.x + side * x1, cy + y1));
            silhouette(ui, Shape::Line(a, b, 1.8), shell);
        }
        const R: f32 = 4.7;
        let claw = Point::new(c.x + side * (18.8 + 0.6 * pose.asleep), cy - 2.6 + 3.8 * pose.asleep - pose.wide);
        let arm = (Point::new(c.x + side * 11.8, cy + 0.4), Point::new(claw.x, claw.y + 1.8));
        silhouette(ui, Shape::Line(arm.0, arm.1, 2.4), shell);
        if gape < 0.02 {
            silhouette(ui, Shape::Circle(claw, R), shell);
        } else {
            // Un círculo al que le falta un gajo.
            let aim = -std::f32::consts::FRAC_PI_2 - side * (0.35 - 0.45 * pose.asleep);
            let rim = |a: f32| (claw.x + R * a.cos(), claw.y + R * a.sin());
            let ((ax, ay), (bx, by)) = (rim(aim + gape), rim(aim - gape));
            let pincer = [
                Seg::MoveTo(claw.x, claw.y),
                Seg::LineTo(ax, ay),
                Seg::ArcTo(R, R, 0.0, true, true, bx, by),
                Seg::Close,
            ];
            silhouette(ui, Shape::Path(&pincer, true, None), shell);
        }
    }
    let line = if matches!(tint, MascotTint::White | MascotTint::Yellow) {
        dark
    } else {
        Color::white(0.96)
    };
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(
            c.x + side * 6.6 + pose.look * 1.4,
            cy - 7.8 - 0.9 * pose.wide - 1.4 * pose.big + 0.8 * pose.asleep,
        );
        silhouette(ui, Shape::Line(Point::new(c.x + side * 5.6, cy - 3.0), eye, 2.4), shell);
        silhouette(ui, Shape::Circle(eye, 4.3 * pose.eyes(0.0)), shell);
        draw_white_eye(ui, &pose, eye, side, 3.2, 1.6, line, tint);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 5.6), side, shell, 0.65);
    }
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 1.2), 26.2, 13.6), 6.8),
        shell,
    );
    let x = c.x + pose.look * 0.9;
    for side in [-1.0f32, 1.0] {
        let cheek = Rect::from_center(Point::new(x + side * 7.8, cy + 1.6), 3.8, 2.0);
        let gold = Color::hex(if tint == MascotTint::Yellow { 0xFF7A59 } else { 0xFFD24A });
        ui.c.fill_rrect(cheek, 1.0, gold.with_alpha(0.55 * pose.cheeks));
    }
    if pose.mouth > 0.05 {
        let (w, h) = (3.6 + 2.4 * pose.mouth, 1.8 + 3.4 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(x, cy + 2.4), w, h), w.min(h) / 2.0, dark);
    } else {
        draw_smile(ui, &pose, Point::new(x, cy - 1.4), 4.6, dark, 1.35);
    }
}
