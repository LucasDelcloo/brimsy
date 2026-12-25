//! Cuándo se pregunta a los dispositivos (spec 5.3).

/// La ronda de fondo, si algún dispositivo necesita pregunta.
pub const POLL_EVERY_S: f64 = 300.0;
/// Al abrir el notch, una lectura más vieja que esto pide ronda.
pub const STALE_AFTER_S: f64 = 60.0;
/// Tras un aviso de Windows o de un dispositivo, lo que se espera a los demás.
pub const SETTLE_S: f64 = 1.0;
/// El plazo de cada consulta a un dispositivo.
pub const QUERY_TIMEOUT_MS: u32 = 500;

pub fn stale(last_round_s: Option<f64>, now_s: f64) -> bool {
    last_round_s.is_none_or(|t| now_s - t > STALE_AFTER_S)
}

/// Cuándo toca la próxima ronda de fondo; `None` si nada necesita pregunta.
pub fn next_round(last_round_s: Option<f64>, now_s: f64, any_polled: bool) -> Option<f64> {
    if !any_polled {
        return None;
    }
    Some(last_round_s.map_or(now_s, |t| t + POLL_EVERY_S))
}

/// Cuándo se atiende a un dispositivo que se despierta o cambia de nivel por
/// su cuenta: enseguida (`SETTLE_S`, por si vienen varios), pero nunca antes de
/// que la última ronda sea vieja.
pub fn wake_round(last_round_s: Option<f64>, now_s: f64) -> f64 {
    let soon = now_s + SETTLE_S;
    last_round_s.map_or(soon, |t| soon.max(t + STALE_AFTER_S))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_after_60s() {
        assert!(stale(None, 5.0));
        assert!(stale(Some(0.0), 61.0));
        assert!(!stale(Some(0.0), 59.0));
    }

    #[test]
    fn a_device_that_wakes_up_does_not_quicken_the_pace() {
        assert_eq!(wake_round(None, 5.0), 6.0);
        assert_eq!(wake_round(Some(0.0), 100.0), 101.0);
        assert_eq!(wake_round(Some(90.0), 100.0), 150.0);
    }

    #[test]
    fn next_round_every_300s_only_when_polled() {
        assert_eq!(next_round(Some(10.0), 20.0, true), Some(310.0));
        assert_eq!(next_round(None, 20.0, true), Some(20.0));
        assert_eq!(next_round(Some(10.0), 20.0, false), None);
    }
}
