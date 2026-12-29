//! Por dónde va el trabajo de una herramienta del usuario que lo dice
//! (`--progress`): una raya bajo su mascota, en el notch cerrado. Se desliza de
//! un valor al siguiente, y aparece y se va con un fundido.

use crate::fade::{Fade, Glide};

/// Lo que mide, de ancho y de alto (dp). Cabe bajo cada una aunque haya varias.
pub const LINE_W: f32 = 60.0;
pub const LINE_H: f32 = 2.0;
/// Lo que tarda en llegar al valor nuevo, y en aparecer o irse (s).
pub const GLIDE_S: f64 = 0.3;
const FADE_S: f64 = 0.16;
/// Sin dibujarse más de esto, lo que se enseñaba ya no vale: empieza de nuevo.
const AWAY_S: f64 = 1.0;

/// La que hace falta ahora.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub session: u64,
    /// A cuánto del centro del notch.
    pub x: f32,
    /// Lo que se ve de su mascota: la raya se va con ella.
    pub seen: f32,
    pub percent: u8,
}

/// La que hay que dibujar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub x: f32,
    /// Lo llena que está, de 0 a 1.
    pub share: f32,
    pub alpha: f32,
}

#[derive(Debug)]
struct Line {
    want: Want,
    share: Glide,
    on: Fade,
}

#[derive(Debug, Default)]
pub struct Lines {
    list: Vec<Line>,
    last: f64,
}

impl Lines {
    /// Las de este fotograma, y si alguna sigue en movimiento. La que ya no está
    /// en `want` se desvanece donde estaba. Con `calm`, sin deslizarse.
    pub fn step(&mut self, want: &[Want], now: f64, calm: bool) -> (Vec<Shown>, bool) {
        if now - self.last > AWAY_S {
            self.list.clear();
        }
        self.last = now;
        for w in want {
            match self.list.iter_mut().find(|l| l.want.session == w.session) {
                Some(l) => l.want = *w,
                None => self.list.push(Line {
                    want: *w,
                    share: Glide::default(),
                    on: Fade::still(0.0),
                }),
            }
        }
        let mut moving = false;
        let mut shown = Vec::with_capacity(self.list.len());
        self.list.retain_mut(|l| {
            let wanted = want.iter().any(|w| w.session == l.want.session);
            l.on.aim(if wanted { 1.0 } else { 0.0 }, FADE_S, now);
            let to = l.want.percent.min(100) as f32 / 100.0;
            let (share, sliding) = l.share.toward(to, GLIDE_S, now);
            let fading = !l.on.done(now);
            moving |= fading || (sliding && !calm);
            shown.push(Shown {
                x: l.want.x,
                share: if calm { to } else { share },
                alpha: l.on.at(now) * l.want.seen.clamp(0.0, 1.0),
            });
            wanted || fading
        });
        shown.retain(|s| s.alpha > 0.0);
        (shown, moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(session: u64, percent: u8) -> Want {
        Want {
            session,
            x: 0.0,
            seen: 1.0,
            percent,
        }
    }

    #[test]
    fn it_glides_to_the_next_value_and_rests() {
        let mut l = Lines::default();
        assert_eq!(l.step(&[at(1, 40)], 10.0, false), (vec![], true), "aparece poco a poco");
        let (s, moving) = l.step(&[at(1, 40)], 10.5, false);
        assert_eq!((s[0].share, s[0].alpha, moving), (0.4, 1.0, false));
        assert!(l.step(&[at(1, 60)], 11.0, false).1);
        let (s, moving) = l.step(&[at(1, 60)], 11.1, false);
        assert!(moving && s[0].share > 0.4 && s[0].share < 0.6);
        // Atrás también se desliza: el trabajo puede empezar otra parte.
        l.step(&[at(1, 10)], 11.1, false);
        let (s, _) = l.step(&[at(1, 10)], 11.2, false);
        assert!(s[0].share < 0.6 && s[0].share > 0.1);
        assert_eq!(l.step(&[at(1, 10)], 11.9, false).1, false, "quieta no pide nada");
    }

    #[test]
    fn it_fades_where_it_was_when_the_job_ends() {
        let mut l = Lines::default();
        l.step(&[at(1, 80)], 0.0, false);
        l.step(&[at(1, 80)], 0.5, false);
        assert!(l.step(&[], 1.0, false).1);
        let (s, moving) = l.step(&[], 1.05, false);
        assert!(moving && s[0].alpha < 1.0 && s[0].share == 0.8);
        assert_eq!(l.step(&[], 1.5, false), (vec![], false));
        assert!(l.list.is_empty());
        // La de otro sale mientras la suya se va.
        l.step(&[at(1, 80)], 1.6, false);
        l.step(&[at(1, 80)], 2.0, false);
        l.step(&[at(2, 20)], 2.1, false);
        assert_eq!(l.step(&[at(2, 20)], 2.15, false).0.len(), 2);
    }

    #[test]
    fn after_a_while_out_of_sight_it_starts_afresh() {
        let mut l = Lines::default();
        l.step(&[at(1, 90)], 0.0, false);
        l.step(&[at(1, 5)], 60.0, false);
        let (s, _) = l.step(&[at(1, 5)], 60.1, false);
        assert_eq!(s[0].share, 0.05, "no baja desde el de antes");
    }

    #[test]
    fn without_animations_it_only_fades() {
        let mut l = Lines::default();
        l.step(&[at(1, 10)], 0.0, true);
        l.step(&[at(1, 10)], 0.5, true);
        let (s, moving) = l.step(&[at(1, 90)], 0.6, true);
        assert_eq!((s[0].share, moving), (0.9, false));
    }

    #[test]
    fn a_ducking_mascot_takes_it_along() {
        let mut l = Lines::default();
        l.step(&[at(1, 10)], 0.0, false);
        let half = Want { seen: 0.5, ..at(1, 10) };
        assert_eq!(l.step(&[half], 0.5, false).0[0].alpha, 0.5);
        assert!(l.step(&[Want { seen: 0.0, ..half }], 0.6, false).0.is_empty());
    }
}
