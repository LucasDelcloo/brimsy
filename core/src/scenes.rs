//! Las escenas con más de una cosa: la mascota con su enchufe, su regalo o su
//! antifaz. Unas ocurren en el centro del aviso, y al agacharse ella sale el
//! texto; otras, a la izquierda, con el texto ya puesto. Las que se repiten
//! acaban solas: nada se mueve porque sí (`acting`).

use crate::acting::Play;
use crate::mascot::{hops, Extra, Pose, Wear};
use std::f32::consts::{PI, TAU};

/// Lo que tarda en salir el texto cuando ella se va.
pub const WORDS_S: f32 = 0.22;
/// Lo que dura su respuesta a un botón del aviso.
pub const REPLY_S: f64 = 1.25;

/// Dónde ocurre la del centro: lo que se aparta de él (dp), su tamaño y cuándo
/// empieza a salir el texto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub at: (f32, f32),
    pub scale: f32,
    pub words: f32,
}

/// Lo que hay a su lado, además de lo que lleva puesto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    /// El mando: cuánto se ve, lo que sube y lo que gira.
    Pad {
        shown: f32,
        up: f32,
        turn: f32,
    },
    /// El cable: lo separado que está, si está unido, y la chispa.
    Plug {
        shown: f32,
        gap: f32,
        joined: bool,
        spark: f32,
    },
    /// La luz del cargador, a su alrededor.
    Glow(f32),
    Shield {
        shown: f32,
        shine: f32,
    },
    /// El regalo, y lo que salta.
    Gift {
        shown: f32,
        up: f32,
    },
    /// El confeti: por dónde va, de 0 a 1.
    Confetti(f32),
    /// El despertador: lo ladeado que suena, y cuánto.
    Alarm {
        swing: f32,
        ring: f32,
    },
    /// El aire del altavoz: por dónde va cada soplo, y cuánto se ve.
    Wind {
        at: f32,
        shown: f32,
    },
    /// El café: por dónde va el vapor, y cuánto se ve.
    Coffee {
        at: f32,
        steam: f32,
    },
    /// El micrófono: lo que tiembla, si está callado, lo que lleva la raya que
    /// lo tacha y cuánto se ven sus ondas.
    Mic {
        shudder: f32,
        muted: bool,
        slash: f32,
        wave: f32,
    },
    /// El avioncito: por dónde va, cuánto se ve la pista, y el polvo al tocarla.
    PaperPlane {
        u: f32,
        takeoff: bool,
        runway: f32,
        dust: f32,
    },
    /// El teclado numérico: cuántas teclas hay encendidas, y su luz.
    Numpad {
        lit: f32,
        led: f32,
    },
}

/// Dónde está el avioncito respecto al centro de la cara (dp), y lo que gira
/// (radianes, el morro abajo es positivo). Pasa por encima de la cabeza.
pub fn flight(u: f32, takeoff: bool) -> (f32, f32, f32) {
    let at = |u: f32| match takeoff {
        true => (
            -33.0 + 70.0 * u,
            8.0 - 21.0 * smooth((u - 0.1) / 0.4) - 18.0 * ((u - 0.5) / 0.5).max(0.0).powi(2),
        ),
        false => (-26.0 + 59.0 * u, -24.0 + 32.0 * smooth((u - 0.35) / 0.65)),
    };
    let (x, y) = at(u);
    // Hacia dónde va, sin ponerse nunca de punta.
    let ((ax, ay), (bx, by)) = (at(u - 0.02), at(u + 0.02));
    (x, y, (0.45 * (by - ay)).atan2(bx - ax))
}

pub fn stage(p: Play) -> Option<Stage> {
    let s = |x, y, scale, words| Some(Stage { at: (x, y), scale, words });
    match p {
        Play::Offline | Play::Online => s(0.0, -5.0, 1.2, 1.12),
        Play::Pad => s(0.0, -4.0, 1.22, 1.24),
        Play::Charge => s(0.0, 0.0, 1.24, 1.02),
        Play::Guard => s(-10.0, 0.0, 1.2, 1.02),
        Play::Party => s(0.0, 4.0, 1.15, 1.15),
        Play::Gift => s(-16.0, 0.0, 1.18, 1.15),
        _ => None,
    }
}

/// Cuánto se ve el texto a los `t` segundos: en las del centro, cuando se va.
pub fn words(p: Play, t: f64) -> f32 {
    stage(p).map_or(1.0, |s| smooth((t as f32 - s.words) / WORDS_S))
}

/// Lo que se mueve cada una (s).
pub(crate) fn secs(p: Play) -> f64 {
    match p {
        Play::Offline | Play::Online => 1.34,
        Play::Pad => 1.46,
        Play::Charge | Play::Guard => 1.24,
        Play::Party | Play::Gift => 1.37,
        // Dos gotas de sudor, cuatro timbrazos, tres saltitos: enteros.
        Play::Tired => 2.7,
        Play::Alarm => 4.8,
        Play::Nudge => 4.8,
        Play::Cheer => 1.4,
        Play::Later | Play::Ticked => REPLY_S,
        Play::Ask => 5.0,
        Play::Blast | Play::Mute | Play::Unmute => 1.9,
        Play::Mask => 1.4,
        Play::Fresh => 0.75,
        Play::Focus => 0.6,
        Play::Break => 2.4,
        Play::Pause => 0.6,
        Play::MicMute => 0.95,
        Play::MicLive => 1.0,
        Play::AirplaneOn => 1.3,
        Play::AirplaneOff => 1.35,
        Play::NumOn => 1.15,
        Play::NumOff => 1.05,
        _ => 0.0,
    }
}

/// La cara a los `t` segundos, ya entre 0 y lo que dura.
pub(crate) fn pose(p: Play, t: f32) -> Pose {
    let end = secs(p) as f32;
    let (awake, happy) = (Pose::awake(), Pose::happy());
    match p {
        // El enchufe se suelta con una chispa: la busca a un lado y a otro.
        Play::Offline => {
            let pop = smooth((t - 0.28) / 0.18);
            let side = ((t - 0.3) * 5.2).sin();
            // La luz de Pixel parpadea en rojo.
            let lit = (t * 14.0).sin() > 0.0;
            Pose {
                brow: 0.72 * pop,
                look: 0.85 * pop * side,
                tilt: 5.0 * pop * side,
                extra: Some((Extra::Question, 0.5)),
                extra_on: pop,
                lamp: Some(if lit { RED } else { 0x551814 }),
                hidden: come_and_go(t, 0.24, 1.08),
                ..awake
            }
        }
        // Se une, y respira.
        Play::Online => {
            let relief = arc((t - 0.44) / 0.55);
            Pose {
                stretch: 0.11 * relief,
                bob: -2.0 * relief,
                lamp: Some(GREEN),
                hidden: come_and_go(t, 0.24, 1.08),
                ..awake.toward(happy, (t - 0.44) / 0.14)
            }
        }
        // Conduce con el mando: la cabeza va a un lado y a otro.
        Play::Pad => {
            let groove = groove(t);
            let steer = ((t - 0.35) * 8.5).sin();
            Pose {
                wide: 0.45 * groove,
                smile: smooth((t - 0.95) / 0.16),
                look: 0.7 * groove * steer,
                tilt: 9.0 * groove * steer,
                bob: -1.2 * groove * steer.abs(),
                hidden: come_and_go(t, 0.24, 1.18),
                ..awake
            }
        }
        // Un calambre de energía.
        Play::Charge => {
            let jolt = arc((t - 0.26) / 0.46);
            Pose {
                stretch: 0.16 * jolt,
                bob: -2.5 * jolt,
                wide: 0.3 * jolt * (1.0 - smooth((t - 0.34) / 0.14)),
                extra: Some((Extra::Bolt, 0.5)),
                extra_on: smooth((t - 0.16) / 0.1) * (1.0 - smooth((t - 0.98) / WORDS_S)),
                lamp: Some(GREEN),
                hidden: come_and_go(t, 0.22, 0.98),
                ..awake.toward(happy, (t - 0.34) / 0.14)
            }
        }
        // Con su escudo: un guiño.
        Play::Guard => Pose {
            wink: smooth((t - 0.42) / 0.12),
            cheeks: 0.9,
            lamp: Some(BLUE),
            hidden: come_and_go(t, 0.22, 1.02),
            ..awake
        },
        // Dos saltos con el gorro puesto.
        Play::Party => {
            let (bob, stretch) = hops(t - 0.2, 0.42, 4.5, 2);
            Pose {
                bob,
                stretch,
                extra: Some((Extra::Star, ((t - 0.2) / 1.0).clamp(0.0, 1.0))),
                wear: Some((Wear::PartyHat, 1.0)),
                hidden: come_and_go(t, 0.22, 1.12),
                ..happy
            }
        }
        // Mira el regalo de reojo.
        Play::Gift => Pose {
            wide: 0.35,
            look: 0.85,
            tilt: 7.0,
            hidden: come_and_go(t, 0.22, 1.12),
            ..awake
        },
        // Como el aparato: sin fuerzas.
        Play::Tired => {
            let droop = smooth(t / 0.35);
            let on = smooth((end - t) / 0.4);
            Pose {
                open: 0.38 + 0.08 * on * (t * 1.8).sin() + 0.62 * (1.0 - droop),
                brow: 0.65 * droop,
                tilt: -7.0 * droop,
                bob: 2.2 * droop,
                stretch: -0.06 * droop + 0.04 * on * (t * 2.1).sin(),
                cheeks: 0.75 - 0.4 * droop,
                extra: Some((Extra::Sweat, fract(t / 1.35))),
                extra_on: droop * smooth((end - t) / 0.2),
                lamp: Some(RED),
                ..awake
            }
        }
        // Se sobresalta con cada timbrazo.
        Play::Alarm => {
            let ring = ringing(t);
            shaken(
                Pose {
                    open: steady_blink(t, end),
                    wide: 0.35 * ring,
                    look: 0.45,
                    bob: -1.4 * ring * (t * 18.0).sin().abs(),
                    ..awake
                },
                t,
                0.35 * ring,
            )
        }
        // Un bostezo, y otra vez a dormir.
        Play::Later => {
            let yawn = arc(t / 1.1);
            let sleep = smooth((t - 0.15) / 0.4);
            Pose {
                open: 1.0 - 0.85 * yawn.max(sleep),
                asleep: 0.7 * sleep,
                mouth: 0.95 * yawn,
                stretch: 0.08 * yawn,
                look: 0.45 * (1.0 - sleep),
                tilt: -5.5 * sleep,
                ..awake
            }
        }
        // Un guiño, y dos saltos.
        Play::Ticked => {
            let (bob, stretch) = hops(t, 0.38, 4.2, 2);
            Pose {
                bob,
                stretch,
                extra: Some((Extra::Star, (t / 1.2).min(1.0))),
                ..winking(t, 0.1, 0.5)
            }
        }
        // Atiende y da un saltito cada tanto, hasta que se calma.
        Play::Nudge => {
            let (bob, stretch) = hops(t.rem_euclid(1.6), 0.45, 3.2, 1);
            let on = smooth((end - t) / 0.1);
            Pose {
                open: steady_blink(t, end),
                wide: 0.55 * smooth(t / 0.1),
                bob: on * bob,
                stretch: on * stretch,
                extra: Some((Extra::Question, 0.5)),
                lamp: Some(ORANGE),
                ..awake
            }
        }
        Play::Cheer => {
            let (bob, stretch) = hops(t, 0.42, 3.8, 2);
            Pose {
                bob,
                stretch,
                extra: Some((Extra::Star, (t / 1.4).min(1.0))),
                lamp: Some(GREEN),
                ..winking(t, 0.12, 0.6)
            }
        }
        Play::Ask => asked(t, 0.0, 0.0),
        // El altavoz, al lado de la barra, la echa para atrás.
        Play::Blast => {
            let on = smooth(t / 0.24) * smooth((end - t) / 0.26);
            shaken(
                Pose {
                    open: 0.35,
                    brow: -0.4,
                    tilt: 8.0 * on,
                    sway: 2.5 * on,
                    mouth: 0.45,
                    lamp: Some(ORANGE),
                    hidden: 1.0 - on,
                    ..awake
                },
                t,
                0.45 * on,
            )
        }
        // Ni pío: un aspa le tapa la boca, y parpadea.
        Play::Mute => {
            let cross = ((t - 0.3) / 0.26).clamp(0.0, 1.0);
            Pose {
                open: 1.0 - arc((t - 0.52) / 0.2),
                brow: 0.5 * smooth((t - 0.5) / 0.2),
                stretch: -0.05 * arc((t - 0.5) / 0.24),
                wear: (cross > 0.0).then_some((Wear::Cross, cross)),
                lamp: Some(RED),
                hidden: come_and_go(t, 0.24, end - 0.26),
                ..awake
            }
        }
        // El aspa se borra, toma aire y sonríe.
        Play::Unmute => {
            let cross = 1.0 - ((t - 0.3) / 0.22).clamp(0.0, 1.0);
            let breath = arc((t - 0.5) / 0.55);
            Pose {
                mouth: 0.8 * breath,
                brow: 0.5 * (1.0 - smooth((t - 0.3) / 0.2)),
                stretch: 0.07 * breath,
                wear: (cross > 0.0).then_some((Wear::Cross, cross)),
                lamp: Some(GREEN),
                hidden: come_and_go(t, 0.24, end - 0.26),
                ..awake.toward(happy, (t - 0.95) / 0.2)
            }
        }
        // El antifaz baja a los ojos y ella se hunde bajo la luna.
        Play::Mask => {
            let mask = smooth((t - 0.15) / 0.25);
            Pose {
                asleep: mask,
                hidden: 0.55 * smooth((t - 1.05) / 0.35),
                extra: Some((Extra::Moon, 0.5)),
                extra_on: mask,
                wear: (mask > 0.0).then_some((Wear::SleepMask, mask)),
                lamp: Some(PURPLE),
                ..awake
            }
        }
        // Se despereza.
        Play::Fresh => {
            let up = arc(t / 0.75);
            Pose {
                stretch: 0.17 * up,
                bob: -1.5 * up,
                ..awake.toward(happy, (t - 0.35) / 0.18)
            }
        }
        // Decidida, con un gesto de cabeza.
        Play::Focus => {
            let nod = arc((t - 0.25) / 0.3);
            let on = smooth(t / 0.18);
            Pose {
                open: 1.0 - 0.18 * on,
                brow: -0.85 * on,
                bob: 1.8 * nod,
                stretch: -0.06 * nod,
                lamp: Some(CORAL),
                ..awake
            }
        }
        Play::Break => Pose {
            sway: 1.2 * (t * 2.0).sin() * smooth((end - t) / 0.5),
            lamp: Some(GREEN),
            ..happy
        },
        Play::Pause => Pose {
            stretch: 0.06 * arc(t / 0.6),
            ..awake
        },
        // Mira cómo lo tachan, y parpadea.
        Play::MicMute => Pose {
            open: 1.0 - arc((t - 0.45) / 0.2),
            look: 0.72 * smooth(t / 0.16),
            brow: 0.4 * smooth((t - 0.2) / 0.2),
            lamp: Some(RED),
            ..awake
        },
        // Vuelve a oírse: un guiño.
        Play::MicLive => Pose {
            look: 0.72 * smooth(t / 0.16) * (1.0 - smooth((t - 0.6) / 0.2)),
            lamp: Some(GREEN),
            ..winking(t - 0.22, 0.12, 0.4)
        },
        // Lo sigue con los ojos y la cabeza hasta que se va por arriba.
        Play::AirplaneOn => {
            let (on, u) = (smooth(t / 0.16), smooth((t - 0.15) / 0.95));
            Pose {
                look: on * (-0.75 + 1.6 * u),
                look_y: on * (0.2 - 1.02 * u),
                tilt: on * (-4.5 + 10.7 * u),
                lamp: Some(ORANGE),
                ..awake
            }
        }
        // Lo ve bajar a su lado, y un saltito de alivio.
        Play::AirplaneOff => {
            let (on, u) = (smooth(t / 0.16), landing(t));
            let (bob, stretch) = hops(t - LANDED_S, 0.36, 2.6, 1);
            let watching = Pose {
                look: on * (-0.6 + 1.35 * u),
                look_y: on * (-0.75 + 1.05 * u),
                ..awake
            };
            Pose {
                bob,
                stretch,
                ..watching.toward(happy, (t - LANDED_S) / 0.16)
            }
        }
        // Cuenta con la cabeza mientras se encienden, y guiña.
        Play::NumOn => Pose {
            look: 0.72 * smooth(t / 0.16) * (1.0 - smooth((t - 0.9) / 0.2)),
            bob: 1.6 * (arc((t - 0.25) / 0.2) + arc((t - 0.5) / 0.2)),
            lamp: Some(BLUE),
            ..winking(t - 0.7, 0.12, 0.28)
        },
        // Se apagan, y ella suelta el aire.
        Play::NumOff => Pose {
            open: 1.0 - 0.75 * arc((t - 0.5) / 0.4),
            look: 0.65 * smooth(t / 0.14) * (1.0 - smooth((t - 0.7) / 0.3)),
            stretch: -0.06 * arc((t - 0.45) / 0.55),
            ..awake
        },
        _ => awake,
    }
}

/// Con una pregunta delante: `yes` y `no`, lo cerca que está el puntero de
/// cada respuesta (0 a 1).
pub fn asked(t: f32, yes: f32, no: f32) -> Pose {
    let end = secs(Play::Ask) as f32;
    let idle = Pose {
        open: steady_blink(t.min(end), end),
        look: 0.45,
        tilt: 2.0,
        ..Pose::awake()
    };
    let glad = Pose {
        wide: 0.32,
        smile: 0.48,
        look: 0.85,
        look_y: -0.1,
        tilt: 6.0,
        bob: -1.5,
        cheeks: 1.0,
        ..Pose::awake()
    };
    let sad = Pose {
        open: 0.82,
        brow: 0.78,
        look: 0.65,
        look_y: 0.65,
        tilt: -6.5,
        bob: 1.8,
        cheeks: 0.3,
        ..Pose::awake()
    };
    Pose {
        extra: (yes > 0.05).then_some((Extra::Heart, 0.45)),
        extra_on: yes,
        ..idle.toward(glad, yes).toward(sad, no)
    }
}

/// Lo que tarda en tragar lo que se soltó en el Estante.
pub const GULP_S: f64 = 0.8;

/// Con unos archivos encima del Estante espera con la boca abierta; `look` es
/// hacia dónde queda el puntero. Se cansa de moverse a los pocos segundos.
pub fn catching(t: f32, look: (f32, f32)) -> Pose {
    Pose {
        mouth: 0.95 * smooth(t / 0.14),
        wide: 0.5,
        look: look.0,
        look_y: look.1,
        stretch: 0.03 * waiting(t) * (t * 9.0).sin(),
        ..Pose::awake()
    }
}

/// Con un archivo aún en el aire: lo sigue con la mirada y con todo el cuerpo,
/// la boca abierta y dando saltitos. `calm`, sin ellos.
pub fn begging(t: f32, look: (f32, f32), calm: bool) -> Pose {
    let hop = if calm { 0.0 } else { (t * 7.0).sin().abs() };
    Pose {
        mouth: 1.6 * smooth(t / 0.16) + 0.3 * hop,
        cheeks: 1.0,
        sway: 5.0 * look.0,
        tilt: 7.0 * look.0,
        bob: 1.5 * look.1.max(0.0) - 3.0 * hop,
        stretch: 0.05 * hop,
        ..catching(9.0, look)
    }
}

/// La caja que la acompaña mientras: lo que sube y lo que gira.
pub fn dangling(t: f32) -> (f32, f32) {
    let on = waiting(t);
    (2.5 * on * (t * 4.0).sin(), 0.1 * on * (t * 3.0).sin())
}

fn waiting(t: f32) -> f32 {
    smooth((6.0 - t) / 0.6)
}

/// Lo soltado cae dentro, y ella salta de gusto. Con lo que ha caído la caja,
/// de 0 a 1.
pub fn gulped(t: f32) -> (Pose, f32) {
    let open = Pose {
        mouth: 1.0,
        wide: 0.5,
        look_y: -0.6,
        ..Pose::awake()
    };
    let (bob, stretch) = hops(t - 0.22, 0.34, 3.6, 1);
    let glad = Pose {
        cheeks: 1.0,
        bob,
        stretch,
        ..Pose::happy()
    };
    (open.toward(glad, (t - 0.22) / 0.14), smooth(t / 0.22))
}

/// Lo que hay a su lado a los `t` segundos.
pub(crate) fn prop(p: Play, t: f32) -> Option<Prop> {
    let end = secs(p) as f32;
    // Los de las del centro se van con ella.
    let out = |up, duck| 1.0 - come_and_go(t, up, duck);
    let one = match p {
        Play::Offline => Prop::Plug {
            shown: out(0.24, 1.08),
            gap: 6.0 * smooth((t - 0.28) / 0.18),
            joined: false,
            spark: arc((t - 0.28) / 0.28),
        },
        Play::Online => {
            let snap = smooth((t - 0.26) / 0.2);
            Prop::Plug {
                shown: out(0.24, 1.08),
                gap: 6.0 * (1.0 - snap),
                joined: snap > 0.85,
                spark: 0.0,
            }
        }
        Play::Pad => {
            let shown = smooth((t - 0.18) / 0.24);
            Prop::Pad {
                shown,
                up: 4.0 * shown,
                turn: 0.22 * groove(t) * ((t - 0.35) * 8.5).sin(),
            }
        }
        Play::Charge => Prop::Glow(0.7 * arc((t - 0.26) / 0.46)),
        Play::Guard => Prop::Shield {
            shown: smooth((t - 0.22) / 0.2) * out(0.22, 1.02),
            shine: arc((t - 0.4) / 0.5),
        },
        Play::Party => Prop::Confetti(((t - 0.22) / 0.9).clamp(0.0, 1.0)),
        Play::Gift => Prop::Gift {
            shown: out(0.22, 1.12),
            up: 3.5 * (t * 5.2).sin().abs(),
        },
        Play::Alarm => {
            let ring = ringing(t);
            Prop::Alarm {
                swing: ring * (t * 36.0).sin(),
                ring,
            }
        }
        Play::Blast => Prop::Wind {
            at: t * 2.4,
            shown: smooth(t / 0.24) * smooth((end - t) / 0.26),
        },
        Play::Break => Prop::Coffee {
            at: t * 0.7,
            steam: smooth((end - t) / 0.4),
        },
        Play::MicMute => Prop::Mic {
            shudder: (t * 60.0).sin() * arc((t - 0.3) / 0.3),
            muted: true,
            slash: smooth((t - 0.2) / 0.14),
            wave: 0.0,
        },
        Play::MicLive => Prop::Mic {
            shudder: 0.0,
            muted: t < 0.2,
            slash: 1.0 - smooth((t - 0.1) / 0.16),
            wave: smooth((t - 0.26) / 0.4),
        },
        // Rueda despacio y se va cada vez más deprisa.
        Play::AirplaneOn => Prop::PaperPlane {
            u: ((t - 0.12) / 0.95).clamp(0.0, 1.0).powf(1.4),
            takeoff: true,
            runway: 1.0 - smooth((t - 0.7) / 0.4),
            dust: 0.0,
        },
        Play::AirplaneOff => Prop::PaperPlane {
            u: landing(t),
            takeoff: false,
            runway: smooth((t - 0.2) / 0.3),
            dust: ((t - LANDED_S + 0.08) / 0.45).clamp(0.0, 1.0),
        },
        Play::NumOn => Prop::Numpad {
            lit: 9.0 * ((t - 0.12) / 0.6).clamp(0.0, 1.0),
            led: smooth((t - 0.1) / 0.1),
        },
        // Al revés: de la 9 a la 1.
        Play::NumOff => Prop::Numpad {
            lit: 9.0 * (1.0 - ((t - 0.16) / 0.55).clamp(0.0, 1.0)),
            led: 1.0 - smooth((t - 0.08) / 0.08),
        },
        _ => return None,
    };
    Some(one)
}

// La luz de la antena de Pixel, que dice lo que hay.
const RED: u32 = 0xFF453A;
const GREEN: u32 = 0x30D158;
const BLUE: u32 = 0x0A84FF;
const ORANGE: u32 = 0xFF9F0A;
const PURPLE: u32 = 0xBF5AF2;
const CORAL: u32 = 0xFF7A59;

/// Cuándo toca la pista, y por dónde va hasta entonces: frena al llegar.
const LANDED_S: f32 = 0.86;
fn landing(t: f32) -> f32 {
    1.0 - (1.0 - ((t - 0.04) / (LANDED_S - 0.04)).clamp(0.0, 1.0)).powf(1.5)
}

/// Guiña desde `on` segundos y, a los `until`, sonríe con los dos.
fn winking(t: f32, on: f32, until: f32) -> Pose {
    let glad = smooth((t - until) / 0.14);
    Pose {
        smile: 0.25 * smooth(t / on) + 0.75 * glad,
        wink: smooth(t / on),
        ..Pose::happy()
    }
}

/// Cuánto suena el despertador: un timbrazo cada 1,2 s.
fn ringing(t: f32) -> f32 {
    arc(t.rem_euclid(1.2) / 0.42)
}

/// Lo que dura el juego con el mando.
fn groove(t: f32) -> f32 {
    smooth((t - 0.38) / 0.18) * (1.0 - smooth((t - 1.12) / 0.18))
}

/// Temblando: la cara entera va y viene muy deprisa.
fn shaken(p: Pose, t: f32, much: f32) -> Pose {
    Pose {
        sway: p.sway + 1.9 * much * (t * 52.0).sin(),
        bob: p.bob + 0.7 * much * (t * 67.0).cos(),
        ..p
    }
}

/// 1 fuera de la vista: sube en `up` segundos y se agacha a los `duck`.
fn come_and_go(t: f32, up: f32, duck: f32) -> f32 {
    (1.0 - smooth(t / up)).max(smooth((t - duck) / WORDS_S))
}

/// De 0 a 1 y de vuelta, mientras `t` va de 0 a 1.
fn arc(t: f32) -> f32 {
    (PI * t.clamp(0.0, 1.0)).sin().max(0.0)
}

/// Un parpadeo cada 3,8 s; al acabar la escena, abiertos.
fn steady_blink(t: f32, end: f32) -> f32 {
    let half = crate::mascot::BLINK_S as f32 / 2.0;
    let shut = 1.0 - (((t + 1.4).rem_euclid(3.8) - 1.9).abs() / half).min(1.0);
    1.0 - shut * smooth((end - t) / 0.1)
}

/// Las volutas del vapor o los soplos de aire: por dónde va la `i` de `n`.
pub fn puff(at: f32, i: usize, n: usize) -> f32 {
    fract(at + i as f32 / n as f32)
}

/// Lo que se ladea una voluta mientras sube.
pub fn curl(p: f32) -> f32 {
    (TAU * p).sin()
}

fn fract(t: f32) -> f32 {
    t.rem_euclid(1.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begging_follows_what_is_carried_with_its_mouth_open() {
        let (left, right) = (begging(1.0, (-1.0, 0.5), true), begging(1.0, (1.0, 0.5), true));
        assert!(left.look < 0.0 && left.sway < 0.0 && right.look > 0.0 && right.sway > 0.0);
        assert!(left.mouth > 1.0, "de par en par");
        assert_eq!(
            begging(1.0, (0.0, 0.0), true),
            begging(1.4, (0.0, 0.0), true),
            "sin animaciones no salta"
        );
        for i in 0..200 {
            assert!(begging(i as f32 * 0.02, (1.0, 1.0), false).mouth <= 2.0);
        }
    }

    #[test]
    fn the_words_come_when_the_mascot_leaves_the_middle() {
        for p in Play::ALL {
            let Some(s) = stage(p) else {
                assert_eq!(words(p, 0.0), 1.0, "{p:?}: a un lado, el texto ya está");
                continue;
            };
            assert_eq!((words(p, 0.5), words(p, 9.0)), (0.0, 1.0), "{p:?}");
            assert!(s.words + WORDS_S <= p.secs() as f32 + 1e-3, "{p:?}: el texto acaba con ella");
            assert_eq!(
                (p.pose(0.0).hidden, p.pose(0.6).hidden, p.pose(9.0).hidden),
                (1.0, 0.0, 1.0),
                "{p:?}"
            );
        }
    }

    #[test]
    fn the_plug_comes_apart_with_a_spark_and_clicks_back() {
        let plug = |p, t| match prop(p, t) {
            Some(Prop::Plug { gap, joined, spark, .. }) => (gap, joined, spark),
            other => panic!("{other:?}"),
        };
        assert_eq!(plug(Play::Offline, 0.2), (0.0, false, 0.0));
        let (gap, joined, spark) = plug(Play::Offline, 0.42);
        assert!(gap > 4.0 && !joined && spark > 0.9);
        assert_eq!(plug(Play::Online, 0.6), (0.0, true, 0.0));
    }

    #[test]
    fn the_pointer_on_an_answer_shows_on_its_face() {
        let (yes, no) = (asked(1.0, 1.0, 0.0), asked(1.0, 0.0, 1.0));
        assert!(yes.tilt > 5.0 && yes.smile > 0.4 && yes.extra.is_some());
        assert!(no.tilt < -5.0 && no.brow > 0.7 && no.extra.is_none());
    }

    #[test]
    fn a_wink_shuts_one_eye_and_then_it_smiles_with_both() {
        let one = Play::Ticked.pose(0.3);
        assert!(one.lids_of(1.0).0 < 0.05 && one.lids_of(-1.0).0 > 0.4);
        let both = Play::Ticked.pose(REPLY_S);
        assert!(both.lids_of(1.0).0 < 0.05 && both.lids_of(-1.0).0 < 0.05);
    }

    #[test]
    fn the_keys_end_as_the_key_was_left() {
        let end = |p: Play| p.prop(9.0).unwrap();
        assert_eq!(end(Play::NumOn), Prop::Numpad { lit: 9.0, led: 1.0 });
        assert_eq!(end(Play::NumOff), Prop::Numpad { lit: 0.0, led: 0.0 });
        let mic = |muted, slash, wave| Prop::Mic {
            shudder: 0.0,
            muted,
            slash,
            wave,
        };
        assert_eq!(end(Play::MicMute), mic(true, 1.0, 0.0));
        assert_eq!(end(Play::MicLive), mic(false, 0.0, 1.0));
    }

    #[test]
    fn the_plane_leaves_over_the_top_and_lands_level() {
        let (_, y, turn) = flight(0.0, true);
        assert!(y > 7.0 && turn.abs() < 0.05, "en la pista");
        assert!(flight(0.4, true).2 < -0.3, "sube");
        assert!(flight(1.0, true).1 < -26.0, "ya no se ve");
        assert!(flight(0.0, false).1 < -22.0 && flight(0.7, false).2 > 0.3, "baja");
        let (_, y, turn) = flight(1.0, false);
        assert!((y - 8.0).abs() < 0.1 && turn.abs() < 0.1, "posado");
    }

    #[test]
    fn the_mask_ends_on_its_eyes_and_the_hat_stays_on() {
        let end = Play::Mask.pose(9.0);
        assert_eq!(end.wear, Some((Wear::SleepMask, 1.0)));
        assert!((0.5..0.6).contains(&end.hidden), "asoma dormida");
        assert_eq!(Play::Party.pose(0.6).wear, Some((Wear::PartyHat, 1.0)));
    }
}
