//! Buh, el fantasma.

use super::*;

/// Buh, el fantasma: todo él es la cara.
pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    const HALF: f32 = 12.0;
    let cy = c.y + 0.4;
    let (left, right) = (c.x - HALF, c.x + HALF);
    let (top, bottom) = (cy - 11.4, cy + 10.2);
    // Tres ondas abajo, que se quedan atrás cuando mira a un lado.
    let trail = -1.6 * pose.look;
    let mut sheet = vec![
        Seg::MoveTo(left + trail, bottom),
        Seg::QuadTo(left, bottom - 5.0, left, top + HALF),
        Seg::ArcTo(HALF, HALF, 0.0, false, true, right, top + HALF),
        Seg::QuadTo(right, bottom - 5.0, right + trail, bottom),
    ];
    for i in 0..3 {
        let from = right + trail - 8.0 * i as f32;
        sheet.push(Seg::QuadTo(from - 4.0, bottom - 5.5, from - 8.0, bottom));
    }
    sheet.push(Seg::Close);
    let white = tint_color(tint).unwrap_or(Color::white(0.96));
    silhouette(ui, Shape::Path(&sheet, true, Some(1.0)), white);
    // Teñida de un color, en un notch claro la cara también va oscura.
    let inked = ui.c.look().light && !matches!(tint, MascotTint::Own | MascotTint::White);
    let dark = if inked { Color::white(1.0) } else { Color::black(1.0) };
    if tint != MascotTint::Own {
        // Un lazo, que se mueve menos que la cara.
        let (x, y) = (c.x + pose.look * 1.2, cy + 6.0);
        let mut bow = Vec::new();
        for side in [-1.0f32, 1.0] {
            bow.extend([
                Seg::MoveTo(x, y),
                Seg::LineTo(x + side * 4.6, y - 2.5),
                Seg::QuadTo(x + side * 5.4, y, x + side * 4.6, y + 2.5),
                Seg::Close,
            ]);
        }
        let color = accent(tint);
        ui.c.path(&bow, Some(color), Some((color, 0.6)));
        ui.c.fill_circle(Point::new(x, y), 1.4, dark.with_alpha(0.55));
    }
    let face = Point::new(c.x + pose.look * 2.6, cy - 2.4 + pose.look_y * 1.8);
    for side in [-1.0f32, 1.0] {
        let eye = Point::new(face.x + side * 4.7, face.y);
        let (open, bend) = pose.lids_of(side);
        draw_brow(ui, &pose, Point::new(eye.x, eye.y - 5.0), side, dark, 0.6);
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, dark, 0.62 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            draw_lid(ui, eye, bend, dark, 0.6);
        } else {
            let k = pose.eyes(0.2);
            let at = Rect::from_center(eye, 4.4 * k, (6.2 * k * open).max(1.4));
            ui.c.fill_rrect(at, at.w.min(at.h) / 2.0, dark);
            if tint != MascotTint::Own && open > 0.6 {
                ui.c.fill_circle(
                    Point::new(eye.x + 0.8, eye.y - 1.4 * k),
                    0.8,
                    if inked { Color::black(0.95) } else { Color::white(0.95) },
                );
            }
        }
        let cheek = Rect::from_center(Point::new(face.x + side * 7.4, face.y + 4.6), 3.6, 2.2);
        ui.c.fill_rrect(cheek, 1.1, blush(tint).with_alpha(pose.cheeks));
    }
    // Siempre tiene la boca un poco abierta: es lo que hace un fantasma.
    // Más abierta se le saldría por el borde: crece a lo ancho.
    let (w, h) = (2.6 + 1.6 * pose.mouth, 2.0 + 3.4 * pose.mouth.min(1.0));
    ui.c.fill_rrect(Rect::new(face.x - w / 2.0, face.y + 4.4, w, h), w.min(h) / 2.0, dark);
}
