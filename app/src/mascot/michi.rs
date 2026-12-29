//! Michi, la gata.

use super::*;

/// Michi, la gata: ojos ámbar con la pupila en raya, que se le abre del
/// susto, y orejas que van hacia donde mira y caen al dormir.
pub fn draw(ui: &mut Ui, c: Point, pose: Pose, tint: MascotTint) {
    const EYE: f32 = 4.9;
    let cy = c.y + 2.2;
    let white = Color::white(0.96);
    let fur = on_ground(ui, tint_color(tint).unwrap_or(white));
    // Con el pelaje de un color cálido, los ojos ámbar no se verían.
    let amber = match tint {
        MascotTint::Orange | MascotTint::Yellow => Color::hex(0xA8E05F),
        _ => Color::hex(0xFFC857),
    };
    // En un notch claro el iris va con un aro de tinta, la pupila sigue oscura
    // (allí el negro es el fondo) y lo cerrado se oscurece.
    let light = ui.c.look().light;
    let slit = if light { Color::white(1.0) } else { Color::black(1.0) };
    let line = on_ground(ui, amber);
    // Lo de dentro de las orejas: rosa claro si el pelaje ya es cálido.
    let inner = match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFE3D3),
        _ => palette::FOCUS,
    };
    let turned = pose.look * 1.2;
    for side in [-1.0f32, 1.0] {
        let ear = |inner: f32, outer: f32, tip: f32, base: f32| {
            let tip_x = c.x + side * (15.0 + 2.5 * pose.asleep) + turned;
            let tip_y = cy - tip - 1.2 * pose.wide + 4.0 * pose.asleep;
            let (inner, outer) = (c.x + side * inner, c.x + side * outer);
            [
                Seg::MoveTo(inner, cy - base),
                Seg::QuadTo((inner + tip_x) / 2.0, cy - base - 3.5, tip_x, tip_y),
                Seg::QuadTo(outer + side * 0.6, (tip_y + cy - base) / 2.0, outer, cy - base + 2.5),
                Seg::QuadTo((inner + outer) / 2.0, cy - base - 1.0, inner, cy - base),
                Seg::Close,
            ]
        };
        ui.c.path(&ear(6.0, 18.5, 13.8, 6.4), Some(fur), Some((fur, 0.8)));
        ui.c.path(&ear(10.0, 16.6, 11.0, 7.0), Some(inner.with_alpha(0.85)), None);
        let ex = c.x + side * 9.8;
        let eye = Point::new(ex, cy + 0.6);
        let (open, bend) = pose.lids_of(side);
        draw_brow(ui, &pose, Point::new(ex, eye.y - EYE - 1.2), side, line, 0.9);
        if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
            draw_spiral(ui, eye, turns, line, 0.95 * (1.0 - open / 0.15));
        } else if open < 0.15 {
            draw_lid(ui, eye, bend, line, 0.92);
        } else {
            let r = EYE * pose.eyes(0.16);
            let h = (2.0 * r * open).max(1.6);
            let mut iris = Rect::new(ex - r, eye.y - h / 2.0, 2.0 * r, h);
            let mut round = r.min(h / 2.0);
            if light {
                // Medio por fuera y medio por dentro, para no tocar las orejas.
                let rim = Rect::from_center(eye, iris.w + 0.7, iris.h + 0.7);
                ui.c.fill_rrect(rim, round + 0.35, Color::white(1.0));
                iris = Rect::from_center(eye, iris.w - 0.7, iris.h - 0.7);
                round -= 0.35;
            }
            ui.c.fill_rrect(iris, round, amber);
            if open > 0.5 {
                let at = Point::new(ex + pose.look * 1.5, eye.y + pose.look_y * 1.2);
                // Las de un gato: a oscuras, redondas.
                let (w, h) = (2.1 + 3.4 * pose.wide + 5.4 * pose.big, (7.2 * pose.pupils() * open).min(h - 1.0));
                ui.c.fill_rrect(Rect::from_center(at, w, h), w / 2.0, slit);
            }
        }
        let hair = white.with_alpha((0.8 * pose.cheeks).min(1.0));
        let droop = 1.5 * pose.asleep - 1.2 * pose.smile;
        for (y, end) in [(3.6, 2.2), (5.8, 6.6)] {
            let from = Point::new(c.x + side * 17.5, cy + y);
            ui.c.line(from, Point::new(c.x + side * 25.0, cy + end + droop), hair, 1.0);
        }
    }
    let (nx, ny) = (c.x + pose.look * 0.6, cy + 4.6);
    let nose = [
        Seg::MoveTo(nx - 2.0, ny),
        Seg::QuadTo(nx, ny - 0.8, nx + 2.0, ny),
        Seg::QuadTo(nx + 1.2, ny + 1.8, nx, ny + 2.0),
        Seg::QuadTo(nx - 1.2, ny + 1.8, nx - 2.0, ny),
        Seg::Close,
    ];
    ui.c.path(&nose, Some(on_ground(ui, palette::FOCUS)), None);
    if pose.mouth > 0.05 {
        let (w, h) = (3.0 + 2.0 * pose.mouth, 4.4 * pose.mouth);
        ui.c.fill_rrect(Rect::new(nx - w / 2.0, ny + 2.4, w, h), w.min(h) / 2.0, white);
    } else {
        for side in [-1.0, 1.0] {
            ui.c.arc(Point::new(nx + side * 1.7, ny + 2.2), 1.7, 0.25, 0.5, white.with_alpha(0.8), 1.0);
        }
    }
}
