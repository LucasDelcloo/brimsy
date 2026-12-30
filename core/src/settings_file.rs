//! Los ajustes en un archivo, para guardarlos o llevarlos a otro PC: qué va
//! dentro, y qué se acepta de uno que llega.
//!
//! Se queda en el PC lo que es suyo (la pantalla, los dispositivos), lo que
//! escribió el usuario (nombres) y lo que cambia algo fuera de Brimsy o sale a
//! Internet: un archivo no puede encender eso sin que nadie lo vea.

use crate::settings::{Settings, SETTINGS_VERSION};
use serde_json::{json, Map, Value};

/// Un archivo de ajustes ocupa unos pocos KB.
pub const MAX_BYTES: usize = 1024 * 1024;

/// Dice que el archivo es de Brimsy, y con qué versión de los ajustes.
const MARK: &str = "brimsy_settings";
const SETTINGS: &str = "settings";
/// Lo mismo en un `settings.json` tal cual: también vale, para poder volver a
/// la copia que se guarda antes de cargar.
const OWN_MARK: &str = "settings_version";

/// Lo que va en el archivo. Cada ajuste está aquí o en `STAYS` (lo mira un
/// test).
const TRAVELS: &[&str] = &[
    "mascot",
    "minimal",
    "closed_hidden",
    "scale",
    "hide_fullscreen",
    "hide_in_capture",
    "follow_rusty_skin",
    "follow_rusty_alone",
    "pomodoro",
    "water",
    "language",
    "language_chosen",
    "pages",
    "notices",
    "alert_sound",
    "huds",
    "hover",
    "hover_close",
    "keep_place",
    "lift_on_hover",
    "right_click",
    "mascot_after_s",
    "mascot_kind",
    "mascot_tint",
    "agent_mascots",
    "mascot_mood",
    "mascot_own",
    "equalizer",
    "agents",
    "agent_sessions",
    "agent_page",
    "video_thumb",
    "closed_cover",
    "closed_music",
    "spotify_launch",
    "spotify_cdp",
    "closed_battery",
    "battery_style",
    "taskbar_search",
    "pull_down",
    "back_arrow",
    "way_up",
    "one_click_connect",
    "radio_colors",
    "notch_width",
    "note_time",
    "in_use_dot",
    "dnd_holds",
    "shortcuts",
    "clock_date",
    "time_format",
    "aside",
    "date_format",
    "appointment_notice",
    "todo",
    "moves",
    "style",
    "frost_glass",
    "liquid_glass",
    "classic_look",
    "smoke_look",
    "light_look",
    "devices",
    "clip_images",
    "snip_notice",
    "shelf_downloads",
];

/// Lo que se queda como esté en cada PC.
#[cfg(test)]
const STAYS: &[&str] = &[
    // La versión va aparte, en `MARK`.
    "settings_version",
    // De este PC, o preguntas que ya se contestaron en él.
    "monitor",
    "autostart_asked",
    // Si este PC es nuevo para Brimsy.
    "tour_offers",
    "links_asked",
    // Lo que escribió el usuario: su nombre y sus herramientas.
    "mascot_name",
    "custom_helpers",
    // Cómo está ahora, no cómo le gusta.
    "dnd",
    "lyrics_mode",
    // Cambian algo fuera de Brimsy: Windows, el dock de Rusty Files, los
    // archivos de los ayudantes de IA.
    "autostart",
    "agent_links",
    "windows_notes",
    "hide_windows_hud",
    "taskbar_row",
    "taskbar_hides_dock",
    "taskbar_win_key",
    // Reserva sitio en la pantalla, y mueve las demás ventanas.
    "top_bar",
    // Salen a Internet.
    "claude_limits",
    "lyrics_online",
    "update_check",
    // Apagarlo borra lo guardado, y encenderlo guarda en disco lo copiado.
    "keep_clipboard",
];

/// Por qué no vale un archivo. No cambia nada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooLarge,
    NotOurs,
    Broken,
    /// De un Brimsy más nuevo.
    Newer,
}

/// Los ajustes de un archivo que vale.
#[derive(Clone, Debug, PartialEq)]
pub struct Incoming {
    version: u32,
    settings: Map<String, Value>,
}

/// El archivo con los ajustes `s`.
pub fn write(s: &Settings) -> Vec<u8> {
    let settings = travelling(to_map(s));
    serde_json::to_vec_pretty(&json!({ MARK: SETTINGS_VERSION, SETTINGS: settings })).unwrap_or_default()
}

/// Lee un archivo que eligió el usuario.
pub fn read(bytes: &[u8]) -> Result<Incoming, Refusal> {
    if bytes.len() > MAX_BYTES {
        return Err(Refusal::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotOurs)?;
    let file = match crate::store::parse_json::<Value>(text) {
        Ok(Value::Object(file)) => file,
        Ok(_) => return Err(Refusal::NotOurs),
        // Cortado a medias aún se ve de quién era.
        Err(_) if text.contains(&format!("\"{MARK}\"")) => return Err(Refusal::Broken),
        Err(_) => return Err(Refusal::NotOurs),
    };
    let wrapped = file.contains_key(MARK);
    let version = file.get(if wrapped { MARK } else { OWN_MARK }).ok_or(Refusal::NotOurs)?;
    let version = version.as_u64().filter(|v| *v > 0).ok_or(Refusal::Broken)?;
    // Antes que lo demás: uno más nuevo puede guardarlo de otra forma.
    if version > u64::from(SETTINGS_VERSION) {
        return Err(Refusal::Newer);
    }
    let inside = if wrapped {
        file.get(SETTINGS).and_then(Value::as_object).cloned()
    } else {
        Some(file)
    };
    let settings = travelling(inside.ok_or(Refusal::Broken)?);
    if settings.is_empty() {
        return Err(Refusal::Broken);
    }
    Ok(Incoming {
        version: version as u32,
        settings,
    })
}

impl Incoming {
    /// `now` con lo que trae el archivo; lo que no trae se queda.
    pub fn onto(&self, now: &Settings) -> Settings {
        let mut out = to_map(now);
        for (key, new) in &self.settings {
            // Un grupo que llega como otra cosa está mal escrito.
            if let Some(old) = out
                .get_mut(key)
                .filter(|old| !old.is_object() || new.is_object() || may_be_none(key, new))
            {
                put(key, old, new);
            }
        }
        // `sanitized` pone al día lo que guardó una versión anterior.
        out.insert(OWN_MARK.into(), self.version.into());
        match serde_json::from_value::<Settings>(Value::Object(out)) {
            Ok(s) => s.sanitized(),
            Err(_) => now.clone(),
        }
    }
}

/// Lo que se puede dejar sin elegir: vacío también es una respuesta.
fn may_be_none(key: &str, new: &Value) -> bool {
    key == "mascot_own" && new.is_null()
}

fn to_map(s: &Settings) -> Map<String, Value> {
    match serde_json::to_value(s) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// Pone `new` en `old`; en los grupos, solo lo que `new` trae.
fn put(key: &str, old: &mut Value, new: &Value) {
    match (old, new) {
        // Valen enteros: mezclados saldría algo que no eligió nadie.
        (old @ Value::Object(_), Value::Object(_)) if matches!(key, "shortcuts" | "several") => *old = new.clone(),
        (Value::Object(old), Value::Object(new)) => {
            for (k, new) in new {
                match old.get_mut(k) {
                    Some(old) => put(k, old, new),
                    None => {
                        old.insert(k.clone(), new.clone());
                    }
                }
            }
        }
        (old, new) => *old = new.clone(),
    }
}

/// Solo lo que viaja, sin lo que hay de este PC o del usuario dentro de los
/// grupos. Vale para escribir y para leer: de un archivo hecho a mano tampoco
/// se toma.
fn travelling(mut s: Map<String, Value>) -> Map<String, Value> {
    s.retain(|k, _| TRAVELS.contains(&k.as_str()));
    let mut drop = |group: &str, keys: &[&str]| {
        if let Some(Value::Object(g)) = s.get_mut(group) {
            g.retain(|k, _| !keys.contains(&k.as_str()));
        }
    };
    drop("pomodoro", &["focus_name", "short_name", "long_name"]);
    // Los identificadores de los dispositivos escondidos.
    drop("devices", &["hidden"]);
    if let Some(Value::Object(all)) = s.get_mut("agent_mascots") {
        for m in all.values_mut().filter_map(Value::as_object_mut) {
            m.remove("name");
        }
    }
    if let Some(Value::Object(agents)) = s.get_mut("agents") {
        // Una herramienta del usuario, que en otro PC no está.
        if agents.get("several").is_some_and(|v| v.get("FirstOwn").is_some()) {
            agents.remove("several");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_hooks::Helper;
    use crate::i18n::Lang;
    use crate::settings::*;

    /// Con todo lo personal puesto, y muchas cosas cambiadas.
    fn mine() -> Settings {
        let mut s = Settings {
            autostart: false,
            autostart_asked: true,
            monitor: MonitorChoice::Device {
                id: "SECRET-monitor".into(),
                name: "SECRET-screen".into(),
            },
            scale: 1.25,
            minimal: true,
            language: Lang::Nl,
            language_chosen: true,
            mascot_kind: MascotKind::Kero,
            mascot_name: "SECRET-pet".into(),
            style: Style::Frost,
            hide_in_capture: false,
            windows_notes: true,
            hide_windows_hud: true,
            taskbar_row: true,
            top_bar: TopBar::Always,
            claude_limits: true,
            keep_clipboard: true,
            dnd: true,
            alert_sound: AlertSound::Marimba,
            ..Settings::default()
        };
        s.add_custom("SECRET-tool");
        s.agent_mascots.turn(Helper::Claude, true, MascotKind::Michi);
        if let Some(m) = s.agent_mascots.at(Helper::Claude) {
            m.look.name = "SECRET-cat".into();
        }
        *s.agent_links.at(Helper::Claude) = true;
        s.pomodoro.focus_name = "SECRET-thesis".into();
        s.pomodoro.short_name = "SECRET-short".into();
        s.pomodoro.long_name = "SECRET-long".into();
        s.pomodoro.focus_min = 50;
        s.devices.hidden = vec!["SECRET-device".into()];
        s.devices.low_threshold = 35;
        s.agents.several = Several::First(Helper::Codex);
        s.pages.water = false;
        s.pages.order.move_to(0, 4);
        s.shortcuts = serde_json::from_value(json!({ "open": "Ctrl+Alt+J" })).unwrap();
        s.sanitized()
    }

    fn file(s: &Settings) -> Value {
        serde_json::from_slice(&write(s)).unwrap()
    }

    fn load(v: &Value, onto: &Settings) -> Settings {
        read(v.to_string().as_bytes()).unwrap().onto(onto)
    }

    #[test]
    fn every_setting_travels_or_stays() {
        for key in to_map(&Settings::default()).keys() {
            let n = TRAVELS.iter().chain(STAYS).filter(|k| *k == key).count();
            assert_eq!(n, 1, "{key}: put it in TRAVELS or in STAYS");
        }
        assert_eq!(TRAVELS.len() + STAYS.len(), to_map(&Settings::default()).len());
    }

    #[test]
    fn nothing_personal_is_in_the_file() {
        let s = mine();
        assert!(serde_json::to_string(&s).unwrap().matches("SECRET").count() >= 9);
        let text = String::from_utf8(write(&s)).unwrap();
        assert!(!text.contains("SECRET") && !text.to_lowercase().contains("secret"), "{text}");
        for key in STAYS {
            assert!(file(&s)["settings"].get(key).is_none(), "{key}");
        }
    }

    #[test]
    fn a_tool_of_the_user_is_not_in_the_file_either() {
        let mut s = mine();
        s.agents.several = Several::FirstOwn(77);
        assert!(file(&s)["settings"]["agents"].get("several").is_none());
        let mut now = Settings::default();
        now.agents.several = Several::Latest;
        assert_eq!(load(&file(&s), &now).agents.several, Several::Latest);
    }

    #[test]
    fn a_round_trip_brings_everything_that_travels() {
        for (from, to) in [(mine(), Settings::default()), (Settings::default(), mine()), (mine(), mine())] {
            let got = read(&write(&from)).unwrap().onto(&to);
            assert_eq!(file(&got), file(&from));
            // Y lo demás sigue siendo de este PC.
            let (got, to) = (to_map(&got), to_map(&to));
            for key in STAYS {
                assert_eq!(got[*key], to[*key], "{key}");
            }
        }
    }

    #[test]
    fn names_and_hidden_devices_of_this_pc_stay() {
        let mut other = Settings::default();
        other.agent_mascots.turn(Helper::Claude, true, MascotKind::Pixel);
        other.pomodoro.focus_min = 30;
        let got = load(&file(&other), &mine());
        assert_eq!((got.pomodoro.focus_min, got.pomodoro.focus_name.as_str()), (30, "SECRET-thesis"));
        assert_eq!(got.devices.hidden, ["SECRET-device"]);
        let look = got.agent_mascots.get(Helper::Claude).unwrap();
        assert_eq!((look.kind, look.name.as_str()), (MascotKind::Pixel, "SECRET-cat"));
    }

    #[test]
    fn a_file_cannot_switch_on_what_is_outside() {
        let mut v = file(&Settings::default());
        for key in STAYS {
            v["settings"][*key] = json!(true);
        }
        v["settings"]["agent_links"] = json!({ "claude": true });
        v["settings"]["devices"]["hidden"] = json!(["x"]);
        v["settings"]["custom_helpers"] = json!([{ "id": "x", "name": "x" }]);
        let now = Settings {
            autostart: false,
            update_check: false,
            ..Settings::default()
        };
        assert_eq!(load(&v, &now), now);
    }

    #[test]
    fn what_is_missing_or_unknown_changes_nothing() {
        let v = json!({ MARK: 6, SETTINGS: { "scale": 1.5, "nope": [1], "water": { "goal_ml": 3000, "nope": 1 } } });
        let mut want = mine();
        want.scale = 1.5;
        want.water.goal_ml = 3000;
        assert_eq!(load(&v, &mine()), want);
    }

    #[test]
    fn a_mood_of_the_file_replaces_ones_own_choice() {
        let own = Settings {
            mascot_own: Some(Default::default()),
            ..Settings::default()
        };
        let there = read(&write(&Settings::default())).unwrap();
        assert_eq!(there.onto(&own).mascot_own, None);
    }

    #[test]
    fn odd_values_are_kept_within_bounds() {
        let v = json!({ MARK: 6, SETTINGS: { "scale": 99, "pomodoro": 5, "shortcuts": null, "style": "Neon",
            "water": { "goal_ml": 1, "sip_ml": "x" }, "pages": { "order": "x" } } });
        let got = load(&v, &mine());
        assert_eq!(got.scale, SCALE_MAX);
        assert_eq!(got.pomodoro, mine().pomodoro, "un grupo mal escrito no lo borra");
        assert_eq!(got.shortcuts, mine().shortcuts);
        assert_eq!(got.style, Style::Classic, "lo desconocido, de fábrica");
        assert_eq!(got.water.goal_ml, 250);
    }

    #[test]
    fn the_shortcuts_are_those_of_the_file() {
        let mut other = Settings::default();
        other.shortcuts = serde_json::from_value(json!({ "close": "Ctrl+Alt+K" })).unwrap();
        assert_ne!(other.shortcuts, Settings::default().shortcuts);
        assert_eq!(load(&file(&other), &mine()).shortcuts, other.shortcuts);
    }

    #[test]
    fn a_settings_json_of_brimsy_also_loads() {
        let copy = serde_json::to_vec_pretty(&mine()).unwrap();
        let got = read(&copy).unwrap().onto(&Settings::default());
        assert_eq!(file(&got), file(&mine()));
        assert!(!got.windows_notes && got.mascot_name.is_empty());
        let bom = [b"\xEF\xBB\xBF".as_slice(), &write(&mine())].concat();
        assert!(read(&bom).is_ok(), "el Bloc de notas pone una marca delante");
    }

    #[test]
    fn a_file_that_is_no_good_says_why() {
        let whole = write(&mine());
        assert_eq!(read(&whole[..whole.len() / 2]), Err(Refusal::Broken));
        assert_eq!(read(&vec![b' '; MAX_BYTES + 1]), Err(Refusal::TooLarge));
        let cases = [
            ("", Refusal::NotOurs),
            ("hello", Refusal::NotOurs),
            ("[]", Refusal::NotOurs),
            ("{}", Refusal::NotOurs),
            (r#"{"version":5,"todo":{}}"#, Refusal::NotOurs),
            (r#"{"brimsy_settings":6}"#, Refusal::Broken),
            (r#"{"brimsy_settings":6,"settings":{}}"#, Refusal::Broken),
            (r#"{"brimsy_settings":6,"settings":[1]}"#, Refusal::Broken),
            (r#"{"brimsy_settings":"6","settings":{"scale":1}}"#, Refusal::Broken),
            (r#"{"brimsy_settings":-1,"settings":{"scale":1}}"#, Refusal::Broken),
            (r#"{"brimsy_settings":7,"settings":{"scale":1}}"#, Refusal::Newer),
            (r#"{"brimsy_settings":7,"other":1}"#, Refusal::Newer),
            (r#"{"brimsy_settings":99999999999,"settings":{"scale":1}}"#, Refusal::Newer),
            (r#"{"settings_version":7,"scale":1}"#, Refusal::Newer),
        ];
        assert_eq!(SETTINGS_VERSION, 6, "pon al día los casos de arriba");
        for (text, why) in cases {
            assert_eq!(read(text.as_bytes()), Err(why), "{text}");
        }
        assert_eq!(read(b"\xff\xfe{\x00}\x00"), Err(Refusal::NotOurs));
        let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
        assert_eq!(read(deep.as_bytes()), Err(Refusal::NotOurs));
    }
}
