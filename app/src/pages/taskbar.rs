//! La fila de la barra de tareas en lo alto de las páginas: Inicio y, a la
//! derecha, los iconos del sistema, el reloj y la campana, como las dos islas
//! de Rusty Files. La red, el sonido, la batería, el reloj y los avisos abren
//! su panel en el propio notch; lo demás, el del dock.

use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::rusty_dock::Panel;
use crate::state::AppState;
use crate::ui::{wid, wid_n, Ui};
use crate::winfmt;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::microphone::{Dot, DOT_R};
use notchi_core::panels::Kind;
use notchi_core::t;
use notchi_core::taskbar_row::{badge, layout, volume_after, Button, Fit, Layout, USUAL};
use notchi_core::wave::Wave;

const ICON: f32 = 15.0;
/// La onda bajo el puntero, más suave que la de los iconos de página: aquí
/// están pegados.
const WAVE_GROW: f32 = 0.16;
const WAVE_REACH: f32 = 22.0;
/// Las dos líneas del reloj, casi iguales como en el dock.
const TIME: f32 = 10.5;
const DATE: f32 = 9.5;
const CLOCK_PAD: f32 = 5.0;
/// El número sobre la campana.
const BADGE_H: f32 = 11.0;

fn time_style() -> TextStyle {
    TextStyle::new(TIME).tabular().right()
}

fn date_style() -> TextStyle {
    TextStyle::new(DATE).color(palette::TEXT_DIM).tabular().right()
}

const START: u64 = 0;
const CHEVRON: u64 = 1;
const CLOCK: u64 = 2;
const BELL: u64 = 3;
const MIC: u64 = 4;
const BUTTONS: u64 = 10;
/// Lo que tarda el número de la campana en salir o irse (s).
const BADGE_S: f64 = 0.18;

/// Si el PC tiene batería.
fn own_battery(st: &AppState) -> bool {
    st.power.has_battery && st.power.percent.is_some()
}

/// En un PC sin batería, el dispositivo inalámbrico al que menos le queda: su
/// icono ocupa el sitio de la batería y abre el mismo panel.
fn gadget(st: &AppState) -> Option<notchi_core::devices::Device> {
    if own_battery(st) {
        return None;
    }
    super::panels::wireless::list(st).into_iter().next()
}

/// Si la fila tiene ahora el icono que abre `kind`.
pub fn shows(st: &AppState, kind: notchi_core::panels::Kind) -> bool {
    let all = st.dock_row.as_ref().map_or(&USUAL[..], |r| &r.buttons);
    match kind {
        Kind::Battery if !own_battery(st) && gadget(st).is_none() => false,
        Kind::Network | Kind::Volume | Kind::Battery => all.iter().any(|b| Panel::Button(*b).own() == Some(kind)),
        _ => true,
    }
}

/// Si `id` es un icono de la fila con su propio menú.
pub fn has_menu(id: crate::ui::WidgetId) -> bool {
    let buttons = USUAL.iter().chain([&Button::Eject]).map(|b| BUTTONS + *b as u64);
    [START, CLOCK, BELL].into_iter().chain(buttons).any(|n| wid_n("bar.item", n) == id)
}

/// Lo que dice el rótulo de cada icono; en el del sonido, también quién
/// escucha o mira.
fn tip_for(st: &AppState, panel: Panel) -> String {
    let mut text = name_for(st, panel);
    if panel == Panel::Button(Button::Volume) {
        for (what, who) in super::panels::in_use(st) {
            text.push_str(&format!(", {what}: {who}"));
        }
    }
    text
}

fn name_for(st: &AppState, panel: Panel) -> String {
    use notchi_core::i18n::percent;
    use notchi_core::tf;
    let count = st.notes_waiting();
    match panel {
        Panel::Tray => t!("Más", "More").into(),
        Panel::Button(Button::Volume) if st.volume.known && st.volume.muted => t!("Volumen: en silencio", "Volume: muted").into(),
        Panel::Button(Button::Volume) if st.volume.known => {
            tf!("Volumen: {}", "Volume: {}", percent((st.volume.level * 100.0).round() as u8))
        }
        Panel::Button(Button::Battery) => {
            if let Some((d, b)) = gadget(st).and_then(|d| d.battery.map(|b| (d, b))) {
                return format!("{}: {}", d.name, percent(b.percent));
            }
            let p = percent(st.power.percent.unwrap_or(0));
            match st.power {
                b if b.charging => tf!("Batería: {}, cargando", "Battery: {}, charging", p),
                b if b.ac_online => tf!("Batería: {}, enchufada", "Battery: {}, plugged in", p),
                _ => tf!("Batería: {}", "Battery: {}", p),
            }
        }
        Panel::Button(Button::Network) => match (&st.online, &st.wifi_name) {
            (Some((false, _)), _) => t!("Sin Internet", "No internet").into(),
            (_, Some(name)) => name.clone(),
            (Some((true, false)), None) => t!("Conectado por cable", "Connected by cable").into(),
            _ => super::menu::title(notchi_core::panels::Place::Network).into(),
        },
        Panel::Calendar => winfmt::date_long(&st.local, st.settings.date_format),
        Panel::Notifications if count > 0 => tf!("Avisos: {}", "Notifications: {}", count),
        p => p.menu().map(super::menu::title).unwrap_or_default().into(),
    }
}

/// Dibuja la fila centrada en `cy` y atiende sus clics. Devuelve dónde ha
/// quedado cada cosa.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, cy: f32, wave: &mut Wave) -> Layout {
    let row = st.dock_row.clone();
    let mut buttons = row.as_ref().map_or_else(|| USUAL.to_vec(), |r| r.buttons.clone());
    let gadget = gadget(st);
    if !own_battery(st) && gadget.is_none() {
        buttons.retain(|b| *b != Button::Battery);
    }
    let time = winfmt::time_short(&st.local, st.settings.time_format);
    let date = winfmt::date_short(&st.local);
    let style = st.battery_style();
    let w =
        ui.c.measure(&time, &time_style(), 120.0)
            .0
            .max(ui.c.measure(&date, &date_style(), 120.0).0);
    let l = layout(Fit {
        body,
        cy,
        aside: if st.settings.dnd { super::header::MOON } else { 0.0 },
        mic: st.mic_dot().is_some(),
        buttons: &buttons,
        battery_w: crate::battery::width(style),
        clock_w: w.ceil() + 2.0 * CLOCK_PAD,
        search: st.settings.taskbar_search,
    });

    let calm = ui.input.calm;
    let zone = Rect::new(body.x, l.start.y, body.w, l.start.h);
    let to = ui.input.mouse.filter(|m| !calm && zone.contains(*m)).map(|m| m.x);
    if wave.step(to, ui.now, calm) {
        ui.request_anim();
    }
    let count = badge(st.notes_waiting());
    // Sin avisos se encoge hasta irse, aún con su último número.
    let on = ui.ease(wid("bar.badge"), 0.0, if count.is_some() { 1.0 } else { 0.0 }, BADGE_S);
    if count.is_some() {
        st.ui.header.badge = count;
    }
    let count = st.ui.header.badge.clone().filter(|_| on > 0.0);
    let mut open = None;
    let mut menu = None;
    let shown = st.panel;
    let tips = &*st;
    let mut press = |ui: &mut Ui, id: u64, r: Rect, panel: Panel, draw: &mut dyn FnMut(&mut Ui, Point, Color)| {
        let id = wid_n("bar.item", id);
        let resp = ui.button(id, r);
        let on = shown.is_some() && (shown == panel.own() || shown == panel.menu().map(Kind::Menu));
        // Con su panel abierto, el rótulo solo estorbaría.
        if !on {
            crate::tips::tip(ui, id, r, || tip_for(tips, panel));
        }
        let near = wave.near(r.center().x, WAVE_REACH);
        let outer = ui.c.save_transform();
        ui.c.fill_rrect(
            Rect::from_center(r.center(), r.w, 24.0),
            7.0,
            if resp.pressed {
                palette::SURFACE_PRESSED
            } else if on {
                palette::SURFACE_HOVER
            } else if resp.hovered {
                palette::SURFACE
            } else {
                Color::white(0.0)
            },
        );
        if !calm {
            ui.c.scale_about(r.center(), (1.0 + WAVE_GROW * near) * if resp.pressed { 0.94 } else { 1.0 });
        }
        draw(ui, r.center(), Color::lerp(palette::TEXT.mul_alpha(0.86), palette::TEXT, near));
        ui.c.restore_transform(outer);
        if resp.clicked {
            open = Some(panel);
        }
        if resp.rclicked {
            menu = panel.menu();
        }
    };
    let icon = |i: Icon| move |ui: &mut Ui, c: Point, color: Color| ui.c.icon(i, Rect::from_center(c, ICON, ICON), color);

    press(ui, START, l.start, Panel::Start, &mut icon(Icon::Windows));
    press(ui, CHEVRON, l.chevron, Panel::Tray, &mut |ui, c, color| {
        ui.c.icon(Icon::ChevronDown, Rect::from_center(c, 12.0, 12.0), color)
    });
    let power = st.power;
    for (b, r) in &l.buttons {
        let id = BUTTONS + *b as u64;
        let panel = Panel::Button(*b);
        match b {
            Button::Battery => press(ui, id, *r, panel, &mut |ui, c, color| match &gadget {
                Some(d) => icon(crate::activities::device_icon(d.kind))(ui, c, color),
                None => crate::battery::draw(ui, &power, style, c),
            }),
            Button::Eject => press(ui, id, *r, panel, &mut icon(Icon::Eject)),
            Button::Security => press(ui, id, *r, panel, &mut icon(Icon::Shield)),
            Button::Network => press(ui, id, *r, panel, &mut icon(network_icon(st))),
            Button::Volume => press(ui, id, *r, panel, &mut |ui, c, color| {
                icon(volume_icon(st))(ui, c, color);
                // El del micrófono va aparte: se pulsa.
                if !st.in_use.camera.is_empty() {
                    ui.c.fill_circle(Point::new(c.x, c.y + 11.0), DOT_R, palette::GREEN);
                }
            }),
        }
    }
    if let Some(x) = l.separator {
        ui.c.line(Point::new(x, cy - 8.0), Point::new(x, cy + 8.0), Color::white(0.16), 1.0);
    }
    press(ui, CLOCK, l.clock, Panel::Calendar, &mut |ui, c, _| {
        let r = |y: f32, h: f32| Rect::new(l.clock.x, c.y + y, l.clock.w - CLOCK_PAD, h);
        ui.c.text(&time, r(-12.5, 13.0), &time_style());
        ui.c.text(&date, r(0.0, 12.5), &date_style());
    });
    press(ui, BELL, l.bell, Panel::Notifications, &mut |ui, c, color| {
        ui.c.icon(Icon::Bell, Rect::from_center(c, ICON, ICON), color);
        if let Some(n) = &count {
            let s = TextStyle::new(if n.len() > 2 { 7.0 } else { 8.0 })
                .weight(Weight::Semibold)
                .tabular()
                .center()
                .color(palette::ON_ACCENT);
            let w = (ui.c.measure(n, &s, 40.0).0 + 4.0).max(BADGE_H);
            // En la esquina, y crece hacia fuera: la campana se sigue viendo.
            let r = Rect::new(c.x + 0.5, c.y - 12.0, w, BADGE_H);
            let outer = ui.c.save_transform();
            ui.c.scale_about(r.center(), 0.4 + 0.6 * on);
            ui.c.fill_rrect(r, BADGE_H / 2.0, palette::FOCUS.mul_alpha(on));
            ui.c.text(n, r, &s.color(palette::ON_ACCENT.mul_alpha(on)));
            ui.c.restore_transform(outer);
        }
    });
    if let Some((r, dot)) = l.mic.zip(st.mic_dot()) {
        let id = wid_n("bar.item", MIC);
        let r = Rect::from_center(r.center(), r.w, 24.0);
        crate::tips::tip(ui, id, r, || super::panels::mic_text(dot == Dot::Muted).into());
        let resp = ui.tile(id, r, 7.0, Color::white(0.0), |ui, _| match dot {
            Dot::Live => ui.c.fill_circle(r.center(), 3.0, palette::ORANGE),
            Dot::Muted => ui.c.icon(Icon::MicOff, Rect::from_center(r.center(), ICON, ICON), palette::RED),
        });
        if resp.clicked {
            st.cmd(Command::PressMic);
        }
    }
    if let Some(r) = l.search {
        let resp = ui.button(wid("bar.search"), r);
        let fill = if resp.hovered { palette::SURFACE_HOVER } else { palette::SURFACE };
        ui.c.fill_rrect(r, r.h / 2.0, fill);
        let at = Point::new(r.x + 13.0, r.center().y);
        ui.c.icon(Icon::Search, Rect::from_center(at, 11.0, 11.0), palette::TEXT_DIM);
        let s = TextStyle::new(11.0).color(palette::TEXT_DIM);
        ui.c.text(t!("Buscar", "Search"), Rect::new(r.x + 23.0, r.y, r.w - 31.0, r.h), &s);
        if resp.clicked {
            open = Some(Panel::Search);
        }
    }
    if let Some(p) = open {
        st.cmd(Command::OpenPanel(p));
    }
    if let Some(p) = menu {
        st.cmd(Command::OpenMenu(p));
    }
    // La rueda sobre el altavoz: el volumen.
    if let Some((_, r)) = l.buttons.iter().find(|b| b.0 == Button::Volume) {
        let notches = ui.wheel_in(*r);
        if notches != 0.0 && st.volume.known {
            let level = volume_after(st.volume.level, notches);
            if st.volume.muted && notches > 0.0 {
                st.cmd(Command::SetMute(false));
            }
            st.cmd(Command::SetVolume(level));
        }
    }
    l
}

fn network_icon(st: &AppState) -> Icon {
    match st.online {
        Some((false, _)) => Icon::WifiOff,
        Some((true, false)) => Icon::Wired,
        _ => Icon::Wifi,
    }
}

fn volume_icon(st: &AppState) -> Icon {
    match st.volume {
        v if v.known && (v.muted || v.level <= 0.0) => Icon::VolumeMute,
        v if v.known && v.level < 0.5 => Icon::VolumeLow,
        _ => Icon::Volume,
    }
}
