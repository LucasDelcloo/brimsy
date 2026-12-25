//! El "No molestar" de Windows mientras el notch enseña los avisos: se pone, y
//! al irse queda como el usuario lo tenía. Cómo estaba se apunta en un archivo,
//! para devolverlo también si Brimsy se cayó.

/// Cómo estaba antes de que Brimsy callara a Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    Off,
    On,
}

impl Before {
    pub fn word(self) -> &'static str {
        match self {
            Before::Off => "off",
            Before::On => "on",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Before::Off, Before::On].into_iter().find(|b| b.word() == text.trim())
    }
}

/// Al callar a Windows: lo que queda apuntado, y si hay que ponerlo.
///
/// Con `note` y puesto, lo puso Brimsy en otra vida: vale lo de entonces. Si
/// alguien lo quitó entretanto, quien lo pone ahora es Brimsy.
pub fn hold(note: Option<Before>, now: Option<bool>) -> (Before, bool) {
    match now {
        Some(true) => (note.unwrap_or(Before::On), false),
        _ => (Before::Off, true),
    }
}

/// Si al irse hay que quitarlo: solo si lo puso Brimsy. Nunca se pone.
pub fn gives_back(note: Option<Before>) -> bool {
    note == Some(Before::Off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_had_on_stays_on() {
        let (note, set) = hold(None, Some(true));
        assert_eq!((note, set, gives_back(Some(note))), (Before::On, false, false));
    }

    #[test]
    fn what_brimsy_put_on_goes_off() {
        for now in [Some(false), None] {
            let (note, set) = hold(None, now);
            assert_eq!((note, set, gives_back(Some(note))), (Before::Off, true, true));
        }
    }

    #[test]
    fn after_a_crash_it_still_knows_who_put_it_on() {
        assert_eq!(hold(Some(Before::Off), Some(true)), (Before::Off, false));
        assert_eq!(hold(Some(Before::On), Some(true)), (Before::On, false));
        // El usuario lo quitó mientras Brimsy no estaba.
        assert_eq!(hold(Some(Before::On), Some(false)), (Before::Off, true));
    }

    #[test]
    fn without_a_note_nothing_is_touched() {
        assert!(!gives_back(None));
        assert_eq!(Before::parse("off\r\n"), Some(Before::Off));
        assert_eq!(Before::parse("on"), Some(Before::On));
        assert_eq!(Before::parse(""), None);
    }
}
