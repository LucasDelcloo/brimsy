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

/// Dibuja la fila centrada en `cy` y atiende sus clics. Devuelve dónde ha
/// quedado cada cosa.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, cy: f32, wave: &mut Wave) -> Layout {
    let row = st.dock_row.clone();
    let mut buttons = row.as_ref().map_or_else(|| USUAL.to_vec(), |r| r.buttons.clone());
    if !st.power.has_battery || st.power.percent.is_none() {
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
    let mut open = None;
    let shown = st.panel;
    let mut press = |ui: &mut Ui, id: u64, r: Rect, panel: Panel, draw: &mut dyn FnMut(&mut Ui, Point, Color)| {
        let resp = ui.button(wid_n("bar.item", id), r);
        let near = wave.near(r.center().x, WAVE_REACH);
        let outer = ui.c.save_transform();
        ui.c.fill_rrect(
            Rect::from_center(r.center(), r.w, 24.0),
            7.0,
            if resp.pressed {
                palette::SURFACE_PRESSED
            } else if shown.is_some() && shown == panel.own() {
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
    };
    let icon = |i: Icon| move |ui: &mut Ui, c: Point, color: Color| ui.c.icon(i, Rect::from_center(c, ICON, ICON), color);

    press(ui, 0, l.start, Panel::Start, &mut icon(Icon::Windows));
    press(ui, 1, l.chevron, Panel::Tray, &mut |ui, c, color| {
        ui.c.icon(Icon::ChevronDown, Rect::from_center(c, 12.0, 12.0), color)
    });
    let power = st.power;
    for (b, r) in &l.buttons {
        let id = 10 + *b as u64;
        let panel = Panel::Button(*b);
        match b {
            Button::Battery => press(ui, id, *r, panel, &mut |ui, c, _| crate::battery::draw(ui, &power, style, c)),
            Button::Eject => press(ui, id, *r, panel, &mut icon(Icon::Eject)),
            Button::Security => press(ui, id, *r, panel, &mut icon(Icon::Shield)),
            Button::Network => press(ui, id, *r, panel, &mut icon(network_icon(st))),
            Button::Volume => press(ui, id, *r, panel, &mut icon(volume_icon(st))),
        }
    }
    if let Some(x) = l.separator {
        ui.c.line(Point::new(x, cy - 8.0), Point::new(x, cy + 8.0), Color::white(0.16), 1.0);
    }
    press(ui, 2, l.clock, Panel::Calendar, &mut |ui, c, _| {
        let r = |y: f32, h: f32| Rect::new(l.clock.x, c.y + y, l.clock.w - CLOCK_PAD, h);
        ui.c.text(&time, r(-12.5, 13.0), &time_style());
        ui.c.text(&date, r(0.0, 12.5), &date_style());
    });
    let count = row.as_ref().and_then(|r| badge(r.notifications));
    press(ui, 3, l.bell, Panel::Notifications, &mut |ui, c, color| {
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
            ui.c.fill_rrect(r, BADGE_H / 2.0, palette::FOCUS);
            ui.c.text(n, r, &s);
        }
    });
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
