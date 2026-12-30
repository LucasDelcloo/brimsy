//! Los atajos de teclado que valen desde cualquier programa: qué se puede
//! pedir, con qué teclas, y cómo se guardan. De serie no hay ninguno.

use crate::settings::PAGE_KEYS;
use crate::t;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Los modificadores, con los valores de `RegisterHotKey`.
pub const ALT: u8 = 1;
pub const CTRL: u8 = 2;
pub const SHIFT: u8 = 4;
pub const WIN: u8 = 8;

/// Lo que hace un atajo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Abre el notch donde estaba; abierto, lo cierra.
    Open,
    Close,
    Settings,
    /// Lo abre en esa página (su índice en [`PAGE_KEYS`]); ya en ella, lo cierra.
    Page(u8),
    Planner,
    /// En Tareas, con el campo listo para escribir.
    NewTask,
    /// Enciende o apaga "No molestar".
    Dnd,
    /// Arranca o pausa el temporizador.
    Timer,
    /// Apunta un trago.
    Drink,
    /// Fija el notch apartado, o lo suelta.
    Aside,
    /// Enciende o apaga el modo minimalista.
    Minimal,
    /// Calla el micrófono, o deja de hacerlo.
    Mic,
    /// Le da al corazón de la canción que suena (Spotify).
    Like,
}

impl Action {
    pub const ALL: [Action; 12 + PAGE_KEYS.len()] = [
        Action::Open,
        Action::Close,
        Action::Settings,
        Action::Page(0),
        Action::Page(1),
        Action::Page(2),
        Action::Page(3),
        Action::Page(4),
        Action::Page(5),
        Action::Page(6),
        Action::Page(7),
        Action::Planner,
        Action::NewTask,
        Action::Dnd,
        Action::Timer,
        Action::Drink,
        Action::Aside,
        Action::Minimal,
        Action::Mic,
        Action::Like,
    ];

    /// Su puesto en [`Action::ALL`]: el número con que lo conoce Windows.
    pub fn index(self) -> usize {
        Action::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    /// Con qué nombre se guarda.
    fn key(self) -> String {
        match self {
            Action::Open => "open".into(),
            Action::Close => "close".into(),
            Action::Settings => "settings".into(),
            Action::Page(i) => format!("page.{}", PAGE_KEYS[i as usize]),
            Action::Planner => "planner".into(),
            Action::NewTask => "new_task".into(),
            Action::Dnd => "dnd".into(),
            Action::Timer => "timer".into(),
            Action::Drink => "drink".into(),
            Action::Aside => "aside".into(),
            Action::Minimal => "minimal".into(),
            Action::Mic => "mic".into(),
            Action::Like => "like".into(),
        }
    }
}

/// Unas teclas pulsadas a la vez: los modificadores y una más (`VK_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub mods: u8,
    pub vk: u8,
}

/// Las teclas con nombre, aparte de letras, números, F1 a F24 y el teclado
/// numérico. Las de signos no valen: cambian de sitio con cada distribución.
const NAMED: [(u8, &str); 15] = [
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x6A, "Num*"),
    (0x6B, "NumPlus"),
    (0x6D, "Num-"),
    (0x6F, "Num/"),
];

const MODS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (WIN, "Win")];

fn is_function(vk: u8) -> bool {
    (0x70..=0x87).contains(&vk)
}

/// Cómo se guarda una tecla, o `None` si no vale para un atajo.
fn key_name(vk: u8) -> Option<String> {
    Some(match vk {
        b'0'..=b'9' | b'A'..=b'Z' => (vk as char).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        _ if is_function(vk) => format!("F{}", vk - 0x6F),
        _ => NAMED.iter().find(|(k, _)| *k == vk)?.1.to_string(),
    })
}

impl Chord {
    /// Si la tecla vale para un atajo, sea cual sea lo que la acompañe.
    pub fn known(vk: u8) -> bool {
        key_name(vk).is_some()
    }

    /// Si no le quita nada a los demás programas: dos modificadores (con uno
    /// solo, Ctrl+C dejaría de copiar), o uno con una tecla de función. Alt+F4
    /// sigue cerrando ventanas.
    pub fn valid(self) -> bool {
        let need = if is_function(self.vk) { 1 } else { 2 };
        Chord::known(self.vk) && (self.mods, self.vk) != (ALT, 0x73) && (self.mods & 0xF).count_ones() >= need
    }

    /// Como se guarda: "Ctrl+Alt+N".
    fn save(self) -> String {
        let mods = MODS.iter().filter(|(m, _)| self.mods & m != 0).map(|(_, n)| n.to_string());
        mods.chain(key_name(self.vk)).collect::<Vec<_>>().join("+")
    }

    fn parse(text: &str) -> Option<Chord> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = parts.pop()?;
        let vk = (1..=0x87).find(|vk| key_name(*vk).is_some_and(|n| n.eq_ignore_ascii_case(key)))?;
        let mut mods = 0;
        for p in parts {
            mods |= MODS.iter().find(|(_, n)| n.eq_ignore_ascii_case(p))?.0;
        }
        Some(Chord { mods, vk }).filter(|c| c.valid())
    }

    /// Los nombres de sus teclas, para enseñarlas una a una.
    pub fn caps(self) -> Vec<String> {
        let name = |m: u8| match m {
            CTRL => "Ctrl",
            ALT => "Alt",
            SHIFT => t!("Mayús", "Shift"),
            _ => "Win",
        };
        let mods = MODS.iter().filter(|(m, _)| self.mods & m != 0).map(|(m, _)| name(*m).to_string());
        let key = match self.vk {
            0x20 => t!("Espacio", "Space").to_string(),
            0x21 => t!("RePág", "PgUp").to_string(),
            0x22 => t!("AvPág", "PgDn").to_string(),
            0x23 => t!("Fin", "End").to_string(),
            0x24 => t!("Inicio", "Home").to_string(),
            0x25 => "\u{2190}".into(),
            0x26 => "\u{2191}".into(),
            0x27 => "\u{2192}".into(),
            0x28 => "\u{2193}".into(),
            0x2D => t!("Insert", "Ins").to_string(),
            0x2E => t!("Supr", "Del").to_string(),
            0x6B => "Num+".into(),
            vk => key_name(vk).unwrap_or_default(),
        };
        mods.chain([key]).collect()
    }
}

/// Los atajos puestos. Cada uno hace una sola cosa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcuts(Vec<(Action, Chord)>);

impl Shortcuts {
    pub fn get(&self, a: Action) -> Option<Chord> {
        self.0.iter().find(|(b, _)| *b == a).map(|(_, c)| *c)
    }

    /// Pone (o quita) el de `a`. Si esas teclas hacían otra cosa, dejan de
    /// hacerla.
    pub fn set(&mut self, a: Action, chord: Option<Chord>) {
        self.0.retain(|(b, c)| *b != a && Some(*c) != chord);
        if let Some(c) = chord.filter(|c| c.valid()) {
            self.0.push((a, c));
            self.0.sort_by_key(|(a, _)| a.index());
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (Action, Chord)> + '_ {
        self.0.iter().copied()
    }
}

impl Serialize for Shortcuts {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(a, c)| (a.key(), c.save())))
    }
}

/// Lo que no se entiende se deja fuera, y lo demás se queda.
impl<'de> Deserialize<'de> for Shortcuts {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        let mut out = Shortcuts::default();
        for a in Action::ALL {
            let chord = v.get(a.key()).and_then(|c| c.as_str()).and_then(Chord::parse);
            if chord.is_some_and(|c| out.iter().all(|(_, d)| d != c)) {
                out.set(a, chord);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: Chord = Chord {
        mods: CTRL | ALT,
        vk: b'N',
    };

    #[test]
    fn every_action_has_its_own_name_and_place() {
        for (i, a) in Action::ALL.iter().enumerate() {
            assert_eq!(a.index(), i);
            assert!(Action::ALL[i + 1..].iter().all(|b| b.key() != a.key()), "{a:?}");
        }
        let pages = Action::ALL.iter().filter(|a| matches!(a, Action::Page(_))).count();
        assert_eq!(pages, PAGE_KEYS.len());
    }

    #[test]
    fn they_are_saved_as_words_and_come_back() {
        let mut s = Shortcuts::default();
        s.set(
            Action::Page(2),
            Some(Chord {
                mods: WIN | SHIFT,
                vk: 0x72,
            }),
        );
        s.set(Action::Open, Some(N));
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, r#"{"open":"Ctrl+Alt+N","page.water":"Shift+Win+F3"}"#);
        assert_eq!(serde_json::from_str::<Shortcuts>(&json).unwrap(), s);
        for vk in (1..=0x87).filter(|vk| Chord::known(*vk)) {
            let c = Chord { mods: CTRL | SHIFT, vk };
            assert_eq!(Chord::parse(&c.save()), Some(c), "{}", c.save());
        }
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let read = |j: &str| serde_json::from_str::<Shortcuts>(j).unwrap();
        assert_eq!(read("7"), Shortcuts::default());
        let s = read(r#"{"open":"Ctrl+C","close":"Ctrl+Alt+?","dnd":"Hyper+Alt+D","timer":3,"drink":"ctrl+alt+w","fly":"Ctrl+Alt+F"}"#);
        assert_eq!(s.iter().map(|(a, _)| a).collect::<Vec<_>>(), [Action::Drink]);
        // Las mismas teclas dos veces: se quedan con la primera.
        let s = read(r#"{"open":"Ctrl+Alt+N","dnd":"Ctrl+Alt+N"}"#);
        assert_eq!((s.get(Action::Open), s.get(Action::Dnd)), (Some(N), None));
    }

    #[test]
    fn one_modifier_is_only_enough_for_a_function_key() {
        assert!(!Chord { mods: CTRL, vk: b'C' }.valid());
        assert!(Chord { mods: CTRL, vk: 0x75 }.valid());
        assert!(!Chord { mods: 0, vk: 0x74 }.valid(), "F5 es de todos");
        assert!(!Chord { mods: ALT, vk: 0x73 }.valid(), "Alt+F4 cierra ventanas");
        assert!(
            !Chord {
                mods: CTRL | ALT,
                vk: 0xBA
            }
            .valid(),
            "un signo cambia de sitio"
        );
    }

    #[test]
    fn the_same_keys_move_to_the_new_action() {
        let mut s = Shortcuts::default();
        s.set(Action::Open, Some(N));
        s.set(Action::Dnd, Some(N));
        assert_eq!((s.get(Action::Open), s.get(Action::Dnd)), (None, Some(N)));
        s.set(Action::Dnd, None);
        assert_eq!(s, Shortcuts::default());
    }

    #[test]
    fn the_keys_are_shown_in_the_language_of_the_window() {
        let _en = crate::i18n::scoped(crate::i18n::Lang::En);
        let c = Chord {
            mods: CTRL | SHIFT,
            vk: 0x25,
        };
        assert_eq!(c.caps(), ["Ctrl", "Shift", "\u{2190}"]);
    }
}
