//! Disposición de la página Shelf (420×140, spec del Shelf 6.1, D82): la
//! fila de arriba y la tira de tarjetas que se desplaza de lado. Medidas en
//! dp relativas a la esquina superior izquierda del cuerpo.

use crate::geom::Rect;
use std::ops::Range;

/// Contador (o nombre de la tarjeta bajo el puntero) y botones.
pub const TOP_ROW: Rect = Rect::new(40.0, 36.0, 340.0, 18.0);
/// Donde van las tarjetas.
pub const STRIP: Rect = Rect::new(40.0, 58.0, 340.0, 68.0);
/// Lado de la miniatura o el icono.
pub const THUMB: f32 = 36.0;
/// Tarjetas que caben sin desplazar.
pub const VISIBLE: usize = 5;
/// Con pocas, las tarjetas son como si hubiera estas: más anchas, y el nombre
/// se lee mejor.
const FEW: usize = 4;
/// Si no caben todas, las que se ven: la parte que sobra es de la siguiente, y
/// así se sabe que hay más.
const MANY: f32 = 4.5;
/// En medio de la tira asoma lo mismo por cada lado (en tarjetas).
const PEEK: f32 = (MANY - 4.0) / 2.0;
/// Entre dos tarjetas.
const GAP: f32 = 4.0;
/// De la miniatura al borde de arriba de su tarjeta.
const THUMB_TOP: f32 = 4.0;
/// Lado del ✕ de quitar, y lo que lo separa de la esquina.
const CLOSE: f32 = 14.0;
const CLOSE_IN: f32 = 4.0;

/// De una tarjeta a la siguiente, con `n` en la tira.
pub fn pitch(n: usize) -> f32 {
    let shown = match n {
        0..=FEW => FEW as f32,
        VISIBLE => VISIBLE as f32,
        _ => MANY,
    };
    (STRIP.w + GAP) / shown
}

/// La tarjeta `index` de `n` con la tira desplazada `scroll` dp.
pub fn card_rect(body: Rect, index: usize, n: usize, scroll: f32) -> Rect {
    Rect::new(
        body.x + STRIP.x + index as f32 * pitch(n) - scroll,
        body.y + STRIP.y,
        pitch(n) - GAP,
        STRIP.h,
    )
}

/// La miniatura, centrada arriba en la tarjeta.
pub fn thumb_rect(card: Rect) -> Rect {
    Rect::new(card.center().x - THUMB / 2.0, card.y + THUMB_TOP, THUMB, THUMB)
}

/// El ✕, dentro de la esquina superior derecha de la tarjeta.
pub fn close_rect(card: Rect) -> Rect {
    Rect::new(card.right() - CLOSE_IN - CLOSE, card.y + CLOSE_IN, CLOSE, CLOSE)
}

/// Cuánto se puede desplazar la tira con `n` tarjetas.
pub fn max_scroll(n: usize) -> f32 {
    (n as f32 * pitch(n) - GAP - STRIP.w).max(0.0)
}

/// La parada más cercana a `scroll`: en las puntas, pegada al borde; en medio,
/// con un trozo de tarjeta a cada lado.
pub fn stop(scroll: f32, n: usize) -> f32 {
    let pitch = pitch(n);
    (((scroll / pitch + PEEK).round() - PEEK) * pitch).clamp(0.0, max_scroll(n))
}

/// Las tarjetas que se ven, aunque sea en parte.
pub fn visible_range(n: usize, scroll: f32) -> Range<usize> {
    let first = ((scroll / pitch(n)).floor().max(0.0) as usize).min(n);
    let last = (((scroll + STRIP.w) / pitch(n)).ceil().max(0.0) as usize).min(n);
    first..last
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Rect = Rect::new(100.0, 0.0, 420.0, 140.0);

    #[test]
    fn a_full_strip_ends_at_its_edge() {
        for n in [4, 5] {
            assert!(
                (card_rect(BODY, n - 1, n, 0.0).right() - (BODY.x + STRIP.right())).abs() < 0.01,
                "{n}"
            );
            assert!(max_scroll(n) < 0.01, "{n}");
        }
        assert_eq!(card_rect(BODY, 0, 1, 0.0).w, card_rect(BODY, 0, 4, 0.0).w);
    }

    /// Una muesca desde `scroll`, hasta su parada.
    fn scroll_by(scroll: f32, wheel: f32, n: usize) -> f32 {
        stop(scroll - wheel * pitch(n), n)
    }

    #[test]
    fn more_cards_scroll_one_at_a_time() {
        let p = pitch(8);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} {b}");
        near(max_scroll(8), 3.5 * p);
        near(scroll_by(0.0, -1.0, 8), 0.75 * p);
        near(scroll_by(0.75 * p, -1.0, 8), 1.75 * p);
        near(scroll_by(2.75 * p, -1.0, 8), max_scroll(8));
        near(scroll_by(max_scroll(8), 1.0, 8), 2.75 * p);
        near(scroll_by(0.75 * p, 1.0, 8), 0.0);
        assert_eq!(scroll_by(0.0, 1.0, 8), 0.0);
        assert_eq!(scroll_by(max_scroll(8), -1.0, 8), max_scroll(8));
        let last = card_rect(BODY, 7, 8, max_scroll(8));
        assert!((last.right() - (BODY.x + STRIP.right())).abs() < 0.01);
    }

    #[test]
    fn a_piece_of_the_next_card_shows_there_are_more() {
        let strip = Rect::new(BODY.x + STRIP.x, 0.0, STRIP.w, 140.0);
        // Cuánto se ve de cada una.
        let seen = |i, scroll| {
            let c = card_rect(BODY, i, 8, scroll);
            (c.right().min(strip.right()) - c.x.max(strip.x)).max(0.0) / c.w
        };
        assert!(seen(0, 0.0) > 0.99 && (0.3..0.7).contains(&seen(4, 0.0)));
        let middle = scroll_by(scroll_by(0.0, -1.0, 8), -1.0, 8);
        assert!(seen(1, middle) > 0.1 && seen(2, middle) > 0.99 && seen(5, middle) > 0.99 && seen(6, middle) > 0.1);
        let end = max_scroll(8);
        assert!((0.3..0.7).contains(&seen(3, end)) && seen(7, end) > 0.99);
    }

    #[test]
    fn visible_range_includes_cut_cards() {
        assert_eq!(visible_range(8, 0.0), 0..5);
        assert_eq!(visible_range(8, 0.75 * pitch(8)), 0..6);
        assert_eq!(visible_range(3, 0.0), 0..3);
        assert_eq!(visible_range(0, 0.0), 0..0);
    }

    #[test]
    fn everything_stays_inside_the_card() {
        for n in [1, 4, 5, 9] {
            let card = card_rect(BODY, 0, n, 0.0);
            for r in [thumb_rect(card), close_rect(card)] {
                assert!(r.x >= card.x && r.right() <= card.right() && r.y > card.y && r.bottom() < card.bottom());
            }
            assert_eq!(thumb_rect(card).center().x, card.center().x);
        }
    }
}
