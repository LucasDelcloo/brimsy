//! Los ayudantes de IA (Claude Code, Codex…): qué están haciendo y cuándo
//! decírselo al usuario. Ellos avisan: en cada paso lanzan `notchi --helper`,
//! que solo pasa qué clase de paso es y el nombre de la carpeta. Lo que se
//! escribe, lo que contestan y el código no salen de ese proceso.

use crate::agent_hooks::Helper;
use crate::agent_step::tool_act;
use crate::settings::AgentSettings;
use crate::todo::lenient;
use serde::{Deserialize, Serialize};
use std::mem::{discriminant, Discriminant};

/// Sin noticias durante tanto, se da por terminado sin avisar (se cerró la
/// terminal, se interrumpió). Un comando largo puede tardar diez minutos.
const LOST_S: f64 = 20.0 * 60.0;
/// Un aviso que tuvo que esperar tanto ya no es noticia.
const LATE_S: f64 = 180.0;
const WHO_MAX: usize = 20;
pub(crate) const FOLDER_MAX: usize = 40;
/// Como mucho, tantas sesiones a la vez.
const SESSIONS: usize = 32;
/// Y tantos avisos esperando: más ya no se leerían.
const LATE_MAX: usize = 4;
/// Una herramienta del usuario que repite el mismo aviso de la misma sesión
/// antes de esto (s) no lo vuelve a dar: un bucle no llena la pantalla de
/// avisos ni de sonidos.
const REPEAT_S: f64 = 5.0;
/// Con varios a la vez se sigue al último con el que habló el usuario, y a ese
/// mientras no calle tanto; si no, la mascota saltaría de lo de uno a lo de
/// otro. Pensar o ejecutar algo un rato no es callarse.
const LEAD_S: f64 = 60.0;
/// Leer un archivo dura milisegundos: lo que se hizo se ve al menos este rato
/// antes de volver a pensar, o no se vería nada.
const SEEN_S: f64 = 1.5;
/// Dos pasos seguidos salen de procesos distintos y pueden llegar cambiados:
/// el que salió antes, por menos que esto (ms), ya no cuenta.
const SWAPPED_MS: u64 = 5000;
/// Las herramientas de una misma tanda empiezan juntas: se ve la que suele
/// tardar más, no la última.
const BATCH_S: f64 = 1.5;

/// Lo que hace un ayudante.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Act {
    Think,
    Read,
    Write,
    Run,
    Web,
    /// Espera una respuesta del usuario.
    Wait,
    Done,
    Fail,
    /// Interrumpido o cerrado: nada que contar.
    Gone,
}

/// Lo que llega a Notchi de un ayudante.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signal {
    pub who: String,
    pub session: u64,
    pub act: Act,
    #[serde(default)]
    pub folder: String,
    /// Cuándo salió (ms), para ordenarlos; 0 si no se sabe.
    #[serde(default)]
    pub at: u64,
    /// El usuario acaba de pedirle algo.
    #[serde(default)]
    pub asked: bool,
}

/// De lo que cuenta un ayudante, lo único que se lee. Cada uno lo llama a su
/// manera: `session_id`, `conversation_id` o `conversationId`.
#[derive(Deserialize)]
struct Hook {
    #[serde(alias = "hookEventName")]
    hook_event_name: String,
    #[serde(default, deserialize_with = "lenient")]
    session_id: String,
    /// Antigravity: la de un ayudante de otro, y la de quien lo mandó.
    #[serde(default, deserialize_with = "lenient", rename = "conversationId")]
    conversation: String,
    #[serde(default, deserialize_with = "lenient", rename = "rootConversationId")]
    root: String,
    #[serde(default, deserialize_with = "lenient")]
    cwd: String,
    /// Cursor y Antigravity: las carpetas abiertas.
    #[serde(default, deserialize_with = "lenient", alias = "workspacePaths")]
    workspace_roots: Vec<String>,
    #[serde(default, deserialize_with = "lenient")]
    tool_name: String,
    #[serde(default, deserialize_with = "lenient", rename = "toolCall")]
    tool_call: Option<ToolCall>,
    #[serde(default, deserialize_with = "lenient")]
    tool_input: Option<Input>,
    #[serde(default, deserialize_with = "lenient")]
    notification_type: String,
    /// Cómo acabó: Cursor (`status`) y Antigravity.
    #[serde(default, deserialize_with = "lenient")]
    status: String,
    #[serde(default, deserialize_with = "lenient", rename = "terminationReason")]
    ended: String,
    #[serde(default, deserialize_with = "lenient", rename = "fullyIdle")]
    idle: Option<bool>,
    /// Copilot: si seguirá solo después de un error.
    #[serde(default, deserialize_with = "lenient")]
    recoverable: Option<bool>,
    #[serde(default, deserialize_with = "lenient")]
    background_tasks: Vec<Task>,
    /// Solo lo manda Cursor, que también lanza los hooks de Claude Code.
    #[serde(default, deserialize_with = "lenient")]
    cursor_version: Option<String>,
    /// Hermes: lo que es solo de ese momento.
    #[serde(default, deserialize_with = "lenient")]
    extra: Option<Extra>,
}

#[derive(Default, Deserialize)]
struct Extra {
    /// Dónde habla con el usuario; `subagent`, un ayudante del suyo.
    #[serde(default, deserialize_with = "lenient")]
    platform: String,
    #[serde(default, deserialize_with = "lenient")]
    failed: bool,
    #[serde(default, deserialize_with = "lenient")]
    interrupted: bool,
}

#[derive(Deserialize)]
struct ToolCall {
    #[serde(default, deserialize_with = "lenient")]
    name: String,
    #[serde(default, deserialize_with = "lenient")]
    args: Option<Input>,
}

/// La orden de la terminal, para saber si lee o compila: se mira aquí y no
/// sale de este proceso.
#[derive(Deserialize)]
struct Input {
    #[serde(default, deserialize_with = "lenient", alias = "CommandLine")]
    command: String,
}

#[derive(Deserialize)]
struct Task {
    #[serde(default, deserialize_with = "lenient", rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "lenient")]
    agent_type: String,
    #[serde(default, deserialize_with = "lenient")]
    status: String,
}

/// Quién es un ayudante: uno de los que Brimsy sabe conectar, u otro (una
/// herramienta del usuario), por la clave de su nombre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Built(Helper),
    Own(u64),
}

impl Who {
    /// El de un paso o un aviso, que llega con su nombre en letras.
    pub fn of(name: &str) -> Who {
        Helper::of(name).map_or_else(|| Who::Own(own_key(name)), Who::Built)
    }
}

impl From<Helper> for Who {
    fn from(h: Helper) -> Who {
        Who::Built(h)
    }
}

/// La clave de un ayudante que no es de serie: da igual cómo se escriba.
pub fn own_key(id: &str) -> u64 {
    hash(&id.to_ascii_lowercase())
}

/// Si `c` se puede enseñar. Fuera los de control y los que no se ven o cambian
/// el sentido de lectura, con los que un nombre puede hacerse pasar por otro.
pub(crate) fn visible(c: char) -> bool {
    !c.is_control()
        && !matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

impl Signal {
    /// El paso que describe el JSON de un hook de `who`. `None` si no hay
    /// nada que contar.
    pub fn from_hook(who: &str, json: &[u8]) -> Option<Signal> {
        // PowerShell, con el que Cursor lanza los suyos, pone una marca delante.
        let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json);
        let h: Hook = serde_json::from_slice(json).ok()?;
        if who == "claude" && h.cursor_version.is_some() {
            // Lo que hace Cursor no lo hizo Claude Code.
            return None;
        }
        if who == "hermes" && h.session_id.is_empty() {
            // Sin saber de cuál es, se quedaría esperando para siempre.
            return None;
        }
        let extra = h.extra.as_ref();
        let sub = extra.is_some_and(|e| e.platform == "subagent");
        let tool = h.tool_call.as_ref().map_or(h.tool_name.as_str(), |t| &t.name);
        let input = h.tool_call.as_ref().and_then(|t| t.args.as_ref()).or(h.tool_input.as_ref());
        let step = || tool_act(tool, input.map_or("", |i| &i.command));
        let act = match h.hook_event_name.as_str() {
            "UserPromptSubmit" | "beforeSubmitPrompt" | "PreInvocation" => Act::Think,
            "PreToolUse" => step()?,
            // Acabó lo que hacía: vuelve a pensar.
            "PostToolBatch" => Act::Think,
            // Estos ya avisan antes de cada herramienta.
            "PostToolUse" if matches!(who, "codex" | "junie" | "droid") => Act::Think,
            // Un ayudante de Droid acabó: deja de verse, sin aviso.
            "SubagentStop" if who == "droid" => Act::Gone,
            // Los que solo avisan después: lo que acaban de hacer. Si era
            // preguntar, ya le contestaron.
            "PostToolUse" | "postToolUse" => match step() {
                None | Some(Act::Wait) => Act::Think,
                Some(act) => act,
            },
            "PermissionRequest" => Act::Wait,
            "Notification" => match h.notification_type.as_str() {
                "permission_prompt" | "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => Act::Wait,
                // Un minuto parado sin haber dicho que acabó: lo interrumpieron.
                "idle_prompt" => Act::Gone,
                _ => return None,
            },
            // Con agentes trabajando detrás, todavía no acabó: seguirá solo.
            "Stop"
                if h.background_tasks.iter().any(|t| {
                    matches!(t.kind.as_str(), "subagent" | "workflow")
                        // Qwen Code no dice la clase, sino cuál es y cómo va.
                        || (who == "qwen" && !t.agent_type.is_empty() && t.status == "running")
                }) =>
            {
                Act::Think
            }
            // Antigravity: el que acabó es un ayudante del suyo, o quedan
            // cosas en marcha.
            "Stop" if (!h.root.is_empty() && h.root != h.conversation) || h.idle == Some(false) => Act::Think,
            "Stop" | "stop" => match (h.status.as_str(), h.ended.as_str()) {
                ("error", _) | (_, "ERROR") => Act::Fail,
                ("aborted", _) | (_, "USER_CANCELED") => Act::Gone,
                _ => Act::Done,
            },
            "ErrorOccurred" if h.recoverable == Some(true) => return None,
            "StopFailure" | "ErrorOccurred" => Act::Fail,
            "Interrupt" | "SessionEnd" | "sessionEnd" => Act::Gone,
            // Hermes. El del final es el de cada respuesta, no el de la sesión.
            "pre_llm_call" | "post_tool_call" | "on_human_input_resolved" => Act::Think,
            "on_tool_start" => step()?,
            "on_human_input_request" => Act::Wait,
            "on_session_end" => match extra {
                Some(e) if sub || e.interrupted => Act::Gone,
                Some(e) if e.failed => Act::Fail,
                _ => Act::Done,
            },
            _ => return None,
        };
        let named = |s: &&String| !s.is_empty();
        let session = [&h.root, &h.conversation, &h.session_id].into_iter().find(named);
        // La de Hermes es la de su servicio, no la del trabajo.
        let folder = std::iter::once(&h.cwd)
            .chain(&h.workspace_roots)
            .find(|f| named(f) && who != "hermes");
        Some(Signal {
            who: display_name(who),
            session: hash(session.map_or("", |s| s)),
            act,
            folder: clean(folder_name(folder.map_or("", |s| s)), FOLDER_MAX),
            at: 0,
            asked: match h.hook_event_name.as_str() {
                "UserPromptSubmit" | "beforeSubmitPrompt" => true,
                "pre_llm_call" => !sub,
                _ => false,
            },
        })
    }

    /// Para un ayudante sin hooks: `--helper <who> --event <event>`. Con otra
    /// `session` es otro trabajo (otra mascota); de `folder` solo queda su
    /// último nombre.
    pub fn from_event(who: &str, event: &str, session: Option<&str>, folder: &str) -> Option<Signal> {
        let act = match event {
            "working" => Act::Think,
            "reading" => Act::Read,
            "writing" => Act::Write,
            "running" => Act::Run,
            "searching" => Act::Web,
            "waiting" => Act::Wait,
            "done" => Act::Done,
            "failed" => Act::Fail,
            "stopped" => Act::Gone,
            _ => return None,
        };
        Some(Signal {
            who: display_name(who),
            session: match session {
                Some(s) => hash(&format!("{who}\0{s}")),
                None => hash(who),
            },
            act,
            folder: clean(folder_name(folder), FOLDER_MAX),
            at: 0,
            asked: false,
        })
    }

    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Lo que mandó otro proceso: se acorta y se limpia también aquí.
    pub fn decode(bytes: &[u8]) -> Option<Signal> {
        let s: Signal = serde_json::from_slice(bytes).ok()?;
        let who = clean(&s.who, WHO_MAX);
        let folder = clean(&s.folder, FOLDER_MAX);
        (!who.is_empty()).then_some(Signal { who, folder, ..s })
    }
}

/// El nombre que se enseña: `claude` es Claude, `my-bot` es My-bot.
fn display_name(who: &str) -> String {
    let who = clean(who, WHO_MAX);
    let mut c = who.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub(crate) fn clean(s: &str, max: usize) -> String {
    let kept: String = s.chars().filter(|c| visible(*c)).take(max).collect();
    kept.trim().to_string()
}

pub(crate) fn folder_name(cwd: &str) -> &str {
    cwd.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("")
}

/// FNV-1a: la sesión solo hace falta para distinguirla de otra.
pub fn hash(s: &str) -> u64 {
    s.bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Lo que se le dice al usuario.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub who: String,
    pub folder: String,
    pub kind: NoticeKind,
    /// Quién, para su mascota: `who` es lo que se lee y puede ser otro nombre.
    pub from: Who,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// Acabó, y los segundos que tardó si se sabe cuándo empezó.
    Done(Option<u32>),
    Fail,
    Wait,
    /// No se pudo conectar: no está, o su archivo no se entiende.
    NotFound,
    Unreadable,
}

impl NoticeKind {
    pub fn allowed(self, cfg: &AgentSettings) -> bool {
        match self {
            NoticeKind::Done(_) | NoticeKind::Fail => cfg.done,
            NoticeKind::Wait => cfg.waits,
            NoticeKind::NotFound | NoticeKind::Unreadable => true,
        }
    }
}

struct Work {
    who: String,
    session: u64,
    folder: String,
    act: Act,
    /// Desde cuándo hace eso, y desde cuándo trabaja.
    began: f64,
    since: f64,
    last: f64,
    /// Lo que hizo justo antes, si aún se tiene que ver, y hasta cuándo.
    tail: Option<(Act, f64)>,
    at: u64,
}

/// En qué está un ayudante, para su página.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// Lo que hace; `None`, no trabaja.
    pub act: Option<Act>,
    /// Desde cuándo trabaja, o cuándo acabó.
    pub since: f64,
    pub folder: String,
    /// Las conversaciones en las que trabaja a la vez.
    pub busy: usize,
}

/// De las herramientas de una tanda, la que se ve: la de más.
pub fn weight(act: Act) -> u8 {
    match act {
        Act::Read => 1,
        Act::Write => 2,
        Act::Web => 3,
        Act::Run => 4,
        _ => 0,
    }
}

impl Work {
    fn turn(&mut self, act: Act, now: f64) {
        self.last = now;
        let together = now - self.began < BATCH_S && (1..weight(self.act)).contains(&weight(act));
        if self.act == act || together {
            return;
        }
        let seen = self.began + SEEN_S;
        let tool = matches!(self.act, Act::Read | Act::Write | Act::Run | Act::Web);
        self.tail = (act == Act::Think && tool && now < seen).then_some((self.act, seen));
        self.act = act;
        self.began = now;
    }

    fn shown(&self, now: f64) -> Act {
        self.tail.filter(|(_, until)| now < *until).map_or(self.act, |(act, _)| act)
    }
}

/// Los ayudantes que trabajan ahora, y el aviso que espera su turno.
#[derive(Default)]
pub struct Agents {
    works: Vec<Work>,
    late: Vec<(Notice, u64, f64)>,
    /// A quién se sigue.
    lead: Option<u64>,
    /// Los avisos recién dados de las herramientas del usuario: de qué sesión,
    /// cuál y cuándo.
    said: Vec<(u64, Discriminant<NoticeKind>, f64)>,
    /// Cuándo acabó cada uno por última vez, y en qué carpeta.
    ended: Vec<(Who, String, f64)>,
}

impl Agents {
    /// Un paso de un ayudante, y lo que hay que decir de él, si algo.
    pub fn on(&mut self, s: &Signal, now: f64, cfg: &AgentSettings) -> Option<Notice> {
        self.works.retain(|w| now - w.last < LOST_S);
        let at = self.works.iter().position(|w| w.session == s.session && w.who == s.who);
        // Una herramienta que ya acabó no vuelve a empezar.
        let over = |w: &Work| w.act == Act::Think && (1..SWAPPED_MS).contains(&w.at.saturating_sub(s.at));
        if weight(s.act) > 0 && s.at > 0 && at.is_some_and(|i| over(&self.works[i])) {
            return None;
        }
        // Siguió, o contestó el usuario: lo que esperaba ya no es verdad.
        // Repetir lo mismo no lo desmiente.
        let same = |k: NoticeKind| {
            matches!(
                (k, s.act),
                (NoticeKind::Done(_), Act::Done) | (NoticeKind::Fail, Act::Fail) | (NoticeKind::Wait, Act::Wait)
            )
        };
        self.late.retain(|(n, session, _)| *session != s.session || same(n.kind));
        let leads = |w: &Work| Some(w.session) == self.lead && now - w.last < LEAD_S;
        if s.asked || !self.works.iter().any(leads) {
            self.lead = Some(s.session);
        }
        let kind = match s.act {
            Act::Done | Act::Fail | Act::Gone => {
                let who = Who::of(&s.who);
                self.ended.retain(|(w, _, _)| *w != who);
                self.ended.truncate(SESSIONS);
                self.ended.push((who, s.folder.clone(), now));
                let took = at.map(|i| (now - self.works.remove(i).since) as u32);
                match s.act {
                    Act::Done if took.is_some_and(|t| t < cfg.done_after_s) => return None,
                    Act::Done => NoticeKind::Done(took),
                    Act::Fail => NoticeKind::Fail,
                    _ => return None,
                }
            }
            act => {
                let was = match at {
                    Some(i) => {
                        let w = &mut self.works[i];
                        let was = w.act;
                        w.turn(act, now);
                        if !s.folder.is_empty() {
                            w.folder.clone_from(&s.folder);
                        }
                        w.at = w.at.max(s.at);
                        if s.at + SWAPPED_MS < w.at {
                            // El reloj del PC se atrasó.
                            w.at = s.at;
                        }
                        Some(was)
                    }
                    None => {
                        if self.works.len() == SESSIONS {
                            self.works.remove(0);
                        }
                        self.works.push(Work {
                            who: s.who.clone(),
                            session: s.session,
                            folder: s.folder.clone(),
                            act,
                            began: now,
                            since: now,
                            last: now,
                            tail: None,
                            at: s.at,
                        });
                        None
                    }
                };
                if act != Act::Wait || was == Some(Act::Wait) {
                    return None;
                }
                NoticeKind::Wait
            }
        };
        let from = Who::of(&s.who);
        if !kind.allowed(cfg) || (matches!(from, Who::Own(_)) && self.repeated(s.session, kind, now)) {
            return None;
        }
        Some(Notice {
            who: s.who.clone(),
            folder: s.folder.clone(),
            kind,
            from,
        })
    }

    /// Si ese aviso de esa sesión ya se dio hace un momento; si no, se apunta.
    fn repeated(&mut self, session: u64, kind: NoticeKind, now: f64) -> bool {
        self.said.retain(|(_, _, at)| now - at < REPEAT_S);
        let kind = discriminant(&kind);
        if self.said.iter().any(|(s, k, _)| *s == session && *k == kind) {
            return true;
        }
        if self.said.len() == SESSIONS {
            self.said.remove(0);
        }
        self.said.push((session, kind, now));
        false
    }

    /// Lo de `who` se olvida: se apagó o se quitó.
    pub fn forget(&mut self, who: Who) {
        self.works.retain(|w| Who::of(&w.who) != who);
        self.late.retain(|(n, _, _)| n.from != who);
        self.ended.retain(|(w, _, _)| *w != who);
    }

    /// En qué está `who`: en la conversación que espera al usuario, o en la
    /// última que se movió; si no trabaja, cuándo acabó. `None` si no se supo
    /// nada de él.
    pub fn status(&self, who: Who, now: f64) -> Option<Status> {
        let live = || self.works.iter().filter(|w| now - w.last < LOST_S && Who::of(&w.who) == who);
        let first = live().max_by(|a, b| (a.act == Act::Wait).cmp(&(b.act == Act::Wait)).then(a.last.total_cmp(&b.last)));
        if let Some(w) = first {
            return Some(Status {
                act: Some(w.shown(now)),
                since: w.since,
                folder: w.folder.clone(),
                busy: live().count(),
            });
        }
        let (_, folder, at) = self.ended.iter().find(|(w, _, _)| *w == who)?;
        Some(Status {
            act: None,
            since: *at,
            folder: folder.clone(),
            busy: 0,
        })
    }

    /// Ahora no se podía enseñar: se guarda, uno por sesión.
    pub fn later(&mut self, n: Notice, session: u64, now: f64) {
        self.late.retain(|(_, s, _)| *s != session);
        if self.late.len() == LATE_MAX {
            self.late.remove(0);
        }
        self.late.push((n, session, now));
    }

    /// El aviso que más esperó, si sigue siendo noticia; antes, el de quien
    /// necesita al usuario.
    pub fn take_late(&mut self, now: f64) -> Option<Notice> {
        self.late.retain(|(_, _, at)| now - at < LATE_S);
        let first = self.late.iter().position(|(n, _, _)| n.kind == NoticeKind::Wait).unwrap_or(0);
        (first < self.late.len()).then(|| self.late.remove(first).0)
    }

    /// Lo que hace el que espera al usuario; si ninguno, el que se sigue, y
    /// si ya acabó, el que se movió el último.
    pub fn doing(&self, now: f64) -> Option<Act> {
        self.leading(now, None).map(|(_, act)| act)
    }

    /// Lo mismo, y quién es. Con `first`, ese por delante de los demás.
    pub fn leading(&self, now: f64, first: Option<Who>) -> Option<(&str, Act)> {
        let live = || self.works.iter().filter(|w| now - w.last < LOST_S);
        let is_first = |w: &&Work| first == Some(Who::of(&w.who));
        let first = live().filter(is_first).max_by(|a, b| a.last.total_cmp(&b.last));
        let waits = live().find(|w| w.act == Act::Wait);
        let lead = || live().find(|w| Some(w.session) == self.lead);
        let last = || live().max_by(|a, b| a.last.total_cmp(&b.last));
        first.or(waits).or_else(lead).or_else(last).map(|w| (w.who.as_str(), w.shown(now)))
    }

    /// Lo que hace cada uno, en el orden en que empezaron.
    pub fn all(&self, now: f64) -> impl Iterator<Item = (u64, &str, Act)> {
        let live = self.works.iter().filter(move |w| now - w.last < LOST_S);
        live.map(move |w| (w.session, w.who.as_str(), w.shown(now)))
    }

    /// Cuándo hay que volver a mirar aunque nadie avise.
    pub fn next_change(&self, now: f64) -> Option<f64> {
        let tails = self.works.iter().filter_map(|w| w.tail).map(|(_, until)| until);
        tails.filter(|until| now < *until).min_by(f64::total_cmp)
    }
}

/// "45 s", "4 min", "1 h 5 min".
pub fn took_text(secs: u32) -> String {
    match (secs / 3600, secs / 60 % 60) {
        (0, 0) => format!("{secs} s"),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(json: &str) -> Option<Act> {
        Signal::from_hook("claude", json.as_bytes()).map(|s| s.act)
    }

    fn sig(session: u64, act: Act) -> Signal {
        Signal {
            who: "Claude".into(),
            session,
            act,
            folder: "notes".into(),
            at: 0,
            asked: false,
        }
    }

    #[test]
    fn goes_back_to_thinking_when_the_tool_ends() {
        assert_eq!(hook(r#"{"hook_event_name":"PostToolBatch","tool_calls":[]}"#), Some(Act::Think));
        assert_eq!(hook(r#"{"hook_event_name":"Interrupt","source":"user"}"#), Some(Act::Gone));
        let codex = br#"{"hook_event_name":"PostToolUse","tool_name":"Bash"}"#;
        assert_eq!(Signal::from_hook("codex", codex).unwrap().act, Act::Think);
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&sig(1, Act::Run), 0.0, &cfg);
        a.on(&sig(1, Act::Think), 60.0, &cfg);
        assert_eq!((a.doing(60.0), a.next_change(60.0)), (Some(Act::Think), None));
    }

    #[test]
    fn a_very_short_step_is_still_seen() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&sig(1, Act::Think), 0.0, &cfg);
        a.on(&sig(1, Act::Read), 1.0, &cfg);
        a.on(&sig(1, Act::Think), 1.02, &cfg);
        a.on(&sig(1, Act::Think), 1.1, &cfg);
        assert_eq!((a.doing(1.2), a.next_change(1.2)), (Some(Act::Read), Some(1.0 + SEEN_S)));
        assert_eq!(a.doing(1.0 + SEEN_S), Some(Act::Think));
        // Lo siguiente no espera, y una pregunta tampoco.
        a.on(&sig(1, Act::Read), 5.0, &cfg);
        a.on(&sig(1, Act::Think), 5.02, &cfg);
        a.on(&sig(1, Act::Run), 5.1, &cfg);
        assert_eq!((a.doing(5.1), a.next_change(5.1)), (Some(Act::Run), None));
        a.on(&sig(1, Act::Wait), 5.2, &cfg);
        assert_eq!(a.doing(5.2), Some(Act::Wait));
    }

    #[test]
    fn of_tools_that_start_together_the_long_one_is_seen() {
        let cfg = AgentSettings::default();
        let at = |act, at| Signal { at, ..sig(1, act) };
        for order in [[Act::Run, Act::Read], [Act::Read, Act::Run]] {
            let mut a = Agents::default();
            a.on(&at(Act::Think, 100_000), 0.0, &cfg);
            a.on(&at(order[0], 105_000), 5.0, &cfg);
            a.on(&at(order[1], 104_990), 5.01, &cfg);
            assert_eq!(a.doing(30.0), Some(Act::Run), "{order:?}");
            // Si después empieza otra, es que la larga acabó.
            a.on(&at(Act::Read, 140_000), 40.0, &cfg);
            assert_eq!(a.doing(40.0), Some(Act::Read));
        }
    }

    #[test]
    fn follows_the_one_the_user_talked_to() {
        let cfg = AgentSettings::default();
        let asked = Signal::from_hook("claude", br#"{"hook_event_name":"UserPromptSubmit","session_id":"b"}"#).unwrap();
        assert!(asked.asked && Signal::decode(asked.encode().as_bytes()).unwrap().asked);
        let mut a = Agents::default();
        a.on(&sig(1, Act::Run), 0.0, &cfg);
        a.on(&asked, 1.0, &cfg);
        a.on(&sig(1, Act::Write), 2.0, &cfg);
        assert_eq!(a.doing(2.0), Some(Act::Think));
    }

    #[test]
    fn steps_that_arrive_swapped_do_not_stick() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        let at = |act, at| Signal { at, ..sig(1, act) };
        a.on(&at(Act::Think, 100_000), 0.0, &cfg);
        a.on(&at(Act::Think, 110_020), 10.0, &cfg);
        a.on(&at(Act::Read, 110_000), 10.01, &cfg);
        assert_eq!(a.doing(10.02), Some(Act::Think), "leer ya había acabado");
        a.on(&at(Act::Run, 111_000), 11.0, &cfg);
        assert_eq!(a.doing(11.0), Some(Act::Run));
        // Si el reloj del PC se atrasó, no se queda sordo.
        a.on(&at(Act::Write, 50_000), 15.0, &cfg);
        assert_eq!(a.doing(15.0), Some(Act::Write));
        a.on(&at(Act::Gone, 49_999), 16.0, &cfg);
        assert_eq!(a.doing(16.0), None, "acabar siempre cuenta");
    }

    #[test]
    fn reads_the_step_and_nothing_else() {
        let s = Signal::from_hook(
            "claude",
            br#"{"session_id":"abc","cwd":"C:\\work\\my-app\\","hook_event_name":"UserPromptSubmit","prompt":"a secret","permission_mode":"default"}"#,
        )
        .unwrap();
        assert_eq!((s.who.as_str(), s.act, s.folder.as_str()), ("Claude", Act::Think, "my-app"));
        assert!(!s.encode().contains("secret") && !s.encode().contains("work"));
        assert_eq!(Signal::decode(s.encode().as_bytes()), Some(s));
    }

    #[test]
    fn what_hermes_tells() {
        let of = |event: &str, session: &str, extra: &str| {
            let json = format!(
                r#"{{"hook_event_name":"{event}","tool_name":"terminal","tool_input":{{"command":"cargo build"}},"session_id":"{session}","cwd":"C:\\hermes","profile":"default","extra":{extra}}}"#
            );
            Signal::from_hook("hermes", json.as_bytes())
        };
        let act = |event: &str, extra: &str| of(event, "s1", extra).map(|s| s.act);
        let asked = of(
            "pre_llm_call",
            "s1",
            r#"{"user_message":"a secret","platform":"cli","conversation_history":[1]}"#,
        )
        .unwrap();
        assert_eq!(
            (asked.who.as_str(), asked.act, asked.asked, asked.folder.as_str()),
            ("Hermes", Act::Think, true, "")
        );
        assert!(!asked.encode().contains("secret"));
        assert!(!of("pre_llm_call", "s2", r#"{"platform":"subagent"}"#).unwrap().asked);
        assert_eq!(act("on_tool_start", "{}"), tool_act("Bash", "cargo build"));
        assert_eq!(act("post_tool_call", "{}"), Some(Act::Think));
        assert_eq!(act("on_human_input_request", r#"{"kind":"approval"}"#), Some(Act::Wait));
        assert_eq!(act("on_human_input_resolved", "null"), Some(Act::Think));
        assert_eq!(
            act("on_session_end", r#"{"completed":true,"failed":false,"interrupted":false}"#),
            Some(Act::Done)
        );
        assert_eq!(act("on_session_end", r#"{"completed":false,"failed":true}"#), Some(Act::Fail));
        assert_eq!(act("on_session_end", r#"{"completed":false,"interrupted":true}"#), Some(Act::Gone));
        assert_eq!(
            act("on_session_end", r#"{"completed":true,"platform":"subagent"}"#),
            Some(Act::Gone),
            "no es la respuesta del usuario"
        );
        assert_eq!(of("on_human_input_request", "", "{}"), None);
    }

    #[test]
    fn what_cursor_does_is_not_claude_codes() {
        let step = r#"{"hook_event_name":"stop","cursor_version":"3.3.16","conversation_id":"a"}"#;
        assert_eq!(hook(step), None);
        assert_eq!(hook(r#"{"hook_event_name":"Stop","cursor_version":"3.3.16"}"#), None);
        assert_eq!(hook(r#"{"hook_event_name":"Stop"}"#), Some(Act::Done));
    }

    #[test]
    fn every_tool_has_its_act() {
        let tool = |t: &str| {
            hook(&format!(
                r#"{{"hook_event_name":"PreToolUse","tool_name":"{t}","tool_input":{{"command":"x"}}}}"#
            ))
            .unwrap()
        };
        assert_eq!(tool("Grep"), Act::Read);
        assert_eq!(tool("Edit"), Act::Write);
        assert_eq!(tool("PowerShell"), Act::Run);
        assert_eq!(tool("WebSearch"), Act::Web);
        assert_eq!(tool("AskUserQuestion"), Act::Wait);
        assert_eq!(tool("mcp__github__list"), Act::Read);
        let cat = br#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"cat secret.txt"}}"#;
        let s = Signal::from_hook("claude", cat).unwrap();
        assert_eq!(s.act, Act::Read);
        assert!(!s.encode().contains("secret"), "la orden no sale");
        assert_eq!(hook(r#"{"hook_event_name":"PreToolUse","tool_name":"TodoWrite"}"#), None, "papeleo");
    }

    #[test]
    fn done_waiting_and_failing() {
        assert_eq!(hook(r#"{"hook_event_name":"Stop","background_tasks":[]}"#), Some(Act::Done));
        let bg = |t: &str| {
            hook(&format!(
                r#"{{"hook_event_name":"Stop","background_tasks":[{{"type":"{t}","status":"running"}}]}}"#
            ))
        };
        assert_eq!(bg("shell"), Some(Act::Done), "un servidor encendido no es trabajo a medias");
        assert_eq!(bg("subagent"), Some(Act::Think), "seguirá solo");
        assert_eq!(hook(r#"{"hook_event_name":"StopFailure","error":"rate_limit"}"#), Some(Act::Fail));
        let note = |t: &str| hook(&format!(r#"{{"hook_event_name":"Notification","notification_type":"{t}"}}"#));
        assert_eq!(note("permission_prompt"), Some(Act::Wait));
        assert_eq!(note("idle_prompt"), Some(Act::Gone));
        assert_eq!(note("auth_success"), None);
        assert_eq!(hook(r#"{"hook_event_name":"PreCompact"}"#), None);
        assert_eq!(hook("not json"), None);
    }

    #[test]
    fn an_odd_field_does_not_lose_the_step() {
        let odd = r#"{"hook_event_name":"Stop","cwd":null,"session_id":7,"status":null,"background_tasks":null}"#;
        assert_eq!(hook(odd), Some(Act::Done));
    }

    #[test]
    fn what_cursor_tells() {
        let cursor = |rest: &str| {
            let json = format!(
                r#"{{"conversation_id":"c1","session_id":"c1","cursor_version":"3.3.16","user_email":null,"workspace_roots":["/c:/work/notes"],{rest}}}"#
            );
            Signal::from_hook("cursor", json.as_bytes())
        };
        let s = cursor(r#""hook_event_name":"beforeSubmitPrompt","prompt":"secret""#).unwrap();
        assert_eq!((s.who.as_str(), s.act, s.folder.as_str()), ("Cursor", Act::Think, "notes"));
        assert!(!s.encode().contains("secret"));
        let act = |rest: &str| cursor(rest).map(|s| s.act);
        assert_eq!(act(r#""hook_event_name":"postToolUse","tool_name":"Shell""#), Some(Act::Run));
        assert_eq!(act(r#""hook_event_name":"stop","status":"completed""#), Some(Act::Done));
        assert_eq!(act(r#""hook_event_name":"stop","status":"aborted""#), Some(Act::Gone));
        assert_eq!(act(r#""hook_event_name":"stop","status":"error""#), Some(Act::Fail));
        assert_eq!(act(r#""hook_event_name":"sessionEnd""#), Some(Act::Gone));
        let marked = "\u{feff}{\"hook_event_name\":\"stop\"}\r\n";
        assert!(Signal::from_hook("cursor", marked.as_bytes()).is_some());
    }

    #[test]
    fn what_copilot_tells() {
        let act = |json: &str| Signal::from_hook("copilot", json.as_bytes()).map(|s| s.act);
        let post = |t: &str| act(&format!(r#"{{"hook_event_name":"PostToolUse","tool_name":"{t}"}}"#));
        assert_eq!(post("view"), Some(Act::Read));
        assert_eq!(post("replace_string_in_file"), Some(Act::Write));
        assert_eq!(post("web_fetch"), Some(Act::Web));
        assert_eq!(post("ask_user"), Some(Act::Think), "ya le contestaron");
        let error = |r: bool| act(&format!(r#"{{"hook_event_name":"ErrorOccurred","recoverable":{r}}}"#));
        assert_eq!((error(true), error(false)), (None, Some(Act::Fail)));
    }

    #[test]
    fn what_antigravity_tells() {
        let anti = |rest: &str| {
            let json = format!(r#"{{"conversationId":"a","workspacePaths":["C:\\work\\notes"],"cwd":"",{rest}}}"#);
            Signal::from_hook("antigravity", json.as_bytes()).unwrap()
        };
        let s = anti(r#""hookEventName":"PreToolUse","toolCall":{"id":"1","name":"run_command","args":{}}"#);
        assert_eq!((s.who.as_str(), s.act, s.folder.as_str()), ("Antigravity", Act::Run, "notes"));
        let stop = |rest: &str| anti(&format!(r#""hookEventName":"Stop",{rest}"#)).act;
        assert_eq!(stop(r#""terminationReason":"NO_TOOL_CALL","fullyIdle":true"#), Act::Done);
        assert_eq!(stop(r#""terminationReason":"NO_TOOL_CALL","fullyIdle":false"#), Act::Think);
        assert_eq!(stop(r#""terminationReason":"USER_CANCELED""#), Act::Gone);
        assert_eq!(stop(r#""terminationReason":"ERROR""#), Act::Fail);
        // Uno de sus ayudantes acabó: es la misma sesión, y sigue.
        let sub = anti(r#""hookEventName":"Stop","rootConversationId":"main""#);
        let main = anti(r#""hookEventName":"PreInvocation","rootConversationId":"main""#);
        assert_eq!((sub.act, sub.session), (Act::Think, main.session));
    }

    #[test]
    fn a_plain_event_works_for_any_other_helper() {
        let s = Signal::from_event("my-bot", "done", None, "").unwrap();
        assert_eq!((s.who.as_str(), s.act), ("My-bot", Act::Done));
        assert_eq!(Signal::from_event("my-bot", "dancing", None, ""), None);
    }

    #[test]
    fn qwen_code() {
        let act = |json: &str| Signal::from_hook("qwen", json.as_bytes()).map(|s| s.act);
        let tool = |name: &str| act(&format!(r#"{{"hook_event_name":"PreToolUse","tool_name":"{name}"}}"#));
        assert_eq!(tool("run_shell_command"), Some(Act::Run));
        assert_eq!(tool("write_file"), Some(Act::Write));
        assert_eq!(tool("read_file"), Some(Act::Read));
        assert_eq!(tool("grep_search"), Some(Act::Read));
        assert_eq!(tool("web_fetch"), Some(Act::Web));
        assert_eq!(tool("ask_user_question"), Some(Act::Wait));
        let stop = r#"{"hook_event_name":"Stop","background_tasks":[{"id":"1","status":"running","agent_type":"x"}]}"#;
        assert_eq!(act(stop), Some(Act::Think));
        assert_eq!(act(&stop.replace("running", "completed")), Some(Act::Done));
    }

    #[test]
    fn junie() {
        let json = r#"{"hook_event_name":"PreToolUse","session_id":"s","cwd":"C:\\w\\app","tool_name":"apply_patch"}"#;
        let s = Signal::from_hook("junie", json.as_bytes()).unwrap();
        assert_eq!((s.who.as_str(), s.act, s.folder.as_str()), ("Junie", Act::Write, "app"));
        let after = json.replace("PreToolUse", "PostToolUse");
        assert_eq!(Signal::from_hook("junie", after.as_bytes()).unwrap().act, Act::Think);
    }

    #[test]
    fn factory_droid() {
        let act = |json: &str| Signal::from_hook("droid", json.as_bytes()).map(|s| s.act);
        let tool = |name: &str| act(&format!(r#"{{"hook_event_name":"PreToolUse","tool_name":"{name}"}}"#));
        assert_eq!(tool("Execute"), Some(Act::Run));
        assert_eq!(tool("Create"), Some(Act::Write));
        assert_eq!(tool("FetchUrl"), Some(Act::Web));
        assert_eq!(tool("AskUser"), Some(Act::Wait));
        assert_eq!(tool("Task"), None);
        assert_eq!(act(r#"{"hook_event_name":"SubagentStop"}"#), Some(Act::Gone));
    }

    #[test]
    fn sessions_and_folders_of_a_plain_event() {
        let ev = |session, folder| Signal::from_event("bot", "working", session, folder).unwrap();
        assert_eq!(ev(None, r"C:\work\my-app\").folder, "my-app");
        assert_eq!(ev(None, "notes").folder, "notes");
        assert_eq!(ev(Some("a"), "").session, ev(Some("a"), "x").session);
        assert_ne!(ev(Some("a"), "").session, ev(Some("b"), "").session);
        assert_ne!(ev(Some("a"), "").session, ev(None, "").session);
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&ev(Some("a"), ""), 0.0, &cfg);
        a.on(&ev(Some("b"), ""), 0.0, &cfg);
        assert_eq!(a.all(1.0).count(), 2, "dos sesiones, dos mascotas");
    }

    #[test]
    fn hidden_characters_go_from_names_and_folders() {
        let s = Signal::from_event("my\u{202e}bot\u{200b}", "done", None, "a\u{2066}b\u{feff}c").unwrap();
        assert_eq!((s.who.as_str(), s.folder.as_str()), ("Mybot", "abc"));
        let sent = Signal {
            who: "a\u{200f}b".into(),
            ..s
        };
        assert_eq!(Signal::decode(sent.encode().as_bytes()).unwrap().who, "ab");
    }

    #[test]
    fn a_tool_that_repeats_itself_does_not_flood() {
        let cfg = AgentSettings {
            done_after_s: 0,
            ..AgentSettings::default()
        };
        let own = |session, act| Signal {
            who: "Bot".into(),
            ..sig(session, act)
        };
        let mut a = Agents::default();
        assert!(a.on(&own(1, Act::Done), 0.0, &cfg).is_some());
        assert_eq!(a.on(&own(1, Act::Done), 1.0, &cfg), None);
        assert!(a.on(&own(2, Act::Done), 1.0, &cfg).is_some(), "otra sesión");
        assert!(a.on(&own(1, Act::Fail), 1.0, &cfg).is_some(), "otro aviso");
        assert!(a.on(&own(1, Act::Done), REPEAT_S, &cfg).is_some());
        // Un aviso que esperaba turno no se pierde porque se repita.
        let n = a.on(&own(3, Act::Wait), 20.0, &cfg).unwrap();
        a.later(n.clone(), 3, 20.0);
        assert_eq!(a.on(&own(3, Act::Wait), 21.0, &cfg), None);
        assert_eq!(a.take_late(22.0), Some(n));
        // Los de serie, como siempre.
        assert!(a.on(&sig(4, Act::Done), 30.0, &cfg).is_some());
        assert!(a.on(&sig(4, Act::Done), 31.0, &cfg).is_some());
    }

    #[test]
    fn one_that_is_forgotten_stops_being_followed() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&Signal::from_event("bot", "waiting", None, "").unwrap(), 0.0, &cfg);
        a.on(&sig(1, Act::Read), 0.0, &cfg);
        a.forget(Who::of("BOT"));
        assert_eq!(a.all(1.0).map(|w| w.1).collect::<Vec<_>>(), ["Claude"]);
    }

    #[test]
    fn what_another_process_sends_is_trimmed() {
        let long = format!(r#"{{"who":"{}","session":1,"act":"Done","folder":"a\n\u0007b"}}"#, "x".repeat(500));
        let s = Signal::decode(long.as_bytes()).unwrap();
        assert_eq!((s.who.len(), s.folder.as_str()), (WHO_MAX, "ab"));
        assert_eq!(Signal::decode(br#"{"who":"\n","session":1,"act":"Done"}"#), None);
        assert_eq!(Signal::decode(br#"{"who":"a","session":1,"act":"Dance"}"#), None);
    }

    #[test]
    fn says_it_is_done_only_after_a_while() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        assert_eq!(a.on(&sig(1, Act::Think), 0.0, &cfg), None);
        assert_eq!(a.on(&sig(1, Act::Done), 10.0, &cfg), None, "contestó enseguida");
        assert_eq!(a.doing(10.0), None);
        a.on(&sig(1, Act::Think), 20.0, &cfg);
        a.on(&sig(1, Act::Run), 30.0, &cfg);
        assert_eq!(a.doing(31.0), Some(Act::Run));
        let n = a.on(&sig(1, Act::Done), 260.0, &cfg).unwrap();
        assert_eq!((n.kind, n.folder.as_str()), (NoticeKind::Done(Some(240)), "notes"));
        // Notchi se abrió a mitad: no sabe cuánto fue, pero lo dice.
        assert_eq!(a.on(&sig(2, Act::Done), 300.0, &cfg).unwrap().kind, NoticeKind::Done(None));
        let off = AgentSettings { done: false, ..cfg };
        assert_eq!(a.on(&sig(2, Act::Done), 300.0, &off), None);
    }

    #[test]
    fn asks_for_you_once() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&sig(1, Act::Think), 0.0, &cfg);
        assert_eq!(a.on(&sig(1, Act::Wait), 1.0, &cfg).unwrap().kind, NoticeKind::Wait);
        assert_eq!(a.on(&sig(1, Act::Wait), 7.0, &cfg), None);
        a.on(&sig(1, Act::Run), 9.0, &cfg);
        assert!(a.on(&sig(1, Act::Wait), 20.0, &cfg).is_some());
        assert_eq!(a.on(&sig(1, Act::Gone), 30.0, &cfg), None);
        assert_eq!(a.doing(30.0), None);
    }

    #[test]
    fn says_what_each_one_is_at() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        let who = Who::of(&sig(1, Act::Think).who);
        assert_eq!(a.status(who, 0.0), None);
        a.on(&sig(1, Act::Wait), 0.0, &cfg);
        a.on(&sig(2, Act::Run), 5.0, &cfg);
        let s = a.status(who, 6.0).unwrap();
        assert_eq!((s.act, s.since, s.busy), (Some(Act::Wait), 0.0, 2), "primero, quien espera");
        a.on(&sig(1, Act::Done), 7.0, &cfg);
        a.on(&sig(2, Act::Done), 9.0, &cfg);
        let s = a.status(who, 20.0).unwrap();
        assert_eq!((s.act, s.since, s.busy), (None, 9.0, 0));
        a.forget(who);
        assert_eq!(a.status(who, 20.0), None);
    }

    #[test]
    fn a_late_notice_stops_being_true() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        let n = a.on(&sig(1, Act::Wait), 0.0, &cfg).unwrap();
        a.later(n.clone(), 1, 0.0);
        a.on(&sig(2, Act::Think), 1.0, &cfg);
        assert_eq!(a.take_late(5.0), Some(n.clone()));
        assert_eq!(a.take_late(5.0), None);
        a.later(n.clone(), 1, 10.0);
        a.on(&sig(1, Act::Run), 12.0, &cfg);
        assert_eq!(a.take_late(13.0), None, "ya le contestaron");
        a.later(n, 1, 20.0);
        assert_eq!(a.take_late(20.0 + LATE_S), None);
    }

    #[test]
    fn several_at_once_and_the_lost_are_forgotten() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&sig(1, Act::Read), 0.0, &cfg);
        a.on(&sig(2, Act::Write), 5.0, &cfg);
        assert_eq!(a.doing(6.0), Some(Act::Read), "se sigue al primero");
        let who = a.leading(6.0, None).map(|(who, _)| Helper::of(who));
        assert_eq!(who, Some(Some(crate::agent_hooks::Helper::Claude)));
        a.on(&sig(1, Act::Gone), 7.0, &cfg);
        assert_eq!(a.doing(8.0), Some(Act::Write));
        assert_eq!(a.doing(LOST_S + 5.0), None);
        for i in 0..200 {
            a.on(&sig(100 + i, Act::Think), 10.0, &cfg);
        }
        assert!(a.works.len() <= SESSIONS);
    }

    #[test]
    fn one_can_go_first_and_all_can_be_asked_for() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        let codex = |act| Signal {
            who: "Codex".into(),
            ..sig(2, act)
        };
        a.on(&sig(1, Act::Read), 0.0, &cfg);
        a.on(&codex(Act::Run), 1.0, &cfg);
        assert_eq!(a.leading(2.0, None), Some(("Claude", Act::Read)));
        assert_eq!(a.leading(2.0, Some(Helper::Codex.into())), Some(("Codex", Act::Run)));
        assert_eq!(
            a.leading(2.0, Some(Helper::Cursor.into())),
            Some(("Claude", Act::Read)),
            "no trabaja"
        );
        let all: Vec<_> = a.all(2.0).collect();
        assert_eq!(all, [(1, "Claude", Act::Read), (2, "Codex", Act::Run)]);
        // Uno acaba: de ese se avisa igual, y el otro sigue.
        let n = a.on(&codex(Act::Done), 60.0, &cfg).unwrap();
        assert_eq!((n.who.as_str(), n.kind), ("Codex", NoticeKind::Done(Some(59))));
        assert_eq!(a.all(60.0).count(), 1);
    }

    #[test]
    fn follows_another_when_the_first_goes_quiet() {
        let cfg = AgentSettings::default();
        let mut a = Agents::default();
        a.on(&sig(1, Act::Read), 0.0, &cfg);
        a.on(&sig(2, Act::Run), LEAD_S - 1.0, &cfg);
        assert_eq!(a.doing(LEAD_S), Some(Act::Read));
        a.on(&sig(2, Act::Run), LEAD_S, &cfg);
        assert_eq!(a.doing(LEAD_S), Some(Act::Run));
        a.on(&sig(1, Act::Write), LEAD_S + 1.0, &cfg);
        assert_eq!(a.doing(LEAD_S + 1.0), Some(Act::Run), "y se queda con ese");
    }

    #[test]
    fn who_needs_you_goes_first() {
        let cfg = AgentSettings {
            done_after_s: 0,
            ..AgentSettings::default()
        };
        let mut a = Agents::default();
        a.on(&sig(1, Act::Think), 0.0, &cfg);
        a.on(&sig(2, Act::Think), 0.0, &cfg);
        let wait = a.on(&sig(2, Act::Wait), 1.0, &cfg).unwrap();
        a.on(&sig(1, Act::Run), 2.0, &cfg);
        assert_eq!(a.doing(2.0), Some(Act::Wait), "el otro sigue, pero este espera");
        // Los avisos de los dos esperan su turno: no se pierde ninguno.
        let done = a.on(&sig(1, Act::Done), 3.0, &cfg).unwrap();
        a.later(done.clone(), 1, 3.0);
        a.later(wait.clone(), 2, 4.0);
        assert_eq!(a.take_late(5.0), Some(wait));
        assert_eq!(a.take_late(5.0), Some(done));
        assert_eq!(a.take_late(5.0), None);
    }

    #[test]
    fn how_long_it_took() {
        assert_eq!(
            [45, 60, 299, 3600, 3900].map(took_text),
            ["45 s", "1 min", "4 min", "1 h", "1 h 5 min"]
        );
    }
}
