//! Bolitas: dos ojos redondos con pupila y mofletes en el coral del Pomodoro.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let cy = c.y - 1.0;
    // Con color, lo son el iris y lo que se ve con los ojos cerrados.
    let iris = tint_color(tint);
    let (white, line) = (Color::white(0.96), on_ground(ui, iris.unwrap_or(Color::white(0.96))));
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * EYE_DX;
        let (open, bend) = pose.lids_of(side);
        draw_brow(ui, &pose, Point::new(ex, cy - EYE_R - 2.0), side, line, 1.0);
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            // Los ojos se cierran y se abren ya en espiral.
            draw_spiral(ui, Point::new(ex, cy), turns, line, 1.0 - open / 0.15);
        } else if open < 0.15 {
            draw_lid(ui, Point::new(ex, cy), bend, line, 1.0);
        } else {
            let r = EYE_R * pose.eyes(0.2);
            let h = (2.0 * r * open).max(1.6);
            ui.c.fill_rrect(Rect::new(ex - r, cy - h / 2.0, 2.0 * r, h), r.min(h / 2.0), white);
            if open > 0.6 {
                let px = ex + PUPIL_DX + pose.look * LOOK_DX;
                let py = cy + 0.5 + pose.look_y * LOOK_DY;
                if let Some(iris) = iris {
                    ui.c.fill_circle(Point::new(px, py), PUPIL_R * pose.pupils() + 1.5, iris);
                }
                ui.c.fill_circle(Point::new(px, py), PUPIL_R * pose.pupils(), Color::black(1.0));
            }
        }
        let cheek = Rect::from_center(Point::new(c.x + side * CHEEK_DX, cy + CHEEK_DY), CHEEK_W, CHEEK_H);
        ui.c.fill_rrect(cheek, CHEEK_H / 2.0, palette::FOCUS.with_alpha(pose.cheeks));
    }
    if pose.mouth > 0.05 {
        let (w, h) = (MOUTH_W * (0.6 + 0.4 * pose.mouth), MOUTH_H * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(c.x, cy + MOUTH_DY), w, h), w.min(h) / 2.0, white);
    }
}
