//! Reconoce el toque de la tecla de Windows: pulsada y soltada sin ninguna otra
//! por medio ni un modificador ya pulsado. Win+E y los demás atajos no lo son.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

/// Las dos teclas de Windows.
const KEYS: [u32; 2] = [0x5B, 0x5C];
/// Sin repetirse durante este tiempo ya no está pulsada: soltarla no se vio (la
/// pantalla de bloqueo se la quedó).
const STALE_MS: u32 = 1200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinTap {
    /// La que está pulsada, y cuándo se vio por última vez.
    held: Option<(u32, u32)>,
    clean: bool,
}

impl WinTap {
    /// Una tecla de verdad (no la que manda un programa) a la hora `at`, en
    /// milisegundos; `modifier`, si Ctrl, Alt o Mayús están pulsadas. Devuelve
    /// si acaba de terminar un toque.
    pub fn key(&mut self, vk: u32, down: bool, modifier: bool, at: u32) -> bool {
        if !KEYS.contains(&vk) {
            self.clean &= !down;
            return false;
        }
        let held = self.held.filter(|(_, last)| at.wrapping_sub(*last) < STALE_MS);
        match (down, held) {
            // Pulsada, Windows la repite.
            (true, Some((k, _))) if k == vk => self.held = Some((k, at)),
            (true, Some(_)) => self.clean = false,
            (true, None) => {
                self.held = Some((vk, at));
                self.clean = !modifier;
            }
            (false, _) => {
                let tap = self.clean && self.held.is_some_and(|h| h.0 == vk);
                *self = Self::default();
                return tap;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: u32 = 0x5B;
    const R: u32 = 0x5C;
    const E: u32 = 0x45;

    fn feed(keys: &[(u32, bool, u32)]) -> Vec<bool> {
        let mut t = WinTap::default();
        keys.iter().map(|(vk, down, at)| t.key(*vk, *down, false, *at)).collect()
    }

    #[test]
    fn down_and_up_alone_is_a_tap_also_when_it_repeats() {
        assert_eq!(feed(&[(L, true, 0), (L, false, 80)]), [false, true]);
        assert_eq!(
            feed(&[(R, true, 0), (R, true, 500), (R, true, 530), (R, false, 560)]),
            [false, false, false, true]
        );
        assert_eq!(feed(&[(L, true, 0), (L, false, 4000)]), [false, true], "sin repetición también");
    }

    #[test]
    fn a_shortcut_is_not_a_tap() {
        assert_eq!(feed(&[(L, true, 0), (E, true, 50), (E, false, 90), (L, false, 120)]), [false; 4]);
        assert_eq!(
            feed(&[(L, true, 0), (R, true, 50), (R, false, 90), (L, false, 120)]),
            [false; 4],
            "las dos a la vez"
        );
        let mut t = WinTap::default();
        t.key(L, true, true, 0);
        assert!(!t.key(L, false, false, 50), "con Ctrl ya pulsada");
        assert_eq!(feed(&[(L, false, 0)]), [false], "no se vio pulsar");
    }

    #[test]
    fn a_release_that_was_never_seen_does_not_spoil_the_next_tap() {
        let mut t = WinTap::default();
        t.key(L, true, false, 0);
        t.key(E, true, false, 10);
        assert!(!t.key(L, true, false, 9000));
        assert!(t.key(L, false, false, 9080));
    }

    #[test]
    fn a_key_let_go_in_between_does_not_count() {
        assert_eq!(feed(&[(L, true, 0), (E, false, 20), (L, false, 80)]), [false, false, true]);
    }
}
