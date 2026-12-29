//! Desde qué ayudantes de IA se puede ir a su ventana: el botón de la página
//! Agentes solo sale si lleva a alguna parte. Se mira al abrir la página y cada
//! vez que ella pide sus cifras, nunca al dibujar.

use crate::events::{AppEvent, EventSink};
use notchi_core::agent::Who;
use notchi_core::agent_hooks::Helper;

/// Las apps abiertas cuestan más de mirar que una ventana que ya se sabe: con la
/// página abierta, como mucho cada tanto (s).
pub const APPS_S: f64 = 10.0;

#[derive(Debug, Default)]
pub struct Doors {
    /// Las sesiones cuya ventana sigue ahí.
    pub sessions: Vec<(Who, u64)>,
    /// Los ayudantes con su app abierta.
    pub apps: Vec<Helper>,
    /// Cuándo se miraron las apps.
    pub looked: Option<f64>,
}

impl Doors {
    /// Si hay a dónde ir desde `who`, o desde una de sus sesiones.
    pub fn lead_from(&self, who: Who, session: Option<u64>) -> bool {
        let known = session.is_some_and(|s| self.sessions.contains(&(who, s)));
        known || matches!(who, Who::Built(h) if self.apps.contains(&h))
    }
}

/// Mira cuáles de `who` tienen su app abierta y contesta `AppEvent::AgentApps`.
pub fn ask(who: Vec<Helper>, sink: EventSink) {
    let run = move || {
        crate::services::background_thread();
        let ids: Vec<&str> = who.iter().map(|h| h.id()).collect();
        let open = crate::shell::with_a_window(&ids);
        let open = who.iter().zip(open).filter(|(_, on)| *on).map(|(h, _)| *h).collect();
        sink.send(AppEvent::AgentApps(open));
    };
    if let Err(e) = std::thread::Builder::new().name("agent-doors".into()).spawn(run) {
        crate::pwarn!("agents: no thread to look for their windows on: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_door_with_its_window_or_its_app() {
        let doors = Doors {
            sessions: vec![(Helper::Claude.into(), 1)],
            apps: vec![Helper::Cursor],
            looked: None,
        };
        assert!(doors.lead_from(Helper::Claude.into(), Some(1)));
        assert!(!doors.lead_from(Helper::Claude.into(), Some(2)), "la de otra sesión no");
        assert!(!doors.lead_from(Helper::Claude.into(), None));
        assert!(!doors.lead_from(Helper::Codex.into(), Some(1)), "ni la de otro ayudante");
        assert!(doors.lead_from(Helper::Cursor.into(), None) && doors.lead_from(Helper::Cursor.into(), Some(9)));
        assert!(!doors.lead_from(Who::Own(3), Some(1)), "una herramienta del usuario no tiene app");
    }
}
