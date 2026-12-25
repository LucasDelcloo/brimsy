//! Deslizar dos dedos hacia abajo o hacia arriba en el panel táctil: hacia
//! abajo, en una página, se tira de un panel; hacia arriba se devuelve.
//!
//! Vale un gesto por vez, como a los lados ([`crate::swipe`]): lo que Windows
//! sigue mandando por inercia no abre ni cierra nada más. Y si una lista se
//! movió con él, el gesto entero es de la lista, también al llegar a su final.

/// Sin muescas durante este tiempo, el gesto terminó (segundos).
const GAP_S: f64 = 0.15;
/// Lo que hay que deslizar, en muescas de rueda.
const NOTCHES: f32 = 1.0;

/// Lo que se sabe del panel táctil de este PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touchpad {
    pub present: bool,
    /// Lo que se ve sigue a los dedos ("deslizar hacia abajo desplaza hacia
    /// arriba"), como viene Windows.
    pub natural: bool,
}

impl Default for Touchpad {
    fn default() -> Self {
        Self {
            present: false,
            natural: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pull {
    acc: f32,
    last_t: f64,
    /// Vino en trozos de muesca: son dedos y no una rueda.
    fingers: bool,
    spent: bool,
}

impl Pull {
    /// Una muesca vertical tal como llega. Una rueda las manda enteras; el
    /// panel táctil, en trozos.
    pub fn feel(&mut self, delta: f32, pad: Touchpad, now: f64) {
        self.after_a_pause(now);
        self.fingers |= pad.present && delta.fract().abs() > 0.001;
    }

    /// Si el gesto en marcha es de los dedos.
    pub fn is_fingers(&self) -> bool {
        self.fingers
    }

    /// Si ya hizo lo suyo (o era de una lista): el resto no cuenta.
    pub fn is_spent(&self) -> bool {
        self.spent
    }

    /// Lo que quedó de rueda tras dibujar un frame, y si una lista cogió algo.
    /// Devuelve si los dedos fueron hacia abajo (`true`) o hacia arriba.
    pub fn step(&mut self, left: f32, taken: bool, pad: Touchpad, now: f64) -> Option<bool> {
        self.spent |= taken;
        if left == 0.0 {
            return None;
        }
        self.after_a_pause(now);
        if left.signum() != self.acc.signum() {
            self.acc = 0.0;
        }
        self.acc += left;
        if self.spent || !self.fingers || self.acc.abs() < NOTCHES {
            return None;
        }
        self.spent = true;
        Some((self.acc > 0.0) == pad.natural)
    }

    fn after_a_pause(&mut self, now: f64) {
        if now - self.last_t > GAP_S {
            *self = Self::default();
        }
        self.last_t = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Touchpad = Touchpad {
        present: true,
        natural: true,
    };

    /// `n` muescas de `delta` cada 10 ms desde `t0`.
    fn pull(p: &mut Pull, delta: f32, n: usize, taken: bool, pad: Touchpad, t0: f64) -> Vec<bool> {
        (0..n)
            .filter_map(|i| {
                let t = t0 + i as f64 * 0.01;
                p.feel(delta, pad, t);
                p.step(if taken { 0.0 } else { delta }, taken, pad, t)
            })
            .collect()
    }

    #[test]
    fn one_gesture_does_one_thing_however_long_it_glides() {
        let mut p = Pull::default();
        assert_eq!(pull(&mut p, 0.2, 100, false, PAD, 10.0), [true], "hacia abajo");
        assert_eq!(pull(&mut p, -0.2, 100, false, PAD, 12.0), [false], "hacia arriba");
        assert!(pull(&mut p, 0.1, 5, false, PAD, 14.0).is_empty(), "un roce no");
    }

    #[test]
    fn the_fingers_decide_and_not_the_way_windows_scrolls() {
        let other = Touchpad { natural: false, ..PAD };
        let mut p = Pull::default();
        assert_eq!(pull(&mut p, -0.2, 20, false, other, 10.0), [true]);
        assert_eq!(pull(&mut p, 0.2, 20, false, other, 12.0), [false]);
    }

    #[test]
    fn a_wheel_is_not_two_fingers() {
        let mut p = Pull::default();
        assert!(pull(&mut p, 1.0, 5, false, PAD, 10.0).is_empty());
        let none = Touchpad { present: false, ..PAD };
        assert!(
            pull(&mut p, 0.25, 20, false, none, 12.0).is_empty(),
            "una rueda fina, sin panel táctil"
        );
    }

    #[test]
    fn a_list_keeps_the_whole_gesture() {
        let mut p = Pull::default();
        assert!(pull(&mut p, 0.2, 10, true, PAD, 10.0).is_empty());
        // La lista llegó al final y ya no coge nada: sigue siendo suyo.
        assert!(pull(&mut p, 0.2, 60, false, PAD, 10.1).is_empty());
        assert_eq!(pull(&mut p, 0.2, 10, false, PAD, 12.0), [true], "el siguiente, no");
    }

    #[test]
    fn a_frame_without_wheel_changes_nothing() {
        let mut p = Pull::default();
        p.feel(0.6, PAD, 10.0);
        assert_eq!(p.step(0.6, false, PAD, 10.0), None);
        assert_eq!(p.step(0.0, false, PAD, 10.05), None);
        p.feel(0.6, PAD, 10.1);
        assert_eq!(p.step(0.6, false, PAD, 10.1), Some(true));
    }
}
