//! Buscar dispositivos Bluetooth y emparejar uno desde su página: lo que se
//! encuentra, en qué orden, y lo que pregunta Windows por el camino. Quien
//! busca es la app (`services/nearby.rs`).

use crate::devices::DeviceKind;
use crate::panels::Radio;
use serde::Deserialize;
use std::time::Duration;

/// Lo que se queda a la vista el "ya está" antes de volver a la página (s).
pub const DONE_S: f64 = 1.6;

/// Lo que se queda en la lista uno que ya no se oye: más que una vuelta entera
/// (medio minuto y la pausa), para que la siguiente pueda volver a verlo. Con
/// menos, el que se anuncia a ratos entraba y salía en cada una.
pub const LINGER: Duration = Duration::from_secs(45);

/// Si ya se fue, tras ese rato sin oírlo.
pub fn left(quiet: Option<Duration>) -> bool {
    quiet.is_some_and(|q| q >= LINGER)
}

/// Uno que está cerca y se puede emparejar.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Found {
    /// Con lo que Windows lo conoce. No se escribe en el log.
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
}

/// Lo que hay que hacer a mano para que se fíen uno del otro.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Question {
    /// Escribir este código en el dispositivo (un teclado).
    Type(String),
    /// Mirar si el dispositivo enseña el mismo.
    Same(String),
    /// Escribir aquí el del dispositivo.
    Give,
}

/// Lo que se contesta a [`Question::Same`] y a [`Question::Give`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Code(String),
}

/// Lo que se pide desde la página.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Pair(Found),
    Answer(Answer),
    /// Dejar el que se estaba emparejando y volver a la lista.
    Leave,
    Again,
    /// Encender el Bluetooth.
    TurnOn,
}

/// Lo que cuenta quien busca.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum News {
    /// `None`: este PC no tiene Bluetooth.
    Radio(Option<Radio>),
    Searching(bool),
    List(Vec<Found>),
    Ask(Question),
    Paired,
    Failed,
}

/// Por dónde va el que se eligió.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Working,
    Asked(Question),
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nearby {
    /// `None` por fuera: aún no se sabe.
    pub radio: Option<Option<Radio>>,
    pub searching: bool,
    pub list: Vec<Found>,
    /// El que se eligió y desde cuándo está así.
    pub chosen: Option<(Found, Phase, f64)>,
}

impl Default for Nearby {
    /// Recién abierta: se está buscando hasta que se sepa otra cosa.
    fn default() -> Self {
        Self {
            radio: None,
            searching: true,
            list: Vec::new(),
            chosen: None,
        }
    }
}

impl Nearby {
    pub fn take(&mut self, news: News, now: f64) {
        match news {
            News::Radio(r) => self.radio = Some(r),
            News::Searching(on) => self.searching = on,
            News::List(mut all) => {
                // Lo que se sabe que es un ratón o unos cascos, antes que los
                // televisores de los vecinos. Lo demás, como fue llegando.
                all.sort_by_key(|f| f.kind == DeviceKind::Other);
                self.list = all;
            }
            News::Ask(q) => self.phase(Phase::Asked(q), now),
            News::Paired => self.phase(Phase::Done, now),
            News::Failed => self.phase(Phase::Failed, now),
        }
    }

    /// Lo que va a pasar con lo que se acaba de pedir, sin esperar a Windows.
    pub fn expect(&mut self, what: &Do, now: f64) {
        match what {
            Do::Pair(f) => self.chosen = Some((f.clone(), Phase::Working, now)),
            Do::Answer(Answer::No) | Do::Leave => self.chosen = None,
            Do::Answer(_) => self.phase(Phase::Working, now),
            Do::Again => self.searching = true,
            Do::TurnOn => (self.radio, self.searching) = (None, true),
        }
    }

    /// Lo que llega tarde, de uno que ya se dejó, no cuenta.
    fn phase(&mut self, to: Phase, now: f64) {
        if let Some((_, phase, since)) = &mut self.chosen {
            (*phase, *since) = (to, now);
        }
    }

    /// El notch no se cierra al apartar el ratón: hay un código que leer, o
    /// falta poco para saber si se pudo.
    pub fn holds(&self) -> bool {
        matches!(&self.chosen, Some((_, Phase::Working | Phase::Asked(_), _)))
    }

    /// Ya se vio que está: de vuelta a la página.
    pub fn over(&self, now: f64) -> bool {
        matches!(&self.chosen, Some((_, Phase::Done, since)) if now - since >= DONE_S)
    }
}

/// Uno visto por uno de los dos buscadores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub found: Found,
    pub address: Option<String>,
    pub low_energy: bool,
}

/// Los que se enseñan: con nombre, sin los ya emparejados, y una sola vez el
/// que se anuncia por los dos lados (gana el clásico, que es el del sonido, si
/// ya dijo su nombre).
pub fn shown(all: &[Sighting], paired: &[String]) -> Vec<Found> {
    let known = |s: &Sighting| s.address.as_ref().is_some_and(|a| paired.contains(a));
    let named = |s: &Sighting| !s.found.name.trim().is_empty();
    let twin = |s: &Sighting| {
        let same = |o: &Sighting| !o.low_energy && o.address == s.address && named(o);
        s.low_energy && s.address.is_some() && all.iter().any(same)
    };
    let seen = all.iter().filter(|s| named(s) && !known(s) && !twin(s));
    seen.map(|s| s.found.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str, kind: DeviceKind) -> Found {
        Found {
            id: id.into(),
            name: id.to_uppercase(),
            kind,
        }
    }

    fn sighting(id: &str, address: &str, low_energy: bool) -> Sighting {
        Sighting {
            found: found(id, DeviceKind::Other),
            address: (!address.is_empty()).then(|| address.into()),
            low_energy,
        }
    }

    #[test]
    fn what_it_is_comes_first_and_the_rest_keeps_its_order() {
        let mut n = Nearby::default();
        let all = ["tv", "mouse", "car", "buds"];
        let kind = |id| match id {
            "mouse" => DeviceKind::Mouse,
            "buds" => DeviceKind::Headset,
            _ => DeviceKind::Other,
        };
        n.take(News::List(all.map(|id| found(id, kind(id))).to_vec()), 0.0);
        let ids: Vec<&str> = n.list.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["mouse", "buds", "tv", "car"]);
    }

    #[test]
    fn one_device_is_shown_once_and_not_if_it_is_already_here() {
        let mut nameless = sighting("x", "D", true);
        nameless.found.name = " ".into();
        let all = [
            sighting("buds-le", "A", true),
            sighting("buds", "A", false),
            sighting("mine", "B", true),
            sighting("pen", "C", true),
            sighting("lost", "", true),
            nameless,
        ];
        let ids: Vec<String> = shown(&all, &["B".into()]).into_iter().map(|f| f.id).collect();
        assert_eq!(ids, ["buds", "pen", "lost"]);
    }

    #[test]
    fn a_nameless_half_does_not_hide_the_named_one() {
        let mut classic = sighting("pods", "A", false);
        classic.found.name = String::new();
        let all = [classic, sighting("pods-le", "A", true)];
        let ids: Vec<String> = shown(&all, &[]).into_iter().map(|f| f.id).collect();
        assert_eq!(ids, ["pods-le"]);
    }

    #[test]
    fn one_that_falls_silent_for_a_moment_keeps_its_place() {
        assert!(!left(None) && !left(Some(Duration::from_secs(35))));
        assert!(left(Some(LINGER)));
    }

    #[test]
    fn pairing_goes_from_a_click_to_done() {
        let mut n = Nearby::default();
        n.expect(&Do::Pair(found("keys", DeviceKind::Keyboard)), 1.0);
        assert!(n.holds());
        n.take(News::Ask(Question::Same("123456".into())), 2.0);
        assert!(n.holds() && !n.over(99.0));
        n.expect(&Do::Answer(Answer::Yes), 3.0);
        assert!(matches!(&n.chosen, Some((_, Phase::Working, _))));
        n.take(News::Paired, 4.0);
        assert!(!n.holds() && !n.over(4.5) && n.over(4.01 + DONE_S));
    }

    #[test]
    fn what_comes_late_does_not_bring_it_back() {
        let mut n = Nearby::default();
        n.expect(&Do::Pair(found("keys", DeviceKind::Keyboard)), 1.0);
        n.expect(&Do::Leave, 2.0);
        n.take(News::Failed, 3.0);
        assert_eq!(n.chosen, None);
        n.expect(&Do::Pair(found("pad", DeviceKind::Gamepad)), 4.0);
        n.expect(&Do::Answer(Answer::No), 5.0);
        assert!(n.chosen.is_none() && !n.holds());
    }
}
