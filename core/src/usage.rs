//! Lo que llevan gastado los ayudantes de IA: el contexto de la conversación,
//! los límites del plan y los tokens. Sale de lo que ellos mismos dejan escrito
//! en este PC, línea a línea; de cada línea solo se miran las cifras, la hora
//! y el nombre de la carpeta, nunca lo que se escribió.

use crate::agent::{clean, folder_name, hash, FOLDER_MAX};
use crate::datetime::days_from_civil;
use crate::todo::lenient;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Lo que ocupa una conversación, y lo que cabe antes de que se resuma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub used: u64,
    pub size: u64,
}

impl Context {
    pub fn share(self) -> f32 {
        (self.used as f64 / self.size.max(1) as f64).clamp(0.0, 1.0) as f32
    }
}

/// Un límite del plan: de cuántos minutos es, el tanto por ciento gastado y
/// cuándo vuelve a cero (segundos Unix).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub minutes: u32,
    pub used: f32,
    pub resets_at: i64,
}

impl Limit {
    pub fn share(self) -> f32 {
        (self.used / 100.0).clamp(0.0, 1.0)
    }
}

/// Los que siguen contando en `now`, primero el más corto.
pub fn live_limits(mut limits: Vec<Limit>, now: i64) -> Vec<Limit> {
    limits.retain(|l| l.resets_at > now && l.used.is_finite());
    limits.sort_by_key(|l| l.minutes);
    limits.truncate(2);
    limits
}

/// Cómo fue al pedir los límites.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LimitsState {
    #[default]
    Fine,
    Waiting,
    /// Claude Code pide volver a entrar.
    SignedOut,
    /// No está el programa que los sabe.
    NoProgram,
    Failed,
}

/// Lo de un ayudante, de su conversación más reciente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub context: Option<Context>,
    pub limits: Vec<Limit>,
    /// Cuándo dijo los límites (segundos Unix): pueden ser de hace rato.
    pub limits_at: i64,
    pub limits_state: LimitsState,
    /// Los tokens de hoy y los de las últimas cinco horas.
    pub today: u64,
    pub recent: u64,
    pub folder: String,
    /// Cuándo contestó por última vez (segundos Unix); 0, no se sabe.
    pub at: i64,
    /// Lo llena que está cada conversación, por su sesión, y cuándo lo estaba
    /// (segundos Unix).
    pub sessions: Vec<(u64, Context, i64)>,
}

/// Una respuesta de un ayudante.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub at: i64,
    /// La respuesta, para no contarla dos veces: Claude Code la escribe en
    /// tantas líneas como trozos tiene.
    pub id: u64,
    /// Los tokens nuevos: sin los que se releen de la caché, que en una
    /// conversación larga son casi todos y no dicen lo que se trabajó.
    pub fresh: u64,
    pub context: Option<Context>,
    pub folder: Option<String>,
    pub limits: Vec<Limit>,
}

/// Segundos Unix de "2026-12-25T21:55:01.123Z", o con "+00:00" al final.
pub fn iso_secs(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let shaped = b.len() >= 20
        && (b[4], b[7], b[10], b[13], b[16]) == (b'-', b'-', b'T', b':', b':')
        && (b.ends_with(b"Z") || b.ends_with(b"+00:00"));
    let n = |from: usize, to: usize| s.get(from..to)?.parse::<i64>().ok();
    if !shaped {
        return None;
    }
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y as i32, m as u8, d as u8) * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}

/// Lo que cabe en una conversación de `model` antes de que Claude Code la
/// resuma. Con los de un millón lo hace cerca de los 400 000
/// (https://code.claude.com/docs/en/model-config); si ya va más allá, es que
/// el usuario lo cambió.
pub fn claude_window(model: &str, used: u64) -> u64 {
    let mut parts = model.strip_prefix("claude-").unwrap_or("").split('-');
    let family = parts.next().unwrap_or("");
    // Lo que sigue puede ser la fecha: "claude-opus-4-20250514".
    let mut number = || parts.next().and_then(|p| p.parse::<u32>().ok()).filter(|n| *n < 100).unwrap_or(0);
    let version = (number(), number());
    let wide = match family {
        "opus" => version >= (4, 7),
        "sonnet" | "haiku" | "fable" => version.0 >= 5,
        _ => false,
    };
    match (wide, used) {
        (true, ..=400_000) => 400_000,
        (false, ..=200_000) => 200_000,
        _ => 1_000_000,
    }
}

#[derive(Deserialize)]
struct ClaudeLine {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "lenient")]
    timestamp: String,
    #[serde(default, deserialize_with = "lenient", rename = "isSidechain")]
    aside: bool,
    #[serde(default, deserialize_with = "lenient")]
    cwd: String,
    message: ClaudeMessage,
}

#[derive(Deserialize)]
struct ClaudeMessage {
    #[serde(default, deserialize_with = "lenient")]
    id: String,
    #[serde(default, deserialize_with = "lenient")]
    model: String,
    usage: ClaudeUsage,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct ClaudeUsage {
    #[serde(deserialize_with = "lenient")]
    input_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    cache_creation_input_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    cache_read_input_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    output_tokens: u64,
}

/// La respuesta de una línea de `~/.claude/projects/…/<sesión>.jsonl`.
pub fn claude_turn(line: &str) -> Option<Turn> {
    // Casi todas son otra cosa, y algunas de varios megas: sin leerlas.
    if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
        return None;
    }
    let l: ClaudeLine = serde_json::from_str(line).ok()?;
    // Los que escribe Claude Code mismo ("interrumpido") no gastan.
    if l.kind != "assistant" || l.message.model.starts_with('<') {
        return None;
    }
    let u = &l.message.usage;
    let read = u.input_tokens + u.cache_creation_input_tokens + u.cache_read_input_tokens;
    let context = (!l.aside && read > 0).then(|| Context {
        used: read,
        size: claude_window(&l.message.model, read),
    });
    Some(Turn {
        at: iso_secs(&l.timestamp)?,
        id: hash(&l.message.id),
        fresh: u.input_tokens + u.cache_creation_input_tokens + u.output_tokens,
        context,
        folder: Some(clean(folder_name(&l.cwd), FOLDER_MAX)).filter(|f| !f.is_empty()),
        limits: Vec::new(),
    })
}

#[derive(Deserialize)]
struct TitleLine {
    #[serde(default, deserialize_with = "lenient", rename = "customTitle")]
    given: String,
    #[serde(default, deserialize_with = "lenient", rename = "aiTitle")]
    made: String,
}

/// El título de una conversación de Claude Code, de lo último de su archivo:
/// el que puso el usuario, o si no el que le puso ella.
pub fn claude_title(text: &str) -> Option<String> {
    let last = |kind: &str, of: fn(TitleLine) -> String| {
        let start = format!("{{\"type\":\"{kind}\"");
        let line = text.lines().rev().find(|l| l.starts_with(&start))?;
        Some(of(serde_json::from_str(line).ok()?)).filter(|t| !t.trim().is_empty())
    };
    last("custom-title", |l| l.given).or_else(|| last("ai-title", |l| l.made))
}

/// Una línea de `~/.codex/session_index.jsonl`: la sesión y su título.
pub fn codex_title(line: &str) -> Option<(u64, String)> {
    #[derive(Deserialize)]
    struct Entry {
        id: String,
        thread_name: String,
    }
    let e: Entry = serde_json::from_str(line).ok()?;
    (!e.thread_name.trim().is_empty()).then(|| (hash(&e.id), e.thread_name))
}

/// La sesión de un archivo de conversación, por su nombre. Los de Codex llevan
/// la hora delante: `rollout-2026-12-25T10-00-00-<sesión>`.
pub fn session_of(stem: &str) -> u64 {
    const ID: usize = 36;
    let cut = stem.len().saturating_sub(ID);
    let id = stem.starts_with("rollout-").then(|| stem.get(cut..)).flatten();
    hash(id.unwrap_or(stem))
}

#[derive(Deserialize)]
struct CodexLine {
    #[serde(default, deserialize_with = "lenient")]
    timestamp: String,
    payload: CodexPayload,
}

#[derive(Deserialize)]
struct CodexPayload {
    #[serde(default, deserialize_with = "lenient", rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "lenient")]
    cwd: String,
    #[serde(default, deserialize_with = "lenient")]
    info: Option<CodexInfo>,
    #[serde(default, deserialize_with = "lenient")]
    rate_limits: Option<CodexLimits>,
}

#[derive(Deserialize)]
struct CodexInfo {
    total_token_usage: CodexTokens,
    last_token_usage: CodexTokens,
    #[serde(default, deserialize_with = "lenient")]
    model_context_window: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CodexTokens {
    #[serde(deserialize_with = "lenient")]
    input_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    cached_input_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    output_tokens: u64,
    #[serde(deserialize_with = "lenient")]
    total_tokens: u64,
}

#[derive(Deserialize)]
struct CodexLimits {
    #[serde(default, deserialize_with = "lenient")]
    primary: Option<CodexWindow>,
    #[serde(default, deserialize_with = "lenient")]
    secondary: Option<CodexWindow>,
}

#[derive(Deserialize)]
struct CodexWindow {
    used_percent: f32,
    #[serde(default, deserialize_with = "lenient")]
    window_minutes: u32,
    #[serde(default, deserialize_with = "lenient")]
    resets_at: i64,
}

/// Lo de una línea de `~/.codex/sessions/…/rollout-….jsonl`: una respuesta, o
/// solo la carpeta (la primera). `session` la distingue de otra igual.
pub fn codex_turn(line: &str, session: u64) -> Option<Turn> {
    if !line.contains("\"token_count\"") && !line.contains("\"session_meta\"") {
        return None;
    }
    let l: CodexLine = serde_json::from_str(line).ok()?;
    let at = iso_secs(&l.timestamp)?;
    let p = l.payload;
    if p.kind != "token_count" {
        let folder = Some(clean(folder_name(&p.cwd), FOLDER_MAX)).filter(|f| !f.is_empty());
        return folder.is_some().then(|| Turn {
            at,
            folder,
            ..Turn::default()
        });
    }
    let limits = p.rate_limits.map_or(Vec::new(), |r| {
        let windows = [r.primary, r.secondary].into_iter().flatten();
        windows
            .map(|w| Limit {
                minutes: w.window_minutes,
                used: w.used_percent,
                resets_at: w.resets_at,
            })
            .collect()
    });
    let mut turn = Turn {
        at,
        limits,
        ..Turn::default()
    };
    if let Some(i) = p.info {
        let last = &i.last_token_usage;
        // La misma cuenta se repite cuando solo cambian los límites.
        turn.id = hash(&format!("{session}/{}", i.total_token_usage.total_tokens));
        turn.fresh = last.input_tokens.saturating_sub(last.cached_input_tokens) + last.output_tokens;
        turn.context = (last.total_tokens > 0 && i.model_context_window > 0).then_some(Context {
            used: last.total_tokens,
            size: i.model_context_window,
        });
    }
    Some(turn)
}

/// Lo que Claude Code apunta en `.claude.json` al mirar sus límites: cuándo fue
/// (segundos Unix) y los que dijo.
pub fn cached_limits(json: &[u8]) -> Option<(i64, Vec<Limit>)> {
    let notes: ClaudeNotes = serde_json::from_slice(json).ok()?;
    let said = notes.usage?;
    let all = &said["utilization"];
    let window = |key: &str, minutes: u32| {
        let w = &all[key];
        Some(Limit {
            minutes,
            used: w["utilization"].as_f64()? as f32,
            resets_at: iso_secs(w["resets_at"].as_str()?)?,
        })
    };
    let limits = [window("five_hour", 300), window("seven_day", 10_080)];
    Some((said["fetchedAtMs"].as_i64()? / 1000, limits.into_iter().flatten().collect()))
}

/// Lo demás del archivo (la cuenta, los proyectos) no se guarda.
#[derive(Deserialize)]
struct ClaudeNotes {
    #[serde(default, rename = "cachedUsageUtilization")]
    usage: Option<serde_json::Value>,
}

/// Si lo que contesta Claude Code es que hay que volver a entrar.
pub fn asks_to_sign_in(json: &[u8]) -> bool {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    let text = v["result"].as_str().unwrap_or("").to_lowercase();
    text.contains("authenticate") || text.contains("login")
}

/// Lo que tarda cada casilla de la cuenta (s).
const SLOT_S: i64 = 300;

/// Los tokens por ratos: con ellos se sabe cuántos van desde una hora.
#[derive(Debug, Default)]
pub struct Tally {
    slots: BTreeMap<i64, u64>,
    seen: HashSet<u64>,
}

impl Tally {
    pub fn add(&mut self, t: &Turn) {
        if t.fresh > 0 && self.seen.insert(t.id) {
            *self.slots.entry(t.at.div_euclid(SLOT_S)).or_default() += t.fresh;
        }
    }

    pub fn since(&self, from: i64) -> u64 {
        self.slots.range(from.div_euclid(SLOT_S)..).map(|(_, n)| n).sum()
    }
}

/// "840", "12k", "1.2M".
pub fn tokens_text(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=999_499 => format!("{}k", (n + 500) / 1000),
        _ => {
            let tenths = (n + 50_000) / 100_000;
            match (tenths / 10, tenths % 10) {
                (m, 0) => format!("{m}M"),
                (0..=99, _) => format!("{}M", crate::i18n::decimal(tenths as f64 / 10.0, 1)),
                (m, _) => format!("{m}M"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_you_gave_wins_from_the_made_one() {
        let made = r#"{"type":"ai-title","aiTitle":"Fix login","sessionId":"a"}"#;
        let given = r#"{"type":"custom-title","customTitle":"Shop","sessionId":"a"}"#;
        assert_eq!(claude_title(&format!("cut\n{made}\n{{}}")).as_deref(), Some("Fix login"));
        assert_eq!(claude_title(&format!("{given}\n{made}")).as_deref(), Some("Shop"));
        // Lo que se escribió no cuenta, aunque lo parezca.
        assert_eq!(claude_title(&format!("{{\"type\":\"user\",\"x\":{made}}}")), None);
        assert_eq!(codex_title(r#"{"id":"a","thread_name":" "}"#), None);
    }

    #[test]
    fn a_file_tells_its_session() {
        let id = "0199a213-81c0-7800-8aa1-bbab2a035a53";
        assert_eq!(session_of(id), hash(id));
        assert_eq!(session_of(&format!("rollout-2026-12-25T10-00-00-{id}")), hash(id));
        assert_eq!(session_of("rollout-ñ"), hash("rollout-ñ"));
    }

    const CLAUDE: &str = r#"{"parentUuid":"a","isSidechain":false,"type":"assistant","cwd":"C:\\Work\\demo","timestamp":"2026-12-25T20:15:30.250Z","message":{"id":"msg_1","model":"claude-opus-5-6","content":[{"type":"text","text":"Hello"}],"usage":{"input_tokens":2,"cache_creation_input_tokens":3000,"cache_read_input_tokens":180000,"output_tokens":500}}}"#;
    const CODEX: &str = r#"{"timestamp":"2026-12-25T20:15:30.250Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":813752,"cached_input_tokens":602752,"output_tokens":2639,"total_tokens":816391},"last_token_usage":{"input_tokens":55095,"cached_input_tokens":54144,"output_tokens":101,"total_tokens":55196},"model_context_window":258400},"rate_limits":{"primary":{"used_percent":70.5,"window_minutes":10080,"resets_at":1798900000},"secondary":null}}}"#;

    #[test]
    fn reads_when() {
        assert_eq!(iso_secs("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(iso_secs("2026-12-25T20:15:30.250Z"), Some(1_798_229_730));
        for bad in [
            "",
            "2026-12-25",
            "2026-13-25T20:15:30Z",
            "2026-12-25T20:15:30+01:00",
            "ñññññññññññññññZ",
        ] {
            assert_eq!(iso_secs(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_claude_answer_counts_once_and_without_the_cache() {
        let t = claude_turn(CLAUDE).unwrap();
        assert_eq!((t.fresh, t.folder.as_deref()), (3502, Some("demo")));
        assert_eq!(
            t.context,
            Some(Context {
                used: 183_002,
                size: 400_000
            })
        );
        let mut tally = Tally::default();
        for _ in 0..3 {
            tally.add(&t);
        }
        assert_eq!((tally.since(t.at - 60), tally.since(t.at + 600)), (3502, 0));
        // La de un ayudante suyo gasta, pero no es la conversación.
        let aside = claude_turn(&CLAUDE.replace("\"isSidechain\":false", "\"isSidechain\":true")).unwrap();
        assert_eq!((aside.fresh, aside.context), (3502, None));
        assert_eq!(claude_turn(&CLAUDE.replace("claude-opus-5-6", "<synthetic>")), None);
        assert_eq!(
            claude_turn(r#"{"type":"user","message":{"content":"\"usage\" \"assistant\""}}"#),
            None
        );
        assert_eq!(claude_turn("{\"usage\" \"assistant\""), None);
    }

    #[test]
    fn knows_how_much_fits() {
        for (model, used, size) in [
            ("claude-opus-5-6", 10, 400_000),
            ("claude-opus-4-7", 10, 400_000),
            ("claude-opus-4-6", 10, 200_000),
            ("claude-opus-4-20250514", 10, 200_000),
            ("claude-sonnet-5", 10, 400_000),
            ("claude-haiku-5-5", 10, 400_000),
            ("claude-3-5-sonnet-20241022", 10, 200_000),
            ("claude-sonnet-4-6", 250_000, 1_000_000),
            ("claude-fable-5-2", 500_000, 1_000_000),
            ("other", 10, 200_000),
        ] {
            assert_eq!(claude_window(model, used), size, "{model}");
        }
    }

    #[test]
    fn a_codex_answer_brings_its_limits() {
        let t = codex_turn(CODEX, 7).unwrap();
        assert_eq!(t.fresh, 951 + 101);
        assert_eq!(
            t.context,
            Some(Context {
                used: 55_196,
                size: 258_400
            })
        );
        assert_eq!(
            t.limits,
            [Limit {
                minutes: 10_080,
                used: 70.5,
                resets_at: 1_798_900_000
            }]
        );
        // La misma cuenta otra vez, y en otra conversación.
        assert_eq!(codex_turn(CODEX, 7).unwrap().id, t.id);
        assert_ne!(codex_turn(CODEX, 8).unwrap().id, t.id);
        let first = r#"{"timestamp":"2026-12-25T20:15:30Z","type":"session_meta","payload":{"id":"x","cwd":"C:\\Work\\demo"}}"#;
        assert_eq!(codex_turn(first, 7).unwrap().folder.as_deref(), Some("demo"));
        let only_limits = r#"{"timestamp":"2026-12-25T20:15:30Z","payload":{"type":"token_count","info":null,"rate_limits":null}}"#;
        assert_eq!(codex_turn(only_limits, 7).unwrap().fresh, 0);
    }

    #[test]
    fn limits_that_started_over_are_gone() {
        let l = |minutes, resets_at| Limit {
            minutes,
            used: 50.0,
            resets_at,
        };
        let live = live_limits(vec![l(10_080, 900), l(300, 700), l(60, 100)], 500);
        assert_eq!(live.iter().map(|l| l.minutes).collect::<Vec<_>>(), [300, 10_080]);
        let json = br#"{"oauthAccount":{"x":1},"cachedUsageUtilization":{"fetchedAtMs":1798237425746,"utilization":{
            "five_hour":{"utilization":3,"resets_at":"2025-02-01T16:00:00.5+00:00"},"seven_day":null}}}"#;
        let l = Limit {
            minutes: 300,
            used: 3.0,
            resets_at: 1_738_425_600,
        };
        assert_eq!(cached_limits(json), Some((1_798_237_425, vec![l])));
        assert_eq!(cached_limits(b"{}"), None);
        assert_eq!(cached_limits(br#"{"cachedUsageUtilization":null}"#), None);
        assert!(asks_to_sign_in(br#"{"result":"Failed to authenticate: run `claude auth login`"}"#));
        assert!(!asks_to_sign_in(b"{}") && !asks_to_sign_in(b"no"));
    }

    #[test]
    fn short_numbers() {
        let _en = crate::i18n::scoped(crate::i18n::Lang::En);
        for (n, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1k"),
            (12_400, "12k"),
            (999_499, "999k"),
            (999_500, "1M"),
            (1_240_000, "1.2M"),
            (123_400_000, "123M"),
        ] {
            assert_eq!(tokens_text(n), text);
        }
    }
}
