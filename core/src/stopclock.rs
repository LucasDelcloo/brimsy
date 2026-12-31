//! Un temporizador suelto y un cronómetro, compañeros del Pomodoro en su
//! página. Como él, van con el reloj de pared que pasa quien llama: si el PC
//! duerme, el tiempo dormido cuenta. No se guardan entre arranques.

use crate::datetime::fmt_countdown;
use crate::pomodoro::RunState;

/// Lo que dura el temporizador, en minutos, y de cuánto parte.
pub const MIN_MINUTES: u32 = 1;
pub const MAX_MINUTES: u32 = 180;
const FIRST_MINUTES: u32 = 5;
/// Las duraciones a un clic.
pub const PRESETS: [u32; 5] = [1, 5, 10, 15, 30];
/// Lo más que cuenta el cronómetro (99:59:59): más no cabe en el notch cerrado.
pub const MAX_ELAPSED_S: f64 = 359_999.0;

/// Cuál de los tres enseña la página.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    #[default]
    Focus,
    Timer,
    Stopwatch,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::Focus, Choice::Timer, Choice::Stopwatch];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Segundos hasta que la parte entera de `secs` cambie, contando hacia arriba
/// o hacia abajo.
fn to_second(secs: f64, up: bool) -> f64 {
    let frac = secs - secs.floor();
    let left = if up { 1.0 - frac } else { frac };
    // Justo en la frontera, la siguiente: si no, se despertaría dos veces.
    if left < 1e-3 {
        left + 1.0
    } else {
        left
    }
}

/// Una cuenta atrás. Al acabar se queda en cero hasta que se toque, y no
/// arranca nada.
#[derive(Clone, Debug)]
pub struct Timer {
    minutes: u32,
    run: RunState,
    rang: bool,
    /// Lo que lleva girado la rueda sin llegar a un minuto (touchpads).
    turned: f32,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            minutes: FIRST_MINUTES,
            run: RunState::Idle,
            rang: false,
            turned: 0.0,
        }
    }
}

impl Timer {
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    fn total(&self) -> f64 {
        self.minutes as f64 * 60.0
    }

    pub fn is_running(&self) -> bool {
        matches!(self.run, RunState::Running { .. })
    }

    /// Acabó y nadie lo ha tocado desde entonces.
    pub fn rang(&self) -> bool {
        self.rang
    }

    /// La duración solo se cambia sin empezar: una rueda sin querer no se
    /// lleva una cuenta en marcha.
    pub fn can_set(&self) -> bool {
        self.run == RunState::Idle
    }

    pub fn set_minutes(&mut self, minutes: u32) {
        if self.can_set() {
            self.minutes = minutes.clamp(MIN_MINUTES, MAX_MINUTES);
            self.rang = false;
            self.turned = 0.0;
        }
    }

    /// La rueda sobre el número: un minuto por muesca entera.
    pub fn turn(&mut self, notches: f32) {
        if !self.can_set() || !notches.is_finite() {
            return;
        }
        if self.turned * notches < 0.0 {
            self.turned = 0.0;
        }
        let turned = self.turned + notches;
        let whole = turned.trunc();
        if whole != 0.0 {
            self.set_minutes((self.minutes as f32 + whole).max(0.0) as u32);
        }
        self.turned = turned - whole;
    }

    pub fn remaining(&self, now: f64) -> f64 {
        match self.run {
            RunState::Idle if self.rang => 0.0,
            RunState::Idle => self.total(),
            RunState::Running { ends_at } => (ends_at - now).max(0.0),
            RunState::Paused { remaining } => remaining,
        }
    }

    /// Fracción transcurrida (0..=1).
    pub fn progress(&self, now: f64) -> f32 {
        (1.0 - self.remaining(now) / self.total()).clamp(0.0, 1.0) as f32
    }

    pub fn toggle(&mut self, now: f64) {
        self.run = match self.run {
            RunState::Idle => RunState::Running {
                ends_at: now + self.total(),
            },
            RunState::Paused { remaining } => RunState::Running { ends_at: now + remaining },
            RunState::Running { .. } => RunState::Paused {
                remaining: self.remaining(now),
            },
        };
        self.rang = false;
    }

    /// `minutes` más, una vez que ha sonado; lo que dura no cambia.
    pub fn snooze(&mut self, now: f64, minutes: u32) {
        if self.rang {
            self.run = RunState::Running {
                ends_at: now + minutes as f64 * 60.0,
            };
            self.rang = false;
        }
    }

    pub fn reset(&mut self) {
        self.run = RunState::Idle;
        self.rang = false;
    }

    /// Si acaba de terminar: lo dice una sola vez, tarde lo que tarde en
    /// preguntarse (el PC dormido).
    pub fn tick(&mut self, now: f64) -> bool {
        let RunState::Running { ends_at } = self.run else {
            return false;
        };
        if now < ends_at {
            return false;
        }
        self.run = RunState::Idle;
        self.rang = true;
        true
    }

    /// Como `Pomodoro::next_wake`: el final y, si se ve, el próximo segundo.
    fn next_wake(&self, now: f64, visible: bool) -> Option<f64> {
        let RunState::Running { ends_at } = self.run else {
            return None;
        };
        let to_end = (ends_at - now).max(0.0);
        Some(if visible { to_second(to_end, false).min(to_end) } else { to_end })
    }
}

/// Un cronómetro, sin vueltas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stopwatch {
    #[default]
    Idle,
    Running {
        since: f64,
    },
    Paused {
        elapsed: f64,
    },
}

impl Stopwatch {
    pub fn is_running(&self) -> bool {
        matches!(self, Stopwatch::Running { .. })
    }

    pub fn elapsed(&self, now: f64) -> f64 {
        match *self {
            Stopwatch::Idle => 0.0,
            Stopwatch::Running { since } => (now - since).clamp(0.0, MAX_ELAPSED_S),
            Stopwatch::Paused { elapsed } => elapsed,
        }
    }

    pub fn toggle(&mut self, now: f64) {
        *self = match *self {
            Stopwatch::Running { .. } => Stopwatch::Paused {
                elapsed: self.elapsed(now),
            },
            _ => Stopwatch::Running {
                since: now - self.elapsed(now),
            },
        };
    }

    pub fn reset(&mut self) {
        *self = Stopwatch::Idle;
    }

    /// Si lo que marca sigue cambiando: en su tope ya no.
    pub fn moves(&self, now: f64) -> bool {
        self.is_running() && self.elapsed(now) < MAX_ELAPSED_S
    }

    fn next_wake(&self, now: f64) -> Option<f64> {
        self.moves(now).then(|| to_second(self.elapsed(now), true))
    }
}

/// "03:07", y con horas "1:02:03".
pub fn fmt_elapsed(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// La décima de segundo de `secs`, con su signo decimal: ",4".
pub fn fmt_tenth(secs: f64) -> String {
    format!("{}{}", crate::i18n::point(), (secs.max(0.0) * 10.0) as u64 % 10)
}

/// Dónde se ve ahora una cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Nowhere,
    /// En la página abierta: la elegida.
    Page,
    /// En el notch cerrado: la que diga [`Clocks::closed`].
    Closed,
}

/// Los dos, y cuál de los tres enseña la página.
#[derive(Clone, Debug, Default)]
pub struct Clocks {
    pub chosen: Choice,
    pub timer: Timer,
    pub watch: Stopwatch,
}

impl Clocks {
    /// La página se abre: por lo que esté en marcha o, si no hay nada, por lo
    /// último que se usó.
    pub fn open(&mut self, pomodoro_running: bool) {
        let runs = |c: Choice| match c {
            Choice::Focus => pomodoro_running,
            Choice::Timer => self.timer.is_running(),
            Choice::Stopwatch => self.watch.is_running(),
        };
        if !runs(self.chosen) {
            self.chosen = Choice::ALL.into_iter().find(|c| runs(*c)).unwrap_or(self.chosen);
        }
    }

    /// Cuál lleva el notch cerrado junto a la hora: uno solo. El
    /// Pomodoro no sale ahí, así que tampoco los tapa.
    pub fn closed(&self) -> Option<Choice> {
        if self.timer.is_running() {
            Some(Choice::Timer)
        } else {
            self.watch.is_running().then_some(Choice::Stopwatch)
        }
    }

    /// Lo que dice el notch cerrado de ese.
    pub fn closed_text(&self, now: f64) -> Option<(Choice, String)> {
        let c = self.closed()?;
        let text = match c {
            Choice::Stopwatch => fmt_elapsed(self.watch.elapsed(now)),
            _ => fmt_countdown(self.timer.remaining(now)),
        };
        Some((c, text))
    }

    /// Segundos hasta el próximo momento en que hace falta despertar por
    /// alguno de los dos. Las décimas de la página no salen de aquí: las pide
    /// ella mientras se dibuja.
    pub fn next_wake(&self, now: f64, seen: Seen) -> Option<f64> {
        let shown = match seen {
            Seen::Nowhere => None,
            Seen::Page => Some(self.chosen),
            Seen::Closed => self.closed(),
        };
        let timer = self.timer.next_wake(now, shown == Some(Choice::Timer));
        let watch = match (seen, shown) {
            (Seen::Closed, Some(Choice::Stopwatch)) => self.watch.next_wake(now),
            _ => None,
        };
        earliest(timer, watch)
    }
}

/// El primero de dos momentos, si hay alguno.
pub fn earliest(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(minutes: u32) -> Timer {
        let mut t = Timer::default();
        t.set_minutes(minutes);
        t
    }

    #[test]
    fn a_minute_more_rings_again_and_keeps_the_length() {
        let mut t = timer(10);
        t.snooze(0.0, 1);
        assert!(!t.is_running(), "aún no ha sonado");
        t.toggle(0.0);
        assert!(t.tick(600.0));
        t.snooze(605.0, 1);
        assert_eq!((t.rang(), t.remaining(605.0), t.minutes()), (false, 60.0, 10));
        assert!(!t.tick(664.0) && t.tick(665.0));
        t.reset();
        assert_eq!(t.remaining(700.0), 600.0);
    }

    #[test]
    fn a_timer_runs_pauses_and_goes_on() {
        let mut t = timer(10);
        assert_eq!((t.remaining(0.0), t.is_running()), (600.0, false));
        t.toggle(0.0);
        assert_eq!(t.remaining(100.0), 500.0);
        t.toggle(100.0);
        assert_eq!(t.remaining(900.0), 500.0, "en pausa no corre");
        assert!(!t.tick(9_999.0), "ni acaba");
        t.toggle(1_000.0);
        assert_eq!(t.remaining(1_100.0), 400.0);
        assert!((t.progress(1_100.0) - 1.0 / 3.0).abs() < 1e-6);
        t.reset();
        assert_eq!((t.remaining(1_200.0), t.is_running()), (600.0, false));
    }

    #[test]
    fn a_timer_rings_once_and_starts_nothing() {
        let mut t = timer(1);
        t.toggle(0.0);
        assert!(!t.tick(59.9));
        assert!(t.tick(60.0));
        assert!(t.rang() && !t.is_running());
        assert_eq!((t.remaining(61.0), t.progress(61.0)), (0.0, 1.0), "se queda en cero");
        assert!(!t.tick(61.0) && !t.tick(9_999.0), "una sola vez");
        // Otra vez en marcha: la misma duración.
        t.toggle(100.0);
        assert!(!t.rang());
        assert_eq!(t.remaining(100.0), 60.0);
    }

    #[test]
    fn a_timer_that_ended_during_sleep_rings_once_on_waking() {
        let mut t = timer(5);
        t.toggle(0.0);
        // Ocho horas dormido.
        assert!(t.tick(28_800.0));
        assert!(!t.tick(28_800.1));
        assert_eq!(t.next_wake(28_801.0, true), None);
    }

    #[test]
    fn the_length_has_limits_and_is_locked_once_started() {
        let mut t = timer(0);
        assert_eq!(t.minutes(), 1);
        t.set_minutes(500);
        assert_eq!(t.minutes(), 180);
        t.set_minutes(30);
        t.toggle(0.0);
        t.set_minutes(5);
        t.turn(3.0);
        assert_eq!(t.minutes(), 30, "en marcha");
        t.toggle(10.0);
        t.set_minutes(5);
        assert_eq!(t.minutes(), 30, "en pausa");
        t.reset();
        t.set_minutes(5);
        assert_eq!(t.minutes(), 5);
        // Tras acabar se puede cambiar, y deja de decir que acabó.
        t.toggle(0.0);
        assert!(t.tick(300.0));
        t.set_minutes(6);
        assert_eq!((t.rang(), t.remaining(301.0)), (false, 360.0));
    }

    #[test]
    fn the_wheel_moves_a_minute_per_notch() {
        let mut t = timer(5);
        t.turn(1.0);
        t.turn(1.0);
        assert_eq!(t.minutes(), 7);
        // Un touchpad manda trozos de muesca.
        for _ in 0..3 {
            t.turn(0.25);
        }
        assert_eq!(t.minutes(), 7);
        t.turn(0.25);
        assert_eq!(t.minutes(), 8);
        t.turn(0.5);
        t.turn(-0.75);
        assert_eq!(t.minutes(), 8, "al darse la vuelta empieza de cero");
        t.turn(-0.25);
        assert_eq!(t.minutes(), 7);
        t.turn(-50.0);
        assert_eq!(t.minutes(), 1);
        t.turn(900.0);
        assert_eq!(t.minutes(), 180);
        t.turn(f32::NAN);
        assert_eq!(t.minutes(), 180);
    }

    #[test]
    fn a_stopwatch_runs_pauses_and_goes_on() {
        let mut w = Stopwatch::default();
        assert_eq!(w.elapsed(50.0), 0.0);
        w.toggle(100.0);
        assert_eq!(w.elapsed(130.5), 30.5);
        w.toggle(130.5);
        assert_eq!(w.elapsed(900.0), 30.5);
        w.toggle(1_000.0);
        assert_eq!(w.elapsed(1_010.0), 40.5);
        // El sueño del PC cuenta, y un reloj que se atrasa no da negativos.
        assert_eq!(w.elapsed(1_000.0 + 7_200.0), 7_230.5);
        assert_eq!(w.elapsed(0.0), 0.0);
        w.reset();
        assert_eq!((w.elapsed(2_000.0), w.is_running()), (0.0, false));
    }

    #[test]
    fn a_stopwatch_stops_at_its_limit() {
        let mut w = Stopwatch::default();
        w.toggle(0.0);
        assert_eq!(w.elapsed(1e9), MAX_ELAPSED_S);
        assert!(!w.moves(1e9));
        assert_eq!(w.next_wake(1e9), None, "ya no cambia nada");
        w.toggle(1e9);
        assert_eq!(fmt_elapsed(w.elapsed(2e9)), "99:59:59");
    }

    #[test]
    fn elapsed_times_read_well() {
        assert_eq!(fmt_elapsed(0.0), "00:00");
        assert_eq!(fmt_elapsed(59.99), "00:59");
        assert_eq!(fmt_elapsed(3_599.9), "59:59");
        assert_eq!(fmt_elapsed(3_723.0), "1:02:03");
        assert_eq!(fmt_elapsed(-3.0), "00:00");
        assert_eq!(fmt_tenth(12.39), ",3");
        assert_eq!(fmt_tenth(12.99), ",9");
        let _en = crate::i18n::scoped(crate::i18n::Lang::En);
        assert_eq!(fmt_tenth(0.0), ".0");
    }

    #[test]
    fn the_closed_notch_shows_one_at_a_time() {
        let mut c = Clocks::default();
        assert_eq!(c.closed_text(0.0), None, "sin tocarlos no se ve nada");
        c.watch.toggle(0.0);
        assert_eq!(c.closed_text(65.0), Some((Choice::Stopwatch, "01:05".into())));
        c.timer.toggle(0.0);
        assert_eq!(c.closed_text(65.0), Some((Choice::Timer, "03:55".into())));
        // En pausa deja el sitio al cronómetro, y él a nadie.
        c.timer.toggle(65.0);
        assert_eq!(c.closed(), Some(Choice::Stopwatch));
        c.watch.toggle(65.0);
        assert_eq!(c.closed(), None);
    }

    #[test]
    fn it_wakes_once_a_second_only_for_what_is_seen() {
        let mut c = Clocks::default();
        for seen in [Seen::Nowhere, Seen::Page, Seen::Closed] {
            assert_eq!(c.next_wake(0.0, seen), None, "parados no despiertan: {seen:?}");
        }
        c.watch.toggle(0.0);
        assert_eq!(c.next_wake(10.25, Seen::Nowhere), None);
        assert_eq!(c.next_wake(10.25, Seen::Closed), Some(0.75));
        assert_eq!(c.next_wake(10.0, Seen::Closed), Some(1.0));
        c.chosen = Choice::Stopwatch;
        assert_eq!(c.next_wake(10.25, Seen::Page), None, "la página pide sus décimas");
        c.timer.toggle(0.0);
        assert_eq!(c.next_wake(10.25, Seen::Nowhere), Some(289.75), "solo el final");
        assert_eq!(c.next_wake(10.25, Seen::Closed), Some(0.75), "solo el que se ve");
        assert_eq!(c.next_wake(10.25, Seen::Page), Some(289.75), "se ve el otro");
        c.chosen = Choice::Timer;
        assert_eq!(c.next_wake(10.25, Seen::Page), Some(0.75));
        assert_eq!(c.next_wake(299.75, Seen::Page), Some(0.25), "y el final");
        assert_eq!(c.next_wake(400.0, Seen::Nowhere), Some(0.0), "vencido, ya");
        c.timer.toggle(20.0);
        assert_eq!(c.next_wake(20.0, Seen::Page), None);
    }

    #[test]
    fn a_second_never_wakes_twice() {
        // Justo pasada la frontera, como llega el temporizador de Windows.
        assert!(to_second(10.005, true) > 0.99);
        assert!(to_second(9.995, false) > 0.99);
        assert!(to_second(10.9999, true) > 1.0);
        assert!(to_second(10.0001, false) > 1.0);
    }

    #[test]
    fn the_page_opens_on_what_runs_or_on_the_last_one() {
        let mut c = Clocks::default();
        c.open(false);
        assert_eq!(c.chosen, Choice::Focus);
        c.chosen = Choice::Stopwatch;
        c.open(false);
        assert_eq!(c.chosen, Choice::Stopwatch, "nada en marcha: lo último");
        c.timer.toggle(0.0);
        c.open(false);
        assert_eq!(c.chosen, Choice::Timer);
        c.open(true);
        assert_eq!(c.chosen, Choice::Timer, "ya está en uno que corre");
        c.timer.toggle(1.0);
        c.watch.toggle(1.0);
        c.open(true);
        assert_eq!(c.chosen, Choice::Focus);
    }
}
