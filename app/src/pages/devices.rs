//! La página Dispositivos (spec de dispositivos, 6.2): cada uno con su icono,
//! su nombre y su batería, de menos a más, y al final los que no la dicen, con
//! cómo están conectados. Bajo la batería, si duerme o lo que le queda. En casillas o en una lista; un clic
//! en uno enseña lo demás que se sabe de él y lo que se puede hacer.

use crate::battery;
use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_in, PillStyle, Ui};
use notchi_core::devices::drain::round_hours;
use notchi_core::devices::{Device, Parts, Source, Via};
use notchi_core::fade::Fade;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::settings::{BatteryStyle, DeviceView};
use notchi_core::{t, tf};

const EMPTY: Text = Text::new("No hay dispositivos conectados", "No devices connected");
const OFF: Text = Text::new(
    "Active la lectura de la batería en Configuración > Páginas > Dispositivos",
    "Turn on battery reading in Settings > Pages > Devices",
);

/// La parte de la página que ocupan, entre las flechas de los lados.
pub(super) const AREA: (f32, f32, f32, f32) = (32.0, 41.0, 356.0, 76.0);
const GAP: f32 = 8.0;
/// Hasta estos, cada uno en su casilla; con más, en dos columnas.
const TILES: usize = 4;
const TILE_MAX_W: f32 = 132.0;
pub(super) const TILE_R: f32 = 14.0;
/// Las filas de una columna: seis dispositivos en dos.
const ROWS: usize = 3;
pub(super) const ROW_R: f32 = 8.0;
/// Lo que tarda en pasar de uno a todos, y lo que se desliza.
pub(super) const TURN_S: f64 = 0.18;
pub(super) const TURN_X: f32 = 12.0;
const ASLEEP: f32 = 0.45;
/// La casilla de añadir, más estrecha que las demás; con esto casillas ya no
/// cabe, y queda un más en la esquina.
const ADD_W: f32 = 76.0;
const ADD_MOST: usize = 3;
/// La que hay cuando no hay ningún dispositivo.
const ADD_ALONE: (f32, f32) = (176.0, 76.0);

/// Lo que la página recuerda entre fotogramas.
#[derive(Clone, Debug)]
pub struct DevicesUi {
    /// El que se mira de cerca. Entero, porque al soltarlo se va del libro.
    open: Option<Open>,
    turn: Fade,
    nearby: super::nearby::NearbyUi,
}

/// Lo que hay en lugar de todos.
#[derive(Clone, Debug)]
enum Open {
    One(Device),
    /// Buscar uno nuevo.
    Nearby,
}

impl Default for DevicesUi {
    fn default() -> Self {
        Self {
            open: None,
            turn: Fade::still(0.0),
            nearby: Default::default(),
        }
    }
}

impl DevicesUi {
    /// Otra vez todos, sin deslizarse: el notch se acaba de abrir.
    pub fn back(&mut self) {
        *self = Self::default();
    }

    /// Se está buscando uno nuevo.
    pub fn finding(&self) -> bool {
        matches!(self.open, Some(Open::Nearby)) && self.turn.at(f64::MAX) > 0.0
    }
}

/// "visto hace un momento", "visto hace 12 min" o "visto hace 2 h"
/// ("seen just now", "seen 12 min ago", "seen 2 h ago").
pub fn ago_text(seen_s: f64, now_s: f64) -> String {
    let s = (now_s - seen_s).max(0.0);
    if s < 60.0 {
        t!("visto hace un momento", "seen just now").into()
    } else if s < 3600.0 {
        let m = (s / 60.0) as u64;
        tf!("visto hace {} min", "seen {} min ago", m)
    } else {
        let h = (s / 3600.0) as u64;
        tf!("visto hace {} h", "seen {} h ago", h)
    }
}

/// Por dónde llega, si se sabe.
pub fn via_text(d: &Device) -> Option<&'static str> {
    match (d.link.via, d.source) {
        (Some(Via::Receiver), _) => Some(t!("Receptor inalámbrico", "Wireless receiver")),
        (Some(Via::Cable), _) => Some(t!("Por cable", "On its cable")),
        (Some(Via::Usb), _) => Some("USB"),
        (Some(Via::Bluetooth), _) | (None, Source::Bluetooth) => Some("Bluetooth"),
        (None, Source::Gamepad) => Some("Xbox"),
        (None, _) => None,
    }
}

/// Lo mismo, donde no cabe más que una palabra.
fn via_short(d: &Device) -> Option<&'static str> {
    match d.link.via {
        Some(Via::Receiver) => Some(t!("Receptor", "Receiver")),
        _ => via_text(d),
    }
}

/// Lo que va bajo la batería de uno, si hay algo que decir.
#[derive(Clone, Debug, PartialEq)]
enum Note {
    Asleep,
    /// Las horas de uso que le quedan.
    Left(u32),
    /// No dice su batería: por dónde llega.
    Via(&'static str),
}

impl Note {
    fn of(d: &Device, st: &AppState) -> Option<Note> {
        if d.asleep {
            return Some(Note::Asleep);
        }
        if d.battery.is_none() {
            return via_short(d).map(Note::Via);
        }
        st.store.drain.hours_left(d).map(|h| Note::Left(round_hours(h)))
    }

    fn text(&self) -> String {
        match self {
            Note::Asleep => t!("En reposo", "Asleep").into(),
            Note::Left(0) => t!("Menos de 1 h", "Under 1 h left").into(),
            Note::Left(h) => tf!("Quedan {} h", "{} h left", h),
            Note::Via(via) => (*via).into(),
        }
    }
}

/// Lo que se sabe de cuánto dura, en una línea: "About 43 h left · 2% per hour".
fn lasts_text(d: &Device, st: &AppState) -> Option<String> {
    let h = round_hours(st.store.drain.hours_left(d)?);
    let rate = st.store.drain.per_hour(&d.id)?;
    let tenths = (rate * 10.0).round() as u32;
    let slow = tenths == 0;
    let rate = notchi_core::i18n::decimal(rate, usize::from(tenths < 100 && !tenths.is_multiple_of(10)));
    let left = match h {
        0 => t!("Queda menos de 1 h", "Less than 1 h left").to_string(),
        h => tf!("Quedan unas {} h", "About {} h left", h),
    };
    if slow {
        // "0% por hora" no dice nada.
        return Some(left);
    }
    let rate = tf!("{} por hora", "{} per hour", notchi_core::i18n::percent(rate));
    Some(format!("{left} · {rate}"))
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let area = Rect::new(area.x + AREA.0, area.y + AREA.1, AREA.2, AREA.3);
    let s = &st.settings.devices;
    let list = if s.enabled { st.devices.visible(&s.hidden) } else { Vec::new() };
    let mut du = std::mem::take(&mut st.ui.devices);
    // Mientras se mira uno, sus lecturas nuevas; apagada la función, ninguno.
    let mut gone = false;
    if let Some(Open::One(d)) = &mut du.open {
        match list.iter().find(|n| n.id == d.id) {
            Some(new) => *d = new.clone(),
            // Soltado: se queda, para poder volver a conectarlo.
            None if s.enabled && d.link.address.is_some() && !s.hidden.contains(&d.id.0) => gone = true,
            None => du.turn.aim(0.0, TURN_S, ui.now),
        }
    } else if matches!(du.open, Some(Open::Nearby)) && !s.enabled {
        du.turn.aim(0.0, TURN_S, ui.now);
    }
    let k = if ui.input.calm { du.turn.at(f64::MAX) } else { du.turn.at(ui.now) };
    if !ui.input.calm && !du.turn.done(ui.now) {
        ui.request_anim();
    }
    // Primero se va una vista y luego viene la otra: nunca una sobre otra.
    match &du.open {
        Some(open) if k > 0.5 => {
            let open = open.clone();
            let a = k * 2.0 - 1.0;
            let back = faded(ui, a, TURN_X * (1.0 - a), |ui| match &open {
                Open::One(d) => detail(ui, st, area, d, gone),
                Open::Nearby => super::nearby::draw(ui, st, &mut du.nearby, area),
            });
            if back {
                du.turn.aim(0.0, TURN_S, ui.now);
                ui.request_repaint();
            }
        }
        _ => {
            if k <= 0.0 {
                du.open = None;
            }
            let a = 1.0 - k * 2.0;
            let picked = faded(ui, a, -TURN_X * (1.0 - a), |ui| all(ui, st, area, &list));
            if let Some(open) = picked {
                if matches!(open, Open::Nearby) {
                    du.nearby = Default::default();
                }
                du.open = Some(open);
                du.turn.aim(1.0, TURN_S, ui.now);
                ui.request_repaint();
            }
        }
    }
    st.ui.devices = du;
}

/// Dibuja con menos fuerza y un poco apartado; lo que se pulsa no se mueve.
pub(super) fn faded<R>(ui: &mut Ui, alpha: f32, dx: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    if alpha >= 1.0 {
        return f(ui);
    }
    let (was, at) = (ui.c.alpha(), ui.c.save_transform());
    let snap = ui.c.set_text_snap(false);
    ui.c.set_alpha(was * alpha.max(0.0));
    ui.c.translate(dx, 0.0);
    let r = f(ui);
    ui.c.restore_transform(at);
    ui.c.set_alpha(was);
    ui.c.set_text_snap(snap);
    r
}

/// Dónde va cada uno de `n`, y si son casillas o filas.
pub(super) fn places(n: usize, view: DeviceView, area: Rect) -> (Vec<Rect>, bool) {
    if view == DeviceView::Tiles && n <= TILES {
        let gaps = GAP * n.saturating_sub(1) as f32;
        let w = ((area.w - gaps) / n.max(1) as f32).min(TILE_MAX_W);
        let x = area.center().x - (w * n as f32 + gaps) / 2.0;
        let r = (0..n).map(|i| Rect::new(x + i as f32 * (w + GAP), area.y, w, area.h));
        return (r.collect(), true);
    }
    let cols = if n > ROWS { 2 } else { 1 };
    let gap = if view == DeviceView::Tiles { 4.0 } else { 1.0 };
    let w = (area.w - GAP * (cols - 1) as f32) / cols as f32;
    let h = (area.h - gap * (ROWS - 1) as f32) / ROWS as f32;
    // Una lista corta, en medio.
    let used = n.min(ROWS) as f32 * (h + gap) - gap;
    let y = area.y + (area.h - used) / 2.0;
    let r = (0..n.min(ROWS * 2)).map(|i| {
        let (col, row) = ((i / ROWS) as f32, (i % ROWS) as f32);
        Rect::new(area.x + col * (w + GAP), y + row * (h + gap), w, h)
    });
    (r.collect(), false)
}

/// Dónde va cada uno de `n` y, tras ellos, la casilla de añadir; si no cabe,
/// donde siempre.
fn places_and_add(n: usize, view: DeviceView, area: Rect) -> (Vec<Rect>, bool, Option<Rect>) {
    if view != DeviceView::Tiles || n > ADD_MOST {
        let (r, tiles) = places(n, view, area);
        return (r, tiles, None);
    }
    let room = Rect::new(area.x, area.y, area.w - ADD_W - GAP, area.h);
    let (mut r, tiles) = places(n, view, room);
    // Todo junto, en medio.
    let end = r.last().map_or(area.x, |l| l.right() + GAP);
    let used = end + ADD_W - r.first().map_or(end, |f| f.x);
    let dx = area.center().x - used / 2.0 - r.first().map_or(end, |f| f.x);
    r.iter_mut().for_each(|p| p.x += dx);
    (r, tiles, Some(Rect::new(end + dx, area.y, ADD_W, area.h)))
}

/// La casilla de añadir: la misma superficie, más callada.
fn add_tile(ui: &mut Ui, r: Rect, label: &str, title: Option<&str>) -> bool {
    let rest = palette::SURFACE.mul_alpha(0.6);
    let resp = ui.tile(wid("dev.add"), r, TILE_R, rest, |ui, lit| {
        let ink = Color::lerp(palette::TEXT_DIM, palette::TEXT, lit);
        let (cx, cy) = (r.center().x, r.center().y);
        let small = TextStyle::new(11.0).color(ink).center();
        match title {
            None => {
                ui.c.icon(Icon::Plus, Rect::from_center(Point::new(cx, cy - 8.0), 16.0, 16.0), ink);
                ui.c.text(label, Rect::new(r.x + 4.0, cy + 6.0, r.w - 8.0, 16.0), &small);
            }
            Some(title) => {
                ui.c.icon(Icon::Plus, Rect::from_center(Point::new(cx, cy - 20.0), 16.0, 16.0), ink);
                let name = TextStyle::new(12.0).weight(Weight::Semibold).color(palette::TEXT).center();
                ui.c.text(label, Rect::new(r.x + 4.0, cy - 5.0, r.w - 8.0, 18.0), &name);
                ui.c.text(title, Rect::new(r.x + 4.0, cy + 13.0, r.w - 8.0, 16.0), &small);
            }
        }
    });
    resp.clicked
}

/// Todos; devuelve lo que se pulsa.
fn all(ui: &mut Ui, st: &mut AppState, area: Rect, list: &[Device]) -> Option<Open> {
    let add = t!("Añadir un dispositivo", "Add a device");
    if list.is_empty() {
        if st.settings.devices.enabled {
            let r = Rect::from_center(area.center(), ADD_ALONE.0, ADD_ALONE.1);
            return add_tile(ui, r, add, Some(&EMPTY)).then_some(Open::Nearby);
        }
        ui.c.text(&OFF, area, &TextStyle::new(12.0).color(palette::TEXT_DIM).center());
        return None;
    }
    let (style, view) = (st.battery_style(), st.settings.devices.view);
    let (places, tiles, tile_add) = places_and_add(list.len(), view, area);
    let rest = if view == DeviceView::Tiles {
        palette::SURFACE
    } else {
        Color::white(0.0)
    };
    // Los que no caben están en el panel de la batería, que se desliza.
    let extra = list.len().saturating_sub(places.len());
    let notes: Vec<Option<Note>> = list.iter().take(places.len()).map(|d| Note::of(d, st)).collect();
    // Con una línea bajo la batería en alguna casilla, todas le dejan sitio.
    let lined = notes.iter().any(Option::is_some);
    let mut picked = None;
    for (i, (d, r)) in list.iter().zip(&places).enumerate() {
        if extra > 0 && i + 1 == places.len() {
            let text = tf!("{} más", "{} more", extra + 1);
            let more = ui.tile(wid("dev.more"), *r, ROW_R, rest, |ui, _| {
                ui.c.text(&text, *r, &TextStyle::new(12.0).color(palette::TEXT_DIM).center());
            });
            if more.clicked {
                st.cmd(Command::OpenPanel(crate::services::rusty_dock::Panel::Button(
                    notchi_core::taskbar_row::Button::Battery,
                )));
            }
            break;
        }
        let id = wid_in(wid("dev."), &d.id.0, 0);
        let radius = if tiles { TILE_R } else { ROW_R };
        let resp = ui.tile(id, *r, radius, rest, |ui, lit| {
            if tiles {
                tile(ui, d, *r, style, lit, lined, notes[i].as_ref());
            } else {
                row(ui, d, *r, style, st.now, notes[i].as_ref());
            }
        });
        if resp.clicked {
            picked = Some(Open::One(d.clone()));
        }
    }
    let added = match tile_add {
        Some(r) => add_tile(ui, r, t!("Añadir", "Add"), None),
        None => {
            // En la esquina, a la altura de los puntos de las páginas.
            let r = Rect::new(area.right() - 24.0, area.bottom() + 1.0, 22.0, 22.0);
            let id = wid("dev.add");
            let clicked = ui.icon_button(id, r, Icon::Plus, palette::TEXT_DIM, 13.0).clicked;
            crate::tips::tip(ui, id, r, || add.into());
            clicked
        }
    };
    if added {
        picked = Some(Open::Nearby);
    }
    picked
}

fn shade(d: &Device) -> f32 {
    if d.asleep {
        ASLEEP
    } else {
        1.0
    }
}

/// Una casilla: el icono, el nombre, la batería y su línea, uno bajo otro.
fn tile(ui: &mut Ui, d: &Device, r: Rect, style: BatteryStyle, lit: f32, lined: bool, note: Option<&Note>) {
    let (a, cx) = (shade(d), r.center().x);
    // Dónde va cada cosa, desde arriba: con la línea, algo más juntas.
    let (icon_y, name_y, power_y) = if lined { (14.0, 23.5, 48.5) } else { (17.0, 30.0, 59.0) };
    let icon = crate::activities::device_icon(d.kind);
    ui.c.icon(
        icon,
        Rect::from_center(Point::new(cx, r.y + icon_y), 20.0, 20.0),
        palette::TEXT.mul_alpha(a),
    );
    let name = TextStyle::new(11.5).weight(Weight::Semibold).center();
    let at = Rect::new(r.x + 8.0, r.y + name_y, r.w - 16.0, 18.0);
    ui.c.text(&d.name, at, &name.color(palette::TEXT.mul_alpha(a)));
    let was = ui.c.alpha();
    ui.c.set_alpha(was * a);
    let c = Point::new(cx, r.y + power_y);
    match via_icon(d) {
        Some(icon) => ui.c.icon(icon, Rect::from_center(c, 14.0, 14.0), palette::TEXT_DIM),
        None => battery::draw_device(ui, d, style, c),
    }
    ui.c.set_alpha(was);
    if let Some(n) = note {
        note_line(ui, n, Rect::new(r.x + 4.0, r.y + 58.5, r.w - 8.0, 14.0));
    }
    // Bajo el puntero: hay más que ver.
    let more = Rect::from_center(Point::new(r.right() - 12.0, r.y + 12.0), 10.0, 10.0);
    ui.c.icon(Icon::ChevronRight, more, palette::TEXT_DIM.mul_alpha(lit));
}

/// El dibujo del que no dice su batería, en el sitio de ella.
fn via_icon(d: &Device) -> Option<Icon> {
    if d.battery.is_some() {
        return None;
    }
    match d.link.via? {
        Via::Bluetooth => Some(Icon::Bluetooth),
        Via::Cable | Via::Usb => Some(Icon::Usb),
        Via::Receiver => Some(Icon::Wifi),
    }
}

/// La línea de una casilla, centrada; la de uno que duerme, con su luna.
fn note_line(ui: &mut Ui, n: &Note, r: Rect) {
    let (text, st) = (n.text(), TextStyle::new(10.5).color(palette::TEXT_DIM));
    if *n != Note::Asleep {
        return ui.c.text(&text, r, &st.center());
    }
    let w = ui.c.measure(&text, &st, r.w - 12.0).0;
    let x = r.center().x - (w + 12.0) / 2.0;
    ui.c.icon(
        Icon::MoonFill,
        Rect::from_center(Point::new(x + 4.5, r.center().y), 9.0, 9.0),
        palette::TEXT_DIM,
    );
    ui.c.text(&text, Rect::new(x + 12.0, r.y, w + 2.0, r.h), &st);
}

/// Una fila: lo mismo, seguido; si sobra sitio, también cómo está.
fn row(ui: &mut Ui, d: &Device, r: Rect, style: BatteryStyle, now: f64, note: Option<&Note>) {
    let (a, cy) = (shade(d), r.center().y);
    let icon = crate::activities::device_icon(d.kind);
    ui.c.icon(
        icon,
        Rect::from_center(Point::new(r.x + 16.0, cy), 15.0, 15.0),
        palette::TEXT.mul_alpha(a),
    );
    let small = TextStyle::new(11.0).color(palette::TEXT_DIM);
    let mut right = r.right() - 8.0;
    if let Some(Note::Via(via)) = note {
        let w = ui.c.measure(via, &small, r.w / 2.0).0;
        ui.c.text(via, Rect::new(right - w - 2.0, r.y, w + 2.0, r.h), &small.right());
        right -= w + 8.0;
    } else {
        let bw = battery::numbered_width(style);
        let was = ui.c.alpha();
        ui.c.set_alpha(was * a);
        battery::draw_device(ui, d, style, Point::new(right - bw / 2.0, cy));
        ui.c.set_alpha(was);
        right -= bw + 8.0;
    }
    if d.asleep {
        ui.c.icon(
            Icon::MoonFill,
            Rect::from_center(Point::new(right - 5.0, cy), 10.0, 10.0),
            palette::TEXT_DIM,
        );
        right -= 16.0;
    }
    let state = match note {
        Some(Note::Asleep) => ago_text(d.seen_s, now),
        Some(n @ Note::Left(_)) => n.text(),
        _ => String::new(),
    };
    if r.w > 250.0 && !state.is_empty() {
        let sr = Rect::new(right - 120.0, r.y, 120.0, r.h);
        ui.c.text(&state, sr, &small.right());
        right -= 128.0;
    }
    let name = TextStyle::new(12.0).weight(Weight::Semibold).color(palette::TEXT.mul_alpha(a));
    ui.c.text(&d.name, Rect::new(r.x + 31.0, r.y, right - r.x - 31.0, r.h), &name);
}

/// Cómo está y por dónde llega, en una línea.
fn state_text(d: &Device, gone: bool, linking: Option<bool>) -> String {
    let state = match linking {
        Some(true) => t!("Conectando…", "Connecting…"),
        Some(false) => t!("Desconectando…", "Disconnecting…"),
        None if gone => t!("Desconectado", "Disconnected"),
        None if d.asleep => t!("En reposo", "Asleep"),
        None if d.battery.and_then(|b| b.charging) == Some(true) => t!("Cargando", "Charging"),
        // Está, y es lo único que se sabe.
        None if d.battery.is_none() => t!("Conectado", "Connected"),
        None => t!("En uso", "In use"),
    };
    match via_text(d) {
        Some(via) => format!("{state} · {via}"),
        None => state.to_string(),
    }
}

/// Uno de cerca; devuelve si hay que volver a todos.
fn detail(ui: &mut Ui, st: &mut AppState, area: Rect, d: &Device, gone: bool) -> bool {
    let arrow = Rect::new(area.x, area.y + 4.0, 26.0, 26.0);
    let mut back = ui
        .icon_button(wid("dev.back"), arrow, Icon::ChevronLeft, palette::TEXT_DIM, 14.0)
        .clicked;
    let a = if gone { ASLEEP } else { shade(d) };
    let cy = arrow.center().y;
    let icon = crate::activities::device_icon(d.kind);
    ui.c.icon(
        icon,
        Rect::from_center(Point::new(area.x + 46.0, cy), 24.0, 24.0),
        palette::TEXT.mul_alpha(a),
    );
    let style = st.battery_style();
    let bw = if d.battery.is_some() { battery::numbered_width(style) } else { 0.0 };
    if bw > 0.0 {
        let was = ui.c.alpha();
        ui.c.set_alpha(was * a);
        battery::draw_device(ui, d, style, Point::new(area.right() - bw / 2.0, cy));
        ui.c.set_alpha(was);
    }
    let x = area.x + 66.0;
    let w = area.right() - bw - 10.0 - x;
    let name = TextStyle::new(14.0).weight(Weight::Semibold).color(palette::TEXT);
    ui.c.text(&d.name, Rect::new(x, cy - 18.0, w, 20.0), &name);
    let address = d.link.address.as_deref();
    let linking = address.and_then(|a| st.panels.linking(a, ui.now));
    // Ya está como se pidió: no hay nada que esperar.
    let linking = linking.filter(|on| *on == gone);
    if linking.is_some() {
        // Si no llega a pasar, el botón vuelve a su hora.
        ui.request_live_fps(4.0);
    }
    let small = TextStyle::new(11.5).color(palette::TEXT_DIM);
    let state = Rect::new(x, cy + 2.0, w, 16.0);

    // Abajo, lo que se puede hacer; y a su izquierda, lo de cada parte.
    let bottom = area.bottom() - 28.0;
    let hide = t!("Ocultar", "Hide");
    let hw = ui.pill_width(hide, false, true);
    let hr = Rect::new(area.right() - hw, bottom, hw, 28.0);
    let hid = ui.pill(wid("dev.hide"), hr, hide, None, PillStyle::Utility);
    let mut right = hr.x - 6.0;
    if let Some(address) = address {
        let label = if gone {
            t!("Conectar", "Connect")
        } else {
            t!("Desconectar", "Disconnect")
        };
        let lw = ui.pill_width(label, false, true);
        let r = Rect::new(right - lw, bottom, lw, 28.0);
        let pill = if linking.is_some() {
            PillStyle::Disabled
        } else {
            PillStyle::Neutral
        };
        if ui.pill(wid("dev.link"), r, label, None, pill).clicked && linking.is_none() {
            st.cmd(Command::LinkDevice(address.to_string(), gone));
        }
        right = r.x - 6.0;
    }
    let facts = Rect::new(area.x + 34.0, bottom, right - area.x - 40.0, 28.0);
    // Los dos auriculares y el estuche no caben junto a los botones: arriba.
    let each = if gone { Vec::new() } else { parts(ui, &d.parts) };
    let wide = each.last().is_some_and(|p| p.end > facts.w);
    if wide && linking.is_none() {
        draw_parts(ui, &each, state);
    } else {
        ui.c.text(&state_text(d, gone, linking), state, &small);
    }
    if hid.hovered {
        // Que se sepa antes de pulsarlo: aquí no hay vuelta.
        let text = t!("Vuelve desde Configuración", "Bring it back in Settings");
        ui.c.text(text, facts, &small);
    } else if !each.is_empty() && !wide {
        draw_parts(ui, &each, facts);
    } else if let Some(text) = lasts_text(d, st).filter(|_| !gone) {
        ui.c.text(&text, facts, &small);
    } else if d.battery.is_some() {
        ui.c.text(&capital(&ago_text(d.seen_s, st.now)), facts, &small);
    }
    if hid.clicked {
        st.settings.devices.hidden.push(d.id.0.clone());
        st.cmd(Command::SaveSettings);
        back = true;
    }
    back
}

/// Uno de los auriculares, o el estuche, y dónde acaba.
struct Part {
    name: &'static str,
    level: u8,
    x: f32,
    value_x: f32,
    end: f32,
}

fn part_name() -> TextStyle {
    TextStyle::new(11.0).color(palette::TEXT_FAINT)
}

fn part_value(level: u8) -> TextStyle {
    let ink = if level <= battery::LOW { palette::ORANGE } else { palette::TEXT };
    TextStyle::new(12.0).weight(Weight::Semibold).tabular().color(ink)
}

/// Cada auricular y el estuche, con lo suyo, uno tras otro.
fn parts(ui: &mut Ui, p: &Parts) -> Vec<Part> {
    let all = [
        (t!("Izq.", "L"), p.left),
        (t!("Der.", "R"), p.right),
        (t!("Estuche", "Case"), p.case),
    ];
    let mut x = 0.0;
    let mut out = Vec::new();
    for (name, level) in all.into_iter().filter_map(|(n, v)| Some((n, v?))) {
        let value_x = x + ui.c.measure(name, &part_name(), 80.0).0 + 4.0;
        let text = notchi_core::i18n::percent(level);
        let end = value_x + ui.c.measure(&text, &part_value(level), 60.0).0 + 2.0;
        out.push(Part {
            name,
            level,
            x,
            value_x,
            end,
        });
        x = end + 10.0;
    }
    out
}

fn draw_parts(ui: &mut Ui, all: &[Part], r: Rect) {
    for p in all {
        ui.c.text(p.name, Rect::new(r.x + p.x, r.y, p.value_x - p.x - 2.0, r.h), &part_name());
        let value = Rect::new(r.x + p.value_x, r.y, p.end - p.value_x, r.h);
        ui.c.text(&notchi_core::i18n::percent(p.level), value, &part_value(p.level));
    }
}

/// Con mayúscula, al principio de una línea.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ago_text_buckets() {
        assert_eq!(ago_text(100.0, 130.0), "visto hace un momento");
        assert_eq!(ago_text(0.0, 720.0), "visto hace 12 min");
        assert_eq!(ago_text(0.0, 7200.0), "visto hace 2 h");
        assert_eq!(capital("vor 2 min"), "Vor 2 min");
    }

    fn device(json: &str) -> Device {
        let mut book = notchi_core::devices::DeviceBook::default();
        match crate::sim::parse(json) {
            Some(crate::events::AppEvent::Device(r)) => book.upsert(r, 0.0),
            other => panic!("{other:?}"),
        };
        book.all().remove(0)
    }

    #[test]
    fn under_the_battery_it_says_what_there_is_to_say() {
        let mut st = AppState::new(Default::default(), Default::default());
        let plain = device(r#"{"device":{"id":"a","source":"present","name":"K","kind":"keyboard","via":"usb"}}"#);
        assert_eq!(Note::of(&plain, &st), Some(Note::Via("USB")));
        assert!(state_text(&plain, false, None).ends_with(" · USB"));
        let mut mouse = device(r#"{"device":{"id":"b","source":"vendor","name":"M","kind":"mouse","battery":84,"via":"receiver"}}"#);
        assert_eq!(Note::of(&mouse, &st), None, "sin medir, nada");
        for (i, p) in (40..=50).rev().enumerate() {
            mouse.battery.as_mut().unwrap().percent = p;
            st.store.drain.see(&mouse, i as f64 * 1800.0);
        }
        assert_eq!(Note::of(&mouse, &st), Some(Note::Left(20)));
        assert_eq!(lasts_text(&mouse, &st).unwrap(), "Quedan unas 20 h · 2 % por hora");
        mouse.asleep = true;
        assert_eq!(Note::of(&mouse, &st), Some(Note::Asleep));
        assert_eq!(lasts_text(&mouse, &st), None);
    }

    #[test]
    fn the_card_that_adds_goes_last_while_there_is_room() {
        let area = Rect::new(32.0, 41.0, 356.0, 76.0);
        for n in 1..=ADD_MOST {
            let (r, tiles, add) = places_and_add(n, DeviceView::Tiles, area);
            let add = add.expect("cabe");
            assert!(tiles && r.len() == n);
            assert!(r.windows(2).all(|p| p[0].right() < p[1].x));
            assert!(r[n - 1].right() < add.x && add.right() <= area.right() + 0.01);
            let (left, right) = (r[0].x - area.x, area.right() - add.right());
            assert!((left - right).abs() < 0.01 && left > -0.01, "{n}: {left} {right}");
            assert!(r[0].w > add.w, "más callada que un dispositivo");
        }
        assert!(places_and_add(4, DeviceView::Tiles, area).2.is_none());
        assert!(places_and_add(1, DeviceView::List, area).2.is_none());
    }

    #[test]
    fn they_all_fit_without_touching() {
        let area = Rect::new(32.0, 41.0, 356.0, 76.0);
        for view in [DeviceView::Tiles, DeviceView::List] {
            for n in 1..12 {
                let (r, tiles) = places(n, view, area);
                assert_eq!(r.len(), n.min(6));
                assert_eq!(tiles, view == DeviceView::Tiles && n <= TILES);
                for (i, a) in r.iter().enumerate() {
                    assert!(a.x >= area.x - 0.01 && a.right() <= area.right() + 0.01, "{n}: {a:?}");
                    assert!(a.y >= area.y - 0.01 && a.bottom() <= area.bottom() + 0.01, "{n}: {a:?}");
                    for b in &r[i + 1..] {
                        assert!(a.right() <= b.x || a.bottom() <= b.y || b.bottom() <= a.y, "{n}: {a:?} {b:?}");
                    }
                }
            }
        }
    }
}
