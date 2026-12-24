//! Los paneles que abren los botones de la fila, dentro del propio notch: la
//! red, el sonido, la batería, el calendario y los avisos. El notch crece hasta
//! lo que ocupe cada uno; volver a pulsar el botón regresa a la página.

use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, SoftRows};
use crate::shell::Uri;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use notchi_core::datetime::{add_months, month_grid, Date};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::panels::{ago, Ago, Data, Do, Kind, Note, Notes, PowerMode, Radio, Wifi};
use notchi_core::t;
use notchi_core::todo::{fmt_month, fmt_time, EntryState};

/// Del borde del notch al panel, por los lados y por arriba (bajo la fila), y
/// lo que queda debajo.
const SIDE: f32 = 22.0;
const TOP: f32 = 44.0;
const BOTTOM: f32 = 16.0;
const GAP: f32 = 10.0;
/// Una fila de una lista, y las que se ven a la vez.
const ROW: f32 = 30.0;
const MAX_NETWORKS: usize = 5;
const MAX_OUTPUTS: usize = 3;
const MAX_APPS: usize = 4;
const TILE: f32 = 50.0;
const PILL: f32 = 28.0;
const NOTE: f32 = 56.0;
const MAX_NOTES: usize = 4;
/// El calendario.
const CELL: (f32, f32) = (27.0, 23.0);
const MONTH_H: f32 = 26.0;
const WEEK_H: f32 = 16.0;
const DAY_ROW: f32 = 24.0;
const MAX_DAY: usize = 5;

/// Lo que un panel recuerda mientras está abierto.
#[derive(Debug, Default)]
pub struct PanelsUi {
    rows: SoftRows,
    more: SoftRows,
    year: i32,
    month: u8,
    day: Date,
}

impl PanelsUi {
    pub fn open_at(today: Date) -> Self {
        Self {
            year: today.year,
            month: today.month,
            day: today,
            ..Default::default()
        }
    }
}

/// Lo alto que es el notch con el panel `kind`.
pub fn height(kind: Kind, d: &Data) -> f32 {
    let rows = |n: usize, max: usize, h: f32| n.min(max) as f32 * h;
    let inside = match kind {
        Kind::Network => {
            let n = d.network.as_ref();
            let list = n.map_or(0, |n| n.list.len());
            let note = n.is_some_and(|n| n.list.is_empty() && note_for(n).is_some());
            let middle = if note { ROW } else { rows(list, MAX_NETWORKS, ROW) };
            TILE + if middle > 0.0 { GAP + middle } else { 0.0 } + GAP + PILL
        }
        Kind::Volume => {
            let s = d.sound.as_ref();
            // Con una sola salida no hay nada que elegir.
            let outs = rows(s.map_or(0, |s| choices(s.outputs.len())), MAX_OUTPUTS, ROW);
            let apps = rows(s.map_or(0, |s| s.apps.len()), MAX_APPS, ROW);
            let block = |h: f32| if h > 0.0 { GAP + h } else { 0.0 };
            ROW + block(outs) + block(apps) + GAP + PILL
        }
        Kind::Battery => {
            let p = d.power.unwrap_or_default();
            let bright = if p.brightness.is_some() { GAP + ROW } else { 0.0 };
            let mode = if p.mode.is_some() { GAP + PILL + 4.0 } else { 0.0 };
            48.0 + bright + mode + GAP + PILL
        }
        Kind::Calendar => MONTH_H + WEEK_H + 6.0 * CELL.1,
        Kind::Notifications => match &d.notes {
            Some(Notes::List(l)) if !l.is_empty() => PILL + 6.0 + rows(l.len(), MAX_NOTES, NOTE),
            Some(Notes::NoAccess) => PILL + 6.0 + 2.0 * PILL + 6.0,
            _ => PILL + 6.0 + NOTE,
        },
    };
    TOP + inside + BOTTOM
}

fn choices(n: usize) -> usize {
    if n > 1 {
        n
    } else {
        0
    }
}

/// Dibuja el panel `kind` (la fila de arriba, aparte) y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, kind: Kind) {
    let area = Rect::new(body.x + SIDE, body.y + TOP, body.w - 2.0 * SIDE, body.h - TOP - BOTTOM);
    match kind {
        Kind::Network => network(ui, st, area),
        Kind::Volume => sound(ui, st, area),
        Kind::Battery => battery(ui, st, area),
        Kind::Calendar => calendar(ui, st, area),
        Kind::Notifications => notes(ui, st, area),
    }
}

fn line(size: f32) -> TextStyle {
    TextStyle::new(size)
}

fn strong(size: f32) -> TextStyle {
    TextStyle::new(size).weight(Weight::Semibold)
}

/// El botón de abajo a la derecha: la página de Windows de cada cosa.
fn windows_page(ui: &mut Ui, st: &mut AppState, area: Rect, label: &str, page: Uri) {
    let w = ui.pill_width(label, false, true);
    let r = Rect::new(area.right() - w, area.bottom() - PILL, w, PILL);
    if ui.pill(wid("panel.windows"), r, label, None, PillStyle::Utility).clicked {
        st.cmd(Command::OpenUri(page));
    }
}

/// Un deslizador con su icono y su porcentaje; devuelve el nivel que se pide.
fn slider(ui: &mut Ui, id: u64, r: Rect, level: f32, color: Color) -> Option<f32> {
    let pct_w = 40.0;
    let bar = Rect::new(r.x, r.center().y - 2.5, r.w - pct_w - 8.0, 5.0);
    let s = ui.progress_bar(id, bar, level, color, true);
    let shown = s.held.or(s.released).unwrap_or(level);
    // El tirador, mientras el puntero anda por la barra.
    if s.held.is_some() || ui.hovered(bar.inset(-4.0, -6.0)) {
        ui.c.fill_circle(
            Point::new(bar.x + bar.w * shown.clamp(0.0, 1.0), bar.center().y),
            6.0,
            palette::ON_ACCENT,
        );
    }
    let text = notchi_core::i18n::percent((shown * 100.0).round().clamp(0.0, 100.0) as u8);
    let pr = Rect::new(r.right() - pct_w, r.y, pct_w, r.h);
    ui.c.text(&text, pr, &line(12.0).color(palette::TEXT_DIM).tabular().right());
    s.held.or(s.released).filter(|v| (v - level).abs() > 0.004)
}

// ------------------------------------------------------------------ red

/// Lo que se dice en lugar de la lista.
fn note_for(n: &notchi_core::panels::Network) -> Option<&'static str> {
    match n.wifi {
        Some(Radio::On) if n.hidden => Some(t!(
            "Windows solo enseña las redes con la ubicación activada",
            "Windows only shows the networks with location turned on"
        )),
        Some(Radio::On) => Some(t!("Buscando redes…", "Looking for networks…")),
        _ => None,
    }
}

fn network(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let n = st.panels.network.clone().unwrap_or_default();
    let on_wifi = n.list.iter().find(|w| w.connected).map(|w| w.name.clone());
    let online = matches!(st.online, Some((true, _)));
    let state = |r: Option<Radio>| match r {
        Some(Radio::On) => t!("Activado", "On"),
        Some(Radio::Off) => t!("Desactivado", "Off"),
        Some(Radio::Locked) => t!("Bloqueado por el equipo", "Blocked by the device"),
        None => "",
    };
    let wifi_text = match (n.wifi, on_wifi) {
        (Some(Radio::On), Some(name)) => name,
        (Some(Radio::On), None) if !n.hidden => t!("Sin conectar", "Not connected").to_string(),
        (r, _) => state(r).to_string(),
    };
    let half = (area.w - 8.0) / 2.0;
    let mut x = area.x;
    let tiles = [
        (n.wifi, Icon::Wifi, "Wi-Fi", wifi_text, palette::BLUE, Do::Wifi as fn(bool) -> Do),
        (
            n.bluetooth,
            Icon::Bluetooth,
            "Bluetooth",
            state(n.bluetooth).to_string(),
            palette::TASK_VIOLET,
            Do::Bluetooth,
        ),
    ];
    for (i, (radio, icon, title, text, color, ask)) in tiles.into_iter().enumerate() {
        let Some(radio) = radio else { continue };
        let r = Rect::new(x, area.y, half, TILE);
        x += half + 8.0;
        if tile(ui, i as u64, r, icon, title, &text, radio, color) {
            st.cmd(Command::Panel(ask(radio != Radio::On)));
        }
    }
    // Un sobremesa con cable, sin radios.
    if n.wifi.is_none() && n.bluetooth.is_none() && st.panels.network.is_some() {
        let r = Rect::new(area.x, area.y, area.w, TILE);
        let text = if online {
            t!("Conectado por cable", "Connected by cable")
        } else {
            t!("Sin Internet", "No internet")
        };
        ui.c.fill_rrect(r, 14.0, palette::SURFACE);
        ui.c.text(text, r, &strong(13.0).center());
    }

    let list = Rect::new(area.x, area.y + TILE + GAP, area.w, area.h - TILE - 2.0 * GAP - PILL);
    if n.list.is_empty() {
        if let Some(text) = note_for(&n) {
            ui.c.text(text, list, &line(12.0).color(palette::TEXT_DIM));
        }
    } else {
        network_list(ui, st, &n.list, list);
    }
    windows_page(ui, st, area, t!("Ajustes de red", "Network settings"), Uri::Network);
}

/// Una radio con su interruptor; devuelve si se pulsó.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut Ui, n: u64, r: Rect, icon: Icon, title: &str, text: &str, radio: Radio, color: Color) -> bool {
    let on = radio == Radio::On;
    let locked = radio == Radio::Locked;
    let hover = !locked && ui.hovered(r);
    ui.c.fill_rrect(r, 14.0, if hover { Color::white(0.11) } else { palette::SURFACE });
    let clicked = !locked && ui.button(wid_n("panel.tile", n), r).clicked;
    let c = Point::new(r.x + 25.0, r.center().y);
    ui.c.fill_circle(c, 15.0, if on { color } else { palette::TRACK });
    let ink = if on { palette::ON_ACCENT } else { palette::TEXT_DIM };
    ui.c.icon(icon, Rect::from_center(c, 16.0, 16.0), ink);
    let tw = r.w - 48.0 - 48.0;
    ui.c.text(title, Rect::new(r.x + 48.0, c.y - 16.0, tw, 16.0), &strong(12.5));
    let dim = line(11.0).color(palette::TEXT_DIM);
    ui.c.text(text, Rect::new(r.x + 48.0, c.y + 1.0, tw, 15.0), &dim);
    if locked {
        return false;
    }
    let sw = Rect::new(r.right() - 44.0, c.y - 9.5, 34.0, 19.0);
    let switched = ui.switch(wid_n("panel.switch", n), sw, on, color);
    clicked || switched
}

fn network_list(ui: &mut Ui, st: &mut AppState, all: &[Wifi], r: Rect) {
    let edges = even(all.len(), ROW);
    let ids: Vec<u64> = all.iter().map(|w| wid(&w.name)).collect();
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    rows.arrange(&ids, &edges, ui.now);
    let view = rows.begin(ui, r, ROW, &edges, |i| !all[i].connected);
    for (i, w) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let resp = ui.button(wid_n("panel.wifi", ids[i]), look.seen(look.r));
        let cy = look.r.center().y;
        bars(ui, Point::new(look.r.x + 8.0, cy + 6.0), w.bars(), look.alpha);
        let right = 104.0;
        let name = Rect::new(look.r.x + 34.0, look.r.y, look.r.w - 34.0 - right - 8.0, ROW);
        look.text(ui, name, |ui, r| {
            let s = if w.connected { strong(13.0) } else { line(13.0) };
            ui.c.text(&w.name, r, &s.color(palette::TEXT.mul_alpha(look.alpha)));
        });
        let joining = st.panels.joining(&w.name, ui.now);
        let (text, color) = match w {
            w if w.connected => (t!("Conectada", "Connected"), palette::GREEN),
            _ if joining => (t!("Conectando…", "Connecting…"), palette::TEXT),
            w if w.saved => (t!("Guardada", "Saved"), palette::TEXT_DIM),
            w if !w.secured => (t!("Abierta", "Open"), palette::TEXT_DIM),
            _ => (t!("Con contraseña", "Password"), palette::TEXT_FAINT),
        };
        let tr = Rect::new(look.r.right() - right - 8.0, look.r.y, right, ROW);
        ui.c.text(text, tr, &line(11.5).color(color.mul_alpha(look.alpha)).right());
        if resp.clicked && !w.connected && !joining {
            // La contraseña la pide Windows, nunca el notch.
            st.cmd(if w.joins() {
                Command::Panel(Do::Join(w.name.clone()))
            } else {
                Command::OpenUri(Uri::Networks)
            });
        }
    }
    view.end(ui);
    st.ui.panels.rows = rows;
}

/// La señal: cuatro barras desde `at` (abajo a la izquierda).
fn bars(ui: &mut Ui, at: Point, lit: u8, alpha: f32) {
    for i in 0..4u8 {
        let h = 4.0 + 2.7 * i as f32;
        let a = if i < lit { 0.92 } else { 0.22 };
        let r = Rect::new(at.x + 4.2 * i as f32, at.y - h, 2.8, h);
        ui.c.fill_rrect(r, 1.4, Color::white(a * alpha));
    }
}

// ------------------------------------------------------------------ sonido

/// Un color por programa, siempre en el mismo orden.
const COLORS: [Color; 5] = [
    palette::TASK_CORAL,
    palette::TASK_MINT,
    palette::TASK_VIOLET,
    palette::TASK_SUN,
    palette::TASK_SKY,
];

fn sound(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let v = st.volume;
    let quiet = v.muted || v.level <= 0.0;
    let icon = if quiet {
        Icon::VolumeMute
    } else if v.level < 0.5 {
        Icon::VolumeLow
    } else {
        Icon::Volume
    };
    let b = Rect::from_center(Point::new(area.x + 13.0, area.y + ROW / 2.0), 28.0, 28.0);
    if ui.icon_button(wid("panel.mute"), b, icon, palette::TEXT, 17.0).clicked && v.known {
        st.cmd(Command::SetMute(!v.muted));
    }
    let bar = Rect::new(area.x + 40.0, area.y, area.w - 40.0, ROW);
    let color = if v.muted { palette::TEXT_FAINT } else { palette::WATER };
    if let Some(level) = slider(ui, wid("panel.volume"), bar, v.level, color).filter(|_| v.known) {
        st.cmd(Command::SetVolume(level));
    }

    let Some(s) = st.panels.sound.clone() else { return };
    let mut y = area.y + ROW;
    let n = choices(s.outputs.len());
    if n > 0 {
        let r = Rect::new(area.x, y + GAP, area.w, n.min(MAX_OUTPUTS) as f32 * ROW);
        y = r.bottom();
        let edges = even(n, ROW);
        let mut rows = std::mem::take(&mut st.ui.panels.rows);
        let view = rows.begin(ui, r, ROW, &edges, |i| !s.outputs[i].current);
        for (i, o) in s.outputs.iter().enumerate() {
            let Some(look) = view.row(i) else { continue };
            let resp = ui.button(wid_n("panel.output", i as u64), look.seen(look.r));
            let c = Point::new(look.r.x + 13.0, look.r.center().y);
            let on = Color::lerp(palette::TEXT_FAINT, palette::WATER, if o.current { 1.0 } else { 0.0 });
            let icon = if o.current { Icon::CheckCircle } else { Icon::Circle };
            ui.c.icon(icon, Rect::from_center(c, 16.0, 16.0), on.mul_alpha(look.alpha));
            let name = Rect::new(look.r.x + 34.0, look.r.y, look.r.w - 42.0, ROW);
            look.text(ui, name, |ui, r| {
                let s = if o.current { strong(12.5) } else { line(12.5) };
                ui.c.text(&o.name, r, &s.color(palette::TEXT.mul_alpha(look.alpha)));
            });
            if resp.clicked && !o.current {
                st.cmd(Command::Panel(Do::Output(o.id.clone())));
            }
        }
        view.end(ui);
        st.ui.panels.rows = rows;
    }
    if !s.apps.is_empty() {
        let top = Point::new(area.x, y + GAP / 2.0);
        ui.c.line(top, Point::new(area.right(), top.y), Color::white(0.08), 1.0);
        let r = Rect::new(area.x, y + GAP, area.w, s.apps.len().min(MAX_APPS) as f32 * ROW);
        let edges = even(s.apps.len(), ROW);
        let mut rows = std::mem::take(&mut st.ui.panels.more);
        let view = rows.begin(ui, r, ROW, &edges, |_| false);
        for (i, a) in s.apps.iter().enumerate() {
            let Some(look) = view.row(i) else { continue };
            let color = COLORS[i % COLORS.len()];
            let c = Point::new(look.r.x + 13.0, look.r.center().y);
            ui.c.fill_circle(c, 4.0, color.mul_alpha(look.shown));
            let name = Rect::new(look.r.x + 34.0, look.r.y, 112.0, ROW);
            ui.c.text(&a.name, name, &line(12.5).color(palette::TEXT.mul_alpha(look.shown)));
            let bar = Rect::new(name.right() + 10.0, look.r.y, look.r.right() - name.right() - 10.0, ROW);
            // A medias fuera de la lista no se arrastra.
            if look.shown < 0.6 {
                continue;
            }
            let level = if a.muted { 0.0 } else { a.level };
            if let Some(l) = slider(ui, wid_n("panel.app", wid(&a.name)), bar, level, color) {
                st.cmd(Command::Panel(Do::AppVolume(a.name.clone(), l)));
            }
        }
        view.end(ui);
        st.ui.panels.more = rows;
    }
    windows_page(ui, st, area, t!("Ajustes de sonido", "Sound settings"), Uri::Sound);
}

// ------------------------------------------------------------------ batería

fn battery(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let p = st.panels.power.unwrap_or_default();
    let pc = st.power;
    let pct = pc.percent.unwrap_or(0);
    let text = notchi_core::i18n::percent(pct);
    let big = strong(26.0).tabular();
    let w = ui.c.measure(&text, &big, 140.0).0;
    ui.c.text(&text, Rect::new(area.x, area.y - 4.0, w + 4.0, 34.0), &big);
    let state = if pc.charging {
        t!("Cargando", "Charging").to_string()
    } else if pc.ac_online && pc.limited {
        t!("Enchufado, con el límite de carga", "Plugged in, held by the charge limit").to_string()
    } else if pc.ac_online {
        t!("Enchufado", "Plugged in").to_string()
    } else {
        match p.left_s.map(|s| (s / 3600, s % 3600 / 60)) {
            Some((0, m)) => notchi_core::tf!("Quedan unos {} min", "About {} min left", m),
            Some((h, m)) => notchi_core::tf!("Quedan unas {} h y {} min", "About {} h {} min left", h, m),
            None => t!("Con batería", "On battery").to_string(),
        }
    };
    let sr = Rect::new(area.x + w + 14.0, area.y + 2.0, area.w - w - 14.0, 26.0);
    ui.c.text(&state, sr, &line(12.5).color(palette::TEXT_DIM).right());
    let color = match pct {
        _ if pc.charging || pc.ac_online => palette::GREEN,
        0..=10 => palette::RED,
        11..=20 => palette::ORANGE,
        _ => palette::GREEN,
    };
    let bar = Rect::new(area.x, area.y + 37.0, area.w, 6.0);
    let _ = ui.progress_bar(wid("panel.battery"), bar, pct as f32 / 100.0, color, false);

    let mut y = area.y + 48.0;
    if let Some(b) = p.brightness {
        let r = Rect::new(area.x, y + GAP, area.w, ROW);
        y = r.bottom();
        let c = Point::new(r.x + 10.0, r.center().y);
        ui.c.icon(Icon::Sun, Rect::from_center(c, 17.0, 17.0), palette::TEXT);
        let bar = Rect::new(r.x + 34.0, r.y, r.w - 34.0, r.h);
        if let Some(l) = slider(ui, wid("panel.brightness"), bar, b as f32 / 100.0, palette::YELLOW) {
            // A oscuras del todo no se podría volver a encontrar el deslizador.
            st.cmd(Command::Panel(Do::Brightness((l * 100.0).round().clamp(1.0, 100.0) as u8)));
        }
    }
    if let Some(mode) = p.mode {
        let all = [
            (PowerMode::Saver, t!("Eficiente", "Efficient"), Icon::Leaf),
            (PowerMode::Balanced, t!("Equilibrado", "Balanced"), Icon::Battery),
            (PowerMode::Fast, t!("Rendimiento", "Performance"), Icon::Bolt),
        ];
        let w = (area.w - 12.0) / 3.0;
        for (i, (m, label, icon)) in all.into_iter().enumerate() {
            let r = Rect::new(area.x + i as f32 * (w + 6.0), y + GAP, w, PILL + 4.0);
            let style = if m == mode {
                PillStyle::Primary(palette::GREEN)
            } else {
                PillStyle::Utility
            };
            if ui.pill(wid_n("panel.mode", i as u64), r, label, Some(icon), style).clicked && m != mode {
                st.cmd(Command::Panel(Do::Mode(m)));
            }
        }
    }
    windows_page(ui, st, area, t!("Ajustes de energía", "Power settings"), Uri::Power);
}

// ------------------------------------------------------------------ calendario

fn calendar(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let today = Date::of(&st.local);
    let grid_w = 7.0 * CELL.0;
    let p = &mut st.ui.panels;
    ui.c.text(
        &fmt_month(p.year, p.month),
        Rect::new(area.x + 6.0, area.y, grid_w - 52.0, 22.0),
        &strong(13.0),
    );
    for (i, (icon, step)) in [(Icon::ChevronLeft, -1), (Icon::ChevronRight, 1)].into_iter().enumerate() {
        let r = Rect::new(area.x + grid_w - 46.0 + 23.0 * i as f32, area.y, 22.0, 22.0);
        if ui
            .icon_button(wid_n("panel.month", i as u64), r, icon, palette::TEXT_DIM, 13.0)
            .clicked
        {
            (p.year, p.month) = add_months(p.year, p.month, step);
        }
    }
    let dim = line(9.5).color(palette::TEXT_DIM).center();
    for (i, name) in super::planner::WEEKDAYS.iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * CELL.0, area.y + MONTH_H, CELL.0, WEEK_H - 2.0);
        ui.c.text(name, r, &dim);
    }
    let days = month_grid(p.year, p.month);
    let todo = &st.store.todo;
    let marks = todo.marks(days[0], days.len(), today);
    let mut picked = None;
    for (i, (&day, mark)) in days.iter().zip(&marks).enumerate() {
        let at = Point::new(
            area.x + (i % 7) as f32 * CELL.0,
            area.y + MONTH_H + WEEK_H + (i / 7) as f32 * CELL.1,
        );
        let r = Rect::new(at.x, at.y, CELL.0, CELL.1);
        let resp = ui.button(wid_n("panel.day", i as u64), r);
        let disc = Rect::from_center(r.center(), 22.0, 22.0);
        let (bg, ink) = match day {
            d if d == today => (palette::FOCUS, palette::ON_ACCENT),
            d if d == p.day => (Color::white(0.18), palette::TEXT),
            d if d.month != p.month => (Color::white(0.0), palette::DISABLED),
            _ => (Color::white(0.0), palette::TEXT),
        };
        let bg = if resp.hovered && bg.a == 0.0 { palette::SURFACE_HOVER } else { bg };
        ui.c.fill_rrect(disc, 11.0, bg);
        // El elegido, si es hoy, se ve por su borde.
        if day == p.day && day == today {
            ui.c.stroke_circle(r.center(), 11.0, Color::white(0.7), 1.0);
        }
        ui.c.text(&day.day.to_string(), r, &line(11.5).color(ink).center().tabular());
        if let Some(c) = mark.dot.filter(|_| day != today) {
            ui.c.fill_circle(Point::new(r.center().x, r.bottom() - 2.5), 1.6, c.color());
        }
        if resp.clicked {
            picked = Some(day);
        }
    }
    if let Some(day) = picked {
        p.day = day;
        (p.year, p.month) = (day.year, day.month);
        p.rows.reset();
    }

    let x = area.x + grid_w + 18.0;
    ui.c.line(
        Point::new(x - 9.0, area.y + 2.0),
        Point::new(x - 9.0, area.bottom()),
        Color::white(0.08),
        1.0,
    );
    let side = Rect::new(x, area.y, area.right() - x, area.h);
    day_list(ui, st, side, today);
}

/// Las tareas del día elegido, y el camino al planificador.
fn day_list(ui: &mut Ui, st: &mut AppState, r: Rect, today: Date) {
    let day = st.ui.panels.day;
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    let head = notchi_core::todo::fmt_day(day, today);
    ui.c.text(&head, Rect::new(r.x, r.y, r.w, 22.0), &strong(13.0));
    let list = Rect::new(r.x, r.y + MONTH_H, r.w, MAX_DAY as f32 * DAY_ROW);
    let all = st.store.todo.day_view(day, today);
    let mut open = None;
    if all.is_empty() {
        ui.c.text(
            t!("Nada este día", "Nothing on this day"),
            Rect::new(list.x, list.y, list.w, DAY_ROW),
            &line(12.0).color(palette::TEXT_DIM),
        );
    }
    let edges = even(all.len(), DAY_ROW);
    let view = rows.begin(ui, list, DAY_ROW, &edges, |_| true);
    for (i, e) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let notchi_core::todo::EntrySource::Task(id) = e.source;
        if ui.button(wid_n("panel.task", id), look.seen(look.r)).clicked {
            open = Some(id);
        }
        let done = e.state == EntryState::Done;
        let a = look.alpha * if done { 0.5 } else { 1.0 };
        let c = Point::new(look.r.x + 4.0, look.r.center().y);
        ui.c.fill_circle(c, 3.0, e.color.color().mul_alpha(a));
        let time = e.time.map(fmt_time);
        let tw = if time.is_some() { 44.0 } else { 0.0 };
        let name = Rect::new(look.r.x + 14.0, look.r.y, look.r.w - 14.0 - tw, DAY_ROW);
        look.text(ui, name, |ui, r| {
            ui.c.text(e.title, r, &line(12.5).color(palette::TEXT.mul_alpha(a)));
        });
        if let Some(time) = time {
            let tr = Rect::new(look.r.right() - tw, look.r.y, tw, DAY_ROW);
            ui.c.text(&time, tr, &line(11.0).color(palette::TEXT_DIM.mul_alpha(a)).tabular().right());
        }
    }
    view.end(ui);
    st.ui.panels.rows = rows;
    // Con la página To-do apagada tampoco hay planificador.
    if !st.settings.pages.todo {
        return;
    }
    if let Some(id) = open {
        st.cmd(Command::OpenPlanner(Some(id)));
    }
    let label = t!("Planificador", "Planner");
    let w = ui.pill_width(label, false, true);
    let pill = Rect::new(r.right() - w, r.bottom() - PILL, w, PILL);
    if ui.pill(wid("panel.planner"), pill, label, None, PillStyle::Neutral).clicked {
        st.cmd(Command::PlanDay(day));
    }
}

// ------------------------------------------------------------------ avisos

fn notes(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let title = Rect::new(area.x + 4.0, area.y, 200.0, PILL);
    ui.c.text(t!("Avisos", "Notifications"), title, &strong(13.0));
    let below = Rect::new(area.x, area.y + PILL + 6.0, area.w, area.h - PILL - 6.0);
    let all = match st.panels.notes.clone() {
        None => return,
        Some(Notes::NoAccess) => {
            let text = t!(
                "Windows no deja que las apps lean los avisos",
                "Windows does not let apps read notifications"
            );
            let r = Rect::new(below.x, below.y, below.w, PILL);
            ui.c.text(text, r, &line(12.0).color(palette::TEXT_DIM).center());
            let label = t!("Permitirlo en Windows", "Allow it in Windows");
            let w = ui.pill_width(label, false, true);
            let r = Rect::new(below.center().x - w / 2.0, r.bottom() + 6.0, w, PILL);
            if ui.pill(wid("panel.allow"), r, label, None, PillStyle::Neutral).clicked {
                st.cmd(Command::OpenUri(Uri::NotificationAccess));
            }
            return;
        }
        Some(Notes::List(l)) => l,
    };
    if all.is_empty() {
        let c = below.center();
        ui.c.icon(
            Icon::Bell,
            Rect::from_center(Point::new(c.x, c.y - 11.0), 18.0, 18.0),
            palette::TEXT_FAINT,
        );
        let r = Rect::new(below.x, c.y + 2.0, below.w, 18.0);
        ui.c.text(t!("Nada nuevo", "Nothing new"), r, &line(12.0).color(palette::TEXT_DIM).center());
        return;
    }
    let label = t!("Quitar todos", "Clear all");
    let w = ui.pill_width(label, false, true);
    let r = Rect::new(area.right() - w, area.y, w, PILL);
    if ui.pill(wid("panel.clear"), r, label, None, PillStyle::Utility).clicked {
        st.cmd(Command::Panel(Do::Dismiss(all.iter().map(|n| n.id).collect())));
    }

    let ids: Vec<u64> = all.iter().map(|n| n.id as u64).collect();
    let edges = even(all.len(), NOTE);
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    rows.arrange(&ids, &edges, ui.now);
    let now = st.wall as i64;
    let apps: Vec<&str> = all.iter().map(|n| n.app.as_str()).collect();
    let colors = app_colors(&apps);
    let view = rows.begin(ui, below, NOTE, &edges, |_| true);
    for (i, n) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        note_row(ui, st, n, colors[i], &look, now);
    }
    view.end(ui);
    st.ui.panels.rows = rows;
}

fn note_row(ui: &mut Ui, st: &mut AppState, n: &Note, color: Color, look: &crate::rows::RowLook, now: i64) {
    let r = look.r;
    let hover = ui.hovered(look.seen(r));
    let open = ui.button(wid_n("panel.note", n.id as u64), look.seen(r)).clicked;
    // La inicial de la app.
    let c = Point::new(r.x + 21.0, r.center().y);
    ui.c.fill_circle(c, 14.0, color.mul_alpha(0.22 * look.shown));
    let first: String = n.app.chars().next().into_iter().flat_map(char::to_uppercase).collect();
    let disc = Rect::from_center(c, 28.0, 28.0);
    ui.c.text(&first, disc, &strong(13.0).color(color.mul_alpha(look.shown)).center());

    let right = 62.0;
    let x = r.x + 44.0;
    let w = r.w - 44.0 - 10.0;
    let lines = if n.body.is_empty() { 2.0 } else { 3.0 };
    let top = r.center().y - lines * 7.5;
    let dim = line(10.5).color(palette::TEXT_DIM.mul_alpha(look.alpha));
    ui.c.text(&n.app, Rect::new(x, top, w - right, 14.0), &dim);
    let text = Rect::new(x, top + 14.5, w, 16.0);
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    look.text(ui, text, |ui, r| {
        ui.c.text(title, r, &strong(12.5).color(palette::TEXT.mul_alpha(look.alpha)));
    });
    if !n.body.is_empty() {
        let s = line(11.5).color(palette::TEXT.mul_alpha(0.72 * look.alpha));
        ui.c.text(&n.body, Rect::new(x, top + 30.5, w, 15.0), &s);
    }
    let corner = Rect::new(r.right() - 26.0, top - 3.0, 20.0, 20.0);
    if hover {
        if ui
            .icon_button(
                wid_n("panel.note.x", n.id as u64),
                look.seen(corner),
                Icon::Close,
                palette::TEXT_DIM,
                10.0,
            )
            .clicked
        {
            st.cmd(Command::Panel(Do::Dismiss(vec![n.id])));
            return;
        }
    } else if let Some(when) = ago(n.at, now).map(ago_text) {
        let tr = Rect::new(r.right() - 10.0 - right, top, right, 14.0);
        ui.c.text(&when, tr, &dim.right().tabular());
    }
    if open {
        st.cmd(Command::OpenNote {
            id: n.id,
            app: n.app_id.clone(),
        });
    }
}

/// Un color por app: vecinas distintas no llevan el mismo mientras haya otro.
fn app_colors(apps: &[&str]) -> Vec<Color> {
    let mut seen: Vec<&str> = Vec::new();
    apps.iter()
        .map(|a| {
            let at = seen.iter().position(|s| s == a).unwrap_or_else(|| {
                seen.push(a);
                seen.len() - 1
            });
            COLORS[at % COLORS.len()]
        })
        .collect()
}

fn ago_text(a: Ago) -> String {
    match a {
        Ago::Now => t!("ahora", "now").into(),
        Ago::Minutes(m) => notchi_core::tf!("{} min", "{} min", m),
        Ago::Hours(h) => notchi_core::tf!("{} h", "{} h", h),
        Ago::Days(d) => notchi_core::tf!("{} d", "{} d", d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::panels::{Network, News, Output, Playing, Power, Sound};

    fn wifi(i: usize) -> Wifi {
        Wifi {
            name: format!("Net {i}"),
            ..Default::default()
        }
    }

    fn data(networks: usize, outputs: usize, apps: usize, notes: usize) -> Data {
        let mut d = Data::default();
        d.take(News::Network(Network {
            wifi: Some(Radio::On),
            bluetooth: Some(Radio::On),
            list: (0..networks).map(wifi).collect(),
            hidden: false,
        }));
        d.take(News::Sound(Sound {
            outputs: (0..outputs).map(|_| Output::default()).collect(),
            apps: (0..apps).map(|_| Playing::default()).collect(),
        }));
        d.take(News::Power(Power {
            mode: Some(PowerMode::Balanced),
            left_s: None,
            brightness: Some(50),
        }));
        d.take(News::Notes(Notes::List((0..notes).map(|_| Note::default()).collect())));
        d
    }

    const ALL: [Kind; 5] = [Kind::Network, Kind::Volume, Kind::Battery, Kind::Calendar, Kind::Notifications];

    #[test]
    fn every_panel_fits_where_the_planner_fits() {
        for d in [Data::default(), data(0, 0, 0, 0), data(40, 9, 30, 200)] {
            for k in ALL {
                let h = height(k, &d);
                assert!((110.0..=360.0).contains(&h), "{k:?}: {h}");
            }
        }
    }

    #[test]
    fn each_app_has_its_own_color() {
        let c = app_colors(&["Mail", "Chat", "Mail", "Store"]);
        assert!(c[0] == c[2] && c[0] != c[1] && c[1] != c[3] && c[0] != c[3]);
    }

    #[test]
    fn a_list_grows_the_notch_until_it_scrolls() {
        let h = |n| height(Kind::Network, &data(n, 0, 0, 0));
        assert_eq!(h(3) - h(2), ROW);
        assert_eq!(h(MAX_NETWORKS), h(MAX_NETWORKS + 10));
        // Una sola salida no es una elección.
        assert_eq!(height(Kind::Volume, &data(0, 1, 2, 0)), height(Kind::Volume, &data(0, 0, 2, 0)));
        assert!(height(Kind::Volume, &data(0, 2, 2, 0)) > height(Kind::Volume, &data(0, 1, 2, 0)));
        assert_eq!(
            height(Kind::Notifications, &data(0, 0, 0, 4)),
            height(Kind::Notifications, &data(0, 0, 0, 90))
        );
    }
}
