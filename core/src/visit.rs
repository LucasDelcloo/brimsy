//! Las visitas de la mascota: un par de segundos en el notch cuando pasa algo
//! (beber, acabar una concentración, poca batería) o cuando se la acaricia.
//! Cada una es una función pura del tiempo y se acaba sola: entre visitas no
//! hay nada que mover ni temporizador en marcha.

use crate::acting::Play;
use crate::agent::Act;
#[cfg(test)]
use crate::agent_hooks::Helper;
use crate::antics::{Antics, Bit};
use crate::mascot::{ducking, hops, rising, Extra, Pose, DUCK_S, ENTER_S, MORPH_S};
use crate::seats::Guise;
use std::f32::consts::PI;

/// Lo que espera una visita a que el notch quede libre (s).
pub const WAIT_S: f64 = 15.0;
/// Con el puntero encima, lo que se queda como mucho: quien va al notch
/// quiere abrirlo.
pub const HOVER_S: f64 = 0.9;
/// La música no la trae más de una vez en este tiempo.
pub const MUSIC_GAP_S: f64 = 600.0;
/// Entre dos vistazos a lo que hace un ayudante de IA: cambia de paso cada
/// pocos segundos, y el reloj también hace falta.
pub const WORK_GAP_S: f64 = 25.0;
/// Con trabajo esperando, lo que dura al menos lo que no es una respuesta al
/// usuario (estar orgullosa, la música).
const KEEP_S: f64 = 0.9;
/// Los frames por segundo de una que se queda: puede ser un buen rato.
pub const STAY_FPS: f64 = 12.0;
/// Los de un trago: contesta a quien bebe y la gota cruza media cara, así que
/// a menos se le ven los saltos. Dura dos segundos.
pub const SIP_FPS: f64 = 60.0;
/// Caricias seguidas que la marean, y en cuánto tiempo.
const DIZZY_PETS: usize = 4;
const PETS_S: f64 = 2.5;

/// Por qué viene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Un trago de agua.
    Sip,
    /// Acabó una concentración, o se llegó al objetivo de agua.
    Proud,
    /// Queda poca batería.
    Worried,
    /// Y llegó el cargador.
    Relieved,
    /// Empezó una canción.
    Music,
    /// Tras saludar, se queda mirando el puntero.
    Curious,
    /// Una caricia (un clic), y demasiadas.
    Petted,
    Dizzy,
    /// Un programa empezó a usar la cámara, o el micrófono.
    OnCamera,
    OnMic,
    /// El PC vuelve de un buen rato dormido.
    WakeUp,
    /// La última tarea de hoy, hecha.
    AllDone,
    /// El Pomodoro pasa al descanso, o a la concentración.
    Break,
    Focus,
    /// Lo que hace un ayudante de IA.
    Work(Act),
}

/// Lo que se ve de un ayudante; acabar o irse no es estar haciendo algo.
const WORKS: [Act; 6] = [Act::Think, Act::Read, Act::Write, Act::Run, Act::Web, Act::Wait];

impl Moment {
    pub const ALL: [Moment; 14] = [
        Moment::Sip,
        Moment::Proud,
        Moment::Worried,
        Moment::Relieved,
        Moment::Music,
        Moment::Curious,
        Moment::Petted,
        Moment::Dizzy,
        Moment::OnCamera,
        Moment::OnMic,
        Moment::WakeUp,
        Moment::AllDone,
        Moment::Break,
        Moment::Focus,
    ];

    /// Lo que dura si hay trabajo esperando: lo que contesta a un clic o a un
    /// trago se ve entero.
    fn least(self) -> f64 {
        match self {
            Moment::Proud | Moment::Worried | Moment::Relieved | Moment::Music | Moment::Work(_) => KEEP_S,
            m => m.secs(),
        }
    }

    pub fn secs(self) -> f64 {
        match self {
            Moment::Sip => 2.2,
            Moment::Proud => 2.4,
            Moment::Worried => 2.6,
            Moment::Relieved => 1.8,
            Moment::Music => 3.0,
            Moment::Curious => 2.5,
            Moment::Petted => 1.4,
            Moment::Dizzy => 1.8,
            Moment::OnCamera | Moment::OnMic => 1.62,
            Moment::WakeUp => 2.3,
            Moment::AllDone => 1.98,
            Moment::Break => Play::Break.secs(),
            Moment::Focus => 1.4,
            Moment::Work(_) => 3.2,
        }
    }

    /// Si es de lo que la mascota hace.
    pub fn wanted(self, a: Antics) -> bool {
        match self {
            Moment::Sip => a.does(Bit::Drinks),
            Moment::Proud => a.does(Bit::Goals),
            Moment::AllDone => a.does(Bit::AllDone),
            Moment::Break | Moment::Focus => a.does(Bit::Rounds),
            Moment::Worried | Moment::Relieved => a.does(Bit::LowBattery),
            Moment::Music => a.music,
            Moment::Curious => a.does(Bit::Stays),
            Moment::WakeUp => a.does(Bit::WakesUp),
            Moment::Petted => a.petted,
            Moment::Dizzy => a.does(Bit::Dizzy),
            Moment::OnCamera => a.does(Bit::Camera),
            Moment::OnMic => a.does(Bit::Microphone),
            // Cosa de los ayudantes, que tienen sus ajustes.
            Moment::Work(_) => true,
        }
    }

    /// La pose a los `t` segundos. `look` es hacia dónde queda el puntero.
    fn pose(self, t: f64, look: (f32, f32)) -> Pose {
        let p = (t / self.secs()).clamp(0.0, 1.0) as f32;
        let t = t as f32;
        let morph = MORPH_S as f32;
        let happy = Pose::happy();
        match self {
            // La gota llega, la mascota abre la boca y sonríe.
            Moment::Sip if p < 0.45 => Pose {
                mouth: smooth((p - 0.15) / 0.2),
                extra: Some((Extra::Drop, p / 0.45)),
                ..Pose::awake()
            },
            // Traga: la boca se cierra, se encoge un poco y sonríe.
            Moment::Sip => {
                let t = t - 0.45 * self.secs() as f32;
                let gulp = Pose {
                    mouth: 1.0,
                    ..Pose::awake()
                };
                let (_, stretch) = hops(t, 0.6, 0.0, 0);
                gulp.toward(Pose { stretch, ..happy }, t / morph)
            }
            Moment::Proud => {
                let (bob, stretch) = hops(t, 0.45, 4.0, 4);
                Pose {
                    bob,
                    stretch,
                    extra: Some((Extra::Star, p)),
                    ..happy
                }
            }
            Moment::Worried => Pose {
                brow: smooth(p / 0.12),
                look: 0.8 * (t * 2.4).sin(),
                extra: Some((Extra::Sweat, (t / 1.3).fract())),
                cheeks: 0.4,
                ..Pose::awake()
            },
            // Suelta el aire: se estira y vuelve despacio.
            Moment::Relieved => Pose {
                stretch: 0.08 * (std::f32::consts::PI * (t / 0.9).min(1.0)).sin(),
                extra: Some((Extra::Bolt, p)),
                ..happy
            },
            // La cabeza va de lado a lado y baja en cada golpe.
            Moment::Music => {
                let on = smooth(t / 0.4) * smooth((self.secs() as f32 - t) / 0.4);
                let beat = (t * 4.5).sin();
                Pose {
                    bob: 1.4 * on * beat.abs(),
                    sway: 1.8 * on * beat,
                    tilt: 7.0 * on * beat,
                    stretch: -0.05 * on * beat.abs(),
                    extra: Some((Extra::Note, (t / 1.5).fract())),
                    ..happy
                }
            }
            // Los ojos van primero al puntero; la cabeza se ladea detrás.
            Moment::Curious => Pose {
                open: blink(t - 1.3),
                look: look.0,
                look_y: look.1,
                tilt: 8.0 * look.0 * smooth((t - 0.1) / 0.25),
                ..Pose::awake()
            },
            // Se aplasta bajo la mano y vuelve.
            Moment::Petted => Pose {
                cheeks: 1.0,
                bob: 0.8 * smooth(p / 0.1) * (1.0 - p),
                stretch: -0.14 * smooth(t / 0.12) * smooth((0.45 - t) / 0.3),
                extra: Some((Extra::Heart, p)),
                ..happy
            },
            Moment::Dizzy => Pose {
                // Al final se le pasa y abre los ojos.
                open: smooth((t - 1.6) / 0.2),
                spin: Some(t * 1.4),
                sway: 2.2 * (t * 6.0).sin() * (1.0 - p),
                tilt: 6.0 * (t * 6.0 - 0.8).sin() * (1.0 - p),
                ..Pose::awake()
            },
            // Mira la luz verde y guiña: "está en pantalla".
            Moment::OnCamera => Pose {
                look: 0.7 * smooth((t - 0.02) / 0.15),
                wink: smooth((t - 0.47) / 0.12) * (1.0 - smooth((t - 0.92) / 0.15)),
                cheeks: 0.95,
                tilt: 5.0 * smooth((t - 0.22) / 0.2),
                lamp: Some(0x30D158),
                ..Pose::awake()
            },
            // Ladea la cabeza y escucha.
            Moment::OnMic => Pose {
                open: blink(t - 1.0),
                wide: 0.25,
                look: 0.65,
                tilt: 9.0 * smooth(t / 0.2),
                lamp: Some(0xFF9F0A),
                ..Pose::awake()
            },
            // Llega dormida, bosteza desperezándose, parpadea y sonríe.
            Moment::WakeUp => {
                let yawn = (PI * ((t - 0.03) / 1.0).clamp(0.0, 1.0)).sin().max(0.0);
                let up = smooth((t - 0.93) / 0.3);
                let smile = smooth((t - 1.48) / 0.2);
                Pose {
                    asleep: 1.0 - up,
                    open: up * blink(t - 1.26),
                    mouth: yawn,
                    stretch: 0.16 * yawn,
                    tilt: 8.0 * (yawn * PI * 1.4).sin(),
                    smile,
                    cheeks: 0.5 + 0.42 * smile,
                    ..Pose::awake()
                }
            }
            // Tres saltos entre estrellas, y un guiño al caer.
            Moment::AllDone => {
                let (bob, stretch) = hops(t, 0.42, 4.6, 3);
                let wink = smooth((t - 1.33) / 0.12);
                Pose {
                    smile: 1.0 - 0.75 * wink,
                    wink,
                    bob,
                    stretch,
                    extra: Some((Extra::Star, (t / 1.6).min(1.0))),
                    ..happy
                }
            }
            Moment::Break => Play::Break.pose(t as f64),
            Moment::Focus => Play::Focus.pose(t as f64),
            Moment::Work(act) => work_pose(act, t),
        }
    }
}

/// Lo que hace con un ayudante de IA a los `t` segundos; se repite, así que
/// vale para un vistazo y para quedarse.
fn work_pose(act: Act, t: f32) -> Pose {
    let on = smooth(t / 0.3);
    let each = |secs: f32| (t / secs).fract();
    let with = |extra: Extra, phase: f32| Some((extra, phase));
    // Parpadea cada tanto, haga lo que haga.
    let open = blink((t + 1.4).rem_euclid(4.1) - 2.0);
    let awake = Pose { open, ..Pose::awake() };
    match act {
        // Mira arriba y ladea la cabeza a un lado y al otro.
        Act::Think => {
            let side = (t * 0.9).sin();
            Pose {
                look: 0.8 * on * side,
                look_y: -on,
                tilt: 7.0 * on * side,
                extra: with(Extra::Dots, each(1.6)),
                ..awake
            }
        }
        // Los ojos recorren un renglón y vuelven al principio.
        Act::Read => {
            let line = each(1.5);
            let x = if line < 0.85 {
                line / 0.85
            } else {
                1.0 - smooth((line - 0.85) / 0.15)
            };
            Pose {
                look: on * (2.0 * x - 1.0),
                look_y: 0.6 * on,
                extra: with(Extra::Page, 0.5),
                ..awake
            }
        }
        // Escribe a tirones: la cabeza sigue al lápiz.
        Act::Write => {
            let stroke = (t * 9.0).sin() * smooth((each(1.8) * 1.8 - 0.1) / 0.2) * smooth((1.5 - each(1.8) * 1.8) / 0.2);
            Pose {
                look: on,
                look_y: 0.8 * on,
                tilt: 5.0 * on,
                bob: 0.5 * on * stroke,
                extra: with(Extra::Pencil, 0.5 + 0.5 * stroke),
                ..awake
            }
        }
        // Un trote en el sitio.
        Act::Run => Pose {
            bob: -1.6 * on * (t * 7.0).sin().abs(),
            tilt: 3.0 * on * (t * 7.0).cos(),
            stretch: 0.04 * on * (t * 14.0).sin(),
            extra: with(Extra::Prompt, each(1.0)),
            ..awake
        },
        // Los ojos van detrás de la lupa.
        Act::Web => {
            let side = (t * 2.2).sin();
            Pose {
                look: on * side,
                look_y: 0.4 * on * (t * 4.4).sin(),
                sway: 1.2 * on * side,
                extra: with(Extra::Lens, 0.5 + 0.5 * side),
                ..awake
            }
        }
        // Mira al usuario, y da un saltito cada dos segundos.
        Act::Wait | Act::Done | Act::Fail | Act::Gone => {
            let (bob, stretch) = hops(each(2.0) * 2.0, 0.5, 3.0, 1);
            Pose {
                bob: on * bob,
                stretch: on * stretch,
                wide: 0.6 * on,
                extra: with(Extra::Question, 0.5),
                ..awake
            }
        }
    }
}

/// 1 abiertos; se cierran y se abren alrededor de `t` = 0.
fn blink(t: f32) -> f32 {
    ((t / (crate::mascot::BLINK_S as f32 / 2.0)).abs()).min(1.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Una visita en marcha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub moment: Moment,
    /// El ayudante de IA que la manda, si tiene mascota propia.
    pub who: Option<Guise>,
    t0: f64,
    until: f64,
    /// La cara que tenía al interrumpirse lo anterior: es la primera.
    before: Option<Pose>,
    /// A lo que se pone al acabar, sin agacharse antes.
    then: Option<Act>,
    /// Si llega asomándose, y si al acabar se agacha: no cuando la mascota ya
    /// estaba, o se queda.
    enters: bool,
    leaves: bool,
}

impl Visit {
    /// Una visita desde `now`; `here`, si la mascota ya se veía (en reposo).
    pub fn new(moment: Moment, now: f64, here: bool) -> Self {
        // Tras saludar, o bajo la mano, ya estaba.
        let enters = !here && !matches!(moment, Moment::Curious | Moment::Petted | Moment::Dizzy);
        let leaves = !here;
        let t0 = now + if enters { ENTER_S } else { 0.0 };
        Self {
            moment,
            who: None,
            t0,
            until: t0 + moment.secs() + if leaves { DUCK_S } else { 0.0 },
            before: None,
            then: None,
            enters,
            leaves,
        }
    }

    /// Lo escondida que está bajo el borde.
    fn hidden(&self, now: f64) -> f32 {
        let start = match self.before {
            Some(p) => p.hidden * (1.0 - smooth(((now - self.t0) / MORPH_S) as f32)),
            None if self.enters => rising(now - (self.t0 - ENTER_S)),
            None => 0.0,
        };
        let end = if self.leaves && self.then.is_none() {
            ducking(now - (self.until - DUCK_S))
        } else {
            0.0
        };
        start.max(end)
    }

    pub fn pose(&self, now: f64, look: (f32, f32)) -> Pose {
        let t = (now - self.t0).max(0.0);
        let from = match self.before {
            Some(p) => p,
            // Viene de saludar, sonriendo.
            None if self.moment == Moment::Curious => Pose::happy(),
            None if self.moment == Moment::WakeUp => Moment::WakeUp.pose(0.0, look),
            None => Pose::awake(),
        };
        Pose {
            hidden: self.hidden(now),
            ..from.toward(self.moment.pose(t, look), (t / MORPH_S) as f32)
        }
    }

    pub fn until(&self) -> f64 {
        self.until
    }

    /// Los segundos que lleva haciendo lo suyo.
    pub fn at(&self, now: f64) -> f64 {
        (now - self.t0).max(0.0)
    }

    /// Si todavía está pasando de una cara a otra.
    pub fn changing(&self, now: f64) -> bool {
        now - self.t0 < MORPH_S + 0.02
    }

    /// Se queda hasta que se le diga.
    pub fn stays(&self) -> bool {
        self.until.is_infinite()
    }

    pub fn done(&self, now: f64) -> bool {
        now >= self.until
    }
}

/// La visita que se ve, la que espera su turno y las caricias recientes.
#[derive(Debug, Default)]
pub struct Visits {
    /// La mascota ya se ve, en reposo: las visitas ni llegan ni se van.
    pub here: bool,
    /// De qué ayudante es la próxima: la de otro no sigue desde su cara.
    pub who: Option<Guise>,
    /// Hacia dónde queda el puntero.
    pub look: (f32, f32),
    showing: Option<Visit>,
    waiting: Option<(Moment, Option<Guise>, f64)>,
    pets: Vec<f64>,
    last_music: Option<f64>,
    last_work: Option<(Act, f64)>,
}

impl Visits {
    /// Un vistazo a lo que hace un ayudante de IA: si cambió, si no hay otra
    /// visita y no demasiado seguido. `true` si sale.
    pub fn glance(&mut self, act: Act, free: bool, now: f64) -> bool {
        let soon = self.last_work.is_some_and(|(a, t)| a == act || now - t < WORK_GAP_S);
        if soon || !free || self.showing.is_some() || !WORKS.contains(&act) {
            return false;
        }
        self.last_work = Some((act, now));
        self.showing = Some(self.visit(Moment::Work(act), now));
        true
    }

    /// Se queda haciendo lo mismo que el ayudante. La visita que haya se
    /// acorta, y sigue desde su cara. `true` si cambia algo.
    pub fn stay(&mut self, act: Act, now: f64) -> bool {
        let moment = Moment::Work(act);
        let ducking = |v: &Visit| v.leaves && v.then.is_none() && now > v.until - DUCK_S;
        if let Some(v) = self.showing.as_mut().filter(|v| !v.stays()) {
            if v.who != self.who || !WORKS.contains(&act) {
                return false;
            }
            if !ducking(v) && !matches!(v.moment, Moment::Work(_)) {
                v.then = Some(act);
                let until = (v.t0 + v.moment.least()).max(now).min(v.until);
                return std::mem::replace(&mut v.until, until) != until;
            }
            // Se iba, o era un vistazo: vuelve desde donde está.
        }
        if self.showing.is_some_and(|v| v.stays() && v.who != self.who) {
            // Trabaja otro: esta se agacha, y al irse sale la suya.
            return self.release(now);
        }
        if !WORKS.contains(&act) || self.showing.is_some_and(|v| v.stays() && v.moment == moment) {
            return false;
        }
        self.showing = Some(Visit {
            until: f64::INFINITY,
            ..self.next(moment, now)
        });
        true
    }

    /// El ayudante acabó: la que se quedaba se va. `true` si había una.
    pub fn release(&mut self, now: f64) -> bool {
        self.last_work = None;
        match &mut self.showing {
            Some(v) if v.stays() => {
                v.until = now + if v.leaves { DUCK_S } else { 0.0 };
                true
            }
            // Ya no hay a qué volver: al acabar se va.
            Some(v) if v.then.is_some() => {
                v.then = None;
                v.until += if v.leaves { DUCK_S } else { 0.0 };
                true
            }
            _ => false,
        }
    }

    fn visit(&self, moment: Moment, now: f64) -> Visit {
        Visit {
            who: self.who,
            ..Visit::new(moment, now, self.here)
        }
    }

    /// Una visita que sigue desde la cara de la que se ve.
    fn next(&self, moment: Moment, now: f64) -> Visit {
        let new = self.visit(moment, now);
        match self.showing {
            Some(v) => Visit {
                who: v.who,
                before: Some(v.pose(now, self.look)),
                t0: now,
                until: now + moment.secs() + if new.leaves { DUCK_S } else { 0.0 },
                ..new
            },
            None => new,
        }
    }

    pub fn showing(&self) -> Option<Visit> {
        self.showing
    }

    /// Pasó `m`. Con el notch libre sale ya; si no, espera un poco (la música
    /// no: es cosa del instante). `true` si sale.
    pub fn offer(&mut self, m: Moment, does: impl Into<Antics>, free: bool, now: f64) -> bool {
        let comes = self.admit(m, does.into(), free, now);
        if comes {
            self.act_out(m, now);
        }
        comes
    }

    /// Si sale ya, sin sacarla; si el notch está ocupado, la apunta.
    pub fn admit(&mut self, m: Moment, does: Antics, free: bool, now: f64) -> bool {
        if !m.wanted(does) {
            return false;
        }
        if m == Moment::Music {
            if !free || self.last_music.is_some_and(|t| now - t < MUSIC_GAP_S) {
                return false;
            }
            self.last_music = Some(now);
        }
        self.waiting = (!free).then_some((m, self.who, now + WAIT_S));
        free
    }

    /// Hace `m`. La que ya se ve sigue desde su cara, y luego a lo suyo.
    pub fn act_out(&mut self, m: Moment, now: f64) {
        let seen = self.showing.filter(|v| v.who == self.who && !v.done(now));
        let mut new = match seen {
            Some(_) => self.next(m, now),
            None => self.visit(m, now),
        };
        if let Some(Visit {
            moment: Moment::Work(act), ..
        }) = seen.filter(Visit::stays)
        {
            new.then = Some(act);
            new.until = now + m.secs();
        }
        self.showing = Some(new);
    }

    /// La que esperaba al notch, si no es tarde.
    pub fn take_waiting(&mut self, now: f64) -> Option<(Moment, Option<Guise>)> {
        let (m, who, until) = self.waiting.take()?;
        (now < until).then_some((m, who))
    }

    /// El notch quedó libre: sale la que esperaba, si no es tarde.
    #[cfg(test)]
    pub fn now_free(&mut self, now: f64) -> bool {
        match self.take_waiting(now) {
            Some((m, who)) => {
                self.showing = Some(Visit {
                    who,
                    ..Visit::new(m, now, self.here && who.is_none())
                });
                true
            }
            _ => false,
        }
    }

    /// Una caricia. Muchas seguidas marean, si es de las que se marean;
    /// mareada, hay que esperar.
    pub fn pet(&mut self, now: f64, does: Antics) {
        if self.showing.is_some_and(|v| v.moment == Moment::Dizzy && !v.done(now)) {
            return;
        }
        self.pets.retain(|t| now - t < PETS_S);
        self.pets.push(now);
        let m = if self.pets.len() >= DIZZY_PETS && Moment::Dizzy.wanted(does) {
            self.pets.clear();
            Moment::Dizzy
        } else {
            Moment::Petted
        };
        self.showing = Some(self.next(m, now));
    }

    /// El puntero llegó al notch: la visita se acorta.
    pub fn hurry(&mut self, now: f64) {
        if let Some(v) = &mut self.showing {
            if v.then.take().is_some() && v.leaves {
                v.until += DUCK_S;
            }
            v.until = v.until.min(now + HOVER_S);
        }
    }

    /// Quita la que terminó; `true` si había una.
    pub fn tick(&mut self, now: f64) -> bool {
        let ended = self.showing.is_some_and(|v| v.done(now));
        if let Some(act) = self.showing.filter(|_| ended).and_then(|v| v.then) {
            self.showing = Some(Visit {
                until: f64::INFINITY,
                ..self.next(Moment::Work(act), now)
            });
            return false;
        }
        if ended {
            self.showing = None;
        }
        ended
    }

    /// Fuera la que se ve (el notch se abre, se apaga la mascota).
    pub fn clear(&mut self) {
        self.showing = None;
    }
}

/// Cuándo preocuparse por la batería del PC: una vez al bajar, y alivio al
/// enchufarlo.
#[derive(Debug, Default)]
pub struct BatteryWatch {
    worried: bool,
}

/// Con este porcentaje o menos, se preocupa.
const LOW_PERCENT: u8 = 15;
/// Y deja de contar como poca por encima de este.
const FINE_PERCENT: u8 = 20;

impl BatteryWatch {
    pub fn update(&mut self, percent: Option<u8>, plugged: bool) -> Option<Moment> {
        let percent = percent?;
        if self.worried {
            if plugged {
                self.worried = false;
                return Some(Moment::Relieved);
            }
            self.worried = percent <= FINE_PERCENT;
        } else if !plugged && percent <= LOW_PERCENT {
            self.worried = true;
            return Some(Moment::Worried);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::MascotMood::*;

    #[test]
    fn quiet_never_visits_and_some_things_are_only_for_playful() {
        let playful = [Moment::Music, Moment::OnCamera, Moment::OnMic];
        for m in Moment::ALL {
            let mut v = Visits::default();
            assert!(!v.offer(m, Quiet, true, 0.0), "{m:?}");
            assert_eq!(v.offer(m, Normal, true, 0.0), !playful.contains(&m), "{m:?}");
            assert!(Visits::default().offer(m, Playful, true, 0.0), "{m:?}");
        }
    }

    #[test]
    fn a_visit_waits_for_the_notch_but_not_for_ever() {
        let mut v = Visits::default();
        assert!(!v.offer(Moment::Sip, Normal, false, 10.0));
        assert!(v.showing().is_none());
        assert!(v.now_free(12.0));
        assert_eq!(v.showing().unwrap().moment, Moment::Sip);
        assert!(!v.now_free(12.0), "sale una vez");
        v.offer(Moment::Proud, Normal, false, 100.0);
        assert!(!v.now_free(100.0 + WAIT_S), "ya no viene a cuento");
    }

    #[test]
    fn every_visit_ends_by_itself() {
        for m in Moment::ALL {
            let mut v = Visits::default();
            v.offer(m, Playful, true, 5.0);
            let end = v.showing().unwrap().until();
            assert!(end <= 5.0 + ENTER_S + m.secs() + DUCK_S);
            assert!(!v.tick(end - 0.01));
            assert!(v.tick(end) && v.showing().is_none());
            assert!(m.secs() <= 3.0, "{m:?}: es una visita, no una estancia");
        }
    }

    #[test]
    fn the_pointer_does_not_wait_for_it() {
        let mut v = Visits::default();
        v.offer(Moment::Music, Playful, true, 0.0);
        v.hurry(0.5);
        assert!(v.tick(0.5 + HOVER_S));
        // Casi acabada, no se alarga.
        v.offer(Moment::Sip, Playful, true, 10.0);
        let end = v.showing().unwrap().until();
        v.hurry(12.0);
        assert!(v.tick(end));
    }

    #[test]
    fn music_does_not_bring_it_with_every_song() {
        let mut v = Visits::default();
        assert!(v.offer(Moment::Music, Playful, true, 0.0));
        assert!(!v.offer(Moment::Music, Playful, true, 200.0));
        assert!(v.offer(Moment::Music, Playful, true, MUSIC_GAP_S));
    }

    #[test]
    fn too_many_pets_make_it_dizzy() {
        let mut v = Visits::default();
        let mut seen = Vec::new();
        for i in 0..5 {
            v.pet(i as f64 * 0.3, Antics::default());
            seen.push(v.showing().unwrap().moment);
        }
        use Moment::*;
        assert_eq!(seen, [Petted, Petted, Petted, Dizzy, Dizzy]);
        v.pet(20.0, Antics::default());
        assert_eq!(v.showing().unwrap().moment, Petted, "se le pasa");
        let mut slow = Visits::default();
        for i in 0..8 {
            slow.pet(i as f64 * 1.0, Antics::default());
            assert_eq!(slow.showing().unwrap().moment, Petted, "despacio no");
        }
    }

    #[test]
    fn worries_once_and_is_relieved_by_the_charger() {
        let mut b = BatteryWatch::default();
        assert_eq!(b.update(Some(40), false), None);
        assert_eq!(b.update(Some(15), false), Some(Moment::Worried));
        assert_eq!(b.update(Some(14), false), None, "una vez");
        assert_eq!(b.update(Some(14), true), Some(Moment::Relieved));
        assert_eq!(b.update(Some(30), true), None);
        assert_eq!(b.update(Some(10), true), None, "enchufado no preocupa");
        assert_eq!(b.update(None, false), None, "sin batería");
    }

    /// Lo más que cambia la cara entre dos frames de 1/60 s.
    fn biggest_step(a: &Pose, b: &Pose) -> f32 {
        let ((ao, ab), (bo, bb)) = (a.lids(), b.lids());
        [
            ao - bo,
            ab - bb,
            a.mouth - b.mouth,
            (a.bob - b.bob) / 4.0,
            (a.sway - b.sway) / 4.0,
            (a.tilt - b.tilt) / 8.0,
            (a.stretch - b.stretch) * 5.0,
            a.hidden - b.hidden,
        ]
        .into_iter()
        .fold(0.0, |m, d| m.max(d.abs()))
    }

    #[test]
    fn the_face_never_jumps() {
        for m in Moment::ALL {
            let v = Visit::new(m, 0.0, false);
            let frames = (v.until() * 60.0) as usize;
            for i in 0..frames {
                let at = |i: usize| v.pose(i as f64 / 60.0, (1.0, 1.0));
                let step = biggest_step(&at(i), &at(i + 1));
                assert!(step <= 0.4, "{m:?} at {i}: {step}");
            }
        }
    }

    #[test]
    fn peeks_in_and_ducks_out_unless_it_was_there() {
        let hidden = |v: &Visit, t: f64| v.pose(t, (0.0, 0.0)).hidden;
        let v = Visit::new(Moment::Proud, 0.0, false);
        assert_eq!((hidden(&v, 0.0), hidden(&v, ENTER_S)), (1.0, 0.0));
        assert_eq!((hidden(&v, v.until() - DUCK_S), hidden(&v, v.until())), (0.0, 1.0));
        // En reposo ya se veía, y se sigue viendo.
        let v = Visit::new(Moment::Proud, 0.0, true);
        assert_eq!(v.until(), Moment::Proud.secs());
        assert!((0..=24).all(|i| hidden(&v, i as f64 / 10.0) == 0.0));
        // Tras el saludo se queda, y luego se va.
        let v = Visit::new(Moment::Curious, 0.0, false);
        assert_eq!((hidden(&v, 0.0), hidden(&v, v.until())), (0.0, 1.0));
        // Con el puntero encima se va antes, también agachándose.
        let mut all = Visits::default();
        all.offer(Moment::Sip, Normal, true, 0.0);
        all.hurry(1.0);
        let v = all.showing().unwrap();
        assert_eq!((hidden(&v, 1.0 + HOVER_S - DUCK_S), hidden(&v, 1.0 + HOVER_S)), (0.0, 1.0));
    }

    #[test]
    fn a_glance_at_the_helper_now_and_then() {
        let mut v = Visits::default();
        assert!(!v.glance(Act::Read, false, 0.0), "con el notch ocupado, no");
        assert!(v.glance(Act::Read, true, 1.0));
        assert!(!v.glance(Act::Write, true, 2.0), "ya hay una");
        assert!(v.tick(10.0));
        assert!(!v.glance(Act::Write, true, 11.0), "demasiado pronto");
        assert!(!v.glance(Act::Read, true, 90.0), "sigue igual");
        assert!(v.glance(Act::Write, true, 1.0 + WORK_GAP_S));
        assert!(!v.showing().unwrap().stays());
        v.clear();
        assert!(!v.glance(Act::Done, true, 500.0));
        v.release(500.0);
        assert!(v.glance(Act::Write, true, 501.0), "otro encargo");
    }

    #[test]
    fn stays_while_the_helper_works() {
        let mut v = Visits::default();
        assert!(v.stay(Act::Think, 0.0) && !v.stay(Act::Think, 1.0));
        assert!(!v.tick(5000.0));
        let hidden = |v: &Visits, t: f64| v.showing().unwrap().pose(t, (0.0, 0.0)).hidden;
        assert_eq!((hidden(&v, 0.0), hidden(&v, 600.0)), (1.0, 0.0));
        // Cambiar de paso no la esconde.
        assert!(v.stay(Act::Run, 700.0));
        assert!((0..50).all(|i| hidden(&v, 700.0 + i as f64 / 50.0) == 0.0));
        // Una caricia pasa, y luego vuelve a lo suyo.
        v.pet(800.0, Antics::default());
        // y sin agacharse.
        assert!(v.stay(Act::Run, 800.5));
        assert_eq!(v.showing().unwrap().moment, Moment::Petted, "termina la caricia");
        let back = 800.0 + Moment::Petted.secs();
        assert!((0..80).all(|i| hidden(&v, 800.0 + i as f64 / 60.0) == 0.0));
        assert!(!v.tick(back) && v.showing().unwrap().moment == Moment::Work(Act::Run));
        assert!((0..50).all(|i| hidden(&v, back + i as f64 / 50.0) == 0.0));
        assert!(v.release(900.0) && v.tick(900.0 + DUCK_S));
        assert!(!v.release(901.0));
        // Con el puntero encima se aparta.
        v.stay(Act::Read, 1000.0);
        v.hurry(1001.0);
        assert!(v.tick(1001.0 + HOVER_S));
    }

    #[test]
    fn the_mascot_of_another_helper_waits_for_this_one_to_leave() {
        let mut v = Visits {
            who: Some(Helper::Claude.into()),
            ..Visits::default()
        };
        assert!(v.stay(Act::Read, 0.0));
        v.who = Some(Helper::Codex.into());
        assert!(v.stay(Act::Read, 10.0), "se agacha");
        assert!(!v.stay(Act::Read, 10.1));
        assert_eq!(v.showing().unwrap().who, Some(Helper::Claude.into()));
        assert!(v.tick(10.0 + DUCK_S) && v.stay(Act::Read, 11.0));
        let codex = v.showing().unwrap();
        assert_eq!((codex.who, codex.pose(11.0, (0.0, 0.0)).hidden), (Some(Helper::Codex.into()), 1.0));
        // La caricia es para la que está.
        v.who = None;
        v.pet(12.0, Antics::default());
        assert_eq!(v.showing().unwrap().who, Some(Helper::Codex.into()));
        // Y la que esperó su turno sigue siendo de quien la mandó.
        let mut v = Visits::default();
        v.who = Some(Helper::Cursor.into());
        v.offer(Moment::Proud, Normal, false, 0.0);
        v.who = None;
        assert!(v.now_free(1.0));
        assert_eq!(v.showing().unwrap().who, Some(Helper::Cursor.into()));
    }

    #[test]
    fn the_work_poses_move_without_jumps() {
        for act in WORKS {
            let far = |a: f32, b: f32, most: f32| (a - b).abs() > most;
            for i in 0..1800 {
                let (a, b) = (work_pose(act, i as f32 / 60.0), work_pose(act, (i + 1) as f32 / 60.0));
                let jump = far(a.look, b.look, 0.4)
                    || far(a.look_y, b.look_y, 0.35)
                    || far(a.bob, b.bob, 0.8)
                    || far(a.tilt, b.tilt, 1.5)
                    || far(a.stretch, b.stretch, 0.08)
                    || far(a.open, b.open, 0.35);
                assert!(!jump, "{act:?} {i}: {a:?} {b:?}");
                assert!(a.extra.is_some_and(|(e, t)| e.stays() && (0.0..=1.0).contains(&t)), "{act:?}");
            }
        }
    }

    #[test]
    fn a_new_visit_starts_from_the_face_of_the_last() {
        let mut v = Visits::default();
        v.offer(Moment::Worried, Normal, true, 0.0);
        let before = v.showing().unwrap().pose(1.0, (0.0, 0.0));
        v.pet(1.0, Antics::default());
        let after = v.showing().unwrap().pose(1.0, (0.0, 0.0));
        assert!(biggest_step(&before, &after) < 1e-5 && before.brow == after.brow);
    }

    #[test]
    fn poses_stay_inside_the_notch() {
        for m in Moment::ALL {
            for i in 0..=100 {
                let v = Visit::new(m, 0.0, false);
                let p = v.pose(v.until() * i as f64 / 100.0, (1.0, 1.0));
                assert!(p.bob.abs() <= 4.6 && p.sway.abs() <= 3.0, "{m:?}: {p:?}");
                assert!(p.tilt.abs() <= 9.0 && p.stretch.abs() <= 0.161, "{m:?}: {p:?}");
                assert!((0.0..=1.0).contains(&p.open) && (0.0..=1.0).contains(&p.mouth), "{m:?}: {p:?}");
                assert!(p.look.abs() <= 1.0 && p.look_y.abs() <= 1.0);
                assert!(p.extra.is_none_or(|(_, t)| (0.0..=1.0).contains(&t)), "{m:?}: {p:?}");
            }
        }
    }

    #[test]
    fn quick_steps_never_make_the_face_jump() {
        // Cada paso llega a medio cambio del anterior.
        let mut v = Visits::default();
        v.stay(Act::Think, 0.0);
        let (mut t, mut last) = (1.0, v.showing().unwrap().pose(1.0, (0.0, 0.0)));
        for i in 0..400 {
            if i % 5 == 0 {
                v.stay(WORKS[(i / 5) % WORKS.len()], t);
            }
            t += 1.0 / 60.0;
            let pose = v.showing().unwrap().pose(t, (0.0, 0.0));
            assert!(biggest_step(&last, &pose) <= 0.4, "{i}: {last:?} {pose:?}");
            assert!((last.look - pose.look).abs() <= 0.4, "{i}");
            // Lo que la acompaña se cambia cuando no se ve.
            if last.extra.map(|e| e.0) != pose.extra.map(|e| e.0) {
                assert!(last.extra_on < 0.5 && pose.extra_on < 0.5, "{i}: {last:?} {pose:?}");
            }
            last = pose;
        }
    }

    #[test]
    fn work_does_not_wait_for_the_end_of_a_cheer() {
        let mut v = Visits::default();
        v.offer(Moment::Proud, Normal, true, 0.0);
        assert!(v.stay(Act::Read, ENTER_S + 0.2));
        assert!(!v.tick(ENTER_S + KEEP_S) && v.showing().unwrap().stays());
        // El trago es respuesta a un clic: entero, y de vuelta sin agacharse.
        v.offer(Moment::Sip, Normal, true, 10.0);
        v.stay(Act::Write, 10.1);
        assert!(!v.tick(10.0 + 2.1) && !v.showing().unwrap().stays());
        assert!(!v.tick(10.0 + Moment::Sip.secs()));
        assert_eq!(v.showing().unwrap().moment, Moment::Work(Act::Write));
        // Acabó mientras tanto: se va.
        v.pet(20.0, Antics::default());
        v.stay(Act::Write, 20.1);
        assert!(v.release(20.2) && v.tick(20.0 + Moment::Petted.secs() + DUCK_S));
        // Y la que se iba vuelve si hay más trabajo.
        v.stay(Act::Read, 30.0);
        v.release(31.0);
        assert!(v.stay(Act::Run, 31.1) && v.showing().unwrap().stays());
    }
}
