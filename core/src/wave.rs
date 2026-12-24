//! La onda bajo el puntero: lo que está cerca crece y lo de al lado crece un
//! poco, y todo se desliza detrás del ratón en vez de saltar.

/// Lo rápido que la cresta sigue al puntero, y que la onda sale y se va (1/s).
const FOLLOW: f32 = 24.0;
const RISE: f32 = 14.0;
const FALL: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Wave {
    at: f32,
    on: f32,
    last_t: f64,
}

impl Wave {
    /// Avanza hacia `to` (`None`: el puntero no está encima). Con `calm` va
    /// directo. Devuelve si sigue moviéndose.
    pub fn step(&mut self, to: Option<f32>, now: f64, calm: bool) -> bool {
        let dt = (now - self.last_t).clamp(0.0, 0.05) as f32;
        self.last_t = now;
        let goal = to.is_some() as u8 as f32;
        // Al llegar, la cresta nace bajo el puntero.
        let to = match to {
            Some(to) if self.on < 0.02 => {
                self.at = to;
                to
            }
            Some(to) => to,
            None => self.at,
        };
        if calm {
            (self.at, self.on) = (to, goal);
            return false;
        }
        self.at += (to - self.at) * (1.0 - (-dt * FOLLOW).exp());
        self.on += (goal - self.on) * (1.0 - (-dt * if goal > 0.0 { RISE } else { FALL }).exp());
        let moving = (to - self.at).abs() > 0.05 || (goal - self.on).abs() > 0.004;
        if !moving {
            (self.at, self.on) = (to, goal);
        }
        moving
    }

    /// Dónde está la cresta, y cuánto ha salido la onda (0..=1).
    pub fn at(&self) -> f32 {
        self.at
    }

    pub fn on(&self) -> f32 {
        self.on
    }

    /// Cuánto crece lo que está en `x`: 1 en la cresta, casi 0 a dos `reach`.
    pub fn near(&self, x: f32, reach: f32) -> f32 {
        let d = (x - self.at) / reach;
        self.on * (-d * d).exp()
    }

    /// Hacia qué lado se aparta lo que está en `x` (-1..=1).
    pub fn push(&self, x: f32, reach: f32) -> f32 {
        self.on * ((x - self.at) / reach).tanh()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(w: &mut Wave, to: Option<f32>, t: &mut f64, frames: usize) -> bool {
        let mut moving = true;
        for _ in 0..frames {
            *t += 1.0 / 60.0;
            moving = w.step(to, *t, false);
        }
        moving
    }

    #[test]
    fn it_grows_under_the_pointer_and_a_little_beside_it() {
        let (mut w, mut t) = (Wave::default(), 10.0);
        assert!(!run(&mut w, Some(50.0), &mut t, 60), "se queda quieta: no pide más frames");
        assert_eq!(w.near(50.0, 20.0), 1.0);
        assert!(w.near(70.0, 20.0) > 0.3 && w.near(70.0, 20.0) < 0.4);
        assert!(w.near(110.0, 20.0) < 0.001);
        assert!(w.push(30.0, 20.0) < 0.0 && w.push(70.0, 20.0) > 0.0 && w.push(50.0, 20.0) == 0.0);
    }

    #[test]
    fn it_glides_to_another_place_and_goes_away() {
        let (mut w, mut t) = (Wave::default(), 10.0);
        run(&mut w, Some(0.0), &mut t, 60);
        run(&mut w, Some(100.0), &mut t, 2);
        assert!(w.at() > 20.0 && w.at() < 90.0, "a medio camino: {}", w.at());
        assert!(!run(&mut w, None, &mut t, 90));
        assert_eq!(w.on(), 0.0);
        // Al volver, nace donde está el puntero, no donde se fue.
        run(&mut w, Some(7.0), &mut t, 1);
        assert_eq!(w.at(), 7.0);
    }

    #[test]
    fn without_animations_it_is_there_at_once() {
        let mut w = Wave::default();
        assert!(!w.step(Some(30.0), 1.0, true));
        assert_eq!((w.at(), w.on()), (30.0, 1.0));
        assert!(!w.step(None, 1.1, true));
        assert_eq!(w.on(), 0.0);
    }
}
