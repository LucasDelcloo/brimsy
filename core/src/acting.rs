//! Lo que hace la mascota dentro de un aviso o de un HUD: se come una
//! descarga, mira con sed una gota, se pone los auriculares. Cada escena es
//! una función pura del tiempo y acaba quieta: a partir de ahí el aviso no
//! pide más fotogramas.

use crate::antics::Bit;
use crate::mascot::{hops, Pose, Wear, MORPH_S};
use crate::scenes::Prop;
use crate::settings::Settings;

/// Lo que espera a que el aviso se abra.
pub const LEAD_S: f64 = 0.16;
/// Lo que tarda en caer una descarga.
const FALL_S: f32 = 0.6;
/// Con este brillo o más se pone las gafas de sol; con este o menos, abre
/// mucho los ojos.
pub const BRIGHT: u8 = 90;
pub const DARK: u8 = 15;
/// Con este volumen o más, el altavoz la despeina.
pub const LOUD: u8 = 90;

/// Qué escena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// Una descarga que cae al Estante: se la come.
    Catch,
    /// Con el Estante lleno se le queda en la cabeza.
    Loaded,
    /// Hora de beber: mira la gota que no alcanza.
    Thirsty,
    /// Se fue Internet, y volvió (esta y las que siguen a `Dusk`, en `scenes`).
    Offline,
    Online,
    /// Un ayudante de IA se paró por un error.
    Oops,
    /// Llegaron los auriculares.
    Listen,
    /// Bloq Mayús: grita, y deja de gritar.
    Shout,
    Calm,
    /// Bloq Num, puesto y quitado.
    NumOn,
    NumOff,
    /// El modo avión: un avioncito de papel despega, y aterriza.
    AirplaneOn,
    AirplaneOff,
    /// El micrófono, callado y abierto.
    MicMute,
    MicLive,
    /// Vuelve el sonido.
    Unmute,
    /// El brillo pasa a ser mucho, gafas de sol; o muy poco, ojos como platos.
    Dazzled,
    Dusk,
    /// Llegó un mando.
    Pad,
    /// El cargador; y la batería llena, o en su límite.
    Charge,
    Guard,
    /// Un aparato con poca batería.
    Tired,
    /// Brimsy se actualizó, o hay una versión nueva.
    Party,
    Gift,
    /// Un ayudante de IA espera, o acabó.
    Nudge,
    Cheer,
    /// Una tarea a su hora; pospuesta, y hecha.
    Alarm,
    Later,
    Ticked,
    /// Una pregunta con No y Sí.
    Ask,
    /// El volumen casi al máximo, y silencio.
    Blast,
    Mute,
    /// "No molestar", activado y no.
    Mask,
    Fresh,
    /// El Pomodoro: a concentrarse, a descansar, en pausa.
    Focus,
    Break,
    Pause,
}

/// Lo que cae sobre la mascota, o la gota que mira.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    /// Por dónde va: 0 arriba, 1 donde acaba.
    pub at: f32,
    pub size: f32,
}

impl Play {
    pub const ALL: [Play; 37] = [
        Play::Catch,
        Play::Loaded,
        Play::Thirsty,
        Play::Offline,
        Play::Online,
        Play::Oops,
        Play::Listen,
        Play::Shout,
        Play::Calm,
        Play::NumOn,
        Play::NumOff,
        Play::AirplaneOn,
        Play::AirplaneOff,
        Play::MicMute,
        Play::MicLive,
        Play::Dazzled,
        Play::Dusk,
        Play::Pad,
        Play::Charge,
        Play::Guard,
        Play::Tired,
        Play::Party,
        Play::Gift,
        Play::Nudge,
        Play::Cheer,
        Play::Alarm,
        Play::Later,
        Play::Ticked,
        Play::Ask,
        Play::Blast,
        Play::Mute,
        Play::Unmute,
        Play::Mask,
        Play::Fresh,
        Play::Focus,
        Play::Break,
        Play::Pause,
    ];

    /// Lo que se mueve; después se queda como acabó.
    pub fn secs(self) -> f64 {
        match self {
            Play::Catch => 1.3,
            Play::Loaded => 1.5,
            Play::Thirsty => 2.0,
            Play::Oops => 1.9,
            Play::Listen => 2.15,
            Play::Shout => 0.9,
            Play::Calm => 0.7,
            Play::Dazzled | Play::Dusk => 1.9,
            p => crate::scenes::secs(p),
        }
    }

    /// Si le toca salir: en los avisos y en los HUDs manda lo que el usuario
    /// deja que haga. Lo que contesta a una tecla o a un atajo va aparte: el
    /// usuario ya sabe lo que ha pulsado, y sale a menudo. El error lo cuenta
    /// la del ayudante, tenga el carácter que tenga; y al activar "No
    /// molestar" enseña por qué deja de salir.
    pub fn comes(self, s: &Settings) -> bool {
        match self {
            // De si sale en el aviso de un ayudante decide él.
            Play::Oops | Play::Nudge | Play::Cheer => s.antics().does(self.bit()),
            Play::Mask => s.mascot && s.antics().does(self.bit()),
            _ => plays(s, self.bit()),
        }
    }

    /// La cosa suelta, en los ajustes, de la que es esta escena.
    pub fn bit(self) -> Bit {
        match self {
            Play::Catch | Play::Loaded => Bit::Downloads,
            Play::Thirsty => Bit::Thirst,
            Play::Offline | Play::Online => Bit::Network,
            Play::Oops => Bit::HelperFails,
            Play::Nudge => Bit::HelperWaits,
            Play::Cheer => Bit::HelperDone,
            Play::Listen => Bit::Headphones,
            Play::Pad => Bit::Controller,
            Play::Shout | Play::Calm => Bit::CapsLock,
            Play::NumOn | Play::NumOff => Bit::NumLock,
            Play::AirplaneOn | Play::AirplaneOff => Bit::Airplane,
            Play::MicMute | Play::MicLive => Bit::MicMute,
            Play::Dazzled => Bit::Bright,
            Play::Dusk => Bit::Dark,
            Play::Blast => Bit::Loud,
            Play::Mute | Play::Unmute => Bit::Mute,
            Play::Mask | Play::Fresh => Bit::Dnd,
            Play::Focus | Play::Break | Play::Pause => Bit::Timer,
            Play::Charge | Play::Guard => Bit::Charger,
            Play::Tired => Bit::LowDevice,
            Play::Party | Play::Gift => Bit::Updates,
            Play::Alarm | Play::Later | Play::Ticked => Bit::Tasks,
            Play::Ask => Bit::Questions,
        }
    }

    /// La cara a los `t` segundos.
    pub fn pose(self, t: f64) -> Pose {
        let end = self.secs() as f32;
        let t = (t.max(0.0) as f32).min(end);
        let morph = MORPH_S as f32;
        let (awake, happy) = (Pose::awake(), Pose::happy());
        match self {
            // Los ojos bajan con ella; luego traga y da un salto.
            Play::Catch => {
                let u = (t / FALL_S).min(1.0);
                let open = Pose {
                    wide: 0.35 * smooth(u / 0.3),
                    mouth: smooth((u - 0.1) / 0.45),
                    look_y: smooth(u / 0.2) * (-1.0 + 1.4 * u * u),
                    stretch: 0.06 * smooth(u / 0.6),
                    ..awake
                };
                let after = t - FALL_S;
                let (bob, stretch) = hops(after, 0.45, 3.0, 1);
                open.toward(Pose { bob, stretch, ..happy }, after / morph)
            }
            // Le cae encima, se hunde y se queda mirándola.
            Play::Loaded => {
                let up = smooth(t / 0.2);
                let after = (t - FALL_S).max(0.0);
                let hit = smooth(after / 0.07);
                let left = smooth((end - t) / 0.5);
                let shake = (after * 13.0).sin() * hit * left * (-3.0 * after).exp();
                Pose {
                    wide: 0.35 * up * (1.0 - 0.6 * hit),
                    look_y: -up,
                    brow: 0.7 * hit,
                    stretch: -0.05 * hit - 0.13 * hit * (-7.0 * after).exp(),
                    tilt: 7.0 * shake,
                    ..awake
                }
            }
            // Se relame, salta a por ella y se queda con las ganas.
            Play::Thirsty => {
                let on = smooth(t / 0.3);
                let lick = (std::f32::consts::PI * ((t - 0.35) / 0.5).clamp(0.0, 1.0)).sin();
                let (bob, stretch) = hops(t - 0.95, 0.5, 4.0, 1);
                let reach = smooth((t - 0.95) / 0.2) * (1.0 - smooth((t - 1.35) / 0.3));
                Pose {
                    look: 0.9 * on,
                    look_y: -0.8 * on,
                    tilt: 5.0 * on + 3.0 * reach,
                    mouth: (0.35 * on).max(0.7 * lick).max(0.9 * reach),
                    brow: 0.45 * smooth((t - 1.4) / 0.3),
                    bob,
                    stretch,
                    ..awake
                }
            }
            // Un susto, y se encoge.
            Play::Oops => {
                let jump = smooth(t / 0.08) * (1.0 - smooth((t - 0.16) / 0.25));
                let sad = smooth((t - 0.2) / 0.35);
                let no = (t * 5.2).sin() * sad * smooth((end - t) / 0.6);
                Pose {
                    wide: 0.85 * jump,
                    bob: 1.5 * sad - 1.8 * jump,
                    stretch: 0.07 * jump - 0.08 * sad,
                    brow: 0.4 * jump + sad * (1.0 - 0.4 * jump),
                    look: 0.4 * no,
                    look_y: 0.7 * sad,
                    tilt: 4.0 * no,
                    cheeks: 0.75 - 0.35 * sad,
                    ..awake
                }
            }
            // Se los pone y sigue el ritmo un momento.
            Play::Listen => {
                let on = smooth(t / 0.38);
                let groove = smooth((t - 0.5) / 0.3) * smooth((end - t) / 0.5);
                let beat = ((t - 0.5) * 7.0).sin();
                let looking = Pose {
                    look_y: -0.8 * smooth(t / 0.12) * (1.0 - on),
                    ..awake
                };
                Pose {
                    sway: 1.6 * groove * beat,
                    tilt: 7.0 * groove * beat,
                    bob: 1.2 * groove * beat.abs(),
                    stretch: -0.1 * (std::f32::consts::PI * ((t - 0.3) / 0.22).clamp(0.0, 1.0)).sin(),
                    wear: Some((Wear::Headphones, on)),
                    ..looking.toward(happy, (t - 0.42) / morph)
                }
            }
            Play::Shout => {
                let on = smooth(t / 0.12);
                let shake = (t * 38.0).sin() * on * smooth((end - t) / 0.4);
                Pose {
                    mouth: on,
                    wide: 0.45 * on,
                    brow: -0.7 * on,
                    stretch: 0.08 * on,
                    sway: 1.3 * shake,
                    cheeks: 0.75 + 0.25 * on,
                    ..awake
                }
            }
            // Se asoma, la luz le da en los ojos, se pone las gafas y se va.
            Play::Dazzled => {
                let on = smooth((t - 0.5) / 0.22);
                let squint = smooth((t - 0.2) / 0.14) * (1.0 - on);
                Pose {
                    hidden: come_and_go(t, end),
                    open: 1.0 - 0.75 * squint,
                    look: -0.8 * (1.0 - on),
                    cheeks: 0.75 + 0.2 * on,
                    tilt: -5.5 * on,
                    wear: (on > 0.0).then_some((Wear::Shades, on)),
                    ..awake
                }
            }
            // Se asoma y los ojos se le hacen enormes.
            Play::Dusk => Pose {
                hidden: come_and_go(t, end),
                big: smooth((t - 0.35) / 0.3),
                ..awake
            },
            // Suelta el aire con los ojos cerrados.
            Play::Calm => {
                let out = smooth(t / 0.18) * smooth((end - t) / 0.25);
                Pose {
                    open: 1.0 - out,
                    mouth: 0.3 * out,
                    stretch: -0.07 * out,
                    ..awake
                }
            }
            p => crate::scenes::pose(p, t),
        }
    }

    /// Lo que hay a su lado a los `t` segundos.
    pub fn prop(self, t: f64) -> Option<Prop> {
        crate::scenes::prop(self, (t.max(0.0) as f32).min(self.secs() as f32))
    }

    /// Lo que la acompaña a los `t` segundos: la descarga, hasta que se la
    /// traga, o la gota, que se aparta cuando salta.
    pub fn thing(self, t: f64) -> Option<Thing> {
        let t = (t.max(0.0) as f32).min(self.secs() as f32);
        let u = (t / FALL_S).min(1.0);
        match self {
            Play::Catch => (u < 1.0).then(|| Thing {
                at: u * u,
                size: 1.0 - 0.6 * smooth((u - 0.72) / 0.28),
            }),
            Play::Loaded => Some(Thing { at: u * u, size: 1.0 }),
            Play::Thirsty => Some(Thing {
                at: 1.0 - smooth((t - 1.05) / 0.15) * (1.0 - smooth((t - 1.4) / 0.35)),
                size: smooth(t / 0.25),
            }),
            _ => None,
        }
    }
}

/// La mascota, y sin que "No molestar" la calle.
fn around(s: &Settings) -> bool {
    s.mascot && !s.hushes(crate::hush::Caller::Mascot)
}

/// Si espera con la boca abierta lo que el usuario arrastra al Estante. Eso lo
/// hace él con la mano: "No molestar" no la calla, como a un aviso.
pub fn catches(s: &Settings) -> bool {
    s.mascot && s.antics().does(Play::Catch.bit())
}

/// Si está, y hace `b`.
pub fn plays(s: &Settings, b: Bit) -> bool {
    around(s) && s.antics().does(b)
}

/// 1 fuera de la vista: se asoma al empezar y se agacha al acabar.
fn come_and_go(t: f32, end: f32) -> f32 {
    1.0 - smooth(t / 0.24) * smooth((end - t) / 0.26)
}

/// La escena de un brillo que pasa de `from` a `to`: solo al cruzar el límite.
pub fn light_play(from: u8, to: u8) -> Option<Play> {
    match (from, to) {
        (f, t) if f < BRIGHT && t >= BRIGHT => Some(Play::Dazzled),
        (f, t) if f > DARK && t <= DARK => Some(Play::Dusk),
        _ => None,
    }
}

/// La de un volumen que pasa de `from` a `to`, con silencio (`true`) o sin
/// él: al quedarse callado, y al cruzar el límite hacia arriba.
pub fn sound_play(from: (u8, bool), to: (u8, bool)) -> Option<Play> {
    let quiet = |(level, muted): (u8, bool)| muted || level == 0;
    match (quiet(from), quiet(to)) {
        (false, true) => Some(Play::Mute),
        (true, false) => Some(Play::Unmute),
        (false, false) if from.0 < LOUD && to.0 >= LOUD => Some(Play::Blast),
        _ => None,
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::MascotMood;

    fn numbers(p: Pose) -> [f32; 15] {
        [
            p.look,
            p.look_y,
            p.smile,
            p.cheeks,
            p.mouth,
            p.wide,
            p.big,
            p.brow,
            p.asleep,
            p.stretch * 4.0,
            p.bob / 4.0,
            p.sway / 4.0,
            p.tilt / 9.0,
            p.hidden,
            p.wear.map_or(0.0, |w| w.1),
        ]
    }

    #[test]
    fn nothing_jumps_and_every_scene_ends_still() {
        const STEP: f64 = 1.0 / 120.0;
        for play in Play::ALL {
            let mut t = 0.0;
            while t < play.secs() + 0.5 {
                let (a, b) = (numbers(play.pose(t)), numbers(play.pose(t + STEP)));
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!(a.is_finite() && (a - b).abs() < 0.2, "{play:?} {i} a los {t:.2}: {a} y {b}");
                }
                t += STEP;
            }
            // El aviso espera a que acabe, así que no puede ser larga.
            assert!(play.secs() > 0.5 && play.secs() <= 5.0, "{play:?}");
            let end = play.pose(play.secs());
            assert_eq!(end, play.pose(1e9), "{play:?}");
            assert_eq!(play.thing(play.secs()), play.thing(1e9), "{play:?}");
            assert_eq!(play.prop(play.secs()), play.prop(1e9), "{play:?}");
            let unseen = end.hidden > 0.99;
            assert!(
                unseen || end.tilt.abs() <= 7.0 && end.sway.abs() < 0.01,
                "{play:?} no acaba recta: {end:?}"
            );
        }
    }

    #[test]
    fn the_download_is_eaten_only_if_it_fits() {
        assert!(Play::Catch.thing(0.3).is_some_and(|t| t.at < 0.5));
        assert!(Play::Catch.pose(0.55).mouth > 0.9, "la espera con la boca abierta");
        assert_eq!(Play::Catch.thing(0.7), None);
        assert_eq!(Play::Loaded.thing(9.0), Some(Thing { at: 1.0, size: 1.0 }));
        assert!(Play::Loaded.pose(9.0).brow > 0.5);
    }

    #[test]
    fn a_quiet_mascot_stays_out_of_the_notices_and_only_a_playful_one_joins_the_keys() {
        let mut s = Settings {
            mascot: true,
            mascot_mood: MascotMood::Quiet,
            ..Settings::default()
        };
        assert!(!Play::Catch.comes(&s) && !Play::Shout.comes(&s));
        s.mascot_mood = MascotMood::Normal;
        assert!(Play::Catch.comes(&s) && !Play::Shout.comes(&s) && !plays(&s, Bit::Loud));
        s.mascot_mood = MascotMood::Playful;
        assert!(Play::Thirsty.comes(&s) && Play::Shout.comes(&s) && plays(&s, Bit::Loud));
        s.dnd = true;
        assert!(!Play::Thirsty.comes(&s) && !Play::Calm.comes(&s), "No molestar la calla");
        assert!(Play::Mask.comes(&s) && !Play::Fresh.comes(&s), "pero antes se despide");
        assert!(
            catches(&s) && !Play::Catch.comes(&s),
            "lo que se arrastra sí, el aviso de una descarga no"
        );
        s.mascot_mood = MascotMood::Normal;
        assert!(!Play::Mask.comes(&s), "solo si contesta a las teclas");
        s.dnd = false;
        for p in [Play::Fresh, Play::Focus, Play::Break, Play::Pause] {
            assert!(!p.comes(&s), "{p:?}");
        }
        s.mascot = false;
        assert!(!Play::Listen.comes(&s) && !plays(&s, Bit::Snips) && !catches(&s));
    }

    #[test]
    fn each_scene_can_be_switched_off_on_its_own() {
        for play in Play::ALL {
            let mut s = Settings {
                mascot: true,
                mascot_mood: MascotMood::Playful,
                ..Settings::default()
            };
            assert!(play.comes(&s), "{play:?}");
            let mut a = s.antics();
            a.set_bit(play.bit(), false);
            s.set_antics(a);
            assert!(!play.comes(&s), "{play:?}");
            let others = Play::ALL.into_iter().filter(|p| p.bit() != play.bit());
            others.for_each(|p| assert!(p.comes(&s), "{p:?} sin {play:?}"));
        }
    }

    #[test]
    fn the_sound_only_counts_when_it_crosses_the_line() {
        assert_eq!(sound_play((80, false), (92, false)), Some(Play::Blast));
        assert_eq!(sound_play((92, false), (98, false)), None, "ya estaba alto");
        assert_eq!(sound_play((40, true), (40, false)), Some(Play::Unmute));
        assert_eq!(sound_play((0, false), (2, false)), Some(Play::Unmute));
        assert_eq!(Play::Mute.pose(1.2).wear, Some((Wear::Cross, 1.0)));
        assert_eq!(Play::Unmute.pose(1.2).wear, None);
        assert_eq!(sound_play((40, false), (40, true)), Some(Play::Mute));
        assert_eq!(sound_play((2, false), (0, false)), Some(Play::Mute));
        assert_eq!(sound_play((0, false), (0, true)), None, "ya no se oía");
        assert_eq!((Play::Blast.pose(0.0).hidden, Play::Blast.pose(9.0).hidden), (1.0, 1.0));
    }

    #[test]
    fn the_light_only_counts_when_it_crosses_the_line() {
        assert_eq!(light_play(80, 90), Some(Play::Dazzled));
        assert_eq!(light_play(90, 100), None, "ya había mucha");
        assert_eq!(light_play(100, 80), None, "de vuelta, nada");
        assert_eq!(light_play(20, 15), Some(Play::Dusk));
        assert_eq!(light_play(10, 0), None);
        assert_eq!(light_play(0, 100), Some(Play::Dazzled));
        for p in [Play::Dazzled, Play::Dusk] {
            assert_eq!((p.pose(0.0).hidden, p.pose(p.secs()).hidden), (1.0, 1.0), "llega y se va");
            assert_eq!(p.pose(1.0).hidden, 0.0);
        }
        assert_eq!(Play::Dazzled.pose(1.0).wear, Some((Wear::Shades, 1.0)));
        let dark = Play::Dusk.pose(1.0);
        assert_eq!((dark.big, dark.look, dark.look_y), (1.0, 0.0, 0.0), "solo abre los ojos");
    }
}
