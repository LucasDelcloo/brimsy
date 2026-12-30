//! Una barra de desplazamiento fina: dice que hay más y dónde se está, y se
//! puede arrastrar. Sin ella, quien no prueba la rueda no sabe que la lista
//! sigue (la pidieron en Reddit para Ajustes y para los programas de Inicio).

use crate::ui::{wid_in, CursorKind, Ui, WidgetId};
use notchi_core::geom::{lerp, Color, Rect};
use notchi_core::scroll_bar::Extent;

/// Lo ancha que es en reposo, y con el puntero encima (dp).
const THIN: f32 = 3.0;
const WIDE: f32 = 6.0;
const WIDEN_S: f64 = 0.14;

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollBar {
    /// Dónde del tirador se cogió (dp desde su principio), mientras se arrastra.
    grab: Option<f32>,
}

impl ScrollBar {
    /// La dibuja en `track`, pegada a su borde derecho; `ink` es su color
    /// entero. Devuelve a dónde se desplaza mientras se tiene cogida, también
    /// quieta: quien la suelta es el botón, no el puntero.
    pub fn draw(&mut self, ui: &mut Ui, id: WidgetId, track: Rect, of: Extent, scroll: f32, ink: Color) -> Option<f32> {
        let Some((y, len)) = of.thumb(track.h, scroll) else {
            self.grab = None;
            return None;
        };
        let resp = ui.interact(id, track, CursorKind::Arrow);
        let held = ui.input.mouse.filter(|_| resp.pressed).map(|m| m.y - track.y);
        if !resp.pressed {
            self.grab = None;
        }
        let mut top = y;
        let to = held.map(|at| {
            // En el tirador se coge por ahí; fuera de él, salta bajo el puntero.
            let grab = *self
                .grab
                .get_or_insert(if (y..=y + len).contains(&at) { at - y } else { len / 2.0 });
            let to = of.scroll_at(track.h, at - grab);
            top = of.thumb(track.h, to).map_or(y, |(y, _)| y);
            to
        });
        let lit = if resp.hovered || resp.pressed { 1.0 } else { 0.0 };
        let lit = ui.ease(wid_in(id, ".lit", 0), 0.0, lit, WIDEN_S);
        let w = lerp(THIN, WIDE, lit);
        let r = Rect::new(track.right() - 3.0 - w, track.y + top, w, len);
        ui.c.fill_rrect(r, w / 2.0, ink.mul_alpha(lerp(0.32, 0.6, lit)));
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::{wid, Input};
    use notchi_core::geom::Point;
    use windows::Win32::Foundation::{HWND, RECT};

    const TRACK: Rect = Rect {
        x: 90.0,
        y: 10.0,
        w: 10.0,
        h: 200.0,
    };
    const OF: Extent = Extent {
        content: 1000.0,
        view: 250.0,
    };

    /// Pulsa en `from` y arrastra por `path`; devuelve el desplazamiento
    /// tras cada paso, que la barra recibe de vuelta como en la ventana.
    fn drag(from: f32, path: &[f32]) -> Vec<f32> {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(100, 220).unwrap();
        let (mut input, mut bar, mut scroll) = (Input::default(), ScrollBar::default(), 0.0);
        (input.down, input.pressed_id) = (true, Some(wid("bar")));
        input.press_pos = Some(Point::new(95.0, from));
        let mut seen = Vec::new();
        for (i, y) in [from].iter().chain(path).enumerate() {
            input.mouse = Some(Point::new(95.0, *y));
            let mut canvas = gfx.begin(RECT::default()).unwrap();
            let mut hits = Vec::new();
            let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 1.0 + i as f64);
            scroll = bar
                .draw(&mut ui, wid("bar"), TRACK, OF, scroll, Color::white(1.0))
                .unwrap_or(scroll);
            drop(canvas);
            gfx.end().unwrap();
            seen.push(scroll);
        }
        seen
    }

    #[test]
    fn it_follows_the_pointer_from_where_it_was_taken() {
        // El tirador mide 50 de 200: 150 de recorrido para 750.
        assert_eq!(drag(20.0, &[50.0, 170.0, 400.0, 20.0]), [0.0, 150.0, 750.0, 750.0, 0.0]);
    }

    #[test]
    fn held_still_it_stays_where_it_is() {
        // Entre dos filas: quieta también dice dónde, o se iría a una.
        assert_eq!(drag(20.0, &[51.0, 51.0, 51.0]), [0.0, 155.0, 155.0, 155.0]);
    }

    #[test]
    fn a_click_off_the_thumb_brings_it_under_the_pointer() {
        assert_eq!(drag(110.0, &[120.0]), [375.0, 425.0]);
    }
}
