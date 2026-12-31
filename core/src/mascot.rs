//! La mascota "Bolitas" del notch en reposo y cuándo se entra en reposo
//! (spec de avisos y HUDs, 5.3 y 6.5; D100).
//!
//! La mascota no tiene estado que avance: sus parpadeos y miradas salen de
//! una semilla, así que `pose(now)` y `next_change(now)` son funciones puras
//! y la app solo despierta en los instantes en que algo cambia.

/// Reposo tras este tiempo sin tocar el ratón ni el teclado.
pub const REST_AFTER_S: f64 = 90.0;
/// La mascota se duerme a este tiempo de reposo.
pub const SLEEP_AFTER_S: f64 = 60.0;
/// Un parpadeo, de abierto a abierto.
pub const BLINK_S: f64 = 0.15;
/// Una mirada a un lado, entera.
pub const GLANCE_S: f64 = 1.2;
/// Lo que tardan las pupilas en ir y volver.
pub const GLANCE_RAMP_S: f64 = 0.12;
/// El saludo al volver.
pub const GREET_S: f64 = 0.9;
/// Lo que tardan los ojos en cerrarse al dormirse.
pub const DOZE_S: f64 = 0.4;
/// El bostezo de antes de dormirse.
pub const YAWN_S: f64 = 1.8;
/// De madrugada no bosteza: da cabezadas, se despierta a medias y se rinde.
pub const NOD_S: f64 = 3.6;
/// Dormida, respira hondo cada tanto; pasado un rato, ya ni eso: se queda
/// quieta y no cuesta nada, aunque el usuario tarde horas en volver.
const BREATH_EVERY_S: f64 = 12.0;
pub const BREATH_S: f64 = 3.6;
/// Tan despacio que le bastan pocos frames.
pub const BREATH_FPS: f64 = 12.0;
const BREATHS: usize = 25;
/// Recién dormida, se asusta: los ojos muy abiertos antes de saludar.
const STARTLE_S: f64 = 0.45;
const JUST_ASLEEP_S: f64 = 30.0;
/// Tras tanto reposo, la vuelta se celebra: el saludo dura más y da saltos.
const LONG_AWAY_S: f64 = 600.0;
const JOY_S: f64 = 1.6;
/// Lo que tarda la cara en pasar de una expresión a otra.
pub const MORPH_S: f64 = 0.16;
/// Un susto es más rápido.
const STARTLE_IN_S: f64 = 0.06;
/// Lo que tarda en asomarse y subir, y en agacharse para irse.
pub const ENTER_S: f64 = 0.42;
pub const DUCK_S: f64 = 0.18;

/// Lo que impide entrar en reposo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestBlockers {
    pub mascot_on: bool,
    pub minimal: bool,
    /// Abierto, con un aviso o un HUD, o con un arrastre encima.
    pub busy: bool,
    pub music_playing: bool,
    pub fullscreen: bool,
    /// "No molestar": ni siestas ni saludos.
    pub dnd: bool,
}

/// Si se puede entrar en reposo (spec 6.5): con la mascota activada, sin
/// minimal (no cabe en 6 dp), libre, sin música sonando, sin pantalla
/// completa y sin "No molestar".
pub fn can_rest(b: &RestBlockers) -> bool {
    b.mascot_on && !b.minimal && !b.busy && !b.music_playing && !b.fullscreen && !b.dnd
}

/// Lo que falta para el reposo tras `idle_s` sin entrada (al menos 0).
pub fn rest_wait(idle_s: f64, after_s: f64) -> f64 {
    (after_s - idle_s).max(0.0)
}

/// Cuánto aguanta despierta a la hora `hour`: de noche, la mitad.
pub fn sleep_after_at(secs: f64, hour: u8) -> f64 {
    if (6..22).contains(&hour) {
        secs
    } else {
        secs / 2.0
    }
}

/// Si a la hora `hour` es tan tarde que da cabezadas.
pub fn late_at(hour: u8) -> bool {
    !(5..23).contains(&hour)
}

/// Lo que se ve junto a la cara.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Drop,
    Star,
    Sweat,
    Bolt,
    Note,
    Heart,
    /// Mientras trabaja un ayudante de IA: no van de paso, se quedan.
    Dots,
    Page,
    Pencil,
    Prompt,
    Lens,
    Question,
    /// La luna de quien duerme.
    Moon,
}

impl Extra {
    /// Si se queda mientras dure, en vez de aparecer e irse sola.
    pub fn stays(self) -> bool {
        use Extra::*;
        matches!(self, Dots | Page | Pencil | Prompt | Lens | Question | Moon)
    }
}

/// Lo que crecen del todo los ojos a oscuras: caben en todas las caras.
const BIG_EYES: f32 = 0.55;

/// Lo que lleva puesto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    /// Gafas de sol.
    Shades,
    Headphones,
    /// El antifaz de dormir.
    SleepMask,
    /// El gorro de fiesta.
    PartyHat,
    /// Un aspa en la boca: ni pío.
    Cross,
}

/// Cómo está la mascota en un instante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// 1 abiertos, 0 cerrados.
    pub open: f32,
    /// Hacia dónde miran las pupilas: -1 izquierda, 1 derecha.
    pub look: f32,
    /// 0 despierta, 1 dormida (ojos en arco).
    pub asleep: f32,
    /// 1 mientras saluda (ojos sonrientes).
    pub smile: f32,
    /// Opacidad de los mofletes.
    pub cheeks: f32,
    /// Hacia dónde miran, de arriba (-1) a abajo (1).
    pub look_y: f32,
    /// La boca: 0 no se ve, 1 abierta. Hasta 2, de par en par.
    pub mouth: f32,
    /// Cuánto se agrandan los ojos (0 a 1): un susto.
    pub wide: f32,
    /// Los ojos enormes, y las pupilas con ellos (0 a 1): a oscuras.
    pub big: f32,
    /// Las cejas: de preocupación (hasta 1) o de empeño, y hasta de enfado
    /// (hasta -1).
    pub brow: f32,
    /// El guiño: cuánto se cierra el ojo izquierdo (hasta -1) o el derecho
    /// (hasta 1).
    pub wink: f32,
    /// Lo que se mueve la cara entera, hacia abajo y a la derecha (dp).
    pub bob: f32,
    pub sway: f32,
    /// La cabeza ladeada, en grados (positivo, hacia la derecha).
    pub tilt: f32,
    /// Encogida (negativo) o estirada (positivo): cuánto crece de alto; de
    /// ancho cambia al revés, así que pesa lo mismo.
    pub stretch: f32,
    /// Lo escondida que está bajo el borde del notch: 0 entera, 1 nada.
    pub hidden: f32,
    /// Mareada: las vueltas que llevan los ojos en espiral.
    pub spin: Option<f32>,
    /// Lo que la acompaña y por dónde va (0 a 1).
    pub extra: Option<(Extra, f32)>,
    /// Cuánto se ve lo que la acompaña: entre dos cosas, una se va y luego
    /// llega la otra.
    pub extra_on: f32,
    /// Lo que lleva puesto, y cuánto: de encima de la cabeza (0) a su sitio (1).
    pub wear: Option<(Wear, f32)>,
    /// El color de la luz de Pixel, si tiene algo que decir.
    pub lamp: Option<u32>,
}

impl Pose {
    /// Despierta, mirando al frente.
    pub fn awake() -> Self {
        Self {
            open: 1.0,
            look: 0.0,
            asleep: 0.0,
            smile: 0.0,
            cheeks: 0.75,
            look_y: 0.0,
            mouth: 0.0,
            wide: 0.0,
            big: 0.0,
            brow: 0.0,
            wink: 0.0,
            bob: 0.0,
            sway: 0.0,
            tilt: 0.0,
            stretch: 0.0,
            hidden: 0.0,
            spin: None,
            extra: None,
            extra_on: 1.0,
            wear: None,
            lamp: None,
        }
    }

    /// Sonriente: ojos en arco y mofletes subidos.
    pub fn happy() -> Self {
        Self {
            smile: 1.0,
            cheeks: 0.9,
            ..Self::awake()
        }
    }

    /// Entre esta cara (`t` = 0) y `to` (`t` = 1). Lo que da vueltas es ya lo
    /// de `to`; lo que la acompaña se cambia por el camino.
    pub fn toward(self, to: Pose, t: f32) -> Pose {
        /// La parte en la que se va lo de antes.
        const OUT: f32 = 0.35;
        let t = t.clamp(0.0, 1.0);
        let same = self.extra.map(|e| e.0) == to.extra.map(|e| e.0);
        let (extra, extra_on) = match self.extra {
            _ if same => (to.extra, self.extra_on + (to.extra_on - self.extra_on) * t),
            Some(_) if t < OUT => (self.extra, self.extra_on * (1.0 - t / OUT)),
            Some(_) => (to.extra, to.extra_on * (t - OUT) / (1.0 - OUT)),
            None => (to.extra, to.extra_on * t),
        };
        // Lo puesto sube y se va, o baja a su sitio; de una cosa a otra, por turnos.
        let wear = match (self.wear, to.wear) {
            (Some((a, k)), Some((b, to))) if a == b => Some((a, k + (to - k) * t)),
            (Some((a, k)), None) => Some((a, k * (1.0 - t))),
            (Some((a, k)), Some(_)) if t < 0.5 => Some((a, k * (1.0 - 2.0 * t))),
            (Some(_), Some((b, k))) => Some((b, k * (2.0 * t - 1.0))),
            (None, b) => b.map(|(b, k)| (b, k * t)),
        }
        .filter(|w| w.1 > 0.0);
        let t = smoothstep(t);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Pose {
            open: mix(self.open, to.open),
            look: mix(self.look, to.look),
            asleep: mix(self.asleep, to.asleep),
            smile: mix(self.smile, to.smile),
            cheeks: mix(self.cheeks, to.cheeks),
            look_y: mix(self.look_y, to.look_y),
            mouth: mix(self.mouth, to.mouth),
            wide: mix(self.wide, to.wide),
            big: mix(self.big, to.big),
            brow: mix(self.brow, to.brow),
            wink: mix(self.wink, to.wink),
            bob: mix(self.bob, to.bob),
            sway: mix(self.sway, to.sway),
            tilt: mix(self.tilt, to.tilt),
            stretch: mix(self.stretch, to.stretch),
            hidden: mix(self.hidden, to.hidden),
            spin: to.spin,
            extra,
            extra_on,
            wear,
            lamp: to.lamp,
        }
    }

    /// Cuánto crecen los ojos, si un susto los agranda `fright`.
    pub fn eyes(&self, fright: f32) -> f32 {
        1.0 + fright * self.wide + BIG_EYES * self.big
    }

    /// Y las pupilas: solo a oscuras.
    pub fn pupils(&self) -> f32 {
        1.0 + BIG_EYES * self.big
    }

    /// Los ojos que son un punto oscuro: si no crecen más, no se nota.
    pub fn beads(&self, fright: f32) -> f32 {
        self.eyes(fright) + 0.4 * self.big
    }

    /// Los párpados: lo abiertos que están los ojos (0 a 1) y, ya cerrados,
    /// lo que se curva la línea: 1 es la sonrisa (◠) y -1 el sueño (‿). Para
    /// ir de una cara a otra se cierran primero y se curvan después, así que
    /// nunca saltan de una forma a la otra.
    pub fn lids(&self) -> (f32, f32) {
        let shut = (self.smile + self.asleep).clamp(0.0, 1.0);
        let open = self.open * (1.0 - 2.0 * shut).max(0.0);
        let bend = if shut > 0.5 {
            (self.smile - self.asleep).clamp(-shut, shut) / shut * (2.0 * shut - 1.0)
        } else {
            0.0
        };
        (open, bend)
    }

    /// Los de un ojo solo (`side`: -1 el izquierdo, 1 el derecho): el que
    /// guiña se cierra como al sonreír.
    pub fn lids_of(&self, side: f32) -> (f32, f32) {
        let wink = (self.wink * side).clamp(0.0, 1.0);
        Pose {
            smile: self.smile.max(wink * (1.0 - self.asleep)),
            ..*self
        }
        .lids()
    }
}

/// Lo escondida que está a los `t` segundos de llegar: asoma los ojos, mira
/// un momento y sube del todo.
pub fn rising(t: f64) -> f32 {
    const PEEK: f32 = 0.55;
    let peeks = smoothstep((t / 0.12) as f32);
    let rises = smoothstep(((t - 0.24) / (ENTER_S - 0.24)) as f32);
    1.0 - (1.0 - PEEK) * peeks - PEEK * rises
}

/// Y a los `t` segundos de empezar a irse.
pub fn ducking(t: f64) -> f32 {
    smoothstep((t / DUCK_S) as f32)
}

/// `n` saltos de `every` segundos y hasta `high` dp, con su peso: se agacha,
/// se estira al subir y al bajar, y acaba agachándose un poco al caer. Cada
/// uno es más bajo que el anterior. Devuelve cuánto baja y cuánto se estira.
pub fn hops(t: f32, every: f32, high: f32, n: u32) -> (f32, f32) {
    /// La parte de cada salto que pasa en el suelo.
    const GROUND: f32 = 0.3;
    const CROUCH: f32 = -0.16;
    const REACH: f32 = 0.09;
    let i = (t / every).floor();
    if t < 0.0 || i > n as f32 {
        return (0.0, 0.0);
    }
    let u = t / every - i;
    let force = if i < n as f32 { 1.0 - i / n as f32 } else { 0.5 };
    if u < GROUND {
        return (0.0, CROUCH * force * (std::f32::consts::PI * u / GROUND).sin());
    }
    if i == n as f32 {
        return (0.0, 0.0);
    }
    let v = (u - GROUND) / (1.0 - GROUND);
    let reach = (std::f32::consts::TAU * v).sin().powi(2);
    (-high * force * 4.0 * v * (1.0 - v), REACH * force * reach)
}

/// Cómo saluda al volver el usuario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Greeting {
    Usual,
    /// Se acababa de dormir.
    Startled,
    /// Llevaba mucho esperando.
    Joyful,
}

impl Greeting {
    fn secs(self) -> f64 {
        match self {
            Greeting::Usual => GREET_S,
            Greeting::Startled => STARTLE_S + GREET_S,
            Greeting::Joyful => JOY_S,
        }
    }

    /// Lo que se mueve; después se queda sonriendo, quieta.
    fn moving_secs(self) -> f64 {
        match self {
            Greeting::Usual => MORPH_S,
            Greeting::Startled => STARTLE_S + MORPH_S,
            Greeting::Joyful => JOY_S,
        }
    }
}

/// La mascota desde que entró en reposo.
#[derive(Clone, Debug)]
pub struct Mascot {
    entered: f64,
    seed: u32,
    sleep_after: f64,
    greet_at: Option<(f64, Greeting)>,
    /// La cara con la que la pilló la vuelta.
    greet_from: Pose,
    /// Tras saludar no se va: se queda de visita.
    stays: bool,
    /// Es muy tarde: se duerme a cabezadas.
    late: bool,
}

impl Mascot {
    pub fn new(now: f64, seed: u32, sleep_after: f64) -> Self {
        Self {
            entered: now,
            seed,
            sleep_after,
            greet_at: None,
            greet_from: Pose::awake(),
            stays: false,
            late: false,
        }
    }

    /// La de una noche larga (`late_at`).
    pub fn late(self, late: bool) -> Self {
        Self { late, ..self }
    }

    /// Cuándo entró en reposo.
    pub fn entered(&self) -> f64 {
        self.entered
    }

    fn sleep_at(&self) -> f64 {
        self.entered + self.sleep_after
    }

    /// Cuándo empieza cada respiración.
    fn breaths(&self) -> impl Iterator<Item = f64> + '_ {
        let first = self.sleep_at() + DOZE_S + 1.0;
        (0..BREATHS).map(move |i| first + i as f64 * BREATH_EVERY_S)
    }

    /// La respiración de `now`: los segundos que lleva.
    fn breathing(&self, now: f64) -> Option<f64> {
        self.breaths().map(|b| now - b).find(|t| (0.0..BREATH_S).contains(t))
    }

    /// Dormida del todo: respire o no, nada más va a cambiar.
    pub fn asleep(&self, now: f64) -> bool {
        self.greet_at.is_none() && now >= self.sleep_at() + DOZE_S
    }

    fn yawn_at(&self) -> f64 {
        (self.sleep_at() - if self.late { NOD_S } else { YAWN_S }).max(self.entered)
    }

    /// Los parpadeos hasta dormirse: cuándo empiezan y, si tras él mira a un
    /// lado, hacia dónde (más o menos uno de cada tres).
    pub(crate) fn blinks(&self) -> impl Iterator<Item = (f64, Option<f32>)> + '_ {
        let mut rng = self.seed | 1;
        let mut t = self.entered;
        let end = self.yawn_at();
        // Al dar cabezadas ya no mira a ningún lado: la mirada acaba antes.
        let look_end = if self.late { end } else { f64::INFINITY };
        std::iter::from_fn(move || {
            t += 4.0 + (xorshift(&mut rng) % 2001) as f64 / 1000.0;
            let r = xorshift(&mut rng);
            let glance = (r.is_multiple_of(3) && t + BLINK_S + GLANCE_S <= look_end).then_some(if r & 8 == 0 { -1.0 } else { 1.0 });
            (t + BLINK_S <= end).then_some((t, glance))
        })
    }

    /// La pose en `now`.
    pub fn pose(&self, now: f64) -> Pose {
        if let Some((g, how)) = self.greet_at.filter(|(g, _)| now >= *g) {
            let t = now - g;
            let startled = |t: f64| {
                let wide = 1.0 - (t / STARTLE_S) as f32;
                Pose {
                    wide,
                    bob: -2.0 * wide,
                    stretch: 0.08 * wide,
                    ..Pose::awake()
                }
            };
            let morph = |from: Pose, to: Pose, t: f64, secs: f64| from.toward(to, (t / secs) as f32);
            if !self.stays && t >= how.secs() {
                return Pose {
                    hidden: ducking(t - how.secs()),
                    ..Pose::happy()
                };
            }
            return match how {
                Greeting::Startled if t < STARTLE_S => morph(self.greet_from, startled(t), t, STARTLE_IN_S),
                Greeting::Startled => morph(startled(STARTLE_S), Pose::happy(), t - STARTLE_S, MORPH_S),
                Greeting::Usual => morph(self.greet_from, Pose::happy(), t, MORPH_S),
                Greeting::Joyful => {
                    let (bob, stretch) = hops(t as f32, 0.4, 4.0, 3);
                    let to = Pose {
                        bob,
                        stretch,
                        ..Pose::happy()
                    };
                    morph(self.greet_from, to, t, MORPH_S)
                }
            };
        }
        if self.late && now >= self.yawn_at() {
            let nod = nodding((now - self.yawn_at()) as f32);
            return Pose {
                hidden: rising(now - self.entered),
                stretch: self.breathing(now).map_or(0.0, breath),
                ..nod
            };
        }
        let asleep = smoothstep(((now - self.sleep_at()) / DOZE_S) as f32);
        let mut open = 1.0;
        let mut look = 0.0;
        for (b, glance) in self.blinks() {
            if b > now {
                break;
            }
            let t = (now - b) / BLINK_S;
            if t < 1.0 {
                // Se cierran hasta la mitad y se vuelven a abrir.
                open = ((t - 0.5).abs() * 2.0) as f32;
            }
            if let Some(dir) = glance {
                let g = now - (b + BLINK_S);
                if (0.0..GLANCE_S).contains(&g) {
                    let ramp = (g / GLANCE_RAMP_S).min((GLANCE_S - g) / GLANCE_RAMP_S).min(1.0);
                    look = dir * smoothstep(ramp as f32);
                }
            }
        }
        // El bostezo: la boca se abre y se cierra, y los ojos se entornan.
        let yawn = ((now - self.yawn_at()) / (self.sleep_at() - self.yawn_at()).max(0.01)) as f32;
        let yawn = if (0.0..1.0).contains(&yawn) {
            smoothstep((yawn.min(1.0 - yawn)) * 3.0)
        } else {
            0.0
        };
        Pose {
            hidden: rising(now - self.entered),
            open: open.min(1.0 - asleep).min(1.0 - 0.7 * yawn),
            look: look * (1.0 - asleep),
            // Al mirar a un lado, la cabeza va un poco detrás.
            tilt: 4.0 * look * (1.0 - asleep),
            stretch: 0.07 * yawn + self.breathing(now).map_or(0.0, breath),
            asleep,
            mouth: yawn,
            cheeks: 0.75 + (0.5 - 0.75) * asleep,
            ..Pose::awake()
        }
    }

    /// Los instantes en que la pose empieza o deja de cambiar.
    fn changes(&self) -> Vec<f64> {
        if let Some((g, how)) = self.greet_at {
            return vec![g, g + how.moving_secs(), g + how.secs(), g + self.greet_secs(how)];
        }
        let mut v = vec![self.entered + ENTER_S];
        for (b, glance) in self.blinks() {
            v.extend([b, b + BLINK_S]);
            if glance.is_some() {
                let g = b + BLINK_S;
                v.extend([g + GLANCE_RAMP_S, g + GLANCE_S - GLANCE_RAMP_S, g + GLANCE_S]);
            }
        }
        v.extend([self.yawn_at(), self.sleep_at(), self.sleep_at() + DOZE_S]);
        v.extend(self.breaths().flat_map(|b| [b, b + BREATH_S]));
        v
    }

    /// El siguiente instante tras `now` en que la pose cambia, o `None` si
    /// ya no cambiará (dormida y quieta).
    pub fn next_change(&self, now: f64) -> Option<f64> {
        self.changes().into_iter().filter(|t| *t > now).reduce(f64::min)
    }

    /// Si en `now` la pose se está moviendo (hay que pedir frames): un
    /// parpadeo, las pupilas yendo o volviendo, los ojos cerrándose.
    pub fn animating(&self, now: f64) -> bool {
        if let Some((g, how)) = self.greet_at {
            return now < g + how.moving_secs() || !self.stays && now >= g + how.secs() && now < g + self.greet_secs(how);
        }
        if now < self.entered + ENTER_S {
            return true;
        }
        let dozing = (self.yawn_at()..self.sleep_at() + DOZE_S).contains(&now);
        dozing
            || self.breathing(now).is_some()
            || self.blinks().take_while(|(b, _)| *b <= now).any(|(b, glance)| {
                let g = b + BLINK_S;
                now < g
                    || glance.is_some()
                        && ((g..g + GLANCE_RAMP_S).contains(&now) || (g + GLANCE_S - GLANCE_RAMP_S..g + GLANCE_S).contains(&now))
            })
    }

    /// Volvió el usuario: saluda, según lo que la pille haciendo.
    pub fn greet(&mut self, now: f64) {
        self.greet_from = self.pose(now);
        let asleep = now - self.sleep_at();
        let how = if now - self.entered >= LONG_AWAY_S {
            Greeting::Joyful
        } else if (0.0..JUST_ASLEEP_S).contains(&asleep) {
            Greeting::Startled
        } else {
            Greeting::Usual
        };
        self.greet_at = Some((now, how));
    }

    /// Tras saludar se queda de visita: no se agacha.
    pub fn stay(&mut self) {
        self.stays = true;
    }

    /// Lo que dura el saludo, con lo que tarda en irse.
    fn greet_secs(&self, how: Greeting) -> f64 {
        how.secs() + if self.stays { 0.0 } else { DUCK_S }
    }

    /// Ya saluda (o terminó de hacerlo).
    pub fn greeting(&self) -> bool {
        self.greet_at.is_some()
    }

    /// El saludo terminó.
    pub fn greeting_done(&self, now: f64) -> bool {
        self.greet_at.is_some_and(|(g, how)| now >= g + self.greet_secs(how))
    }
}

/// Dando cabezadas a los `t` segundos: los ojos se cierran y la cabeza cae, se
/// despierta a medias y vuelve a caer, ya dormida.
fn nodding(t: f32) -> Pose {
    let part = |from: f32, secs: f32| smoothstep((t - from) / secs);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let heavy = match t {
        t if t < 1.45 => part(0.0, 1.45),
        t if t < 1.65 => mix(1.0, 0.1, part(1.45, 0.2)),
        t if t < 1.85 => mix(0.1, 0.25, part(1.65, 0.2)),
        _ => mix(0.25, 1.0, part(1.85, 1.3)),
    };
    let jolt = (std::f32::consts::PI * ((t - 1.45) / 0.4).clamp(0.0, 1.0)).sin();
    Pose {
        open: mix(1.0, 0.65, part(0.0, 0.3)) * (1.0 - heavy),
        asleep: smoothstep((heavy - 0.82) / 0.18),
        bob: 2.8 * heavy - jolt,
        tilt: -7.5 * heavy,
        cheeks: mix(0.75, 0.45, heavy),
        extra: Some((Extra::Moon, 0.5)),
        extra_on: 0.85 * part(0.0, 0.4),
        ..Pose::awake()
    }
}

/// Lo que se hincha a los `t` segundos de empezar a respirar: coge aire y lo
/// suelta más despacio.
fn breath(t: f64) -> f32 {
    let (t, whole) = (t as f32, BREATH_S as f32);
    let top = 0.4 * whole;
    0.16 * smoothstep(t / top) * (1.0 - smoothstep((t - top) / (whole - top)))
}

/// Xorshift32: los intervalos de los parpadeos, sin dependencias.
fn xorshift(s: &mut u32) -> u32 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *s = x;
    x
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_mascot_starts_to_nod_from_where_it_was_looking() {
        for seed in 0..400 {
            let m = Mascot::new(0.0, seed, 60.0).late(true);
            let at = m.yawn_at();
            let (before, after) = (m.pose(at - 0.001), m.pose(at + 0.001));
            assert!((before.look - after.look).abs() < 0.05, "{seed}: {} {}", before.look, after.look);
            assert!((before.tilt - after.tilt).abs() < 0.2, "{seed}");
        }
    }

    #[test]
    fn blinks_every_four_to_six_seconds() {
        for seed in [1, 42, 9_000_001] {
            let m = Mascot::new(100.0, seed, SLEEP_AFTER_S);
            let starts: Vec<f64> = m.blinks().map(|b| b.0).filter(|t| *t < 150.0).collect();
            assert!(starts.len() >= 8, "{seed}: {starts:?}");
            let mut prev = 100.0;
            for t in &starts {
                let gap = t - prev;
                assert!((4.0..=6.0).contains(&gap), "{seed}: {gap}");
                prev = *t;
            }
            let mid = starts[0] + BLINK_S / 2.0;
            assert!(m.pose(mid).open < 0.2);
            assert!(m.pose(starts[0] - 0.5).open > 0.99);
        }
    }

    #[test]
    fn about_one_blink_in_three_is_a_glance() {
        let m = Mascot::new(0.0, 7, 400.0);
        let all: Vec<(f64, Option<f32>)> = m.blinks().filter(|b| b.0 < 300.0).collect();
        let glances = all.iter().filter(|b| b.1.is_some()).count() as f64 / all.len() as f64;
        assert!((0.2..=0.5).contains(&glances), "{glances}");
        let (t, dir) = all.iter().find_map(|(t, d)| d.map(|d| (*t, d))).unwrap();
        let held = m.pose(t + BLINK_S + GLANCE_S / 2.0);
        assert!(held.look.abs() > 0.9 && held.look.signum() == dir.signum());
    }

    #[test]
    fn falls_asleep_after_a_minute() {
        let m = Mascot::new(0.0, 3, SLEEP_AFTER_S);
        let p = m.pose(SLEEP_AFTER_S + DOZE_S);
        assert_eq!((p.asleep, p.open), (1.0, 0.0));
        assert!((p.cheeks - 0.5).abs() < 1e-6);
        assert!(m.asleep(SLEEP_AFTER_S + DOZE_S) && !m.asleep(SLEEP_AFTER_S));
        assert!(m.next_change(1.0).is_some_and(|t| t > 1.0));
    }

    #[test]
    fn greeting_smiles_then_ends() {
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(120.0);
        let p = m.pose(120.2);
        assert_eq!((p.smile, p.asleep, p.open), (1.0, 0.0, 1.0));
        assert!((p.cheeks - 0.9).abs() < 1e-6);
        assert!(!m.greeting_done(120.0 + GREET_S + DUCK_S - 0.01));
        assert!(m.greeting_done(120.0 + GREET_S + DUCK_S));
        assert_eq!(m.next_change(120.5), Some(120.0 + GREET_S));
        assert!(m.animating(120.1) && !m.animating(120.2), "quieta mientras sonríe");
    }

    #[test]
    fn breathes_now_and_then_and_then_lies_still() {
        let m = Mascot::new(0.0, 3, SLEEP_AFTER_S);
        let first = SLEEP_AFTER_S + DOZE_S + 1.0;
        assert_eq!(m.next_change(SLEEP_AFTER_S + DOZE_S), Some(first));
        assert!(m.animating(first + 0.1) && m.asleep(first + 0.1));
        assert!(m.pose(first + 0.4 * BREATH_S).stretch > 0.15);
        assert!(!m.animating(first + BREATH_S) && m.pose(first + BREATH_S + 0.01).stretch == 0.0);
        // Se mueve menos de un tercio del tiempo, y unos minutos.
        let moving = (0..3600).filter(|s| m.animating(first + *s as f64)).count();
        assert!((50..=100).contains(&moving), "{moving}");
        assert_eq!(m.next_change(first + BREATHS as f64 * BREATH_EVERY_S), None);
        // Entre un frame y el siguiente no llega a crecer un 2 %.
        let steps: Vec<f32> = (0..=44).map(|i| breath(i as f64 / BREATH_FPS)).collect();
        assert!(steps.windows(2).all(|w| (w[0] - w[1]).abs() < 0.02), "{steps:?}");
    }

    #[test]
    fn yawns_before_falling_asleep() {
        let m = Mascot::new(0.0, 3, SLEEP_AFTER_S);
        let mid = m.pose(SLEEP_AFTER_S - YAWN_S / 2.0);
        assert!(mid.mouth > 0.9 && mid.open < 0.4, "{mid:?}");
        assert!(m.animating(SLEEP_AFTER_S - 1.0));
        assert_eq!(m.pose(SLEEP_AFTER_S - YAWN_S - 0.5).mouth, 0.0);
        assert_eq!(m.pose(SLEEP_AFTER_S + 5.0).mouth, 0.0);
    }

    #[test]
    fn startled_when_just_asleep_and_joyful_after_long() {
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(65.0);
        let p = m.pose(65.05);
        assert!(p.wide > 0.8 && p.smile == 0.0 && m.greeting(), "{p:?}");
        assert_eq!(m.pose(65.0 + STARTLE_S + MORPH_S).smile, 1.0);
        assert!(m.greeting_done(65.0 + STARTLE_S + GREET_S + DUCK_S));
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(LONG_AWAY_S);
        assert!(m.pose(LONG_AWAY_S + 0.26).bob < -3.0 && m.animating(LONG_AWAY_S + 0.26));
        let end = LONG_AWAY_S + JOY_S + DUCK_S;
        assert!(m.greeting_done(end) && !m.animating(end));
    }

    #[test]
    fn waking_up_goes_through_closed_eyes() {
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        m.greet(120.0);
        assert_eq!(m.pose(120.0).lids(), (0.0, -1.0), "aún dormida");
        assert_eq!(m.pose(120.0 + MORPH_S / 2.0).lids(), (0.0, 0.0), "una línea");
        assert_eq!(m.pose(120.0 + MORPH_S).lids(), (0.0, 1.0));
        let steps: Vec<f32> = (0..=20).map(|i| m.pose(120.0 + i as f64 * 0.01).lids().1).collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
    }

    #[test]
    fn comes_in_from_below_and_ducks_out() {
        assert_eq!((rising(0.0), rising(ENTER_S)), (1.0, 0.0));
        assert!((rising(0.18) - 0.55).abs() < 1e-6, "asoma los ojos y espera");
        let mut m = Mascot::new(0.0, 5, SLEEP_AFTER_S);
        assert!(m.animating(0.1) && !m.animating(ENTER_S));
        assert_eq!((m.pose(0.0).hidden, m.pose(1.0).hidden), (1.0, 0.0));
        assert_eq!(m.next_change(0.0), Some(ENTER_S));
        m.greet(20.0);
        let leaves = 20.0 + GREET_S;
        assert_eq!((m.pose(leaves).hidden, m.pose(leaves + DUCK_S).hidden), (0.0, 1.0));
        assert!(!m.animating(leaves - 0.01) && m.animating(leaves + 0.01));
        m.stay();
        assert_eq!(m.pose(leaves + 0.1).hidden, 0.0);
        assert!(m.greeting_done(leaves), "se queda: lo sigue la visita");
    }

    #[test]
    fn eyes_close_before_they_bend() {
        let face = |smile: f32| Pose { smile, ..Pose::awake() }.lids();
        assert_eq!(face(0.0), (1.0, 0.0));
        assert_eq!(face(0.25), (0.5, 0.0));
        assert_eq!(face(0.5), (0.0, 0.0));
        assert_eq!(face(0.75), (0.0, 0.5));
        assert_eq!(face(1.0), (0.0, 1.0));
    }

    #[test]
    fn hops_have_weight() {
        let at = |t: f32| hops(t, 0.4, 4.0, 2);
        assert!(at(0.06).0 == 0.0 && at(0.06).1 < -0.1, "se agacha antes");
        assert!(at(0.18).0 < -1.0 && at(0.18).1 > 0.05, "se estira al subir");
        assert!(at(0.26).0 < -3.9 && at(0.26).1.abs() < 0.01, "arriba, como es");
        assert!(at(0.66).0 > -2.1, "el segundo es más bajo");
        assert!(at(0.86).1 < -0.05, "cae y se agacha");
        assert_eq!((at(0.95), at(-0.1), at(5.0)), ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0)));
    }

    #[test]
    fn sleepier_at_night() {
        assert_eq!(sleep_after_at(60.0, 14), 60.0);
        assert_eq!(sleep_after_at(60.0, 23), 30.0);
        assert_eq!(sleep_after_at(60.0, 5), 30.0);
        assert_eq!(sleep_after_at(60.0, 6), 60.0);
    }

    #[test]
    fn minimal_never_rests() {
        let free = RestBlockers {
            mascot_on: true,
            ..Default::default()
        };
        assert!(can_rest(&free));
        assert!(!can_rest(&RestBlockers { minimal: true, ..free }));
        assert!(!can_rest(&RestBlockers { mascot_on: false, ..free }));
        assert!(!can_rest(&RestBlockers { busy: true, ..free }));
        assert!(!can_rest(&RestBlockers {
            music_playing: true,
            ..free
        }));
        assert!(!can_rest(&RestBlockers { fullscreen: true, ..free }));
        assert!(!can_rest(&RestBlockers { dnd: true, ..free }));
    }

    #[test]
    fn rest_wait_counts_down() {
        assert_eq!(rest_wait(30.0, 90.0), 60.0);
        assert_eq!(rest_wait(120.0, 90.0), 0.0);
    }

    #[test]
    fn a_wink_shuts_one_eye_only() {
        let p = Pose {
            wink: 1.0,
            ..Pose::awake()
        };
        assert_eq!(p.lids_of(-1.0), Pose::awake().lids(), "el otro sigue igual");
        assert_eq!(p.lids_of(1.0), (0.0, 1.0), "cerrado, sonriendo");
        let slept = Pose { asleep: 1.0, ..p };
        assert_eq!(slept.lids_of(1.0), slept.lids(), "dormida no guiña");
    }
}
