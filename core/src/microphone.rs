//! Silenciar el micrófono: qué hace una pulsación, qué enseña el notch y dónde
//! se pulsa. Hablar con Windows es de la app.

/// Cómo están los micrófonos por defecto. Hay dos, el de siempre y el de las
/// llamadas, que suelen ser el mismo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nadie lo ha mirado: solo se mira mientras importa.
    #[default]
    Unknown,
    /// No hay ninguno.
    Missing,
    Live,
    /// Callados todos.
    Muted,
}

impl State {
    /// El de unos micrófonos, por si cada uno está callado. Con uno solo que
    /// oiga, se oye: decir que está callado sería peor que lo contrario.
    pub fn of(muted: &[bool]) -> Self {
        match muted {
            [] => State::Missing,
            all if all.iter().all(|m| *m) => State::Muted,
            _ => State::Live,
        }
    }

    /// Cómo los deja a todos una pulsación: callados, o no si ya lo estaban.
    /// `None` sin micrófono.
    pub fn pressed(self) -> Option<bool> {
        match self {
            State::Missing => None,
            State::Muted => Some(false),
            State::Live | State::Unknown => Some(true),
        }
    }

    /// Si está callado, cuando se sabe.
    pub fn muted(self) -> Option<bool> {
        match self {
            State::Live => Some(false),
            State::Muted => Some(true),
            State::Unknown | State::Missing => None,
        }
    }
}

/// Lo que se enseña mientras un programa usa el micrófono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// El punto naranja.
    Live,
    /// El micrófono tachado: se le habla a nadie.
    Muted,
}

/// Sin saber cómo está, el punto de siempre.
pub fn dot(in_use: bool, state: State) -> Option<Dot> {
    in_use.then_some(if state == State::Muted { Dot::Muted } else { Dot::Live })
}

/// De un punto al otro: cabe el micrófono tachado.
const APART: f32 = 9.5;
/// Lo que mide un punto, y lo mínimo que se pulsa.
pub const DOT_R: f32 = 1.9;
const HIT: f32 = 24.0;

/// Dónde van el del micrófono y el de la cámara, respecto a su sitio. El del
/// micrófono no se mueve al llegar el otro: se puede estar yendo a pulsarlo.
pub fn dots(microphone: bool, camera: bool) -> (Option<f32>, Option<f32>) {
    (microphone.then_some(0.0), camera.then_some(if microphone { APART } else { 0.0 }))
}

/// De dónde a dónde se pulsa el del micrófono, respecto a su sitio con el
/// notch en reposo. Bajo el puntero el notch crece y el punto se va `lift` a
/// la derecha: vale para los dos sitios, y así la zona no se mueve. La cámara
/// se queda fuera.
pub fn hit(camera: bool, lift: f32) -> (f32, f32) {
    let right = lift + if camera { APART - DOT_R } else { HIT / 2.0 };
    ((right - HIT).min(-HIT / 2.0), right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_live_microphone_is_enough_to_be_heard() {
        assert_eq!(State::of(&[]), State::Missing);
        assert_eq!(State::of(&[false]), State::Live);
        assert_eq!(State::of(&[true, false]), State::Live);
        assert_eq!(State::of(&[true, true]), State::Muted);
    }

    #[test]
    fn a_press_leaves_both_the_same() {
        for (before, after) in [
            (vec![false, false], Some(true)),
            (vec![true, false], Some(true)),
            (vec![false, true], Some(true)),
            (vec![true, true], Some(false)),
            (vec![], None),
        ] {
            assert_eq!(State::of(&before).pressed(), after, "{before:?}");
        }
        assert_eq!(State::Unknown.pressed(), Some(true), "sin saberlo, lo prudente");
    }

    #[test]
    fn the_dot_shows_only_while_a_program_listens() {
        assert_eq!(dot(false, State::Muted), None);
        assert_eq!(dot(true, State::Muted), Some(Dot::Muted));
        for s in [State::Live, State::Unknown, State::Missing] {
            assert_eq!(dot(true, s), Some(Dot::Live), "{s:?}");
        }
    }

    #[test]
    fn the_microphones_dot_stays_when_the_camera_joins() {
        assert_eq!(dots(false, false), (None, None));
        assert_eq!(dots(false, true), (None, Some(0.0)));
        assert_eq!(dots(true, false).0, dots(true, true).0);
    }

    #[test]
    fn the_press_is_wide_enough_and_leaves_the_camera_out() {
        for lift in [0.0, 6.0] {
            for camera in [false, true] {
                let (l, r) = hit(camera, lift);
                assert!(r - l >= HIT, "{camera} {lift}");
                // El punto, en reposo y crecido.
                assert!(l <= -DOT_R && r >= lift + DOT_R, "{camera} {lift}");
            }
            assert!(hit(true, lift).1 <= lift + APART - DOT_R, "ahí empieza la cámara");
        }
        // El texto del notch cerrado acaba a 19 del punto.
        assert!(hit(true, 0.0).0 >= -19.0);
    }
}
