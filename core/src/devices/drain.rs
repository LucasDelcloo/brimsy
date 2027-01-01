//! Lo que dura la batería de cada dispositivo, medido aquí: cuántas horas de
//! uso cuesta cada punto. Solo cuenta despierto, y de una bajada a la
//! siguiente: lo que llevaba gastado del primer punto no se sabe.

use super::{Device, DeviceId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Lo que hay que haber medido para decir algo: puntos y segundos.
const MIN_LOST: f64 = 3.0;
const MIN_USED_S: f64 = 3600.0;
/// Con más puntos que estos, lo viejo pesa la mitad: las pilas envejecen.
const KEEP_LOST: f64 = 30.0;
/// Subir esto es que se cargó; menos, que la lectura baila.
const CHARGED: u8 = 3;
/// Más deprisa que esto (puntos por hora) no se gasta: se corrigió la lectura.
const TOO_FAST: f64 = 60.0;
/// De cuántos dispositivos se guarda.
const KEEP: usize = 64;

/// Lo aprendido de un dispositivo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Learned {
    used_s: f64,
    lost: f64,
}

/// La bajada en curso.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    level: u8,
    at_s: f64,
    awake: bool,
    used_s: f64,
    /// Ya bajó una vez: desde ahí se mide.
    measuring: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drain {
    learned: BTreeMap<String, Learned>,
    #[serde(skip)]
    runs: BTreeMap<String, Run>,
}

impl Drain {
    /// Una lectura de `d`. true si se aprendió algo que guardar.
    pub fn see(&mut self, d: &Device, now_s: f64) -> bool {
        let Some(b) = d.battery else { return false };
        let new = Run {
            level: b.percent,
            at_s: now_s,
            awake: !d.asleep,
            used_s: 0.0,
            measuring: false,
        };
        let Some(run) = self.runs.get_mut(&d.id.0) else {
            self.runs.insert(d.id.0.clone(), new);
            return false;
        };
        if b.charging == Some(true) || b.percent >= run.level.saturating_add(CHARGED) {
            *run = new;
            return false;
        }
        if run.awake {
            run.used_s += (now_s - run.at_s).max(0.0);
        }
        (run.at_s, run.awake) = (now_s, !d.asleep);
        if b.percent >= run.level {
            return false;
        }
        let lost = f64::from(run.level - b.percent);
        let used_s = std::mem::take(&mut run.used_s);
        run.level = b.percent;
        if !std::mem::replace(&mut run.measuring, true) || lost * 3600.0 > TOO_FAST * used_s {
            return false;
        }
        if self.learned.len() >= KEEP && !self.learned.contains_key(&d.id.0) {
            self.learned.pop_first();
        }
        let l = self.learned.entry(d.id.0.clone()).or_default();
        l.used_s += used_s;
        l.lost += lost;
        if l.lost > KEEP_LOST {
            l.used_s /= 2.0;
            l.lost /= 2.0;
        }
        true
    }

    /// Se fue: lo que gaste por ahí no se ve.
    pub fn gone(&mut self, id: &DeviceId) {
        self.runs.remove(&id.0);
    }

    /// El PC durmió, o se dejó de leer: se empieza a medir de nuevo, sin
    /// olvidar lo aprendido.
    pub fn pause(&mut self) {
        self.runs.clear();
    }

    /// Los puntos que gasta por hora de uso, si se ha medido bastante.
    pub fn per_hour(&self, id: &DeviceId) -> Option<f64> {
        let l = self.learned.get(&id.0)?;
        let enough = l.lost >= MIN_LOST && l.used_s >= MIN_USED_S;
        enough.then_some(l.lost * 3600.0 / l.used_s).filter(|r| r.is_finite())
    }

    /// Las horas de uso que le quedan; cargando o dormido no se dice.
    pub fn hours_left(&self, d: &Device) -> Option<f64> {
        let b = d.battery.filter(|b| b.charging != Some(true) && !d.asleep)?;
        Some(f64::from(b.percent) / self.per_hour(&d.id)?)
    }
}

/// Las horas como se dicen: sin más detalle del que se sabe.
pub fn round_hours(h: f64) -> u32 {
    let step = match h {
        h if h < 50.0 => 1.0,
        h if h < 100.0 => 5.0,
        _ => 10.0,
    };
    ((h / step).round() * step) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{Battery, DeviceKind, Source};

    const H: f64 = 3600.0;

    fn dev(percent: u8) -> Device {
        Device {
            id: DeviceId("ctr:g".into()),
            name: "Mouse".into(),
            kind: DeviceKind::Mouse,
            battery: Some(Battery { percent, charging: None }),
            parts: Default::default(),
            asleep: false,
            seen_s: 0.0,
            source: Source::Vendor,
            link: Default::default(),
        }
    }

    /// Baja un punto cada media hora, desde `from` hasta `to`.
    fn run_down(d: &mut Drain, from: u8, to: u8, mut now: f64) -> f64 {
        for p in (to..=from).rev() {
            d.see(&dev(p), now);
            now += H / 2.0;
        }
        now
    }

    #[test]
    fn it_says_nothing_until_it_has_measured_enough() {
        let mut d = Drain::default();
        // La primera bajada solo marca desde dónde se mide.
        run_down(&mut d, 84, 81, 0.0);
        assert_eq!(d.hours_left(&dev(81)), None);
        d.see(&dev(80), 2.0 * H);
        assert_eq!(d.per_hour(&dev(80).id), Some(2.0));
        assert_eq!(d.hours_left(&dev(80)), Some(40.0));
    }

    #[test]
    fn time_asleep_does_not_count() {
        let mut d = Drain::default();
        let now = run_down(&mut d, 84, 80, 0.0) - H / 2.0;
        let mut asleep = dev(80);
        asleep.asleep = true;
        d.see(&asleep, now + H / 4.0);
        assert_eq!(d.hours_left(&asleep), None, "dormido no se dice");
        d.see(&dev(80), now + 12.0 * H);
        d.see(&dev(79), now + 12.25 * H);
        assert_eq!(d.per_hour(&dev(79).id), Some(2.0));
    }

    #[test]
    fn charging_starts_over_but_forgets_nothing() {
        let mut d = Drain::default();
        let now = run_down(&mut d, 84, 80, 0.0);
        let mut plugged = dev(81);
        plugged.battery = Some(Battery {
            percent: 81,
            charging: Some(true),
        });
        d.see(&plugged, now);
        assert_eq!(d.hours_left(&plugged), None);
        d.see(&dev(100), now + H);
        d.see(&dev(99), now + 1.1 * H);
        assert_eq!(d.per_hour(&dev(99).id), Some(2.0), "la primera bajada no mide");
        assert_eq!(d.hours_left(&dev(100)), Some(50.0));
    }

    #[test]
    fn a_reading_that_dances_or_jumps_teaches_nothing() {
        let mut d = Drain::default();
        let now = run_down(&mut d, 84, 80, 0.0) - H / 2.0;
        d.see(&dev(81), now + H / 4.0);
        d.see(&dev(80), now + H / 3.0);
        d.see(&dev(79), now + H / 2.0);
        assert_eq!(d.per_hour(&dev(79).id), Some(2.0), "subir uno no es cargarse");
        assert!(!d.see(&dev(50), now + H / 2.0 + 60.0), "29 puntos en un minuto");
        assert_eq!(d.per_hour(&dev(50).id), Some(2.0));
    }

    #[test]
    fn what_it_did_elsewhere_is_not_measured() {
        let mut d = Drain::default();
        let now = run_down(&mut d, 84, 80, 0.0);
        d.gone(&dev(80).id);
        d.see(&dev(60), now + 48.0 * H);
        d.see(&dev(59), now + 48.1 * H);
        assert_eq!(d.per_hour(&dev(59).id), Some(2.0));
        d.pause();
        assert_eq!(d.per_hour(&dev(59).id), Some(2.0), "lo aprendido se queda");
    }

    #[test]
    fn what_it_learned_survives_a_restart_and_old_days_fade() {
        let mut d = Drain::default();
        run_down(&mut d, 100, 20, 0.0);
        let json = serde_json::to_string(&d).unwrap();
        let back: Drain = serde_json::from_str(&json).unwrap();
        assert_eq!(back.per_hour(&dev(20).id), Some(2.0));
        assert!(d.learned["ctr:g"].lost <= KEEP_LOST);
    }

    #[test]
    fn hours_are_no_more_exact_than_they_are_known() {
        let all = [(0.4, 0), (4.6, 5), (43.2, 43), (67.0, 65), (128.0, 130)];
        for (h, want) in all {
            assert_eq!(round_hours(h), want, "{h}");
        }
    }
}
