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

/// Uno recién conectado por Bluetooth puede tardar unos segundos en decir su
/// batería: se le vuelve a preguntar estas veces, con esto entre medias.
pub const ASK_AGAIN: u32 = 4;
pub const ASK_AGAIN_S: f64 = 8.0;

/// Lo que falta para la próxima ronda por Bluetooth. `any`: alguno dio su
/// batería; `silent`: alguno conectado no; `tries`: lo que queda de
/// [`ASK_AGAIN`].
pub fn next_bluetooth(any: bool, silent: bool, tries: &mut u32) -> Option<f64> {
    if silent && *tries > 0 {
        *tries -= 1;
        return Some(ASK_AGAIN_S);
    }
    *tries = 0;
    any.then_some(POLL_EVERY_S)
}

/// Cuándo se atiende a un dispositivo que se despierta o cambia de nivel por
/// su cuenta: enseguida (`SETTLE_S`, por si vienen varios), pero nunca antes de
/// que la última ronda sea vieja.
pub fn wake_round(last_round_s: Option<f64>, now_s: f64) -> f64 {
    let soon = now_s + SETTLE_S;
    last_round_s.map_or(soon, |t| soon.max(t + STALE_AFTER_S))
}

/// Cada cuánto se mira si llegó o se fue el ratón de un receptor que no lo dice.
/// Si está (`here`), para que no se quede en la lista apagado. Si falta, a menudo
/// tras un cambio (al pasarlo de Bluetooth tarda unos segundos), y luego de vez
/// en cuando. `since_s`: lo que hace del cambio.
pub fn look_again(here: bool, since_s: f64) -> f64 {
    match (here, since_s < 30.0) {
        (true, _) => 10.0,
        (false, true) => 2.0,
        (false, false) => 20.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_receiver_is_asked_often_only_at_first() {
        assert_eq!(look_again(false, 0.0), 2.0);
        assert_eq!(look_again(false, 29.0), 2.0);
        assert_eq!(look_again(false, 600.0), 20.0);
        assert_eq!(look_again(true, 600.0), 10.0);
    }

    #[test]
    fn one_that_just_connected_is_asked_a_few_times_more() {
        let mut tries = ASK_AGAIN;
        for _ in 0..ASK_AGAIN {
            assert_eq!(next_bluetooth(true, true, &mut tries), Some(ASK_AGAIN_S));
        }
        assert_eq!(next_bluetooth(true, true, &mut tries), Some(POLL_EVERY_S));
        assert_eq!(next_bluetooth(false, true, &mut tries), None, "no la dice: basta");
        tries = ASK_AGAIN;
        assert_eq!(next_bluetooth(true, false, &mut tries), Some(POLL_EVERY_S));
        assert_eq!(tries, 0, "ya se sabe");
    }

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
