//! Las cuentas de una barra de desplazamiento: dónde va el tirador y a dónde
//! lleva arrastrarlo.

/// Lo más corto que se queda el tirador, para poder cogerlo (dp).
const LEAST: f32 = 28.0;

/// Lo que se desplaza: el alto de todo y el de lo que se ve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub content: f32,
    pub view: f32,
}

impl Extent {
    /// Hasta dónde se desplaza; 0 si cabe todo.
    pub fn max(&self) -> f32 {
        (self.content - self.view).max(0.0)
    }

    /// Dónde empieza el tirador en una pista de largo `track`, y su largo.
    /// `None` si cabe todo: entonces no hay barra.
    pub fn thumb(&self, track: f32, scroll: f32) -> Option<(f32, f32)> {
        let max = self.max();
        // Una medida que aún no se sabe (NaN) tampoco tiene barra.
        if max.is_nan() || max < 1.0 || track <= LEAST {
            return None;
        }
        let len = (track * self.view / self.content).clamp(LEAST, track);
        let at = if scroll.is_nan() { 0.0 } else { scroll / max };
        Some((at.clamp(0.0, 1.0) * (track - len), len))
    }

    /// El desplazamiento que deja el tirador empezando en `y`.
    pub fn scroll_at(&self, track: f32, y: f32) -> f32 {
        match self.thumb(track, 0.0) {
            Some((_, len)) if track > len => (y / (track - len)).clamp(0.0, 1.0) * self.max(),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Extent = Extent {
        content: 1000.0,
        view: 250.0,
    };

    #[test]
    fn there_is_no_bar_when_everything_fits() {
        assert_eq!(
            Extent {
                content: 200.0,
                view: 250.0
            }
            .thumb(250.0, 0.0),
            None
        );
        assert_eq!(
            Extent {
                content: 250.4,
                view: 250.0
            }
            .thumb(250.0, 0.0),
            None
        );
        assert_eq!(Extent { content: 0.0, view: 0.0 }.thumb(0.0, 0.0), None);
    }

    #[test]
    fn it_goes_from_one_end_to_the_other() {
        assert_eq!(LONG.thumb(200.0, 0.0), Some((0.0, 50.0)));
        assert_eq!(LONG.thumb(200.0, 750.0), Some((150.0, 50.0)));
        assert_eq!(LONG.thumb(200.0, 9000.0), Some((150.0, 50.0)), "no se sale");
        assert_eq!(LONG.thumb(200.0, f32::NAN), Some((0.0, 50.0)));
    }

    #[test]
    fn a_very_long_page_still_has_something_to_hold() {
        let (_, len) = Extent {
            content: 90000.0,
            view: 250.0,
        }
        .thumb(200.0, 0.0)
        .unwrap();
        assert_eq!(len, LEAST);
    }

    #[test]
    fn dragging_undoes_what_drawing_does() {
        for scroll in [0.0, 120.0, 750.0] {
            let (y, _) = LONG.thumb(200.0, scroll).unwrap();
            assert!((LONG.scroll_at(200.0, y) - scroll).abs() < 0.01);
        }
        assert_eq!((LONG.scroll_at(200.0, -40.0), LONG.scroll_at(200.0, 900.0)), (0.0, 750.0));
    }
}
