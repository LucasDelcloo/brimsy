//! En el panel de la batería, la de los dispositivos inalámbricos: los del
//! mismo libro que la página Dispositivos, sin los ocultos. Si no hay
//! ninguno, el panel queda como siempre.

use super::{line, strong, Rows, BOTTOM, GAP, ROW, TOP};
use crate::commands::Command;
use crate::icons::Icon;
use crate::rows::even;
use crate::state::AppState;
use crate::ui::{wid, Ui};
use notchi_core::devices::{Device, Parts};
use notchi_core::geom::{palette, Point, Rect};
use notchi_core::panels::Kind;
use notchi_core::{i18n, t};

/// Las filas que se ven; con más, la lista se desliza.
const MAX: usize = 4;
/// Desde aquí, el porcentaje va en naranja.
const LOW: u8 = 20;

/// Los que tienen algo que enseñar, de menos a más batería.
pub fn list(st: &AppState) -> Vec<Device> {
    let s = &st.settings.devices;
    if !s.enabled {
        return Vec::new();
    }
    let mut all = st.devices.visible(&s.hidden);
    all.retain(|d| d.battery.is_some());
    all
}

/// Cuántas filas caben de `n` en `free` (dp): con tres monitores y todo lo
/// demás no queda sitio para las cuatro.
fn fits(n: usize, free: f32) -> usize {
    n.min(MAX).min((free / ROW).max(0.0) as usize)
}

fn rows_shown(st: &AppState) -> usize {
    // Con lo de la propia batería abierto no se ven.
    if super::health::shown(st.panels.power.as_ref(), &st.ui.panels) {
        return 0;
    }
    let rest = Rows::of(&st.panels.power.clone().unwrap_or_default()).sum();
    fits(list(st).len(), st.planner_size.1 - TOP - BOTTOM - super::foot(st) - rest - GAP)
}

fn block(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        n => GAP + n as f32 * ROW,
    }
}

/// Lo que crece con la lista el panel `kind`.
pub fn extra(kind: Kind, st: &AppState) -> f32 {
    if kind != Kind::Battery {
        return 0.0;
    }
    let rows = Rows::of(&st.panels.power.clone().unwrap_or_default());
    grown(&rows, rows_shown(st))
}

fn grown(rows: &Rows, shown: usize) -> f32 {
    match shown {
        0 => 0.0,
        n => (rows.sum() + block(n)).max(rows.height()) - rows.height(),
    }
}

/// Lo de cada auricular y el estuche, en corto.
fn parts_text(p: &Parts) -> String {
    let all = [
        (t!("Izq.", "L"), p.left),
        (t!("Der.", "R"), p.right),
        (t!("Estuche", "Case"), p.case),
    ];
    let each = all.iter().filter_map(|(name, v)| Some(format!("{name} {}", i18n::percent((*v)?))));
    each.collect::<Vec<_>>().join(" · ")
}

/// Dibuja la lista desde `y`, con su hueco encima, y devuelve lo que ocupa.
pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect, y: f32) -> f32 {
    // Con el notch abierto un buen rato, lo leído al abrirlo ya es viejo.
    if st.settings.devices.enabled && notchi_core::devices::schedule::stale(st.devices_round_s, ui.now) {
        st.devices_round_s = Some(ui.now);
        st.cmd(Command::RefreshDevices);
    }
    let shown = rows_shown(st);
    if shown == 0 {
        return 0.0;
    }
    let all = list(st);
    let edges = even(all.len(), ROW);
    let ids: Vec<u64> = all.iter().map(|d| wid(&d.id.0)).collect();
    let mut rows = std::mem::take(&mut st.ui.panels.wireless);
    rows.arrange(&ids, &edges, ui.now);
    let r = Rect::new(area.x, y + GAP, area.w, shown as f32 * ROW);
    // Solo informan: nada que resaltar.
    let view = rows.begin(ui, r, ROW, &edges, |_| false);
    for (i, d) in all.iter().enumerate() {
        if let Some(look) = view.row(i) {
            row(ui, d, &look);
        }
    }
    view.end(ui);
    st.ui.panels.wireless = rows;
    block(shown)
}

fn row(ui: &mut Ui, d: &Device, look: &crate::rows::RowLook) {
    let Some(b) = d.battery else { return };
    let alpha = look.alpha * if d.asleep { 0.45 } else { 1.0 };
    let (r, cy) = (look.r, look.r.center().y);
    let icon = crate::activities::device_icon(d.kind);
    let at = Point::new(r.x + 10.0, cy);
    ui.c.icon(icon, Rect::from_center(at, 16.0, 16.0), palette::TEXT.mul_alpha(alpha));

    let charging = b.charging == Some(true);
    let color = if b.percent <= LOW && !charging {
        palette::ORANGE
    } else {
        palette::TEXT_DIM
    };
    let pct = Rect::new(r.right() - 40.0, r.y, 40.0, ROW);
    let s = line(12.0).color(color.mul_alpha(alpha)).tabular().right();
    ui.c.text(&i18n::percent(b.percent), pct, &s);
    let mut right = pct.x;
    if charging {
        let at = Point::new(right - 4.0, cy);
        ui.c.icon(Icon::Bolt, Rect::from_center(at, 11.0, 11.0), palette::GREEN.mul_alpha(alpha));
        right -= 14.0;
    }
    let parts = parts_text(&d.parts);
    if !parts.is_empty() {
        let s = line(11.0).color(palette::TEXT_FAINT.mul_alpha(alpha)).right();
        let w = ui.c.measure(&parts, &s, r.w * 0.5).0 + 2.0;
        ui.c.text(&parts, Rect::new(right - 6.0 - w, r.y, w, ROW), &s);
        right -= w + 6.0;
    }
    let name = Rect::new(r.x + 34.0, r.y, right - 10.0 - r.x - 34.0, ROW);
    look.text(ui, name, |ui, r| {
        ui.c.text(&d.name, r, &strong(12.5).color(palette::TEXT.mul_alpha(alpha)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::panels::PILL;
    use notchi_core::devices::{Battery, DeviceId, DeviceKind, DeviceReading, Source};
    use notchi_core::panels::{Power, PowerMode};

    fn with(levels: &[Option<u8>]) -> AppState {
        let mut st = AppState::new(Default::default(), Default::default());
        st.settings.devices.enabled = true;
        for (i, p) in levels.iter().enumerate() {
            let r = DeviceReading {
                id: DeviceId(format!("ctr:{i}")),
                source: Source::Vendor,
                name: format!("Mouse {i}"),
                kind: DeviceKind::Mouse,
                battery: p.map(|percent| Battery { percent, charging: None }),
                parts: Default::default(),
                asleep: false,
                link: Default::default(),
            };
            st.devices.upsert(r, 1.0);
        }
        st
    }

    #[test]
    fn the_hidden_and_the_unknown_are_not_listed() {
        let mut st = with(&[Some(80), Some(10), None, Some(50)]);
        st.settings.devices.hidden.push("ctr:3".into());
        let names: Vec<String> = list(&st).into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["Mouse 1", "Mouse 0"]);
        st.settings.devices.enabled = false;
        assert!(list(&st).is_empty());
    }

    #[test]
    fn the_panel_grows_with_the_list_up_to_four_rows() {
        let grows = |n: usize| extra(Kind::Battery, &with(&vec![Some(50); n]));
        assert_eq!(grows(0), 0.0);
        assert_eq!(grows(1), GAP + ROW);
        assert_eq!(grows(4), GAP + 4.0 * ROW);
        assert_eq!(grows(9), grows(4));
        assert_eq!(extra(Kind::Volume, &with(&[Some(50)])), 0.0);
    }

    #[test]
    fn a_desktop_pc_lists_them_too() {
        let mut st = with(&[Some(50), Some(60)]);
        st.panels.power = Some(Power {
            alone: true,
            ..Default::default()
        });
        let rows = Rows::of(st.panels.power.as_ref().unwrap());
        let inside = rows.height() + extra(Kind::Battery, &st);
        assert_eq!(inside, 2.0 * ROW + GAP + PILL, "la lista, y debajo el botón");
    }

    #[test]
    fn it_never_grows_past_the_window() {
        let mut st = with(&[Some(50); 9]);
        st.panels.power = Some(Power {
            mode: Some(PowerMode::Balanced),
            brightness: Some(50),
            screens: vec![Default::default(); 3],
            limit: Some(true),
            ..Default::default()
        });
        let h = crate::pages::panels::height(Kind::Battery, &st.panels, &st.ui.panels);
        assert!(h + extra(Kind::Battery, &st) <= st.planner_size.1);
        assert_eq!((fits(9, 200.0), fits(9, 65.0), fits(9, -5.0)), (4, 2, 0));
    }

    #[test]
    fn each_earbud_says_its_own() {
        let p = |left, right, case| parts_text(&Parts { left, right, case });
        assert_eq!(p(None, None, None), "");
        let all = p(Some(80), Some(75), Some(40));
        assert_eq!(all.matches(" · ").count(), 2);
        assert!(all.contains("Izq. 80") && all.contains("Estuche 40"), "{all}");
    }
}
