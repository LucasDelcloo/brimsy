//! La foto de un recorte de pantalla: la mascota sube con su cámara, apunta,
//! salta el flash y de la cámara sale el recorte, que se va a su sitio. Es una
//! función pura del tiempo: lo único que se espera es a la imagen.

use crate::mascot::Pose;

/// Lo que tarda en subir, y cuándo dispara si la imagen ya está.
const RISE_S: f64 = 0.24;
pub const SHUTTER_S: f64 = 0.62;
/// Lo que dura el flash, y del disparo a que asoma la foto.
const FLASH_S: f64 = 0.28;
/// Cuándo ha terminado de apuntar.
const AIMED_S: f64 = 0.46;
const PRINT_S: f64 = 0.08;
/// Lo que tarda la foto en llegar a su sitio, y en revelarse.
const FLY_S: f64 = 0.38;
const DEVELOP_S: f64 = 0.5;
/// Cuándo se agacha la mascota, desde el disparo, y cuándo sale el texto.
const DUCK_AT_S: f64 = 0.3;
const DUCK_S: f64 = 0.2;
const WORDS_AT_S: f64 = 0.42;
const WORDS_S: f64 = 0.18;
/// Toda la escena, con la imagen a tiempo.
pub const SCENE_S: f64 = SHUTTER_S + WORDS_AT_S + WORDS_S;

/// Un instante de la escena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub pose: Pose,
    /// La cámara, de abajo (0) a delante de la cara (1).
    pub camera: f32,
    pub flash: f32,
    /// La foto, de la cámara (0) a su sitio (1); `None`, aún no ha salido.
    pub photo: Option<f32>,
    /// Lo que le falta por revelarse: 1 blanca, 0 entera.
    pub blank: f32,
    /// Cuánto se ven el texto y los botones.
    pub words: f32,
    /// Si aún se mueve algo.
    pub moving: bool,
}

/// La escena a los `t` segundos. `ready` es cuándo llegó la imagen, en el mismo
/// reloj; sin ella, la mascota sigue apuntando. Sin mascota (`alone`), la foto
/// aparece en cuanto está.
pub fn scene(t: f64, ready: Option<f64>, alone: bool) -> Scene {
    let first = if alone { 0.0 } else { SHUTTER_S };
    let shot = ready.map(|r| r.max(first));
    // Desde el disparo; negativo si aún no.
    let after = shot.map_or(-1.0, |s| t - s);
    let part = |from: f64, secs: f64| smooth(((after - from) / secs) as f32);
    let words_at = if alone { 0.0 } else { WORDS_AT_S };
    let words = part(words_at, WORDS_S);
    if alone {
        return Scene {
            pose: Pose::awake(),
            camera: 0.0,
            flash: 0.0,
            photo: (after >= 0.0).then_some(1.0),
            blank: 0.0,
            words,
            moving: shot.is_some() && after < words_at + WORDS_S,
        };
    }
    let camera = smooth(((t - 0.12) / 0.26) as f32);
    let up = smooth((t / RISE_S) as f32);
    // Guiña un ojo al apuntar; tras el disparo, sonríe.
    let aim = smooth(((t - 0.3) / (AIMED_S - 0.3)) as f32);
    let smile = part(0.06, 0.14);
    let kick = if (0.0..0.18).contains(&after) {
        (std::f64::consts::PI * after / 0.18).sin() as f32
    } else {
        0.0
    };
    let aiming = Pose {
        wink: aim,
        look_y: 0.5 * aim,
        tilt: 4.0 * aim,
        ..Pose::awake()
    };
    Scene {
        pose: Pose {
            bob: -1.2 * kick,
            hidden: (1.0 - up).max(part(DUCK_AT_S, DUCK_S)),
            ..aiming.toward(Pose::happy(), smile)
        },
        camera,
        flash: if after < 0.0 {
            0.0
        } else {
            1.0 - (after / FLASH_S).min(1.0) as f32
        },
        photo: (after >= PRINT_S).then(|| part(PRINT_S, FLY_S)),
        blank: 1.0 - part(PRINT_S + 0.1, DEVELOP_S),
        words,
        // Esperando a la imagen se queda quieta: si no llega, no gasta nada.
        moving: match shot {
            Some(_) => after < PRINT_S + 0.1 + DEVELOP_S,
            None => t < AIMED_S,
        },
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// El hueco de la foto, de alto `h`: como la imagen, sin pasarse de estrecha
/// ni de ancha.
pub fn photo_width(w: u32, h: u32, high: f32) -> f32 {
    if h == 0 {
        return high;
    }
    (high * w as f32 / h as f32).clamp(high * 0.72, high * 1.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_comes_out_after_the_flash_and_ends_in_its_place() {
        let at = |t| scene(t, Some(0.2), false);
        assert!(at(0.0).pose.hidden > 0.99 && at(0.3).pose.hidden < 0.01);
        assert_eq!((at(0.6).flash, at(0.6).photo), (0.0, None), "aún apunta");
        assert!(at(SHUTTER_S + 0.01).flash > 0.9);
        assert!(at(SHUTTER_S + 0.1).photo.is_some_and(|p| p < 0.1));
        let end = at(SHUTTER_S + 1.0);
        assert_eq!((end.photo, end.blank, end.words, end.flash), (Some(1.0), 0.0, 1.0, 0.0));
        assert!(end.pose.hidden > 0.99 && !end.moving);
    }

    #[test]
    fn it_keeps_aiming_until_the_picture_is_there() {
        let waiting = scene(1.5, None, false);
        assert!(waiting.photo.is_none() && waiting.flash == 0.0);
        assert!(scene(0.3, None, false).moving && !waiting.moving, "apuntando ya no se mueve");
        assert!(scene(0.5, Some(0.4), false).moving, "falta el disparo");
        assert!(!scene(0.1, None, true).moving);
        assert!(waiting.pose.hidden < 0.01 && waiting.camera > 0.99);
        assert!(scene(1.52, Some(1.5), false).flash > 0.9);
    }

    #[test]
    fn without_a_mascot_the_photo_is_just_there() {
        assert_eq!(scene(0.1, None, true).photo, None);
        let s = scene(0.12, Some(0.1), true);
        assert_eq!((s.photo, s.flash, s.blank), (Some(1.0), 0.0, 0.0));
        assert!(!scene(0.5, Some(0.1), true).moving);
    }

    #[test]
    fn a_long_strip_does_not_take_the_whole_notice() {
        assert_eq!(photo_width(100, 100, 40.0), 40.0);
        assert_eq!(photo_width(4000, 50, 40.0), 64.0);
        assert!((photo_width(50, 4000, 40.0) - 28.8).abs() < 1e-3);
        assert_eq!(photo_width(10, 0, 40.0), 40.0);
    }
}
