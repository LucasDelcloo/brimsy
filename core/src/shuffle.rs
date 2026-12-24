//! Las filas de una lista que cambian de sitio: cada una se desliza desde
//! donde estaba, y las nuevas aparecen poco a poco.

/// Lo que tarda una fila en llegar (s).
const GLIDE_S: f64 = 0.24;

/// Lo que una lista recuerda de su orden.
#[derive(Clone, Debug, Default)]
pub struct Shuffle {
    /// Cada fila: su id, dónde va, y de cuánto más abajo viene (`None`, nueva).
    rows: Vec<(u64, f32, Option<f32>)>,
    t0: f64,
}

impl Shuffle {
    /// Las filas de ahora, con el borde de arriba de cada una. Si el orden
    /// cambió, empiezan a deslizarse; con otra lista entera, no.
    pub fn place(&mut self, ids: &[u64], tops: &[f32], now: f64) {
        if self.rows.iter().map(|r| r.0).eq(ids.iter().copied()) {
            return;
        }
        let left = self.left(now);
        let was = |id: u64| self.rows.iter().find(|r| r.0 == id).map(|r| r.1 + r.2.unwrap_or(0.0) * left);
        let rows: Vec<_> = ids.iter().zip(tops).map(|(id, y)| (*id, *y, was(*id).map(|w| w - y))).collect();
        self.t0 = if rows.iter().any(|r| r.2.is_some()) { now } else { f64::MIN };
        self.rows = rows;
    }

    /// Cuánto le queda al deslizamiento (de 1 a 0): sale rápido y frena.
    fn left(&self, now: f64) -> f32 {
        let t = ((now - self.t0) / GLIDE_S).clamp(0.0, 1.0) as f32;
        (1.0 - t).powi(3)
    }

    pub fn moving(&self, now: f64) -> bool {
        self.left(now) > 0.0
    }

    /// Cuánto se aparta la fila `i` de su sitio y cuánto se ve (0 a 1).
    pub fn at(&self, i: usize, now: f64) -> (f32, f32) {
        let left = self.left(now);
        match self.rows.get(i) {
            Some((_, _, Some(from))) => (from * left, 1.0),
            Some((_, _, None)) => (0.0, 1.0 - left),
            None => (0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPS: [f32; 3] = [0.0, 20.0, 40.0];

    #[test]
    fn a_row_that_goes_down_starts_where_it_was() {
        let mut s = Shuffle::default();
        s.place(&[1, 2, 3], &TOPS, 5.0);
        assert!(!s.moving(5.0), "la primera vez ya están en su sitio");
        s.place(&[2, 3, 1], &TOPS, 6.0);
        assert_eq!([0, 1, 2].map(|i| s.at(i, 6.0).0), [20.0, 20.0, -40.0]);
        let half = s.at(2, 6.1).0;
        assert!((-40.0..0.0).contains(&half), "{half}");
        assert!(!s.moving(6.3));
        assert_eq!(s.at(2, 6.3), (0.0, 1.0));
    }

    #[test]
    fn changing_again_halfway_does_not_jump() {
        let mut s = Shuffle::default();
        s.place(&[1, 2], &TOPS[..2], 0.0);
        s.place(&[2, 1], &TOPS[..2], 1.0);
        let seen = 20.0 + s.at(1, 1.05).0;
        s.place(&[1, 2], &TOPS[..2], 1.05);
        assert!((s.at(0, 1.05).0 - seen).abs() < 1e-4);
    }

    #[test]
    fn a_new_row_fades_in_and_another_list_just_appears() {
        let mut s = Shuffle::default();
        s.place(&[1], &TOPS[..1], 0.0);
        s.place(&[1, 9], &TOPS[..2], 1.0);
        assert_eq!(s.at(1, 1.0), (0.0, 0.0));
        assert_eq!(s.at(1, 2.0), (0.0, 1.0));
        s.place(&[4, 5], &TOPS[..2], 3.0);
        assert!(!s.moving(3.0));
    }
}
