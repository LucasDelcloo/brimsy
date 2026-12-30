//! Varios ayudantes de IA a la vez: una mascota por cada uno, en fila. Cada
//! una llega, cambia de paso y se va por su cuenta; las demás se corren para
//! hacerle sitio o cerrar el hueco.

use crate::agent::Act;
use crate::antics::Antics;
use crate::seats::Guise;
use crate::visit::{Moment, Visit, Visits};

/// Las que se ven a la vez; de las demás, solo cuántas son.
pub const CROWD_MAX: usize = 3;
/// El notch con una sola, el de siempre.
const ALONE_W: f32 = 150.0;
/// Lo que ocupa cada una con lo que la acompaña, que va a su derecha: por eso
/// la cara queda algo a la izquierda del centro de su sitio.
const CELL: f32 = 80.0;
const FACE_DX: f32 = -6.0;
const EDGE: f32 = 14.0;
/// El sitio del "+2".
pub const MORE_W: f32 = 22.0;
/// Lo que tardan en correrse (s).
const SLIDE_S: f64 = 0.3;

/// Lo que hace uno: su sesión, su mascota propia si la tiene, y el paso.
pub type Doing = (u64, Option<Guise>, Act);

/// La que viene a contar algo no es de ninguna sesión.
const GUEST: u64 = u64::MAX;

#[derive(Debug)]
struct Member {
    session: u64,
    visits: Visits,
    from: f32,
    to: f32,
    moved: f64,
}

impl Member {
    fn x(&self, now: f64) -> f32 {
        let t = ((now - self.moved) / SLIDE_S).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * t * t * (3.0 - 2.0 * t)
    }
}

#[derive(Debug, Default)]
pub struct Crowd {
    members: Vec<Member>,
    more: usize,
}

impl Crowd {
    /// Pone a cada una a hacer lo de su ayudante, y despide a las de los que
    /// acabaron. Con `free` a `false` no llega ni cambia ninguna. `resting`:
    /// la mascota ya se ve, y la primera sigue desde ahí. `true` si cambia algo.
    pub fn follow(&mut self, doing: &[Doing], free: bool, resting: bool, now: f64) -> bool {
        let seated = |d: &Doing| self.members.iter().any(|m| m.session == d.0);
        // Primero la que espera al usuario; luego las que ya están.
        let mut chosen: Vec<&Doing> = doing.iter().collect();
        chosen.sort_by_key(|d| (d.2 != Act::Wait, !seated(d)));
        chosen.truncate(CROWD_MAX);
        let mut changed = false;
        for m in &mut self.members {
            if !chosen.iter().any(|d| d.0 == m.session) {
                changed |= m.visits.release(now);
            }
        }
        if !free {
            return changed;
        }
        // En el orden en que llegaron, que no cambia mientras trabajan.
        for (session, who, act) in doing.iter().filter(|d| chosen.iter().any(|c| c.0 == d.0)) {
            let first = self.members.is_empty();
            if let Some(m) = self.members.iter_mut().find(|m| m.session == *session) {
                m.visits.who = *who;
                changed |= m.visits.stay(*act, now);
            } else if self.members.len() < CROWD_MAX {
                // Si no cabe, espera a que se agache la que se va.
                let mut visits = Visits::default();
                visits.here = first && resting && who.is_none();
                visits.who = *who;
                visits.stay(*act, now);
                self.members.push(Member {
                    session: *session,
                    visits,
                    from: f32::NAN,
                    to: f32::NAN,
                    moved: now,
                });
                changed = true;
            }
        }
        let more = doing.len().saturating_sub(CROWD_MAX);
        changed |= std::mem::replace(&mut self.more, more) != more;
        self.arrange(now);
        changed
    }

    fn arrange(&mut self, now: f64) {
        let n = self.members.len();
        let more = self.more_w();
        for (i, m) in self.members.iter_mut().enumerate() {
            let x = match n {
                1 if more == 0.0 => 0.0,
                _ => (i as f32 - (n as f32 - 1.0) / 2.0) * CELL + FACE_DX - more / 2.0,
            };
            if m.to.is_nan() {
                (m.from, m.to) = (x, x);
            } else if m.to != x {
                (m.from, m.to, m.moved) = (m.x(now), x, now);
            }
        }
    }

    fn more_w(&self) -> f32 {
        if self.more > 0 {
            MORE_W
        } else {
            0.0
        }
    }

    /// Quita las que se fueron; `true` si había alguna.
    pub fn tick(&mut self, now: f64) -> bool {
        let before = self.members.len();
        self.members.retain_mut(|m| !m.visits.tick(now));
        let ended = self.members.len() != before;
        if ended {
            self.arrange(now);
        }
        ended
    }

    /// Cuándo se va la próxima.
    pub fn next_change(&self) -> Option<f64> {
        let ends = self.members.iter().filter_map(|m| m.visits.showing()).filter(|v| !v.stays());
        ends.map(|v| v.until()).min_by(f64::total_cmp)
    }

    /// Todas se van.
    pub fn release(&mut self, now: f64) -> bool {
        self.more = 0;
        self.members.iter_mut().filter_map(|m| m.visits.release(now).then_some(())).count() > 0
    }

    /// El puntero llegó al notch: se van pronto, para que se abra.
    pub fn hurry(&mut self, now: f64) {
        self.members.iter_mut().for_each(|m| m.visits.hurry(now));
    }

    /// Pasó algo de `who`: lo cuenta la suya sin que las demás se muevan, o
    /// una que viene solo a eso, si cabe.
    pub fn react(&mut self, who: Option<Guise>, m: Moment, now: f64) {
        let at = self.members.iter().position(|x| x.visits.who == who);
        let at = match at {
            None if self.members.len() >= CROWD_MAX => return,
            None => {
                let mut visits = Visits::default();
                visits.who = who;
                self.members.push(Member {
                    session: GUEST,
                    visits,
                    from: f32::NAN,
                    to: f32::NAN,
                    moved: now,
                });
                self.members.len() - 1
            }
            Some(i) => i,
        };
        self.members[at].visits.act_out(m, now);
        self.arrange(now);
    }

    /// Una caricia a la que está más cerca de `x`, desde el centro.
    pub fn pet(&mut self, x: f32, now: f64, does: Antics) {
        let far = |m: &Member| (m.x(now) - x).abs();
        if let Some(m) = self.members.iter_mut().min_by(|a, b| far(a).total_cmp(&far(b))) {
            m.visits.pet(now, does);
        }
    }

    /// La sesión para la que trabaja la que está más cerca de `x`; `None` si esa
    /// está a otra cosa.
    pub fn worker(&self, x: f32, now: f64) -> Option<u64> {
        let far = |m: &&Member| (m.x(now) - x).abs();
        let near = self.members.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let works = matches!(near.visits.showing()?.moment, Moment::Work(_));
        (works && near.session != GUEST).then_some(near.session)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Cuántas mascotas hay en la fila.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Las que trabajan y no caben.
    pub fn more(&self) -> usize {
        self.more
    }

    /// Las que se ven: de qué sesión es cada una y a cuánto del centro está.
    pub fn seats(&self, now: f64) -> impl Iterator<Item = (u64, f32, Visit)> + '_ {
        let one = move |m: &Member| Some((m.session, m.x(now), m.visits.showing()?));
        self.members.iter().filter_map(one)
    }

    /// Si alguna se está corriendo.
    pub fn sliding(&self, now: f64) -> bool {
        self.members.iter().any(|m| m.from != m.to && now - m.moved < SLIDE_S)
    }

    /// El ancho del notch para que quepan.
    pub fn width(&self) -> f32 {
        match self.members.len() {
            0 | 1 if self.more == 0 => ALONE_W,
            n => (n as f32 * CELL + 2.0 * EDGE + self.more_w()).max(ALONE_W),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_hooks::Helper;
    use crate::visit::Moment;

    const A: Doing = (1, None, Act::Read);
    const CODEX: Guise = Guise {
        who: crate::agent::Who::Built(Helper::Codex),
        slot: 0,
    };
    const B: Doing = (2, Some(CODEX), Act::Run);
    const C: Doing = (3, None, Act::Think);
    const D: Doing = (4, None, Act::Web);

    fn seen(c: &Crowd, now: f64) -> Vec<(f32, Moment)> {
        c.seats(now).map(|(_, x, v)| (x, v.moment)).collect()
    }

    #[test]
    fn alone_it_stands_where_it_always_did() {
        let mut c = Crowd::default();
        assert!(c.follow(&[A], true, false, 0.0));
        assert_eq!((c.width(), seen(&c, 1.0)), (ALONE_W, vec![(0.0, Moment::Work(Act::Read))]));
        assert!(!c.follow(&[A], true, false, 1.0));
        assert_eq!(c.next_change(), None);
    }

    #[test]
    fn a_progress_line_fits_under_each() {
        use crate::work_line::LINE_W;
        let mut c = Crowd::default();
        c.follow(&[A, B, C, D], true, false, 0.0);
        let at: Vec<f32> = c.seats(9.0).map(|(_, x, _)| x).collect();
        assert!(at.windows(2).all(|p| p[1] - p[0] >= LINE_W + 10.0));
        // Sin llegar a las esquinas redondas.
        assert!(at[0] - LINE_W / 2.0 >= 14.0 - c.width() / 2.0, "{at:?}");
        assert!(at[2] + LINE_W / 2.0 <= c.width() / 2.0 - 10.0 - MORE_W);
    }

    #[test]
    fn a_second_one_makes_room_and_the_gap_closes() {
        let mut c = Crowd::default();
        c.follow(&[A], true, false, 0.0);
        assert!(c.follow(&[A, B], true, false, 5.0));
        assert_eq!(c.width(), 2.0 * CELL + 2.0 * EDGE);
        // La primera no salta: se corre desde donde estaba.
        assert_eq!(seen(&c, 5.0)[0].0, 0.0);
        assert!(c.sliding(5.1) && !c.sliding(6.0));
        assert_eq!((seen(&c, 6.0)[0].0, seen(&c, 6.0)[1].0), (-46.0, 34.0));
        // Acabó la primera: se agacha, y solo entonces se cierra el hueco.
        assert!(c.follow(&[B], true, false, 10.0));
        assert_eq!(c.seats(10.0).count(), 2);
        let gone = c.next_change().unwrap();
        assert!(!c.tick(gone - 0.01) && c.tick(gone));
        assert_eq!(seen(&c, gone)[0].0, 34.0);
        assert_eq!(seen(&c, gone + 1.0), vec![(0.0, Moment::Work(Act::Run))]);
        assert_eq!(c.width(), ALONE_W);
    }

    #[test]
    fn news_of_one_does_not_move_the_others() {
        let mut c = Crowd::default();
        c.follow(&[A, B], true, false, 0.0);
        c.react(None, Moment::Proud, 5.0);
        let moments: Vec<_> = seen(&c, 5.1).into_iter().map(|s| s.1).collect();
        assert_eq!(moments, [Moment::Proud, Moment::Work(Act::Run)]);
        // Otra viene solo a contarlo, y se va sola.
        c.react(Some(Helper::Cursor.into()), Moment::Proud, 5.0);
        assert_eq!(c.seats(5.0).count(), 3);
        c.follow(&[A, B], true, false, 5.5);
        assert!(c.tick(9.0));
        let moments: Vec<_> = seen(&c, 9.0).into_iter().map(|s| s.1).collect();
        assert_eq!(moments, [Moment::Work(Act::Read), Moment::Work(Act::Run)]);
    }

    #[test]
    fn each_one_does_its_own_thing() {
        let mut c = Crowd::default();
        c.follow(&[A, B], true, false, 0.0);
        assert!(c.follow(&[(1, None, Act::Write), B], true, false, 3.0));
        let moments: Vec<_> = seen(&c, 3.0).into_iter().map(|s| s.1).collect();
        assert_eq!(moments, [Moment::Work(Act::Write), Moment::Work(Act::Run)]);
    }

    #[test]
    fn the_ones_that_do_not_fit_are_counted_but_not_the_one_that_waits() {
        let mut c = Crowd::default();
        c.follow(&[A, B, C, D], true, false, 0.0);
        assert_eq!((c.seats(0.0).count(), c.more()), (CROWD_MAX, 1));
        // La cuarta necesita al usuario: se va otra, y al agacharse entra.
        let waits = [A, B, C, (4, None, Act::Wait)];
        assert!(c.follow(&waits, true, false, 5.0));
        assert_eq!(c.seats(5.0).count(), CROWD_MAX);
        assert!(c.tick(c.next_change().unwrap()));
        assert!(c.follow(&waits, true, false, 7.0));
        assert!(seen(&c, 7.0).iter().any(|s| s.1 == Moment::Work(Act::Wait)));
        // Y no se va para que vuelva la otra.
        assert!(!c.follow(&[A, B, C, D], true, false, 8.0) || c.next_change().is_none());
    }

    #[test]
    fn with_the_notch_busy_nobody_arrives_but_they_can_leave() {
        let mut c = Crowd::default();
        assert!(!c.follow(&[A], false, false, 0.0) && c.is_empty());
        c.follow(&[A, B], true, false, 1.0);
        assert!(c.follow(&[A], false, false, 2.0));
        assert!(c.tick(3.0));
        assert_eq!(c.seats(3.0).count(), 1);
    }

    #[test]
    fn the_one_under_the_pointer_says_which_session_it_works_for() {
        let mut c = Crowd::default();
        assert_eq!(c.worker(0.0, 0.0), None);
        c.follow(&[A, B], true, false, 0.0);
        assert_eq!((c.worker(-40.0, 1.0), c.worker(40.0, 1.0)), (Some(1), Some(2)));
        // También mientras se va porque llegó el puntero; no si está a otra cosa.
        c.hurry(5.0);
        assert_eq!(c.worker(-40.0, 5.1), Some(1));
        c.pet(40.0, 5.1, Antics::default());
        assert_eq!(c.worker(40.0, 5.2), None);
        // La que viene a contar algo no es de ninguna.
        let mut c = Crowd::default();
        c.react(None, Moment::Proud, 0.0);
        assert_eq!(c.worker(0.0, 1.0), None);
    }

    #[test]
    fn the_pointer_pets_the_one_under_it_and_then_all_leave() {
        let mut c = Crowd::default();
        c.follow(&[A, B], true, false, 0.0);
        c.hurry(5.0);
        c.pet(40.0, 5.1, Antics::default());
        let moments: Vec<_> = seen(&c, 5.1).into_iter().map(|s| s.1).collect();
        assert_eq!(moments, [Moment::Work(Act::Read), Moment::Petted]);
        assert!(c.tick(6.0) && !c.is_empty());
        assert!(c.tick(8.0) && c.is_empty());
        c.follow(&[A, B], true, false, 9.0);
        assert!(c.release(10.0) && c.tick(11.0) && c.is_empty());
    }
}
