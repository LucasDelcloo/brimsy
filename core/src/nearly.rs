//! Lo que se está llenando de un ayudante de IA: su conversación, o un límite de
//! su plan. Se dice una vez, a tiempo para hacer algo. Lo ya dicho se guarda, así
//! que reiniciar Brimsy no lo repite.

use crate::agent::hash;
use crate::agent_hooks::Helper;
use crate::todo::lenient;
use crate::usage::{Context, Limit};
use serde::{Deserialize, Serialize};

/// Desde cuánto se avisa de una conversación, y por debajo de cuánto se
/// olvida: al resumirse baja mucho, y si solo oscila no se repite.
const CONTEXT_HIGH: f32 = 0.85;
const CONTEXT_LOW: f32 = 0.60;
/// Desde cuánto se avisa de un límite.
const LIMIT_HIGH: f32 = 0.90;
/// Una cifra de hace más que esto (s) puede no ser ya verdad.
const FRESH_S: i64 = 15 * 60;
/// El mismo límite puede decir que vuelve a cero unos segundos antes o después.
const SLACK_S: i64 = 60;
/// Las conversaciones que se recuerdan.
const SESSIONS: usize = 64;

/// De lo que ya se avisó. Ni nombres ni textos: de una sesión, solo su número.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    #[serde(deserialize_with = "lenient")]
    sessions: Vec<u64>,
    /// De quién, de cuántos minutos y cuándo vuelve a cero.
    #[serde(deserialize_with = "lenient")]
    limits: Vec<(u64, u32, i64)>,
}

/// Si una cifra de `at` sirve para avisar en `now` (segundos Unix). Un reloj que
/// se atrasó no la hace del futuro para siempre.
fn fresh(at: i64, now: i64) -> bool {
    (now - at).abs() < FRESH_S
}

impl Told {
    /// Lo llena que estaba la conversación `session` en `at`. `true` si toca
    /// avisar, y queda dicho.
    pub fn context(&mut self, who: Helper, session: u64, c: Context, at: i64, now: i64) -> bool {
        if !fresh(at, now) {
            return false;
        }
        let key = hash(&format!("{}/{session}", who.id()));
        let known = self.sessions.contains(&key);
        if c.share() < CONTEXT_LOW {
            self.sessions.retain(|k| *k != key);
        }
        if c.share() < CONTEXT_HIGH || known {
            return false;
        }
        if self.sessions.len() >= SESSIONS {
            self.sessions.remove(0);
        }
        self.sessions.push(key);
        true
    }

    /// Lo gastado de un límite, dicho en `at`. `true` si toca avisar, y queda
    /// dicho hasta que vuelva a cero.
    pub fn limit(&mut self, who: Helper, l: &Limit, at: i64, now: i64) -> bool {
        self.limits.retain(|(_, _, resets_at)| now < resets_at + SLACK_S);
        if !fresh(at, now) || l.resets_at <= now || !l.used.is_finite() || l.share() < LIMIT_HIGH {
            return false;
        }
        let who = hash(who.id());
        if self.limits.iter().any(|(w, minutes, _)| (*w, *minutes) == (who, l.minutes)) {
            return false;
        }
        self.limits.push((who, l.minutes, l.resets_at));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Helper::{Claude, Codex};

    const NOW: i64 = 1_798_000_000;

    fn full(percent: u64) -> Context {
        Context { used: percent, size: 100 }
    }

    fn five_hours(used: f32, resets_at: i64) -> Limit {
        Limit {
            minutes: 300,
            used,
            resets_at,
        }
    }

    #[test]
    fn a_conversation_is_told_once_when_it_passes() {
        let mut t = Told::default();
        let mut at = |percent| t.context(Claude, 1, full(percent), NOW, NOW);
        assert_eq!([50, 84, 85, 86, 99].map(&mut at), [false, false, true, false, false]);
    }

    #[test]
    fn it_is_told_again_only_after_it_was_summed_up() {
        let mut t = Told::default();
        let mut at = |percent| t.context(Claude, 1, full(percent), NOW, NOW);
        assert!(at(90));
        // Oscilar alrededor del borde no es resumirse.
        assert_eq!([80, 90, 60, 95].map(&mut at), [false; 4]);
        assert_eq!([59, 84, 88].map(&mut at), [false, false, true]);
    }

    #[test]
    fn every_session_and_every_helper_has_its_own() {
        let mut t = Told::default();
        assert!(t.context(Claude, 1, full(90), NOW, NOW));
        assert!(t.context(Claude, 2, full(90), NOW, NOW));
        assert!(t.context(Codex, 1, full(90), NOW, NOW));
        // Que una se resuma no vale para las otras.
        assert!(!t.context(Claude, 1, full(10), NOW, NOW));
        assert!(!t.context(Claude, 2, full(91), NOW, NOW));
        assert!(t.context(Claude, 1, full(91), NOW, NOW));
    }

    #[test]
    fn a_limit_is_told_once_until_it_starts_over() {
        let mut t = Told::default();
        let ends = NOW + 3600;
        assert!(!t.limit(Claude, &five_hours(89.4, ends), NOW, NOW));
        assert!(t.limit(Claude, &five_hours(90.0, ends), NOW, NOW));
        // La hora del final baila unos segundos de una lectura a otra.
        assert!(!t.limit(Claude, &five_hours(97.0, ends + 2), NOW, NOW));
        assert!(!t.limit(Claude, &five_hours(97.0, ends + 2), ends + 1, ends + 1));
        let week = Limit {
            minutes: 10_080,
            ..five_hours(93.0, NOW + 86_400)
        };
        assert!(t.limit(Claude, &week, NOW, NOW), "el de la semana es otro");
        assert!(t.limit(Codex, &five_hours(95.0, ends), NOW, NOW), "y el de otro ayudante");
        // Las cinco horas siguientes.
        let later = ends + 4 * 3600;
        assert!(t.limit(Claude, &five_hours(92.0, ends + 5 * 3600), later, later));
        assert!(!t.limit(Claude, &week, later, later));
    }

    #[test]
    fn old_or_impossible_figures_say_nothing() {
        let mut t = Told::default();
        let old = NOW - FRESH_S;
        assert!(!t.context(Claude, 1, full(95), old, NOW));
        assert!(!t.limit(Claude, &five_hours(95.0, NOW + 60), old, NOW));
        assert!(!t.limit(Claude, &five_hours(95.0, NOW), NOW, NOW), "ya volvió a cero");
        assert!(!t.limit(Claude, &five_hours(f32::NAN, NOW + 60), NOW, NOW));
        assert!(!t.context(Claude, 1, Context { used: 0, size: 0 }, NOW, NOW));
        assert_eq!(t, Told::default(), "y no cuentan como dichas");
        // Una vieja tampoco borra lo que se dijo.
        assert!(t.context(Claude, 1, full(95), NOW, NOW));
        t.context(Claude, 1, full(5), old, NOW);
        assert!(!t.context(Claude, 1, full(95), NOW, NOW));
    }

    #[test]
    fn a_restart_does_not_repeat_it() {
        let mut t = Told::default();
        assert!(t.context(Claude, 1, full(90), NOW, NOW));
        assert!(t.limit(Claude, &five_hours(95.0, NOW + 3600), NOW, NOW));
        let mut back: Told = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t);
        assert!(!back.context(Claude, 1, full(92), NOW + 60, NOW + 60));
        assert!(!back.limit(Claude, &five_hours(96.0, NOW + 3600), NOW + 60, NOW + 60));
        assert!(back.context(Claude, 2, full(92), NOW + 60, NOW + 60));
        // Un archivo tocado a mano no se lleva por delante lo demás.
        let odd: Told = serde_json::from_str(r#"{"sessions":"?","limits":[[1,2]]}"#).unwrap();
        assert_eq!(odd, Told::default());
    }

    #[test]
    fn it_never_grows_without_end() {
        let mut t = Told::default();
        for n in 0..500 {
            assert!(t.context(Claude, n, full(90), NOW, NOW));
        }
        assert_eq!(t.sessions.len(), SESSIONS);
    }
}
