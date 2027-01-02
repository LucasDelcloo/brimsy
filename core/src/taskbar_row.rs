//! La fila de la barra de tareas dentro del notch: el botón de Inicio (y un
//! buscador) a la izquierda y, a la derecha, lo mismo que la isla derecha de
//! Rusty Files y en su orden. Aquí, lo que cuenta su dock (`dock.json`) y
//! dónde va cada cosa; dibujarlo y pulsarlo es de la app.

use crate::geom::Rect;
use crate::settings::{Settings, TopBar};
use crate::tray_icons::Click;

/// Lo que la fila cambia en el PC, aparte de verse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    /// Sigue lo que cuenta el dock de Rusty Files.
    pub follows_dock: bool,
    /// El dock quita sus islas de los lados.
    pub hides_dock: bool,
    /// La tecla de Windows abre el Inicio del notch.
    pub win_key: bool,
    /// La barra a lo ancho, que guarda sitio a las ventanas.
    pub bar: TopBar,
}

/// Solo salen de los ajustes guardados: la fila de prueba de la visita guiada
/// no llega aquí, así que ni se queda con la tecla de Windows, ni guarda sitio,
/// ni toca el dock.
pub fn effects(s: &Settings) -> Effects {
    let on = s.taskbar_row;
    Effects {
        follows_dock: on,
        hides_dock: on && s.taskbar_hides_dock,
        win_key: on && s.taskbar_win_key,
        bar: if on { s.top_bar } else { TopBar::Off },
    }
}

/// Un botón de estado, con el nombre que le da Rusty Files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Eject,
    Security,
    Network,
    Volume,
    Battery,
}

impl Button {
    pub fn key(self) -> &'static str {
        match self {
            Button::Eject => "eject",
            Button::Security => "security",
            Button::Network => "network",
            Button::Volume => "volume",
            Button::Battery => "battery",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        use Button::*;
        [Eject, Security, Network, Volume, Battery].into_iter().find(|b| b.key() == key)
    }
}

/// Sin el dock de Rusty Files (o uno que no lo cuenta): los de siempre.
pub const USUAL: [Button; 4] = [Button::Security, Button::Network, Button::Volume, Button::Battery];

/// Lo que cuenta el dock de Rusty Files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustyRow {
    /// La tubería en la que escucha.
    pub pipe: String,
    /// Su proceso; un dock que no lo dice tampoco sabe quitar sus islas.
    pub pid: Option<u32>,
    pub buttons: Vec<Button>,
    pub notifications: u32,
    /// Deja que otro abra su Inicio con la tecla de Windows.
    pub lends_start: bool,
    /// Cuenta los iconos de la bandeja y pasa los clics.
    pub tells_tray: bool,
}

/// Solo se le habla a la tubería de su dock, no a la que diga un archivo.
pub const PIPE: &str = r"\\.\pipe\rustyfiles-dock-";

pub fn parse(json: &str) -> Option<RustyRow> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let pipe = v.get("pipe")?.as_str()?;
    if pipe.strip_prefix(PIPE)?.contains(['\\', '/']) {
        return None;
    }
    let mut buttons = Vec::new();
    for b in v.get("buttons")?.as_array()?.iter().filter_map(|b| Button::from_key(b.as_str()?)) {
        if !buttons.contains(&b) {
            buttons.push(b);
        }
    }
    let knows = |what: &str| {
        v.get("knows")
            .and_then(|k| k.as_array())
            .is_some_and(|k| k.iter().any(|w| w.as_str() == Some(what)))
    };
    let count = v.get("notifications").and_then(|n| n.as_u64()).unwrap_or(0);
    Some(RustyRow {
        pipe: pipe.to_string(),
        pid: v.get("pid").and_then(|p| p.as_u64()).and_then(|p| u32::try_from(p).ok()),
        buttons,
        notifications: count.min(u32::MAX as u64) as u32,
        lends_start: knows("start"),
        tells_tray: knows("tray"),
    })
}

/// Un icono de la bandeja como lo cuenta el dock (`dock-tray.json`): su
/// dibujo, si lo tiene, en píxeles BGRA premultiplicados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIcon {
    pub key: u64,
    pub tip: String,
    pub picture: Option<(u32, u32, Vec<u8>)>,
}

/// Los de este dock (`pid`); el archivo de otro que ya no está no vale.
pub fn tray(json: &str, pid: u32) -> Option<Vec<TrayIcon>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v.get("pid")?.as_u64()? != pid as u64 {
        return None;
    }
    let icon = |i: &serde_json::Value| {
        let side = |k: &str| {
            i.get(k)
                .and_then(|n| n.as_u64())
                .filter(|n| (1..=256).contains(n))
                .map(|n| n as u32)
        };
        let picture = || {
            let (w, h) = (side("width")?, side("height")?);
            let hex = i.get("rgba")?.as_str()?.as_bytes();
            let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
            let rgba: Vec<u8> = hex
                .as_chunks::<2>()
                .0
                .iter()
                .map_while(|p| Some(digit(p[0])? << 4 | digit(p[1])?))
                .collect();
            if rgba.len() != (w * h * 4) as usize {
                return None;
            }
            let pre = |c: u8, a: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
            let bgra = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [pre(p[2], p[3]), pre(p[1], p[3]), pre(p[0], p[3]), p[3]]);
            Some((w, h, bgra.collect()))
        };
        Some(TrayIcon {
            key: i.get("key")?.as_u64()?,
            tip: i.get("tip").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
            picture: picture(),
        })
    };
    Some(v.get("icons")?.as_array()?.iter().filter_map(icon).collect())
}

/// Que mire si se le ha pedido su fila.
pub const ROW_TELL: &str = "row tell\n";

pub const TRAY_TELL: &str = "tray tell\n";

pub fn tray_click(key: u64, click: Click) -> String {
    let how = match click {
        Click::Left => "left",
        Click::Double => "double",
        Click::Right => "right",
    };
    format!("tray click {how} {key}\n")
}

/// Que la tecla de Windows abra aquí el Inicio, y no el del dock, o que vuelva.
pub fn start_away(pid: Option<u32>) -> String {
    pid.map_or("start back\n".into(), |p| format!("start away {p}\n"))
}

/// Lo que se le dice al dock para que quite sus islas de los lados: quién las
/// sustituye y, en píxeles, dónde queda el notch cerrado, bajo el que abre sus
/// paneles.
pub fn sides_away(pid: u32, (l, t, r, b): (i32, i32, i32, i32)) -> String {
    format!("sides away {pid} {l} {t} {r} {b}\n")
}

pub const SIDES_BACK: &str = "sides back\n";

/// El número sobre la campana, como en el dock; nada sin avisos.
pub fn badge(count: u32) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

/// El volumen tras `notches` pasos de rueda: un 2 % cada uno, como en Windows.
pub fn volume_after(level: f32, notches: f32) -> f32 {
    ((level * 50.0).round() + notches).clamp(0.0, 50.0) / 50.0
}

/// Lo que se pulsa: alto de la fila y ancho de cada botón.
pub const H: f32 = 28.0;
pub const BUTTON: f32 = 22.0;
/// El del micrófono en uso: tiene su sitio para que se acierte.
const MIC: f32 = 24.0;
const CHEVRON: f32 = 18.0;
const BELL: f32 = 24.0;
const START: f32 = 26.0;
/// Del borde del notch a la fila, y a los lados de la raya.
const MARGIN: f32 = 14.0;
const SEP_GAP: f32 = 5.0;
/// El buscador: su alto, y entre qué anchos se enseña.
const SEARCH_H: f32 = 22.0;
const SEARCH_W: (f32, f32) = (64.0, 150.0);
const SEARCH_GAP: f32 = 8.0;

/// Dónde va cada cosa, en dp.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub start: Rect,
    pub search: Option<Rect>,
    pub chevron: Rect,
    /// El del micrófono, mientras un programa lo usa.
    pub mic: Option<Rect>,
    pub buttons: Vec<(Button, Rect)>,
    /// La raya antes del reloj; sin botones no la hay.
    pub separator: Option<f32>,
    pub clock: Rect,
    pub bell: Rect,
}

/// Lo que hay que saber para colocarla.
pub struct Fit<'a> {
    pub body: Rect,
    /// Centro vertical de la fila.
    pub cy: f32,
    /// Lo que se deja libre antes del chevrón (la luna).
    pub aside: f32,
    /// Un programa usa el micrófono.
    pub mic: bool,
    pub buttons: &'a [Button],
    pub battery_w: f32,
    pub clock_w: f32,
    pub search: bool,
}

/// De derecha a izquierda, como la isla: campana, reloj, raya, botones y el
/// chevrón; el Inicio, a la izquierda, y el buscador en lo que quede.
pub fn layout(f: Fit) -> Layout {
    let slot = |x: f32, w: f32| Rect::new(x, f.cy - H / 2.0, w, H);
    let mut x = f.body.right() - MARGIN - BELL + 2.0;
    let bell = slot(x, BELL);
    x -= f.clock_w;
    let clock = slot(x, f.clock_w);
    let separator = (!f.buttons.is_empty()).then(|| {
        x -= SEP_GAP;
        let at = x;
        x -= SEP_GAP;
        at
    });
    let mut buttons: Vec<(Button, Rect)> = Vec::with_capacity(f.buttons.len());
    for b in f.buttons.iter().rev() {
        let w = if *b == Button::Battery { f.battery_w + 6.0 } else { BUTTON };
        x -= w;
        buttons.push((*b, slot(x, w)));
    }
    buttons.reverse();
    let mic = f.mic.then(|| {
        x -= MIC;
        slot(x, MIC)
    });
    let chevron = slot(x - CHEVRON, CHEVRON);
    let start = slot(f.body.x + MARGIN - 4.0, START);
    let room = chevron.x - f.aside - SEARCH_GAP - (start.right() + SEARCH_GAP);
    let search = (f.search && room >= SEARCH_W.0)
        .then(|| Rect::new(start.right() + SEARCH_GAP, f.cy - SEARCH_H / 2.0, room.min(SEARCH_W.1), SEARCH_H));
    Layout {
        start,
        search,
        chevron,
        mic,
        buttons,
        separator,
        clock,
        bell,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_docks_row_is_read_in_its_order() {
        let r = parse(
            r#"{"pipe":"\\\\.\\pipe\\rustyfiles-dock-me","buttons":["volume","ime-mode","network","volume"],"notifications":2,"more":1}"#,
        )
        .unwrap();
        assert_eq!(r.buttons, [Button::Volume, Button::Network], "lo que no se conoce no estorba");
        assert_eq!(r.notifications, 2);
    }

    #[test]
    fn only_the_docks_own_pipe_is_spoken_to() {
        for pipe in [
            r"\\\\.\\pipe\\other",
            r"\\\\server\\pipe\\rustyfiles-dock-me",
            r"\\\\.\\pipe\\rustyfiles-dock-a\\..\\b",
        ] {
            let json = format!(r#"{{"pipe":"{pipe}","buttons":[],"notifications":0}}"#);
            assert_eq!(parse(&json), None, "{pipe}");
        }
        assert_eq!(parse("{"), None);
    }

    /// Un dock anterior no dice su proceso, y tampoco sabe quitar sus islas.
    #[test]
    fn only_a_dock_that_gives_its_process_is_asked_to_step_aside() {
        let json = |more: &str| format!(r#"{{"pipe":"\\\\.\\pipe\\rustyfiles-dock-me","buttons":[]{more}}}"#);
        assert_eq!(parse(&json(r#","pid":4210"#)).unwrap().pid, Some(4210));
        assert_eq!(parse(&json("")).unwrap().pid, None);
        assert_eq!(parse(&json(r#","pid":"x""#)).unwrap().pid, None);
        assert_eq!(sides_away(7, (-150, 0, 150, 30)), "sides away 7 -150 0 150 30\n");
    }

    #[test]
    fn a_dock_says_what_else_it_can_do() {
        let of = |more: &str| parse(&format!(r#"{{"pipe":"\\\\.\\pipe\\rustyfiles-dock-me","buttons":[]{more}}}"#)).unwrap();
        let old = of("");
        assert!(!old.lends_start && !old.tells_tray);
        let new = of(r#","knows":["tray","start","more"]"#);
        assert!(new.lends_start && new.tells_tray);
        assert_eq!(
            (start_away(Some(7)), start_away(None)),
            ("start away 7\n".into(), "start back\n".into())
        );
        assert_eq!(tray_click(9, Click::Right), "tray click right 9\n");
        assert_eq!(tray_click(9, Click::Double), "tray click double 9\n");
    }

    #[test]
    fn the_tray_comes_with_its_pictures() {
        let json = r#"{"pid":7,"icons":[
            {"key":1,"tip":"Mail","width":1,"height":1,"rgba":"ff800080"},
            {"key":2,"tip":"Cloud","width":2,"height":1,"rgba":"ff"},
            {"tip":"no key"}]}"#;
        let t = tray(json, 7).unwrap();
        assert_eq!(t[0].picture, Some((1, 1, vec![0, 64, 128, 128])));
        assert_eq!((t.len(), t[1].tip.as_str(), &t[1].picture), (2, "Cloud", &None));
        assert_eq!(tray(json, 8), None, "de otro dock");
    }

    #[test]
    fn the_badge_stops_at_99() {
        assert_eq!(badge(0), None);
        assert_eq!(badge(2).as_deref(), Some("2"));
        assert_eq!(badge(100).as_deref(), Some("99+"));
    }

    #[test]
    fn the_wheel_moves_the_volume_two_percent() {
        assert!((volume_after(0.5, 1.0) - 0.52).abs() < 1e-6);
        assert_eq!(volume_after(0.01, -3.0), 0.0);
        assert_eq!(volume_after(1.0, 2.0), 1.0);
    }

    fn fit(buttons: &[Button], aside: f32, search: bool) -> Layout {
        fit_mic(buttons, aside, search, false)
    }

    fn fit_mic(buttons: &[Button], aside: f32, search: bool, mic: bool) -> Layout {
        layout(Fit {
            mic,
            body: Rect::new(0.0, 0.0, 420.0, 140.0),
            cy: 18.0,
            aside,
            buttons,
            battery_w: 31.0,
            clock_w: 60.0,
            search,
        })
    }

    #[test]
    fn nothing_overlaps() {
        let all = [Button::Eject, Button::Security, Button::Network, Button::Volume, Button::Battery];
        for (aside, search, mic) in [
            (0.0, true, false),
            (0.0, false, false),
            (18.0, true, false),
            (0.0, true, true),
            (18.0, false, true),
        ] {
            let l = fit_mic(&all, aside, search, mic);
            let mut row = vec![l.start];
            row.extend(l.search);
            row.push(l.chevron);
            assert_eq!(l.mic.is_some(), mic);
            assert!(l.mic.is_none_or(|m| m.w >= 24.0 && m.h >= 24.0), "se acierta");
            row.extend(l.mic);
            row.extend(l.buttons.iter().map(|b| b.1));
            row.push(l.clock);
            row.push(l.bell);
            assert!(row.windows(2).all(|w| w[0].right() <= w[1].x + 0.01), "{row:?}");
            assert!(l.bell.right() <= 420.0 - 8.0);
            assert_eq!(l.search.is_some(), search, "cabe con todos los botones");
            assert!(l.search.is_none_or(|s| s.right() <= l.chevron.x - aside));
        }
    }

    #[test]
    fn it_changes_the_pc_only_when_it_is_set() {
        let mut s = Settings {
            top_bar: TopBar::Always,
            taskbar_row: false,
            taskbar_win_key: true,
            ..Settings::default()
        };
        // Todo encendido, pero sin la fila: ni la de prueba hace nada.
        assert!(s.taskbar_win_key && s.taskbar_hides_dock);
        let none = Effects {
            follows_dock: false,
            hides_dock: false,
            win_key: false,
            bar: TopBar::Off,
        };
        assert_eq!(effects(&s), none);
        s.taskbar_row = true;
        assert!(effects(&s).win_key && effects(&s).hides_dock && effects(&s).follows_dock);
        assert_eq!(effects(&s).bar, TopBar::Always);
        (s.taskbar_win_key, s.taskbar_hides_dock) = (false, false);
        assert!(!effects(&s).win_key && !effects(&s).hides_dock);
    }

    #[test]
    fn without_buttons_there_is_no_line() {
        let l = fit(&[], 0.0, false);
        assert_eq!(l.separator, None);
        assert_eq!(l.chevron.right(), l.clock.x);
    }
}
