//! Qué hay de nuevo: lo más reciente de `CHANGELOG.md`, que va dentro del
//! programa. Está en inglés, como el archivo.

use super::*;
use notchi_core::changelog::{newest, News};
use std::sync::OnceLock;

const PAD_X: f32 = 18.0;
const PAD_Y: f32 = 14.0;
const GAP: f32 = 9.0;
const DOT_X: f32 = 14.0;

pub(super) fn news(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) {
    static NEWS: OnceLock<Option<News>> = OnceLock::new();
    let Some(n) = NEWS.get_or_init(|| newest(include_str!("../../../../CHANGELOG.md"))) else {
        return;
    };
    let c = ctl.c();
    if let Some(v) = n.version {
        p.note(ui, ctl, &notchi_core::tf!("Versión {}", "Version {}", v));
    }
    let st = TextStyle::new(13.0).color(c.text).wrap().top();
    let w = p.w - 2.0 * (PAD + PAD_X) - DOT_X;
    for (part, items) in &n.parts {
        let title = match part.as_str() {
            "New" => t!("Nuevo", "New"),
            "Better" => t!("Mejor", "Better"),
            "Fixed" => t!("Arreglado", "Fixed"),
            other => other,
        };
        p.header(ui, ctl, title);
        let tall: Vec<f32> = items.iter().map(|i| ui.c.measure(i, &st, w).1).collect();
        let h = tall.iter().sum::<f32>() + GAP * (items.len() - 1) as f32 + 2.0 * PAD_Y;
        let r = p.free_card(ui, ctl, h);
        let mut y = r.y + PAD_Y;
        for (item, h) in items.iter().zip(tall) {
            ui.c.fill_circle(Point::new(r.x + PAD_X + 2.0, y + 9.0), 2.0, c.text2);
            ui.c.text(item, Rect::new(r.x + PAD_X + DOT_X, y, w, h + 2.0), &st);
            y += h + GAP;
        }
    }
}
