//! Cómo se llaman las sesiones de los ayudantes de IA, cuando varias comparten
//! carpeta y hay que distinguirlas. Claude Code repite el título al final de
//! cada conversación, así que se lee solo eso; Codex los tiene en una lista.
//! No se guardan ni se apuntan en el log.

use crate::events::{AppEvent, EventSink};
use notchi_core::agent::Who;
use notchi_core::agent_hooks::Helper;
use notchi_core::usage::{claude_title, codex_title};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Lo que se lee del final de una conversación.
const TAIL: u64 = 256 * 1024;
const LIST_MAX: u64 = 4 * 1024 * 1024;

/// Contesta `AppEvent::SessionNames` con las que se sepan.
pub fn ask(wanted: Vec<(Who, u64)>, sink: EventSink) {
    let run = move || {
        super::background_thread();
        let mut found = Vec::new();
        for h in [Helper::Claude, Helper::Codex] {
            let mine: Vec<u64> = wanted.iter().filter(|(w, _)| *w == h.into()).map(|(_, s)| *s).collect();
            let Some(root) = crate::agent_link::folder(h).filter(|_| !mine.is_empty()) else {
                continue;
            };
            let titles = match h {
                Helper::Codex => codex(&root, &mine),
                _ => claude(&root, &mine),
            };
            found.extend(titles.into_iter().map(|(s, t)| (Who::Built(h), s, t)));
        }
        if !found.is_empty() {
            sink.send(AppEvent::SessionNames(found));
        }
    };
    if let Err(e) = std::thread::Builder::new().name("session-names".into()).spawn(run) {
        crate::pwarn!("agents: no thread to read their names on: {e}");
    }
}

/// `projects/<carpeta>/<sesión>.jsonl`.
fn claude(root: &Path, wanted: &[u64]) -> Vec<(u64, String)> {
    let Ok(projects) = std::fs::read_dir(root.join("projects")) else {
        return Vec::new();
    };
    let files = projects
        .flatten()
        .filter_map(|p| std::fs::read_dir(p.path()).ok())
        .flatten()
        .flatten();
    files
        .filter_map(|f| {
            let path = f.path();
            let session = notchi_core::agent::hash(path.file_stem()?.to_str()?);
            let ours = wanted.contains(&session) && path.extension().is_some_and(|x| x == "jsonl");
            let title = ours.then(|| claude_title(&end_of(&path, TAIL)?)).flatten()?;
            Some((session, title))
        })
        .collect()
}

fn codex(root: &Path, wanted: &[u64]) -> Vec<(u64, String)> {
    let list = end_of(&root.join("session_index.jsonl"), LIST_MAX).unwrap_or_default();
    // La última línea de cada una es la que vale.
    let known: Vec<(u64, String)> = list.lines().filter_map(codex_title).collect();
    let last = |s: &u64| known.iter().rev().find(|(k, _)| k == s).cloned();
    wanted.iter().filter_map(last).collect()
}

/// Lo último de un archivo, como mucho `most` bytes.
pub(super) fn end_of(path: &Path, most: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(most))).ok()?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::agent::hash;

    #[test]
    fn finds_the_titles_of_the_wanted_sessions_only() {
        let dir = std::env::temp_dir().join(format!("brimsy-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("projects/p")).unwrap();
        let title = |t: &str| format!("{{\"type\":\"custom-title\",\"customTitle\":\"{t}\",\"sessionId\":\"x\"}}\n");
        let long = "x".repeat(TAIL as usize);
        std::fs::write(dir.join("projects/p/a.jsonl"), title("Old") + &long + "\n" + &title("Login fix")).unwrap();
        std::fs::write(dir.join("projects/p/b.jsonl"), title("Other")).unwrap();
        assert_eq!(claude(&dir, &[hash("a")]), [(hash("a"), "Login fix".to_string())]);
        let index = r#"{"id":"c1","thread_name":"First","updated_at":"x"}
{"id":"c1","thread_name":"Release notes","updated_at":"y"}
"#;
        std::fs::write(dir.join("session_index.jsonl"), index).unwrap();
        assert_eq!(codex(&dir, &[hash("c1"), hash("c2")]), [(hash("c1"), "Release notes".to_string())]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
