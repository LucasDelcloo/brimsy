//! Apartar el notch un momento: con una tecla o un botón del ratón pulsados se
//! queda en una raya que no coge clics, y al soltar vuelve. O fijado: una
//! pulsación, y se aparta solo cada vez que el puntero se acerca, hasta otra.

use crate::todo::lenient;
use serde::{Deserialize, Serialize};

/// Lo que lo aparta mientras se mantiene pulsado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    #[default]
    Off,
    Shift,
    Ctrl,
    Alt,
    /// Los botones laterales del ratón: "atrás" y "adelante".
    Back,
    Forward,
}

impl Trigger {
    pub const ALL: [Trigger; 6] = [
        Trigger::Off,
        Trigger::Shift,
        Trigger::Ctrl,
        Trigger::Alt,
        Trigger::Back,
        Trigger::Forward,
    ];

    /// El código de la tecla (`VK_SHIFT`…), el que vale para la izquierda y la
    /// derecha.
    pub fn key(self) -> Option<i32> {
        match self {
            Trigger::Shift => Some(0x10),
            Trigger::Ctrl => Some(0x11),
            Trigger::Alt => Some(0x12),
            _ => None,
        }
    }

    /// El número del botón lateral (`XBUTTON1`, `XBUTTON2`).
    pub fn button(self) -> Option<u8> {
        match self {
            Trigger::Back => Some(1),
            Trigger::Forward => Some(2),
            _ => None,
        }
    }
}

/// Lo cerca que puede llegar el puntero antes de que se aparte, fijado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reach {
    /// Solo al tocarlo.
    Touch,
    Close,
    #[default]
    Normal,
    Far,
}

impl Reach {
    pub const ALL: [Reach; 4] = [Reach::Touch, Reach::Close, Reach::Normal, Reach::Far];

    /// En dp, desde el borde del notch.
    pub fn dp(self) -> f32 {
        match self {
            Reach::Touch => 0.0,
            Reach::Close => 30.0,
            Reach::Normal => 80.0,
            Reach::Far => 160.0,
        }
    }
}

/// Lo que hay que alejarse de más para que vuelva: sin ese margen, un puntero
/// quieto justo en el límite lo haría ir y venir.
pub const BACK_MARGIN: f32 = 14.0;

/// Cada cuánto mirar dónde está el puntero (ms), fijado y en su sitio, si le
/// quedan `left` dp para llegar: lejos basta con mirar poco, porque ni una
/// sacudida del ratón cubre antes esa distancia.
pub fn look_again_ms(left: f32) -> u32 {
    (left / 8.0).clamp(30.0, 150.0) as u32
}

/// Dos a la vez: vale cualquiera de ellos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AsideSettings {
    #[serde(deserialize_with = "lenient")]
    pub first: Trigger,
    #[serde(deserialize_with = "lenient")]
    pub second: Trigger,
    /// El botón lateral que lo fija apartado, y que lo suelta.
    #[serde(deserialize_with = "lenient")]
    pub lock: Trigger,
    #[serde(deserialize_with = "lenient")]
    pub reach: Reach,
}

impl Default for AsideSettings {
    fn default() -> Self {
        Self {
            first: Trigger::Shift,
            second: Trigger::Forward,
            lock: Trigger::Back,
            reach: Reach::Normal,
        }
    }
}

impl AsideSettings {
    pub fn keys(&self) -> impl Iterator<Item = i32> {
        [self.first, self.second].into_iter().filter_map(Trigger::key)
    }

    /// Un bit por cada botón elegido: 1 atrás, 2 adelante.
    pub fn buttons(&self) -> u8 {
        [self.first, self.second]
            .into_iter()
            .filter_map(Trigger::button)
            .fold(0, |m, b| m | b)
    }

    /// El botón que lo fija. Si ya lo aparta mientras se mantiene, no: quien
    /// lo eligió antes de que se pudiera fijar lo tiene ahí.
    pub fn lock_trigger(&self) -> Trigger {
        match self.lock.button() {
            Some(b) if self.buttons() & b == 0 => self.lock,
            _ => Trigger::Off,
        }
    }

    pub fn lock_button(&self) -> u8 {
        self.lock_trigger().button().unwrap_or(0)
    }

    /// Un botón hace una sola cosa: el último que se elige se lo queda.
    pub fn set_lock(&mut self, t: Trigger) {
        self.lock = t;
        for hold in [&mut self.first, &mut self.second] {
            if t != Trigger::Off && *hold == t {
                *hold = Trigger::Off;
            }
        }
    }

    pub fn set_hold(&mut self, second: bool, t: Trigger) {
        // Lo que se veía apagado, apagado se queda.
        self.lock = if self.lock == t { Trigger::Off } else { self.lock_trigger() };
        *(if second { &mut self.second } else { &mut self.first }) = t;
    }
}

/// Si una tecla del gancho de teclado (que distingue la izquierda de la
/// derecha) es `key`.
pub fn same_key(vk: u32, key: i32) -> bool {
    let key = key as u32;
    // VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU.
    vk == key || (0xA0..=0xA5).contains(&vk) && 0x10 + (vk - 0xA0) / 2 == key
}

/// Dónde está el puntero, y si algo lo impide.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// Junto al notch: lejos de él, Mayús es solo escribir en mayúsculas.
    pub near: bool,
    /// Sobre el sitio que ocupa el notch.
    pub over: bool,
    /// Se está escribiendo en él, o arrastrando algo.
    pub busy: bool,
    /// Más cerca de lo que deja la distancia elegida para cuando está fijado.
    pub close: bool,
    /// Está abierto.
    pub open: bool,
}

#[derive(Debug, Default)]
pub struct Aside {
    /// Lo que está pulsado.
    pub key: bool,
    pub button: bool,
    /// Fijado: se aparta solo.
    lock: bool,
    away: bool,
}

impl Aside {
    pub fn away(&self) -> bool {
        self.away
    }

    pub fn locked(&self) -> bool {
        self.lock
    }

    /// Hay que seguir mirando el puntero.
    pub fn watching(&self) -> bool {
        self.key || self.button || self.away || self.lock
    }

    /// Lo fija o lo suelta. `Some` si además cambia ya, como en [`Aside::step`]:
    /// se pidió a propósito, así que ni espera a que se vaya el puntero ni le
    /// importa que esté abierto.
    pub fn toggle_lock(&mut self, at: Around) -> Option<bool> {
        self.lock = !self.lock;
        let away = if self.lock {
            self.away || at.close || at.over
        } else {
            self.key || self.button
        };
        (std::mem::replace(&mut self.away, away) != away).then_some(away)
    }

    /// `Some` si cambia: `true`, se aparta.
    pub fn step(&mut self, at: Around) -> Option<bool> {
        let held = self.key || self.button;
        let away = if self.away {
            // Soltado con el puntero encima, espera a que se vaya: Mayús+clic
            // no es un clic en un navegador, y así se puede soltar antes.
            held || at.over || self.lock && at.close
        } else {
            // Abierto con un atajo, fijado no lo cierra: se acaba de pedir.
            !at.busy && (self.button || self.key && at.near || self.lock && at.close && !at.open)
        };
        (std::mem::replace(&mut self.away, away) != away).then_some(away)
    }
}

/// Qué hacer con un botón lateral del ratón.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// No es cosa del notch.
    Pass,
    Down,
    Up,
}

/// `button`, 1 o 2; `wanted`, los elegidos; `over`, con el puntero sobre el
/// notch; `held`, el que se quedó el notch al pulsarlo. El que se queda no
/// llega a la ventana de debajo, ni al soltarlo.
pub fn press(button: u8, down: bool, wanted: u8, over: bool, held: u8) -> Press {
    if down && over && held == 0 && wanted & button != 0 {
        Press::Down
    } else if !down && held == button {
        Press::Up
    } else {
        Press::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAR: Around = Around {
        near: false,
        over: false,
        busy: false,
        close: false,
        open: false,
    };
    const CLOSE: Around = Around { close: true, ..FAR };
    const NEAR: Around = Around { near: true, ..FAR };
    const OVER: Around = Around { over: true, ..NEAR };

    #[test]
    fn a_key_counts_only_near_the_notch() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(FAR), None, "solo escribe en mayúsculas");
        assert!(a.watching());
        assert_eq!(a.step(NEAR), Some(true));
        assert_eq!(a.step(FAR), None, "ya apartado, da igual dónde esté");
        a.key = false;
        assert_eq!(a.step(FAR), Some(false));
        assert!(!a.watching());
    }

    #[test]
    fn let_go_over_it_and_it_waits_for_the_pointer_to_leave() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(OVER), Some(true));
        a.key = false;
        assert_eq!(a.step(OVER), None);
        assert!(a.away() && a.watching());
        assert_eq!(a.step(NEAR), Some(false));
    }

    #[test]
    fn not_while_typing_or_dragging_and_either_one_holds_it() {
        let mut a = Aside {
            key: true,
            ..Default::default()
        };
        assert_eq!(a.step(Around { busy: true, ..OVER }), None);
        a.button = true;
        assert_eq!(a.step(FAR), Some(true));
        a.key = false;
        assert_eq!(a.step(FAR), None, "el botón sigue pulsado");
        a.button = false;
        assert_eq!(a.step(FAR), Some(false));
    }

    #[test]
    fn locked_it_goes_and_comes_with_the_pointer() {
        let mut a = Aside::default();
        assert_eq!(a.toggle_lock(FAR), None, "lejos, se queda donde está");
        assert!(a.locked() && a.watching() && !a.away());
        assert_eq!(a.step(NEAR), None, "la distancia es la suya, no la de la tecla");
        assert_eq!(a.step(CLOSE), Some(true));
        assert_eq!(a.step(CLOSE), None);
        assert_eq!(a.step(FAR), Some(false));
        assert!(a.locked());
        assert_eq!(a.step(Around { busy: true, ..CLOSE }), None);
        assert_eq!(a.step(Around { open: true, ..CLOSE }), None, "abierto con un atajo");
        assert_eq!(a.toggle_lock(FAR), None);
        assert!(!a.watching());
        assert_eq!(a.step(CLOSE), None);
    }

    #[test]
    fn the_press_itself_is_answered_at_once() {
        let mut a = Aside::default();
        let on_it = Around {
            close: true,
            open: true,
            ..OVER
        };
        assert_eq!(a.toggle_lock(on_it), Some(true), "aunque esté abierto");
        assert_eq!(a.step(on_it), None);
        assert_eq!(a.toggle_lock(on_it), Some(false), "sin esperar a que se vaya");
        assert_eq!(a.step(on_it), None);
        // Con la tecla pulsada sigue apartado hasta soltarla.
        a.key = true;
        a.step(OVER);
        assert_eq!(a.toggle_lock(OVER), None);
        assert_eq!(a.toggle_lock(OVER), None);
        assert!(a.away() && !a.locked());
    }

    #[test]
    fn a_button_does_one_thing() {
        let mut s = AsideSettings::default();
        assert_eq!((s.lock_button(), s.reach), (1, Reach::Normal));
        // De antes de que se pudiera fijar, con "atrás" ya elegido.
        s = serde_json::from_str(r#"{"first":"Shift","second":"Back"}"#).unwrap();
        assert_eq!((s.lock_trigger(), s.buttons()), (Trigger::Off, 1));
        s.set_hold(true, Trigger::Ctrl);
        assert_eq!(s.lock_trigger(), Trigger::Off, "nadie lo ha pedido");
        s.set_lock(Trigger::Forward);
        s.set_hold(true, Trigger::Forward);
        assert_eq!((s.lock_button(), s.buttons()), (0, 2));
        s.set_lock(Trigger::Forward);
        assert_eq!((s.lock_button(), s.buttons(), s.second), (2, 0, Trigger::Off));
        s.set_lock(Trigger::Off);
        assert_eq!(s.first, Trigger::Shift);
    }

    #[test]
    fn far_away_it_looks_less_often() {
        assert_eq!((look_again_ms(0.0), look_again_ms(-20.0)), (30, 30));
        assert_eq!((look_again_ms(800.0), look_again_ms(9000.0)), (100, 150));
        assert!(Reach::ALL.windows(2).all(|r| r[0].dp() < r[1].dp()));
    }

    #[test]
    fn a_side_button_is_the_notchs_only_when_pressed_on_it() {
        assert_eq!(press(1, true, 1, true, 0), Press::Down);
        assert_eq!(press(1, false, 1, false, 1), Press::Up, "se suelta donde sea");
        assert_eq!(press(1, true, 1, false, 0), Press::Pass, "atrás, como siempre");
        assert_eq!(press(1, false, 1, true, 0), Press::Pass, "se pulsó fuera");
        assert_eq!(press(2, true, 1, true, 0), Press::Pass);
        assert_eq!(press(2, true, 3, true, 1), Press::Pass);
        assert_eq!(press(2, false, 3, true, 1), Press::Pass);
    }

    #[test]
    fn left_and_right_are_the_same_key() {
        assert!(same_key(0xA0, 0x10) && same_key(0xA1, 0x10) && same_key(0x10, 0x10));
        assert!(same_key(0xA2, 0x11) && same_key(0xA3, 0x11));
        assert!(same_key(0xA4, 0x12) && same_key(0xA5, 0x12));
        assert!(!same_key(0xA0, 0x11) && !same_key(0x41, 0x10));
    }

    #[test]
    fn shift_and_the_forward_button_by_default() {
        let s: AsideSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, AsideSettings::default());
        assert_eq!((s.keys().collect::<Vec<_>>(), s.buttons()), (vec![0x10], 2));
        let s: AsideSettings = serde_json::from_str(r#"{"first":"Plaid","second":"Back"}"#).unwrap();
        assert_eq!((s.first, s.keys().count(), s.buttons()), (Trigger::Off, 0, 1));
    }
}
