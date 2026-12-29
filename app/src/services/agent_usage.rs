//! Lee lo que los ayudantes de IA dejan escrito en este PC para la página
//! Agentes: las conversaciones de Claude Code y las de Codex. Solo mientras se
//! mira la página, y de cada archivo solo lo nuevo: algunos pasan de 400 MB.
//! Lo que se entiende de cada línea está en `notchi_core::usage`; lo que se mira
//! con la página cerrada, en `agent_turn`.

use crate::events::{AppEvent, EventSink};
use notchi_core::agent_hooks::Helper;
use notchi_core::usage::{claude_turn, codex_turn, iso_secs, live_limits, session_of, Context, Limit, Tally, Turn, Usage};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};

/// Los que dejan algo que leer.
pub const READABLE: [Helper; 2] = [Helper::Claude, Helper::Codex];
/// Lo que se lee del final de la última conversación, si no es de hoy.
const TAIL: u64 = 4 * 1024 * 1024;
/// Las cinco horas del límite corto (s).
const RECENT_S: i64 = 5 * 3600;
/// Más hondo no guardan nada.
const DEPTH: usize = 4;
const FILES_MAX: usize = 4000;

/// Qué leer: de quién, y cuándo empezó el día (segundos Unix).
struct Job {
    who: Vec<Helper>,
    /// También los límites de Claude Code.
    limits: bool,
    midnight: i64,
    sink: EventSink,
}

static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);

/// Contesta `AppEvent::AgentUsage` con lo de cada uno.
pub fn ask(who: Vec<Helper>, limits: bool, midnight: i64, sink: EventSink) {
    let mut job = Job {
        who,
        limits,
        midnight,
        sink,
    };
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(tx) = queue.as_ref() {
        match tx.send(job) {
            Ok(()) => return,
            Err(mpsc::SendError(j)) => job = j,
        }
    }
    let (tx, rx) = mpsc::channel();
    match std::thread::Builder::new().name("agent-usage".into()).spawn(move || worker(rx)) {
        Ok(_) => {
            let _ = tx.send(job);
            *queue = Some(tx);
        }
        Err(e) => crate::pwarn!("agents: no thread to read their usage on: {e}"),
    }
}

fn worker(rx: Receiver<Job>) {
    crate::services::background_thread();
    let mut books: HashMap<&'static str, Book> = HashMap::new();
    let mut claude = super::claude_limits::Limits::default();
    while let Ok(mut job) = rx.recv() {
        // Mientras se leía se pidió otra vez: con una basta.
        while let Ok(newer) = rx.try_recv() {
            job = newer;
        }
        let now = crate::clock::unix_now();
        let mut read = |h: Helper| {
            let root = crate::agent_link::folder(h)?.join(if h == Helper::Codex { "sessions" } else { "projects" });
            let book = books.entry(h.id()).or_default();
            let mut usage = book.read(h, &root, job.midnight, now);
            if h == Helper::Claude && job.limits {
                claude.fill(&mut usage, now);
            }
            Some((h, usage))
        };
        let found: Vec<(Helper, Usage)> = job
            .who
            .iter()
            .copied()
            .filter(|h| READABLE.contains(h))
            .filter_map(&mut read)
            .collect();
        job.sink.send(AppEvent::AgentUsage(found));
    }
}

/// Un archivo de conversación y hasta dónde se leyó.
struct Talk {
    pos: u64,
    folder: Option<String>,
    session: u64,
    context: Option<Context>,
    /// Cuándo ocupaba eso.
    at: i64,
}

/// Lo leído de un ayudante. Se empieza de nuevo cada día.
#[derive(Default)]
struct Book {
    midnight: i64,
    talks: HashMap<PathBuf, Talk>,
    tally: Tally,
    /// La última respuesta de una conversación, y los últimos límites.
    last: Usage,
    limits: (i64, Vec<Limit>),
}

impl Book {
    fn read(&mut self, h: Helper, root: &Path, midnight: i64, now: i64) -> Usage {
        if self.midnight != midnight {
            *self = Book {
                midnight,
                ..Book::default()
            };
        }
        let mut files = Vec::new();
        list(root, 0, &mut files);
        files.sort_by_key(|f| std::cmp::Reverse(f.changed));
        // Las cinco horas pueden empezar ayer.
        let from = midnight.min(now - RECENT_S);
        for (i, f) in files.iter().enumerate() {
            // De las viejas, solo la última: lo que ocupa sigue siendo verdad.
            if f.changed < from && i > 0 {
                break;
            }
            self.follow(h, f, from);
        }
        let mut sessions: Vec<_> = self.talks.values().filter_map(|t| Some((t.session, t.context?, t.at))).collect();
        sessions.sort_unstable_by_key(|(s, _, _)| *s);
        Usage {
            today: self.tally.since(midnight),
            recent: self.tally.since(now - RECENT_S),
            limits: live_limits(self.limits.1.clone(), now),
            limits_at: self.limits.0,
            sessions,
            ..self.last.clone()
        }
    }

    /// Lo que se añadió a un archivo desde la última vez.
    fn follow(&mut self, h: Helper, f: &Found, from: i64) {
        let Ok(mut file) = File::open(&f.path) else { return };
        // El tamaño de la carpeta puede ir por detrás del de verdad.
        let len = file.metadata().map_or(f.len, |m| m.len());
        let known = self.talks.get(&f.path).map(|t| t.pos);
        if known == Some(len) {
            return;
        }
        let (mut pos, old) = match known.filter(|p| *p <= len) {
            Some(p) => (p, self.talks.remove(&f.path)),
            None => (start_of(&mut file, len, from).min(len.saturating_sub(TAIL)), None),
        };
        let (mut folder, mut context, mut at) = old.map_or((None, None, 0), |t| (t.folder, t.context, t.at));
        let name = f.path.file_stem().unwrap_or_default().to_string_lossy();
        let session = notchi_core::agent::hash(&name);
        let turn = |line: &str| match h {
            Helper::Codex => codex_turn(line, session),
            _ => claude_turn(line),
        };
        let mut r = BufReader::with_capacity(1 << 20, file);
        let mut line = Vec::new();
        if known.is_none() && pos > 0 {
            // La carpeta de Codex está en la primera línea.
            if h == Helper::Codex && r.by_ref().take(TAIL).read_until(b'\n', &mut line).is_ok() {
                folder = std::str::from_utf8(&line).ok().and_then(turn).and_then(|t| t.folder);
            }
            // Se cayó en medio de una línea: se salta.
            line.clear();
            if r.seek(SeekFrom::Start(pos)).is_err() {
                return;
            }
            pos += r.read_until(b'\n', &mut line).unwrap_or(0) as u64;
        } else if r.seek(SeekFrom::Start(pos)).is_err() {
            return;
        }
        loop {
            line.clear();
            match r.read_until(b'\n', &mut line) {
                // Sin su final todavía se está escribiendo: la próxima vez.
                Ok(n) if n > 0 && line.ends_with(b"\n") => pos += n as u64,
                _ => break,
            }
            if let Some(mut t) = std::str::from_utf8(&line).ok().and_then(turn) {
                folder = t.folder.take().or(folder);
                if t.context.is_some() {
                    (context, at) = (t.context, t.at);
                }
                self.note(t, folder.as_deref(), from);
            }
        }
        let session = session_of(&name);
        let talk = Talk {
            pos,
            folder,
            session,
            context,
            at,
        };
        self.talks.insert(f.path.clone(), talk);
    }

    fn note(&mut self, t: Turn, folder: Option<&str>, from: i64) {
        if t.at >= from {
            self.tally.add(&t);
        }
        if !t.limits.is_empty() && t.at >= self.limits.0 {
            self.limits = (t.at, t.limits);
        }
        if t.context.is_some() && t.at >= self.last.at {
            self.last.context = t.context;
            self.last.at = t.at;
            self.last.folder = folder.unwrap_or_default().to_string();
        }
    }
}

struct Found {
    path: PathBuf,
    changed: i64,
    len: u64,
}

/// Los `.jsonl` de `dir` y de lo que cuelga de ella.
fn list(dir: &Path, depth: usize, out: &mut Vec<Found>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let path = e.path();
        if m.is_dir() {
            if depth < DEPTH {
                list(&path, depth + 1, out);
            }
        } else if path.extension().is_some_and(|x| x == "jsonl") && out.len() < FILES_MAX {
            let changed = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            out.push(Found {
                path,
                changed: changed.map_or(0, |d| d.as_secs() as i64),
                len: m.len(),
            });
        }
    }
}

/// Dónde empieza lo escrito desde `from`, más o menos y nunca más tarde. Un
/// archivo va por orden de hora: se parte por la mitad hasta encontrarlo.
fn start_of(file: &mut File, len: u64, from: i64) -> u64 {
    const NEAR: u64 = 1024 * 1024;
    let (mut low, mut high) = (0, len);
    while high - low > NEAR {
        let mid = low + (high - low) / 2;
        match hour_after(file, mid, high) {
            Some(at) if at < from => low = mid,
            _ => high = mid,
        }
    }
    low
}

/// La hora de la primera línea que la dice a partir de `pos`.
fn hour_after(file: &mut File, pos: u64, end: u64) -> Option<i64> {
    const KEY: &[u8] = b"\"timestamp\":\"";
    const STEP: usize = 256 * 1024;
    file.seek(SeekFrom::Start(pos)).ok()?;
    let mut left = (end - pos) as usize;
    // Lo último del trozo anterior: la clave puede quedar partida.
    let mut kept: Vec<u8> = Vec::new();
    while left > 0 {
        let mut chunk = vec![0; STEP.min(left)];
        file.read_exact(&mut chunk).ok()?;
        left -= chunk.len();
        kept.append(&mut chunk);
        let mut at = 0;
        while let Some(i) = kept[at..].windows(KEY.len()).position(|w| w == KEY) {
            let value = at + i + KEY.len();
            let text = kept.get(value..value + 40).unwrap_or(&kept[value..]);
            let text = text.split(|b| *b == b'"').next().and_then(|t| std::str::from_utf8(t).ok());
            if let Some(secs) = text.and_then(iso_secs) {
                return Some(secs);
            }
            at = value;
        }
        kept.drain(..kept.len().saturating_sub(KEY.len() + 40));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(at: &str, id: u32, read: u64, pad: usize) -> String {
        format!(
            r#"{{"isSidechain":false,"type":"assistant","cwd":"C:\\Work\\demo","timestamp":"{at}","message":{{"id":"m{id}","model":"claude-opus-5-6","content":"{}","usage":{{"input_tokens":10,"cache_creation_input_tokens":0,"cache_read_input_tokens":{read},"output_tokens":90}}}}}}"#,
            "x".repeat(pad)
        ) + "\n"
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("brimsy-usage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p")).unwrap();
        dir
    }

    #[test]
    fn counts_today_and_only_what_is_new() {
        let dir = folder("new");
        let path = dir.join("p").join("one.jsonl");
        let midnight = iso_secs("2026-12-25T00:00:00Z").unwrap();
        let now = midnight + 20 * 3600;
        // Más de lo que se lee del final: hay que buscar dónde empieza el día.
        let mut text: String = (0..60).map(|i| line("2026-12-24T09:00:00Z", i, 5, 100_000)).collect();
        text += &line("2026-12-25T08:00:00Z", 100, 1000, 10);
        text += &line("2026-12-25T18:00:00Z", 101, 2000, 10);
        text += &line("2026-12-25T18:00:00Z", 101, 2000, 10);
        let half = line("2026-12-25T19:00:00Z", 102, 3000, 10);
        std::fs::write(&path, text.clone() + &half[..50]).unwrap();
        let mut book = Book::default();
        let u = book.read(Helper::Claude, &dir, midnight, now);
        assert_eq!((u.today, u.recent, u.folder.as_str()), (200, 100, "demo"));
        assert_eq!(u.context.unwrap().used, 2010);
        std::fs::write(&path, text + &half).unwrap();
        let u = book.read(Helper::Claude, &dir, midnight, now);
        assert_eq!((u.today, u.context.unwrap().used), (300, 3010));
        let at = iso_secs("2026-12-25T19:00:00Z").unwrap();
        assert_eq!(u.sessions.iter().map(|s| (s.1.used, s.2)).collect::<Vec<_>>(), [(3010, at)]);
        // Al día siguiente, otra cuenta; la conversación sigue ahí.
        let u = book.read(Helper::Claude, &dir, midnight + 86_400, now + 86_400);
        assert_eq!((u.today, u.context.unwrap().used), (0, 3010));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_where_the_day_starts() {
        let dir = folder("start");
        let path = dir.join("big.jsonl");
        let text: String = (0..24)
            .flat_map(|h| (0..10).map(move |i| line(&format!("2026-12-25T{h:02}:00:00Z"), i, 5, 50_000)))
            .collect();
        std::fs::write(&path, &text).unwrap();
        let from = iso_secs("2026-12-25T12:00:00Z").unwrap();
        let mut f = File::open(&path).unwrap();
        let at = start_of(&mut f, text.len() as u64, from) as usize;
        let first = text.find("2026-12-25T12").unwrap();
        assert!(at <= first && first - at < 1_200_000, "{at} {first}");
        assert_eq!(start_of(&mut f, text.len() as u64, 0), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Lo que tarda con los archivos de verdad de este PC, y sus cifras.
    #[test]
    #[ignore = "lee las conversaciones de este PC"]
    fn reads_this_pc() {
        let now = crate::clock::unix_now();
        let mut book = Book::default();
        for h in READABLE {
            let dir = if h == Helper::Codex { "sessions" } else { "projects" };
            let Some(root) = crate::agent_link::folder(h) else { continue };
            for _ in 0..2 {
                let t0 = std::time::Instant::now();
                let u = book.read(h, &root.join(dir), now - now % 86_400, now);
                println!("{h:?} {:?} {:?} {} {} {:?}", t0.elapsed(), u.context, u.today, u.recent, u.limits);
            }
            book = Book::default();
        }
    }
}
