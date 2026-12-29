//! El notch que va a la pantalla donde está el usuario: la del ratón, o la de
//! la ventana que usa. Cuándo se muda y adónde; quién avisa es cosa de la app.
//!
//! Con calma: hay que llevar un momento en la otra pantalla, y con el notch
//! ocupado espera a que acabe.

use crate::settings::{MonitorChoice, Settings, TopBar};

/// Una pantalla: su rectángulo en el escritorio (izquierda, arriba, derecha,
/// abajo), también negativo. Dos no comparten sitio, y una copia de otra no
/// cuenta como pantalla.
pub type Screen = (i32, i32, i32, i32);

/// Lo que hay que llevar en la otra pantalla: pasar por ella no lo mueve.
pub const DWELL_S: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follows {
    /// La pantalla del puntero.
    Mouse,
    /// La de la ventana activa.
    Work,
}

/// A quién sigue el notch con estos ajustes. Con la barra a lo ancho, a nadie:
/// guarda sitio en su pantalla, y mudarla movería las ventanas de las dos.
pub fn follows(s: &Settings) -> Option<Follows> {
    if s.taskbar_row && s.top_bar != TopBar::Off {
        return None;
    }
    match s.monitor {
        MonitorChoice::Mouse => Some(Follows::Mouse),
        MonitorChoice::Work => Some(Follows::Work),
        _ => None,
    }
}

/// Dónde se queda al arrancar o al cambiar las pantallas, entre las conectadas
/// (id, sitio, principal): en la suya, si sigue ahí; si no, donde esté el
/// usuario; si no se sabe, en la principal.
pub fn stay(here: &str, wanted: Option<Screen>, connected: &[(String, Screen, bool)]) -> Option<usize> {
    let at = |f: &dyn Fn(&(String, Screen, bool)) -> bool| connected.iter().position(f);
    at(&|d| d.0 == here)
        .or_else(|| at(&|d| Some(d.1) == wanted))
        .or_else(|| at(&|d| d.2))
        .or(if connected.is_empty() { None } else { Some(0) })
}

/// Si el notch puede irse ahora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Free {
    Yes,
    /// Lo ocupa algo suyo: cuando acabe se vuelve a preguntar.
    Busy,
    /// Lo impide algo que no avisa al acabar (un botón del ratón pulsado).
    NotYet,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Stay,
    /// Volver a mirar dentro de estos segundos.
    Wait(f64),
    Go(Screen),
}

/// La mudanza pendiente, si la hay.
#[derive(Debug, Default)]
pub struct Follow {
    toward: Option<(Screen, f64)>,
    parked: bool,
}

impl Follow {
    /// El usuario está en `on`, y el notch en `here`. True si acaba de pasar a
    /// otra pantalla: hay que volver en [`DWELL_S`].
    pub fn see(&mut self, on: Screen, here: Screen, now: f64) -> bool {
        if on == here {
            self.forget();
            return false;
        }
        if self.toward.is_some_and(|(s, _)| s == on) {
            return false;
        }
        self.toward = Some((on, now));
        self.parked = false;
        true
    }

    /// Qué hacer ahora. `free` solo se mira cuando ya toca: puede costar.
    pub fn step(&mut self, now: f64, free: impl FnOnce() -> Free) -> Step {
        let Some((to, since)) = self.toward else {
            return Step::Stay;
        };
        let left = since + DWELL_S - now;
        // Un temporizador de Windows puede llegar un pelo antes.
        if left > 0.01 {
            return Step::Wait(left);
        }
        let free = free();
        self.parked = free == Free::Busy;
        match free {
            Free::Busy => Step::Stay,
            Free::NotYet => Step::Wait(DWELL_S),
            Free::Yes => {
                self.toward = None;
                Step::Go(to)
            }
        }
    }

    /// Ya tocaba, y espera a que el notch acabe lo suyo.
    pub fn parked(&self) -> bool {
        self.parked
    }

    pub fn forget(&mut self) {
        self.toward = None;
        self.parked = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Screen = (0, 0, 1920, 1080);
    /// A la izquierda y más arriba: coordenadas negativas.
    const B: Screen = (-2560, -360, 0, 1080);
    const C: Screen = (1920, 0, 3840, 1080);

    fn yes() -> Free {
        Free::Yes
    }

    fn never() -> Free {
        panic!("aún no toca mirarlo")
    }

    #[test]
    fn it_moves_after_a_moment_on_the_other_screen() {
        let mut f = Follow::default();
        assert!(!f.see(A, A, 0.0));
        assert_eq!(f.step(0.0, never), Step::Stay);
        assert!(f.see(B, A, 1.0));
        assert!(!f.see(B, A, 1.2), "ya se sabía");
        assert!(matches!(f.step(1.2, never), Step::Wait(s) if (s - 0.2).abs() < 1e-9));
        assert_eq!(f.step(1.4, yes), Step::Go(B));
        assert_eq!(f.step(2.0, never), Step::Stay, "una sola vez");
    }

    #[test]
    fn passing_by_does_not_move_it() {
        let mut f = Follow::default();
        assert!(f.see(B, A, 0.0));
        assert!(!f.see(A, A, 0.3));
        assert_eq!(f.step(0.4, never), Step::Stay);
        // Por la de en medio hacia la última: cuenta desde que llega a esa.
        assert!(f.see(A, B, 1.0));
        assert!(f.see(C, B, 1.3));
        assert!(matches!(f.step(1.4, never), Step::Wait(_)));
        assert_eq!(f.step(1.7, yes), Step::Go(C));
    }

    #[test]
    fn a_busy_notch_moves_afterwards_if_still_needed() {
        let mut f = Follow::default();
        f.see(B, A, 0.0);
        assert!(!f.parked());
        assert_eq!(f.step(0.4, || Free::Busy), Step::Stay);
        assert!(f.parked());
        assert_eq!(f.step(5.0, yes), Step::Go(B));
        assert!(!f.parked());

        f.see(B, A, 6.0);
        f.step(6.4, || Free::Busy);
        f.see(A, A, 7.0);
        assert!(!f.parked(), "volvió: ya no hace falta");
        assert_eq!(f.step(8.0, never), Step::Stay);

        // Se fue a una tercera mientras esperaba: otra vez el momento.
        f.see(B, A, 9.0);
        f.step(9.4, || Free::Busy);
        assert!(f.see(C, A, 10.0) && !f.parked());
        assert!(matches!(f.step(10.1, never), Step::Wait(_)));
    }

    #[test]
    fn what_gives_no_notice_is_looked_at_again() {
        let mut f = Follow::default();
        f.see(B, A, 0.0);
        assert_eq!(f.step(0.4, || Free::NotYet), Step::Wait(DWELL_S));
        assert!(!f.parked(), "lo despierta su temporizador, no los frames");
        assert_eq!(f.step(0.8, yes), Step::Go(B));
    }

    #[test]
    fn changed_screens_start_over() {
        let mut f = Follow::default();
        f.see(B, A, 0.0);
        f.forget();
        assert_eq!(f.step(1.0, never), Step::Stay);
    }

    #[test]
    fn it_stays_on_its_screen_while_that_is_connected() {
        let list = |ids: &[(&str, Screen, bool)]| -> Vec<(String, Screen, bool)> {
            ids.iter().map(|(id, s, main)| (id.to_string(), *s, *main)).collect()
        };
        let both = list(&[("b", B, false), ("a", A, true)]);
        assert_eq!(stay("b", Some(A), &both), Some(0), "se muda luego, con calma");
        // La suya se fue: a la del usuario, o a la principal.
        let left = list(&[("c", C, false), ("a", A, true)]);
        assert_eq!(stay("b", Some(C), &left), Some(0));
        assert_eq!(stay("b", Some(B), &left), Some(1));
        assert_eq!(stay("", None, &left), Some(1), "al arrancar, sin saber nada");
        // Un instante sin principal, o sin ninguna.
        assert_eq!(stay("b", None, &list(&[("c", C, false)])), Some(0));
        assert_eq!(stay("b", None, &[]), None);
    }

    #[test]
    fn the_full_width_bar_keeps_it_in_one_place() {
        let mut s = Settings::default();
        assert_eq!(follows(&s), None);
        s.monitor = MonitorChoice::Work;
        assert_eq!(follows(&s), Some(Follows::Work));
        s.monitor = MonitorChoice::Mouse;
        s.top_bar = TopBar::Always;
        s.taskbar_row = false;
        assert_eq!(follows(&s), Some(Follows::Mouse), "sin la fila no hay barra");
        s.taskbar_row = true;
        assert_eq!(follows(&s), None);
        s.top_bar = TopBar::AutoHide;
        assert_eq!(follows(&s), None);
    }
}
