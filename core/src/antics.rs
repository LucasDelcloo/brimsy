//! Lo que hace la mascota mientras se usa el PC: un carácter ya hecho, o cosa
//! por cosa a gusto del usuario.

use crate::settings::{or_bool, MascotMood, Settings};
use crate::visit::Moment;
use serde::{Deserialize, Serialize};

/// Un grupo de cosas que hace, con un interruptor para todas. Las de los
/// ayudantes de IA no lo tienen: salen con cualquier carácter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Celebrates,
    Worries,
    Notices,
    Lingers,
    Petted,
    Music,
    Keys,
    Calls,
    Helpers,
}

/// Cada cosa suelta: se puede apagar sin apagar las demás de su grupo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bit {
    Drinks,
    Goals,
    AllDone,
    Rounds,
    LowBattery,
    Charger,
    LowDevice,
    Downloads,
    Thirst,
    Network,
    Headphones,
    Controller,
    Updates,
    Tasks,
    Questions,
    Snips,
    Stays,
    WakesUp,
    Dizzy,
    CapsLock,
    NumLock,
    Airplane,
    Loud,
    Mute,
    MicMute,
    Bright,
    Dark,
    Dnd,
    Timer,
    Camera,
    Microphone,
    HelperWaits,
    HelperDone,
    HelperFails,
}

impl Bit {
    pub const ALL: [Bit; 34] = [
        Bit::Drinks,
        Bit::Goals,
        Bit::AllDone,
        Bit::Rounds,
        Bit::LowBattery,
        Bit::Charger,
        Bit::LowDevice,
        Bit::Downloads,
        Bit::Thirst,
        Bit::Network,
        Bit::Headphones,
        Bit::Controller,
        Bit::Updates,
        Bit::Tasks,
        Bit::Questions,
        Bit::Snips,
        Bit::Stays,
        Bit::WakesUp,
        Bit::Dizzy,
        Bit::CapsLock,
        Bit::NumLock,
        Bit::Airplane,
        Bit::Loud,
        Bit::Mute,
        Bit::MicMute,
        Bit::Bright,
        Bit::Dark,
        Bit::Dnd,
        Bit::Timer,
        Bit::Camera,
        Bit::Microphone,
        Bit::HelperWaits,
        Bit::HelperDone,
        Bit::HelperFails,
    ];

    pub fn group(self) -> Group {
        match self {
            Bit::Drinks | Bit::Goals | Bit::AllDone | Bit::Rounds => Group::Celebrates,
            Bit::LowBattery | Bit::Charger | Bit::LowDevice => Group::Worries,
            Bit::Downloads
            | Bit::Thirst
            | Bit::Network
            | Bit::Headphones
            | Bit::Controller
            | Bit::Updates
            | Bit::Tasks
            | Bit::Questions
            | Bit::Snips => Group::Notices,
            Bit::Stays | Bit::WakesUp => Group::Lingers,
            Bit::Dizzy => Group::Petted,
            Bit::CapsLock
            | Bit::NumLock
            | Bit::Airplane
            | Bit::Loud
            | Bit::Mute
            | Bit::MicMute
            | Bit::Bright
            | Bit::Dark
            | Bit::Dnd
            | Bit::Timer => Group::Keys,
            Bit::Camera | Bit::Microphone => Group::Calls,
            Bit::HelperWaits | Bit::HelperDone | Bit::HelperFails => Group::Helpers,
        }
    }

    pub fn of(group: Group) -> impl Iterator<Item = Bit> {
        Bit::ALL.into_iter().filter(move |b| b.group() == group)
    }

    /// Lo que se puede enseñar de ella con el notch cerrado.
    fn moment(self) -> Option<Moment> {
        Some(match self {
            Bit::Drinks => Moment::Sip,
            Bit::Goals => Moment::Proud,
            Bit::AllDone => Moment::AllDone,
            Bit::Rounds => Moment::Break,
            Bit::LowBattery => Moment::Worried,
            Bit::Stays => Moment::Curious,
            Bit::WakesUp => Moment::WakeUp,
            Bit::Dizzy => Moment::Dizzy,
            Bit::Camera => Moment::OnCamera,
            Bit::Microphone => Moment::OnMic,
            _ => return None,
        })
    }
}

/// Las que el usuario apagó una a una. En el archivo, sus nombres: así una
/// versión que no conozca alguna se queda con las demás.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "serde_json::Value", into = "Vec<Bit>")]
pub struct Skips(u64);

impl From<serde_json::Value> for Skips {
    fn from(v: serde_json::Value) -> Self {
        let mut skips = Skips::default();
        for name in v.as_array().into_iter().flatten() {
            if let Ok(b) = serde_json::from_value(name.clone()) {
                skips.set(b, true);
            }
        }
        skips
    }
}

impl From<Skips> for Vec<Bit> {
    fn from(s: Skips) -> Self {
        Bit::ALL.into_iter().filter(|b| s.has(*b)).collect()
    }
}

impl Skips {
    fn has(self, b: Bit) -> bool {
        self.0 & (1 << b as u64) != 0
    }

    fn set(&mut self, b: Bit, on: bool) {
        if on {
            self.0 |= 1 << b as u64;
        } else {
            self.0 &= !(1 << b as u64);
        }
    }
}

/// Cada cosa, encendida o no. En un archivo a medias, lo que falta es como en
/// la Normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Antics {
    /// Bebe con el usuario, y celebra lo que acaba él o un ayudante de IA.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub celebrates: bool,
    /// La batería: se preocupa, y se alivia con el cargador.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub worries: bool,
    /// Hace su escena en los avisos: descargas, red, auriculares, agua.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub notices: bool,
    /// Al volver el usuario, saluda y se queda un momento.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub lingers: bool,
    /// Se deja acariciar con un clic.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub petted: bool,
    /// Se mece cuando empieza la música.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub music: bool,
    /// Contesta a las teclas y a los atajos: Bloq Mayús, Bloq Num, el modo
    /// avión, el brillo, el volumen, el micrófono, "No molestar" y el Pomodoro.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub keys: bool,
    /// Se entera de que un programa empieza a usar la cámara o el micrófono.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub calls: bool,
    /// Lo que no hace aunque su grupo esté encendido.
    pub skips: Skips,
}

impl Default for Antics {
    fn default() -> Self {
        MascotMood::Normal.into()
    }
}

impl From<MascotMood> for Antics {
    fn from(mood: MascotMood) -> Self {
        let normal = mood != MascotMood::Quiet;
        let playful = mood == MascotMood::Playful;
        Self {
            celebrates: normal,
            worries: normal,
            notices: normal,
            lingers: normal,
            petted: normal,
            music: playful,
            keys: playful,
            calls: playful,
            skips: Skips::default(),
        }
    }
}

impl Antics {
    /// Si el grupo está encendido.
    pub fn on(&self, g: Group) -> bool {
        match g {
            Group::Celebrates => self.celebrates,
            Group::Worries => self.worries,
            Group::Notices => self.notices,
            Group::Lingers => self.lingers,
            Group::Petted => self.petted,
            Group::Music => self.music,
            Group::Keys => self.keys,
            Group::Calls => self.calls,
            Group::Helpers => true,
        }
    }

    /// Enciende o apaga el grupo. Al apagarlo se olvida lo que se quitó suelto:
    /// al volver a encenderlo, lo hace todo.
    pub fn set_group(&mut self, g: Group, on: bool) {
        match g {
            Group::Celebrates => self.celebrates = on,
            Group::Worries => self.worries = on,
            Group::Notices => self.notices = on,
            Group::Lingers => self.lingers = on,
            Group::Petted => self.petted = on,
            Group::Music => self.music = on,
            Group::Keys => self.keys = on,
            Group::Calls => self.calls = on,
            Group::Helpers => {}
        }
        if !on {
            Bit::of(g).for_each(|b| self.skips.set(b, false));
        }
    }

    pub fn does(&self, b: Bit) -> bool {
        self.on(b.group()) && !self.skips.has(b)
    }

    /// Enciende o apaga una cosa suelta. Sin la última, el grupo se apaga: un
    /// interruptor encendido que no hace nada engaña. El de las caricias no,
    /// que marearse es solo una parte.
    pub fn set_bit(&mut self, b: Bit, on: bool) {
        let g = b.group();
        self.skips.set(b, !on);
        if !matches!(g, Group::Petted | Group::Helpers) && !Bit::of(g).any(|b| self.does(b)) {
            self.set_group(g, false);
        }
    }

    /// Cuántas cosas hace, de cuántas. La música y las caricias cuentan por sí
    /// mismas; las demás, una a una.
    pub fn count(&self) -> (usize, usize) {
        let whole = [self.music, self.petted];
        let bits = Bit::ALL.into_iter().filter(|b| self.does(*b)).count();
        let n = whole.iter().filter(|on| **on).count() + bits;
        (n, Bit::ALL.len() + whole.len())
    }

    /// Si hace algo mientras se usa el PC, aparte de los ayudantes de IA.
    pub fn any(&self) -> bool {
        Self::GROUPS.into_iter().any(|g| self.on(g))
    }

    const GROUPS: [Group; 8] = [
        Group::Celebrates,
        Group::Worries,
        Group::Notices,
        Group::Lingers,
        Group::Petted,
        Group::Music,
        Group::Keys,
        Group::Calls,
    ];

    /// Una muestra de lo que se acaba de encender, si era una cosa sola y se
    /// puede ver sin más.
    pub fn sample(&self, old: &Antics) -> Option<Moment> {
        let mut changed = Self::GROUPS.into_iter().filter(|g| self.on(*g) != old.on(*g));
        match (changed.next(), changed.next()) {
            (Some(g), None) if self.on(g) => match g {
                Group::Petted => Some(Moment::Petted),
                Group::Music => Some(Moment::Music),
                _ => Bit::of(g).find_map(Bit::moment),
            },
            (None, _) => {
                let mut new = Bit::ALL.into_iter().filter(|b| self.does(*b) && !old.does(*b));
                match (new.next(), new.next()) {
                    (Some(b), None) => b.moment(),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// El carácter que hace justo esto, si hay uno.
    pub fn mood(&self) -> Option<MascotMood> {
        [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful]
            .into_iter()
            .find(|m| Antics::from(*m) == *self)
    }
}

impl Settings {
    /// Lo que hace la mascota: lo elegido cosa por cosa o, si no, lo de su
    /// carácter.
    pub fn antics(&self) -> Antics {
        self.mascot_own.unwrap_or(self.mascot_mood.into())
    }

    /// Lo que coincide con un carácter vuelve a ser ese carácter.
    pub fn set_antics(&mut self, a: Antics) {
        match a.mood() {
            Some(m) => (self.mascot_mood, self.mascot_own) = (m, None),
            None => self.mascot_own = Some(a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_is_a_set_of_switches_and_the_same_switches_are_that_character() {
        for m in [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful] {
            assert_eq!(Antics::from(m).mood(), Some(m));
        }
        assert_eq!(Antics::from(MascotMood::Quiet).count(), (3, 36), "los ayudantes, siempre");
        assert_eq!(Antics::from(MascotMood::Normal).count(), (23, 36));
        assert_eq!(Antics::from(MascotMood::Playful).count(), (36, 36));
        assert!(!Antics::from(MascotMood::Quiet).any() && Antics::from(MascotMood::Normal).any());
    }

    #[test]
    fn one_thing_goes_without_the_rest_of_its_group() {
        let mut a = Antics::from(MascotMood::Playful);
        a.set_bit(Bit::Loud, false);
        assert!(a.keys && !a.does(Bit::Loud) && a.does(Bit::Mute));
        assert_eq!(a.mood(), None, "ya es a su gusto");
        a.set_bit(Bit::Loud, true);
        assert_eq!(a.mood(), Some(MascotMood::Playful));
        // Sin ninguna, el grupo se apaga; al encenderlo vuelven todas.
        a.set_bit(Bit::Camera, false);
        a.set_bit(Bit::Microphone, false);
        assert!(!a.calls);
        a.set_group(Group::Calls, true);
        assert!(a.does(Bit::Camera) && a.does(Bit::Microphone));
        a.set_bit(Bit::Dizzy, false);
        assert!(a.petted, "se deja acariciar sin marearse");
        a.set_bit(Bit::HelperFails, false);
        assert!(!a.does(Bit::HelperFails) && a.does(Bit::HelperDone));
    }

    #[test]
    fn what_was_switched_off_is_kept_by_name() {
        assert_eq!(Bit::ALL.map(|b| b as usize), std::array::from_fn::<_, 34, _>(|i| i));
        let mut a = Antics::from(MascotMood::Playful);
        a.set_bit(Bit::Dnd, false);
        a.set_bit(Bit::Snips, false);
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains(r#""skips":["Snips","Dnd"]"#), "{json}");
        assert_eq!(serde_json::from_str::<Antics>(&json).unwrap(), a);
        let a: Antics = serde_json::from_str(r#"{"keys":true,"skips":["Later",3,"Dnd"]}"#).unwrap();
        assert!(!a.does(Bit::Dnd) && a.does(Bit::Loud), "la que no conoce no estorba");
        let a: Antics = serde_json::from_str(r#"{"keys":true,"skips":"?"}"#).unwrap();
        assert!(a.does(Bit::Dnd));
    }

    #[test]
    fn one_switch_makes_it_your_own_and_back_again() {
        let mut s = Settings {
            mascot_mood: MascotMood::Playful,
            ..Settings::default()
        };
        let mut a = s.antics();
        a.music = false;
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.antics()), (Some(a), a));
        a.music = true;
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.mascot_mood), (None, MascotMood::Playful));
        a = MascotMood::Normal.into();
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.mascot_mood), (None, MascotMood::Normal));
    }

    #[test]
    fn what_is_switched_on_shows_itself() {
        let (quiet, normal) = (Antics::from(MascotMood::Quiet), Antics::from(MascotMood::Normal));
        let music = Antics { music: true, ..normal };
        assert_eq!(music.sample(&normal), Some(Moment::Music));
        assert_eq!(normal.sample(&music), None, "apagar no enseña nada");
        assert_eq!(normal.sample(&quiet), None, "un carácter entero saluda");
        let mut less = normal;
        less.set_bit(Bit::AllDone, false);
        assert_eq!(normal.sample(&less), Some(Moment::AllDone));
        assert_eq!(less.sample(&normal), None);
    }

    #[test]
    fn an_older_file_keeps_its_character() {
        let s: Settings = serde_json::from_str(r#"{"mascot_mood":"Playful"}"#).unwrap();
        assert_eq!((s.mascot_own, s.antics()), (None, MascotMood::Playful.into()));
        let s: Settings = serde_json::from_str(r#"{"mascot_own":{"petted":false,"keys":"?"}}"#).unwrap();
        let want = Antics {
            petted: false,
            ..Antics::default()
        };
        assert_eq!(s.antics(), want);
        let s: Settings = serde_json::from_str(r#"{"mascot_mood":"Quiet","mascot_own":7}"#).unwrap();
        assert_eq!(s.antics(), MascotMood::Quiet.into());
    }
}
