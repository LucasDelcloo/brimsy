//! Los límites del plan de Claude Code. Los tiene Anthropic, no este PC, así
//! que se los pide el propio Claude Code con su orden `/usage`, que no gasta
//! tokens, y Brimsy lee lo que deja apuntado. Su sesión no se toca. Solo con la
//! página Agentes abierta y el interruptor encendido.

use notchi_core::usage::{cached_limits, live_limits, LimitsState, Usage};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Cada cuánto se piden, y cada cuánto si la última vez no salió (s).
const EVERY_S: i64 = 5 * 60;
const RETRY_S: u64 = 60;
/// Contesta en un par de segundos; más que esto es que no va a contestar.
const PATIENCE: Duration = Duration::from_secs(30);

/// Cómo fue la última vez que se pidieron, y cuándo empezó.
struct Asked {
    state: LimitsState,
    at: Option<Instant>,
}

static ASKED: Mutex<Asked> = Mutex::new(Asked {
    state: LimitsState::Fine,
    at: None,
});

/// Lo último que dejó apuntado Claude Code, y de cuándo es su archivo.
#[derive(Default)]
pub struct Limits {
    changed: Option<SystemTime>,
    said: (i64, Vec<notchi_core::usage::Limit>),
}

impl Limits {
    /// Pone en `usage` lo que se sabe, y si es de hace rato pide que lo mire
    /// otra vez: llega cuando la página vuelva a preguntar.
    pub fn fill(&mut self, usage: &mut Usage, now: i64) {
        let file = notes();
        let changed = file.as_ref().and_then(|f| f.metadata().ok()).and_then(|m| m.modified().ok());
        if changed != self.changed {
            self.changed = changed;
            let text = file.and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
            self.said = cached_limits(&text).unwrap_or_default();
        }
        if now - self.said.0 >= EVERY_S {
            ask();
        }
        usage.limits = live_limits(self.said.1.clone(), now);
        usage.limits_at = self.said.0;
        usage.limits_state = ASKED.lock().unwrap_or_else(PoisonError::into_inner).state;
    }
}

/// Lo último que apuntó y cuándo, sin pedirle que mire otra vez.
pub fn noted() -> (i64, Vec<notchi_core::usage::Limit>) {
    let text = notes().and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
    cached_limits(&text).unwrap_or_default()
}

/// Donde Claude Code apunta lo suyo. Tiene más cosas: solo se miran los límites.
fn notes() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    Some(var("CLAUDE_CONFIG_DIR").or_else(|| var("USERPROFILE"))?.join(".claude.json"))
}

/// El programa, de las carpetas de siempre. Nunca de la carpeta actual.
fn program() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".local").join("bin"));
    let dirs = std::env::split_paths(&path).filter(|d| d.is_absolute()).chain(home);
    dirs.flat_map(|d| [d.join("claude.exe"), d.join("claude.cmd")])
        .find(|p| p.is_file())
}

fn ask() {
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let wait = match asked.state {
        LimitsState::Fine => EVERY_S as u64,
        _ => RETRY_S,
    };
    if asked.at.is_some_and(|t| t.elapsed().as_secs() < wait) {
        return;
    }
    asked.at = Some(Instant::now());
    asked.state = LimitsState::Waiting;
    let spawned = std::thread::Builder::new().name("claude-limits".into()).spawn(|| {
        let state = run();
        if state != LimitsState::Fine {
            crate::pwarn!("agents: Claude Code's limits were not read ({state:?})");
        }
        ASKED.lock().unwrap_or_else(PoisonError::into_inner).state = state;
    });
    if let Err(e) = spawned {
        crate::pwarn!("agents: no thread to ask for the limits on: {e}");
        asked.state = LimitsState::Failed;
    }
}

fn run() -> LimitsState {
    let Some(exe) = program() else { return LimitsState::NoProgram };
    let mut order = Command::new(exe);
    // `--safe-mode`: sin los hooks, servidores ni instrucciones del usuario. Una
    // versión que no lo conozca se niega, en vez de tomar "/usage" por una
    // pregunta y gastar.
    order.args(["-p", "/usage", "--safe-mode", "--no-session-persistence"]);
    order.args(["--output-format", "json"]);
    order.creation_flags(CREATE_NO_WINDOW.0);
    order.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let dir = std::env::temp_dir();
    if dir.is_dir() {
        order.current_dir(dir);
    }
    let Ok(mut child) = order.spawn() else { return LimitsState::Failed };
    // Se lee aparte: con la tubería llena no acabaría nunca.
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(out) = out {
            let _ = out.take(1024 * 1024).read_to_end(&mut text);
        }
        text
    });
    let start = Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if start.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return LimitsState::Failed;
            }
        }
    };
    let text = reader.join().unwrap_or_default();
    if done {
        LimitsState::Fine
    } else if notchi_core::usage::asks_to_sign_in(&text) {
        LimitsState::SignedOut
    } else {
        LimitsState::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "pregunta de verdad a Claude Code"]
    fn asks_claude_code() {
        let start = Instant::now();
        assert_eq!(run(), LimitsState::Fine);
        let mut usage = Usage::default();
        let now = crate::clock::unix_now();
        Limits::default().fill(&mut usage, now);
        println!("{:?} in {:?}, {} s old", usage.limits, start.elapsed(), now - usage.limits_at);
        assert!(now - usage.limits_at < 60);
    }
}
