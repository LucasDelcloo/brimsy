//! Lo que el notch muestra cerrado: el reloj, la batería y el ecualizador
//! mientras suena música (y, en planes posteriores, la mascota, los peeks y
//! los HUD).

use crate::battery;
use crate::commands::{Command, TodoCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::pages::shelf::ZipEnd;
use crate::state::{AppState, Did, HudKind, Mode, PeekKind, PowerState};
use crate::ui::{wid, PillStyle, Ui};
use crate::winfmt;
use notchi_core::equalizer;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::microphone;
use notchi_core::stopclock::Choice;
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
        Mode::Carry => 45,
        Mode::Planner => 50,
        Mode::Tour(s) => 100 + *s as u32,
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
    // Con la mascota, el aviso es más ancho: el texto le deja sitio.
    let x = if crate::acting::draw_actor(ui, st, body, &PeekKind::Water) {
        crate::acting::TEXT_X
    } else {
        ui.c.icon(Icon::Drop, at(21.0, 19.0, 22.0, 22.0), palette::WATER);
        56.0
    };
    ui.c.text(
        &WATER_TITLE,
        at(x, 14.0, 160.0, 18.0),
        &TextStyle::new(13.0).weight(Weight::Semibold),
    );
    let goal = st.settings.water.goal_ml;
    let today = format!(
        "{} {OF} {} {TODAY}",
        fmt_liters(today_ml(&st.store.water, &st.local)),
        fmt_liters(goal)
    );
    ui.c.text(&today, at(x, 32.0, 160.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    let drink = ui.pill(
        wid("peek.drink"),
        at(body.w - 88.0, 19.0, 72.0, 22.0),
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
        DeviceKind::Other => Icon::Devices,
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
        PeekKind::Gear { name, .. } => (name.clone(), CONNECTED.to_string()),
        PeekKind::Network { online: false, .. } => (NO_INTERNET.to_string(), CONNECTION_LOST.to_string()),
        PeekKind::Network { online: true, name } => (BACK_ONLINE.to_string(), name.clone().unwrap_or_else(|| ETHERNET.to_string())),
        PeekKind::LowBattery { name, .. } => (name.clone(), LOW_BATTERY_TEXT.to_string()),
        PeekKind::Download { name, more, kept } => (
            match more {
                0 => name.clone(),
                n => tf!("{} descargas", "{} downloads", n + 1),
            },
            if *kept {
                t!("En el estante", "On the shelf").to_string()
            } else {
                t!("El estante está lleno", "The shelf is full").to_string()
            },
        ),
        PeekKind::Zip { name, end } => match end {
            ZipEnd::Ready => (name.clone(), t!("En el estante", "On the shelf").to_string()),
            ZipEnd::Full => (name.clone(), end.words().to_string()),
            ZipEnd::Failed => (
                end.words().to_string(),
                t!("Los archivos siguen como estaban", "Your files are untouched").to_string(),
            ),
        },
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
        PeekKind::Appointment(a) => {
            let title = if a.title.is_empty() { t!("Ocupado", "Busy") } else { &a.title };
            let parts = [a.time.map(fmt_time).unwrap_or_default(), a.place.clone()];
            let sub: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
            (title.to_string(), sub.join(" · "))
        }
        PeekKind::Update(v) => (notchi_core::tf!("Ha salido Brimsy {}", "Brimsy {} is out", v), update_text()),
        PeekKind::TaskTold { title, done } => {
            let sub = if *done {
                t!("Una menos", "One less to do")
            } else {
                t!("Pospuesta", "Snoozed")
            };
            (title.clone(), sub.to_string())
        }
        PeekKind::Snip
        | PeekKind::Water
        | PeekKind::Task(_)
        | PeekKind::PhaseOver
        | PeekKind::TimerOver
        | PeekKind::Move
        | PeekKind::AskAutostart
        | PeekKind::Tour
        | PeekKind::AskLinks => (String::new(), String::new()),
    };
    (title, sub)
}

/// Lo que se dice de un ayudante de IA: quién y qué, y debajo dónde y cuánto.
fn agent_text(n: &notchi_core::agent::Notice) -> (String, String) {
    use notchi_core::agent::{took_text, Filling, NoticeKind};
    use notchi_core::{t, tf};
    let who = &n.who;
    match n.kind {
        // Lo que contó una herramienta del usuario dice más que dónde y cuánto.
        NoticeKind::Done(_) if !n.detail.is_empty() => (tf!("{} ha terminado", "{} is done", who), n.detail.clone()),
        NoticeKind::Fail if !n.detail.is_empty() => (tf!("{} se paró por un error", "{} stopped on an error", who), n.detail.clone()),
        NoticeKind::Done(took) => {
            let parts = [n.folder.clone(), took.map(took_text).unwrap_or_default()];
            let sub: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
            (tf!("{} ha terminado", "{} is done", who), sub.join(" · "))
        }
        NoticeKind::Fail => (tf!("{} se paró por un error", "{} stopped on an error", who), n.folder.clone()),
        NoticeKind::Wait => (tf!("{} te necesita", "{} needs you", who), n.folder.clone()),
        NoticeKind::Full(Filling::Context(share)) => {
            // Lo que se llena va delante: una carpeta larga se corta.
            let what = tf!("Contexto {}", "Context {}", notchi_core::i18n::percent(share));
            let sub = if n.folder.is_empty() {
                what
            } else {
                format!("{what} · {}", n.folder)
            };
            (tf!("{} está casi lleno", "{} is nearly full", who), sub)
        }
        NoticeKind::Full(Filling::Limit) => (tf!("{} roza su límite", "{} is near its limit", who), n.folder.clone()),
        NoticeKind::NotFound => (
            tf!("No se encontró {}", "{} was not found", who),
            t!("Ábrelo una vez y vuelve a probar", "Open it once, then try again").to_string(),
        ),
        NoticeKind::Unreadable => (
            tf!("No se pudo conectar {}", "Could not connect {}", who),
            t!("Su archivo de ajustes no se entiende", "Its settings file can't be read").to_string(),
        ),
    }
}

/// La batería de la que habla un aviso, si habla de una y se sabe.
pub fn peek_battery(kind: &PeekKind, pc: &PowerState) -> Option<PowerState> {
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
        PeekKind::Gear { battery, .. } => battery.map(of),
        PeekKind::LowBattery { percent, .. } => Some(of(*percent)),
        _ => None,
    }
}

/// Un aviso del sistema (spec de avisos y HUDs, 5.1) sobre el cuerpo de
/// 310×60: su icono, título y subtítulo, y a la derecha la batería de la que
/// habla, como la quiera el usuario.
pub fn draw_system_peek(ui: &mut Ui, st: &AppState, body: Rect, kind: &PeekKind) {
    // Si la mascota ocupa el centro, el texto sale cuando ella se va.
    let words = crate::acting::draw_stage(ui, st, body, kind);
    crate::props::faded(ui, words, |ui| draw_told(ui, st, body, kind));
}

/// Dónde empieza el texto de un aviso, y el aire que queda a su derecha: sin
/// nada allí, el que tiene el icono a la izquierda.
const TOLD_TEXT_X: f32 = 56.0;
const TOLD_EDGE: f32 = 21.0;
/// Lo que separa el texto de la batería, del borde y de ella.
const TOLD_RIGHT: f32 = 18.0;
const TOLD_GAP: f32 = 28.0;
/// Con un texto largo se le arrima.
const TOLD_TIGHT: f32 = 10.0;
/// Lo menos que mide, como el cerrado: ahí actúa la mascota.
const TOLD_MIN_W: f32 = 150.0;

/// Lo ancho que es un aviso con su texto de `text_w` desde `text_x`, y a la
/// derecha algo de `beside` de ancho, o nada (0).
fn told_width(text_x: f32, text_w: f32, beside: f32) -> f32 {
    let right = if beside > 0.0 { TOLD_GAP + beside + TOLD_RIGHT } else { TOLD_EDGE };
    (text_x + text_w + right).clamp(TOLD_MIN_W, crate::acting::PEEK_W)
}

/// Si `kind` mide lo que su texto: lo que cuenta el PC. Lo que escriben otros
/// (un programa, un ayudante, una cita) sale siempre igual de ancho.
fn fits_its_text(kind: &PeekKind) -> bool {
    matches!(
        kind,
        PeekKind::Charger { .. }
            | PeekKind::Network { .. }
            | PeekKind::Gear { .. }
            | PeekKind::LowBattery { .. }
            | PeekKind::Download { .. }
            | PeekKind::Zip { .. }
            | PeekKind::Updated
            | PeekKind::Update(_)
    )
}

/// Lo que dice un aviso del sistema, con la batería del PC tal como está.
pub fn told_text(st: &AppState, kind: &PeekKind) -> (String, String) {
    match kind {
        PeekKind::Charger {
            charging: true,
            percent: Some(p),
        } if battery::held(&st.power, *p) => (
            t!("Límite de carga alcanzado", "Charge limit reached").to_string(),
            tf!("Se queda en el {} %", "Stays at {}%", p),
        ),
        _ => system_peek_text(kind),
    }
}

/// Apunta lo que pide el texto de `kind`, si es el aviso de ahora y no uno que
/// se está yendo: el frame siguiente lo sigue.
pub fn measure_told(ui: &mut Ui, st: &mut AppState, kind: &PeekKind) {
    if !fits_its_text(kind) || st.peek_fit.as_ref().is_some_and(|(of, _)| of != kind) {
        return;
    }
    let (title, sub) = told_text(st, kind);
    let most = crate::acting::PEEK_W;
    let title_w = ui.c.measure(&title, &TextStyle::new(13.0).weight(Weight::Semibold), most).0;
    let sub_w = ui.c.measure(&sub, &TextStyle::new(11.5), most).0;
    // Con la mascota a la izquierda, el texto empieza más allá.
    let actor = crate::acting::has_actor(st, kind);
    let text_x = if actor { crate::acting::TEXT_X } else { TOLD_TEXT_X };
    let beside = if peek_battery(kind, &st.power).is_some() {
        battery::numbered_width(st.battery_style())
    } else if actor && matches!(kind, PeekKind::Download { .. }) {
        crate::acting::PEEK_ICON
    } else {
        0.0
    };
    let w = told_width(text_x, title_w.max(sub_w), beside);
    if st.peek_fit.as_ref().is_none_or(|(_, was)| (w - was).abs() > 0.5) {
        st.peek_fit = Some((kind.clone(), w));
        ui.request_repaint();
    }
}

/// El notch no mide menos que cerrado: lo que sobra de un aviso corto va a los
/// dos lados, si a la derecha no hay nada.
pub fn told_body(st: &AppState, body: Rect, kind: &PeekKind) -> Rect {
    let fit = st
        .peek_fit
        .as_ref()
        .filter(|(of, w)| of == kind && *w > 0.0)
        .map_or(body.w, |(_, w)| *w);
    let tray = matches!(kind, PeekKind::Download { .. }) && crate::acting::has_actor(st, kind);
    let beside = tray || peek_battery(kind, &st.power).is_some();
    let spare = if beside { 0.0 } else { (body.w - fit).max(0.0) };
    Rect::new(body.x + spare / 2.0, body.y, body.w - spare, body.h)
}

fn draw_told(ui: &mut Ui, st: &AppState, body: Rect, kind: &PeekKind) {
    let body = told_body(st, body, kind);
    let mut title_w = body.w - TOLD_TEXT_X - TOLD_RIGHT + 2.0;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    let icon_c = Point::new(body.x + 32.0, body.y + 30.0);
    match kind {
        PeekKind::Agent(n) => {
            use notchi_core::agent::NoticeKind;
            let (icon, color) = match n.kind {
                NoticeKind::Done(_) => (Icon::CheckCircle, palette::GREEN),
                NoticeKind::Wait => (Icon::Bell, palette::ORANGE),
                NoticeKind::Full(_) => (Icon::Info, palette::ORANGE),
                _ => (Icon::Info, palette::RED),
            };
            ui.c.icon(icon, Rect::from_center(icon_c, 22.0, 22.0), color);
        }
        // El icono dice de qué es la batería: el PC, los auriculares, el ratón…
        PeekKind::Charger { .. } => {
            ui.c.icon(Icon::Laptop, Rect::from_center(icon_c, 22.0, 22.0), palette::TEXT);
        }
        PeekKind::Network { online, .. } => {
            let (icon, color) = if *online {
                (Icon::Wifi, palette::GREEN)
            } else {
                (Icon::WifiOff, palette::ORANGE)
            };
            ui.c.icon(icon, Rect::from_center(icon_c, 22.0, 22.0), color);
        }
        PeekKind::Gear { kind, .. } | PeekKind::LowBattery { kind, .. } => {
            ui.c.icon(device_icon(*kind), Rect::from_center(icon_c, 22.0, 22.0), palette::TEXT);
        }
        // Lo dibuja `draw_note_peek`, con el icono del programa.
        PeekKind::Note(_) => {}
        PeekKind::Download { .. } => {
            ui.c.icon(Icon::Tray, Rect::from_center(icon_c, 22.0, 22.0), Color::hex(0xFF9F0A));
        }
        PeekKind::Zip { end, .. } => {
            let (icon, color) = match end {
                ZipEnd::Failed => (Icon::Info, palette::RED),
                _ => (Icon::Zip, Color::hex(0xFF9F0A)),
            };
            ui.c.icon(icon, Rect::from_center(icon_c, 22.0, 22.0), color);
        }
        PeekKind::Updated => {
            ui.c.icon(Icon::Sparkle, Rect::from_center(icon_c, 22.0, 22.0), palette::BLUE);
        }
        PeekKind::Appointment(_) => {
            ui.c.icon(Icon::Calendar, Rect::from_center(icon_c, 22.0, 22.0), crate::pages::panels::AGENDA);
        }
        PeekKind::Update(_) => {
            ui.c.icon(Icon::Info, Rect::from_center(icon_c, 22.0, 22.0), palette::BLUE);
        }
        PeekKind::Snip
        | PeekKind::Water
        | PeekKind::Task(_)
        | PeekKind::TaskTold { .. }
        | PeekKind::PhaseOver
        | PeekKind::TimerOver
        | PeekKind::Move
        | PeekKind::AskAutostart
        | PeekKind::Tour
        | PeekKind::AskLinks => return,
    }
    if let Some(p) = peek_battery(kind, &st.power) {
        let right = body.w - TOLD_RIGHT;
        let style = st.battery_style();
        let w = battery::numbered_width(style);
        battery::draw_numbered(ui, &p, style, Point::new(body.x + right - w / 2.0, body.y + 30.0));
        title_w = right - w - TOLD_TIGHT - TOLD_TEXT_X;
    }
    let (title, sub) = told_text(st, kind);
    // Un título solo va a media altura.
    let title_y = if sub.is_empty() { 21.0 } else { 14.0 };
    ui.c.text(
        &title,
        at(56.0, title_y, title_w, 18.0),
        &TextStyle::new(13.0).weight(Weight::Semibold),
    );
    ui.c.text(&sub, at(56.0, 32.0, title_w, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
}

/// El aviso entero como un botón, que se ilumina bajo el puntero.
pub fn whole_click(ui: &mut Ui, body: Rect) -> bool {
    let resp = ui.button(wid("peek.open"), body);
    let glow = ui.ease(wid("peek.open.glow"), 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12);
    ui.c.fill_rrect(body.inset(6.0, 6.0), 13.0, Color::white(0.06 * glow));
    resp.clicked
}

/// Los avisos que se pulsan enteros: el de un programa, el de una cita y el de
/// la versión nueva.
pub fn draw_click_peek(ui: &mut Ui, st: &mut AppState, body: Rect, kind: &PeekKind) {
    let clicked = whole_click(ui, body);
    if let PeekKind::Note(n) = kind {
        let c = Point::new(body.x + 32.0, body.y + 30.0);
        if n.app_id.is_empty() && n.app.is_empty() {
            ui.c.icon(Icon::Bell, Rect::from_center(c, 22.0, 22.0), palette::TEXT);
        } else {
            // Como en el panel: su icono o, si no tiene, su inicial.
            let key = notchi_core::shell_app::key(&n.app_id);
            crate::pages::panels::app_icon(ui, st, &key, &n.app, c, 26.0, palette::TEXT, 1.0);
        }
        if clicked {
            st.cmd(Command::OpenNote {
                id: n.id,
                app: n.app_id.clone(),
            });
        }
    } else if let PeekKind::Appointment(a) = kind {
        if clicked {
            st.cmd(Command::OpenCalendar(a.day));
        }
    } else if clicked {
        // Sin poder instalarla aquí, se abre Ajustes.
        let install = matches!(kind, PeekKind::Update(_)) && crate::services::updater::possible();
        st.cmd(match (install, kind) {
            (true, _) => Command::InstallUpdate,
            (false, PeekKind::Update(_)) => Command::OpenSettings,
            _ => Command::OpenNews,
        });
    }
    measure_told(ui, st, kind);
    draw_system_peek(ui, st, body, kind);
}

// Textos de los HUDs (en español, D111).
const MUTE: Text = Text::new("Silencio", "Mute");
const CAPS_ON: Text = Text::new("Bloq Mayús activado", "Caps Lock on");
const CAPS_OFF: Text = Text::new("Bloq Mayús desactivado", "Caps Lock off");
const NUM_ON: Text = Text::new("Bloq Num activado", "Num Lock on");
const NUM_OFF: Text = Text::new("Bloq Num desactivado", "Num Lock off");
const PLANE_ON: Text = Text::new("Modo avión activado", "Airplane mode on");
const PLANE_OFF: Text = Text::new("Modo avión desactivado", "Airplane mode off");
const DND_ON: Text = Text::new("No molestar activado", "Do not disturb on");
const DND_OFF: Text = Text::new("No molestar desactivado", "Do not disturb off");
pub const TIMER_ON: Text = Text::new("Temporizador en marcha", "Timer running");
pub const TIMER_OFF: Text = Text::new("Temporizador en pausa", "Timer paused");
pub const WATCH_ON: Text = Text::new("Cronómetro en marcha", "Stopwatch running");
pub const WATCH_OFF: Text = Text::new("Cronómetro en pausa", "Stopwatch paused");
const MIC_ON: Text = Text::new("Micrófono activado", "Microphone on");
const MIC_OFF: Text = Text::new("Micrófono desactivado", "Microphone off");
const MIC_NONE: Text = Text::new("No hay micrófono", "No microphone");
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
        HudKind::NumLock(on) => (if *on { NUM_ON } else { NUM_OFF }).to_string(),
        HudKind::Airplane(on) => (if *on { PLANE_ON } else { PLANE_OFF }).to_string(),
        HudKind::Language { short, .. } => short.clone(),
        HudKind::Did(Did::Dnd(on)) => (if *on { DND_ON } else { DND_OFF }).to_string(),
        HudKind::Did(Did::Clock(Choice::Stopwatch, on)) => (if *on { WATCH_ON } else { WATCH_OFF }).to_string(),
        HudKind::Did(Did::Timer(on) | Did::Clock(_, on)) => (if *on { TIMER_ON } else { TIMER_OFF }).to_string(),
        HudKind::Did(Did::Aside(on)) => (if *on { ASIDE_ON } else { ASIDE_OFF }).to_string(),
        HudKind::Did(Did::Mic(state)) => (match state.muted() {
            Some(true) => MIC_OFF,
            Some(false) => MIC_ON,
            None => MIC_NONE,
        })
        .to_string(),
        HudKind::Did(Did::Drank(ml, goal)) => notchi_core::tf!("{} de {}", "{} of {}", fmt_liters(*ml), fmt_liters(*goal)),
    }
}

/// Un HUD compacto (spec de avisos y HUDs, 5.2) sobre el cuerpo de 220×36:
/// icono, barra y número; Bloq Mayús e idioma, centrados.
pub fn draw_hud(ui: &mut Ui, st: &mut AppState, body: Rect, k: &HudKind) {
    // La mascota va al final; lo demás se queda donde estaba.
    let body = crate::acting::watch_light(ui, st, body, k);
    if matches!(k, HudKind::Did(Did::Mic(_))) {
        mic_button(ui, st, body);
    }
    let st = &*st;
    let cy = body.y + body.h / 2.0;
    let value = hud_value(k);
    match k {
        HudKind::Volume { level, .. } | HudKind::Brightness(level) => {
            let muted = matches!(k, HudKind::Volume { muted: true, .. });
            let (icon, fill) = match k {
                HudKind::Brightness(_) => (Icon::Sun, palette::YELLOW),
                _ if muted => (Icon::VolumeMute, Color::white(0.35)),
                _ if *level >= notchi_core::acting::LOUD && notchi_core::acting::Play::Blast.comes(&st.settings) => {
                    (Icon::Volume, palette::ORANGE)
                }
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
        k if k.in_words() && crate::acting::draw_keys(ui, st, body, k, &value) => {}
        HudKind::CapsLock(_) | HudKind::NumLock(_) | HudKind::Airplane(_) | HudKind::Did(_) => {
            let (icon, lit) = match k {
                HudKind::Did(Did::Dnd(on)) => (if *on { Icon::MoonFill } else { Icon::Moon }, on.then_some(palette::PURPLE)),
                HudKind::Did(Did::Timer(on)) => (Icon::Timer, on.then_some(palette::FOCUS)),
                HudKind::Did(Did::Clock(c, on)) => (Icon::Timer, on.then_some(crate::pages::stopclock::accent(*c))),
                HudKind::Did(Did::Aside(on)) => (Icon::Lock, on.then_some(palette::GREEN)),
                // Callado, tachado y rojo como en el notch.
                HudKind::Did(Did::Mic(state)) => match state.muted() {
                    Some(false) => (Icon::Mic, None),
                    muted => (Icon::MicOff, muted.map(|_| palette::RED)),
                },
                HudKind::Did(Did::Drank(..)) => (Icon::Drop, Some(palette::WATER)),
                HudKind::NumLock(on) => (Icon::NumLock, on.then_some(palette::GREEN)),
                HudKind::Airplane(on) => (Icon::Plane, on.then_some(palette::CYAN)),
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
    let x = if crate::acting::draw_side(ui, st, body, &PeekKind::Task(id), (0.0, 0.0)) {
        crate::acting::TASK_X
    } else {
        ui.c.icon(Icon::Clock, at(21.0, 20.0, 20.0, 20.0), color);
        52.0
    };
    // Los botones, a la derecha, mida lo que mida.
    let (snooze_x, done_x) = (body.w - 126.0, body.w - 56.0);
    let w = snooze_x - 4.0 - x;
    let title = TextStyle::new(13.0).weight(Weight::Semibold);
    ui.c.text(&task.title, at(x, 12.0, w, 18.0), &title);
    let sub = times_up_label(task);
    ui.c.text(&sub, at(x, 31.0, w, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    let snooze = ui.pill(
        wid("peek.snooze"),
        at(snooze_x, 19.0, 66.0, 22.0),
        &SNOOZE,
        None,
        PillStyle::Neutral,
    );
    if snooze.clicked {
        st.cmds.push(Command::Todo(TodoCmd::Snooze(id)));
    }
    let done = ui.pill(
        wid("peek.done"),
        at(done_x, 19.0, 46.0, 22.0),
        &DONE,
        None,
        PillStyle::Primary(color),
    );
    if done.clicked {
        st.cmds.push(Command::Todo(TodoCmd::Check(id)));
    }
}

/// Lo que se contestó a una tarea: ella lo celebra o bosteza, y se va sola.
pub fn draw_task_told(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) {
    crate::acting::draw_side(ui, st, body, k, (0.0, 0.0));
    let line = |y: f32, h: f32| Rect::new(body.x + crate::acting::TASK_X, body.y + y, body.w - crate::acting::TASK_X - 18.0, h);
    let (title, sub) = system_peek_text(k);
    let ink = match k {
        PeekKind::TaskTold { done: true, .. } => palette::GREEN,
        _ => palette::TEXT_DIM,
    };
    ui.c.text(&title, line(12.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.c.text(&sub, line(31.0, 14.0), &TextStyle::new(11.5).color(ink));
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
    if let Some(yes) = draw_question(ui, st, body, &PeekKind::AskAutostart, &ASK_TITLE, &ASK_SUB) {
        st.cmds.push(Command::AnswerAutostart(yes));
    }
}

/// La de los ayudantes de IA que estaban conectados a Notchi.
pub fn draw_links_peek(ui: &mut Ui, st: &mut AppState, body: Rect) {
    if let Some(yes) = draw_question(ui, st, body, &PeekKind::AskLinks, &LINKS_TITLE, &LINKS_SUB) {
        st.cmds.push(Command::AnswerLinks(yes));
    }
}

/// La mascota, a la que se le nota en la cara a qué botón se va, o un icono; la
/// pregunta y No y Sí. Devuelve la respuesta.
fn draw_question(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind, ask: &str, sub: &str) -> Option<bool> {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(body.x + x, body.y + y, w, h);
    let no_at = at(body.w - 96.0, 19.0, 40.0, 22.0);
    let yes_at = at(body.w - 52.0, 19.0, 42.0, 22.0);
    let mut near = |key: &str, r: Rect| {
        let to = if ui.hovered(r) { 1.0 } else { 0.0 };
        ui.ease(wid(key), 0.0, to, 0.18)
    };
    let lean = (near("peek.ask_yes.near", yes_at), near("peek.ask_no.near", no_at));
    let x = if crate::acting::draw_side(ui, st, body, k, lean) {
        crate::acting::ASK_X
    } else {
        let icon = if *k == PeekKind::AskLinks { Icon::Sparkle } else { Icon::Bolt };
        ui.c.icon(icon, at(21.0, 20.0, 20.0, 20.0), palette::TEXT);
        50.0
    };
    let title = TextStyle::new(12.5).weight(Weight::Semibold);
    ui.c.text(ask, at(x, 12.0, 160.0, 18.0), &title);
    ui.c.text(sub, at(x, 31.0, 160.0, 14.0), &TextStyle::new(11.0).color(palette::TEXT_DIM));
    if ui.pill(wid("peek.ask_no"), no_at, &ASK_NO, None, PillStyle::Neutral).clicked {
        return Some(false);
    }
    let yes = ui.pill(wid("peek.ask_yes"), yes_at, &ASK_YES, None, PillStyle::Primary(palette::BLUE));
    yes.clicked.then_some(true)
}

/// El notch cerrado (sección 5.6): la batería a la izquierda, la hora en
/// negrita en el centro (y tras ella el temporizador suelto o el cronómetro en
/// marcha) y, a la derecha, el ecualizador mientras hay una
/// sesión de música, y la luna de "No molestar" si está puesto. Con un vídeo, su miniatura va en el sitio de la
/// batería (D158). En modo minimal (6 dp) no cabe nada.
pub fn draw_closed(ui: &mut Ui, st: &mut AppState, body: Rect) {
    // En minimalista es una raya: al encoger hacia ella, tampoco sale nada.
    if st.settings.minimal || body.h < 16.0 {
        return;
    }
    let cy = body.center().y;
    // Lo que va en el sitio de la batería: la miniatura del vídeo o la
    // carátula cuadrada de la canción que suena.
    let left_after = match closed_thumb(st) {
        Some(m) if m.is_video() => {
            let r = Rect::new(body.x + 10.0, cy - CLOSED_THUMB.1 / 2.0, CLOSED_THUMB.0, CLOSED_THUMB.1);
            match &m.art {
                Some(img) => ui.c.image(img, r, 5.0),
                None => ui.c.fill_rrect(r, 5.0, palette::SURFACE),
            }
            body.x + 10.0 + CLOSED_THUMB.0 + 4.0
        }
        Some(m) => {
            let r = Rect::new(body.x + 10.0, cy - CLOSED_COVER.1 / 2.0, CLOSED_COVER.0, CLOSED_COVER.1);
            match &m.art {
                Some(img) => ui.c.image(img, r, CLOSED_COVER_RADIUS),
                None => ui.c.fill_rrect(r, CLOSED_COVER_RADIUS, palette::SURFACE),
            }
            body.x + 10.0 + CLOSED_COVER.0 + 4.0
        }
        None => {
            if let Some(w) = closed_battery(st) {
                battery::draw(
                    ui,
                    &st.power,
                    st.battery_style(),
                    Point::new(body.x + CLOSED_BATTERY_X + w / 2.0, cy),
                );
                body.x + CLOSED_BATTERY_X + w + 5.0
            } else {
                body.x + CLOSED_BATTERY_X
            }
        }
    };
    if let Some(icon) = custom_widget_icon(st.settings.closed_notch.widgets.custom_icon) {
        let r = Rect::from_center(Point::new(left_after + 6.0, cy), 12.0, 12.0);
        ui.c.icon(icon, r, palette::TEXT_DIM);
    }
    // La hora (o la fecha y la hora, D126) o, con `closed_music`, lo que
    // suena en dos líneas: el título arriba y el artista debajo. Mientras
    // trabajan los ayudantes, el título se aparta y quedan la carátula, el
    // ecualizador y ellos.
    let side = closed_side(st);
    let agents_w = closed_agents_w(st);
    let box_w = (body.w - 2.0 * side - agents_w).max(0.0);
    if !closed_title_hidden(st) {
        let count = st.closed_count();
        match (closed_song(st), count) {
            (Some((title, artist)), None) => {
                let title_style = TextStyle::new(11.5)
                    .weight(Weight::Semibold)
                    .color(palette::TEXT)
                    .center()
                    .tabular();
                // Sin artista, el título va solo en medio.
                let (y, h) = if artist.is_empty() { (0.0, body.h) } else { (1.0, 14.0) };
                ui.c.text(&title, Rect::new(body.x + side, body.y + y, box_w, h), &title_style);
                if !artist.is_empty() {
                    let sub = TextStyle::new(9.5).color(palette::TEXT_DIM).center();
                    ui.c.text(&artist, Rect::new(body.x + side, body.y + 15.0, box_w, 12.0), &sub);
                }
            }
            (song, count) => {
                let text = song.map_or_else(|| closed_label(st), |(title, _)| title);
                match count {
                    None => {
                        if !text.is_empty() {
                            ui.c.text(&text, Rect::new(body.x + side, body.y, box_w, body.h), &closed_style());
                        }
                    }
                    Some((what, count)) => {
                        // Las dos juntas, en el centro. La cuenta va con su icono y su
                        // color: "04:59" sola se leería como otra hora.
                        let color = crate::pages::stopclock::accent(what);
                        let left = closed_style().align(crate::gfx::Align::Left);
                        let count_w = ui.c.measure(&count, &left, 10_000.0).0;
                        if text.is_empty() {
                            let total = COUNT_ICON + COUNT_GAP + count_w;
                            let x = body.center().x - total / 2.0;
                            let icon = Point::new(x + COUNT_ICON / 2.0, cy);
                            ui.c.icon(Icon::Timer, Rect::from_center(icon, COUNT_ICON, COUNT_ICON), color);
                            let at = Rect::new(x + COUNT_ICON + COUNT_GAP, body.y, count_w + 2.0, body.h);
                            ui.c.text(&count, at, &left.color(color));
                        } else {
                            let text_w = ui.c.measure(&text, &left, 10_000.0).0;
                            let x = body.center().x - (text_w + COUNT_LEAD + count_w) / 2.0;
                            ui.c.text(&text, Rect::new(x, body.y, text_w + 2.0, body.h), &left);
                            let icon = Point::new(x + text_w + COUNT_LEAD - COUNT_GAP - COUNT_ICON / 2.0, cy);
                            ui.c.icon(Icon::Timer, Rect::from_center(icon, COUNT_ICON, COUNT_ICON), color);
                            let at = Rect::new(x + text_w + COUNT_LEAD, body.y, count_w + 2.0, body.h);
                            ui.c.text(&count, at, &left.color(color));
                        }
                    }
                }
            }
        }
    }
    // Los puntos de micrófono y cámara van debajo del último dibujo, que sube
    // un poco; si no hay ninguno, en su sitio.
    let dots = st.settings.in_use_dot && st.in_use.any();
    let bars = closed_bars(st);
    let has_bars = bars.is_some();
    let up = if dots && (has_bars || st.settings.dnd) { 3.0 } else { 0.0 };
    if let Some(m) = bars {
        draw_equalizer(ui, Point::new(body.right() - agents_w - DOTS_X, cy - up), m.is_playing(), st.now);
    }
    if st.settings.dnd {
        let x = agents_w + if has_bars { 19.0 + CLOSED_MOON } else { 19.0 };
        let r = Rect::from_center(Point::new(body.right() - x, cy - up), 12.0, 12.0);
        ui.c.icon(Icon::MoonFill, r, palette::TEXT_DIM);
    }
    if dots {
        let y = if up > 0.0 { cy + 8.7 } else { cy };
        let side = if up > 0.0 { MIC_OFF_LOW } else { MIC_OFF_SIDE };
        in_use_dots(ui, st, body, y, side);
        mic_button(ui, st, body);
    }
    draw_closed_right_widgets(ui, st, body, agents_w, has_bars, dots);
    // Los ayudantes que trabajan, a la derecha de la canción.
    if closed_song_area(st) {
        if !st.crowd.is_empty() {
            let w = closed_crowd_w(st);
            let place = body.offset(body.w / 2.0 - w / 2.0 - CLOSED_CROWD_GAP / 2.0, 0.0);
            crate::crowd::draw(ui, st, place);
            crate::work_line::draw(ui, st, place);
        } else if let Some(v) = st.visits.showing() {
            // Una sola mascota (cuando no van todas juntas): en su hueco, a la
            // derecha, con lo que esté haciendo.
            let r = Rect::new(
                body.right() - CLOSED_VISIT_W - CLOSED_CROWD_GAP / 2.0,
                body.y,
                CLOSED_VISIT_W,
                body.h,
            );
            draw_visit(ui, st, r, &v);
            crate::work_line::draw(ui, st, r);
        }
    }
}

/// La mascota de visita, con lo que traiga, en `body`: el notch en reposo o su
/// hueco al lado de la canción.
pub fn draw_visit(ui: &mut Ui, st: &AppState, body: Rect, v: &notchi_core::visit::Visit) {
    use notchi_core::visit::{Moment, SIP_FPS, STAY_FPS};
    let now = crate::clock::mono();
    let pose = v.pose(now, st.mascot_look);
    // A un lado si trae algo: la taza, o la luz a la que mira.
    let aside = match v.moment {
        Moment::Break | Moment::OnCamera | Moment::OnMic => -8.0,
        _ => 0.0,
    };
    crate::mascot::draw_mascot(ui, body.offset(aside, 0.0), pose);
    crate::acting::draw_visit_prop(ui, st, body, v, &pose);
    if v.stays() && !v.changing(now) && pose.hidden == 0.0 {
        ui.request_live_fps(STAY_FPS);
    } else if v.moment == Moment::Sip {
        ui.request_live_fps(SIP_FPS);
    } else {
        ui.request_live();
    }
}

/// Lo que hay que apartar a la derecha para los ayudantes que trabajan. Solo
/// cuando hay canción: con los dos ajustes apagados (o en pausa, o con un
/// vídeo) el notch cerrado es el de siempre.
pub fn closed_agents_w(st: &AppState) -> f32 {
    if !closed_song_area(st) {
        return 0.0;
    }
    if !st.crowd.is_empty() {
        closed_crowd_w(st) + CLOSED_CROWD_GAP
    } else if st.visits.showing().is_some() {
        CLOSED_VISIT_W + CLOSED_CROWD_GAP
    } else {
        0.0
    }
}

/// Dónde cae `x` en la fila de ayudantes que va al lado de la canción, desde
/// su centro; `None` si no hay o si `x` está sobre la canción. `body` es el
/// notch como se ve ahora.
pub fn closed_helper_x(st: &AppState, body: Rect, x: f32) -> Option<f32> {
    let w = closed_agents_w(st);
    let from = body.right() - w;
    (w > 0.0 && x >= from && x <= body.right()).then_some(x - (from + w / 2.0))
}

/// El ancho de la fila de ayudantes aquí: una sola no necesita el `ALONE_W`
/// (150) de la fila entera; con 90 le basta.
fn closed_crowd_w(st: &AppState) -> f32 {
    if st.crowd.len() == 1 && st.crowd.more() == 0 {
        CLOSED_ONE_HELPER_W
    } else {
        st.crowd.width()
    }
}

/// El hueco de una sola mascota de ayudante en el notch cerrado.
const CLOSED_VISIT_W: f32 = 100.0;
/// El de una sola en la fila (`Crowd`), que no necesita tanto como `ALONE_W`.
const CLOSED_ONE_HELPER_W: f32 = 100.0;
/// Lo que se deja entre las mascotas y lo que tienen a su izquierda.
const CLOSED_CROWD_GAP: f32 = 10.0;
/// Dónde se pulsa el del micrófono en un notch de cuerpo `body`. Sale de la
/// forma del cerrado en reposo y no de `body`: ni crecer bajo el puntero ni el
/// HUD que contesta lo mueven, y otro clic en el mismo punto lo deshace. Por
/// arriba deja el borde de la pantalla, por donde se abre el notch.
fn mic_zone(st: &AppState, body: Rect) -> Option<Rect> {
    st.closed_mic_dot().filter(|_| !st.settings.minimal)?;
    let base_w = closed_base_w(st);
    let lift = if st.settings.lift_on_hover {
        crate::app::HOVER_LIFT.0 / 2.0
    } else {
        0.0
    };
    let (from, to) = microphone::hit(!st.in_use.camera.is_empty(), lift);
    // El centro no se mueve (crecer bajo el puntero o el HUD lo dejan igual);
    // los ayudantes ensanchan el notch por la derecha.
    let at = body.center().x + base_w / 2.0 - closed_agents_w(st) / 2.0 - DOTS_X;
    Some(Rect::new(at + from, body.y + 6.0, to - from, 28.0))
}

/// El botón del micrófono del notch cerrado.
pub fn mic_id() -> crate::ui::WidgetId {
    wid("closed.mic")
}

/// Atiende al del micrófono, dibujado aparte: también debajo del HUD que dice
/// cómo ha quedado.
fn mic_button(ui: &mut Ui, st: &mut AppState, body: Rect) {
    if let Some(r) = mic_zone(st, body) {
        if ui.button(mic_id(), r).clicked {
            st.cmd(Command::PressMic);
        }
    }
}

/// Los puntos de que algo usa el micrófono (naranja) y la cámara (verde), los
/// colores que ya les dan los teléfonos. Con el micrófono callado, él tachado:
/// que nadie hable sin que le oigan.
fn in_use_dots(ui: &mut Ui, st: &AppState, body: Rect, y: f32, side: f32) {
    // A la izquierda de los ayudantes (si los hay).
    let c = Point::new(body.right() - closed_agents_w(st) - DOTS_X, y);
    let (mic, camera) = microphone::dots(st.mic_dot().is_some(), !st.in_use.camera.is_empty());
    if let Some(x) = camera {
        ui.c.fill_circle(Point::new(c.x + x, c.y), microphone::DOT_R, palette::GREEN);
    }
    let Some((x, dot)) = mic.zip(st.mic_dot()) else { return };
    // Bajo el puntero crece un poco: se pulsa.
    let secs = if ui.input.calm { 0.0 } else { 0.12 };
    let over = mic_zone(st, body).is_some_and(|r| ui.hovered(r));
    let hot = ui.ease(wid("closed.mic.hot"), 0.0, if over { 1.0 } else { 0.0 }, secs);
    let c = Point::new(c.x + x, c.y);
    match dot {
        microphone::Dot::Live => ui.c.fill_circle(c, microphone::DOT_R + hot, palette::ORANGE),
        microphone::Dot::Muted => {
            let side = side + hot;
            ui.c.icon(Icon::MicOff, Rect::from_center(c, side, side), palette::RED);
        }
    }
}

/// Del borde derecho al centro del ecualizador y de los puntos.
const DOTS_X: f32 = 19.0;
/// El micrófono tachado: solo, y bajo el ecualizador o la luna.
const MIC_OFF_SIDE: f32 = 13.0;
const MIC_OFF_LOW: f32 = 11.0;

/// El sitio de la mascota que bebe en el HUD de un trago.
const SIP_W: f32 = 60.0;
/// Lo que hay de ella al texto: por ahí llega la gota.
const SIP_GAP: f32 = 10.0;
/// Lo que ocupan a cada lado del notch cerrado la pila y el ecualizador.
pub const CLOSED_SIDE: f32 = 30.0;
/// Lo mismo con la miniatura de un vídeo, y lo que mide ella.
pub const CLOSED_VIDEO_SIDE: f32 = 52.0;
const CLOSED_THUMB: (f32, f32) = (35.5, 20.0);
/// La carátula de una canción: cuadrada, en el mismo sitio.
const CLOSED_COVER: (f32, f32) = (20.0, 20.0);
const CLOSED_COVER_RADIUS: f32 = 4.0;
/// Lo que ocupa la carátula a la izquierda (10 de margen + 20 de imagen + 4 de hueco).
const CLOSED_COVER_SIDE: f32 = 34.0;
/// Lo que se deja entre lo de la izquierda y el ecualizador sin título.
const CLOSED_NO_TITLE_GAP: f32 = 6.0;
/// Dónde empieza la batería, y lo que hay de ella al texto.
const CLOSED_BATTERY_X: f32 = 12.5;
const CLOSED_BATTERY_GAP: f32 = 2.5;
/// Lo que se aparta la luna de "No molestar" con el ecualizador al lado.
const CLOSED_MOON: f32 = 17.0;
/// El ancho de siempre del notch cerrado.
pub const CLOSED_W: f32 = 150.0;

/// Lo que va en el sitio de la batería del notch cerrado: la miniatura del
/// vídeo (D161, si su ajuste la deja) o la carátula de la canción que suena.
/// Entre un vídeo y el siguiente se guarda el sitio, para que el notch no
/// encoja y crezca.
fn closed_thumb(st: &AppState) -> Option<&crate::state::MediaSession> {
    st.media.as_ref().filter(|m| {
        if m.is_video() {
            st.settings.video_thumb && (m.art.is_some() || m.video_pending)
        } else {
            st.settings.closed_cover && closed_song_active(st) && m.art.is_some() && !m.untitled
        }
    })
}

/// Si la canción del notch cerrado sigue "sonando": suena de verdad, o acaba de
/// sonar hace un momento (pausa breve, cambio de tema). Nunca un vídeo.
fn closed_song_active(st: &AppState) -> bool {
    let Some(m) = st.media.as_ref() else {
        return false;
    };
    if m.is_video() || m.untitled || m.title.trim().is_empty() {
        return false;
    }
    m.is_playing() || crate::clock::mono() < st.closed_play_until
}

/// Si el notch cerrado tiene canción que enseñar (título o carátula): solo
/// mientras suena, y solo con alguno de sus dos ajustes encendido. En modo
/// minimalista no hay nada que enseñar.
pub fn closed_song_area(st: &AppState) -> bool {
    !st.settings.minimal && (st.settings.closed_cover || st.settings.closed_music) && closed_song_active(st)
}

/// Si los ayudantes dejan sitio a la canción: vienen a ratos y no se quedan.
pub fn helpers_aside(st: &AppState) -> bool {
    st.settings.agents.show == notchi_core::settings::AgentShow::AlwaysButMusic && closed_song_active(st)
}

/// Si hay ayudantes de IA que enseñar al lado de la canción.
fn closed_helpers(st: &AppState) -> bool {
    !st.crowd.is_empty() || st.visits.showing().is_some()
}

/// Si el título se aparta mientras trabajan los ayudantes (solo queda la
/// carátula, el ecualizador y ellos).
pub fn closed_title_hidden(st: &AppState) -> bool {
    closed_song_area(st) && closed_helpers(st)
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

/// Icono decorativo elegido para el notch cerrado, si hay alguno.
fn custom_widget_icon(c: notchi_core::closed_notch::CustomIcon) -> Option<Icon> {
    use notchi_core::closed_notch::CustomIcon;
    match c {
        CustomIcon::None => None,
        CustomIcon::Sparkle => Some(Icon::Sparkle),
        CustomIcon::Coffee => Some(Icon::Coffee),
        CustomIcon::Leaf => Some(Icon::Leaf),
        CustomIcon::Shield => Some(Icon::Shield),
        CustomIcon::Terminal => Some(Icon::Terminal),
        CustomIcon::Activity => Some(Icon::Activity),
        CustomIcon::Music => Some(Icon::Music),
        CustomIcon::Calendar => Some(Icon::Calendar),
    }
}

/// Ancho adicional a la izquierda para widgets opcionales del notch cerrado.
fn closed_left_extras_w(st: &AppState) -> f32 {
    if custom_widget_icon(st.settings.closed_notch.widgets.custom_icon).is_some() {
        16.0
    } else {
        0.0
    }
}

/// Ancho adicional a la derecha (hacia dentro desde ecualizador/luna/ayudantes)
/// para widgets opcionales: notificaciones, Wi-Fi y volumen.
fn closed_right_extras_w(st: &AppState) -> f32 {
    let w = &st.settings.closed_notch.widgets;
    let mut extra = 0.0;
    if w.show_notifications {
        extra += 16.0;
        if st.notes_waiting() > 0 {
            extra += 12.0;
        }
    }
    if w.show_wifi {
        extra += 16.0;
    }
    if w.show_volume {
        extra += 16.0;
    }
    extra
}

/// Dibuja los widgets opcionales del lado derecho del notch cerrado (hacia
/// dentro desde el ecualizador, la luna y los ayudantes).
fn draw_closed_right_widgets(ui: &mut Ui, st: &AppState, body: Rect, agents_w: f32, has_bars: bool, has_dots: bool) {
    let w = &st.settings.closed_notch.widgets;
    if !w.show_notifications && !w.show_wifi && !w.show_volume {
        return;
    }
    let cy = body.center().y;
    let occupied = if has_bars && st.settings.dnd {
        19.0 + CLOSED_MOON + 10.0
    } else if has_bars || st.settings.dnd || has_dots {
        19.0 + 11.0
    } else {
        12.0
    };
    let mut cursor = body.right() - agents_w - occupied;
    if w.show_notifications {
        let n = st.notes_waiting();
        if n > 0 {
            let label = if n > 9 { "9+".to_string() } else { n.to_string() };
            let badge = Rect::new(cursor - 11.0, body.y, 13.0, body.h);
            ui.c.text(
                &label,
                badge,
                &TextStyle::new(10.0).weight(Weight::Semibold).color(palette::BLUE).center(),
            );
            cursor -= 12.0;
        }
        let color = if n > 0 { palette::BLUE } else { palette::TEXT_DIM };
        let r = Rect::from_center(Point::new(cursor - 6.0, cy), 11.5, 11.5);
        ui.c.icon(Icon::Bell, r, color);
        cursor -= 16.0;
    }
    if w.show_wifi {
        let (icon, color) = match st.online {
            Some((true, true)) => (Icon::Wifi, palette::TEXT),
            Some((true, false)) => (Icon::Wired, palette::TEXT),
            Some((false, _)) => (Icon::WifiOff, palette::TEXT_DIM),
            None => (Icon::Wifi, palette::TEXT_DIM),
        };
        let r = Rect::from_center(Point::new(cursor - 6.0, cy), 12.0, 12.0);
        ui.c.icon(icon, r, color);
        cursor -= 16.0;
    }
    if w.show_volume {
        let (icon, color) = if st.volume.muted || st.volume.level <= 0.001 {
            (Icon::VolumeMute, palette::TEXT_DIM)
        } else if st.volume.level < 0.45 {
            (Icon::VolumeLow, palette::TEXT)
        } else {
            (Icon::Volume, palette::TEXT)
        };
        let r = Rect::from_center(Point::new(cursor - 6.0, cy), 12.0, 12.0);
        ui.c.icon(icon, r, color);
    }
}

/// Lo que se reserva a cada lado del texto del notch cerrado: lo mismo en los
/// dos, para que quede en el centro.
pub fn closed_side(st: &AppState) -> f32 {
    let base_left = match closed_thumb(st) {
        Some(m) if m.is_video() => CLOSED_VIDEO_SIDE,
        Some(_) => CLOSED_COVER_SIDE,
        None => closed_battery(st).map_or(CLOSED_SIDE, |w| CLOSED_BATTERY_X + w + CLOSED_BATTERY_GAP),
    };
    let left = base_left + closed_left_extras_w(st);
    let moon = st.settings.dnd && closed_bars(st).is_some();
    let base_right = if moon { CLOSED_SIDE + CLOSED_MOON } else { CLOSED_SIDE };
    let right = base_right + closed_right_extras_w(st);
    left.max(right)
}

/// El texto del notch cerrado: lo que suena (con `closed_music`) o la hora o,
/// con `clock_date`, la fecha y la hora.
pub fn closed_label(st: &AppState) -> String {
    if let Some((title, _)) = closed_song(st) {
        return title;
    }
    if !st.settings.closed_notch.widgets.show_clock {
        return String::new();
    }
    let time = winfmt::time_short(&st.local, st.settings.time_format);
    if st.settings.clock_date {
        format!("{} · {time}", winfmt::date_long(&st.local, st.settings.date_format))
    } else {
        time
    }
}

/// Lo más que se lee de una línea de la canción en el notch cerrado.
const CLOSED_SONG_MAX: usize = 26;

/// Cuánto se sigue enseñando la canción en el notch cerrado tras una pausa
/// (o entre dos temas), para que no parpadee.
pub const CLOSED_PLAY_HOLD_S: f64 = 3.0;

/// "Título" y "artista" de lo que suena, si el notch cerrado los enseña.
fn closed_song(st: &AppState) -> Option<(String, String)> {
    if !st.settings.closed_music || !closed_song_active(st) {
        return None;
    }
    let m = st.media.as_ref().filter(|m| !m.is_video() && !m.untitled)?;
    let title = m.title.trim();
    if title.is_empty() {
        return None;
    }
    let artist = m.artist.trim();
    Some((shorten(title, CLOSED_SONG_MAX), shorten(artist, CLOSED_SONG_MAX)))
}

/// `s` en una línea, cortada por palabras y con puntos suspensivos si no cabe.
fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    if let Some(cut) = out.rfind(' ') {
        out.truncate(cut);
    }
    out.push('…');
    out
}

/// La cuenta del notch cerrado: su icono, lo que hay de él a ella, y lo que
/// hay de la hora a la cuenta con él en medio.
const COUNT_ICON: f32 = 11.0;
const COUNT_GAP: f32 = 3.0;
const COUNT_LEAD: f32 = 8.0 + COUNT_ICON + COUNT_GAP;

/// Lo que mide todo el texto del notch cerrado. Las cifras miden todas lo
/// mismo: con una cuenta en marcha no cambia a cada segundo.
pub fn closed_text_w(ui: &mut Ui, st: &AppState) -> f32 {
    if closed_title_hidden(st) {
        // El título se aparta mientras trabajan los ayudantes: no hay texto
        // que medir (ni cuenta que enseñar).
        return 0.0;
    }
    let mut w = |s: &str| {
        if s.is_empty() {
            0.0
        } else {
            ui.c.measure(s, &closed_style(), 10_000.0).0
        }
    };
    let text = match closed_song(st) {
        Some((title, artist)) => w(&title).max(w(&artist)),
        None => w(&closed_label(st)),
    };
    let count = st.closed_count().map_or(0.0, |(_, c)| {
        let cw = w(&c);
        if text == 0.0 {
            COUNT_ICON + COUNT_GAP + cw
        } else {
            COUNT_LEAD + cw
        }
    });
    text + count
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

/// El ancho del notch cerrado sin sus ayudantes. Con el título apartado no hay
/// nada en medio: la carátula y el ecualizador van juntos, sin el hueco del
/// texto.
pub fn closed_base_w(st: &AppState) -> f32 {
    let left = closed_side(st);
    if !closed_title_hidden(st) {
        return closed_width(st.closed_text_w, left);
    }
    let moon = st.settings.dnd && closed_bars(st).is_some();
    left + CLOSED_NO_TITLE_GAP + CLOSED_SIDE + if moon { CLOSED_MOON } else { 0.0 }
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
    fn a_notice_is_as_wide_as_what_it_says() {
        let w = told_width(TOLD_TEXT_X, 150.0, 0.0);
        assert_eq!(w - (TOLD_TEXT_X + 150.0), TOLD_EDGE, "el mismo aire a los dos lados");
        let w = told_width(TOLD_TEXT_X, 60.0, 30.0);
        assert_eq!(w - TOLD_RIGHT - 30.0 - (TOLD_TEXT_X + 60.0), TOLD_GAP);
        assert_eq!(told_width(TOLD_TEXT_X, 20.0, 0.0), TOLD_MIN_W);
        assert_eq!(told_width(TOLD_TEXT_X, 400.0, 30.0), crate::acting::PEEK_W);
    }

    #[test]
    fn the_microphones_button_stays_under_the_pointer() {
        let mut st = AppState::new(Default::default(), Default::default());
        st.closed_text_w = 38.0;
        let at = |w: f32, h: f32| Rect::new(500.0 - w / 2.0, 0.0, w, h);
        let rest = at(CLOSED_W, 30.0);
        assert_eq!(mic_zone(&st, rest), None, "nadie lo usa");
        st.in_use.microphone = vec!["Call".into()];
        let zone = mic_zone(&st, rest).unwrap();
        assert!(zone.w >= 24.0 && rest.bottom() - zone.y >= 24.0);
        // Ni crecer bajo el puntero ni el HUD que contesta lo mueven.
        let (w, h, _) = crate::app::HOVER_LIFT;
        assert_eq!(mic_zone(&st, at(CLOSED_W + w, 30.0 + h)), Some(zone));
        assert_eq!(mic_zone(&st, at(220.0, 36.0)), Some(zone));
        st.settings.in_use_dot = false;
        assert_eq!(mic_zone(&st, rest), None, "sin punto no hay botón");
    }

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
        play(r#"{"media":{"title":"Canción","art":"square","playing":true}}"#, &mut st);
        st.settings.closed_cover = false;
        assert_eq!(closed_side(&st), CLOSED_SIDE, "apagada, la pila");
        st.settings.closed_cover = true;
        assert_eq!(closed_side(&st), CLOSED_COVER_SIDE, "la carátula de la canción");
        // En pausa, la pila vuelve (sin margen): la carátula es solo mientras suena.
        play(r#"{"media":{"title":"Canción","art":"square"}}"#, &mut st);
        assert_eq!(closed_side(&st), CLOSED_SIDE, "en pausa, la pila");
        play(r#"{"media":{"title":"Canción","art":"square","playing":true}}"#, &mut st);
        st.settings.closed_cover = false;
        st.settings.dnd = true;
        assert_eq!(closed_side(&st), CLOSED_SIDE, "sin ecualizador, la luna va en su sitio");
        st.settings.equalizer = true;
        assert_eq!(closed_side(&st), CLOSED_SIDE + CLOSED_MOON);
        st.in_use.camera.push("Camera".into());
        assert_eq!(closed_side(&st), CLOSED_SIDE + CLOSED_MOON, "los puntos van debajo");
    }

    #[test]
    fn the_closed_notch_shows_what_plays_instead_of_the_clock() {
        let mut st = AppState::new(Default::default(), Default::default());
        let clock = closed_label(&st);
        st.settings.closed_music = true;
        let play = |json: &str, st: &mut AppState| match crate::sim::parse(json) {
            Some(crate::events::AppEvent::Media(m)) => st.media = m,
            other => panic!("{other:?}"),
        };
        play(
            r#"{"media":{"title":"Canción","artist":"Artista","art":"square","playing":true}}"#,
            &mut st,
        );
        assert_eq!(closed_label(&st), "Canción");
        assert_eq!(closed_song(&st).map(|(_, a)| a).unwrap_or_default(), "Artista");
        // En pausa vuelve la hora; con el margen de una pausa breve, sigue.
        play(r#"{"media":{"title":"Canción","artist":"Artista","art":"square"}}"#, &mut st);
        assert_eq!(closed_label(&st), clock, "en pausa, la hora");
        st.closed_play_until = crate::clock::mono() + 1.0;
        assert_eq!(closed_label(&st), "Canción", "una pausa breve no quita la canción");
        st.closed_play_until = 0.0;
        // Un vídeo no es una canción: ni título ni carátula.
        play(
            r#"{"media":{"title":"Un vídeo","video":true,"playing":true,"art":"wide"}}"#,
            &mut st,
        );
        assert_eq!(closed_label(&st), clock);
        assert!(!closed_song_area(&st));
        st.settings.closed_music = false;
        st.settings.closed_cover = true;
        play(
            r#"{"media":{"title":"Canción","artist":"Artista","art":"square","playing":true}}"#,
            &mut st,
        );
        assert!(closed_song_area(&st), "solo la carátula también es canción");
        st.settings.minimal = true;
        assert!(
            !closed_song_area(&st),
            "el minimalista no enseña nada: los ayudantes salen como siempre"
        );
        st.settings.minimal = false;
        st.settings.closed_cover = false;
        assert!(!closed_song_area(&st));
        st.settings.closed_music = true;
        play(
            r#"{"media":{"title":"Un título larguísimo que no cabe","artist":"Alguien","playing":true}}"#,
            &mut st,
        );
        let long = closed_label(&st);
        assert!(long.chars().count() <= CLOSED_SONG_MAX, "{long}");
        assert!(long.ends_with('…'), "{long}");
    }

    #[test]
    fn helpers_step_aside_for_a_song_only_when_asked_to() {
        use notchi_core::settings::AgentShow::*;
        let mut st = AppState::new(Default::default(), Default::default());
        let play = |json: &str, st: &mut AppState| match crate::sim::parse(json) {
            Some(crate::events::AppEvent::Media(m)) => st.media = m,
            other => panic!("{other:?}"),
        };
        st.settings.agents.show = AlwaysButMusic;
        assert!(st.settings.agents.show.stays() && !helpers_aside(&st), "sin canción se quedan");
        play(r#"{"media":{"title":"Canción","playing":true}}"#, &mut st);
        assert!(helpers_aside(&st));
        // También si el notch no enseña la canción.
        (st.settings.closed_cover, st.settings.closed_music) = (false, false);
        assert!(helpers_aside(&st));
        for show in [Never, Glances, Always] {
            st.settings.agents.show = show;
            assert!(!helpers_aside(&st));
        }
        st.settings.agents.show = AlwaysButMusic;
        play(r#"{"media":{"title":"Un vídeo","video":true,"playing":true}}"#, &mut st);
        assert!(!helpers_aside(&st), "un vídeo no es una canción");
    }

    #[test]
    fn helpers_only_get_room_while_the_song_plays() {
        use notchi_core::agent::Act;
        let now = crate::clock::mono();
        let mut st = AppState::new(Default::default(), Default::default());
        let play = |json: &str, st: &mut AppState| match crate::sim::parse(json) {
            Some(crate::events::AppEvent::Media(m)) => st.media = m,
            other => panic!("{other:?}"),
        };
        st.crowd.follow(&[(1u64, None, Act::Think)], true, false, now);
        assert!(!st.crowd.is_empty());
        assert_eq!(closed_agents_w(&st), 0.0, "sin canción, como siempre");
        st.settings.closed_music = true;
        play(r#"{"media":{"title":"Canción","artist":"Artista","playing":true}}"#, &mut st);
        assert_eq!(closed_agents_w(&st), CLOSED_ONE_HELPER_W + CLOSED_CROWD_GAP);
        assert!(closed_title_hidden(&st), "el título se aparta");
        st.settings.closed_cover = true;
        play(
            r#"{"media":{"title":"Canción","artist":"Artista","art":"square","playing":true}}"#,
            &mut st,
        );
        assert_eq!(
            closed_base_w(&st),
            CLOSED_COVER_SIDE + CLOSED_NO_TITLE_GAP + CLOSED_SIDE,
            "sin su hueco"
        );
        st.settings.dnd = true;
        assert_eq!(
            closed_base_w(&st),
            CLOSED_SIDE + CLOSED_MOON + CLOSED_NO_TITLE_GAP + CLOSED_SIDE + CLOSED_MOON
        );
        st.settings.dnd = false;
        // En pausa no hay canción ni hueco para los ayudantes.
        play(r#"{"media":{"title":"Canción","artist":"Artista"}}"#, &mut st);
        assert_eq!(closed_agents_w(&st), 0.0);
        assert!(!closed_title_hidden(&st));
        assert_eq!(closed_base_w(&st), closed_width(st.closed_text_w, closed_side(&st)));
        // Un vídeo no retiene a los ayudantes.
        play(r#"{"media":{"title":"Un vídeo","video":true,"playing":true}}"#, &mut st);
        assert_eq!(closed_agents_w(&st), 0.0);
    }

    #[test]
    fn a_helper_beside_the_song_takes_the_pointer_and_the_song_does_not() {
        use notchi_core::agent::Act;
        let mut st = AppState::new(Default::default(), Default::default());
        st.crowd.follow(&[(1u64, None, Act::Think)], true, false, crate::clock::mono());
        let body = Rect::new(100.0, 0.0, 180.0, 30.0);
        assert_eq!(closed_helper_x(&st, body, 270.0), None, "sin canción no hay sitio aparte");
        st.settings.closed_cover = true;
        if let Some(crate::events::AppEvent::Media(m)) =
            crate::sim::parse(r#"{"media":{"title":"Canción","artist":"Artista","art":"square","playing":true}}"#)
        {
            st.media = m;
        }
        let w = closed_agents_w(&st);
        assert_eq!(closed_helper_x(&st, body, 110.0), None, "la carátula abre el notch");
        assert_eq!(closed_helper_x(&st, body, body.right() - w - 1.0), None);
        // Donde se dibuja, en el centro de su hueco.
        let mid = body.right() - CLOSED_CROWD_GAP / 2.0 - CLOSED_ONE_HELPER_W / 2.0;
        assert!(closed_helper_x(&st, body, mid).is_some_and(|x| x.abs() <= CLOSED_CROWD_GAP / 2.0));
        assert!(closed_helper_x(&st, body, body.right()).is_some());
        assert_eq!(closed_helper_x(&st, body, body.right() + 1.0), None);
        st.settings.minimal = true;
        assert_eq!(closed_helper_x(&st, body, mid), None);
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
    fn a_shortcut_says_which_clock_it_moved() {
        let said = |d: Did| hud_value(&HudKind::Did(d));
        assert_eq!(said(Did::Timer(true)), "Temporizador en marcha", "el Pomodoro, como siempre");
        assert_eq!(said(Did::Clock(Choice::Timer, false)), "Temporizador en pausa");
        assert_eq!(said(Did::Clock(Choice::Stopwatch, true)), "Cronómetro en marcha");
        assert_eq!(said(Did::Clock(Choice::Stopwatch, false)), "Cronómetro en pausa");
    }

    #[test]
    fn volume_text() {
        use crate::state::HudKind;
        assert_eq!(hud_value(&HudKind::Volume { level: 45, muted: false }), "45");
        assert_eq!(hud_value(&HudKind::Volume { level: 45, muted: true }), "Silencio");
        assert_eq!(hud_value(&HudKind::Brightness(70)), "70");
        assert_eq!(hud_value(&HudKind::CapsLock(true)), "Bloq Mayús activado");
        assert_eq!(hud_value(&HudKind::CapsLock(false)), "Bloq Mayús desactivado");
        assert_eq!(hud_value(&HudKind::NumLock(true)), "Bloq Num activado");
        assert_eq!(hud_value(&HudKind::Airplane(false)), "Modo avión desactivado");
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
        let buds = |battery| PeekKind::Gear {
            kind: notchi_core::devices::DeviceKind::Headset,
            name: "Test Buds".into(),
            battery,
        };
        let p = of(buds(Some(80))).unwrap();
        assert_eq!((p.percent, p.limited), (Some(80), false), "el límite es del PC");
        assert!(of(buds(None)).is_none());
        assert!(of(PeekKind::Updated).is_none());
    }

    #[test]
    fn an_appointment_says_when_and_where() {
        let text = |time, title: &str, place: &str| {
            system_peek_text(&PeekKind::Appointment(notchi_core::ical::Occurrence {
                day: notchi_core::datetime::Date::from_days(20_000),
                time,
                title: title.into(),
                place: place.into(),
            }))
        };
        assert_eq!(
            text(Some(900), "Dentist", "Main street 4"),
            ("Dentist".into(), "15:00 · Main street 4".into())
        );
        assert_eq!(text(Some(545), "Call", "").1, "09:05");
        assert_eq!(text(Some(545), "", "").0, "Ocupado", "uno privado no trae nombre");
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
        let buds = PeekKind::Gear {
            kind: notchi_core::devices::DeviceKind::Headset,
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
