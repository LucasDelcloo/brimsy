//! Eventos de prueba (D90): con `STABAR_SIMULATE=1` al arrancar, la ventana
//! auxiliar acepta un `WM_COPYDATA` con `dwData == COPYDATA_TAG` y un JSON
//! que se convierte en el mismo `AppEvent` que mandaría el servicio real.
//! Sirve para lo que este PC no puede dar: cargador, auriculares, red,
//! brillo y volver de suspensión. Sin la variable, el mensaje se ignora.

use crate::events::AppEvent;
use crate::gfx::{Image, ImageData};
use crate::state::{MediaSession, PowerState};
use notchi_core::devices::{Battery, DeviceId, DeviceKind, DeviceReading, Link, Parts, Source, Via};
use notchi_core::timeline::Timeline;
use serde_json::Value;

/// "STAB": la etiqueta del `COPYDATASTRUCT` de una simulación.
pub const COPYDATA_TAG: usize = 0x5354_4142;

/// El evento que describe `json`, o `None` si no es ninguno conocido.
pub fn parse(json: &str) -> Option<AppEvent> {
    let v: Value = serde_json::from_str(json).ok()?;
    let byte = |v: &Value| v.as_u64().filter(|n| *n <= 100).map(|n| n as u8);
    if let Some(p) = v.get("power") {
        let charging = p.get("charging")?.as_bool()?;
        return Some(AppEvent::Power(PowerState {
            has_battery: p.get("battery").and_then(Value::as_bool).unwrap_or(true),
            charging,
            percent: p.get("percent").and_then(byte),
            ac_online: p.get("ac").and_then(Value::as_bool).unwrap_or(charging),
            saver: p.get("saver").and_then(Value::as_bool).unwrap_or(false),
            limited: p.get("limited").and_then(Value::as_bool).unwrap_or(false),
        }));
    }
    if let Some(b) = v.get("bluetooth") {
        let name = b.get("name")?.as_str()?.to_string();
        return Some(AppEvent::Bluetooth {
            id: DeviceId(format!("sim:{name}")),
            kind: b
                .get("kind")
                .and_then(|k| serde_json::from_value(k.clone()).ok())
                .unwrap_or(DeviceKind::Headset),
            name,
            connected: b.get("connected").and_then(Value::as_bool).unwrap_or(true),
            battery: b.get("battery").and_then(byte),
            audio: b.get("audio").and_then(Value::as_bool).unwrap_or(true),
        });
    }
    // {"nearby":{"List":[{"id":"a","name":"Keys Mini","kind":"keyboard"}]}}
    if let Some(n) = v.get("nearby") {
        let news = serde_json::from_value(n.clone()).ok()?;
        return Some(AppEvent::Nearby { gen: 0, news });
    }
    if let Some(d) = v.get("device") {
        return device(d, byte).map(AppEvent::Device);
    }
    if let Some(m) = v.get("media") {
        return if m.is_null() { Some(AppEvent::Media(None)) } else { media(m) };
    }
    // {"players":{"names":["Spotify","Edge"],"shown":0}}: los que hay y cuál se ve.
    if let Some(p) = v.get("players") {
        let names = serde_json::from_value(p.get("names")?.clone()).ok()?;
        let apps = p
            .get("apps")
            .and_then(|a| serde_json::from_value(a.clone()).ok())
            .unwrap_or_default();
        let shown = p.get("shown").and_then(Value::as_u64).unwrap_or(0) as usize;
        return Some(AppEvent::MediaPlayers(notchi_core::players::Players { names, apps, shown }));
    }
    if let Some(d) = v.get("device_gone") {
        return Some(AppEvent::DeviceGone {
            id: DeviceId(d.get("id")?.as_str()?.to_string()),
            source: source(d.get("source")?.as_str()?)?,
        });
    }
    if let Some(n) = v.get("network") {
        return Some(AppEvent::Network {
            online: n.get("online")?.as_bool()?,
            wifi: n.get("wifi").and_then(Value::as_str).map(str::to_string),
        });
    }
    if let Some(a) = v.get("aside") {
        return a.as_bool().map(AppEvent::AsideButton);
    }
    if let Some(d) = v.get("file_drag") {
        return d.as_bool().map(AppEvent::FileDrag);
    }
    if v.get("aside_lock").is_some() {
        return Some(AppEvent::AsideLock);
    }
    if let Some(b) = v.get("brightness") {
        return byte(b).map(AppEvent::Brightness);
    }
    if let Some(p) = v.get("panel") {
        let news = serde_json::from_value(p.clone()).ok()?;
        return Some(AppEvent::Panel { news, done: 0 });
    }
    if let Some(l) = v.get("notes") {
        let list = serde_json::from_value(l.clone()).ok()?;
        return Some(AppEvent::Notes(notchi_core::panels::Notes::List(list)));
    }
    if v.get("updated").is_some() {
        return Some(AppEvent::Updated);
    }
    // {"update":"9.8.7","got":43}: una versión nueva y por dónde va.
    if let Some(u) = v.get("update") {
        let v9 = notchi_core::update::Version::parse(u.as_str()?)?;
        return Some(AppEvent::SimUpdate(v9, v.get("got").and_then(byte)));
    }
    if let Some(p) = v.get("in_use") {
        return serde_json::from_value(p.clone()).ok().map(AppEvent::InUse);
    }
    // {"mic":"muted"}, "live" o "none": lo que diría Windows del micrófono.
    if let Some(m) = v.get("mic") {
        use notchi_core::microphone::State;
        let state = match m.as_str()? {
            "live" => State::Live,
            "muted" => State::Muted,
            "none" => State::Missing,
            _ => return None,
        };
        let news = v.get("news").and_then(|n| n.as_bool()) == Some(true);
        return Some(AppEvent::Microphone { news, state, asked: false });
    }
    if let Some(k) = v.get("show_panel") {
        return serde_json::from_value(k.clone()).ok().map(AppEvent::SimPanel);
    }
    if let Some(on) = v.get("touchpad") {
        return on.as_bool().map(AppEvent::SimTouchpad);
    }
    if v.get("move").is_some() {
        return Some(AppEvent::SimMove);
    }
    // {"appointment":{"day":"2026-12-28","time":900,"title":"Dentist","place":"Main street 4"}}
    if let Some(a) = v.get("appointment") {
        return serde_json::from_value(a.clone()).ok().map(AppEvent::SimAppointment);
    }
    if let Some(on) = v.get("caps") {
        return on.as_bool().map(AppEvent::CapsLock);
    }
    if let Some(on) = v.get("num") {
        return on.as_bool().map(AppEvent::NumLock);
    }
    if let Some(on) = v.get("airplane") {
        return on.as_bool().map(AppEvent::Airplane);
    }
    if v.get("water").is_some() {
        return Some(AppEvent::SimWater);
    }
    // {"task":1}: el aviso de esa tarea.
    if let Some(id) = v.get("task") {
        return id.as_u64().map(AppEvent::SimTask);
    }
    // {"rang":"phase"} o "timer": se acaba ahora mismo.
    if let Some(what) = v.get("rang") {
        use notchi_core::stopclock::Choice;
        return match what.as_str()? {
            "phase" => Some(AppEvent::SimRang(Choice::Focus)),
            "timer" => Some(AppEvent::SimRang(Choice::Timer)),
            _ => None,
        };
    }
    // {"drop":true}: archivos encima del notch; {"drop":false}, recién soltados.
    if let Some(d) = v.get("drop") {
        return d.as_bool().map(AppEvent::SimDrop);
    }
    // {"volume":95,"muted":false}, como si lo cambiara el usuario.
    if let Some(n) = v.get("volume") {
        return Some(AppEvent::Volume {
            level: f32::from(byte(n)?) / 100.0,
            muted: v.get("muted").and_then(Value::as_bool).unwrap_or(false),
            user: true,
        });
    }
    if let Some(d) = v.get("download") {
        return Some(AppEvent::SimDownload {
            name: d.get("name")?.as_str()?.to_string(),
            kept: d.get("kept").and_then(Value::as_bool).unwrap_or(true),
        });
    }
    if let Some(p) = v.get("snip").and_then(Value::as_str) {
        return Some(AppEvent::SimSnip(p.into()));
    }
    if let Some(on) = v.get("dim") {
        return on.as_bool().map(AppEvent::SimDim);
    }
    if let Some(n) = v.get("tour") {
        use notchi_core::agent_hooks::{Helper, Links};
        let mut found = Links::default();
        let ids = v.get("helpers").and_then(Value::as_array);
        for id in ids.into_iter().flatten().filter_map(Value::as_str) {
            *found.at(Helper::ALL.into_iter().find(|h| h.id() == id)?) = true;
        }
        let part = v.get("part").and_then(Value::as_u64).unwrap_or(1);
        return Some(AppEvent::SimTour(n.as_u64()? as usize, found, part as usize));
    }
    if v.get("guide_done").is_some() {
        return Some(AppEvent::GuideDone);
    }
    // {"guide":2}: la ventana de ajustes con su guía, en ese paso.
    if let Some(n) = v.get("guide") {
        return Some(AppEvent::SimGuide(n.as_u64()? as usize));
    }
    if v.get("ask_autostart").is_some() {
        return Some(AppEvent::SimAskAutostart);
    }
    if let Some(m) = v.get("visit").and_then(Value::as_str) {
        let moments = notchi_core::visit::Moment::ALL;
        return moments
            .into_iter()
            .find(|k| format!("{k:?}").eq_ignore_ascii_case(m))
            .map(AppEvent::SimVisit);
    }
    if v.get("resume").is_some() {
        return Some(AppEvent::Resumed);
    }
    // {"screens":{"dpi":144,"on":2}}: la principal partida en dos y el usuario
    // en la segunda; {"screens":{}}, como estaba.
    if let Some(s) = v.get("screens") {
        let number = |k: &str| s.get(k).and_then(Value::as_u64);
        return Some(AppEvent::SimScreens {
            dpi: number("dpi").map_or(0, |d| d.clamp(96, 480) as u32),
            on: number("on").filter(|n| *n > 0).map(|n| n as usize),
        });
    }
    if let Some(f) = v.get("agent_full") {
        return agent_full(f);
    }
    if let Some(s) = v.get("settings") {
        return Some(AppEvent::SimSettings(s.clone()));
    }
    None
}

/// `{"who":"claude","session":1,"context":90,"minutes":300,"limit":92,"left":90}`:
/// lo que se sabe de un ayudante al acabar una respuesta, en tantos por ciento.
/// `left`, los minutos que le faltan a ese límite para volver a cero. Sin
/// `context` o sin `limit`, solo lo otro.
fn agent_full(f: &Value) -> Option<AppEvent> {
    use notchi_core::usage::{Context, Limit, Usage};
    let who = notchi_core::agent_hooks::Helper::of(f.get("who")?.as_str()?)?;
    let now = crate::clock::unix_now();
    let number = |k: &str| f.get(k).and_then(Value::as_u64).filter(|n| *n <= 1_000_000);
    let context = number("context").and_then(|used| Some((f.get("session")?.as_u64()?, Context { used, size: 100 }, now)));
    let limit = number("limit").map(|used| Limit {
        minutes: number("minutes").unwrap_or(300) as u32,
        used: used as f32,
        resets_at: now + number("left").unwrap_or(60) as i64 * 60,
    });
    let usage = Usage {
        sessions: context.into_iter().collect(),
        limits: limit.into_iter().collect(),
        limits_at: now,
        ..Usage::default()
    };
    Some(AppEvent::AgentTurn(who, usage))
}

/// `{"title","artist","app","duration","position","playing","video","art"}`;
/// `art` es `"wide"` (miniatura de vídeo) o `"square"` (carátula).
fn media(m: &Value) -> Option<AppEvent> {
    let text = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let secs = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let on = |k: &str| m.get(k).and_then(Value::as_bool).unwrap_or(false);
    let title = m.get("title")?.as_str()?.to_string();
    let artist = text("artist");
    let art = match m.get("art").and_then(Value::as_str) {
        Some("wide") => Some(test_art(110, 62)),
        Some("square") => Some(test_art(80, 80)),
        Some("grey") => Some(ImageData::new(
            80,
            80,
            (0..80u8).flat_map(|y| [60 + y, 60 + y, 60 + y, 255].repeat(80)).collect(),
        )),
        _ => None,
    };
    let timeline = Timeline::new(secs("position"), secs("duration"), crate::clock::mono(), on("playing"));
    Some(AppEvent::Media(Some(MediaSession {
        app_id: text("app"),
        app_name: text("app"),
        track_key: MediaSession::make_track_key(&title, &artist, ""),
        title,
        artist,
        album: String::new(),
        art_color: art.as_ref().map(|a| a.accent_color().unwrap_or(notchi_core::geom::palette::TEXT)),
        art,
        can_prev: true,
        can_next: true,
        can_play_pause: true,
        can_seek: timeline.has_duration(),
        timeline,
        reported_video: on("video"),
        untitled: false,
        video_pending: false,
    })))
}

/// Una imagen de prueba: cielo azul arriba y campo verde abajo.
fn test_art(w: u32, h: u32) -> Image {
    let row = |y: u32| if y < h * 3 / 5 { [220, 150, 60, 255] } else { [70, 160, 50, 255] };
    let pixels = (0..h).flat_map(|y| row(y).repeat(w as usize)).collect();
    ImageData::new(w, h, pixels)
}

/// Nombre corto del evento para el log (`sim: {kind}`).
fn source(s: &str) -> Option<Source> {
    Some(match s {
        "vendor" => Source::Vendor,
        "hid" => Source::HidStandard,
        "bluetooth" => Source::Bluetooth,
        "gamepad" => Source::Gamepad,
        "present" => Source::Present,
        _ => return None,
    })
}

fn via(s: &str) -> Option<Via> {
    Some(match s {
        "receiver" => Via::Receiver,
        "bluetooth" => Via::Bluetooth,
        "cable" => Via::Cable,
        "usb" => Via::Usb,
        _ => return None,
    })
}

/// `{"id","source","name","kind","battery","charging","asleep","left","right",
/// "case","via","address"}`; un porcentaje de más de 100 no vale.
fn device(d: &Value, byte: impl Fn(&Value) -> Option<u8>) -> Option<DeviceReading> {
    let battery = match d.get("battery") {
        Some(b) => Some(Battery {
            percent: byte(b)?,
            charging: d.get("charging").and_then(Value::as_bool),
        }),
        None => None,
    };
    Some(DeviceReading {
        id: DeviceId(d.get("id")?.as_str()?.to_string()),
        source: source(d.get("source")?.as_str()?)?,
        name: d.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
        kind: serde_json::from_value::<DeviceKind>(d.get("kind")?.clone()).ok()?,
        battery,
        parts: Parts {
            left: d.get("left").and_then(&byte),
            right: d.get("right").and_then(&byte),
            case: d.get("case").and_then(&byte),
        },
        asleep: d.get("asleep").and_then(Value::as_bool).unwrap_or(false),
        link: Link {
            via: d.get("via").and_then(Value::as_str).and_then(via),
            address: d.get("address").and_then(Value::as_str).map(Into::into),
        },
    })
}

pub fn kind(ev: &AppEvent) -> &'static str {
    match ev {
        AppEvent::Power(_) => "power",
        AppEvent::Bluetooth { .. } => "bluetooth",
        AppEvent::Network { .. } => "network",
        AppEvent::RustyRow => "row",
        AppEvent::AsideButton(_) => "aside",
        AppEvent::AsideLock => "aside_lock",
        AppEvent::FileDrag(_) => "file_drag",
        AppEvent::Brightness(_) => "brightness",
        AppEvent::Microphone { .. } => "mic",
        AppEvent::Resumed => "resume",
        AppEvent::SimMove => "move",
        AppEvent::SimAppointment(_) => "appointment",
        AppEvent::CapsLock(_) => "caps",
        AppEvent::NumLock(_) => "num",
        AppEvent::Airplane(_) => "airplane",
        AppEvent::SimWater => "water",
        AppEvent::SimTask(_) => "task",
        AppEvent::SimRang(_) => "rang",
        AppEvent::SimDrop(_) => "drop",
        AppEvent::SimDownload { .. } => "download",
        AppEvent::SimSnip(_) => "snip",
        AppEvent::SimAskAutostart => "ask_autostart",
        AppEvent::SimDim(_) => "dim",
        AppEvent::SimTour(..) => "tour",
        AppEvent::SimGuide(_) => "guide",
        AppEvent::GuideDone => "guide_done",
        AppEvent::NotchiLinks(_) => "notchi_links",
        AppEvent::SimVisit(_) => "visit",
        AppEvent::SimSettings(_) => "settings",
        AppEvent::Device(_) => "device",
        AppEvent::Nearby { .. } => "nearby",
        AppEvent::Media(_) => "media",
        AppEvent::MediaPlayers(_) => "players",
        AppEvent::AgentTurn(..) => "agent_full",
        AppEvent::DeviceGone { .. } => "device_gone",
        AppEvent::SimScreens { .. } => "screens",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::devices::{DeviceKind, Source};

    #[test]
    fn sim_parses_each_event() {
        match parse(r#"{"power":{"charging":true,"percent":64}}"#) {
            Some(AppEvent::Power(p)) => assert_eq!(
                p,
                PowerState {
                    has_battery: true,
                    charging: true,
                    percent: Some(64),
                    ac_online: true,
                    ..Default::default()
                }
            ),
            other => panic!("{other:?}"),
        }
        match parse(r#"{"bluetooth":{"name":"Test Buds","battery":80}}"#) {
            Some(AppEvent::Bluetooth {
                name,
                connected,
                battery,
                audio,
                ..
            }) => {
                assert_eq!(name, "Test Buds");
                assert!(connected && audio);
                assert_eq!(battery, Some(80));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse(r#"{"network":{"online":false}}"#),
            Some(AppEvent::Network { online: false, wifi: None })
        ));
        match parse(r#"{"network":{"online":true,"wifi":"TestNet"}}"#) {
            Some(AppEvent::Network {
                online: true,
                wifi: Some(w),
            }) => assert_eq!(w, "TestNet"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(parse(r#"{"brightness":70}"#), Some(AppEvent::Brightness(70))));
        assert!(matches!(parse(r#"{"resume":true}"#), Some(AppEvent::Resumed)));
        match parse(r#"{"appointment":{"day":"2026-12-28","time":900,"title":"Dentist"}}"#) {
            Some(AppEvent::SimAppointment(a)) => assert_eq!((a.time, a.title.as_str(), a.place.as_str()), (Some(900), "Dentist", "")),
            other => panic!("{other:?}"),
        }
        assert!(matches!(parse(r#"{"ask_autostart":true}"#), Some(AppEvent::SimAskAutostart)));
        let Some(AppEvent::SimTour(7, found, 1)) = parse(r#"{"tour":7,"helpers":["claude","codex"]}"#) else {
            panic!("no es la visita")
        };
        assert!(found.get(notchi_core::agent_hooks::Helper::Codex) && !found.get(notchi_core::agent_hooks::Helper::Cursor));
        assert!(matches!(parse(r#"{"guide":3}"#), Some(AppEvent::SimGuide(3))));
        assert!(parse(r#"{"tour":7,"helpers":["nobody"]}"#).is_none());
        assert!(matches!(parse(r#"{"tour":4,"part":3}"#), Some(AppEvent::SimTour(4, _, 3))));
        assert!(matches!(parse(r#"{"guide_done":true}"#), Some(AppEvent::GuideDone)));
        assert!(parse(r#"{"nada":1}"#).is_none());
        assert!(parse("no es json").is_none());
    }

    #[test]
    fn parses_device() {
        let j = r#"{"device":{"id":"ctr:x","source":"vendor","name":"Ratón","kind":"mouse","battery":12,"charging":false}}"#;
        match parse(j) {
            Some(AppEvent::Device(r)) => {
                assert_eq!(r.id.0, "ctr:x");
                assert_eq!(r.source, Source::Vendor);
                assert_eq!(r.kind, DeviceKind::Mouse);
                assert_eq!(r.battery.map(|b| (b.percent, b.charging)), Some((12, Some(false))));
                assert!(!r.asleep);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse(r#"{"nearby":{"List":[{"id":"a","name":"K","kind":"keyboard"}]}}"#),
            Some(AppEvent::Nearby { news: notchi_core::nearby::News::List(l), .. }) if l.len() == 1
        ));
        let asleep = r#"{"device":{"id":"ctr:x","source":"bluetooth","name":"A","kind":"headset","asleep":true}}"#;
        match parse(asleep) {
            Some(AppEvent::Device(r)) => assert!(r.asleep && r.battery.is_none() && r.source == Source::Bluetooth),
            other => panic!("{other:?}"),
        }
        match parse(r#"{"device_gone":{"id":"ctr:x","source":"hid"}}"#) {
            Some(AppEvent::DeviceGone { id, source }) => assert_eq!((id.0.as_str(), source), ("ctr:x", Source::HidStandard)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn parses_earbuds() {
        let j = r#"{"device":{"id":"ctr:x","source":"vendor","name":"B","kind":"headset","battery":40,"left":40,"right":55}}"#;
        match parse(j) {
            Some(AppEvent::Device(r)) => assert_eq!((r.parts.left, r.parts.right, r.parts.case), (Some(40), Some(55), None)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rejects_device_over_100() {
        let j = r#"{"device":{"id":"ctr:x","source":"vendor","name":"R","kind":"mouse","battery":150}}"#;
        assert!(parse(j).is_none());
        assert!(parse(r#"{"device":{"id":"ctr:x","source":"nope","name":"R","kind":"mouse","battery":1}}"#).is_none());
    }

    #[test]
    fn sim_parses_media() {
        let j = r#"{"media":{"title":"Un vídeo","artist":"Canal","app":"Edge","duration":100,"position":60,"art":"wide"}}"#;
        match parse(j) {
            Some(AppEvent::Media(Some(m))) => {
                assert_eq!(
                    (m.title.as_str(), m.artist.as_str(), m.app_name.as_str()),
                    ("Un vídeo", "Canal", "Edge")
                );
                assert_eq!((m.timeline.position_s, m.timeline.duration_s), (60.0, 100.0));
                assert!(m.is_video() && m.can_seek && m.can_next && !m.is_playing());
                assert_eq!(m.art.map(|a| (a.width, a.height)), Some((110, 62)));
                assert_eq!(m.track_key, MediaSession::make_track_key("Un vídeo", "Canal", ""));
            }
            other => panic!("{other:?}"),
        }
        // Un directo: sin duración no se puede saltar.
        match parse(r#"{"media":{"title":"Directo","video":true,"playing":true}}"#) {
            Some(AppEvent::Media(Some(m))) => {
                assert!(m.is_video() && m.is_playing() && !m.can_seek && m.art.is_none());
            }
            other => panic!("{other:?}"),
        }
        match parse(r#"{"media":{"title":"Canción","duration":100,"art":"square"}}"#) {
            Some(AppEvent::Media(Some(m))) => assert!(!m.is_video() && m.art.is_some()),
            other => panic!("{other:?}"),
        }
        let none = parse(r#"{"media":null}"#).unwrap();
        assert!(matches!(none, AppEvent::Media(None)));
        assert_eq!(kind(&none), "media");
        assert!(parse(r#"{"media":{"artist":"sin título"}}"#).is_none());
    }

    #[test]
    fn sim_parses_the_players() {
        match parse(r#"{"players":{"names":["Spotify","Edge"],"shown":1}}"#) {
            Some(AppEvent::MediaPlayers(p)) => assert_eq!((p.names.len(), p.next()), (2, Some(("", "Spotify")))),
            other => panic!("{other:?}"),
        }
        assert!(parse(r#"{"players":{"names":"Spotify"}}"#).is_none());
    }

    #[test]
    fn sim_parses_the_microphone() {
        use notchi_core::microphone::State;
        for (word, is) in [("live", State::Live), ("muted", State::Muted), ("none", State::Missing)] {
            match parse(&format!(r#"{{"mic":"{word}"}}"#)) {
                Some(AppEvent::Microphone {
                    state,
                    asked: false,
                    news: false,
                }) => assert_eq!(state, is),
                other => panic!("{other:?}"),
            }
        }
        assert!(parse(r#"{"mic":true}"#).is_none());
    }

    #[test]
    fn parses_how_full_a_helper_is() {
        match parse(r#"{"agent_full":{"who":"claude","session":7,"context":90,"limit":92,"left":90}}"#) {
            Some(AppEvent::AgentTurn(who, u)) => {
                assert_eq!(who.id(), "claude");
                assert_eq!((u.sessions[0].0, u.sessions[0].1.share()), (7, 0.9));
                assert_eq!((u.limits[0].minutes, u.limits[0].resets_at - u.limits_at), (300, 90 * 60));
            }
            other => panic!("{other:?}"),
        }
        match parse(r#"{"agent_full":{"who":"codex","limit":95,"minutes":10080}}"#) {
            Some(AppEvent::AgentTurn(_, u)) => assert!(u.sessions.is_empty() && u.limits[0].minutes == 10_080),
            other => panic!("{other:?}"),
        }
        assert!(parse(r#"{"agent_full":{"who":"nobody","limit":95}}"#).is_none());
    }

    #[test]
    fn sim_kind_names_the_event() {
        assert_eq!(kind(&parse(r#"{"brightness":70}"#).unwrap()), "brightness");
        assert_eq!(kind(&AppEvent::Resumed), "resume");
        assert_eq!(
            kind(&parse(r#"{"device_gone":{"id":"a","source":"gamepad"}}"#).unwrap()),
            "device_gone"
        );
    }

    #[test]
    fn sim_parses_the_screens() {
        let got = |j: &str| match parse(j) {
            Some(AppEvent::SimScreens { dpi, on }) => (dpi, on),
            other => panic!("{other:?}"),
        };
        assert_eq!(got(r#"{"screens":{"dpi":144,"on":2}}"#), (144, Some(2)));
        assert_eq!(got(r#"{"screens":{"dpi":96}}"#), (96, None));
        assert_eq!(got(r#"{"screens":{}}"#), (0, None));
    }

    #[test]
    fn sim_parses_settings() {
        match parse(r#"{"settings":{"huds":{"volume":false}}}"#) {
            Some(AppEvent::SimSettings(v)) => assert_eq!(v["huds"]["volume"], serde_json::json!(false)),
            other => panic!("{other:?}"),
        }
    }
}
