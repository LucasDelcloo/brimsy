//! Las filas que se quitan de una lista no desaparecen de golpe: se van hacia un
//! lado mientras se apagan, una tras otra, y la lista se cierra detrás.

/// Lo que tarda una fila en irse, lo que espera cada una a la de antes, y lo que
/// espera como mucho la última (s).
const LEAVE_S: f64 = 0.2;
const STEP_S: f64 = 0.035;
const LAST_S: f64 = 0.12;

/// La fila `i` de las que se van, `t` segundos después de quitarlas: cuánto se
/// ha apartado (0 a 1) y cuánto se ve. `None` si ya se fue.
pub fn swept(i: usize, t: f64) -> Option<(f32, f32)> {
    let t = (t - (i as f64 * STEP_S).min(LAST_S)) / LEAVE_S;
    if t >= 1.0 {
        return None;
    }
    let left = 1.0 - t.max(0.0) as f32;
    Some((1.0 - left.powi(3), left.powf(1.5)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_leaves_and_does_not_come_back() {
        assert_eq!(swept(0, 0.0), Some((0.0, 1.0)));
        let (at, seen) = swept(0, 0.1).unwrap();
        assert!(at > 0.8 && (0.2..0.5).contains(&seen), "sale rápido y frena: {at} {seen}");
        assert_eq!(swept(0, 0.21), None);
    }

    #[test]
    fn they_go_one_after_another_but_never_take_long() {
        assert_eq!(swept(2, 0.05), Some((0.0, 1.0)), "aún espera su turno");
        for i in [3, 10, 200] {
            assert!(swept(i, 0.2).is_some());
            assert_eq!(swept(i, 0.33), None, "{i}");
        }
    }
}
