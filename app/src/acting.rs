//! La mascota dentro de un aviso o de un HUD (`notchi_core::acting`): qué
//! escena toca a cada uno, y cómo queda con ella. Sin mascota, o si no le
//! toca salir, el aviso es el de siempre.

use crate::activities::{peek_battery, system_peek_text};
use crate::battery;
use crate::clock;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::{crown_and_mouth, draw_mascot};
use crate::props::{self, faded};
use crate::state::{AppState, Did, HudKind, PeekKind, PowerState};
use crate::ui::Ui;
use notchi_core::acting::{Play, Thing, LEAD_S};
use notchi_core::devices::DeviceKind;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::mascot::Pose;
use notchi_core::pomodoro::Phase;
use notchi_core::scenes::{self, Prop};
use notchi_core::settings::Settings;
use notchi_core::visit::{Moment, Visit};

/// El centro de la cara en un aviso, y dónde empieza el texto a su lado.
const FACE: Point = Point::new(42.0, 31.0);
pub const TEXT_X: f32 = 80.0;
/// El sitio de la cara.
const ROOM: (f32, f32) = (60.0, 30.0);
/// El aviso de beber: a su texto y su botón les hace falta lo que ocupa ella.
const WATER_W: f32 = 334.0;
/// Lo mismo en una pregunta y en una tarea, con su despertador.
const ASK_W: f32 = 334.0;
const TASK_W: f32 = 340.0;
/// Y en una cuenta que se acabó: su botón dice qué empieza.
const CLOCK_W: f32 = 364.0;
/// La cara junto a unos botones, y su tamaño.
const SIDE_FACE: Point = Point::new(36.0, 31.0);
const SIDE_K: f32 = 0.94;
const ALARM_X: f32 = 67.0;
/// Dónde empieza el texto con ella delante: en una tarea, tras el despertador.
pub const TASK_X: f32 = 86.0;
pub const ASK_X: f32 = 78.0;
/// Un HUD, y lo que crece el del brillo o el volumen mientras sale ella.
const HUD_W: f32 = 220.0;
const LIGHT_W: f32 = 54.0;
/// Contesta a lo que acaba de pasar y dura poco.
const FPS: f64 = 60.0;

/// La escena de un aviso, si tiene una.
pub fn of_peek(k: &PeekKind, power: &PowerState) -> Option<Play> {
    use notchi_core::agent::NoticeKind;
    Some(match k {
        PeekKind::Download { kept: true, .. } => Play::Catch,
        PeekKind::Download { kept: false, .. } => Play::Loaded,
        PeekKind::Water => Play::Thirsty,
        PeekKind::Network { online: false, .. } => Play::Offline,
        PeekKind::Network { online: true, .. } => Play::Online,
        PeekKind::Gear {
            kind: DeviceKind::Headset, ..
        } => Play::Listen,
        PeekKind::Gear {
            kind: DeviceKind::Gamepad, ..
        } => Play::Pad,
        PeekKind::Charger { charging: true, percent } => match percent {
            Some(p) if *p >= 100 || battery::held(power, *p) => Play::Guard,
            _ => Play::Charge,
        },
        PeekKind::LowBattery { .. } => Play::Tired,
        PeekKind::Updated => Play::Party,
        PeekKind::Update(_) => Play::Gift,
        PeekKind::Task(_) | PeekKind::PhaseOver | PeekKind::TimerOver => Play::Alarm,
        PeekKind::TaskTold { done: true, .. } => Play::Ticked,
        PeekKind::TaskTold { done: false, .. } => Play::Later,
        PeekKind::AskAutostart | PeekKind::AskLinks => Play::Ask,
        PeekKind::Agent(n) => match n.kind {
            NoticeKind::Fail => Play::Oops,
            NoticeKind::Wait => Play::Nudge,
            NoticeKind::Done(_) => Play::Cheer,
            _ => return None,
        },
        _ => return None,
    })
}

/// La de un HUD; `phase`, la del Pomodoro. La del brillo y la del volumen solo
/// salen al cruzar su límite (`watch_light`).
pub fn of_hud(k: &HudKind, phase: Phase) -> Option<Play> {
    Some(match k {
        HudKind::CapsLock(true) => Play::Shout,
        HudKind::CapsLock(false) => Play::Calm,
        HudKind::NumLock(true) => Play::NumOn,
        HudKind::NumLock(false) => Play::NumOff,
        HudKind::Airplane(true) => Play::AirplaneOn,
        HudKind::Airplane(false) => Play::AirplaneOff,
        HudKind::Did(Did::Mic(mic)) => match mic.muted()? {
            true => Play::MicMute,
            false => Play::MicLive,
        },
        HudKind::Did(Did::Dnd(true)) => Play::Mask,
        HudKind::Did(Did::Dnd(false)) => Play::Fresh,
        HudKind::Did(Did::Timer(false)) => Play::Pause,
        HudKind::Did(Did::Timer(true)) if phase == Phase::Focus => Play::Focus,
        HudKind::Did(Did::Timer(true)) => Play::Break,
        _ => return None,
    })
}

/// Los segundos que le hacen falta a un aviso de `secs` con su escena: si ella
/// ocupa el centro, el texto dura lo mismo que sin ella.
pub fn peek_secs(play: Option<Play>, s: &Settings, calm: bool, secs: f64) -> f64 {
    match play.filter(|p| !calm && p.comes(s)) {
        Some(p) => match scenes::stage(p) {
            Some(stage) => secs + LEAD_S + stage.words as f64,
            None if p == Play::Tired => secs.max(LEAD_S + p.secs() + 0.3),
            None => secs,
        },
        None => secs,
    }
}

/// Lo mismo con un HUD.
pub fn hud_secs(k: &HudKind, scene: Option<(Play, f64)>, s: &Settings, secs: f64) -> f64 {
    match (k, scene) {
        _ if peeks_in(k) => (left(k, scene) + 0.4).max(secs),
        (k, Some((p, _))) if k.in_words() && p.comes(s) => (LEAD_S + p.secs() + 0.3).max(secs),
        _ => secs,
    }
}

/// La escena que empieza ahora. Sin efectos de animación en Windows, ninguna:
/// está ya como acaba.
pub fn starting(play: Option<Play>, calm: bool) -> Option<(Play, f64)> {
    play.filter(|_| !calm).map(|p| (p, clock::mono()))
}

/// El icono de la derecha de un aviso.
pub const PEEK_ICON: f32 = 18.0;
/// Lo ancho que es un aviso, si no pide otra cosa.
pub const PEEK_W: f32 = 310.0;

pub fn peek_width(k: &PeekKind, s: &Settings) -> f32 {
    match k {
        PeekKind::Tour => crate::pages::tour::HELLO_W,
        PeekKind::Water if Play::Thirsty.comes(s) => WATER_W,
        PeekKind::Task(_) | PeekKind::TaskTold { .. } if Play::Alarm.comes(s) => TASK_W,
        PeekKind::PhaseOver | PeekKind::TimerOver if Play::Alarm.comes(s) => CLOCK_W,
        PeekKind::AskAutostart | PeekKind::AskLinks if Play::Ask.comes(s) => ASK_W,
        _ => PEEK_W,
    }
}

/// Si en ese HUD ella solo se asoma al cruzar un límite.
fn peeks_in(k: &HudKind) -> bool {
    matches!(k, HudKind::Brightness(_) | HudKind::Volume { .. })
}

pub fn hud_width(k: &HudKind, scene: Option<(Play, f64)>) -> f32 {
    HUD_W + if left(k, scene) > 0.0 { LIGHT_W } else { 0.0 }
}

/// Lo que le queda a la que se asoma por el brillo o el volumen (s).
pub fn left(k: &HudKind, scene: Option<(Play, f64)>) -> f64 {
    let Some((p, at)) = scene else { return 0.0 };
    let its = match k {
        HudKind::Brightness(_) => matches!(p, Play::Dazzled | Play::Dusk),
        HudKind::Volume { .. } => matches!(p, Play::Blast | Play::Mute | Play::Unmute),
        _ => false,
    };
    if its {
        at + LEAD_S + p.secs() - clock::mono()
    } else {
        0.0
    }
}

/// Por dónde va `play` (s). Un aviso que ya se va, o sin efectos de animación
/// en Windows, está como acabó.
fn since(ui: &mut Ui, st: &AppState, play: Play) -> f64 {
    let Some((_, at)) = st.scene.filter(|(p, _)| *p == play) else {
        return f64::INFINITY;
    };
    let t = clock::mono() - at - LEAD_S;
    if t < play.secs() {
        ui.request_live_fps(FPS);
    }
    t
}

/// La cara de `play` ahora mismo.
pub fn pose(ui: &mut Ui, st: &AppState, play: Play) -> Pose {
    let t = since(ui, st, play);
    play.pose(t)
}

/// Ella a escala `k`, con la cara en `face`, asomada al borde de `body`.
fn draw_scaled(ui: &mut Ui, body: Rect, face: Point, k: f32, pose: Pose) {
    ui.c.clip(body);
    props::placed(ui, face, 0.0, k, |ui| {
        let room = Rect::from_center(Point::new(0.0, 0.0), body.w / k, body.h / k);
        draw_mascot(ui, room, pose);
    });
    ui.c.unclip();
}

/// La escena que ocurre en el centro de un aviso, antes que su texto. Devuelve
/// cuánto se ve ya este.
pub fn draw_stage(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) -> f32 {
    let Some(play) = of_peek(k, &st.power).filter(|p| p.comes(&st.settings)) else {
        return 1.0;
    };
    let Some(stage) = scenes::stage(play) else {
        return 1.0;
    };
    let t = since(ui, st, play);
    if t < play.secs() {
        let c = body.center();
        let pose = play.pose(t);
        draw_scaled(ui, body, Point::new(c.x + stage.at.0, c.y + stage.at.1), stage.scale, pose);
        if let Some(prop) = play.prop(t) {
            ui.c.clip(body);
            props::draw(ui, c, prop, &pose, body.h);
            ui.c.unclip();
        }
    }
    scenes::words(play, t)
}

/// La de un aviso con botones, a la izquierda: el despertador de una tarea, o
/// una pregunta, donde `yes` y `no` dicen lo cerca que se está de cada
/// respuesta. `false` si no sale.
pub fn draw_side(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind, (yes, no): (f32, f32)) -> bool {
    let Some(play) = of_peek(k, &st.power).filter(|p| p.comes(&st.settings)) else {
        return false;
    };
    let t = since(ui, st, play);
    let pose = match play {
        Play::Ask => scenes::asked(t.clamp(0.0, play.secs()) as f32, yes, no),
        _ => play.pose(t),
    };
    let face = Point::new(body.x + SIDE_FACE.x, body.y + SIDE_FACE.y);
    draw_scaled(ui, body, face, SIDE_K, pose);
    if let Some(prop) = play.prop(t) {
        props::draw(ui, Point::new(body.x + ALARM_X, body.center().y), prop, &pose, body.h);
    }
    true
}

/// Lo que hay junto a una visita en el notch cerrado: el café de un descanso, o
/// la luz de la cámara o del micrófono a la que mira.
pub fn draw_visit_prop(ui: &mut Ui, st: &AppState, body: Rect, v: &Visit, pose: &Pose) {
    let t = v.at(ui.now);
    let shown = 1.0 - pose.hidden;
    let c = body.center();
    match v.moment {
        Moment::Break => {
            if let Some(cup @ Prop::Coffee { .. }) = Play::Break.prop(t) {
                faded(ui, shown, |ui| {
                    props::draw(ui, Point::new(c.x + 37.0, c.y + 1.0), cup, pose, body.h);
                });
            }
        }
        Moment::OnCamera | Moment::OnMic if st.settings.in_use_dot => {
            let at = Point::new(body.right() - 18.0, c.y);
            props::draw_on_air(ui, at, v.moment == Moment::OnCamera, t as f32, 1.0);
        }
        _ => {}
    }
}

/// Si un aviso lo da la mascota desde la izquierda.
pub fn has_actor(st: &AppState, k: &PeekKind) -> bool {
    of_peek(k, &st.power).is_some_and(|p| p.comes(&st.settings) && scenes::stage(p).is_none())
}

/// La mascota de un aviso con su escena, a la izquierda. `false` si no sale.
pub fn draw_actor(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) -> bool {
    let play = of_peek(k, &st.power).filter(|p| p.comes(&st.settings) && scenes::stage(*p).is_none());
    let Some(play) = play else {
        return false;
    };
    let t = since(ui, st, play);
    let pose = play.pose(t);
    let face = Point::new(body.x + FACE.x, body.y + FACE.y);
    draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose);
    if let Some(thing) = play.thing(t) {
        ui.c.clip(body);
        match play {
            Play::Thirsty => draw_drop(ui, face, thing),
            _ => draw_parcel(ui, body, face, &pose, play, thing),
        }
        ui.c.unclip();
    }
    true
}

/// La gota, arriba a la derecha de la cara: más alta cuando se le escapa.
fn draw_drop(ui: &mut Ui, face: Point, d: Thing) {
    let c = Point::new(face.x + 25.0, face.y - 12.0 - 5.0 * (1.0 - d.at));
    let side = 11.0 * (0.6 + 0.4 * d.size);
    ui.c.icon(Icon::Drop, Rect::from_center(c, side, side), palette::WATER.with_alpha(d.size));
}

/// La descarga, una hoja que cae desde el borde de arriba: a la boca o, si no
/// cabe, encima de la cabeza.
pub fn draw_parcel(ui: &mut Ui, body: Rect, face: Point, pose: &Pose, play: Play, p: Thing) {
    const SIZE: (f32, f32) = (9.0, 11.0);
    let (top, mouth) = crown_and_mouth();
    let to = if play == Play::Loaded {
        // Baja con la cabeza cuando esta se hunde.
        face.y + top - SIZE.1 / 2.0 - 0.6 - 20.0 * pose.stretch
    } else {
        face.y + mouth
    };
    let from = body.y - SIZE.1;
    let c = Point::new(face.x, from + (to - from) * p.at);
    let (w, h) = (SIZE.0 * p.size, SIZE.1 * p.size);
    let r = Rect::from_center(c, w, h);
    // Un borde oscuro la separa de la cara.
    ui.own_colors(|ui, _| {
        ui.c.fill_rrect(r.inset(-1.2, -1.2), 2.8, Color::black(1.0));
        ui.c.fill_rrect(r, 1.8 * p.size, Color::hex(0xFF9F0A));
        for i in 0..3 {
            let y = r.y + h * (0.28 + 0.22 * i as f32);
            let right = if i == 2 { 0.55 } else { 0.78 };
            ui.c.line(
                Point::new(r.x + 0.22 * w, y),
                Point::new(r.x + right * w, y),
                Color::hex(0xFFF3DC),
                p.size,
            );
        }
    });
}

/// Un aviso del sistema que da la mascota: ella, lo que pasó y, a la derecha,
/// de qué va: su icono o la batería. `false` si no sale.
pub fn draw_peek(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) -> bool {
    // El de un ayudante de IA lo da la suya (`agent_peek`).
    if matches!(k, PeekKind::Agent(_)) || !draw_actor(ui, st, body, k) {
        return false;
    }
    // Lo que sobra, a los dos lados de ella y su texto.
    let body = crate::activities::told_body(st, body, k);
    let cy = body.y + 30.0;
    let icon = match k {
        PeekKind::Download { .. } => Some((Icon::Tray, Color::hex(0xFF9F0A))),
        _ => None,
    };
    let mut right = body.right() - 18.0;
    if let Some((icon, color)) = icon {
        ui.c.icon(
            icon,
            Rect::from_center(Point::new(body.right() - 26.0, cy), PEEK_ICON, PEEK_ICON),
            color,
        );
        right -= 26.0;
    } else if let Some(p) = peek_battery(k, &st.power) {
        let style = st.battery_style();
        let w = battery::numbered_width(style);
        battery::draw_numbered(ui, &p, style, Point::new(right - w / 2.0, cy));
        right -= w + 10.0;
    }
    let (title, sub) = system_peek_text(k);
    let line = |y: f32, h: f32| Rect::new(body.x + TEXT_X, body.y + y, right - body.x - TEXT_X, h);
    ui.c.text(&title, line(14.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    let ink = match k {
        PeekKind::LowBattery { .. } => palette::ORANGE,
        _ => palette::TEXT_DIM,
    };
    ui.c.text(&sub, line(32.0, 14.0), &TextStyle::new(11.5).color(ink));
    true
}

const FOCUS_ON: Text = Text::new("A concentrarse", "Focus started");
const BREAK_ON: Text = Text::new("Hora de descansar", "Time for a break");

/// Lo que contesta la mascota a un atajo: grita con Bloq Mayús, se pone el
/// antifaz con "No molestar", se toma un café en el descanso. Al lado, lo que
/// hay. `false` si no sale.
pub fn draw_keys(ui: &mut Ui, st: &AppState, body: Rect, k: &HudKind, value: &str) -> bool {
    let Some(play) = of_hud(k, st.pomodoro.phase).filter(|p| p.comes(&st.settings)) else {
        return false;
    };
    let (value, ink, k, room) = key_words(play, value);
    let style = TextStyle::new(13.0).weight(Weight::Semibold).color(ink);
    let (tw, _) = ui.c.measure(value, &style, KEYS_MAX);
    let w = room + KEY_GAP + tw;
    let x = body.x + (body.w - w) / 2.0;
    let t = since(ui, st, play);
    let pose = play.pose(t);
    if k == 1.0 {
        let face = Point::new(x + ROOM.0 / 2.0, body.center().y);
        draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose);
    } else {
        let face = Point::new(x + runup(play) + KEY_ROOM / 2.0, body.center().y);
        draw_scaled(ui, body, face, k, pose);
        if let Some(prop) = play.prop(t) {
            let beside = face.x + KEY_ROOM / 2.0;
            let at = match prop {
                // Vuela alrededor de ella.
                Prop::PaperPlane { .. } => face,
                Prop::Mic { .. } => Point::new(beside + 6.0, face.y + 0.5),
                Prop::Numpad { .. } => Point::new(beside + PAD_W / 2.0, face.y),
                _ => Point::new(beside + CUP_W / 2.0, face.y + 2.0),
            };
            ui.c.clip(body);
            props::draw(ui, at, prop, &pose, body.h);
            ui.c.unclip();
        }
    }
    ui.c.text(value, Rect::new(x + room + KEY_GAP, body.y, tw + 2.0, body.h), &style);
    true
}

/// Entre ella y el texto, a cada lado, y lo más ancho que se hace el HUD.
const KEY_GAP: f32 = 8.0;
const KEY_EDGE: f32 = 6.0;
const KEYS_MAX: f32 = 320.0;

/// Lo que pide el HUD para que quepan ella y lo que dice, en cualquier idioma.
pub fn keys_width(ui: &mut Ui, st: &AppState, k: &HudKind) -> f32 {
    let Some(play) = of_hud(k, st.pomodoro.phase).filter(|p| p.comes(&st.settings)) else {
        return 0.0;
    };
    let value = crate::activities::hud_value(k);
    let (value, _, _, room) = key_words(play, &value);
    let (tw, _) = ui.c.measure(value, &TextStyle::new(13.0).weight(Weight::Semibold), KEYS_MAX);
    room + KEY_GAP + tw + 2.0 * KEY_EDGE
}

/// Lo que ensancha el HUD lo que dice; los de una barra miden lo suyo.
pub fn said_width(k: &HudKind, st: &AppState) -> f32 {
    if k.in_words() {
        st.hud_text_w
    } else {
        0.0
    }
}

/// Lo que se dice en su color, y lo que mide y ocupa ella: con la taza, más.
fn key_words(play: Play, value: &str) -> (&str, Color, f32, f32) {
    match play {
        Play::Shout | Play::Calm => (value, palette::TEXT, 1.0, ROOM.0),
        Play::Mask => (value, palette::PURPLE, KEY_K, KEY_ROOM),
        Play::Focus => (&*FOCUS_ON, palette::FOCUS, KEY_K, KEY_ROOM),
        Play::Break => (&*BREAK_ON, palette::GREEN, KEY_K, KEY_ROOM + CUP_W),
        Play::Pause => (value, palette::TEXT_DIM, KEY_K, KEY_ROOM),
        Play::MicMute | Play::MicLive => (value, palette::TEXT, KEY_K, KEY_ROOM + MIC_W),
        Play::NumOn | Play::NumOff => (value, palette::TEXT, KEY_K, KEY_ROOM + PAD_W),
        Play::AirplaneOn => (value, palette::TEXT, KEY_K, runup(play) + KEY_ROOM),
        Play::AirplaneOff => (value, palette::TEXT, KEY_K, KEY_ROOM + RUNWAY_W),
        _ => (value, palette::TEXT, KEY_K, KEY_ROOM),
    }
}

/// En un HUD es más pequeña: lo que mide y lo que ocupan ella y la taza.
const KEY_K: f32 = 0.74;
const KEY_ROOM: f32 = 48.0;
const CUP_W: f32 = 16.0;
const MIC_W: f32 = 18.0;
const PAD_W: f32 = 18.0;
const RUNWAY_W: f32 = 20.0;

/// Lo que hay delante de ella: la pista de la que despega el avioncito.
fn runup(play: Play) -> f32 {
    if play == Play::AirplaneOn {
        RUNWAY_W - 6.0
    } else {
        0.0
    }
}

/// La que se asoma junto a la barra cuando el brillo o el volumen cruzan el
/// límite. Devuelve
/// el sitio de la barra, que no cambia de tamaño mientras el HUD crece y
/// encoge.
pub fn watch_light(ui: &mut Ui, st: &AppState, body: Rect, k: &HudKind) -> Rect {
    if !peeks_in(k) {
        return body;
    }
    let bar = Rect::new(body.x, body.y, body.w.min(HUD_W), body.h);
    if let Some((play, _)) = st.scene.filter(|s| left(k, Some(*s)) > 0.0) {
        let t = since(ui, st, play);
        let pose = play.pose(t);
        let face = Point::new(bar.right() + LIGHT_W / 2.0 - 5.0, body.center().y);
        ui.c.clip(body);
        draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose);
        if let Some(wind) = play.prop(t) {
            props::draw(ui, face, wind, &pose, body.h);
        }
        ui.c.unclip();
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::MascotMood;

    #[test]
    fn the_notice_only_grows_when_the_mascot_is_in_it() {
        let mut s = Settings {
            mascot: true,
            mascot_mood: MascotMood::Quiet,
            ..Settings::default()
        };
        assert_eq!(peek_width(&PeekKind::Water, &s), 310.0);
        s.mascot_mood = MascotMood::Playful;
        assert_eq!(peek_width(&PeekKind::Water, &s), WATER_W);
    }

    #[test]
    fn the_brightness_bar_only_grows_while_she_is_there() {
        let now = clock::mono();
        let bar = HudKind::Brightness(95);
        assert_eq!(hud_width(&bar, None), HUD_W);
        assert_eq!(hud_width(&bar, Some((Play::Dazzled, now))), HUD_W + LIGHT_W);
        assert_eq!(hud_width(&bar, Some((Play::Dazzled, now - 5.0))), HUD_W, "ya se fue");
        assert_eq!(hud_width(&HudKind::CapsLock(true), Some((Play::Dazzled, now))), HUD_W);
        let loud = HudKind::Volume { level: 95, muted: false };
        assert_eq!(hud_width(&loud, Some((Play::Blast, now))), HUD_W + LIGHT_W);
        assert_eq!(hud_width(&loud, Some((Play::Dazzled, now))), HUD_W, "cada uno con lo suyo");
    }

    #[test]
    fn only_headphones_are_worn() {
        let gear = |kind| PeekKind::Gear {
            name: "A".into(),
            kind,
            battery: None,
            bluetooth: true,
        };
        let of = |k| of_peek(&k, &PowerState::default());
        assert_eq!(of(gear(DeviceKind::Headset)), Some(Play::Listen));
        assert_eq!(of(gear(DeviceKind::Gamepad)), Some(Play::Pad));
        assert_eq!(of(gear(DeviceKind::Mouse)), None);
        assert_eq!(of(PeekKind::Move), None);
    }

    #[test]
    fn the_shield_is_for_a_battery_that_takes_no_more() {
        let limited = PowerState {
            limited: true,
            ac_online: true,
            charging: true,
            ..PowerState::default()
        };
        let plugged = |p, power: &PowerState| {
            let charging = true;
            of_peek(
                &PeekKind::Charger {
                    charging,
                    percent: Some(p),
                },
                power,
            )
        };
        assert_eq!(plugged(64, &limited), Some(Play::Charge));
        assert_eq!(plugged(80, &limited), Some(Play::Guard));
        assert_eq!(plugged(80, &PowerState::default()), Some(Play::Charge));
        assert_eq!(plugged(100, &PowerState::default()), Some(Play::Guard));
    }

    #[test]
    fn the_words_get_their_time_after_the_mascot() {
        let mut s = Settings {
            mascot: true,
            mascot_mood: MascotMood::Playful,
            ..Settings::default()
        };
        assert!(peek_secs(Some(Play::Pad), &s, false, 2.5) > 3.8);
        assert_eq!(peek_secs(Some(Play::Pad), &s, true, 2.5), 2.5, "sin animación no hay escena");
        assert_eq!(peek_secs(Some(Play::Nudge), &s, false, 4.0), 4.0);
        s.mascot_mood = MascotMood::Quiet;
        assert_eq!(peek_secs(Some(Play::Pad), &s, false, 2.5), 2.5);
    }
}
