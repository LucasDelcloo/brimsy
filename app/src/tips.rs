//! Los rótulos que salen al dejar el puntero quieto sobre un icono. El primero
//! espera un momento; con uno a la vista, los de al lado salen enseguida.

use crate::gfx::TextStyle;
use crate::ui::{Ui, WidgetId};
use notchi_core::geom::{Color, Rect};

const DELAY_S: f64 = 0.55;
/// Lo que dura "enseguida" al pasar de un icono a otro.
const WARM_S: f64 = 0.4;
const SIZE: f32 = 11.0;
const MAX_W: f32 = 290.0;
const BG: Color = Color::rgba(0.17, 0.17, 0.18, 1.0);

#[derive(Debug, Default)]
pub struct Tips {
    over: Option<(WidgetId, f64)>,
    /// Lo que se pulsó: no dice nada hasta que el puntero salga.
    pressed: Option<WidgetId>,
    seen_at: f64,
    now: Option<(Rect, String)>,
}

impl Tips {
    fn leave(&mut self, id: WidgetId) {
        if self.over.is_some_and(|o| o.0 == id) {
            self.over = None;
        }
        if self.pressed == Some(id) {
            self.pressed = None;
        }
    }

    /// El puntero está sobre `id` en `now`: si ya toca decirlo.
    fn due(&mut self, id: WidgetId, now: f64) -> bool {
        if self.pressed == Some(id) {
            return false;
        }
        let since = match self.over {
            Some((o, since)) if o == id => since,
            _ if now - self.seen_at < WARM_S => now - DELAY_S,
            _ => now,
        };
        self.over = Some((id, since));
        let due = now - since >= DELAY_S;
        if due {
            self.seen_at = now;
        }
        due
    }
}

/// Dice `text` junto a `r` mientras el puntero esté encima.
pub fn tip(ui: &mut Ui, id: WidgetId, r: Rect, text: impl FnOnce() -> String) {
    if !ui.hovered(r) {
        return ui.input.tips.leave(id);
    }
    if ui.input.down {
        ui.input.tips.pressed = Some(id);
    }
    let now = ui.now;
    if ui.input.tips.due(id, now) {
        ui.input.tips.now = Some((r, text()));
    } else if ui.input.tips.pressed != Some(id) {
        // Para que salga a su hora sin que el ratón se mueva.
        ui.request_live_fps(20.0);
    }
}

/// Dice `text` junto a `r` ya, sin esperar al puntero: el resultado de lo que se
/// acaba de pulsar ahí.
pub fn say(ui: &mut Ui, r: Rect, text: &str) {
    ui.input.tips.now = Some((r, text.to_string()));
}

/// Lo pinta, encima de todo lo demás.
pub fn draw(ui: &mut Ui, body: Rect) {
    let Some((at, text)) = ui.input.tips.now.take().filter(|t| !t.1.is_empty()) else {
        return;
    };
    let s = TextStyle::new(SIZE);
    let w = ui.c.measure(&text, &s, MAX_W).0.min(MAX_W).ceil() + 16.0;
    let h = 21.0;
    let x = (at.center().x - w / 2.0).clamp(body.x + 8.0, (body.right() - 8.0 - w).max(body.x + 8.0));
    // Debajo; en la última fila, encima.
    let below = at.bottom() + 5.0;
    let y = if below + h > body.bottom() - 4.0 { at.y - h - 3.0 } else { below };
    let r = Rect::new(x, y, w, h);
    ui.c.fill_rrect(r, 7.0, BG);
    ui.c.stroke_rrect(r, 7.0, Color::white(0.1), 1.0);
    ui.c.text(&text, r.inset(8.0, 0.0), &s.center());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_waits_and_the_next_does_not() {
        let mut t = Tips::default();
        assert!(!t.due(1, 10.0) && !t.due(1, 10.4) && t.due(1, 10.6));
        t.leave(1);
        assert!(t.due(2, 10.7), "ya había uno a la vista");
        t.leave(2);
        assert!(!t.due(1, 12.0), "ha pasado un rato");
    }

    #[test]
    fn a_press_silences_it_until_the_pointer_leaves() {
        let mut t = Tips::default();
        t.due(1, 0.0);
        t.pressed = Some(1);
        assert!(!t.due(1, 5.0));
        t.leave(1);
        assert!(!t.due(1, 6.0) && t.due(1, 7.0));
    }
}
