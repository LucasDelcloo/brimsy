//! Conectar los ayudantes de IA: sus hooks, cada uno en su archivo y con su
//! forma. Es el archivo del usuario: lo que ya tuviera queda letra por letra y
//! en su orden; solo se añaden, y se quitan, las entradas de Notchi.

use serde::de::{Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{json, Value};

/// Los que Notchi sabe conectar. Otro cualquiera puede avisar por su cuenta
/// con `notchi --helper <nombre> --event <paso>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Helper {
    Claude,
    Codex,
    Cursor,
    Copilot,
    Antigravity,
    Qwen,
    Junie,
    Droid,
}

/// Un momento que interesa, y su filtro.
type Event = (&'static str, Option<&'static str>);

/// Cómo es el archivo de cada uno.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// `{ "hooks": { momento: [ { "matcher", "hooks": [ orden ] } ] } }`
    Groups,
    /// `{ "version": 1, "hooks": { momento: [ orden ] } }`
    Plain,
    /// `{ "notchi": { momento: … } }`
    Named,
}

/// La clave de Notchi en un archivo `Shape::Named`.
const NAME: &str = "brimsy";
const WAITS: &str = "permission_prompt|elicitation_dialog|elicitation_url_dialog|agent_needs_input|idle_prompt";

impl Helper {
    pub const ALL: [Helper; 8] = [
        Helper::Claude,
        Helper::Codex,
        Helper::Cursor,
        Helper::Copilot,
        Helper::Antigravity,
        Helper::Qwen,
        Helper::Junie,
        Helper::Droid,
    ];

    /// El de un aviso, que lleva su `id` con mayúscula.
    pub fn of(who: &str) -> Option<Helper> {
        Helper::ALL.into_iter().find(|h| h.id().eq_ignore_ascii_case(who))
    }

    /// Lo que va detrás de `--helper`.
    pub fn id(self) -> &'static str {
        match self {
            Helper::Claude => "claude",
            Helper::Codex => "codex",
            Helper::Cursor => "cursor",
            Helper::Copilot => "copilot",
            Helper::Antigravity => "antigravity",
            Helper::Qwen => "qwen",
            Helper::Junie => "junie",
            Helper::Droid => "droid",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Helper::Claude => "Claude Code",
            Helper::Codex => "Codex",
            Helper::Cursor => "Cursor",
            Helper::Copilot => "GitHub Copilot",
            Helper::Antigravity => "Antigravity",
            Helper::Qwen => "Qwen Code",
            Helper::Junie => "Junie",
            Helper::Droid => "Factory Droid",
        }
    }

    /// La variable de entorno que cambia su carpeta, y su carpeta de siempre
    /// en la del usuario. Si existe, el ayudante está en este PC.
    pub fn folder(self) -> (Option<&'static str>, &'static str) {
        match self {
            Helper::Claude => (Some("CLAUDE_CONFIG_DIR"), ".claude"),
            Helper::Codex => (Some("CODEX_HOME"), ".codex"),
            Helper::Cursor => (None, ".cursor"),
            Helper::Copilot => (Some("COPILOT_HOME"), ".copilot"),
            Helper::Antigravity => (None, ".gemini/config"),
            // https://raw.githubusercontent.com/QwenLM/qwen-code/main/docs/users/configuration/settings.md
            Helper::Qwen => (Some("QWEN_HOME"), ".qwen"),
            Helper::Junie => (None, ".junie"),
            Helper::Droid => (None, ".factory"),
        }
    }

    /// Su archivo de hooks en esa carpeta.
    pub fn file(self) -> &'static str {
        match self {
            Helper::Claude | Helper::Qwen => "settings.json",
            Helper::Junie => "config.json",
            // No `hooks.json`: un momento puesto ahí tapa el mismo de
            // `settings.json`. Lo de este archivo se suma sin tapar nada.
            Helper::Droid => "settings.local.json",
            Helper::Codex | Helper::Cursor | Helper::Antigravity => "hooks.json",
            // Lee todos los de la carpeta: este es entero de Notchi.
            Helper::Copilot => "hooks/brimsy.json",
        }
    }

    fn shape(self) -> Shape {
        match self {
            Helper::Claude | Helper::Codex | Helper::Qwen | Helper::Junie | Helper::Droid => Shape::Groups,
            Helper::Cursor | Helper::Copilot => Shape::Plain,
            Helper::Antigravity => Shape::Named,
        }
    }

    /// Solo momentos en los que un fallo de Notchi (que ya no esté) no le
    /// impide nada al ayudante. Por eso Cursor y Copilot cuentan cada
    /// herramienta después y no antes: un `preToolUse` que falla la prohíbe.
    fn events(self) -> &'static [Event] {
        match self {
            Helper::Claude => &[
                ("UserPromptSubmit", None),
                ("PreToolUse", None),
                // Una vez por tanda, también si algo falló.
                ("PostToolBatch", None),
                ("Notification", Some(WAITS)),
                ("Stop", None),
                ("StopFailure", None),
                // Desde la 2.1.335; antes, Claude Code lo ignora.
                ("Interrupt", None),
                ("SessionEnd", None),
            ],
            Helper::Codex => &[
                ("UserPromptSubmit", None),
                ("PreToolUse", None),
                ("PermissionRequest", None),
                ("PostToolUse", None),
                ("Stop", None),
                ("Interrupt", None),
                ("SessionEnd", None),
            ],
            Helper::Cursor => &[
                ("beforeSubmitPrompt", None),
                ("postToolUse", None),
                ("stop", None),
                ("sessionEnd", None),
            ],
            Helper::Copilot => &[
                ("UserPromptSubmit", None),
                ("PostToolUse", None),
                ("Notification", Some("permission_prompt|elicitation_dialog")),
                ("ErrorOccurred", None),
                ("Stop", None),
                ("SessionEnd", None),
            ],
            Helper::Antigravity => &[("PreInvocation", None), ("PreToolUse", Some("*")), ("Stop", None)],
            // https://raw.githubusercontent.com/QwenLM/qwen-code/main/docs/users/features/hooks.md
            // Con `async` no puede decidir nada, y solo un código 2 bloquea.
            Helper::Qwen => &[
                ("UserPromptSubmit", None),
                ("PreToolUse", None),
                ("PostToolBatch", None),
                ("Notification", Some("permission_prompt|idle_prompt")),
                ("Stop", None),
                ("StopFailure", None),
                ("SessionEnd", None),
            ],
            // https://junie.jetbrains.com/docs/junie-cli-hooks.html
            // Sin `PermissionRequest`: allí, acabar bien sin decir nada aprueba
            // la acción. Por eso no avisa cuando Junie pide permiso.
            Helper::Junie => &[
                ("UserPromptSubmit", None),
                ("PreToolUse", None),
                ("PostToolUse", None),
                ("Stop", None),
                ("StopFailure", None),
                ("SessionEnd", None),
            ],
            // https://docs.factory.com/reference/hooks-reference
            // Solo un código 2 bloquea, y aquí se acaba siempre con 0 y sin
            // escribir nada.
            Helper::Droid => &[
                ("UserPromptSubmit", None),
                ("PreToolUse", None),
                ("PostToolUse", None),
                ("Notification", Some("permission_prompt|elicitation_dialog|idle_prompt")),
                ("Stop", None),
                // Sus ayudantes tienen sesión propia y no dan `Stop`.
                ("SubagentStop", None),
                ("SessionEnd", None),
            ],
        }
    }

    /// La orden que lanza `exe` en `event`, como la entiende cada uno.
    fn handler(self, exe: &str, event: &str) -> Value {
        let id = self.id();
        match self {
            // En Qwen Code, con `args` se lanza el exe sin consola de por medio:
            // no hay comillas que valgan.
            Helper::Claude | Helper::Qwen => {
                json!({ "type": "command", "command": exe, "args": ["--helper", id], "async": true, "timeout": 10 })
            }
            // Los dos del final no admiten más de 3 s. Sin `async`: hay
            // versiones que se saltan los hooks que lo llevan.
            Helper::Codex => {
                let timeout = if matches!(event, "Interrupt" | "SessionEnd") { 3 } else { 10 };
                json!({ "type": "command", "command": cmd_line(exe, id), "timeout": timeout })
            }
            // Droid lo lanza en Windows con `cmd.exe /d /s /c`.
            Helper::Antigravity | Helper::Droid => {
                json!({ "type": "command", "command": cmd_line(exe, id), "timeout": 10 })
            }
            // En Windows va por `cmd /c`. Con `async` no puede frenar nada; el
            // de `SessionEnd` no admite más de 2 s.
            Helper::Junie => {
                let timeout = if event == "SessionEnd" { 2 } else { 10 };
                json!({ "type": "command", "command": cmd_line(exe, id), "async": true, "timeout": timeout })
            }
            Helper::Cursor => json!({ "command": powershell_line(exe, id), "timeout": 10 }),
            Helper::Copilot => json!({ "type": "command", "powershell": powershell_line(exe, id), "timeoutSec": 10 }),
        }
    }
}

/// Un sí o un no por ayudante.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Links {
    claude: bool,
    codex: bool,
    cursor: bool,
    copilot: bool,
    antigravity: bool,
    qwen: bool,
    junie: bool,
    droid: bool,
}

impl Links {
    pub fn get(mut self, h: Helper) -> bool {
        *self.at(h)
    }

    pub fn at(&mut self, h: Helper) -> &mut bool {
        match h {
            Helper::Claude => &mut self.claude,
            Helper::Codex => &mut self.codex,
            Helper::Cursor => &mut self.cursor,
            Helper::Copilot => &mut self.copilot,
            Helper::Antigravity => &mut self.antigravity,
            Helper::Qwen => &mut self.qwen,
            Helper::Junie => &mut self.junie,
            Helper::Droid => &mut self.droid,
        }
    }

    pub fn any(self) -> bool {
        self != Links::default()
    }
}

/// Los ayudantes conectados según el `settings.json` de Notchi.
pub fn links_in(settings: &str) -> Links {
    let v: serde_json::Value = serde_json::from_str(settings).unwrap_or_default();
    let mut links = Links::default();
    for h in Helper::ALL {
        *links.at(h) = v["agent_links"][h.id()].as_bool().unwrap_or(false);
    }
    links
}

/// Para `cmd /C`. Las comillas, solo si hacen falta: según quién la lance,
/// `cmd` las recibe con una barra delante y no encuentra el programa.
fn cmd_line(exe: &str, id: &str) -> String {
    let plain = exe.chars().all(|c| !c.is_whitespace() && !"&()^;,=%!'\"".contains(c));
    let q = if plain { "" } else { "\"" };
    format!("{q}{exe}{q} --helper {id}")
}

fn powershell_line(exe: &str, id: &str) -> String {
    format!("& '{}' --helper {id}", exe.replace('\'', "''"))
}

/// La orden para una herramienta del usuario, para pegar en PowerShell. Entre
/// comillas simples si dentro de las dobles cambiaría algo del camino.
pub fn event_command(exe: &str, id: &str) -> String {
    let exe = if exe.contains(['$', '`']) {
        format!("'{}'", exe.replace('\'', "''"))
    } else {
        format!("\"{exe}\"")
    };
    format!("& {exe} --helper {id} --event done")
}

/// El programa de una orden, si es de Notchi.
fn our_exe(handler: &Value, h: Helper) -> Option<String> {
    let text = |k: &str| handler.get(k).and_then(Value::as_str);
    let line = text("command").or_else(|| text("powershell"))?;
    if let Some(args) = handler.get("args").and_then(Value::as_array) {
        let ours = args.iter().map(Value::as_str).eq([Some("--helper"), Some(h.id())]);
        return ours.then(|| line.to_string());
    }
    let exe = line.strip_suffix(h.id())?.strip_suffix(" --helper ")?;
    let exe = exe.strip_prefix("& ").unwrap_or(exe);
    Some(match exe.strip_prefix('\'').and_then(|e| e.strip_suffix('\'')) {
        Some(quoted) => quoted.replace("''", "'"),
        None => exe.trim_matches('"').to_string(),
    })
}

/// Un objeto JSON que conserva el orden y el texto de sus valores.
struct Obj(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Obj;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Obj, M::Error> {
                let mut out = Vec::new();
                while let Some(e) = m.next_entry()? {
                    out.push(e);
                }
                Ok(Obj(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// Un trozo de JSON ya escrito.
fn raw(text: String) -> Option<Box<RawValue>> {
    RawValue::from_string(text).ok()
}

/// El objeto `entries` escrito con `pad` espacios delante de cada clave.
fn write_obj(entries: &[(String, Box<RawValue>)], pad: usize) -> String {
    if entries.is_empty() {
        return "{}".into();
    }
    let p = " ".repeat(pad);
    let rows: Vec<String> = entries
        .iter()
        .map(|(k, v)| format!("{p}{}: {}", Value::from(k.as_str()), v.get()))
        .collect();
    format!("{{\n{}\n{}}}", rows.join(",\n"), " ".repeat(pad - 2))
}

/// `entry` sin lo de Notchi: tal cual si no hay nada suyo, `None` si no queda
/// nada. Es una orden suelta o un grupo de ellas.
fn strip(entry: Box<RawValue>, h: Helper) -> Option<Box<RawValue>> {
    let Ok(mut v) = serde_json::from_str::<Value>(entry.get()) else {
        return Some(entry);
    };
    let Some(list) = v.get_mut("hooks").and_then(Value::as_array_mut) else {
        return our_exe(&v, h).is_none().then_some(entry);
    };
    let before = list.len();
    list.retain(|x| our_exe(x, h).is_none());
    match list.len() {
        n if n == before => Some(entry),
        0 => None,
        _ => raw(v.to_string()),
    }
}

/// La entrada de Notchi en `event`.
fn entry(h: Helper, exe: &str, (event, matcher): Event) -> Value {
    let handler = h.handler(exe, event);
    let grouped = match h.shape() {
        Shape::Groups => true,
        Shape::Plain => false,
        Shape::Named => matcher.is_some(),
    };
    let mut out = if grouped { json!({ "hooks": [handler] }) } else { handler };
    if let Some(m) = matcher {
        out["matcher"] = m.into();
    }
    out
}

/// El archivo de `h` con las entradas de Notchi para `exe`, o sin ellas.
/// `None` si no se entiende: entonces no se toca.
pub fn rewrite(h: Helper, text: &str, exe: Option<&str>) -> Option<String> {
    let body = text.trim_start_matches('\u{feff}');
    let bom = &text[..text.len() - body.len()];
    let mut top: Obj = if body.trim().is_empty() {
        Obj(Vec::new())
    } else {
        serde_json::from_str(body).ok()?
    };
    match h.shape() {
        Shape::Named => {
            top.0.retain(|(k, _)| k != NAME);
            if let Some(exe) = exe {
                let row = |e: &Event| Some((e.0.to_string(), list(&[raw(entry(h, exe, *e).to_string())?])?));
                let rows: Vec<_> = h.events().iter().map(row).collect::<Option<_>>()?;
                top.0.push((NAME.into(), raw(write_obj(&rows, 4))?));
            }
        }
        Shape::Groups | Shape::Plain => hooks(h, &mut top, exe)?,
    }
    if h.shape() == Shape::Plain && exe.is_some() && !top.0.iter().any(|(k, _)| k == "version") {
        top.0.insert(0, ("version".into(), raw("1".into())?));
    }
    let end = if body.is_empty() || body.ends_with('\n') { "\n" } else { "" };
    Some(format!("{bom}{}{end}", write_obj(&top.0, 2)))
}

/// Lo de dentro de `"hooks"`.
fn hooks(h: Helper, top: &mut Obj, exe: Option<&str>) -> Option<()> {
    let at = top.0.iter().position(|(k, _)| k == "hooks");
    let old: Obj = match at {
        Some(i) => serde_json::from_str(top.0[i].1.get()).ok()?,
        None => Obj(Vec::new()),
    };
    let mut events: Vec<(String, Vec<Box<RawValue>>)> = Vec::new();
    for (name, entries) in old.0 {
        let entries: Vec<Box<RawValue>> = serde_json::from_str(entries.get()).ok()?;
        let was_empty = entries.is_empty();
        let kept: Vec<_> = entries.into_iter().filter_map(|e| strip(e, h)).collect();
        if was_empty || !kept.is_empty() {
            events.push((name, kept));
        }
    }
    if let Some(exe) = exe {
        for event in h.events() {
            let new = raw(entry(h, exe, *event).to_string())?;
            match events.iter_mut().find(|(n, _)| n == event.0) {
                Some((_, list)) => list.push(new),
                None => events.push((event.0.into(), vec![new])),
            }
        }
    }
    let written: Vec<_> = events.into_iter().map(|(n, e)| Some((n, list(&e)?))).collect::<Option<_>>()?;
    match (at, written.is_empty()) {
        (Some(i), true) => {
            top.0.remove(i);
        }
        (Some(i), false) => top.0[i].1 = raw(write_obj(&written, 4))?,
        (None, true) => {}
        (None, false) => top.0.push(("hooks".into(), raw(write_obj(&written, 4))?)),
    }
    Some(())
}

/// Una lista, con cada entrada en su línea.
fn list(entries: &[Box<RawValue>]) -> Option<Box<RawValue>> {
    let rows: Vec<String> = entries.iter().map(|e| format!("      {}", e.get())).collect();
    raw(if rows.is_empty() {
        "[]".into()
    } else {
        format!("[\n{}\n    ]", rows.join(",\n"))
    })
}

/// Lo que va detrás del programa en la línea de estado de Claude Code; con otra
/// detrás, le pasa todo lo que recibe.
const STATUS: &str = " --status-line";
const PASS: &str = " --status-line pass | ";

/// El programa de Brimsy en la línea de estado de Claude Code, y la que tenía
/// el usuario, si tenía.
fn split_status(line: &str) -> Option<(&str, Option<&str>)> {
    match line.split_once(PASS) {
        Some((exe, own)) => Some((exe, Some(own))),
        None => line.strip_suffix(STATUS).map(|exe| (exe, None)),
    }
}

/// El programa de Brimsy, si lee los límites de la línea de estado.
pub fn status_exe(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    Some(split_status(v["statusLine"]["command"].as_str()?)?.0.to_string())
}

/// Los ajustes de Claude Code con Brimsy delante de su línea de estado, que
/// sigue saliendo igual, o como estaban. Solo a ella le dice Claude Code los
/// límites (https://code.claude.com/docs/en/statusline). `exe` no puede llevar
/// espacios: la lanza Git Bash o PowerShell, y cada uno los entrecomilla a su
/// manera. `None` si no se puede: entonces no se toca.
pub fn rewrite_status(text: &str, exe: Option<&str>) -> Option<String> {
    const KEY: &str = "statusLine";
    let body = text.trim_start_matches('\u{feff}');
    let bom = &text[..text.len() - body.len()];
    let mut top: Obj = if body.trim().is_empty() {
        Obj(Vec::new())
    } else {
        serde_json::from_str(body).ok()?
    };
    let at = top.0.iter().position(|(k, _)| k == KEY);
    let mut entry: Value = match at {
        Some(i) => serde_json::from_str(top.0[i].1.get()).ok()?,
        None => json!({ "type": "command" }),
    };
    let line = match &entry["command"] {
        Value::Null if at.is_none() => "",
        v => v.as_str()?,
    };
    let own = match split_status(line) {
        Some((_, own)) => own,
        None => Some(line).filter(|l| !l.trim().is_empty()),
    };
    // Con varias órdenes seguidas, lo que se le pasa solo llegaría a la primera.
    if exe.is_some() && own.is_some_and(|o| o.contains(['&', '|', ';', '\n'])) {
        return None;
    }
    let new = match (exe, own) {
        (Some(exe), _) if exe.contains(char::is_whitespace) => return None,
        (Some(exe), Some(own)) => Some(format!("{exe}{PASS}{own}")),
        (Some(exe), None) => Some(format!("{exe}{STATUS}")),
        (None, own) => own.map(str::to_string),
    };
    match (new, at) {
        (Some(new), _) => {
            entry["command"] = new.into();
            let value = raw(entry.to_string())?;
            match at {
                Some(i) => top.0[i].1 = value,
                None => top.0.push((KEY.into(), value)),
            }
        }
        (None, Some(i)) => {
            top.0.remove(i);
        }
        (None, None) => {}
    }
    let end = if body.is_empty() || body.ends_with('\n') { "\n" } else { "" };
    Some(format!("{bom}{}{end}", write_obj(&top.0, 2)))
}

/// Si sin Notchi el archivo ya no dice nada (como mucho, su versión).
pub fn is_blank(text: &str) -> bool {
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(o)) => o.keys().all(|k| k == "version"),
        Ok(_) => false,
        Err(_) => text.trim().is_empty(),
    }
}

/// Si lo conectó un Notchi anterior, al que le faltaban momentos (o con otra
/// forma). El orden y los espacios dan igual.
pub fn outdated(h: Helper, text: &str) -> bool {
    let value = |t: &str| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok();
    let new = linked_exe(h, text).and_then(|exe| rewrite(h, text, Some(&exe)));
    new.is_some_and(|new| value(&new) != value(text))
}

/// El programa de las entradas de Notchi, si `h` está conectado.
pub fn linked_exe(h: Helper, text: &str) -> Option<String> {
    fn find(v: &Value, h: Helper) -> Option<String> {
        match v {
            Value::Object(o) => our_exe(v, h).or_else(|| o.values().find_map(|v| find(v, h))),
            Value::Array(a) => a.iter().find_map(|v| find(v, h)),
            _ => None,
        }
    }
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let part = if h.shape() == Shape::Named { NAME } else { "hooks" };
    find(v.get(part)?, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\me\AppData\Local\rustyfiles-addons\brimsy\brimsy-start.exe";
    const MINE: &str = r#"{
  "model": "opus",
  "zeta": { "b": 1,   "a": [1,2] },
  "hooks": {
    "Stop": [
      { "hooks": [ { "type": "command", "command": "say done" } ] }
    ]
  },
  "alpha": true
}
"#;

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn adds_its_entries_and_leaves_the_rest_as_it_was() {
        let out = rewrite(Helper::Claude, MINE, Some(EXE)).unwrap();
        assert_eq!(linked_exe(Helper::Claude, &out).as_deref(), Some(EXE));
        assert!(out.contains(r#""zeta": { "b": 1,   "a": [1,2] }"#), "{out}");
        assert!(out.contains(r#"{ "hooks": [ { "type": "command", "command": "say done" } ] }"#));
        let place = |k: &str| out.find(k).unwrap();
        assert!(place("model") < place("zeta") && place("zeta") < place("\"hooks\"") && place("Stop") < place("alpha"));
        let v = value(&out);
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
        for (event, _) in Helper::Claude.events() {
            let h = &v["hooks"][event].as_array().unwrap().last().unwrap()["hooks"][0];
            assert_eq!((h["async"].as_bool(), h["command"].as_str()), (Some(true), Some(EXE)), "{event}");
        }
    }

    #[test]
    fn everyone_gets_a_file_it_understands() {
        let file = |h| value(&rewrite(h, "", Some(EXE)).unwrap());
        let codex = file(Helper::Codex);
        assert_eq!(codex.as_object().unwrap().len(), 1, "no admite otras claves");
        let run = &codex["hooks"]["PreToolUse"][0]["hooks"][0];
        assert_eq!(run["command"], format!("{EXE} --helper codex"));
        assert_eq!(codex["hooks"]["SessionEnd"][0]["hooks"][0]["timeout"], 3);

        let cursor = file(Helper::Cursor);
        assert_eq!(cursor["version"], 1);
        assert_eq!(cursor["hooks"]["postToolUse"][0]["command"], format!("& '{EXE}' --helper cursor"));

        let copilot = file(Helper::Copilot);
        assert_eq!(copilot["version"], 1);
        let note = &copilot["hooks"]["Notification"][0];
        assert_eq!(note["powershell"], format!("& '{EXE}' --helper copilot"));
        assert_eq!(note["matcher"], "permission_prompt|elicitation_dialog");

        let anti = &file(Helper::Antigravity)["brimsy"];
        assert_eq!(anti["Stop"][0]["command"], format!("{EXE} --helper antigravity"));
        assert_eq!(anti["PreToolUse"][0]["hooks"][0]["command"], anti["Stop"][0]["command"]);
    }

    #[test]
    fn nothing_that_could_stop_a_tool_if_notchi_is_gone() {
        for (h, event) in [
            (Helper::Cursor, "preToolUse"),
            (Helper::Copilot, "PreToolUse"),
            (Helper::Copilot, "PermissionRequest"),
        ] {
            assert!(h.events().iter().all(|e| e.0 != event), "{h:?} {event}");
        }
    }

    #[test]
    fn taking_them_out_gives_the_same_file_back() {
        let theirs = [
            (Helper::Claude, MINE),
            (
                Helper::Claude,
                "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\"\n  }\n}",
            ),
            (
                Helper::Codex,
                r#"{"description":"mine","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}}"#,
            ),
            (
                Helper::Cursor,
                r#"{"version":1,"hooks":{"stop":[{"command":"say done"}],"afterFileEdit":[{"command":"fmt"}]}}"#,
            ),
            (Helper::Antigravity, r#"{"lint":{"Stop":[{"command":"say done"}]}}"#),
        ];
        for (h, text) in theirs {
            let on = rewrite(h, text, Some(EXE)).unwrap();
            assert_eq!(linked_exe(h, &on).as_deref(), Some(EXE));
            assert!(!is_blank(&on));
            let off = rewrite(h, &on, None).unwrap();
            assert_eq!(value(&off), value(text), "{h:?}");
            assert_eq!(linked_exe(h, &off), None);
        }
    }

    #[test]
    fn a_file_with_only_its_entries_ends_up_blank() {
        for h in Helper::ALL {
            let on = rewrite(h, "", Some(EXE)).unwrap();
            assert!(!is_blank(&on));
            assert!(is_blank(&rewrite(h, &on, None).unwrap()), "{h:?}");
        }
        assert!(!is_blank(r#"{"description":"mine"}"#));
        assert!(!is_blank("not json"));
    }

    #[test]
    fn twice_is_the_same_as_once_and_a_new_path_replaces_the_old() {
        for h in Helper::ALL {
            let text = if h == Helper::Claude { MINE } else { "" };
            let once = rewrite(h, text, Some(r"C:\old\brimsy.exe")).unwrap();
            let moved = rewrite(h, &once, Some(EXE)).unwrap();
            assert!(!moved.contains("old"));
            assert_eq!(moved, rewrite(h, text, Some(EXE)).unwrap());
        }
    }

    #[test]
    fn an_older_link_gets_the_moments_it_lacks() {
        for h in Helper::ALL {
            let on = rewrite(h, "", Some(EXE)).unwrap();
            assert!(!outdated(h, &on), "{h:?}");
            assert!(!outdated(h, &value(&on).to_string()), "{h:?}: solo cambian los espacios");
        }
        let mut old = value(&rewrite(Helper::Claude, MINE, Some(EXE)).unwrap());
        old["hooks"].as_object_mut().unwrap().remove("PostToolBatch");
        assert!(outdated(Helper::Claude, &old.to_string()));
        assert!(!outdated(Helper::Claude, MINE), "sin conectar no se toca");
    }

    #[test]
    fn any_path_comes_back_whole() {
        for exe in [r"C:\Users\Ana María\brimsy.exe", r"C:\Users\O'Neil & co\brimsy.exe", EXE] {
            for h in Helper::ALL {
                let on = rewrite(h, "", Some(exe)).unwrap();
                assert_eq!(linked_exe(h, &on).as_deref(), Some(exe), "{h:?}");
            }
        }
        assert_eq!(cmd_line(r"C:\a b\n.exe", "codex"), r#""C:\a b\n.exe" --helper codex"#);
        assert_eq!(
            powershell_line(r"C:\O'Neil\n.exe", "cursor"),
            r"& 'C:\O''Neil\n.exe' --helper cursor"
        );
    }

    #[test]
    fn the_command_to_copy() {
        assert_eq!(
            event_command(r"C:\a b\brimsy.exe", "mytool"),
            r#"& "C:\a b\brimsy.exe" --helper mytool --event done"#
        );
        assert_eq!(
            event_command(r"C:\$x\O'Neil\brimsy.exe", "t"),
            r"& 'C:\$x\O''Neil\brimsy.exe' --helper t --event done"
        );
    }

    /// Con un archivo como el de su documentación y los hooks de Notchi: al
    /// encender se conservan, y al apagar vuelve el mismo texto.
    fn on_and_off(h: Helper, theirs: &str) -> Value {
        let on = rewrite(h, theirs, Some(EXE)).unwrap();
        assert_eq!(linked_exe(h, &on).as_deref(), Some(EXE), "{on}");
        assert!(linked_exe(h, theirs).is_none());
        assert_eq!(rewrite(h, &on, None).as_deref(), Some(theirs));
        value(&on)
    }

    #[test]
    fn qwen_code() {
        let theirs = r#"{
  "hooks": {
    "PreToolUse": [
      { "matcher": "write_file", "hooks": [ { "type": "command", "command": "\"$QWEN_PROJECT_DIR/.qwen/hooks/security-check.sh\"", "name": "security-check", "timeout": 10 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "C:\\x\\notchi.exe", "args": ["--agent", "qwen"] } ] }
    ]
  }
}
"#;
        let v = on_and_off(Helper::Qwen, theirs);
        let ours = &v["hooks"]["PreToolUse"][1]["hooks"][0];
        assert_eq!((ours["command"].as_str(), ours["async"].as_bool()), (Some(EXE), Some(true)));
        assert_eq!(ours["args"], json!(["--helper", "qwen"]));
        assert_eq!(v["hooks"]["Notification"][0]["matcher"], "permission_prompt|idle_prompt");
    }

    #[test]
    fn junie() {
        let theirs = r#"{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [ { "type": "command", "command": "\"$JUNIE_PROJECT_DIR\"/.junie/hooks/check.sh" } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "notchi.exe --agent junie" } ] }
    ]
  }
}
"#;
        let v = on_and_off(Helper::Junie, theirs);
        let run = format!("{EXE} --helper junie");
        for (event, _) in Helper::Junie.events() {
            let h = &v["hooks"][event].as_array().unwrap().last().unwrap()["hooks"][0];
            assert_eq!(
                (h["command"].as_str(), h["async"].as_bool()),
                (Some(run.as_str()), Some(true)),
                "{event}"
            );
        }
        assert_eq!(v["hooks"]["SessionEnd"][0]["hooks"][0]["timeout"], 2);
        assert!(v["hooks"].get("PermissionRequest").is_none(), "aprobaría por el usuario");
    }

    #[test]
    fn factory_droid() {
        let theirs = r#"{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Execute", "hooks": [ { "type": "command", "command": "python check.py", "timeout": 10 } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "notchi.exe --agent droid" } ] }
    ]
  }
}
"#;
        let v = on_and_off(Helper::Droid, theirs);
        let run = format!("{EXE} --helper droid");
        for (event, _) in Helper::Droid.events() {
            let h = &v["hooks"][event].as_array().unwrap().last().unwrap()["hooks"][0];
            assert_eq!(h["command"].as_str(), Some(run.as_str()), "{event}");
        }
        assert_eq!(Helper::Droid.file(), "settings.local.json");
    }

    #[test]
    fn an_empty_file_is_fine_and_a_broken_one_is_not_touched() {
        let h = Helper::Claude;
        assert!(rewrite(h, "\u{feff}{}", Some(EXE)).unwrap().starts_with('\u{feff}'));
        assert_eq!(rewrite(h, "{ // a comment\n}", Some(EXE)), None);
        assert_eq!(rewrite(h, "[1]", Some(EXE)), None);
        assert_eq!(rewrite(h, r#"{"hooks": 3}"#, Some(EXE)), None);
        assert_eq!(rewrite(h, r#"{"hooks": {"Stop": "x"}}"#, Some(EXE)), None);
    }

    #[test]
    fn a_group_shared_with_the_user_keeps_theirs() {
        let shared = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"},{"type":"command","command":"n.exe","args":["--helper","claude"]}]}]}}"#;
        let out = rewrite(Helper::Claude, shared, None).unwrap();
        assert!(out.contains("mine") && !out.contains("--helper"));
    }

    /// Los dos pueden estar en el mismo PC: cada uno reconoce solo lo suyo.
    #[test]
    fn notchis_own_hooks_are_not_ours() {
        let line = r#"{"type":"command","command":"C:\\x\\notchi.exe","args":["--agent","claude"]}"#;
        let theirs = format!(r#"{{"hooks":{{"Stop":[{{"hooks":[{line}]}}]}}}}"#);
        assert!(linked_exe(Helper::Claude, &theirs).is_none());
        let both = rewrite(Helper::Claude, &theirs, Some(EXE)).unwrap();
        assert!(both.contains("notchi.exe") && linked_exe(Helper::Claude, &both).as_deref() == Some(EXE));
        let back = rewrite(Helper::Claude, &both, None).unwrap();
        assert!(back.contains("notchi.exe") && linked_exe(Helper::Claude, &back).is_none());
    }
}

#[cfg(test)]
mod notchi_tests {
    use super::*;

    #[test]
    fn notchis_helpers_are_read_from_its_settings() {
        let l = links_in(r#"{"agent_links":{"claude":true,"codex":false,"cursor":true,"new":true}}"#);
        assert!(l.get(Helper::Claude) && l.get(Helper::Cursor) && !l.get(Helper::Codex) && !l.get(Helper::Droid));
        assert!(!links_in("{").any() && !links_in(r#"{"agent_links":3}"#).any());
    }

    #[test]
    fn the_status_line_goes_through_and_comes_back() {
        const EXE: &str = "C:/Apps/brimsy.exe";
        let own = "{\n  \"model\": \"opus\",\n  \"statusLine\": {\"command\":\"node C:/my/line.mjs\",\"type\":\"command\"}\n}\n";
        let on = rewrite_status(own, Some(EXE)).unwrap();
        assert!(on.contains("C:/Apps/brimsy.exe --status-line pass | node C:/my/line.mjs"), "{on}");
        assert_eq!(status_exe(&on).as_deref(), Some(EXE));
        // Encendida dos veces no se repite, y apagada vuelve la del usuario.
        assert_eq!(rewrite_status(&on, Some(EXE)).as_deref(), Some(on.as_str()));
        assert_eq!(rewrite_status(&on, None).as_deref(), Some(own));
        assert_eq!(status_exe(own), None);
        // Sin ninguna, se pone la de Brimsy y luego se quita entera.
        let on = rewrite_status("", Some(EXE)).unwrap();
        assert_eq!(status_exe(&on).as_deref(), Some(EXE));
        assert_eq!(rewrite_status(&on, None).as_deref(), Some("{}\n"));
        // Lo que no se puede encadenar no se toca.
        for line in ["cd x && node y", "a | b", "a; b"] {
            let text = json!({ "statusLine": { "command": line } }).to_string();
            assert_eq!(rewrite_status(&text, Some(EXE)), None, "{line}");
        }
        assert_eq!(rewrite_status(own, Some("C:/My Apps/brimsy.exe")), None);
        assert_eq!(rewrite_status("[1]", Some(EXE)), None);
        // Los hooks siguen en su sitio.
        let both = rewrite(Helper::Claude, own, Some(EXE))
            .and_then(|t| rewrite_status(&t, Some(EXE)))
            .unwrap();
        assert_eq!(linked_exe(Helper::Claude, &both).as_deref(), Some(EXE));
        assert_eq!(
            rewrite_status(&both, None)
                .and_then(|t| rewrite(Helper::Claude, &t, None))
                .as_deref(),
            Some(own)
        );
    }
}
