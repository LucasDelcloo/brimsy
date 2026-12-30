//! Ollie, el búho: las plumas de las orejas, dos discos como gafas y el pico.

use super::*;

pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    let dark = Color::hex(0x1A1410);
    let cy = c.y + 2.2;
    let plume = own_or(tint, 0xC8A684);
    let disc = Color::hex(match tint {
        MascotTint::Own => 0xF7EBDD,
        // De blanco, que los discos no se pierdan en las plumas.
        MascotTint::White => 0xCBD5E3,
        _ => 0xF5F5F5,
    });
    // El pico, dorado; si las plumas ya lo son, coral.
    let gold = match tint {
        MascotTint::Yellow | MascotTint::Orange => palette::FOCUS,
        _ => Color::hex(0xFFB830),
    };
    for side in [-1.0f32, 1.0] {
        // La pluma: se levanta con un susto y cae al dormir.
        let (tx, ty) = (
            c.x + side * (13.8 + 2.6 * pose.asleep) + pose.look,
            cy - 12.2 - 1.0 * pose.wide + 3.8 * pose.asleep,
        );
        let (near, far) = (c.x + side * 4.5, c.x + side * 13.5);
        let tuft = [
            Seg::MoveTo(near, cy - 6.8),
            Seg::QuadTo((near + tx) / 2.0, cy - 11.2, tx, ty),
            Seg::QuadTo(far + side * 1.2, (ty + cy - 5.5) / 2.0, far, cy - 4.2),
            Seg::Close,
        ];
        silhouette(ui, Shape::Path(&tuft, true, None), plume);
    }
    silhouette(
        ui,
        Shape::Round(Rect::from_center(Point::new(c.x, cy + 0.6), 28.6, 20.2), 10.1),
        plume,
    );
    let x = c.x + pose.look * 1.2;
    for side in [-1.0f32, 1.0] {
        ui.c.fill_circle(Point::new(x + side * 6.2, cy - 0.8), 7.0, disc);
    }
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(x + side * 6.2 + pose.look * 0.9, cy - 1.0 + pose.look_y * 1.1);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 5.4), side, dark, 0.8);
        let (open, bend) = pose.lids_of(side);
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, dark, 0.68 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            draw_lid(ui, eye, bend, dark, 0.68);
        } else {
            let r = 3.8 * pose.eyes(0.16);
            let h = (2.0 * r * open).max(1.5);
            ui.c.fill_rrect(Rect::from_center(eye, 2.0 * r, h), r.min(h / 2.0), dark);
            if open > 0.55 {
                let glint = Point::new(eye.x + 1.0 + pose.look * 0.5, eye.y - 1.0 + pose.look_y * 0.5);
                ui.c.fill_circle(glint, 1.1 * pose.pupils(), Color::white(0.96));
            }
        }
        let cheek = Rect::from_center(Point::new(x + side * 10.4, cy + 3.8), 3.2, 1.8);
        ui.c.fill_rrect(cheek, 0.9, palette::FOCUS.with_alpha(0.6 * pose.cheeks));
    }
    let (x, y) = (x + pose.look * 0.4, cy + 3.2);
    if pose.mouth > 0.05 {
        let (w, h) = (3.0 + 1.4 * pose.mouth, 2.2 + 2.8 * pose.mouth);
        ui.c.fill_rrect(Rect::from_center(Point::new(x, y + 2.0), w, h), 1.6f32.min(h / 2.0), dark);
    }
    let y = y - 0.8 * pose.mouth;
    let beak = [
        Seg::MoveTo(x, y - 1.6),
        Seg::LineTo(x + 2.4, y + 0.6),
        Seg::LineTo(x, y + 3.0),
        Seg::LineTo(x - 2.4, y + 0.6),
        Seg::Close,
    ];
    ui.c.path(&beak, Some(gold), None);
}
