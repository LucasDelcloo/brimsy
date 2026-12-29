//! Lo llena que quedó una conversación de un ayudante de IA cuando acaba de
//! contestar, y sus límites, para avisar a tiempo sin la página Agentes abierta.
//! Se mira una vez por respuesta y solo el final de ese archivo: nada de
//! recorrer lo de todo el día. A Claude Code no se le pregunta nada; de sus
//! límites solo se lee lo último que dejó apuntado.

use super::session_names::end_of;
use crate::events::{AppEvent, EventSink};
use notchi_core::agent_hooks::Helper;
use notchi_core::usage::{claude_turn, codex_turn, live_limits, session_of, Usage};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Lo que se lee del final: la última respuesta es de lo último que se escribe.
const TAIL: u64 = 256 * 1024;
/// Las conversaciones cuyo archivo se recuerda.
const KNOWN_MAX: usize = 32;

/// Dónde está cada una. Buscarla es recorrer carpetas: una vez y ya.
static KNOWN: Mutex<Vec<(Helper, u64, PathBuf)>> = Mutex::new(Vec::new());

/// Contesta `AppEvent::AgentTurn` con lo de `session`. `limits`: también los de
/// Claude Code, que tienen su propio permiso.
pub fn ask(who: Helper, session: u64, limits: bool, sink: EventSink) {
    let run = move || {
        super::background_thread();
        let now = crate::clock::unix_now();
        let path = place(who, session);
        let mut usage = path.map(|p| last_of(who, session, &p, now)).unwrap_or_default();
        if who == Helper::Claude && limits {
            let (at, said) = super::claude_limits::noted();
            (usage.limits_at, usage.limits) = (at, live_limits(said, now));
        }
        if !usage.sessions.is_empty() || !usage.limits.is_empty() {
            sink.send(AppEvent::AgentTurn(who, usage));
        }
    };
    if let Err(e) = std::thread::Builder::new().name("agent-turn".into()).spawn(run) {
        crate::pwarn!("agents: no thread to see how full they are on: {e}");
    }
}

/// El archivo de una conversación.
fn place(who: Helper, session: u64) -> Option<PathBuf> {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let mine = |k: &(Helper, u64, PathBuf)| (k.0, k.1) == (who, session);
    if let Some(i) = known.iter().position(mine) {
        if known[i].2.is_file() {
            return Some(known[i].2.clone());
        }
        known.remove(i);
    }
    let root = crate::agent_link::folder(who)?;
    // Claude Code: una carpeta por proyecto. Codex: año, mes y día.
    let path = match who {
        Helper::Codex => find(&root.join("sessions"), 3, session),
        _ => find(&root.join("projects"), 1, session),
    }?;
    if known.len() == KNOWN_MAX {
        known.remove(0);
    }
    known.push((who, session, path.clone()));
    Some(path)
}

/// La conversación `session` a `depth` carpetas de `dir`. Solo mira los nombres.
fn find(dir: &Path, depth: usize, session: u64) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let path = e.path();
        if depth > 0 {
            let inside = e.file_type().is_ok_and(|t| t.is_dir());
            return inside.then(|| find(&path, depth - 1, session)).flatten();
        }
        let its_own = path.extension().is_some_and(|x| x == "jsonl") && session_of(path.file_stem()?.to_str()?) == session;
        its_own.then_some(path)
    })
}

/// Lo que dice la última respuesta de ese archivo.
fn last_of(who: Helper, session: u64, path: &Path, now: i64) -> Usage {
    let text = end_of(path, TAIL).unwrap_or_default();
    let mut usage = Usage::default();
    let turns = text.lines().rev().filter_map(|l| match who {
        Helper::Codex => codex_turn(l, session),
        _ => claude_turn(l),
    });
    for t in turns {
        if let Some(c) = t.context.filter(|_| usage.sessions.is_empty()) {
            usage.sessions.push((session, c, t.at));
        }
        if usage.limits_at == 0 && !t.limits.is_empty() {
            (usage.limits_at, usage.limits) = (t.at, live_limits(t.limits, now));
        }
        // Los límites solo los dice Codex.
        if !usage.sessions.is_empty() && (who != Helper::Codex || usage.limits_at > 0) {
            break;
        }
    }
    usage
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::agent::hash;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("brimsy-turn-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn answer(at: &str, read: u64, aside: bool) -> String {
        format!(
            r#"{{"isSidechain":{aside},"type":"assistant","cwd":"C:\\Work\\demo","timestamp":"{at}","message":{{"id":"m","model":"claude-opus-5-6","usage":{{"input_tokens":0,"cache_read_input_tokens":{read},"output_tokens":9}}}}}}"#
        ) + "\n"
    }

    #[test]
    fn the_last_answer_of_that_session_counts() {
        let dir = folder("claude");
        std::fs::create_dir_all(dir.join("p1")).unwrap();
        std::fs::create_dir_all(dir.join("p2").join("deeper")).unwrap();
        let pad = format!("{{\"type\":\"user\",\"message\":\"{}\"}}\n", "x".repeat(TAIL as usize));
        let text = answer("2026-12-25T08:00:00Z", 100, false)
            + &pad
            + &answer("2026-12-25T09:00:00Z", 200_000, false)
            + &answer("2026-12-25T10:00:00Z", 360_000, false)
            // Lo de un ayudante suyo no es la conversación.
            + &answer("2026-12-25T10:00:01Z", 5, true)
            + "{\"type\":\"user\"}\n";
        std::fs::write(dir.join("p2").join("b.jsonl"), text).unwrap();
        std::fs::write(dir.join("p1").join("a.jsonl"), answer("2026-12-25T11:00:00Z", 7, false)).unwrap();
        std::fs::write(dir.join("p2").join("deeper").join("c.jsonl"), "").unwrap();
        let path = find(&dir, 1, hash("b")).unwrap();
        let u = last_of(Helper::Claude, hash("b"), &path, 0);
        let [(session, c, at)] = u.sessions.as_slice() else {
            panic!("{:?}", u.sessions)
        };
        assert_eq!((*session, c.used, c.size), (hash("b"), 360_000, 400_000));
        assert_eq!(Some(*at), notchi_core::usage::iso_secs("2026-12-25T10:00:00Z"));
        assert_eq!(find(&dir, 1, hash("c")), None, "a otra altura no hay conversaciones");
        assert_eq!(find(&dir, 1, hash("d")), None);
        assert!(last_of(Helper::Claude, 1, &dir.join("gone.jsonl"), 0).sessions.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_brings_its_limits_along() {
        let dir = folder("codex");
        let day = dir.join("2026").join("12").join("25");
        std::fs::create_dir_all(&day).unwrap();
        let id = "0199a213-81c0-7800-8aa1-bbab2a035a53";
        let line = |payload: &str| format!(r#"{{"timestamp":"2026-12-25T20:15:30Z","payload":{{"type":"token_count",{payload}}}}}"#) + "\n";
        let info = r#""info":{"total_token_usage":{"total_tokens":9},"last_token_usage":{"total_tokens":90},"model_context_window":100}"#;
        let limits = r#""rate_limits":{"primary":{"used_percent":95.0,"window_minutes":300,"resets_at":1798900000}}"#;
        // Los límites van en una línea y la cuenta en otra.
        let text = line(&format!("{info},{limits}")) + &line(&format!("{info},\"rate_limits\":null"));
        std::fs::write(day.join(format!("rollout-2026-12-25T10-00-00-{id}.jsonl")), text).unwrap();
        let path = find(&dir, 3, hash(id)).unwrap();
        let u = last_of(Helper::Codex, hash(id), &path, 1_798_000_000);
        assert_eq!((u.sessions[0].1.used, u.limits.len(), u.limits[0].minutes), (90, 1, 300));
        assert!(
            last_of(Helper::Codex, hash(id), &path, 1_798_900_001).limits.is_empty(),
            "ya volvieron a cero"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
