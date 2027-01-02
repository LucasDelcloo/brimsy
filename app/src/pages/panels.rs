//! Los paneles que abren los botones de la fila, dentro del propio notch: Inicio,
//! el resto (la flecha), la red, el sonido, la batería, el calendario y los
//! avisos. El notch crece hasta
//! lo que ocupe cada uno; volver a pulsar el botón regresa a la página.

use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, RowLook, SoftRows};
use crate::shell::Uri;
use crate::state::{AppState, LimitAsk};
use crate::ui::{wid, wid_in, wid_n, PillStyle, Ui};
use notchi_core::datetime::{add_months, month_grid, Date};
use notchi_core::fade::{Glide, HOVER_S};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::panels::{
    ago, groups, wipe, Ago, Data, Device, Do, Gear, Kind, Mic, Network, Note, Notes, Output, Portal, Power, PowerMode, Radio, Screen,
    Secret, Show, Sound, Tray, Way, Wifi,
};
use notchi_core::t;
use notchi_core::todo::{fmt_month, fmt_time, EntryState};
use std::collections::HashMap;

pub mod health;
pub mod more;
pub mod start;
pub mod wireless;

/// Del borde del notch al panel, por los lados y por arriba (bajo la fila), y
/// lo que queda debajo.
const SIDE: f32 = 22.0;
const TOP: f32 = 44.0;
const BOTTOM: f32 = 16.0;
/// Lo que pide de más la flecha de volver.
const BACK: f32 = 8.0;
const GAP: f32 = 10.0;
/// Una fila de una lista, y las que se ven a la vez.
const ROW: f32 = 30.0;
const MAX_NETWORKS: usize = 5;
/// Lo que se abre bajo una red o un dispositivo, y lo que tarda (s).
const MORE: f32 = 40.0;
const MORE_S: f64 = 0.2;
const MAX_APPS: usize = 4;
/// Las salidas o los micrófonos, cuando se elige uno.
const MAX_GEAR: usize = 4;
const TILE: f32 = 50.0;
/// Entre dos botones seguidos.
const BETWEEN: f32 = 6.0;
const MAX_SCREENS: usize = 3;
const PILL: f32 = 28.0;
/// Lo que tarda el fondo del aparato en uso en ir al que se elige (s).
const BED_S: f64 = 0.22;
/// Los tres modos de energía.
const MODES: f32 = PILL + 4.0;
/// La contraseña de una red: su nombre, el campo y lo que se dice debajo.
const FORM: f32 = 82.0;
/// Un aviso sin texto, el nombre de su programa y lo más que mide la lista.
const NOTE: f32 = 29.0;
const NOTE_X: f32 = 34.0;
const GROUP: f32 = 26.0;
const MAX_NOTES: f32 = 236.0;
/// Lo de la agenda, junto a las tareas con el color de su lista.
pub const AGENDA: Color = palette::BLUE;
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
    wireless: SoftRows,
    year: i32,
    month: u8,
    day: Date,
    /// Los días de la agenda que ya se pidieron.
    asked: Option<(Date, Date, Date)>,
    /// En el panel de la red: los dispositivos en lugar de las redes.
    devices: bool,
    /// La red cuya contraseña se escribe, lo escrito, y si se ve.
    typing: Option<String>,
    secret: Secret,
    reveal: bool,
    /// La fila abierta (una red o un dispositivo), con sus opciones debajo.
    open: Option<u64>,
    /// Lo que se eligió para una red nueva: si Windows entrará solo.
    auto: Option<bool>,
    /// En el de la batería: cómo está ella en lugar de los mandos.
    pub health: health::HealthUi,
    /// Las pantallas en lugar de los botones rápidos.
    projecting: bool,
    /// Los programas de fondo repetidos que se han desplegado.
    crowd: Option<Tray>,
    /// Lo que se elige: todas las salidas, o todos los micrófonos, en lugar de
    /// los programas.
    choosing: Option<GearSide>,
    /// Los micrófonos, y el fondo del aparato en uso en cada lista: al cambiar
    /// va del viejo al nuevo.
    mics: SoftRows,
    in_use: [Glide; 2],
    /// Los textos de los avisos ya partidos en líneas, y lo que mide su lista.
    bodies: HashMap<u32, (String, f32)>,
    notes_h: f32,
    /// Las filas de avisos que se ven, y las que se están yendo.
    seen: Vec<SeenRow>,
    going: Vec<Going>,
    /// En Inicio: lo que se busca, y el programa al que llevaron las flechas.
    find: String,
    at: Option<usize>,
    /// Hasta cuándo el resultado de una cuenta dice "Copiado".
    copied_until: f64,
    /// El botón de apagado que espera su segundo clic, y hasta cuándo.
    pub armed: Option<(crate::pc::Act, f64)>,
}

/// Por dónde va el sonido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GearSide {
    Out,
    In,
}

/// Una fila de la lista de avisos tal como se vio.
#[derive(Clone, Debug)]
struct SeenRow {
    id: u64,
    /// Su sitio, desde lo alto de la lista.
    y: f32,
    h: f32,
    what: SeenWhat,
}

#[derive(Clone, Debug)]
enum SeenWhat {
    App(Vec<Note>, Color),
    Note(Note, (String, f32)),
}

/// Una que se va: la número `nth` de las que se quitaron en `t0`.
#[derive(Clone, Debug)]
struct Going {
    row: SeenRow,
    nth: usize,
    t0: f64,
}

/// Lo que se aparta una fila al irse (dp).
const SWEEP: f32 = 90.0;

impl PanelsUi {
    pub fn open_at(today: Date) -> Self {
        Self {
            year: today.year,
            month: today.month,
            day: today,
            ..Default::default()
        }
    }

    /// El mismo panel, abierto otra vez al poco de cerrarse: sigue donde estaba,
    /// menos lo que hay que volver a pedir y un "¿seguro?" a medias.
    pub fn again(&mut self) {
        self.asked = None;
        self.armed = None;
        self.health.again();
    }

    /// Lo que se estaba escribiendo no se queda.
    pub fn forget_secret(&mut self) {
        wipe(self.secret.typing());
        self.typing = None;
        self.reveal = false;
    }

    /// En el panel de la red, los dispositivos Bluetooth.
    pub fn show_devices(&mut self) {
        self.look_at(true);
    }

    /// Enseña los dispositivos o las redes.
    fn look_at(&mut self, devices: bool) {
        self.forget_secret();
        self.devices = devices;
        self.open = None;
        self.auto = None;
        self.rows.reset();
    }

    /// Abre la fila `id`, o la cierra si lo estaba.
    fn toggle(&mut self, id: u64) {
        self.open = (self.open != Some(id)).then_some(id);
        self.auto = None;
    }

    /// Lo que se suma a la lista por la fila abierta, si sigue en ella.
    fn opened(&self, mut ids: impl Iterator<Item = u64>) -> f32 {
        match self.open {
            Some(o) if ids.any(|id| id == o) => MORE,
            _ => 0.0,
        }
    }
}

fn net_id(w: &Wifi) -> u64 {
    wid(&w.name)
}

fn device_id(d: &Device) -> u64 {
    wid(&format!("{}{}", d.address, d.name))
}

/// Lo alto que es el notch con el panel `kind`.
pub fn height(kind: Kind, d: &Data, p: &PanelsUi) -> f32 {
    let inside = match kind {
        Kind::More => more::height(d, p),
        Kind::Start => start::HEIGHT,
        Kind::Network => {
            let middle = d.network.as_ref().map_or(0.0, |n| middle(n, p));
            TILE + if middle > 0.0 { GAP + middle } else { 0.0 } + GAP + PILL
        }
        Kind::Volume => {
            let block = |n: usize| if n > 0 { GAP + n as f32 * ROW } else { 0.0 };
            let below = d.sound.as_ref().map_or(0.0, |s| {
                let n = SoundRows::of(s, p);
                // Lo de cada deslizador va pegado a él; entre los dos, aire.
                let mic = if s.mic.is_some() { GAP + (1 + n.ins) as f32 * ROW } else { 0.0 };
                n.outs as f32 * ROW + mic + block(n.apps)
            });
            ROW + below + GAP + PILL
        }
        Kind::Battery if health::shown(d.power.as_ref(), p) => health::HEIGHT,
        Kind::Battery => d.power.as_ref().map_or(48.0 + GAP + PILL, |p| Rows::of(p).height()),
        Kind::Calendar => MONTH_H + WEEK_H + 6.0 * CELL.1,
        // La lista no se cierra hasta que se van las filas.
        Kind::Notifications if !p.going.is_empty() => PILL + 6.0 + p.notes_h,
        Kind::Notifications => match &d.notes {
            Some(Notes::List(l)) if !l.is_empty() => PILL + 6.0 + if p.notes_h > 0.0 { p.notes_h } else { first_guess(l) },
            Some(Notes::NoAccess) => PILL + 6.0 + 2.0 * PILL + 6.0,
            _ => PILL + 6.0 + 56.0,
        },
        Kind::Menu(place) => super::menu::height(place),
    };
    TOP + inside + BOTTOM
}

/// Lo que se suma a [`height`] para la flecha de volver, si se ve.
pub fn foot(st: &AppState) -> f32 {
    match st.settings.back_arrow.shows(st.touchpad.present) {
        true => BACK,
        false => 0.0,
    }
}

/// Dibuja el panel `kind` (la fila de arriba, aparte) y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, kind: Kind) {
    super::nudged(ui, st, body, |ui, st| draw_panel(ui, st, body, kind));
}

fn draw_panel(ui: &mut Ui, st: &mut AppState, body: Rect, kind: Kind) {
    let area = Rect::new(body.x + SIDE, body.y + TOP, body.w - 2.0 * SIDE, body.h - TOP - BOTTOM - foot(st));
    match kind {
        Kind::More => more::draw(ui, st, area),
        Kind::Start => start::draw(ui, st, area),
        Kind::Network => network(ui, st, area),
        Kind::Volume => sound(ui, st, area),
        Kind::Battery => battery(ui, st, area),
        Kind::Calendar => calendar(ui, st, area),
        Kind::Notifications => notes(ui, st, area),
        Kind::Menu(place) => super::menu::draw(ui, st, area, place),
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
    // El tirador, siempre a la vista: es lo que dice que se puede mover. Con
    // el puntero encima crece, y nunca se sale de la barra.
    let over = s.held.is_some() || ui.hovered(bar.inset(-4.0, -6.0));
    let grow = ui.ease(wid_in(id, ".knob", 0), 0.0, if over { 1.0 } else { 0.0 }, 0.14);
    let radius = 5.0 + 1.5 * grow;
    let x = bar.x + radius + (bar.w - 2.0 * radius) * shown.clamp(0.0, 1.0);
    ui.c.fill_circle(Point::new(x, bar.center().y), radius, palette::ON_ACCENT);
    let text = notchi_core::i18n::percent((shown * 100.0).round().clamp(0.0, 100.0) as u8);
    let pr = Rect::new(r.right() - pct_w, r.y, pct_w, r.h);
    ui.c.text(&text, pr, &line(12.0).color(palette::TEXT_DIM).tabular().right());
    s.held.or(s.released).filter(|v| (v - level).abs() > 0.004)
}

// ------------------------------------------------------------------ red

/// Lo que se dice en lugar de la lista.
fn note_for(n: &Network) -> Option<&'static str> {
    match n.wifi {
        Some(Radio::On) if n.hidden => Some(t!(
            "Windows solo enseña las redes con la ubicación activada",
            "Windows only shows the networks with location turned on"
        )),
        Some(Radio::On) => Some(t!("Buscando redes…", "Looking for networks…")),
        _ => None,
    }
}

/// Si se ven los dispositivos y no las redes: porque se eligió, o porque no
/// hay Wi-Fi encendida que enseñar.
fn shows_devices(n: &Network, p: &PanelsUi) -> bool {
    n.bluetooth == Some(Radio::On) && (p.devices || n.wifi != Some(Radio::On))
}

/// Lo que mide lo que va entre las dos radios y los botones de abajo.
fn middle(n: &Network, p: &PanelsUi) -> f32 {
    let rows = |k: usize| k.min(MAX_NETWORKS) as f32 * ROW;
    if shows_devices(n, p) {
        let all = n.devices.iter().flatten();
        rows(n.devices.as_ref().map_or(1, |d| d.len().max(1))) + p.opened(all.map(device_id))
    } else if p.typing.is_some() {
        FORM
    } else if n.list.is_empty() {
        if note_for(n).is_some() {
            ROW
        } else {
            0.0
        }
    } else {
        rows(n.list.len()) + p.opened(n.list.iter().map(net_id))
    }
}

/// Los bordes de una lista con una fila abierta, que crece y se cierra poco a
/// poco, y lo que asoma de cada una.
fn opening(ui: &mut Ui, ids: &[u64], open: Option<u64>) -> (Vec<f32>, Vec<f32>) {
    let secs = if ui.input.calm { 0.001 } else { MORE_S };
    let more: Vec<f32> = ids
        .iter()
        .map(|id| ui.ease(wid_n("panel.more", *id), 0.0, if open == Some(*id) { MORE } else { 0.0 }, secs))
        .collect();
    let mut edges = vec![0.0];
    for m in &more {
        edges.push(edges[edges.len() - 1] + ROW + m);
    }
    (edges, more)
}

/// Abre o cierra la fila `i` y, si queda fuera, desliza la lista hasta verla.
fn toggle_row(p: &mut PanelsUi, rows: &mut SoftRows, ids: &[u64], i: usize) {
    p.toggle(ids[i]);
    if p.open.is_some() {
        let mut edges = even(ids.len(), ROW);
        edges[i + 1..].iter_mut().for_each(|e| *e += MORE);
        rows.reveal(&edges, i, ids.len().min(MAX_NETWORKS) as f32 * ROW + MORE);
    }
}

/// Las opciones de una fila abierta: `draw` recibe su sitio, a la altura de los
/// botones. Aparecen mientras se abre, y solo se ve lo que cabe.
fn options(ui: &mut Ui, look: &RowLook, tall: f32, draw: impl FnOnce(&mut Ui, Rect)) {
    if tall < 1.0 {
        return;
    }
    let under = Rect::new(look.r.x, look.r.y + ROW, look.r.w, tall);
    let r = Rect::new(under.x + 34.0, under.y + 3.0, under.w - 34.0 - 8.0, PILL);
    let outer = ui.c.alpha();
    ui.c.set_alpha(outer * look.shown * (tall / MORE).clamp(0.0, 1.0));
    ui.c.clip(look.seen(under));
    draw(ui, r);
    ui.c.unclip();
    ui.c.set_alpha(outer);
}

/// La "i" del final de las opciones: lo que Windows sabe de esa red o ese
/// dispositivo, en su propia página. Devuelve lo que queda a su izquierda.
fn details(ui: &mut Ui, st: &mut AppState, r: Rect, page: Uri) -> Rect {
    let id = wid("panel.details");
    let b = Rect::new(r.right() - PILL, r.y, PILL, PILL);
    if ui.icon_button(id, b, Icon::Info, palette::TEXT_DIM, 16.0).clicked {
        st.cmd(Command::OpenUri(page));
    }
    crate::tips::tip(ui, id, b, || t!("Más en Windows", "More in Windows").into());
    Rect::new(r.x, r.y, r.w - PILL - 6.0, r.h)
}

/// El fondo de un botón que se enciende; devuelve si se pulsó y el color de lo que
/// lleva dentro.
fn key(ui: &mut Ui, id: u64, r: Rect, lit: Option<Color>) -> (bool, Color) {
    let resp = ui.button(id, r);
    let fill = match lit {
        _ if resp.pressed => palette::SURFACE_PRESSED,
        Some(c) => c.mul_alpha(if resp.hovered { 0.34 } else { 0.24 }),
        None if resp.hovered => palette::SURFACE_HOVER,
        None => palette::SURFACE,
    };
    ui.c.fill_rrect(r, 10.0, fill);
    let ink = lit.unwrap_or(if resp.hovered { palette::TEXT } else { palette::TEXT_DIM });
    (resp.clicked, ink)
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
    let linked: Vec<&Device> = n.devices.iter().flatten().filter(|d| d.connected).collect();
    let bt_text = match (n.bluetooth, linked.as_slice()) {
        (Some(Radio::On), [one]) => one.name.clone(),
        (Some(Radio::On), [_, _, ..]) => notchi_core::tf!("{} conectados", "{} connected", linked.len()),
        (r, _) => state(r).to_string(),
    };
    let devices = shows_devices(&n, &st.ui.panels);
    let both = n.wifi.is_some() && n.bluetooth == Some(Radio::On);
    let half = (area.w - 8.0) / 2.0;
    let mut x = area.x;
    let tiles = [
        (
            n.wifi,
            Icon::Wifi,
            "Wi-Fi",
            wifi_text,
            st.settings.radio_colors.wifi(),
            Do::Wifi as fn(bool) -> Do,
        ),
        (
            n.bluetooth,
            Icon::Bluetooth,
            "Bluetooth",
            bt_text,
            st.settings.radio_colors.bluetooth(),
            Do::Bluetooth,
        ),
    ];
    for (i, (radio, icon, title, text, color, ask)) in tiles.into_iter().enumerate() {
        let Some(radio) = radio else { continue };
        let r = Rect::new(x, area.y, half, TILE);
        x += half + 8.0;
        let chosen = both && devices == (i == 1);
        match tile(ui, i as u64, r, icon, title, &text, radio, color, chosen) {
            Some(Tap::Switch) => st.cmd(Command::Panel(ask(radio != Radio::On))),
            // Encendida, enseña lo suyo; apagada, se enciende.
            Some(Tap::Body) if radio == Radio::On => {
                if both && !chosen {
                    st.ui.panels.look_at(i == 1);
                    ui.blur();
                    ui.request_repaint();
                }
            }
            Some(Tap::Body) => st.cmd(Command::Panel(ask(true))),
            None => {}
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

    let top = TILE + GAP;
    let list = Rect::new(area.x, area.y + top, area.w, area.h - top - GAP - PILL);
    let dim = line(12.0).color(palette::TEXT_DIM);
    if devices {
        match &n.devices {
            Some(all) if !all.is_empty() => device_list(ui, st, all, list),
            Some(_) => ui.c.text(t!("Ningún dispositivo emparejado", "No paired devices"), list, &dim),
            None => ui.c.text(t!("Buscando dispositivos…", "Looking for devices…"), list, &dim),
        }
    } else if let Some(name) = st.ui.panels.typing.clone() {
        password(ui, st, &n, &name, list);
    } else if n.list.is_empty() {
        if let Some(text) = note_for(&n) {
            ui.c.text(text, list, &dim);
        }
    } else {
        network_list(ui, st, &n, list);
    }

    let foot = Rect::new(area.x, area.bottom() - PILL, area.w, PILL);
    if devices {
        return windows_page(ui, st, area, t!("Ajustes de Bluetooth", "Bluetooth settings"), Uri::Bluetooth);
    }
    windows_page(ui, st, area, t!("Ajustes de red", "Network settings"), Uri::Network);
    let mut left = foot.x;
    let portal = n.portal(st.online.map(|(on, _)| on));
    // Sin sitio para los dos, antes entrar en la red.
    if n.hidden && portal.is_none() {
        let label = t!("Activar la ubicación", "Turn on location");
        let r = Rect::new(left, foot.y, ui.pill_width(label, false, true), PILL);
        if ui.pill(wid("panel.location"), r, label, None, PillStyle::Neutral).clicked {
            st.cmd(Command::OpenUri(Uri::Location));
        }
    } else if n.wifi == Some(Radio::On) {
        let r = Rect::new(left, foot.y, PILL, PILL);
        let busy = st.panels.scanning(ui.now) || n.searching;
        let color = if busy { st.settings.radio_colors.wifi() } else { palette::TEXT_DIM };
        let id = wid("panel.scan");
        if ui.icon_button(id, r, Icon::Reset, color, 14.0).clicked && !busy {
            st.cmd(Command::Panel(Do::Scan));
        }
        crate::tips::tip(ui, id, r, || t!("Buscar otra vez", "Search again").into());
        left = r.right() + 6.0;
        if busy {
            // Para que el color se quite a su hora.
            ui.request_live_fps(8.0);
        }
    }
    if let Some(portal) = portal {
        let label = match portal {
            Portal::Asked => t!("Entrar en la red", "Sign in to the network"),
            Portal::Maybe => t!("Abrir la página de acceso", "Open sign-in page"),
        };
        let r = Rect::new(left, foot.y, ui.pill_width(label, false, true), PILL);
        if ui
            .pill(
                wid("panel.signin"),
                r,
                label,
                None,
                PillStyle::Primary(st.settings.radio_colors.wifi()),
            )
            .clicked
        {
            st.cmd(Command::OpenUri(Uri::SignIn));
        }
    }
}

/// Dónde se pulsó una radio.
enum Tap {
    Switch,
    Body,
}

/// Una radio con su interruptor; `chosen`, si debajo se ve lo suyo.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut Ui, n: u64, r: Rect, icon: Icon, title: &str, text: &str, radio: Radio, color: Color, chosen: bool) -> Option<Tap> {
    let on = radio == Radio::On;
    let locked = radio == Radio::Locked;
    let hover = !locked && ui.hovered(r);
    let fill = match (chosen, hover) {
        (true, _) => Color::white(0.15),
        (_, true) => Color::white(0.11),
        _ => palette::SURFACE,
    };
    ui.c.fill_rrect(r, 14.0, fill);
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
        return None;
    }
    let sw = Rect::new(r.right() - 44.0, c.y - 9.5, 34.0, 19.0);
    match ui.switch(wid_n("panel.switch", n), sw, on, color) {
        true => Some(Tap::Switch),
        false => clicked.then_some(Tap::Body),
    }
}

fn network_list(ui: &mut Ui, st: &mut AppState, n: &Network, r: Rect) {
    let all = &n.list;
    let ids: Vec<u64> = all.iter().map(net_id).collect();
    let (edges, more) = opening(ui, &ids, st.ui.panels.open);
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    rows.arrange(&ids, &even(all.len(), ROW), ui.now);
    let view = rows.begin(ui, r, ROW, &edges, |_| true);
    for (i, w) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let head = Rect::new(look.r.x, look.r.y, look.r.w, ROW);
        let resp = ui.button(wid_n("panel.wifi", ids[i]), look.seen(head));
        let cy = head.center().y;
        bars(ui, Point::new(look.r.x + 8.0, cy + 6.0), w.bars(), look.alpha);
        let right = 112.0;
        let name = Rect::new(look.r.x + 34.0, look.r.y, look.r.w - 34.0 - right - 8.0, ROW);
        look.text(ui, name, |ui, r| {
            let s = if w.connected { strong(13.0) } else { line(13.0) };
            ui.c.text(&w.name, r, &s.color(palette::TEXT.mul_alpha(look.alpha)));
        });
        let joining = st.panels.joining(&w.name, ui.now);
        // Dentro de la red no es tener Internet: se dice lo mismo que el icono
        // de la fila.
        let offline = matches!(st.online, Some((false, _)));
        let (text, color) = match w {
            w if w.connected && n.sign_in => (t!("Pide entrar", "Needs sign-in"), palette::ORANGE),
            w if w.connected && offline => (t!("Sin Internet", "No internet"), palette::ORANGE),
            w if w.connected => (t!("Conectada", "Connected"), palette::GREEN),
            _ if joining => (t!("Conectando…", "Connecting…"), palette::TEXT),
            w if n.failed.as_deref() == Some(&w.name) => (t!("No se pudo entrar", "Couldn't join"), palette::ORANGE),
            w if w.saved => (t!("Guardada", "Saved"), palette::TEXT_DIM),
            w if !w.secured => (t!("Abierta", "Open"), palette::TEXT_DIM),
            _ => (t!("Con contraseña", "Password"), palette::TEXT_FAINT),
        };
        let tr = Rect::new(look.r.right() - right - 8.0, look.r.y, right, ROW);
        ui.c.text(text, tr, &line(11.5).color(color.mul_alpha(look.alpha)).right());
        options(ui, &look, more[i], |ui, r| network_options(ui, st, w, joining, r));
        // El botón derecho enseña las opciones también cuando un clic conecta.
        let at_once = st.settings.one_click_connect && !w.connected && resp.clicked;
        if at_once {
            if !joining {
                enter(ui, st, w);
            }
        } else if resp.clicked || resp.rclicked {
            toggle_row(&mut st.ui.panels, &mut rows, &ids, i);
            ui.request_repaint();
        }
    }
    view.end(ui);
    st.ui.panels.rows = rows;
}

/// Lo que se puede hacer con una red: entrar o salir, y si Windows entra solo.
fn network_options(ui: &mut Ui, st: &mut AppState, w: &Wifi, joining: bool, r: Rect) {
    let r = match w {
        // De una que no conoce, Windows no tiene nada que enseñar.
        w if w.connected => details(ui, st, r, Uri::Wifi),
        w if w.saved => details(ui, st, r, Uri::SavedNetworks),
        _ => r,
    };
    let (label, style) = match w.connected {
        _ if joining => (t!("Conectando…", "Connecting…"), PillStyle::Disabled),
        true => (t!("Desconectar", "Disconnect"), PillStyle::Neutral),
        false => (t!("Conectar", "Connect"), PillStyle::Primary(st.settings.radio_colors.wifi())),
    };
    let b = Rect::new(r.x, r.y, ui.pill_width(label, false, true), PILL);
    if ui.pill(wid("panel.join"), b, label, None, style).clicked && !joining {
        if w.connected {
            st.ui.panels.open = None;
            st.cmd(Command::Panel(Do::Leave));
        } else {
            enter(ui, st, w);
        }
    }
    let Some(auto) = w.auto_choice() else { return };
    let auto = if w.saved { auto } else { st.ui.panels.auto.unwrap_or(auto) };
    let id = wid("panel.auto");
    let sw = Rect::new(r.right() - 34.0, r.center().y - 9.5, 34.0, 19.0);
    let ink = if w.auto_locked { palette::TEXT_FAINT } else { palette::TEXT_DIM };
    let tr = Rect::new(b.right() + 8.0, r.y, sw.x - b.right() - 16.0, r.h);
    ui.c.text(t!("Conectar sola", "Connect automatically"), tr, &line(11.5).color(ink).right());
    if w.auto_locked {
        // Quieto: lo decide otro.
        ui.c.fill_rrect(sw, sw.h / 2.0, palette::SURFACE);
        let x = if auto { sw.right() - 17.0 } else { sw.x + 2.0 };
        ui.c.fill_rrect(Rect::new(x, sw.y + 2.0, 15.0, 15.0), 7.5, palette::TEXT_FAINT);
        ui.button(id, sw);
        crate::tips::tip(ui, id, sw, || {
            t!("Solo lo cambia un administrador", "Only an administrator can change this").into()
        });
    } else if ui.switch(id, sw, auto, st.settings.radio_colors.wifi()) {
        if w.saved {
            st.cmd(Command::Panel(Do::AutoJoin(w.name.clone(), !auto)));
        } else {
            st.ui.panels.auto = Some(!auto);
        }
        ui.request_repaint();
    }
}

/// Entra en una red: ya, o después de escribir su contraseña.
fn enter(ui: &mut Ui, st: &mut AppState, w: &Wifi) {
    match w.way() {
        // Una abierta solo se guarda si se pide.
        Way::Join if !w.saved && w.plain && st.ui.panels.auto == Some(true) => {
            st.cmd(Command::Panel(Do::JoinWith(w.name.clone(), Secret::default(), true)))
        }
        Way::Join => st.cmd(Command::Panel(Do::Join(w.name.clone()))),
        Way::Type => {
            let p = &mut st.ui.panels;
            p.forget_secret();
            p.typing = Some(w.name.clone());
            ui.focus_field(wid("panel.secret"), "", 63);
        }
        Way::Windows => st.cmd(Command::OpenUri(Uri::Networks)),
    }
    ui.request_repaint();
}

/// La contraseña de `name`, en el sitio de la lista.
fn password(ui: &mut Ui, st: &mut AppState, n: &Network, name: &str, r: Rect) {
    let back = Rect::new(r.x, r.y, 24.0, 24.0);
    let mut done = ui
        .icon_button(wid("panel.secret.back"), back, Icon::ChevronLeft, palette::TEXT_DIM, 14.0)
        .clicked;
    if let Some(w) = n.list.iter().find(|w| w.name == name) {
        bars(ui, Point::new(r.x + 32.0, back.center().y + 6.0), w.bars(), 1.0);
    }
    ui.c.text(name, Rect::new(r.x + 58.0, r.y, r.w - 58.0, 24.0), &strong(13.0));

    let label = t!("Conectar", "Connect");
    let bw = ui.pill_width(label, false, false).max(84.0);
    let field = Rect::new(r.x, r.y + 30.0, r.w - bw - 8.0, 32.0);
    let mut secret = std::mem::take(&mut st.ui.panels.secret);
    let hint = t!("Contraseña de la red", "Network password");
    let hidden = !st.ui.panels.reveal;
    let text = Rect::new(field.x, field.y, field.w - 34.0, field.h);
    let resp = ui.secret_field(wid("panel.secret"), text, secret.typing(), hint, hidden);
    let eye = Rect::new(field.right() - 31.0, field.y + 2.0, 28.0, 28.0);
    let color = if hidden { palette::TEXT_FAINT } else { palette::TEXT };
    let id = wid("panel.secret.eye");
    if ui.icon_button(id, eye, Icon::Eye, color, 15.0).clicked {
        st.ui.panels.reveal = hidden;
    }
    crate::tips::tip(ui, id, eye, || t!("Ver la contraseña", "Show the password").into());

    let auto = st.ui.panels.auto.unwrap_or(true);
    let fits = secret.fits();
    let style = if fits {
        PillStyle::Primary(st.settings.radio_colors.wifi())
    } else {
        PillStyle::Disabled
    };
    let b = Rect::new(r.right() - bw, field.y, bw, field.h);
    let go = ui.pill(wid("panel.secret.go"), b, label, None, style).clicked || resp.submitted;
    let failed = n.failed.as_deref() == Some(name) && !resp.changed && secret.show().is_empty();
    let (text, color) = match secret.show().chars().count() {
        0 if failed => (
            t!("Con esa contraseña no se pudo entrar", "That password did not work"),
            palette::ORANGE,
        ),
        1..=7 => (t!("Tiene al menos 8 caracteres", "It has at least 8 characters"), palette::TEXT_DIM),
        _ if auto => (
            t!("Windows la guarda y se conecta solo", "Windows saves it and connects by itself"),
            palette::TEXT_DIM,
        ),
        _ => (t!("Windows la guarda", "Windows saves it"), palette::TEXT_DIM),
    };
    let under = Rect::new(r.x + 2.0, field.bottom() + 3.0, r.w - 4.0, 16.0);
    ui.c.text(text, under, &line(11.0).color(color));

    done |= resp.cancelled;
    if go && fits {
        st.cmd(Command::Panel(Do::JoinWith(name.to_string(), secret, auto)));
        done = true;
    } else {
        st.ui.panels.secret = secret;
    }
    if done {
        st.ui.panels.forget_secret();
        ui.blur();
        ui.request_repaint();
    }
}

fn device_list(ui: &mut Ui, st: &mut AppState, all: &[Device], r: Rect) {
    let ids: Vec<u64> = all.iter().map(device_id).collect();
    let (edges, more) = opening(ui, &ids, st.ui.panels.open);
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    rows.arrange(&ids, &even(all.len(), ROW), ui.now);
    let view = rows.begin(ui, r, ROW, &edges, |_| true);
    let one_click = st.settings.one_click_connect;
    for (i, d) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let head = Rect::new(look.r.x, look.r.y, look.r.w, ROW);
        let resp = ui.button(wid_n("panel.device", ids[i]), look.seen(head));
        // Un ratón o un teclado se conectan solos: no hay nada que pedirles.
        let at_once = one_click && d.audio;
        let c = Point::new(head.x + 13.0, head.center().y);
        let ink = if d.connected {
            st.settings.radio_colors.bluetooth()
        } else {
            palette::TEXT_FAINT
        };
        let icon = if d.audio { Icon::Headphones } else { kind_icon(&d.name) };
        ui.c.icon(icon, Rect::from_center(c, 16.0, 16.0), ink.mul_alpha(look.alpha));
        let battery = d.battery.map(notchi_core::i18n::percent);
        let right = 96.0;
        let bw = if battery.is_some() { 44.0 } else { 0.0 };
        let name = Rect::new(look.r.x + 34.0, look.r.y, look.r.w - 42.0 - right - bw, ROW);
        look.text(ui, name, |ui, r| {
            let s = if d.connected { strong(12.5) } else { line(12.5) };
            ui.c.text(&d.name, r, &s.color(palette::TEXT.mul_alpha(look.alpha)));
        });
        if let Some(b) = battery {
            let color = if d.battery.is_some_and(|b| b <= 20) {
                palette::ORANGE
            } else {
                palette::TEXT_DIM
            };
            let br = Rect::new(look.r.right() - 8.0 - right - bw, look.r.y, bw, ROW);
            ui.c.text(&b, br, &line(11.5).color(color.mul_alpha(look.alpha)).tabular().right());
        }
        let linking = st.panels.linking(&d.address, ui.now);
        let (text, color) = match (linking, d.connected) {
            (Some(true), _) => (t!("Conectando…", "Connecting…"), palette::TEXT),
            (Some(false), _) => (t!("Desconectando…", "Disconnecting…"), palette::TEXT),
            (_, true) if at_once && resp.hovered => (t!("Desconectar", "Disconnect"), palette::TEXT),
            (_, false) if at_once && resp.hovered => (t!("Conectar", "Connect"), palette::TEXT),
            (_, true) => (t!("Conectado", "Connected"), palette::GREEN),
            (_, false) => (t!("Emparejado", "Paired"), palette::TEXT_FAINT),
        };
        let tr = Rect::new(look.r.right() - right - 8.0, look.r.y, right, ROW);
        ui.c.text(text, tr, &line(11.5).color(color.mul_alpha(look.alpha)).right());
        options(ui, &look, more[i], |ui, r| device_options(ui, st, d, linking, r));
        if resp.clicked && at_once {
            if linking.is_none() {
                st.cmd(Command::Panel(Do::Link(d.address.clone(), !d.connected)));
            }
        } else if resp.clicked || resp.rclicked {
            toggle_row(&mut st.ui.panels, &mut rows, &ids, i);
            ui.request_repaint();
        }
    }
    view.end(ui);
    st.ui.panels.rows = rows;
}

/// Lo que se puede hacer con un dispositivo. Windows no deja elegir si se
/// conecta solo: eso lo decide el propio dispositivo.
fn device_options(ui: &mut Ui, st: &mut AppState, d: &Device, linking: Option<bool>, r: Rect) {
    let r = details(ui, st, r, Uri::Bluetooth);
    if !d.audio {
        let text = t!("Se conecta solo al encenderlo", "Connects by itself when it is on");
        return ui.c.text(text, r, &line(11.5).color(palette::TEXT_DIM));
    }
    let (label, style) = match (linking, d.connected) {
        (Some(true), _) => (t!("Conectando…", "Connecting…"), PillStyle::Disabled),
        (Some(false), _) => (t!("Desconectando…", "Disconnecting…"), PillStyle::Disabled),
        (_, true) => (t!("Desconectar", "Disconnect"), PillStyle::Neutral),
        (_, false) => (t!("Conectar", "Connect"), PillStyle::Primary(st.settings.radio_colors.bluetooth())),
    };
    let b = Rect::new(r.x, r.y, ui.pill_width(label, false, true), PILL);
    if ui.pill(wid("panel.link"), b, label, None, style).clicked && linking.is_none() {
        st.cmd(Command::Panel(Do::Link(d.address.clone(), !d.connected)));
    }
}

/// Lo que parece por su nombre; si no se sabe, el de Bluetooth.
fn kind_icon(name: &str) -> Icon {
    let n = name.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| n.contains(w));
    match () {
        _ if has(&["mouse", "maus", "souris", "muis", "trackball"]) => Icon::Mouse,
        _ if has(&["keyboard", "tastatur", "clavier", "toetsenbord"]) => Icon::Keyboard,
        _ if has(&["controller", "gamepad", "joy-con", "dualsense", "dualshock"]) => Icon::Gamepad,
        _ => Icon::Bluetooth,
    }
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

/// Cuántas filas hay bajo cada deslizador: la salida y el micrófono en uso o, del
/// que se está eligiendo, todos; y los programas. Entre las tres, no más de seis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SoundRows {
    outs: usize,
    ins: usize,
    apps: usize,
}

impl SoundRows {
    fn of(s: &Sound, p: &PanelsUi) -> Self {
        let choosing = chosen(s, p);
        let rows = |way: GearSide, all: &[Output]| match choosing == Some(way) {
            true => all.len().min(MAX_GEAR),
            false => all.len().min(1),
        };
        // Una sola salida también se dice: es por donde se oye.
        let outs = rows(GearSide::Out, &s.outputs);
        let ins = if s.mic.is_some() { rows(GearSide::In, &s.inputs) } else { 0 };
        let apps = match choosing {
            Some(_) => 0,
            None => s.apps.len().min(MAX_APPS),
        };
        Self { outs, ins, apps }
    }
}

/// Lo que se está eligiendo, si aún hay entre qué elegir.
fn chosen(s: &Sound, p: &PanelsUi) -> Option<GearSide> {
    p.choosing.filter(|way| match way {
        GearSide::Out => s.outputs.len() > 1,
        GearSide::In => s.mic.is_some() && s.inputs.len() > 1,
    })
}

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
    crate::tips::tip(ui, wid("panel.mute"), b, || mute_text(v.muted).into());
    let bar = Rect::new(area.x + 40.0, area.y, area.w - 40.0, ROW);
    let color = if v.muted { palette::TEXT_FAINT } else { palette::WATER };
    if let Some(level) = slider(ui, wid("panel.volume"), bar, v.level, color).filter(|_| v.known) {
        st.cmd(Command::SetVolume(level));
    }

    let settings = t!("Ajustes de sonido", "Sound settings");
    windows_page(ui, st, area, settings, Uri::Sound);
    // A su izquierda, quién usa el micrófono o la cámara.
    let who = in_use(st);
    let w = area.w - ui.pill_width(settings, false, true) - 12.0;
    let h = if who.len() > 1 { PILL / 2.0 } else { PILL };
    for (i, (what, names)) in who.iter().enumerate() {
        let r = Rect::new(area.x, area.bottom() - PILL + i as f32 * h, w, h);
        let color = if *what == microphone() { palette::ORANGE } else { palette::GREEN };
        ui.c.fill_circle(Point::new(r.x + 13.0, r.center().y), 2.5, color);
        let tr = Rect::new(r.x + 24.0, r.y, r.w - 24.0, r.h);
        ui.c.text(&format!("{what}: {names}"), tr, &line(11.5).color(palette::TEXT_DIM));
    }
    let Some(s) = st.panels.sound.clone() else { return };
    let n = SoundRows::of(&s, &st.ui.panels);
    let mut y = area.y + ROW;
    if n.outs > 0 {
        let r = Rect::new(area.x, y, area.w, n.outs as f32 * ROW);
        y = r.bottom();
        gear(ui, st, &s, GearSide::Out, r);
    }
    if let Some(m) = s.mic {
        let r = Rect::new(area.x, y + GAP, area.w, ROW);
        mic_row(ui, st, m, r);
        let r = Rect::new(area.x, r.bottom(), area.w, n.ins as f32 * ROW);
        y = r.bottom();
        gear(ui, st, &s, GearSide::In, r);
    }
    if n.apps == 0 {
        return;
    }
    let top = Point::new(area.x, y + GAP / 2.0);
    ui.c.line(top, Point::new(area.right(), top.y), Color::white(0.08), 1.0);
    let r = Rect::new(area.x, y + GAP, area.w, n.apps as f32 * ROW);
    let edges = even(s.apps.len(), ROW);
    let mut rows = std::mem::take(&mut st.ui.panels.more);
    let view = rows.begin(ui, r, ROW, &edges, |_| false);
    for (i, a) in s.apps.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let color = COLORS[i % COLORS.len()];
        let c = Point::new(look.r.x + 13.0, look.r.center().y);
        let b = Rect::from_center(c, 28.0, 28.0);
        let id = wid_n("panel.app.mute", wid(&a.name));
        // El icono del programa es su botón de silencio, y lo dice al pasar.
        if a.muted || ui.hovered(look.seen(b)) {
            let (icon, ink) = match a.muted {
                true => (Icon::VolumeMute, palette::TEXT_FAINT),
                false => (Icon::Volume, palette::TEXT),
            };
            if ui.icon_button(id, look.seen(b), icon, ink, 15.0).clicked {
                st.cmd(Command::Panel(Do::AppMute(a.name.clone(), !a.muted)));
            }
        } else {
            let _ = ui.button(id, look.seen(b));
            app_icon(ui, st, &a.path, &a.name, c, 18.0, color, look.shown);
        }
        crate::tips::tip(ui, id, look.seen(b), || mute_text(a.muted).into());
        let name = Rect::new(look.r.x + 34.0, look.r.y, 112.0, ROW);
        let ink = if a.muted { palette::TEXT_DIM } else { palette::TEXT };
        ui.c.text(&a.name, name, &line(12.5).color(ink.mul_alpha(look.shown)));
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

fn microphone() -> &'static str {
    t!("Micrófono", "Microphone")
}

/// Quién usa el micrófono y quién la cámara, si alguien lo hace.
pub fn in_use(st: &AppState) -> Vec<(&'static str, String)> {
    let all = [(microphone(), &st.in_use.microphone), (t!("Cámara", "Camera"), &st.in_use.camera)];
    let some = all.into_iter().filter(|a| !a.1.is_empty());
    some.map(|(what, who)| (what, who.join(", "))).collect()
}

fn mute_text(muted: bool) -> &'static str {
    match muted {
        true => t!("Quitar el silencio", "Unmute"),
        false => t!("Silenciar", "Mute"),
    }
}

/// Lo que hace pulsar el micrófono.
pub fn mic_text(muted: bool) -> &'static str {
    match muted {
        true => t!("Activar el micrófono", "Turn the microphone on"),
        false => t!("Silenciar el micrófono", "Mute the microphone"),
    }
}

/// El micrófono en uso: callarlo y su nivel.
fn mic_row(ui: &mut Ui, st: &mut AppState, m: Mic, r: Rect) {
    let b = Rect::from_center(Point::new(r.x + 13.0, r.center().y), 28.0, 28.0);
    let (icon, ink) = match m.muted {
        true => (Icon::MicOff, palette::TEXT_FAINT),
        false => (Icon::Mic, palette::TEXT),
    };
    let id = wid("panel.mic");
    if ui.icon_button(id, b, icon, ink, 17.0).clicked {
        st.cmd(Command::Panel(Do::MicMute(!m.muted)));
    }
    crate::tips::tip(ui, id, b, || mic_text(m.muted).into());
    let bar = Rect::new(r.x + 40.0, r.y, r.w - 40.0, ROW);
    let color = if m.muted { palette::TEXT_FAINT } else { palette::TASK_CORAL };
    if let Some(l) = slider(ui, wid("panel.mic.level"), bar, m.level, color) {
        st.cmd(Command::Panel(Do::MicLevel(l)));
    }
}

/// Por dónde se oye, o por qué micrófono se habla. Si hay más, al pulsarlo se ven
/// todos en el sitio de los programas, y elegir uno los vuelve a guardar.
fn gear(ui: &mut Ui, st: &mut AppState, s: &Sound, way: GearSide, r: Rect) {
    let p = &mut st.ui.panels;
    let all = chosen(s, p) == Some(way);
    let list = match way {
        GearSide::Out => &s.outputs,
        GearSide::In => &s.inputs,
    };
    let now = list.iter().position(|o| o.current).unwrap_or(0);
    let Some(one) = list.get(now) else { return };
    let sorted = if all { in_use_first(list) } else { Vec::new() };
    let shown = if all { sorted.as_slice() } else { std::slice::from_ref(one) };
    let open = (list.len() > 1).then_some(all);
    let picked = match way {
        GearSide::Out => {
            let look = (palette::WATER, "panel.output", open);
            devices(ui, &mut p.rows, &mut p.in_use[0], shown, r, look)
        }
        GearSide::In => {
            let look = (palette::TASK_CORAL, "panel.input", open);
            devices(ui, &mut p.mics, &mut p.in_use[1], shown, r, look)
        }
    };
    let Some(i) = picked else { return };
    let was = shown[i].current;
    let id = shown[i].id.clone();
    // Abrir una cierra la otra.
    p.choosing = (!all).then_some(way);
    p.rows.reset();
    p.mics.reset();
    // Las listas cambian de filas: el fondo no viene de donde estaba.
    p.in_use = Default::default();
    if all && !was {
        st.cmd(Command::Panel(match way {
            GearSide::Out => Do::Output(id),
            GearSide::In => Do::Input(id),
        }));
    }
    ui.request_repaint();
}

/// El que se usa, el primero: al abrir la lista se queda donde estaba y los demás
/// salen debajo, en el orden de Windows.
fn in_use_first(list: &[Output]) -> Vec<Output> {
    let (now, rest): (Vec<_>, Vec<_>) = list.iter().cloned().partition(|o| o.current);
    now.into_iter().chain(rest).collect()
}

/// Una lista de aparatos de los que se usa uno: cada uno con su dibujo, el de
/// ahora sobre un fondo de su color. Devuelve el que se pulsa. Con `open` (si
/// la lista está abierta), el de ahora también se pulsa, y lleva la flecha.
fn devices(
    ui: &mut Ui,
    rows: &mut SoftRows,
    bed: &mut Glide,
    all: &[Output],
    r: Rect,
    (color, key, open): (Color, &str, Option<bool>),
) -> Option<usize> {
    let edges = even(all.len(), ROW);
    let view = rows.begin(ui, r, ROW, &edges, |i| !all[i].current || open.is_some());
    let now = all.iter().position(|o| o.current);
    if let Some((i, look)) = now.and_then(|i| Some((i, view.row(i)?))) {
        let y = ui.glide(bed, edges[i], BED_S);
        let b = Rect::new(look.r.x, look.r.y + y - edges[i], look.r.w, ROW).inset(0.0, 1.0);
        ui.c.fill_rrect(b, 8.0, color.mul_alpha(0.16 * look.shown));
    }
    let mut picked = None;
    for (i, o) in all.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let id = wid_n(key, wid(&o.id));
        let resp = ui.button(id, look.seen(look.r));
        let hot = ui.ease(wid_in(id, ".hot", 0), 0.0, if resp.hovered { 1.0 } else { 0.0 }, HOVER_S);
        // El dibujo, en su ficha: encendida la del que se usa, y a medias la
        // que se va a elegir.
        let chip = Rect::from_center(Point::new(look.r.x + 15.0, look.r.center().y), 22.0, 22.0);
        let (bed, ink) = match o.current {
            true => (color, palette::ON_ACCENT_DARK),
            false => (Color::white(0.08 + 0.12 * hot), Color::lerp(palette::TEXT_DIM, palette::TEXT, hot)),
        };
        ui.c.fill_rrect(chip, 7.0, bed.mul_alpha(look.shown));
        let side = Rect::from_center(chip.center(), 14.0, 14.0);
        ui.c.icon(gear_icon(o.gear), side, ink.mul_alpha(look.shown));

        // A la derecha, si se usa; en los demás, al pasar, lo que hace pulsar.
        let arrow = if o.current && open.is_some() { 18.0 } else { 0.0 };
        let (says, says_ink) = match (o.current, open) {
            (true, Some(false)) if resp.hovered => (t!("Cambiar", "Change"), palette::TEXT),
            (true, _) => (t!("En uso", "In use"), color),
            _ => (t!("Usar este", "Use this one"), palette::TEXT.mul_alpha(hot)),
        };
        let style = line(11.5).color(says_ink.mul_alpha(look.shown));
        let sw = ui.c.measure(says, &style, 120.0).0.ceil() + 2.0;
        let end = look.r.right() - 10.0 - arrow;
        ui.c.text(says, Rect::new(end - sw, look.r.y, sw, ROW), &style.right());
        if arrow > 0.0 {
            let icon = if open == Some(true) { Icon::ChevronUp } else { Icon::ChevronDown };
            let c = Point::new(look.r.right() - 14.0, look.r.center().y);
            let ink = Color::lerp(palette::TEXT_DIM, palette::TEXT, hot);
            ui.c.icon(icon, Rect::from_center(c, 11.0, 11.0), ink.mul_alpha(look.shown));
        }

        let name = Rect::new(look.r.x + 34.0, look.r.y, end - sw - 10.0 - look.r.x - 34.0, ROW);
        look.text(ui, name, |ui, r| {
            let (what, who) = o.names();
            let s = if o.current { strong(12.5) } else { line(12.5) };
            let s = s.color(palette::TEXT.mul_alpha(look.alpha));
            let w = (ui.c.measure(what, &s, r.w).0.ceil() + 1.0).min(r.w);
            ui.c.text(what, Rect::new(r.x, r.y, w, r.h), &s);
            // De quién es, solo si queda sitio para leerlo.
            let left = Rect::new(r.x + w + 7.0, r.y, r.w - w - 7.0, r.h);
            if left.w > 28.0 {
                ui.c.text(who, left, &line(11.5).color(palette::TEXT_DIM.mul_alpha(look.alpha)));
            }
        });
        if resp.clicked && (!o.current || open.is_some()) {
            picked = Some(i);
        }
    }
    view.end(ui);
    picked
}

fn gear_icon(gear: Gear) -> Icon {
    match gear {
        Gear::Speaker => Icon::Volume,
        Gear::Headphones => Icon::Headphones,
        Gear::Screen => Icon::Monitor,
        Gear::Mic => Icon::Mic,
    }
}

/// El icono de un programa centrado en `c`; mientras no llega (o si no
/// tiene), su inicial en un círculo de `color`.
#[allow(clippy::too_many_arguments)]
pub fn app_icon(ui: &mut Ui, st: &mut AppState, key: &str, name: &str, c: Point, side: f32, color: Color, alpha: f32) {
    // A sus píxeles justos y en su sitio exacto: escalado al dibujar, un icono
    // tan pequeño sale borroso.
    let scale = ui.c.scale();
    let px = (side * scale).round().max(1.0);
    if let Some(img) = st.app_icon(key, px as u32) {
        let edge = |v: f32| ((v * scale - px / 2.0).round()) / scale;
        return ui.c.image(&img, Rect::new(edge(c.x), edge(c.y), px / scale, px / scale), 3.0);
    }
    ui.c.fill_circle(c, side / 2.0, color.mul_alpha(0.22 * alpha));
    let r = Rect::from_center(c, side, side);
    let first: String = name.chars().next().into_iter().flat_map(char::to_uppercase).collect();
    let s = strong((side * 0.55).round());
    ui.c.text(&first, r, &s.color(color.mul_alpha(alpha)).center());
}

// ------------------------------------------------------------------ batería

/// Lo que ocupa cada cosa del panel de la batería, de arriba abajo.
struct Rows {
    charge: f32,
    own: f32,
    screens: usize,
    limit: f32,
    saver: f32,
    mode: f32,
}

impl Rows {
    fn of(p: &Power) -> Self {
        let there = |yes: bool, h: f32| if yes { GAP + h } else { 0.0 };
        Self {
            charge: if p.alone { -GAP } else { 48.0 },
            own: there(p.brightness.is_some(), ROW),
            screens: p.screens.len().min(MAX_SCREENS),
            limit: there(p.limit.is_some(), ROW),
            saver: there(p.saver.is_some(), ROW),
            mode: there(p.mode.is_some(), MODES),
        }
    }

    fn all_screens(&self) -> f32 {
        // Seguidos del de la propia pantalla, como una sola lista.
        let gap = if self.own > 0.0 || self.screens == 0 { 0.0 } else { GAP };
        gap + self.screens as f32 * ROW
    }

    fn sum(&self) -> f32 {
        self.charge + self.own + self.all_screens() + self.limit + self.saver + self.mode + GAP + PILL
    }

    fn height(&self) -> f32 {
        self.sum().max(52.0)
    }
}

fn battery(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let p = st.panels.power.clone().unwrap_or_default();
    let shown = health::shown(Some(&p), &st.ui.panels);
    let area = health::moved(ui, st, area, shown);
    if shown {
        return health::draw(ui, st, area, &p);
    }
    let rows = Rows::of(&p);
    if !p.alone {
        charge(ui, st, area, p.left_s);
    }
    let mut y = area.y + rows.charge;
    y += wireless::draw(ui, st, area, y);
    if let Some(b) = p.brightness {
        own_screen(ui, st, Rect::new(area.x, y + GAP, area.w, ROW), b, !p.screens.is_empty());
    }
    y += rows.own;
    let first = y + rows.all_screens() - rows.screens as f32 * ROW;
    for (i, s) in p.screens.iter().take(MAX_SCREENS).enumerate() {
        other_screen(ui, st, Rect::new(area.x, first + i as f32 * ROW, area.w, ROW), i, s);
    }
    y += rows.all_screens();
    if let Some(on) = p.limit {
        charge_limit(ui, st, Rect::new(area.x, y + GAP, area.w, ROW), on);
    }
    y += rows.limit;
    if let Some(from) = p.saver {
        saver(ui, st, Rect::new(area.x, y + GAP, area.w, ROW), from);
    }
    y += rows.saver;
    if let Some(mode) = p.mode {
        modes(ui, st, Rect::new(area.x, y + GAP, area.w, MODES), mode);
    }
    if !p.alone {
        health::button(ui, st, area, &p);
    }
    windows_page(ui, st, area, t!("Ajustes de energía", "Power settings"), Uri::Power);
}

/// El nombre de una pantalla, y dónde empieza su barra.
const SCREEN_NAME: f32 = 112.0;

fn screen_name(ui: &mut Ui, r: Rect, name: &str) -> Rect {
    let nr = Rect::new(r.x + 34.0, r.y, SCREEN_NAME, r.h);
    ui.c.text(name, nr, &line(12.5));
    Rect::new(nr.right() + 10.0, r.y, r.right() - nr.right() - 10.0, r.h)
}

/// El brillo de la pantalla del portátil. Sola, le basta el sol; con otras
/// debajo (`named`) lleva su nombre, y todas las barras miden lo mismo.
fn own_screen(ui: &mut Ui, st: &mut AppState, r: Rect, level: u8, named: bool) {
    let c = Point::new(r.x + 10.0, r.center().y);
    ui.c.icon(Icon::Sun, Rect::from_center(c, 17.0, 17.0), palette::TEXT);
    let bar = if named {
        screen_name(ui, r, t!("Esta pantalla", "This screen"))
    } else {
        Rect::new(r.x + 34.0, r.y, r.w - 34.0, r.h)
    };
    if let Some(l) = slider(ui, wid("panel.brightness"), bar, level as f32 / 100.0, palette::YELLOW) {
        // A oscuras del todo no se podría volver a encontrar el deslizador.
        st.cmd(Command::Panel(Do::Brightness((l * 100.0).round().clamp(1.0, 100.0) as u8)));
    }
}

/// El brillo del monitor externo número `i`.
fn other_screen(ui: &mut Ui, st: &mut AppState, r: Rect, i: usize, s: &Screen) {
    let c = Point::new(r.x + 10.0, r.center().y);
    ui.c.icon(Icon::Monitor, Rect::from_center(c, 16.0, 16.0), palette::TEXT);
    let name = if s.name.is_empty() {
        t!("Pantalla externa", "External screen")
    } else {
        &s.name
    };
    let bar = screen_name(ui, r, name);
    if let Some(l) = slider(ui, wid_n("panel.screen", i as u64), bar, s.level as f32 / 100.0, palette::YELLOW) {
        st.cmd(Command::Panel(Do::Screen(i, (l * 100.0).round().clamp(0.0, 100.0) as u8)));
    }
}

/// Los tres modos de energía de Windows, con el de ahora encendido.
fn modes(ui: &mut Ui, st: &mut AppState, r: Rect, now: PowerMode) {
    let all = [
        (PowerMode::Saver, t!("Eficiente", "Efficient"), Icon::Leaf),
        (PowerMode::Balanced, t!("Equilibrado", "Balanced"), Icon::Scales),
        (PowerMode::Fast, t!("Rendimiento", "Performance"), Icon::Bolt),
    ];
    let w = (r.w - 2.0 * BETWEEN) / 3.0;
    for (i, (m, label, icon)) in all.into_iter().enumerate() {
        let b = Rect::new(r.x + i as f32 * (w + BETWEEN), r.y, w, r.h);
        let style = if m == now {
            PillStyle::Primary(palette::GREEN)
        } else {
            PillStyle::Utility
        };
        if ui.pill(wid_n("panel.mode", i as u64), b, label, Some(icon), style).clicked && m != now {
            st.cmd(Command::Panel(Do::Mode(m)));
        }
    }
}

/// El ahorro de batería de Windows, siempre que no esté enchufado. Apagado,
/// dice cuándo empieza solo.
fn saver(ui: &mut Ui, st: &mut AppState, r: Rect, from: u8) {
    let on = from >= 100;
    let c = Point::new(r.x + 10.0, r.center().y);
    ui.c.icon(
        Icon::Leaf,
        Rect::from_center(c, 16.0, 16.0),
        if on { palette::GREEN } else { palette::TEXT },
    );
    let label = t!("Ahorro de batería", "Battery saver");
    let s = line(12.5);
    let w = ui.c.measure(label, &s, r.w).0;
    ui.c.text(label, Rect::new(r.x + 34.0, r.y, w + 2.0, r.h), &s);
    let text = match from {
        _ if on && st.power.ac_online => t!("Empieza al desenchufarlo", "Starts when you unplug").to_string(),
        _ if on => t!("Hasta que lo enchufes", "Until you plug in").to_string(),
        0 => String::new(),
        n => notchi_core::tf!("Solo por debajo del {} %", "By itself below {}%", n),
    };
    let x = r.x + 34.0 + w + 10.0;
    let sw = Rect::new(r.right() - 38.0, r.center().y - 9.5, 34.0, 19.0);
    ui.c.text(
        &text,
        Rect::new(x, r.y, sw.x - 8.0 - x, r.h),
        &line(11.5).color(palette::TEXT_FAINT),
    );
    if ui.switch(wid("panel.saver"), sw, on, palette::GREEN) {
        st.cmd(Command::Panel(Do::Saver(!on)));
    }
}

/// Parar la carga en el 80 %. Al pulsarlo, Windows pide permiso.
fn charge_limit(ui: &mut Ui, st: &mut AppState, r: Rect, on: bool) {
    let c = Point::new(r.x + 10.0, r.center().y);
    let ink = if on { palette::BLUE } else { palette::TEXT };
    ui.c.icon(Icon::Shield, Rect::from_center(c, 16.0, 16.0), ink);
    let label = t!("Límite de carga", "Charge limit");
    let s = line(12.5);
    let w = ui.c.measure(label, &s, r.w).0;
    ui.c.text(label, Rect::new(r.x + 34.0, r.y, w + 2.0, r.h), &s);
    let (text, color) = match st.limit_ask {
        LimitAsk::Waiting => (
            t!("Esperando el permiso de Windows…", "Waiting for Windows' permission…"),
            palette::TEXT_DIM,
        ),
        LimitAsk::Failed => (t!("No se pudo cambiar", "It could not be changed"), palette::ORANGE),
        LimitAsk::No => (t!("Para en el 80 %", "Stops at 80%"), palette::TEXT_FAINT),
    };
    let from = r.x + 34.0 + w + 10.0;
    let sw = Rect::new(r.right() - 38.0, r.center().y - 9.5, 34.0, 19.0);
    ui.c.text(text, Rect::new(from, r.y, sw.x - 8.0 - from, r.h), &line(11.5).color(color));
    let id = wid("panel.limit");
    let clicked = ui.switch(id, sw, on, palette::BLUE);
    if st.limit_ask == LimitAsk::No {
        crate::tips::tip(ui, id, sw, || {
            t!("Windows pedirá permiso", "Windows will ask for permission").into()
        });
    }
    if clicked && st.limit_ask != LimitAsk::Waiting {
        st.cmd(Command::ChargeLimit(!on));
    }
}

/// El porcentaje, lo que hace la batería y su barra.
fn charge(ui: &mut Ui, st: &AppState, area: Rect, left_s: Option<u32>) {
    let pc = st.power;
    let pct = pc.percent.unwrap_or(0);
    let text = notchi_core::i18n::percent(pct);
    let big = strong(26.0).tabular();
    let w = ui.c.measure(&text, &big, 140.0).0;
    ui.c.text(&text, Rect::new(area.x, area.y - 4.0, w + 4.0, 34.0), &big);
    let held = crate::battery::held(&pc, pct);
    let state = if held {
        t!("Enchufado, con el límite de carga", "Plugged in, held by the charge limit").to_string()
    } else if pc.charging {
        t!("Cargando", "Charging").to_string()
    } else if pc.ac_online {
        t!("Enchufado", "Plugged in").to_string()
    } else {
        match left_s.map(|s| (s / 3600, s % 3600 / 60)) {
            Some((0, m)) => notchi_core::tf!("Quedan unos {} min", "About {} min left", m),
            Some((h, m)) => notchi_core::tf!("Quedan unas {} h y {} min", "About {} h {} min left", h, m),
            None => t!("Con batería", "On battery").to_string(),
        }
    };
    let sr = Rect::new(area.x + w + 14.0, area.y + 2.0, area.w - w - 14.0, 26.0);
    ui.c.text(&state, sr, &line(12.5).color(palette::TEXT_DIM).right());
    let color = match pct {
        // Parada en el límite: ni carga ni se gasta, y no es verde.
        _ if held => palette::BLUE,
        _ if pc.charging || pc.ac_online => palette::GREEN,
        0..=10 => palette::RED,
        11..=20 => palette::ORANGE,
        _ => palette::GREEN,
    };
    let bar = Rect::new(area.x, area.y + 37.0, area.w, 6.0);
    let _ = ui.progress_bar(wid("panel.battery"), bar, pct as f32 / 100.0, color, false);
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
    let want = (days[0], days[days.len() - 1], p.day);
    if p.asked != Some(want) {
        p.asked = Some(want);
        st.cmds.push(Command::Panel(Do::Days(want.0, want.1, want.2)));
    }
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
        // Un punto por las tareas y otro por la agenda, juntos si hay los dos.
        let busy = st.panels.agenda.iter().any(|e| e.day == day);
        let dots: Vec<Color> = busy.then_some(AGENDA).into_iter().chain(mark.dot.map(|c| c.color())).collect();
        for (k, c) in dots.iter().enumerate().filter(|_| day != today) {
            let x = r.center().x + (k as f32 - (dots.len() - 1) as f32 / 2.0) * 4.6;
            ui.c.fill_circle(Point::new(x, r.bottom() - 2.5), 1.6, *c);
        }
        if resp.clicked {
            picked = Some(day);
        }
    }
    if let Some(day) = picked {
        p.day = day;
        (p.year, p.month) = (day.year, day.month);
        p.rows.reset();
        // Su agenda, si es de otro mes, se pide en el siguiente frame.
        ui.request_repaint();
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

/// Lo de un día: un acontecimiento de la agenda o una tarea.
struct DayLine<'a> {
    rank: (u8, u16),
    title: &'a str,
    place: &'a str,
    time: Option<u16>,
    color: Color,
    faded: bool,
    task: Option<u64>,
}

/// Lo del día elegido, y el camino al planificador.
fn day_list(ui: &mut Ui, st: &mut AppState, r: Rect, today: Date) {
    let day = st.ui.panels.day;
    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    let head = notchi_core::todo::fmt_day(day, today);
    ui.c.text(&head, Rect::new(r.x, r.y, r.w, 22.0), &strong(13.0));
    let list = Rect::new(r.x, r.y + MONTH_H, r.w, MAX_DAY as f32 * DAY_ROW);
    // Lo de todo el día, lo que tiene hora, las tareas sin hora y lo hecho.
    let events = st.panels.agenda.iter().filter(|e| e.day == day).map(|e| DayLine {
        rank: (e.time.is_some() as u8, e.time.unwrap_or(0)),
        title: &e.title,
        place: &e.place,
        time: e.time,
        color: AGENDA,
        faded: false,
        task: None,
    });
    let tasks = st.store.todo.day_view(day, today).into_iter().map(|e| {
        let done = e.state == EntryState::Done;
        let notchi_core::todo::EntrySource::Task(id) = e.source;
        DayLine {
            rank: match e.time {
                _ if done => (3, 0),
                Some(t) => (1, t),
                None => (2, 0),
            },
            title: e.title,
            place: "",
            time: e.time,
            color: e.color.color(),
            faded: done,
            task: Some(id),
        }
    });
    let mut all: Vec<DayLine> = events.chain(tasks).collect();
    all.sort_by_key(|l| l.rank);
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
        let seen = look.seen(look.r);
        let c = Point::new(look.r.x + 4.0, look.r.center().y);
        let a = look.alpha * if e.faded { 0.5 } else { 1.0 };
        match e.task {
            Some(id) => {
                if ui.button(wid_n("panel.task", id), seen).clicked {
                    open = Some(id);
                }
                ui.c.fill_circle(c, 3.0, e.color.mul_alpha(a));
            }
            None => {
                ui.c.fill_rrect(Rect::from_center(c, 3.0, 13.0), 1.5, e.color.mul_alpha(a));
                // El sitio, y el nombre entero si no cabe en la fila.
                let room = look.r.w - 14.0 - if e.time.is_some() { 44.0 } else { 0.0 };
                let long = ui.c.measure(e.title, &line(12.5), 10_000.0).0 > room;
                let text = match e.place {
                    "" if long => e.title.to_string(),
                    place if long => format!("{}, {place}", e.title),
                    place => place.to_string(),
                };
                crate::tips::tip(ui, wid_n("panel.event", i as u64), seen, || text);
            }
        }
        let time = e.time.map(fmt_time);
        let tw = if time.is_some() { 44.0 } else { 0.0 };
        let name = Rect::new(look.r.x + 14.0, look.r.y, look.r.w - 14.0 - tw, DAY_ROW);
        look.text(ui, name, |ui, r| {
            let title = if e.title.is_empty() { t!("Ocupado", "Busy") } else { e.title };
            ui.c.text(title, r, &line(12.5).color(palette::TEXT.mul_alpha(a)));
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

/// El texto de un aviso, y lo que mide.
fn body_style() -> TextStyle {
    line(11.5).wrap().top()
}

/// `text` en tres líneas de `w` como mucho, acabado en "…" si no cabe entero;
/// y lo alto que queda.
fn three_lines(ui: &mut Ui, text: &str, w: f32) -> (String, f32) {
    if text.is_empty() {
        return (String::new(), 0.0);
    }
    let s = body_style();
    let max = ui.c.measure("Ag", &s, w).1 * 3.0 + 1.0;
    let h = ui.c.measure(text, &s, w).1;
    if h <= max {
        return (text.to_string(), h);
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |n: usize| format!("{}…", chars[..n].iter().collect::<String>().trim_end());
    let (mut fits, mut too_long) = (0, chars.len());
    while too_long - fits > 1 {
        let mid = (fits + too_long) / 2;
        match ui.c.measure(&cut(mid), &s, w).1 <= max {
            true => fits = mid,
            false => too_long = mid,
        }
    }
    let text = cut(fits);
    let h = ui.c.measure(&text, &s, w).1;
    (text, h)
}

/// Lo alto que es un aviso con un texto de `body` de alto.
fn note_height(body: f32) -> f32 {
    NOTE + if body > 0.0 { body + 1.0 } else { 0.0 }
}

/// Lo que miden los avisos antes de haberlos dibujado una vez.
fn first_guess(all: &[Note]) -> f32 {
    let body = |n: &Note| if n.body.is_empty() { 0.0 } else { 15.0 };
    let notes: f32 = all.iter().map(|n| note_height(body(n))).sum();
    (notes + groups(all).len() as f32 * GROUP).min(MAX_NOTES)
}

fn notes(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let title = Rect::new(area.x + 4.0, area.y, 110.0, PILL);
    ui.c.text(t!("Avisos", "Notifications"), title, &strong(13.0));
    let below = Rect::new(area.x, area.y + PILL + 6.0, area.w, area.h - PILL - 6.0);
    let list = match st.panels.notes.clone() {
        Some(Notes::List(l)) => Some(l),
        _ => None,
    };
    let mut right = area.right();
    if let Some(all) = list.as_ref().filter(|l| !l.is_empty()) {
        let label = t!("Quitar todos", "Clear all");
        let w = ui.pill_width(label, false, true);
        let r = Rect::new(right - w, area.y, w, PILL);
        if ui.pill(wid("panel.clear"), r, label, None, PillStyle::Utility).clicked {
            st.cmd(Command::Panel(Do::Dismiss(all.iter().map(|n| n.id).collect())));
        }
        right = r.x - 6.0;
    }
    if let Some(on) = st.quiet() {
        let label = t!("No molestar", "Do not disturb");
        let icon = if on { Icon::MoonFill } else { Icon::Moon };
        let w = ui.pill_width(label, true, true);
        let r = Rect::new(right - w, area.y, w, PILL);
        let style = if on {
            PillStyle::Primary(palette::TASK_VIOLET)
        } else {
            PillStyle::Utility
        };
        let id = wid("panel.quiet");
        if ui.pill(id, r, label, Some(icon), style).clicked {
            st.cmd(Command::Panel(Do::Quiet(!on)));
        }
        crate::tips::tip(ui, id, r, || match on {
            true => t!(
                "Windows guarda los avisos sin enseñarlos",
                "Windows keeps notifications without showing them"
            )
            .into(),
            false => t!("Que Windows no enseñe los avisos", "Stop Windows from showing notifications").into(),
        });
    }
    match (&st.panels.notes, &list) {
        (None, _) => return,
        (Some(Notes::NoAccess), _) => {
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
        _ => {}
    }
    let all = list.unwrap_or_default();
    if all.is_empty() {
        st.ui.panels.rows.reset();
        sweep_out(ui, st, below, &[]);
        if st.ui.panels.going.is_empty() {
            let a = ui.fade_in(wid("panel.notes.none"), true);
            let c = below.center();
            let bell = Rect::from_center(Point::new(c.x, c.y - 11.0), 18.0, 18.0);
            ui.c.icon(Icon::Bell, bell, palette::TEXT_FAINT.mul_alpha(a));
            let r = Rect::new(below.x, c.y + 2.0, below.w, 18.0);
            let s = line(12.0).color(palette::TEXT_DIM.mul_alpha(a)).center();
            ui.c.text(t!("Nada nuevo", "Nothing new"), r, &s);
        }
        return;
    }

    // Cada texto se parte una vez.
    let mut bodies = std::mem::take(&mut st.ui.panels.bodies);
    bodies.retain(|id, _| all.iter().any(|n| n.id == *id));
    for n in &all {
        bodies
            .entry(n.id)
            .or_insert_with(|| three_lines(ui, &n.body, below.w - NOTE_X - 12.0));
    }
    let by_app = groups(&all);
    let mut lines: Vec<NoteLine> = Vec::new();
    let mut ids = Vec::new();
    let mut edges = vec![0.0];
    for (g, group) in by_app.iter().enumerate() {
        let first = &all[group[0]];
        lines.push(NoteLine::App(g));
        ids.push(wid(&format!("app {} {}", first.app_id, first.app)));
        edges.push(edges[edges.len() - 1] + GROUP);
        for i in group {
            lines.push(NoteLine::Note(*i));
            ids.push(wid_n("note", all[*i].id as u64));
            edges.push(edges[edges.len() - 1] + note_height(bodies[&all[*i].id].1));
        }
    }
    sweep_out(ui, st, below, &ids);
    let going = st.ui.panels.going.iter().map(|g| g.row.y + g.row.h).fold(0.0, f32::max);
    let tall = edges[edges.len() - 1].min(MAX_NOTES).max(going.min(st.ui.panels.notes_h));
    if (tall - st.ui.panels.notes_h).abs() > 0.5 {
        st.ui.panels.notes_h = tall;
        ui.request_repaint();
    }

    let mut rows = std::mem::take(&mut st.ui.panels.rows);
    rows.arrange(&ids, &edges, ui.now);
    let now = st.wall as i64;
    let view = rows.begin(ui, below, NOTE, &edges, |i| matches!(lines[i], NoteLine::Note(_)));
    let mut seen = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let what = match l {
            NoteLine::App(g) => {
                let of: Vec<Note> = by_app[*g].iter().map(|i| all[*i].clone()).collect();
                let color = COLORS[g % COLORS.len()];
                app_row(ui, st, &of, color, &look);
                SeenWhat::App(of, color)
            }
            NoteLine::Note(n) => {
                let (note, body) = (&all[*n], &bodies[&all[*n].id]);
                note_row(ui, st, note, body, &look, now);
                SeenWhat::Note(note.clone(), body.clone())
            }
        };
        seen.push(SeenRow {
            id: ids[i],
            y: look.r.y - below.y,
            h: look.r.h,
            what,
        });
    }
    view.end(ui);
    st.ui.panels.seen = seen;
    st.ui.panels.rows = rows;
    st.ui.panels.bodies = bodies;
}

/// Las filas que ya no están entre `ids` se van hacia la derecha mientras se
/// apagan, de arriba abajo, también si las quitó otro programa.
fn sweep_out(ui: &mut Ui, st: &mut AppState, list: Rect, ids: &[u64]) {
    let p = &mut st.ui.panels;
    let gone = std::mem::take(&mut p.seen).into_iter().filter(|s| !ids.contains(&s.id));
    if ui.input.calm {
        p.going.clear();
    } else {
        let t0 = ui.now;
        p.going.extend(gone.enumerate().map(|(nth, row)| Going { row, nth, t0 }));
    }
    if p.going.is_empty() {
        return;
    }
    let left = |g: &Going| notchi_core::sweep::swept(g.nth, ui.now - g.t0);
    p.going.retain(|g| left(g).is_some());
    let all: Vec<_> = p.going.iter().filter_map(|g| Some((g.row.clone(), left(g)?))).collect();
    ui.request_anim();
    let now = st.wall as i64;
    ui.c.clip(list);
    for (row, (at, shown)) in all {
        let look = RowLook::going(Rect::new(list.x + at * SWEEP, list.y + row.y, list.w, row.h), shown);
        match row.what {
            SeenWhat::App(of, color) => app_row(ui, st, &of, color, &look),
            SeenWhat::Note(n, body) => note_row(ui, st, &n, &body, &look, now),
        }
    }
    ui.c.unclip();
}

enum NoteLine {
    App(usize),
    Note(usize),
}

/// El programa de los avisos que siguen: su icono, cuántos son y quitarlos.
fn app_row(ui: &mut Ui, st: &mut AppState, of: &[Note], color: Color, look: &RowLook) {
    let (r, n) = (look.r, &of[0]);
    let c = Point::new(r.x + 14.0, r.center().y);
    let key = match n.app_id.is_empty() {
        true => String::new(),
        false => format!("{}{}", notchi_core::shell_app::APPS_FOLDER, n.app_id),
    };
    app_icon(ui, st, &key, &n.app, c, 17.0, color, look.shown);
    let s = strong(11.5).color(palette::TEXT.mul_alpha(0.85 * look.shown));
    let w = ui.c.measure(&n.app, &s, r.w - 110.0).0;
    ui.c.text(&n.app, Rect::new(r.x + NOTE_X, r.y, r.w - 110.0, r.h), &s);
    if of.len() > 1 {
        let dim = line(11.0).color(palette::TEXT_FAINT.mul_alpha(look.shown)).tabular();
        let cr = Rect::new(r.x + NOTE_X + w + 7.0, r.y, 30.0, r.h);
        ui.c.text(&of.len().to_string(), cr, &dim);
    }
    let b = look.seen(Rect::new(r.right() - 28.0, r.center().y - 10.0, 20.0, 20.0));
    let id = wid_n("panel.app.x", wid(&key) ^ wid(&n.app));
    if ui.hovered(look.seen(r)) && ui.icon_button(id, b, Icon::Close, palette::TEXT_DIM, 10.0).clicked {
        st.cmd(Command::Panel(Do::Dismiss(of.iter().map(|n| n.id).collect())));
    }
}

fn note_row(ui: &mut Ui, st: &mut AppState, n: &Note, body: &(String, f32), look: &RowLook, now: i64) {
    let r = look.r;
    let hover = ui.hovered(look.seen(r));
    let open = ui.button(wid_n("panel.note", n.id as u64), look.seen(r)).clicked;
    let (x, top) = (r.x + NOTE_X, r.y + 6.0);
    let right = 58.0;
    let w = r.w - NOTE_X - 12.0;
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    look.text(ui, Rect::new(x, top, w - right, 16.0), |ui, r| {
        ui.c.text(title, r, &strong(12.5).color(palette::TEXT.mul_alpha(look.alpha)));
    });
    if body.1 > 0.0 {
        let s = body_style().color(palette::TEXT.mul_alpha(0.72 * look.alpha));
        ui.c.text(&body.0, Rect::new(x, top + 17.0, w, body.1 + 1.0), &s);
    }
    let corner = Rect::new(r.right() - 28.0, top - 2.0, 20.0, 20.0);
    if hover {
        let id = wid_n("panel.note.x", n.id as u64);
        if ui.icon_button(id, look.seen(corner), Icon::Close, palette::TEXT_DIM, 10.0).clicked {
            st.cmd(Command::Panel(Do::Dismiss(vec![n.id])));
            return;
        }
    } else if let Some(when) = ago(n.at, now).map(ago_text) {
        let dim = line(10.5).color(palette::TEXT_DIM.mul_alpha(look.alpha));
        let tr = Rect::new(r.right() - 12.0 - right, top + 1.0, right, 14.0);
        ui.c.text(&when, tr, &dim.right().tabular());
    }
    if open {
        st.cmd(Command::OpenNote {
            id: n.id,
            app: n.app_id.clone(),
        });
    }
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
    use notchi_core::panels::{News, Place, Playing, Quick, Wifi};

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
            devices: Some(vec![Device::default(); networks]),
            ..Default::default()
        }));
        d.take(News::Sound(Sound {
            outputs: (0..outputs).map(|_| Output::default()).collect(),
            apps: (0..apps).map(|_| Playing::default()).collect(),
            inputs: (0..outputs).map(|_| Output::default()).collect(),
            mic: Some(Mic::default()),
        }));
        d.take(News::More {
            quick: Quick {
                wifi: Some(Radio::On),
                night: Some(true),
                quiet: Some(false),
                ..Default::default()
            },
            power: Power {
                mode: Some(PowerMode::Balanced),
                left_s: None,
                brightness: Some(50),
                screens: vec![Default::default(); outputs],
                limit: Some(true),
                saver: Some(30),
                alone: false,
                ..Default::default()
            },
            tray: Some(vec![Default::default(); apps]),
        });
        d.take(News::Notes {
            notes: Notes::List((0..notes).map(|_| Note::default()).collect()),
            quiet: Some(false),
        });
        d
    }

    const ALL: [Kind; 11] = [
        Kind::More,
        Kind::Start,
        Kind::Network,
        Kind::Volume,
        Kind::Battery,
        Kind::Calendar,
        Kind::Notifications,
        Kind::Menu(Place::Start),
        Kind::Menu(Place::Volume),
        Kind::Menu(Place::Clock),
        Kind::Menu(Place::Security),
    ];

    #[test]
    fn every_panel_fits_where_the_planner_fits() {
        let typing = PanelsUi {
            typing: Some("Net 1".into()),
            choosing: Some(GearSide::In),
            ..Default::default()
        };
        let speakers = PanelsUi {
            choosing: Some(GearSide::Out),
            ..Default::default()
        };
        let devices = PanelsUi {
            devices: true,
            ..Default::default()
        };
        for p in [PanelsUi::default(), typing, speakers, devices] {
            for d in [Data::default(), data(0, 0, 0, 0), data(40, 9, 30, 200), data(9, 3, 9, 1)] {
                for k in ALL {
                    let h = height(k, &d, &p);
                    assert!((110.0..=400.0).contains(&h), "{k:?}: {h}");
                }
            }
        }
    }

    #[test]
    fn a_desktop_pc_shows_its_monitors_without_a_battery() {
        let of = |p: Power| Rows::of(&p).height();
        let screens = vec![Default::default(); 2];
        let laptop = of(Power {
            brightness: Some(50),
            screens: screens.clone(),
            ..Default::default()
        });
        assert_eq!(laptop, 48.0 + GAP + 3.0 * ROW + GAP + PILL, "una sola lista");
        let desktop = of(Power {
            screens,
            alone: true,
            ..Default::default()
        });
        assert_eq!(desktop, 2.0 * ROW + GAP + PILL);
    }

    #[test]
    fn the_devices_take_the_place_of_the_networks() {
        let mut p = PanelsUi::default();
        let mut n = data(3, 0, 0, 0).network.unwrap();
        assert!(!shows_devices(&n, &p));
        p.typing = Some("Net 1".into());
        p.secret.typing().push_str("long enough");
        p.look_at(true);
        assert!(shows_devices(&n, &p) && p.typing.is_none() && p.secret.show().is_empty());
        n.bluetooth = Some(Radio::Off);
        assert!(!shows_devices(&n, &p), "apagado no tiene qué enseñar");
        (n.bluetooth, n.wifi, p.devices) = (Some(Radio::On), Some(Radio::Off), false);
        assert!(shows_devices(&n, &p));
    }

    #[test]
    fn speakers_and_microphones_open_the_same_way_one_at_a_time() {
        let s = data(0, 3, 4, 0).sound.unwrap();
        let rows = |choosing| {
            let p = PanelsUi {
                choosing,
                ..Default::default()
            };
            let n = SoundRows::of(&s, &p);
            (n.outs, n.ins, n.apps)
        };
        assert_eq!(rows(None), (1, 1, 4));
        assert_eq!(rows(Some(GearSide::Out)), (3, 1, 0));
        assert_eq!(rows(Some(GearSide::In)), (1, 3, 0));
        // Con uno solo no hay nada que abrir.
        let one = data(0, 1, 2, 0).sound.unwrap();
        let p = PanelsUi {
            choosing: Some(GearSide::Out),
            ..Default::default()
        };
        assert_eq!((chosen(&one, &p), SoundRows::of(&one, &p).apps), (None, 2));
    }

    #[test]
    fn the_list_opens_downwards_from_the_one_in_use() {
        let mut list = data(0, 3, 0, 0).sound.unwrap().outputs;
        let ids: Vec<_> = list.iter().map(|o| o.id.clone()).collect();
        for (i, o) in list.iter_mut().enumerate() {
            o.current = i == 2;
        }
        let got: Vec<_> = in_use_first(&list).into_iter().map(|o| o.id).collect();
        assert_eq!(got, [&ids[2], &ids[0], &ids[1]].map(Clone::clone));
    }

    #[test]
    fn a_list_grows_the_notch_until_it_scrolls() {
        let height = |k, d: &Data| super::height(k, d, &PanelsUi::default());
        let h = |n| height(Kind::Network, &data(n, 0, 0, 0));
        assert_eq!(h(3) - h(2), ROW);
        assert_eq!(h(MAX_NETWORKS), h(MAX_NETWORKS + 10));
        assert!(
            height(Kind::Volume, &data(0, 1, 2, 0)) > height(Kind::Volume, &data(0, 0, 2, 0)),
            "una sola salida también dice su nombre"
        );
        assert_eq!(
            height(Kind::Notifications, &data(0, 0, 0, 40)),
            height(Kind::Notifications, &data(0, 0, 0, 90))
        );
    }
}
