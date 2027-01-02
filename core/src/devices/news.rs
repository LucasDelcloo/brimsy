//! Qué aparato recién conectado es noticia: el que no estaba, y no el que se
//! cayó un momento y volvió (un ratón que cambia de canal, una pila floja).

use super::DeviceId;
use std::collections::HashMap;

/// Fuera menos de esto, uno que vuelve no es noticia.
pub const AWAY_S: f64 = 60.0;

/// Los mandos llegan por dos caminos con ids distintos (Bluetooth y el de
/// Xbox): dentro de esto es el mismo. Lo mismo vale para el que se calló por
/// venir antes por el otro camino.
const PAD_TWICE_S: f64 = 15.0;

#[derive(Default)]
pub struct GearWatch {
    /// `None`: está. `Some`: cuándo se fue.
    seen: HashMap<DeviceId, Option<f64>>,
    pad_at: Option<f64>,
    /// Noticia que se calló por no venir de Bluetooth, y cuándo.
    passed: Option<(DeviceId, f64)>,
}

impl GearWatch {
    /// true = es noticia. `calm`: al arrancar o al volver de suspensión, cuando
    /// lo que aparece ya estaba. `always`: el sonido, que se saca de su caja a
    /// propósito.
    pub fn came(&mut self, id: &DeviceId, now_s: f64, calm: bool, always: bool) -> bool {
        match self.seen.insert(id.clone(), None) {
            Some(None) => false,
            Some(Some(left)) if !always && now_s - left < AWAY_S => false,
            _ => !calm,
        }
    }

    /// Uno que se va estaba, aunque nadie lo dijera: los de Bluetooth que ya
    /// estaban al arrancar no se anuncian.
    pub fn left(&mut self, id: &DeviceId, now_s: f64) {
        self.seen.entry(id.clone()).or_default().get_or_insert(now_s);
    }

    /// Era noticia, pero el usuario solo quiere las de Bluetooth y esta no lo
    /// parecía.
    pub fn pass(&mut self, id: &DeviceId, now_s: f64) {
        self.passed = Some((id.clone(), now_s));
    }

    /// Bluetooth dice ahora que está: `true` si se acababa de callar.
    pub fn was_passed(&mut self, id: &DeviceId, now_s: f64) -> bool {
        self.passed
            .take_if(|(p, _)| p == id)
            .is_some_and(|(_, at)| now_s - at < PAD_TWICE_S)
    }

    /// Un mando es noticia: `false` si se acaba de decir por el otro camino.
    pub fn pad(&mut self, now_s: f64) -> bool {
        let told = self.pad_at.is_some_and(|t| now_s - t < PAD_TWICE_S);
        self.pad_at = Some(now_s);
        !told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> DeviceId {
        DeviceId(s.into())
    }

    #[test]
    fn a_new_one_is_told_once() {
        let mut w = GearWatch::default();
        assert!(w.came(&id("a"), 0.0, false, false));
        assert!(!w.came(&id("a"), 5.0, false, false), "sigue ahí");
        assert!(w.came(&id("b"), 5.0, false, false));
    }

    #[test]
    fn a_short_drop_is_not_news() {
        let mut w = GearWatch::default();
        w.came(&id("a"), 0.0, false, false);
        w.left(&id("a"), 10.0);
        w.left(&id("a"), 50.0);
        assert!(w.came(&id("a"), 10.0 + AWAY_S, false, false), "cuenta desde que se fue");
        w.left(&id("a"), 100.0);
        assert!(!w.came(&id("a"), 102.0, false, false));
        w.left(&id("a"), 103.0);
        assert!(w.came(&id("a"), 105.0, false, true), "el sonido, siempre");
    }

    #[test]
    fn what_was_there_already_is_silent() {
        let mut w = GearWatch::default();
        assert!(!w.came(&id("a"), 1.0, true, false));
        assert!(!w.came(&id("a"), 100.0, false, false), "ya estaba");
        w.left(&id("b"), 3.0);
        assert!(!w.came(&id("b"), 4.0, false, false), "estaba sin que nadie lo dijera");
    }

    #[test]
    fn what_was_passed_over_can_still_come_by_bluetooth() {
        let mut w = GearWatch::default();
        assert!(w.came(&id("a"), 1.0, false, false));
        w.pass(&id("a"), 1.0);
        assert!(!w.was_passed(&id("b"), 2.0));
        assert!(w.was_passed(&id("a"), 2.0));
        assert!(!w.was_passed(&id("a"), 3.0), "una vez");
        w.pass(&id("a"), 10.0);
        assert!(!w.was_passed(&id("a"), 100.0), "de hace rato");
    }

    #[test]
    fn a_pad_on_two_roads_is_told_once() {
        let mut w = GearWatch::default();
        assert!(w.pad(10.0));
        assert!(!w.pad(12.0));
        assert!(w.pad(100.0));
    }
}
