//! Lo que el notch muestra cerrado: el reloj, la batería y el ecualizador
//! mientras suena música (y, en planes posteriores, la mascota, los peeks y
//! los HUD).

use crate::battery;
use crate::commands::{Command, TodoCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::{AppState, Did, HudKind, Mode, PeekKind, PowerState};
use crate::ui::{wid, PillStyle, Ui};
use crate::winfmt;
use notchi_core::equalizer;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::todo::{fmt_time, Task};
use notchi_core::water::{fmt_liters, today_ml};
use notchi_core::{t, tf};

// Textos del aviso "Es la hora" (en español, D111).
const TIMES_UP: Text = Text::new("Es la hora", "It's time");
const SNOOZE: Text = Text::new("Posponer", "Snooze");
const DONE: Text = Text::new("Hecho", "Done");

/// Qué contenido lleva cada modo: dos modos con la misma clave comparten
/// contenido (no hay fundido cruzado entre ellos).
pub fn content_key(m: &Mode) -> u32 {
    match m {
        Mode::Rest => 1,
        Mode::Closed => 2,
        Mode::Open(p) => 10 + p.index() as u32,
        Mode::Lyrics => 20,
        Mode::Peek(_) => 30,
        Mode::Hud(_) => 40,
        Mode::Planner => 50,
        Mode::Panel(notchi_core::panels::Kind::Menu(p)) => 70 + *p as u32,
        Mode::Panel(k) => 60 + notchi_core::panels::Kind::ALL.iter().position(|o| o == k).unwrap_or(0) as u32,
    }
}

/// Barras del ecualizador, su anchura, su hueco y su altura máxima (dp).
const EQ_BARS: usize = 5;
const EQ_BAR_W: f32 = 2.2;
const EQ_GAP: f32 = 2.0;
const EQ_H: f32 = 14.0;

/// El ecualizador centrado en `c`: cinco barras blancas que bailan mientras
/// suena música y descansan bajas en pausa. Mientras suena pide frames
/// ambientales (a `equalizer::FPS`, ~8 fps, con el notch cerrado).
pub fn draw_equalizer(ui: &mut Ui, c: Point, playing: bool, now: f64) {
    let heights = equalizer::heights(now, playing, EQ_BARS);
    let total_w = EQ_BARS as f32 * EQ_BAR_W + (EQ_BARS - 1) as f32 * EQ_GAP;
    let x0 = c.x - total_w / 2.0;
    for (i, h) in heights.iter().enumerate() {
        let bar_h = (EQ_H * h).max(EQ_BAR_W);
        let x = x0 + i as f32 * (EQ_BAR_W + EQ_GAP);
        ui.c.fill_rrect(Rect::new(x, c.y - bar_h / 2.0, EQ_BAR_W, bar_h), EQ_BAR_W / 2.0, Color::white(0.95));
    }
    if playing {
        ui.request_live();
    }
}

// Textos del recordatorio de agua (en español, D111).
const WATER_TITLE: Text = Text::new("Hora de beber agua", "Time to drink some water");
const DRINK: Text = Text::new("Beber", "Drink");
const OF: Text = Text::new("de", "of");
const TODAY: Text = Text::new("hoy", "today");

/// El recordatorio de agua (D52) sobre el cuerpo de 310×60 dp: gota, "Time
/// for some water", lo bebido hoy frente al objetivo y Drink.
pub fn draw_water_peek(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    ui.c.icon(Icon::Drop, at(21.0, 19.0, 22.0, 22.0), palette::WATER);
    ui.c.text(
        &WATER_TITLE,
        at(56.0, 14.0, 160.0, 18.0),
        &TextStyle::new(13.0).weight(Weight::Semibold),
    );
    let goal = st.settings.water.goal_ml;
    let today = format!(
        "{} {OF} {} {TODAY}",
        fmt_liters(today_ml(&st.store.water, &st.local)),
        fmt_liters(goal)
    );
    ui.c.text(&today, at(56.0, 32.0, 160.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    let drink = ui.pill(
        wid("peek.drink"),
        at(222.0, 19.0, 72.0, 22.0),
        &DRINK,
        None,
        PillStyle::Primary(palette::WATER),
    );
    if drink.clicked {
        st.cmds.push(Command::Drink);
    }
}

// Textos de los avisos del sistema (en español, D111).
const CHARGING: Text = Text::new("Cargando", "Charging");
const ON_BATTERY: Text = Text::new("Con batería", "On battery");
const CONNECTED: Text = Text::new("Conectado", "Connected");
const NO_INTERNET: Text = Text::new("Sin Internet", "No internet");
const CONNECTION_LOST: Text = Text::new("Conexión perdida", "Connection lost");
const BACK_ONLINE: Text = Text::new("Conectado de nuevo", "Back online");
const ETHERNET: Text = Text::new("Ethernet", "Ethernet");
const LOW_BATTERY_TEXT: Text = Text::new("Batería baja", "Low battery");

/// El icono de un tipo de dispositivo.
pub fn device_icon(kind: notchi_core::devices::DeviceKind) -> Icon {
    use notchi_core::devices::DeviceKind;
    match kind {
        DeviceKind::Mouse => Icon::Mouse,
        DeviceKind::Keyboard => Icon::Keyboard,
        DeviceKind::Headset => Icon::Headphones,
        DeviceKind::Gamepad => Icon::Gamepad,
        DeviceKind::Other => Icon::Battery,
    }
}

/// Lo que dice el aviso de una versión nueva: por dónde va la actualización.
fn update_text() -> String {
    use crate::services::updater::{possible, step, Step};
    match step() {
        _ if !possible() => t!("Vea Acerca de en Configuración", "See About in Settings").to_string(),
        Step::Idle => t!("Un clic para actualizar", "Click to update").to_string(),
        Step::Getting(p) => tf!("Descargando… {}", "Downloading… {}", notchi_core::i18n::percent(p)),
        Step::Installing => t!("Instalando… Brimsy se reinicia", "Installing… Brimsy restarts").to_string(),
        Step::Failed => t!(
            "No se pudo actualizar. Un clic para reintentar",
            "Update failed. Click to try again"
        )
        .to_string(),
    }
}

/// Título y subtítulo de un aviso del sistema (spec de avisos y HUDs, 5.1).
pub fn system_peek_text(kind: &PeekKind) -> (String, String) {
    // El porcentaje no se escribe: lo lleva la batería, a la derecha.
    let (title, sub) = match kind {
        PeekKind::Charger { charging: true, .. } => (CHARGING.to_string(), String::new()),
        PeekKind::Charger { charging: false, .. } => (ON_BATTERY.to_string(), String::new()),
        PeekKind::Agent(n) => agent_text(n),
        PeekKind::Headphones { name, .. } => (name.clone(), CONNECTED.to_string()),
        PeekKind::Network { online: false, .. } => (NO_INTERNET.to_string(), CONNECTION_LOST.to_string()),
        PeekKind::Network { online: true, name } => (BACK_ONLINE.to_string(), name.clone().unwrap_or_else(|| ETHERNET.to_string())),
        PeekKind::LowBattery { name, .. } => (name.clone(), LOW_BATTERY_TEXT.to_string()),
        PeekKind::Updated => (
            tf!("Brimsy es ahora la {}", "Brimsy is now {}", env!("CARGO_PKG_VERSION")),
            t!("Un clic y verá qué hay de nuevo", "Click to see what's new").to_string(),
        ),
        PeekKind::Note(n) => {
            let title = if n.title.is_empty() { &n.app } else { &n.title };
            let body = n
                .body
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let sub = match (body.is_empty(), n.title.is_empty()) {
                (true, true) => String::new(),
                (true, false) => n.app.clone(),
                (false, true) => body,
                (false, false) => format!("{} · {body}", n.app),
            };
            (title.clone(), sub)
        }
        PeekKind::Update(v) => (notchi_core::tf!("Ha salido Brimsy {}", "Brimsy {} is out", v), update_text()),
        PeekKind::Water | PeekKind::Task(_) | PeekKind::Move | PeekKind::AskAutostart | PeekKind::AskLinks => {
            (String::new(), String::new())
        }
    };
    (title, sub)
}

/// Lo que se dice de un ayudante de IA: quién y qué, y debajo dónde y cuánto.
fn agent_text(n: &notchi_core::agent::Notice) -> (String, String) {
    use notchi_core::agent::{took_text, NoticeKind};
    use notchi_core::{t, tf};
    let who = &n.who;
    match n.kind {
        NoticeKind::Done(took) => {
            let parts = [n.folder.clone(), took.map(took_text).unwrap_or_default()];
            let sub: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
            (tf!("{} ha terminado", "{} is done", who), sub.join(" · "))
        }
        NoticeKind::Fail => (tf!("{} se paró por un error", "{} stopped on an error", who), n.folder.clone()),
        NoticeKind::Wait => (tf!("{} te necesita", "{} needs you", who), n.folder.clone()),
        NoticeKind::NotFound => (
            tf!("No se encontró {}", "{} was not found", who),
            t!("Ábrelo una vez y vuelve a probar", "Open it once, then try again").to_string(),
        ),
        NoticeKind::Unreadable => (
            tf!("No se pudo conectar {}", "Could not connect {}", who),
            t!("Su archivo de ajustes no se entiende", "Its settings file can't be read").to_string(),
        ),
        NoticeKind::StatusLine => (
            tf!("Sin los límites de {}", "No limits from {}", who),
            t!("Su línea de estado se queda como está", "Its status line stays as it is").to_string(),
        ),
    }
}

/// La batería de la que habla un aviso, si habla de una y se sabe.
fn peek_battery(kind: &PeekKind, pc: &PowerState) -> Option<PowerState> {
    let of = |percent: u8| PowerState {
        has_battery: true,
        percent: Some(percent),
        ..Default::default()
    };
    match kind {
        // La del PC, con su hoja y su escudo.
        PeekKind::Charger { charging, percent } => percent.map(|p| PowerState {
            charging: *charging,
            ac_online: *charging,
            saver: pc.saver,
            limited: pc.limited,
            ..of(p)
        }),
        PeekKind::Headphones { battery, .. } => battery.map(of),
        PeekKind::LowBattery { percent, .. } => Some(of(*percent)),
        _ => None,
    }
}

/// Un aviso del sistema (spec de avisos y HUDs, 5.1) sobre el cuerpo de
/// 310×60: su icono, título y subtítulo, y a la derecha la batería de la que
/// habla, como la quiera el usuario.
pub fn draw_system_peek(ui: &mut Ui, st: &AppState, body: Rect, kind: &PeekKind) {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    let icon_c = Point::new(body.x + 32.0, body.y + 30.0);
    let mut title_w = 190.0;
    match kind {
        PeekKind::Agent(n) => {
            use notchi_core::agent::NoticeKind;
            title_w = 238.0;
            let (icon, color) = match n.kind {
                NoticeKind::Done(_) => (Icon::CheckCircle, palette::GREEN),
                NoticeKind::Wait => (Icon::Bell, palette::ORANGE),
                _ => (Icon::Info, palette::RED),
            };
            ui.c.icon(icon, Rect::from_center(icon_c, 22.0, 22.0), color);
        }
        // El icono dice de qué es la batería: el PC, los auriculares, el ratón…
        PeekKind::Charger { .. } => {
            ui.c.icon(Icon::Monitor, Rect::from_center(icon_c, 22.0, 22.0), palette::TEXT);
        }
        PeekKind::Headphones { .. } => {
            ui.c.icon(Icon::Headphones, Rect::from_center(icon_c, 22.0, 22.0), palette::TEXT);
        }
        PeekKind::Network { online, .. } => {
            let (icon, color) = if *online {
                (Icon::Wifi, palette::GREEN)
            } else {
                (Icon::WifiOff, palette::ORANGE)
            };
            ui.c.icon(icon, Rect::from_center(icon_c, 22.0, 22.0), color);
        }
        PeekKind::LowBattery { kind, .. } => {
            ui.c.icon(device_icon(*kind), Rect::from_center(icon_c, 22.0, 22.0), palette::TEXT);
        }
        // Lo dibuja `draw_note_peek`, con el icono del programa.
        PeekKind::Note(_) => title_w = 238.0,
        PeekKind::Updated => {
            title_w = 238.0;
            ui.c.icon(Icon::Sparkle, Rect::from_center(icon_c, 22.0, 22.0), palette::BLUE);
        }
        PeekKind::Update(_) => {
            title_w = 238.0;
            ui.c.icon(Icon::Info, Rect::from_center(icon_c, 22.0, 22.0), palette::BLUE);
        }
        PeekKind::Water | PeekKind::Task(_) | PeekKind::Move | PeekKind::AskAutostart | PeekKind::AskLinks => return,
    }
    if let Some(p) = peek_battery(kind, &st.power) {
        const RIGHT: f32 = 292.0;
        let style = st.battery_style();
        let w = battery::numbered_width(style);
        battery::draw_numbered(ui, &p, style, Point::new(body.x + RIGHT - w / 2.0, body.y + 30.0));
        title_w = RIGHT - w - 10.0 - 56.0;
    }
    let (title, sub) = system_peek_text(kind);
    // Un título solo va a media altura.
    let title_y = if sub.is_empty() { 21.0 } else { 14.0 };
    ui.c.text(
        &title,
        at(56.0, title_y, title_w, 18.0),
        &TextStyle::new(13.0).weight(Weight::Semibold),
    );
    ui.c.text(&sub, at(56.0, 32.0, title_w, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
}

/// Los avisos que se pulsan enteros: el de un programa y el de la versión nueva.
pub fn draw_click_peek(ui: &mut Ui, st: &mut AppState, body: Rect, kind: &PeekKind) {
    let resp = ui.button(wid("peek.open"), body);
    let glow = ui.ease(wid("peek.open.glow"), 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12);
    ui.c.fill_rrect(body.inset(6.0, 6.0), 13.0, Color::white(0.06 * glow));
    if let PeekKind::Note(n) = kind {
        let c = Point::new(body.x + 32.0, body.y + 30.0);
        match st.app_icon(&n.app_id) {
            Some(i) => ui.c.image(&i, Rect::from_center(c, 26.0, 26.0), 5.0),
            None => ui.c.icon(Icon::Bell, Rect::from_center(c, 22.0, 22.0), palette::TEXT),
        }
        if resp.clicked {
            st.cmd(Command::OpenNote {
                id: n.id,
                app: n.app_id.clone(),
            });
        }
    } else if resp.clicked {
        // Sin poder instalarla aquí, se abre Ajustes.
        let install = matches!(kind, PeekKind::Update(_)) && crate::services::updater::possible();
        st.cmd(match (install, kind) {
            (true, _) => Command::InstallUpdate,
            (false, PeekKind::Update(_)) => Command::OpenSettings,
            _ => Command::OpenNews,
        });
    }
    draw_system_peek(ui, st, body, kind);
}

// Textos de los HUDs (en español, D111).
const MUTE: Text = Text::new("Silencio", "Mute");
const CAPS_ON: Text = Text::new("Bloq Mayús activado", "Caps Lock on");
const CAPS_OFF: Text = Text::new("Bloq Mayús desactivado", "Caps Lock off");
const DND_ON: Text = Text::new("No molestar activado", "Do not disturb on");
const DND_OFF: Text = Text::new("No molestar desactivado", "Do not disturb off");
const TIMER_ON: Text = Text::new("Temporizador en marcha", "Timer running");
const TIMER_OFF: Text = Text::new("Temporizador en pausa", "Timer paused");
const ASIDE_ON: Text = Text::new("Se aparta solo", "Moves aside by itself");
const ASIDE_OFF: Text = Text::new("Se queda en su sitio", "Stays in place");

/// El texto principal de un HUD: el nivel, "Mute", Bloq Mayús o el nombre
/// corto del idioma.
pub fn hud_value(k: &HudKind) -> String {
    match k {
        HudKind::Volume { muted: true, .. } => MUTE.to_string(),
        HudKind::Volume { level, .. } | HudKind::Brightness(level) => level.to_string(),
        HudKind::CapsLock(true) => CAPS_ON.to_string(),
        HudKind::CapsLock(false) => CAPS_OFF.to_string(),
        HudKind::Language { short, .. } => short.clone(),
        HudKind::Did(Did::Dnd(on)) => (if *on { DND_ON } else { DND_OFF }).to_string(),
        HudKind::Did(Did::Timer(on)) => (if *on { TIMER_ON } else { TIMER_OFF }).to_string(),
        HudKind::Did(Did::Aside(on)) => (if *on { ASIDE_ON } else { ASIDE_OFF }).to_string(),
        HudKind::Did(Did::Drank(ml, goal)) => notchi_core::tf!("{} de {}", "{} of {}", fmt_liters(*ml), fmt_liters(*goal)),
    }
}

/// Un HUD compacto (spec de avisos y HUDs, 5.2) sobre el cuerpo de 220×36:
/// icono, barra y número; Bloq Mayús e idioma, centrados.
pub fn draw_hud(ui: &mut Ui, st: &AppState, body: Rect, k: &HudKind) {
    let cy = body.y + body.h / 2.0;
    let value = hud_value(k);
    match k {
        HudKind::Volume { level, .. } | HudKind::Brightness(level) => {
            let muted = matches!(k, HudKind::Volume { muted: true, .. });
            let (icon, fill) = match k {
                HudKind::Brightness(_) => (Icon::Sun, palette::YELLOW),
                _ if muted => (Icon::VolumeMute, Color::white(0.35)),
                _ => (Icon::Volume, Color::white(0.96)),
            };
            ui.c.icon(icon, Rect::from_center(Point::new(body.x + 22.0, cy), 16.0, 16.0), palette::TEXT);
            let st = TextStyle::new(13.0).weight(Weight::Semibold).right().tabular();
            let (track_w, value_w) = hud_value_layout(ui.c.measure(&value, &st, body.w).0);
            let track = Rect::new(body.x + 40.0, cy - 2.0, track_w - 6.0, 4.0);
            ui.c.fill_rrect(track, 2.0, palette::TRACK);
            let w = track.w * (*level).min(100) as f32 / 100.0;
            if w > 0.0 {
                ui.c.fill_rrect(Rect::new(track.x, track.y, w.max(4.0), track.h), 2.0, fill);
            }
            let color = if muted { palette::RED } else { palette::TEXT };
            ui.c.text(
                &value,
                Rect::new(body.x + 40.0 + track_w, body.y, value_w, body.h),
                &st.color(color),
            );
        }
        HudKind::Did(Did::Drank(..)) if st.sip.is_some() => {
            // La mascota bebe, y a su lado va lo de hoy.
            let style = TextStyle::new(13.0).weight(Weight::Semibold);
            let (tw, _) = ui.c.measure(&value, &style, body.w);
            let x0 = body.x + (body.w - (SIP_W + SIP_GAP + tw)) / 2.0;
            if let Some(v) = &st.sip {
                let face = Point::new(x0 + SIP_W / 2.0, cy);
                crate::mascot::draw_mascot(ui, Rect::from_center(face, SIP_W, 30.0), v.pose(ui.now, (0.0, 0.0)));
                if !v.done(ui.now) {
                    ui.request_live_fps(notchi_core::visit::SIP_FPS);
                }
            }
            ui.c.text(&value, Rect::new(x0 + SIP_W + SIP_GAP, body.y, tw + 2.0, body.h), &style);
        }
        HudKind::CapsLock(_) | HudKind::Did(_) => {
            let (icon, lit) = match k {
                HudKind::Did(Did::Dnd(on)) => (if *on { Icon::MoonFill } else { Icon::Moon }, on.then_some(palette::PURPLE)),
                HudKind::Did(Did::Timer(on)) => (Icon::Timer, on.then_some(palette::FOCUS)),
                HudKind::Did(Did::Aside(on)) => (Icon::Lock, on.then_some(palette::GREEN)),
                HudKind::Did(Did::Drank(..)) => (Icon::Drop, Some(palette::WATER)),
                k => (Icon::CapsLock, (*k == HudKind::CapsLock(true)).then_some(palette::GREEN)),
            };
            let st = TextStyle::new(13.0).weight(Weight::Semibold);
            let (tw, _) = ui.c.measure(&value, &st, body.w);
            let pill_w = 24.0;
            let x0 = body.x + (body.w - (pill_w + 8.0 + tw)) / 2.0;
            let pill = Rect::new(x0, cy - 9.0, pill_w, 18.0);
            let (bg, ink) = match lit {
                Some(c) => (c, palette::ON_ACCENT_DARK),
                None => (palette::SURFACE, palette::TEXT_DIM),
            };
            ui.c.fill_rrect(pill, 9.0, bg);
            ui.c.icon(icon, Rect::from_center(pill.center(), 13.0, 13.0), ink);
            ui.c.text(&value, Rect::new(pill.x + pill_w + 8.0, body.y, tw + 2.0, body.h), &st);
        }
        HudKind::Language { layout, .. } => {
            let st = TextStyle::new(13.0).weight(Weight::Semibold);
            let dim = TextStyle::new(11.5).color(palette::TEXT_DIM);
            let (sw, _) = ui.c.measure(&value, &st, body.w);
            let (lw, _) = ui.c.measure(layout, &dim, 110.0);
            let lw = lw.min(110.0);
            let x0 = body.x + (body.w - (16.0 + 8.0 + sw + 8.0 + lw)) / 2.0;
            ui.c.icon(Icon::Keyboard, Rect::new(x0, cy - 8.0, 16.0, 16.0), palette::TEXT);
            ui.c.text(&value, Rect::new(x0 + 24.0, body.y, sw + 2.0, body.h), &st);
            ui.c.text(layout, Rect::new(x0 + 32.0 + sw, body.y, lw + 2.0, body.h), &dim);
        }
    }
}

/// "Time's up · 09:30": la hora de la tarea, también tras un Snooze (D77).
pub fn times_up_label(task: &Task) -> String {
    match task.time {
        Some(m) => format!("{TIMES_UP} · {}", fmt_time(m)),
        None => TIMES_UP.to_string(),
    }
}

/// El aviso "Time's up" de una tarea (spec 6.4, D75), 310×60: el reloj del
/// color de su lista, su título, "Time's up · 09:30", y Snooze y Done.
pub fn draw_task_peek(ui: &mut Ui, st: &mut AppState, body: Rect, id: u64) {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    let todo = &st.store.todo;
    let Some(task) = todo.task(id) else {
        return;
    };
    let color = todo.list(task.list).color.color();
    ui.c.icon(Icon::Clock, at(21.0, 20.0, 20.0, 20.0), color);
    let title = TextStyle::new(13.0).weight(Weight::Semibold);
    ui.c.text(&task.title, at(52.0, 12.0, 128.0, 18.0), &title);
    let sub = times_up_label(task);
    ui.c.text(&sub, at(52.0, 31.0, 128.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    let snooze = ui.pill(wid("peek.snooze"), at(184.0, 19.0, 66.0, 22.0), &SNOOZE, None, PillStyle::Neutral);
    if snooze.clicked {
        st.cmds.push(Command::Todo(TodoCmd::Snooze(id)));
    }
    let done = ui.pill(
        wid("peek.done"),
        at(254.0, 19.0, 46.0, 22.0),
        &DONE,
        None,
        PillStyle::Primary(color),
    );
    if done.clicked {
        st.cmds.push(Command::Todo(TodoCmd::Check(id)));
    }
}

const ASK_TITLE: Text = Text::new("¿Iniciar con Windows?", "Start with Windows?");
const ASK_SUB: Text = Text::new("Se cambia en Configuración", "Change it in Settings");
const LINKS_TITLE: Text = Text::new("¿Conectar sus IA?", "Connect your AI helpers?");
const LINKS_SUB: Text = Text::new("Como en Notchi", "As they were in Notchi");
const ASK_NO: Text = Text::new("No", "No");
const ASK_YES: Text = Text::new("Sí", "Yes");

/// La pregunta de arranque con Windows (D148), 310×60 como los demás avisos:
/// el rayo, la pregunta y No y Sí. Nada se escribe en la clave Run hasta que
/// el usuario pulsa Sí.
pub fn draw_autostart_peek(ui: &mut Ui, st: &mut AppState, body: Rect) {
    if let Some(yes) = draw_question(ui, body, Icon::Bolt, &ASK_TITLE, &ASK_SUB) {
        st.cmds.push(Command::AnswerAutostart(yes));
    }
}

/// La de los ayudantes de IA que estaban conectados a Notchi.
pub fn draw_links_peek(ui: &mut Ui, st: &mut AppState, body: Rect) {
    if let Some(yes) = draw_question(ui, body, Icon::Sparkle, &LINKS_TITLE, &LINKS_SUB) {
        st.cmds.push(Command::AnswerLinks(yes));
    }
}

/// Un icono, la pregunta y No y Sí; devuelve la respuesta.
fn draw_question(ui: &mut Ui, body: Rect, icon: Icon, ask: &str, sub: &str) -> Option<bool> {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    ui.c.icon(icon, at(21.0, 20.0, 20.0, 20.0), palette::TEXT);
    let title = TextStyle::new(12.5).weight(Weight::Semibold);
    ui.c.text(ask, at(50.0, 12.0, 160.0, 18.0), &title);
    ui.c.text(sub, at(50.0, 31.0, 160.0, 14.0), &TextStyle::new(11.0).color(palette::TEXT_DIM));
    if ui
        .pill(wid("peek.ask_no"), at(214.0, 19.0, 40.0, 22.0), &ASK_NO, None, PillStyle::Neutral)
        .clicked
    {
        return Some(false);
    }
    let yes = ui.pill(
        wid("peek.ask_yes"),
        at(258.0, 19.0, 42.0, 22.0),
        &ASK_YES,
        None,
        PillStyle::Primary(palette::BLUE),
    );
    yes.clicked.then_some(true)
}

/// El notch cerrado (sección 5.6): la batería a la izquierda, la hora en
/// negrita en el centro y, a la derecha, el ecualizador mientras hay una
/// sesión de música, y la luna de "No molestar" si está puesto. Con un vídeo, su miniatura va en el sitio de la
/// batería (D158). En modo minimal (6 dp) no cabe nada.
pub fn draw_closed(ui: &mut Ui, st: &AppState, body: Rect) {
    // En minimalista es una raya: al encoger hacia ella, tampoco sale nada.
    if st.settings.minimal || body.h < 16.0 {
        return;
    }
    let cy = body.center().y;
    match closed_video(st) {
        Some(m) => {
            let r = Rect::new(body.x + 10.0, cy - CLOSED_THUMB.1 / 2.0, CLOSED_THUMB.0, CLOSED_THUMB.1);
            match &m.art {
                Some(img) => ui.c.image(img, r, 5.0),
                None => ui.c.fill_rrect(r, 5.0, palette::SURFACE),
            }
        }
        None => {
            if let Some(w) = closed_battery(st) {
                battery::draw(
                    ui,
                    &st.power,
                    st.battery_style(),
                    Point::new(body.x + CLOSED_BATTERY_X + w / 2.0, cy),
                );
            }
        }
    }
    // La hora (o la fecha y la hora, D126) entre la pila y el ecualizador.
    let text = closed_label(st);
    let side = closed_side(st);
    let box_w = (body.w - 2.0 * side).max(0.0);
    ui.c.text(&text, Rect::new(body.x + side, body.y, box_w, body.h), &closed_style());
    // Los puntos de micrófono y cámara van debajo del último dibujo, que sube
    // un poco; si no hay ninguno, en su sitio.
    let dots = st.settings.in_use_dot && st.in_use.any();
    let bars = closed_bars(st);
    let up = if dots && (bars.is_some() || st.settings.dnd) { 3.0 } else { 0.0 };
    if let Some(m) = bars {
        draw_equalizer(ui, Point::new(body.right() - 19.0, cy - up), m.is_playing(), st.now);
    }
    if st.settings.dnd {
        let x = if bars.is_some() { 19.0 + CLOSED_MOON } else { 19.0 };
        let r = Rect::from_center(Point::new(body.right() - x, cy - up), 12.0, 12.0);
        ui.c.icon(Icon::MoonFill, r, palette::TEXT_DIM);
    }
    if dots {
        let y = if up > 0.0 { cy + 8.5 } else { cy };
        in_use_dots(ui, st, Point::new(body.right() - 19.0, y));
    }
}

/// Los puntos de que algo usa el micrófono (naranja) y la cámara (verde), los
/// colores que ya les dan los teléfonos. Uno va en `c`; los dos, a cada lado.
pub fn in_use_dots(ui: &mut Ui, st: &AppState, c: Point) {
    const R: f32 = 1.9;
    let lit = [
        (!st.in_use.microphone.is_empty(), palette::ORANGE),
        (!st.in_use.camera.is_empty(), palette::GREEN),
    ];
    let n = lit.iter().filter(|l| l.0).count();
    for (i, (_, color)) in lit.iter().filter(|l| l.0).enumerate() {
        let x = c.x + (i as f32 - (n - 1) as f32 / 2.0) * 6.5;
        ui.c.fill_circle(Point::new(x, c.y), R, *color);
    }
}

/// El sitio de la mascota que bebe en el HUD de un trago.
const SIP_W: f32 = 60.0;
/// Lo que hay de ella al texto: por ahí llega la gota.
const SIP_GAP: f32 = 10.0;
/// Lo que ocupan a cada lado del notch cerrado la pila y el ecualizador.
pub const CLOSED_SIDE: f32 = 30.0;
/// Lo mismo con la miniatura de un vídeo, y lo que mide ella.
pub const CLOSED_VIDEO_SIDE: f32 = 52.0;
const CLOSED_THUMB: (f32, f32) = (35.5, 20.0);
/// Dónde empieza la batería, y lo que hay de ella al texto.
const CLOSED_BATTERY_X: f32 = 12.5;
const CLOSED_BATTERY_GAP: f32 = 2.5;
/// Lo que se aparta la luna de "No molestar" con el ecualizador al lado.
const CLOSED_MOON: f32 = 17.0;
/// El ancho de siempre del notch cerrado.
pub const CLOSED_W: f32 = 150.0;

/// El vídeo cuya miniatura enseña el notch cerrado, si su ajuste la deja
/// (D161). Entre un vídeo y el siguiente se
/// guarda el sitio, para que el notch no encoja y crezca.
fn closed_video(st: &AppState) -> Option<&crate::state::MediaSession> {
    st.media
        .as_ref()
        .filter(|m| st.settings.video_thumb && m.is_video() && (m.art.is_some() || m.video_pending))
}

/// Lo que mide la batería del notch cerrado, si la enseña.
fn closed_battery(st: &AppState) -> Option<f32> {
    let there = st.power.has_battery && st.power.percent.is_some();
    (there && st.settings.closed_battery.shows(battery::is_low(&st.power))).then(|| battery::width(st.battery_style()))
}

/// Lo que suena, si el notch cerrado enseña su ecualizador.
fn closed_bars(st: &AppState) -> Option<&crate::state::MediaSession> {
    st.media.as_ref().filter(|_| st.settings.equalizer)
}

/// Lo que se reserva a cada lado del texto del notch cerrado: lo mismo en los
/// dos, para que quede en el centro.
pub fn closed_side(st: &AppState) -> f32 {
    let left = match closed_video(st) {
        Some(_) => CLOSED_VIDEO_SIDE,
        None => closed_battery(st).map_or(CLOSED_SIDE, |w| CLOSED_BATTERY_X + w + CLOSED_BATTERY_GAP),
    };
    let moon = st.settings.dnd && closed_bars(st).is_some();
    left.max(if moon { CLOSED_SIDE + CLOSED_MOON } else { CLOSED_SIDE })
}

/// El texto del notch cerrado: la hora o, con `clock_date`, la fecha y la hora.
pub fn closed_label(st: &AppState) -> String {
    let time = winfmt::time_short(&st.local, st.settings.time_format);
    if st.settings.clock_date {
        format!("{} · {time}", winfmt::date_long(&st.local, st.settings.date_format))
    } else {
        time
    }
}

pub fn closed_style() -> TextStyle {
    TextStyle::headline().color(palette::TEXT).center().tabular()
}

/// El ancho del notch cerrado para un texto de `text_w` dp con `side` a cada
/// lado: el de siempre o lo que haga falta para que quepa con su aire (D126).
pub fn closed_width(text_w: f32, side: f32) -> f32 {
    let w = text_w.ceil() + 2.0 * side + 16.0;
    if w.is_finite() {
        w.max(CLOSED_W)
    } else {
        CLOSED_W
    }
}

/// La barra y la caja del valor del HUD de volumen o brillo, según lo
/// que mide el valor: la caja crece con él ("Silencio") y la barra se
/// acorta lo mismo, para que el HUD siga midiendo 220.
fn hud_value_layout(value_w: f32) -> (f32, f32) {
    let value = value_w.ceil().max(40.0);
    (166.0 - value, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_notch_makes_room_for_the_thumbnail() {
        assert_eq!(closed_width(38.0, CLOSED_VIDEO_SIDE), 158.0);
        let mut st = AppState::new(Default::default(), Default::default());
        assert_eq!(closed_side(&st), CLOSED_SIDE);
        let play = |json: &str, st: &mut AppState| match crate::sim::parse(json) {
            Some(crate::events::AppEvent::Media(m)) => st.media = m,
            other => panic!("{other:?}"),
        };
        play(r#"{"media":{"title":"Un vídeo","duration":100,"art":"wide"}}"#, &mut st);
        assert_eq!(closed_side(&st), CLOSED_VIDEO_SIDE);
        st.settings.equalizer = false;
        assert_eq!(closed_side(&st), CLOSED_VIDEO_SIDE, "no depende del ecualizador");
        st.settings.video_thumb = false;
        assert_eq!(closed_side(&st), CLOSED_SIDE, "apagada, la pila");
        st.settings.video_thumb = true;
        play(r#"{"media":{"title":"Un vídeo","video":true}}"#, &mut st);
        assert_eq!(closed_side(&st), CLOSED_SIDE, "sin miniatura, la pila");
        play(r#"{"media":{"title":"Canción","art":"square"}}"#, &mut st);
        assert_eq!(closed_side(&st), CLOSED_SIDE, "una canción, como siempre");
        st.settings.dnd = true;
        assert_eq!(closed_side(&st), CLOSED_SIDE, "sin ecualizador, la luna va en su sitio");
        st.settings.equalizer = true;
        assert_eq!(closed_side(&st), CLOSED_SIDE + CLOSED_MOON);
        st.in_use.camera.push("Camera".into());
        assert_eq!(closed_side(&st), CLOSED_SIDE + CLOSED_MOON, "los puntos van debajo");
    }

    #[test]
    fn the_closed_notch_makes_room_for_a_wide_battery() {
        use notchi_core::settings::{BatteryStyle::*, ClosedBattery};
        let mut st = AppState::new(Default::default(), Default::default());
        st.power = crate::state::PowerState {
            has_battery: true,
            percent: Some(80),
            ..Default::default()
        };
        for style in [Ring, Block, Symbol, Level] {
            st.settings.battery_style = style;
            let (side, w) = (closed_side(&st), battery::width(style));
            assert!(side >= CLOSED_SIDE && side >= CLOSED_BATTERY_X + w, "{style:?}");
            assert_eq!(closed_width(38.0, side), CLOSED_W, "{style:?}: la hora cabe en lo de siempre");
        }
        st.settings.battery_style = Block;
        st.settings.closed_battery = ClosedBattery::Never;
        assert_eq!(closed_side(&st), CLOSED_SIDE, "sin batería, sin hueco");
    }

    #[test]
    fn the_closed_notch_widens_only_for_a_long_text() {
        assert_eq!(closed_width(38.0, CLOSED_SIDE), CLOSED_W, "la hora cabe en lo de siempre");
        assert_eq!(closed_width(180.0, CLOSED_SIDE), 180.0 + 2.0 * CLOSED_SIDE + 16.0);
        assert_eq!(closed_width(f32::NAN, CLOSED_SIDE), CLOSED_W);
    }

    #[test]
    fn a_long_value_shortens_the_bar() {
        assert_eq!(hud_value_layout(20.0), (126.0, 40.0), "un número cabe como siempre");
        let (track, value) = hud_value_layout(46.0);
        assert!(value >= 46.0 && (track + value - 166.0).abs() < 1e-3, "{track} {value}");
    }
    use notchi_core::datetime::LocalDateTime;

    #[test]
    fn times_up_shows_the_task_time_even_after_a_snooze() {
        let snoozed = LocalDateTime {
            year: 2026,
            month: 10,
            day: 28,
            hour: 9,
            minute: 41,
            second: 0,
        };
        let mut task = Task {
            time: Some(9 * 60 + 30),
            snoozed_until: Some(snoozed),
            alerted: Some(snoozed),
            ..Default::default()
        };
        assert_eq!(times_up_label(&task), "Es la hora · 09:30");
        task.time = None;
        assert_eq!(times_up_label(&task), "Es la hora");
    }

    #[test]
    fn volume_text() {
        use crate::state::HudKind;
        assert_eq!(hud_value(&HudKind::Volume { level: 45, muted: false }), "45");
        assert_eq!(hud_value(&HudKind::Volume { level: 45, muted: true }), "Silencio");
        assert_eq!(hud_value(&HudKind::Brightness(70)), "70");
        assert_eq!(hud_value(&HudKind::CapsLock(true)), "Bloq Mayús activado");
        assert_eq!(hud_value(&HudKind::CapsLock(false)), "Bloq Mayús desactivado");
        let lang = HudKind::Language {
            short: "SPA".into(),
            layout: "Spanish".into(),
        };
        assert_eq!(hud_value(&lang), "SPA");
    }

    #[test]
    fn a_notice_shows_the_battery_it_talks_about() {
        let pc = PowerState {
            has_battery: true,
            percent: Some(90),
            limited: true,
            ..Default::default()
        };
        let of = |k: PeekKind| peek_battery(&k, &pc);
        let charger = |percent| PeekKind::Charger { charging: true, percent };
        let p = of(charger(Some(64))).unwrap();
        assert_eq!((p.percent, p.charging, p.limited), (Some(64), true, true));
        assert!(of(charger(None)).is_none(), "sin porcentaje no se dibuja");
        let buds = |battery| PeekKind::Headphones {
            name: "Test Buds".into(),
            battery,
        };
        let p = of(buds(Some(80))).unwrap();
        assert_eq!((p.percent, p.limited), (Some(80), false), "el límite es del PC");
        assert!(of(buds(None)).is_none());
        assert!(of(PeekKind::Updated).is_none());
    }

    #[test]
    fn system_texts_follow_the_spec() {
        let t = |k: PeekKind| system_peek_text(&k);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            t(PeekKind::Charger {
                charging: true,
                percent: Some(64)
            }),
            pair("Cargando", "")
        );
        assert_eq!(
            t(PeekKind::Charger {
                charging: false,
                percent: Some(64)
            }),
            pair("Con batería", "")
        );
        let buds = PeekKind::Headphones {
            name: "Test Buds".into(),
            battery: Some(80),
        };
        assert_eq!(t(buds), pair("Test Buds", "Conectado"));
        let low = PeekKind::LowBattery {
            name: "Ratón".into(),
            kind: notchi_core::devices::DeviceKind::Mouse,
            percent: 12,
        };
        assert_eq!(t(low), pair("Ratón", "Batería baja"));
        assert_eq!(
            t(PeekKind::Network { online: false, name: None }),
            pair("Sin Internet", "Conexión perdida")
        );
        let wifi = PeekKind::Network {
            online: true,
            name: Some("TestNet".into()),
        };
        assert_eq!(t(wifi), pair("Conectado de nuevo", "TestNet"));
        assert_eq!(
            t(PeekKind::Network { online: true, name: None }),
            pair("Conectado de nuevo", "Ethernet")
        );
    }
}
