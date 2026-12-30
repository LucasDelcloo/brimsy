//! Las filas de una lista que se desliza: siguen a la rueda o a los dedos, y
//! la que está bajo el puntero crece un poco. Las usan el portapapeles, la
//! página To-do y el planificador, para que las tres se sientan igual.

use crate::scroll_bar::ScrollBar;
use crate::ui::{Ui, WidgetId};
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::planner_layout::is_drag;
use notchi_core::row_scroll::RowScroll;
use notchi_core::scroll_bar::Extent;
use notchi_core::shuffle::Shuffle;
use notchi_core::wave::Wave;

/// Cuánto crece la fila bajo el puntero, y hasta dónde llega a las de al lado
/// (en filas).
const GROW: f32 = 0.13;
const REACH: f32 = 0.85;
/// Cuánto se apagan las demás.
const DIM: f32 = 0.3;
/// Lo que la fila crecida asoma de la lista (dp).
const SPILL: f32 = 2.0;

/// Lo que una lista recuerda entre frames.
#[derive(Clone, Debug, Default)]
pub struct SoftRows {
    scroll: RowScroll,
    lens: Wave,
    shuffle: Shuffle,
    /// Lo alto que es el resalte: con filas desiguales, lo de la suya.
    tall: f32,
    bar: ScrollBar,
}

/// La lista en este frame.
pub struct RowsView<'a> {
    list: Rect,
    edges: &'a [f32],
    scroll: f32,
    lens: Wave,
    reach: f32,
    calm: bool,
    /// Mientras cambian de sitio: cuánto se aparta cada fila y cuánto se ve.
    slides: Vec<(f32, f32)>,
    moving: bool,
}

/// Una fila a la vista.
#[derive(Clone, Copy, Debug)]
pub struct RowLook {
    pub r: Rect,
    /// Lo que asoma de ella (0..=1), y lo encendido que va su texto.
    pub shown: f32,
    pub alpha: f32,
    /// La parte que se ve: solo ahí se pulsa.
    seen: Rect,
    grow: f32,
    /// Quieta y sin crecer: el texto se ajusta a los píxeles.
    still: bool,
}

/// Los bordes de `n` filas iguales: el de cada una y el final.
pub fn even(n: usize, row: f32) -> Vec<f32> {
    (0..=n).map(|i| i as f32 * row).collect()
}

/// Lo más que se desplaza una lista de alto `h`: hasta la primera fila desde
/// la que cabe todo lo que queda.
fn furthest(edges: &[f32], h: f32) -> f32 {
    let end = edges.last().copied().unwrap_or(0.0);
    edges.iter().copied().find(|e| end - e <= h + 0.5).unwrap_or(0.0)
}

/// El borde más cercano a `y`, sin pasar de `max`.
fn nearest(edges: &[f32], y: f32, max: f32) -> f32 {
    let near = |best: f32, e: f32| if (e - y).abs() < (best - y).abs() { e } else { best };
    edges.iter().copied().filter(|e| *e <= max).fold(0.0, near)
}

/// La fila que hay en `y` (dp desde el principio de la lista).
fn row_at(edges: &[f32], y: f32) -> Option<usize> {
    edges.windows(2).position(|e| e[0] <= y && y < e[1])
}

impl SoftRows {
    /// Otra lista: empieza arriba, sin deslizarse.
    pub fn reset(&mut self) {
        self.scroll = RowScroll::default();
        self.shuffle = Shuffle::default();
    }

    /// Se desliza lo justo para que la fila `i` se vea entera en una lista de
    /// alto `h`.
    pub fn reveal(&mut self, edges: &[f32], i: usize, h: f32) {
        let (top, bottom) = (edges[i], edges[i + 1]);
        // Hasta un borde de fila: ahí es donde se queda la lista.
        let least = edges.iter().copied().find(|e| bottom - e <= h + 0.5).unwrap_or(top);
        self.scroll.reveal(least.min(top), top);
    }

    pub fn back_up(&mut self) {
        self.scroll.back_up();
    }

    /// Antes de [`SoftRows::begin`]: qué hay en cada fila. Las que cambian de
    /// sitio se deslizan hasta el suyo.
    pub fn arrange(&mut self, ids: &[u64], edges: &[f32], now: f64) {
        self.shuffle.place(ids, edges, now);
    }

    /// Antes de [`SoftRows::begin`]: una barra en `track` que dice cuánto más
    /// hay y se arrastra. Devuelve si la hay: no, si caben todas en el alto `h`.
    pub fn bar(&mut self, ui: &mut Ui, id: WidgetId, track: Rect, row: f32, edges: &[f32], h: f32) -> bool {
        let max = furthest(edges, h);
        // La rueda también va con el puntero sobre la barra.
        if max > 0.0 {
            let w = ui.wheel_in(track);
            if w != 0.0 {
                self.scroll.wheel(w, row, max, ui.now);
            }
        }
        let of = Extent { content: max + h, view: h };
        if let Some(to) = self.bar.draw(ui, id, track, of, self.scroll.at(), Color::white(1.0)) {
            self.scroll.hold(to, max, ui.now);
        }
        of.thumb(track.h, 0.0).is_some()
    }

    /// Atiende la rueda, avanza y empieza a dibujar en `list`: recorta y pinta
    /// el resalte. `edges` son los bordes de las filas ([`even`]); `picks` dice
    /// cuáles se resaltan. Se cierra con [`RowsView::end`].
    pub fn begin<'a>(&mut self, ui: &mut Ui, list: Rect, row: f32, edges: &'a [f32], picks: impl Fn(usize) -> bool) -> RowsView<'a> {
        let (now, calm) = (ui.now, ui.input.calm);
        let max = furthest(edges, list.h);
        // La rueda solo desplaza si no caben todas; si caben, cambia de página.
        if max > 0.0 {
            let w = ui.wheel_in(list);
            if w != 0.0 {
                self.scroll.wheel(w, row, max, now);
            }
        }
        let gliding = self.scroll.step(max, now, calm, |y| nearest(edges, y, max));
        // En píxeles enteros: a medias, el texto tiembla al deslizarse.
        let s = ui.c.scale();
        let scroll = (self.scroll.at() * s).round() / s;
        // Mientras se arrastra algo, lo que hay debajo no se resalta.
        let dragging = ui.input.down && matches!((ui.input.press_pos, ui.input.mouse), (Some(a), Some(b)) if is_drag(b.x - a.x, b.y - a.y));
        let under = ui
            .input
            .mouse
            .filter(|m| list.contains(*m) && !dragging)
            .and_then(|m| row_at(edges, m.y - list.y + scroll))
            .filter(|i| picks(*i));
        let to = under.map(|i| (edges[i] + edges[i + 1]) / 2.0);
        if let Some(h) = under.map(|i| edges[i + 1] - edges[i]) {
            // Al salir, nace con su altura; de una fila a otra, crece por el camino.
            let share = if calm || self.lens.on() < 0.02 { 1.0 } else { 0.3 };
            self.tall += (h - self.tall) * share;
        }
        let lens_moves = self.lens.step(to, now, calm);
        let sliding = !calm && self.shuffle.moving(now);
        let slides = match sliding {
            true => (0..edges.len()).map(|i| self.shuffle.at(i, now)).collect(),
            false => Vec::new(),
        };
        let moving = gliding || lens_moves || sliding;
        if moving {
            ui.request_anim();
        }
        ui.c.clip(list.inset(-SPILL, -SPILL));
        // Un solo resalte, que va de fila en fila con el puntero.
        let glow = Rect::new(list.x, list.y + self.lens.at() - self.tall / 2.0 - scroll, list.w, self.tall);
        ui.c.fill_rrect(glow.inset(-SPILL, -SPILL / 2.0), 8.0, Color::white(0.08 * self.lens.on()));
        RowsView {
            list,
            edges,
            scroll,
            lens: self.lens,
            reach: row * REACH,
            calm,
            slides,
            moving,
        }
    }
}

impl RowsView<'_> {
    /// La fila `i`, o `None` si no se ve.
    pub fn row(&self, i: usize) -> Option<RowLook> {
        let (from, to) = (self.edges[i], self.edges[i + 1]);
        let (dy, fresh) = self.slides.get(i).copied().unwrap_or((0.0, 1.0));
        let r = Rect::new(self.list.x, self.list.y + from - self.scroll + dy, self.list.w, to - from);
        let (top, bottom) = (r.y.max(self.list.y), r.bottom().min(self.list.bottom()));
        if bottom - top < 0.5 {
            return None;
        }
        // Se desvanece al salir de la lista.
        let shown = ((bottom - top) / r.h).min(1.0) * fresh;
        let near = self.lens.near((from + to) / 2.0, self.reach);
        Some(RowLook {
            r,
            shown,
            alpha: shown * (1.0 - DIM * self.lens.on() * (1.0 - near)),
            seen: Rect::new(r.x, top, r.w, bottom - top),
            grow: if self.calm { 1.0 } else { 1.0 + GROW * near },
            still: !self.moving && near < 0.01,
        })
    }

    pub fn end(self, ui: &mut Ui) {
        ui.c.unclip();
    }
}

impl RowLook {
    /// Una fila que se está yendo: se dibuja, pero ya no se pulsa.
    pub fn going(r: Rect, shown: f32) -> Self {
        Self {
            r,
            shown,
            alpha: shown,
            seen: Rect::new(r.x, r.y, 0.0, 0.0),
            grow: 1.0,
            still: false,
        }
    }

    /// La parte de `r` que se ve, para pulsarla.
    pub fn seen(&self, r: Rect) -> Rect {
        let top = r.y.max(self.seen.y);
        Rect::new(r.x, top, r.w, (r.bottom().min(self.seen.bottom()) - top).max(0.0))
    }

    /// Dibuja el texto de `r`, crecido desde su borde izquierdo. `draw` recibe
    /// su sitio, más estrecho cuanto más crece: así no pisa lo de la derecha.
    pub fn text(&self, ui: &mut Ui, r: Rect, draw: impl FnOnce(&mut Ui, Rect)) {
        let outer = ui.c.save_transform();
        let snap = ui.c.set_text_snap(self.still);
        ui.c.scale_about(Point::new(r.x, r.center().y), self.grow);
        draw(ui, Rect::new(r.x, r.y, r.w / self.grow, r.h));
        ui.c.restore_transform(outer);
        ui.c.set_text_snap(snap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_scrolls_until_the_rest_fits() {
        assert_eq!(furthest(&even(10, 20.0), 60.0), 140.0);
        assert_eq!(furthest(&even(3, 20.0), 60.0), 0.0);
        assert_eq!(furthest(&even(0, 20.0), 60.0), 0.0);
        // Encabezados de 22 entre filas de 26: 22+26+26+22+26 en 80.
        let edges = [0.0, 22.0, 48.0, 74.0, 96.0, 122.0];
        assert_eq!(furthest(&edges, 80.0), 48.0);
    }

    #[test]
    fn it_rests_on_the_edge_of_a_row() {
        let edges = [0.0, 22.0, 48.0, 74.0, 96.0, 122.0];
        assert_eq!(nearest(&edges, 26.0, 48.0), 22.0);
        assert_eq!(nearest(&edges, 40.0, 48.0), 48.0);
        assert_eq!(nearest(&edges, 90.0, 48.0), 48.0, "no pasa del final");
    }

    #[test]
    fn the_row_under_the_pointer() {
        let edges = even(5, 20.0);
        assert_eq!(row_at(&edges, 0.0), Some(0));
        assert_eq!(row_at(&edges, 39.9), Some(1));
        assert_eq!(row_at(&edges, 100.0), None, "debajo de la última");
        assert_eq!(row_at(&edges, -1.0), None);
    }
}
