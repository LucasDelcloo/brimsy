//! Lo que sale con el clic derecho en un icono de la fila: el notch crece y
//! enseña las páginas y herramientas de Windows de ese icono. En Inicio, las de
//! su menú de siempre y los botones de apagado.

use crate::commands::Command;
use crate::gfx::TextStyle;
use crate::icons::Icon;
use crate::pc::Act;
use crate::shell::Uri;
use crate::state::AppState;
use crate::ui::{wid_n, PillStyle, Ui};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::panels::Place;
use notchi_core::t;

const ROW: f32 = 32.0;
const GAP: f32 = 6.0;
const POWER: f32 = 30.0;
/// Lo que espera el segundo clic de lo que cierra los programas.
const ARMED_S: f64 = 4.0;

type Entry = (&'static str, Icon, Uri);

fn entries(p: Place) -> Vec<Entry> {
    match p {
        Place::Start => vec![
            (t!("Aplicaciones instaladas", "Installed apps"), Icon::Grid, Uri::Apps),
            (t!("Administrador de tareas", "Task Manager"), Icon::Activity, Uri::TaskManager),
            (t!("Configuración", "Settings"), Icon::Gear, Uri::Settings),
            (t!("Terminal", "Terminal"), Icon::Terminal, Uri::Terminal),
            (t!("Explorador de archivos", "File Explorer"), Icon::Folder, Uri::Files),
            (t!("Ejecutar", "Run"), Icon::Play, Uri::Run),
            (
                t!("Administrador de dispositivos", "Device Manager"),
                Icon::Sliders,
                Uri::DeviceManager,
            ),
            (t!("Administración de discos", "Disk Management"), Icon::Disk, Uri::Disks),
            (t!("Acerca de este PC", "About this PC"), Icon::Monitor, Uri::About),
            (t!("Windows Update", "Windows Update"), Icon::Reset, Uri::Update),
        ],
        Place::Network => vec![
            (t!("Ajustes de red", "Network settings"), Icon::Gear, Uri::Network),
            (t!("Redes disponibles", "Available networks"), Icon::Wifi, Uri::Networks),
            (t!("Dispositivos Bluetooth", "Bluetooth devices"), Icon::Bluetooth, Uri::Bluetooth),
            (t!("VPN", "VPN"), Icon::Shield, Uri::Vpn),
        ],
        Place::Volume => vec![
            (t!("Ajustes de sonido", "Sound settings"), Icon::Gear, Uri::Sound),
            (t!("Mezclador de volumen", "Volume mixer"), Icon::Sliders, Uri::Mixer),
            (t!("Panel de sonido clásico", "Classic sound panel"), Icon::Volume, Uri::SoundPanel),
            (t!("Permisos del micrófono", "Microphone access"), Icon::Mic, Uri::MicAccess),
        ],
        Place::Battery => vec![
            (t!("Ajustes de energía", "Power settings"), Icon::Gear, Uri::Power),
            (t!("Uso de la batería", "Battery usage"), Icon::Battery, Uri::BatteryUsage),
            (t!("Pantalla", "Display"), Icon::Monitor, Uri::Display),
            (t!("Planes de energía", "Power plans"), Icon::Bolt, Uri::PowerPlans),
        ],
        Place::Security => vec![
            (t!("Seguridad de Windows", "Windows Security"), Icon::Shield, Uri::Security),
            (t!("Windows Update", "Windows Update"), Icon::Reset, Uri::Update),
        ],
        Place::Eject => vec![
            (t!("Explorador de archivos", "File Explorer"), Icon::Folder, Uri::Files),
            (t!("Administración de discos", "Disk Management"), Icon::Disk, Uri::Disks),
        ],
        Place::Clock => vec![
            (t!("Fecha y hora", "Date and time"), Icon::Clock, Uri::DateTime),
            (t!("Idioma y región", "Language and region"), Icon::Keyboard, Uri::Region),
        ],
        Place::Bell => vec![
            (t!("Ajustes de avisos", "Notification settings"), Icon::Bell, Uri::Notices),
            (t!("Concentración", "Focus"), Icon::Moon, Uri::Focus),
        ],
    }
}

pub fn height(p: Place) -> f32 {
    let rows = entries(p).len().div_ceil(2) as f32;
    let power = if p == Place::Start { GAP * 2.0 + POWER } else { 0.0 };
    // Con una sola fila, el notch no se queda más bajo que una página.
    (rows * ROW + power).max(52.0)
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect, p: Place) {
    let w = (area.w - GAP) / 2.0;
    for (i, (label, icon, page)) in entries(p).into_iter().enumerate() {
        let r = Rect::new(area.x + (i % 2) as f32 * (w + GAP), area.y + (i / 2) as f32 * ROW, w, ROW - 2.0);
        let resp = ui.button(wid_n("menu.item", i as u64), r);
        let fill = match resp {
            r if r.pressed => palette::SURFACE_PRESSED,
            r if r.hovered => palette::SURFACE_HOVER,
            _ => Color::white(0.0),
        };
        ui.c.fill_rrect(r, 9.0, fill);
        let c = Point::new(r.x + 17.0, r.center().y);
        let ink = if resp.hovered { palette::TEXT } else { palette::TEXT_DIM };
        ui.c.icon(icon, Rect::from_center(c, 15.0, 15.0), ink);
        ui.c.text(label, Rect::new(r.x + 34.0, r.y, r.w - 40.0, r.h), &TextStyle::new(12.5));
        if resp.clicked {
            st.cmd(Command::OpenUri(page));
        }
    }
    if p == Place::Start {
        power(ui, st, Rect::new(area.x, area.bottom() - POWER, area.w, POWER));
    }
}

/// Bloquear, suspender, reiniciar y apagar, con una raya encima.
pub fn power(ui: &mut Ui, st: &mut AppState, r: Rect) {
    ui.c.line(
        Point::new(r.x, r.y - GAP),
        Point::new(r.right(), r.y - GAP),
        Color::white(0.08),
        1.0,
    );
    let all = [
        (Act::Lock, t!("Bloquear", "Lock"), Icon::Lock),
        (Act::Sleep, t!("Suspender", "Sleep"), Icon::Moon),
        (Act::Restart, t!("Reiniciar", "Restart"), Icon::Reset),
        (Act::ShutDown, t!("Apagar", "Shut down"), Icon::Power),
    ];
    let armed = st.ui.panels.armed.filter(|a| ui.now < a.1).map(|a| a.0);
    if armed.is_some() {
        // Para que se olvide a su hora.
        ui.request_live_fps(10.0);
    }
    let w = (r.w - 3.0 * GAP) / 4.0;
    for (i, (act, label, icon)) in all.into_iter().enumerate() {
        let b = Rect::new(r.x + i as f32 * (w + GAP), r.y, w, r.h);
        let sure = armed == Some(act);
        let (label, icon, style) = match sure {
            true => (t!("¿Seguro?", "Sure?"), None, PillStyle::Primary(palette::RED)),
            false => (label, Some(icon), PillStyle::Neutral),
        };
        if !ui.pill(wid_n("menu.power", i as u64), b, label, icon, style).clicked {
            continue;
        }
        if act.asks_twice() && !sure {
            st.ui.panels.armed = Some((act, ui.now + ARMED_S));
        } else {
            st.cmd(Command::Pc(act));
        }
    }
}

/// El nombre de lo que se abre, para el rótulo de la fila.
pub fn title(p: Place) -> &'static str {
    match p {
        Place::Start => t!("Inicio", "Start"),
        Place::Network => t!("Red", "Network"),
        Place::Volume => t!("Volumen", "Volume"),
        Place::Battery => t!("Batería", "Battery"),
        Place::Security => t!("Seguridad de Windows", "Windows Security"),
        Place::Eject => t!("Expulsar", "Eject"),
        Place::Clock => t!("Calendario", "Calendar"),
        Place::Bell => t!("Avisos", "Notifications"),
    }
}
