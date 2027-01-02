//! Lo que hay en cada sección de la ventana de ajustes (spec de ajustes,
//! 5.3; D108). Cada sección dibuja sus tarjetas de arriba abajo sobre un
//! `Panel` y cambia una copia de los ajustes; `draw` devuelve la copia si
//! algo cambió.

use super::controls::{
    bare_switch, card_box, choice_tile, dropdown, go_button, link_button, link_row, row, segmented, slider, speaker, stepper,
    toggle_switch, value_text, Ctl, CtlKey, SWITCH_LABEL_W,
};
use super::{sidebar, Section};
use notchi_core::i18n::Text;
use notchi_core::{t, tf};

mod about;
mod agents;
pub(super) mod calendar;
mod general;
pub(super) mod news;
pub mod reset;
pub mod shortcuts;
mod style_controls;
mod taskbar;
mod updates;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::pages::PageKind;
use crate::ui::{wid, wid_n, CursorKind, FieldLook, Ui};
use crate::window::Display;
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::glass::GlassOff;
use notchi_core::pomodoro::{phase_name, Phase, Preset};
use notchi_core::settings::{
    choose_monitor, BatteryStyle, ClosedBattery, DateFormat, MonitorChoice, Settings, Style, TimeFormat, MASCOT_AFTER_OPTIONS,
    PHASE_NAME_MAX,
};
use notchi_core::settings_layout::{fit_monitors, lay_out, water_hour_ranges, CardSpec, RowKind, PAD, ROW_GAP};

mod mascots;
pub(super) mod own_tools;
pub use mascots::kind_name;

/// Anchos del control a la derecha de cada fila.
const SWITCH_W: f32 = 40.0 + 12.0 + SWITCH_LABEL_W;
const STEPPER_W: f32 = 180.0;
/// De las listas desplegables: lo justo para la opción más larga, para que la
/// explicación quepa también con la ventana en su ancho mínimo.
const SEGMENTED_W: f32 = 190.0;
const SLIDER_W: f32 = 200.0;
const LINK_W: f32 = 200.0;
const FIELD_W: f32 = 200.0;
/// En la lista de páginas: las flechas de mover una (D128), el botón que baja
/// a sus ajustes y el hueco entre este y el interruptor.
const MOVE_W: f32 = 56.0;
const GO_W: f32 = 112.0;
const GO_GAP: f32 = 16.0;
/// Alto del dibujo de los monitores y de la miniatura del estilo.
const MONITORS_H: f32 = 170.0;
const STYLE_H: f32 = 112.0;
/// Una tarjeta de casillas con su nombre debajo.
const TILES_H: f32 = 98.0;
/// Los altavoces, uno por sonido, bajo su título.
const LISTEN_H: f32 = 86.0;
/// Lo que queda libre bajo la última tarjeta de una sección.
const BOTTOM: f32 = 24.0;

// Los huecos: lo de un grupo va seguido, como las filas de una tarjeta, y solo
// delante de un rótulo hay más sitio. Un hueco mayor quiere decir otra cosa.
const HEADER_GAP: f32 = 22.0;
/// De una tarjeta a su nota, y de la nota a la tarjeta siguiente.
const NOTE_UP: f32 = 8.0;
const NOTE_DOWN: f32 = 12.0;

/// Lo último que se dibujó: de ahí sale el hueco de lo siguiente.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    Nothing,
    Card,
    Note,
}

/// El panel derecho mientras se dibuja: su borde izquierdo, su ancho y dónde
/// acaba lo último (ya con el desplazamiento restado).
struct Panel {
    x: f32,
    w: f32,
    y: f32,
    last: Last,
}

/// Lo que se meten hacia dentro las filas que guarda otra.
const INDENT: f32 = 24.0;

impl Panel {
    /// El hueco de delante de una tarjeta.
    fn before_card(&mut self) {
        self.y += match self.last {
            Last::Nothing => 0.0,
            Last::Card => ROW_GAP,
            Last::Note => NOTE_DOWN,
        };
        self.last = Last::Card;
    }

    /// Una tarjeta con estas filas; devuelve la caja de cada una.
    fn card(&mut self, ui: &mut Ui, ctl: &mut Ctl, rows: &[RowKind]) -> Vec<Rect> {
        self.card_told(ui, ctl, rows, &[])
    }

    /// Lo mismo, con una explicación más larga en las filas que la necesiten
    /// ("" en las demás): se despliega con un clic en la fila.
    fn card_told(&mut self, ui: &mut Ui, ctl: &mut Ctl, rows: &[RowKind], more: &[&'static str]) -> Vec<Rect> {
        self.card_from(ui, ctl, rows, more, 0.0)
    }

    /// Lo mismo, en filas con icono: la explicación empieza bajo el título.
    fn card_told_icons(&mut self, ui: &mut Ui, ctl: &mut Ctl, rows: &[RowKind], more: &[&'static str]) -> Vec<Rect> {
        self.card_from(ui, ctl, rows, more, super::controls::ICON_STEP)
    }

    fn card_from(&mut self, ui: &mut Ui, ctl: &mut Ctl, rows: &[RowKind], more: &[&'static str], indent: f32) -> Vec<Rect> {
        if rows.is_empty() {
            return Vec::new();
        }
        self.before_card();
        let spec = CardSpec {
            rows: rows.to_vec(),
            footer_lines: 0,
        };
        let (mut rows, _, _) = lay_out(&[spec], self.w, self.y);
        let rows: Vec<Rect> = rows.remove(0).into_iter().map(|r| r.offset(self.x, 0.0)).collect();
        let (rows, end) = ctl.told(ui, &rows, more, indent);
        self.y = end;
        rows
    }

    /// Opciones que se entienden mejor viéndolas: una casilla por cada una, con
    /// su muestra (`paint`) y su nombre debajo. `title` es para el buscador.
    /// Devuelve la que se elige.
    fn tiles(
        &mut self,
        ui: &mut Ui,
        ctl: &mut Ctl,
        (key, title): (&str, &str),
        names: &[&str],
        chosen: usize,
        mut paint: impl FnMut(&mut Ui, usize, Rect),
    ) -> Option<usize> {
        let c = ctl.c();
        let area = self.free_card(ui, ctl, TILES_H);
        super::search::note(title, Some(&names.join(" ")), area);
        let n = names.len();
        let gap = 12.0;
        let w = ((area.w - 36.0 - gap * (n - 1) as f32) / n as f32).min(110.0);
        let x0 = area.center().x - (w * n as f32 + gap * (n - 1) as f32) / 2.0;
        let mut picked = None;
        for (i, name) in names.iter().enumerate() {
            let r = Rect::new(x0 + i as f32 * (w + gap), area.y + 18.0, w, 44.0);
            if choice_tile(ui, ctl, wid_n(key, i as u64), r, i == chosen) {
                picked = Some(i);
            }
            paint(ui, i, r);
            let weight = if i == chosen { Weight::Semibold } else { Weight::Regular };
            let st = TextStyle::new(12.0).weight(weight).color(c.text).center();
            ui.c.text(name, Rect::new(r.x - 6.0, r.bottom() + 7.0, r.w + 12.0, 18.0), &st);
        }
        picked
    }

    /// Los huecos de una tarjeta de `n` filas que se dibujan aparte, porque
    /// se mueven.
    fn loose_card(&mut self, n: usize) -> Vec<Rect> {
        self.before_card();
        let spec = CardSpec {
            rows: vec![RowKind::TwoLine; n],
            footer_lines: 0,
        };
        let (mut rows, boxes, _) = lay_out(&[spec], self.w, self.y);
        self.y = boxes[0].bottom();
        rows.remove(0).into_iter().map(|r| r.offset(self.x, 0.0)).collect()
    }

    /// Una tarjeta de alto libre (el dibujo de los monitores, los estilos).
    fn free_card(&mut self, ui: &mut Ui, ctl: &Ctl, h: f32) -> Rect {
        self.before_card();
        let r = Rect::new(self.x + PAD, self.y, self.w - 2.0 * PAD, h);
        card_box(ui, r, ctl.c());
        self.y = r.bottom();
        r
    }

    /// Una fila que se despliega: lo de dentro (`body`) sale debajo, y sigue
    /// en su sitio al plegarla. El buscador lo encuentra también plegado.
    fn fold(
        &mut self,
        ui: &mut Ui,
        ctl: &mut Ctl,
        key: &'static str,
        title: &str,
        sub: &str,
        body: impl FnOnce(&mut Ui, &mut Ctl, &mut Panel),
    ) {
        let id = wid(key);
        let head = self.free_card(ui, ctl, notchi_core::settings_layout::ROW_H2);
        let open = ctl.fold_head(ui, id, head, title, sub);
        self.under(ui, ctl, (id, head, open), 0.0, body);
    }

    /// Lo que guarda la fila `head`, desplegado hasta `open` y metido
    /// `indent` hacia dentro.
    fn under(
        &mut self,
        ui: &mut Ui,
        ctl: &mut Ctl,
        (id, head, open): (crate::ui::WidgetId, Rect, f32),
        indent: f32,
        body: impl FnOnce(&mut Ui, &mut Ctl, &mut Panel),
    ) {
        let mut inner = Panel {
            x: self.x + indent,
            w: self.w - indent,
            y: self.y + ROW_GAP,
            last: Last::Nothing,
        };
        if super::search::looking() {
            super::search::inside(id, head, || body(ui, ctl, &mut inner));
            return;
        }
        if open <= 0.0 {
            return;
        }
        let top = inner.y;
        let shown = ctl.fold_height(id) * open;
        // Desplegada del todo no se recorta: el anillo del foco sobresale.
        if open < 1.0 {
            ui.c.clip(Rect::new(self.x, top, self.w, shown));
        }
        body(ui, ctl, &mut inner);
        if open < 1.0 {
            ui.c.unclip();
        }
        // Tras una nota hace falta más aire que tras una tarjeta.
        let full = inner.y - top + if inner.last == Last::Note { NOTE_DOWN - ROW_GAP } else { 0.0 };
        if ctl.set_fold_height(id, full) {
            ui.request_anim();
        }
        self.y = top + full * open + (self.y - top) * (1.0 - open);
    }

    /// El rótulo de un grupo de tarjetas, en seminegrita como los de Rusty
    /// Files.
    fn header(&mut self, ui: &mut Ui, ctl: &Ctl, text: &str) {
        let st = TextStyle::new(14.0).weight(Weight::Semibold).color(ctl.c().text);
        if self.last != Last::Nothing {
            self.y += HEADER_GAP;
        }
        super::search::note(
            text,
            None,
            Rect::new(self.x + PAD - 6.0, self.y - 4.0, self.w - 2.0 * PAD + 12.0, 28.0),
        );
        ui.c.text(text, Rect::new(self.x + PAD + 2.0, self.y, self.w - 2.0 * PAD - 4.0, 20.0), &st);
        self.y += 28.0;
        self.last = Last::Nothing;
    }

    /// La nota gris debajo de la tarjeta anterior.
    fn note(&mut self, ui: &mut Ui, ctl: &Ctl, text: &str) {
        let st = TextStyle::new(12.0).color(ctl.c().text2).wrap().top();
        let w = self.w - 2.0 * PAD - 4.0;
        let h = ui.c.measure(text, &st, w).1;
        if self.last != Last::Nothing {
            self.y += NOTE_UP;
        }
        ui.c.text(text, Rect::new(self.x + PAD + 2.0, self.y, w, h + 2.0), &st);
        self.y += h;
        self.last = Last::Note;
    }

    /// Dónde más está, o dónde sigue: una línea gris con los sitios a los que
    /// lleva un clic. Lo que se busca en dos partes se encuentra en las dos.
    fn see(&mut self, ui: &mut Ui, ctl: &mut Ctl, lead: &str, to: &[(Section, &str)]) {
        const H: f32 = 22.0;
        let c = ctl.c();
        if self.last != Last::Nothing {
            self.y += NOTE_UP - 2.0;
        }
        let (left, right) = (self.x + PAD + 2.0, self.x + self.w - PAD);
        let st = TextStyle::new(12.0).color(c.text2);
        let lead_w = ui.c.measure(lead, &st, right - left).0;
        ui.c.text(lead, Rect::new(left, self.y, lead_w + 2.0, H), &st);
        let mut x = left + lead_w + 6.0;
        let st = TextStyle::new(12.0).weight(Weight::Semibold);
        for (section, name) in to {
            let w = ui.c.measure(name, &st, right - left).0 + 28.0;
            if x + w > right {
                (x, self.y) = (left - 6.0, self.y + H);
            }
            let r = Rect::new(x, self.y, w, H);
            // De dónde sale y a dónde va: en una página caben varias iguales.
            let id = wid_n("set.see", ctl.place << 16 | *section as u64);
            let resp = ui.interact(id, r, CursorKind::Hand);
            let (_, key) = ctl.focus(r, 4.0);
            let over = ui.ease(id, 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12);
            ui.c.fill_rrect(r, 4.0, c.hover.mul_alpha(over));
            ui.c.text(name, Rect::new(r.x + 6.0, r.y, w - 20.0, H), &st.color(c.text));
            let arrow = Rect::new(r.right() - 17.0 + 2.0 * over, r.center().y - 5.5, 11.0, 11.0);
            ui.c.icon(Icon::ChevronRight, arrow, Color::lerp(c.text2, c.text, over));
            if resp.clicked || key == Some(CtlKey::Activate) {
                ctl.go = Some(*section);
            }
            x += w;
        }
        self.y += H;
        self.last = Last::Note;
    }
}

/// El centro del título de una sección y dónde empieza lo suyo. La primera de
/// un apartado va bajo el nombre de este; si está sola, el nombre es su título.
fn heading(section: Section) -> (f32, f32) {
    match sidebar::page_of(section) {
        [_] => (46.0, 84.0),
        [first, ..] if *first == section => (92.0, 116.0),
        _ => (26.0, 50.0),
    }
}

/// Dibuja `section` en el panel `area` (desplazado `scroll`); devuelve los
/// ajustes cambiados, si los hay, y el alto de todo su contenido.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    ui: &mut Ui,
    ctl: &mut Ctl,
    area: Rect,
    scroll: f32,
    section: Section,
    settings: &Settings,
    displays: &[Display],
    devices: &[notchi_core::devices::Device],
) -> (Option<Settings>, f32) {
    ctl.place = section as u64;
    let c = ctl.c();
    let mut s = settings.clone();
    let page = sidebar::page_of(section);
    let (title_y, top) = heading(section);
    let mut title = |text: &str, size: f32, y: f32| {
        let st = TextStyle::new(size).weight(Weight::Semibold).color(c.text);
        let h = size + 12.0;
        ui.c.text(text, Rect::new(area.x + PAD, y - h / 2.0 - scroll, area.w - 2.0 * PAD, h), &st);
    };
    if page[0] == section {
        title(sidebar::entry(section), 28.0, 46.0);
    }
    if page.len() > 1 {
        title(section.title(), 20.0, title_y);
    }
    let mut p = Panel {
        x: area.x,
        w: area.w,
        y: top - scroll,
        last: Last::Nothing,
    };
    if let Some(page) = section.notch_page().filter(|k| !k.enabled(&s.pages)) {
        page_off(ui, ctl, &mut p, section, page_on(&mut s, page));
    }
    match section {
        Section::General => general::system(ui, ctl, &mut p, &mut s),
        Section::Backup => general::file(ui, ctl, &mut p, &s),
        Section::Opening => general::opening(ui, ctl, &mut p, &mut s),
        Section::Aside => general::aside(ui, ctl, &mut p, &mut s),
        Section::Closed => closed(ui, ctl, &mut p, &mut s),
        Section::Battery => battery(ui, ctl, &mut p, &mut s),
        Section::Playing => playing(ui, ctl, &mut p, &mut s),
        Section::Shortcuts => shortcuts::shortcuts(ui, ctl, &mut p, &mut s),
        Section::Display => display(ui, ctl, &mut p, &mut s, displays),
        Section::Appearance => appearance(ui, ctl, &mut p, &mut s),
        Section::Shape => shape(ui, ctl, &mut p, &mut s),
        Section::Taskbar => taskbar::taskbar(ui, ctl, &mut p, &mut s),
        Section::Panels => taskbar::panels(ui, ctl, &mut p, &mut s),
        Section::FullBar => taskbar::full_bar(ui, ctl, &mut p, &mut s),
        Section::News => news::news(ui, ctl, &mut p, &s),
        Section::Clock => clock(ui, ctl, &mut p, &mut s),
        Section::Hiding => hiding(ui, ctl, &mut p, &mut s),
        Section::Pages => pages(ui, ctl, &mut p, &mut s),
        Section::Notices => notices(ui, ctl, &mut p, &mut s),
        Section::AppNotices => app_notices(ui, ctl, &mut p, &mut s),
        Section::PcNotices => pc_notices(ui, ctl, &mut p, &mut s),
        Section::NoticeSound => alert_sound(ui, ctl, &mut p, &mut s),
        Section::Huds => huds(ui, ctl, &mut p, &mut s),
        Section::Breaks => moves(ui, ctl, &mut p, &mut s),
        Section::Agents => agents::agents(ui, ctl, &mut p, &mut s),
        Section::AgentPage => agents::agent_page(ui, ctl, &mut p, &mut s),
        Section::AgentNotices => agents::agent_notices(ui, ctl, &mut p, &mut s),
        Section::Devices => devices_section(ui, ctl, &mut p, &mut s, devices),
        Section::Mascot => mascot(ui, ctl, &mut p, &mut s),
        Section::Visits => visits(ui, ctl, &mut p, &mut s),
        Section::Music => music(ui, ctl, &mut p, &mut s),
        Section::Pomodoro => pomodoro(ui, ctl, &mut p, &mut s),
        Section::Water => water(ui, ctl, &mut p, &mut s),
        Section::Shelf => shelf(ui, ctl, &mut p, &mut s),
        Section::Clipboard => clipboard(ui, ctl, &mut p, &mut s),
        Section::Todo => todo(ui, ctl, &mut p, &mut s),
        Section::Calendar => calendar::calendar(ui, ctl, &mut p, &mut s),
        Section::About => about::about(ui, ctl, &mut p, &mut s),
        Section::Help => about::help(ui, ctl, &mut p),
    }
    let content_h = p.y + scroll + BOTTOM;
    ((s != *settings).then_some(s), content_h)
}

/// Lo primero de una página apagada: que no se ve, y con qué se enciende.
fn page_off(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, section: Section, on: &mut bool) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let title = t!("Su página está apagada", "Its page is off");
    let sub = t!("No sale en el notch", "The notch doesn't show it");
    let slot = row(ui, rows[0], None, title, Some(sub), LINK_W, ctl.c());
    let id = wid_n("set.page.turn_on", section as u64);
    if link_button(ui, ctl, id, slot, t!("Encender", "Turn on")) {
        *on = true;
    }
}

/// El interruptor de una página del notch.
fn page_on(s: &mut Settings, page: PageKind) -> &mut bool {
    let p = &mut s.pages;
    match page {
        PageKind::Music => &mut p.music,
        PageKind::Pomodoro => &mut p.pomodoro,
        PageKind::Water => &mut p.water,
        PageKind::Shelf => &mut p.shelf,
        PageKind::Todo => &mut p.todo,
        PageKind::Devices => &mut p.devices,
        PageKind::Clipboard => &mut p.clipboard,
        PageKind::Agents => &mut p.agents,
    }
}

/// Una fila con un interruptor que cambia `value`.
#[allow(clippy::too_many_arguments)]
fn switch_row(
    ui: &mut Ui,
    ctl: &mut Ctl,
    r: Rect,
    key: &str,
    icon: Option<(Icon, Color)>,
    title: &str,
    subtitle: Option<&str>,
    value: &mut bool,
) {
    let slot = row(ui, r, icon, title, subtitle, SWITCH_W, ctl.c());
    if let Some(v) = toggle_switch(ui, ctl, wid(key), slot, *value) {
        *value = v;
    }
}

/// El escritorio en pequeño, de fondo de las muestras.
fn desk(ui: &mut Ui, r: Rect) {
    ui.c.fill_rrect(r, 10.0, Color::hex(0x5B6B8C));
}

/// El notch en pequeño, colgado de arriba: `w` y `h` son partes de `r`.
fn small_notch(ui: &mut Ui, r: Rect, w: f32, h: f32) -> Rect {
    desk(ui, r);
    let n = Rect::new(r.center().x - r.w * w / 2.0, r.y, r.w * w, r.h * h);
    ui.c.clip(r);
    // Las esquinas de arriba quedan fuera: solo se redondean las de abajo.
    let rad = (n.h * 0.4).min(7.0);
    ui.c.fill_rrect(Rect::new(n.x, n.y - rad, n.w, n.h + rad), rad, Color::black(1.0));
    ui.c.unclip();
    n
}

/// Una fila con un contador − +.
#[allow(clippy::too_many_arguments)]
fn stepper_row(
    ui: &mut Ui,
    ctl: &mut Ctl,
    r: Rect,
    key: &str,
    title: &str,
    subtitle: Option<&str>,
    value: &mut u32,
    range: (u32, u32, u32),
    label: &str,
) {
    let slot = row(ui, r, None, title, subtitle, STEPPER_W, ctl.c());
    if let Some(v) = stepper(ui, ctl, wid(key), slot, *value, range, label) {
        *value = v;
    }
}

fn display(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, displays: &[Display]) {
    let c = ctl.c();
    let list: Vec<(String, String, bool)> = displays.iter().map(|d| (d.id.clone(), d.name.clone(), d.primary)).collect();
    // Siguiendo al usuario no hay una elegida.
    let following = notchi_core::follow::follows(s).is_some();
    let chosen = choose_monitor(&s.monitor, &list).filter(|_| !following).map(|d| d.0.clone());
    let area = p.free_card(ui, ctl, MONITORS_H);
    let rects: Vec<(i32, i32, i32, i32)> = displays
        .iter()
        .map(|d| (d.rect.left, d.rect.top, d.rect.right, d.rect.bottom))
        .collect();
    for (i, (m, d)) in fit_monitors(&rects, area.inset(24.0, 18.0)).iter().zip(displays).enumerate() {
        let r = m.inset(3.0, 3.0);
        let resp = ui.interact(wid_n("set.monitor", i as u64), r, CursorKind::Hand);
        let on = chosen.as_deref() == Some(d.id.as_str());
        if on {
            ui.c.fill_rrect(r, 6.0, c.selected);
        } else {
            ui.c.fill_rrect(r, 6.0, c.hover);
            if resp.hovered {
                ui.c.fill_rrect(r, 6.0, c.hover);
            }
            ui.c.stroke_rrect(r.inset(0.5, 0.5), 5.5, c.border, 1.0);
        }
        let text = if on { c.accent_text } else { c.text };
        let num = TextStyle::new(20.0).weight(Weight::Semibold).color(text).center();
        ui.c.text(&(i + 1).to_string(), Rect::new(r.x, r.center().y - 16.0, r.w, 24.0), &num);
        if d.primary {
            let st = TextStyle::new(11.0).color(text).center();
            ui.c.text(t!("Principal", "Main"), Rect::new(r.x, r.center().y + 8.0, r.w, 16.0), &st);
        }
        if resp.clicked {
            s.monitor = MonitorChoice::Device {
                id: d.id.clone(),
                name: d.name.clone(),
            };
        }
    }
    p.note(
        ui,
        ctl,
        t!(
            "Pulse una pantalla para poner el notch en ella.",
            "Click a display to put the notch on it."
        ),
    );
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let at = match s.monitor {
        MonitorChoice::Named(_) | MonitorChoice::Device { .. } => 0,
        MonitorChoice::Primary => 1,
        MonitorChoice::Mouse => 2,
        MonitorChoice::Work => 3,
    };
    let sub = match at {
        0 => t!("Se queda en la que pulsó arriba", "It stays on the one you clicked above"),
        1 => t!(
            "Si cambia la principal, el notch se va con ella",
            "If the main display changes, the notch moves with it"
        ),
        _ if !following => t!(
            "En la principal mientras use la barra completa",
            "On the main display while you use the full-width bar"
        ),
        2 => t!("Sigue al puntero a otra pantalla", "Follows the pointer to another display"),
        _ => t!("Sigue a la ventana que usa", "Follows the window you use"),
    };
    let slot = row(
        ui,
        rows[0],
        None,
        t!("El notch está en", "The notch is on"),
        Some(sub),
        SEGMENTED_W,
        c,
    );
    let names = [
        t!("Siempre la misma", "Always the same"),
        t!("La principal", "The main display"),
        t!("Donde está el ratón", "Where the mouse is"),
        t!("Donde trabaja", "Where you work"),
    ];
    match dropdown(ui, ctl, wid("set.monitor.follow"), slot, &names, at) {
        // La que está marcada, o la principal: en el mapa se elige otra.
        Some(0) => {
            if let Some(d) = choose_monitor(&s.monitor, &list) {
                s.monitor = MonitorChoice::Device {
                    id: d.0.clone(),
                    name: d.1.clone(),
                };
            }
        }
        Some(1) => s.monitor = MonitorChoice::Primary,
        Some(2) => s.monitor = MonitorChoice::Mouse,
        Some(_) => s.monitor = MonitorChoice::Work,
        None => {}
    }
}

/// Las miniaturas de los estilos (D112). Como complemento, la primera es
/// "Rusty Files" (D157): elegirla sigue su skin; elegir otra la deja.
fn styles(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let c = ctl.c();
    let area = p.free_card(ui, ctl, STYLE_H);
    const STYLES: [(Style, Text); 5] = [
        (Style::Classic, Text::new("Clásico", "Classic")),
        (Style::Smoke, Text::new("Ahumado", "Smoked")),
        (Style::Frost, Text::new("Esmerilado", "Frosted")),
        (Style::Liquid, Text::new("Líquido", "Liquid")),
        (Style::Light, Text::new("Claro", "Light")),
    ];
    let names = STYLES.map(|(_, name)| name.get()).join(" ");
    super::search::note(t!("Estilo", "Style"), Some(&names), area);
    // Por su cuenta, sale si Rusty Files está en este PC.
    let addon = crate::addon::layout().is_addon();
    let rusty = crate::addon::rusty_files_here();
    let following = follows_rusty_skin(s);
    let n = STYLES.len() + usize::from(rusty);
    let gap = 12.0;
    let w = ((area.w - 36.0 - gap * (n - 1) as f32) / n as f32).min(110.0);
    let h = (w * 0.62).round();
    let x0 = area.x + (area.w - (w * n as f32 + gap * (n - 1) as f32)) / 2.0;
    let tile = |i: usize| Rect::new(x0 + i as f32 * (w + gap), area.y + 18.0, w, h);
    let name_at = |ui: &mut Ui, r: Rect, name: &str, chosen: bool| {
        let weight = if chosen { Weight::Semibold } else { Weight::Regular };
        let st = TextStyle::new(12.0).weight(weight).color(c.text).center();
        ui.c.text(name, Rect::new(r.x - 6.0, r.bottom() + 8.0, r.w + 12.0, 18.0), &st);
    };
    if rusty {
        let r = tile(0);
        if choice_tile(ui, ctl, wid("set.style.rusty"), r, following) {
            follow_rusty(s, addon, true);
        }
        rusty_preview(ui, r, c.on);
        name_at(ui, r, "Rusty Files", following);
    }
    for (i, (style, name)) in STYLES.iter().enumerate() {
        let r = tile(i + usize::from(rusty));
        let chosen = !following && s.style == *style;
        if choice_tile(ui, ctl, wid_n("set.style", i as u64), r, chosen) {
            follow_rusty(s, addon, false);
            s.choose_style(*style);
        }
        style_preview(ui, r, *style);
        name_at(ui, r, name, chosen);
    }
    if let Some(off) = ctl.glass_off.filter(|_| !following && s.style.is_glass()) {
        p.note(ui, ctl, glass_off_note(off));
    }
    // Un Rusty Files de antes no cuenta su letra ni sus colores.
    let told = crate::addon::look_path().is_some_and(|f| f.is_file());
    if following && !told {
        p.note(
            ui,
            ctl,
            t!(
                "Brimsy toma de Rusty Files el lado claro u oscuro, el color y el fondo, y los mira cada vez que se abre el notch. Su estilo y su cristal de aquí se guardan para cuando elija otro.",
                "Brimsy takes light or dark, the accent colour and the backdrop from Rusty Files, and checks them each time the notch opens. Your own style and glass here are kept for when you pick another one."
            ),
        );
    } else if following {
        p.note(
            ui,
            ctl,
            t!(
                "Brimsy sigue el tema, los colores, la letra, el tamaño del texto y el fondo de Rusty Files. La mascota conserva sus colores. Su estilo y su cristal de aquí se guardan para cuando elija otro.",
                "Brimsy follows Rusty Files' theme, colours, font, text size and backdrop. The mascot keeps its own colours. Your own style and glass here are kept for when you pick another one."
            ),
        );
    }
}

/// Por qué se ve el ahumado con un estilo de cristal elegido. Sin esto, los
/// estilos de cristal y sus ajustes parecen no hacer nada.
fn glass_off_note(off: GlassOff) -> &'static str {
    match off {
        GlassOff::OldWindows => t!(
            "Ve el Ahumado: el cristal necesita Windows 10 versión 2004 o posterior.",
            "You see Smoked: glass needs Windows 10 version 2004 or newer."
        ),
        GlassOff::NotHidden => t!(
            "Ve el Ahumado: el cristal copia lo que hay detrás del notch, y Windows no deja al notch fuera de esa copia.",
            "You see Smoked: glass copies what is behind the notch, and Windows doesn't leave the notch out of that copy."
        ),
        GlassOff::Rotated => t!(
            "Ve el Ahumado: el cristal no funciona en una pantalla girada.",
            "You see Smoked: glass doesn't work on a rotated screen."
        ),
        GlassOff::NoCopy => t!(
            "Ve el Ahumado: el cristal copia lo que hay detrás del notch, y Windows no lo permite en esta pantalla.",
            "You see Smoked: glass copies what is behind the notch, and Windows doesn't allow that on this screen."
        ),
        GlassOff::NoGraphics => t!(
            "Ve el Ahumado: el cristal necesita la tarjeta gráfica, y Brimsy no puede usarla. Instalar su controlador puede ayudar.",
            "You see Smoked: glass needs the graphics card, and Brimsy can't use it. Installing its driver may help."
        ),
    }
}

/// La miniatura de "Rusty Files": el notch mitad oscuro y mitad claro, como
/// el tema que tenga, con la carátula del color de énfasis (D157).
fn rusty_preview(ui: &mut Ui, r: Rect, accent: Color) {
    ui.c.clip(r);
    ui.c.fill_rrect(r, 10.0, Color::hex(0x3A3D45));
    ui.c.fill_rrect(Rect::new(r.x + r.w * 0.5, r.y, r.w * 0.5, r.h), 0.0, Color::hex(0xE6E8EC));
    let notch = Rect::new(r.x + r.w * 0.16, r.y, r.w * 0.68, r.h * 0.42);
    let rad = notch.h * 0.45;
    ui.c.fill_rrect(notch, rad, Color::black(1.0));
    let half = Rect::new(notch.x + notch.w * 0.5, notch.y, notch.w * 0.5, notch.h);
    ui.c.clip(half);
    ui.c.fill_rrect(notch, rad, Color::rgba(0.965, 0.965, 0.972, 1.0));
    ui.c.unclip();
    let art = Rect::new(notch.x + notch.h * 0.25, notch.y + notch.h * 0.22, notch.h * 0.56, notch.h * 0.56);
    ui.c.fill_rrect(art, 3.0, accent);
    let tx = art.right() + 5.0;
    ui.c.fill_rrect(Rect::new(tx, art.y + 1.0, notch.w * 0.42, 3.0), 1.5, accent.with_alpha(0.95));
    ui.c.fill_rrect(Rect::new(tx, art.y + 7.0, notch.w * 0.26, 3.0), 1.5, accent.with_alpha(0.6));
    ui.c.unclip();
}

/// Si el notch sigue la skin de Rusty Files (D157): con su miniatura elegida.
fn follows_rusty_skin(s: &Settings) -> bool {
    crate::addon::follows_rusty_files(s)
}

/// Seguirla o no: como complemento y por su cuenta se eligen aparte.
fn follow_rusty(s: &mut Settings, addon: bool, on: bool) {
    if addon {
        s.follow_rusty_skin = on;
    } else {
        s.follow_rusty_alone = on;
    }
}

fn appearance(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    styles(ui, ctl, p, s);
    // Los ajustes del estilo elegido (D133); con la skin de Rusty Files, el
    // aspecto es el suyo y no salen.
    if !follows_rusty_skin(s) {
        style_controls::draw(ui, ctl, p, s);
    }
}

/// El tamaño del notch, y lo que se ensancha al abrirse.
fn shape(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let pct = notchi_core::i18n::percent((s.scale * 100.0).round() as u32);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Tamaño del notch", "Notch size"),
        Some(&pct),
        SLIDER_W,
        ctl.c(),
    );
    if let Some(v) = slider(ui, ctl, wid("set.scale"), slot, s.scale, (0.8, 1.6, 0.05)) {
        s.scale = (v * 100.0).round() / 100.0;
    }
    use notchi_core::settings::NotchWidth;
    let title = t!("Ancho al abrirse", "Width when open");
    p.header(ui, ctl, title);
    const WIDTHS: [NotchWidth; 3] = [NotchWidth::Normal, NotchWidth::Wide, NotchWidth::ExtraWide];
    let at = WIDTHS.iter().position(|w| *w == s.notch_width).unwrap_or(0);
    let names = [t!("Normal", "Normal"), t!("Ancho", "Wide"), t!("Muy ancho", "Extra wide")];
    let picked = p.tiles(ui, ctl, ("set.notch_width", title), &names, at, |ui, i, r| {
        let n = small_notch(ui, r, [0.44, 0.6, 0.78][i], 0.6);
        // La fila de arriba, que es la que gana sitio, y la página.
        let ink = Color::white(0.85);
        for x in [n.x + 7.0, n.right() - 13.0, n.right() - 7.0] {
            ui.c.fill_circle(Point::new(x, n.y + 6.0), 1.5, ink);
        }
        ui.c.fill_rrect(
            Rect::from_center(Point::new(r.center().x, n.y + 16.0), 26.0, 3.0),
            1.5,
            Color::white(0.45),
        );
    });
    if let Some(i) = picked {
        s.notch_width = WIDTHS[i];
    }
    p.note(
        ui,
        ctl,
        t!(
            "Más sitio en la fila de arriba, el mismo alto",
            "More room in the top row, the same height"
        ),
    );
    let closed = (Section::Closed, sidebar::entry(Section::Closed));
    p.see(
        ui,
        ctl,
        t!("Lo que se ve cuando está cerrado:", "What shows while it's closed:"),
        &[closed],
    );
}

/// Cuánto se ve del notch cerrado.
fn closed(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let title = t!("Minimalista", "Minimal");
    let names = [t!("Normal", "Normal"), title, t!("Oculto", "Hidden")];
    let at = match (s.minimal, s.closed_hidden) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    let picked = p.tiles(ui, ctl, ("set.minimal", title), &names, at, |ui, i, r| match i {
        0 => {
            let n = small_notch(ui, r, 0.56, 0.32);
            ui.c.fill_rrect(Rect::from_center(n.center(), 16.0, 3.0), 1.5, Color::white(0.85));
        }
        1 => {
            small_notch(ui, r, 0.34, 0.09);
        }
        // Nada arriba: solo por dónde sale.
        _ => {
            small_notch(ui, r, 0.34, 0.0);
            let at = Rect::new(r.center().x - 7.0, r.y + 5.0, 14.0, 14.0);
            ui.c.icon(Icon::ChevronUp, at, Color::white(0.75));
        }
    });
    if let Some(i) = picked {
        s.minimal = i > 0;
        s.closed_hidden = i == 2;
    }
    if s.minimal && !s.hidden() {
        p.note(
            ui,
            ctl,
            t!(
                "Solo queda una raya fina. Lleve el puntero a ella y el notch sale; los avisos salen igual.",
                "Only a thin line stays. Move the pointer to it and the notch comes out; notices still appear."
            ),
        );
    }
    if s.hidden() {
        p.note(
            ui,
            ctl,
            t!(
                "Como Minimalista, pero sin la raya. Lleve el puntero al centro del borde de arriba y sale.",
                "Like Minimal, but without the line. Move the pointer to the middle of the top edge and it comes out."
            ),
        );
    }
    let hiding = (Section::Hiding, Section::Hiding.title());
    p.see(
        ui,
        ctl,
        t!("En pantalla completa y en capturas:", "In full screen and in captures:"),
        &[hiding],
    );
}

/// Cuándo se ve la batería del PC, y cómo se dibuja, con una muestra de cada.
fn battery(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Mostrar la batería", "Show the battery"),
        Some(t!("La de su PC, con el notch cerrado", "Your PC's, on the closed notch")),
        SEGMENTED_W,
        ctl.c(),
    );
    const BATTERY: [ClosedBattery; 3] = [ClosedBattery::Always, ClosedBattery::Low, ClosedBattery::Never];
    let at = BATTERY.iter().position(|b| *b == s.closed_battery).unwrap_or(0);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.closed_battery"),
        slot,
        &[t!("Siempre", "Always"), t!("Si queda poca", "When low"), t!("Nunca", "Never")],
        at,
    ) {
        s.closed_battery = BATTERY[i];
    }
    const STYLES: [(BatteryStyle, Text); 5] = [
        (BatteryStyle::Block, Text::new("Bloque", "Block")),
        (BatteryStyle::Ring, Text::new("Anillo", "Ring")),
        (BatteryStyle::Symbol, Text::new("Pila", "Symbol")),
        (BatteryStyle::Level, Text::new("Porcentaje", "Percent")),
        (BatteryStyle::Rusty, Text::new("Rusty Files", "Rusty Files")),
    ];
    let rusty = crate::addon::rusty_battery();
    let n = STYLES.len() - usize::from(rusty.is_none());
    // Sin Rusty Files, la suya se ve como la de fábrica.
    let chosen = if rusty.is_none() {
        s.battery_style.drawn(None)
    } else {
        s.battery_style
    };
    let sample = crate::state::PowerState {
        has_battery: true,
        percent: Some(72),
        ..Default::default()
    };
    let names: Vec<&str> = STYLES.iter().take(n).map(|(_, name)| &**name).collect();
    let at = STYLES.iter().position(|(style, _)| *style == chosen).unwrap_or(0);
    let picked = p.tiles(ui, ctl, ("set.battery", t!("Batería", "Battery")), &names, at, |ui, i, r| {
        // Como en el notch: sobre negro.
        ui.c.fill_rrect(r, 10.0, Color::black(1.0));
        crate::battery::draw(ui, &sample, STYLES[i].0.drawn(rusty), r.center());
    });
    if let Some(i) = picked {
        s.battery_style = STYLES[i].0;
    }
    if chosen == BatteryStyle::Rusty {
        p.note(
            ui,
            ctl,
            t!(
                "La que tenga puesta el dock de Rusty Files; si la cambia allí, aquí también.",
                "The one Rusty Files' dock shows; change it there and it changes here too."
            ),
        );
    }
}

fn clock(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    // Como se ven ahora mismo: se entiende mejor que explicado.
    let now = crate::clock::local_now();
    let sample = crate::winfmt::time_short(&now, s.time_format);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Formato de hora", "Time format"),
        Some(&sample),
        SEGMENTED_W,
        ctl.c(),
    );
    const FORMATS: [TimeFormat; 3] = [TimeFormat::System, TimeFormat::H24, TimeFormat::H12];
    let at = FORMATS.iter().position(|f| *f == s.time_format).unwrap_or(0);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.time_format"),
        slot,
        &[t!("Como Windows", "Like Windows"), "24 h", "12 h"],
        at,
    ) {
        s.time_format = FORMATS[i];
    }
    let sample = crate::winfmt::date_long(&now, s.date_format);
    let slot = row(
        ui,
        rows[1],
        None,
        t!("Formato de fecha", "Date format"),
        Some(&sample),
        SEGMENTED_W,
        ctl.c(),
    );
    const DATES: [DateFormat; 4] = [DateFormat::Full, DateFormat::Short, DateFormat::DayMonth, DateFormat::Numeric];
    let at = DATES.iter().position(|f| *f == s.date_format).unwrap_or(0);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.date_format"),
        slot,
        &[
            t!("Completa", "Full"),
            t!("Corta", "Short"),
            t!("Día y mes", "Day and month"),
            t!("Números", "Numbers"),
        ],
        at,
    ) {
        s.date_format = DATES[i];
    }
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.clock_date",
        None,
        t!("Fecha en el notch cerrado", "Date on the closed notch"),
        Some(t!("Junto a la hora", "Next to the time")),
        &mut s.clock_date,
    );
}

/// Cuándo desaparece el notch: lo decide el usuario, con cualquier estilo
/// (D118).
fn hiding(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine, RowKind::TwoLine]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.capture",
        None,
        t!("En capturas de pantalla", "In screen captures"),
        Some(t!("Ni fotos, ni vídeos, ni llamadas", "Hidden from screenshots and calls")),
        &mut s.hide_in_capture,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.fullscreen",
        None,
        t!("En pantalla completa", "In full screen"),
        Some(t!("Juegos, vídeos y presentaciones", "Games, videos and presentations")),
        &mut s.hide_fullscreen,
    );
    if s.glass_still() {
        p.note(ui, ctl, t!("Al salir en las capturas, el cristal enseña una foto de lo que hay detrás, que se renueva al abrir el notch o cambiar de ventana. Oculto, se mueve con ello.", "While the notch shows in captures, its glass is a still picture of what's behind it, renewed when you open the notch or change window. Hidden, it moves along."));
    }
    let closed = (Section::Closed, sidebar::entry(Section::Closed));
    p.see(
        ui,
        ctl,
        t!("Ocultarlo siempre que esté cerrado:", "Hide it whenever it's closed:"),
        &[closed],
    );
}

/// La miniatura de un estilo: un fondo de colores como el del boceto y el
/// notch abierto encima, pintado como lo pinta ese estilo (D112).
fn style_preview(ui: &mut Ui, r: Rect, style: Style) {
    ui.c.clip(r);
    ui.c.fill_rrect(r, 10.0, Color::hex(0x4A3F7A));
    ui.c.fill_circle(
        notchi_core::geom::Point::new(r.x + r.w * 0.22, r.y + r.h * 0.55),
        r.h * 0.55,
        Color::hex(0xFF8A3D).with_alpha(0.9),
    );
    ui.c.fill_circle(
        notchi_core::geom::Point::new(r.x + r.w * 0.55, r.y + r.h * 0.95),
        r.h * 0.5,
        Color::hex(0x2FD3C0).with_alpha(0.8),
    );
    ui.c.fill_circle(
        notchi_core::geom::Point::new(r.x + r.w * 0.85, r.y + r.h * 0.4),
        r.h * 0.5,
        Color::hex(0x7B5CFF).with_alpha(0.85),
    );
    let notch = Rect::new(r.x + r.w * 0.16, r.y, r.w * 0.68, r.h * 0.42);
    let rad = notch.h * 0.45;
    let (fill, border, ink) = match style {
        Style::Classic => (Color::black(1.0), None, Color::white(1.0)),
        Style::Smoke => (Color::black(0.70), Some(Color::white(0.3)), Color::white(1.0)),
        Style::Frost => (Color::rgba(0.16, 0.14, 0.26, 0.82), Some(Color::white(0.18)), Color::white(1.0)),
        Style::Liquid => (Color::white(0.16), Some(Color::white(0.7)), Color::white(1.0)),
        Style::Light => (Color::rgba(0.965, 0.965, 0.972, 0.96), None, Color::rgba(0.11, 0.11, 0.118, 1.0)),
    };
    ui.c.fill_rrect(notch, rad, fill);
    if let Some(b) = border {
        ui.c.stroke_rrect(notch.inset(0.5, 0.5), rad, b, 1.0);
    }
    // La carátula y dos rayas de texto.
    let art = Rect::new(notch.x + notch.h * 0.25, notch.y + notch.h * 0.22, notch.h * 0.56, notch.h * 0.56);
    ui.c.fill_rrect(art, 3.0, Color::hex(0xFF8A3D));
    let tx = art.right() + 5.0;
    ui.c.fill_rrect(Rect::new(tx, art.y + 1.0, notch.w * 0.42, 3.0), 1.5, ink.with_alpha(0.95));
    ui.c.fill_rrect(Rect::new(tx, art.y + 7.0, notch.w * 0.26, 3.0), 1.5, ink.with_alpha(0.6));
    ui.c.unclip();
}

/// Para qué es cada página, en lo que cabe junto a su interruptor.
fn page_does(p: PageKind) -> &'static str {
    match p {
        PageKind::Music => t!("Controles y la letra de la canción", "Controls and the song's lyrics"),
        PageKind::Pomodoro => t!("Concentración, reloj y cronómetro", "Focus, timer and stopwatch"),
        PageKind::Water => t!("Lo que bebe, con avisos si quiere", "What you drink, with reminders"),
        PageKind::Shelf => t!("Archivos a mano mientras trabaja", "Files at hand while you work"),
        PageKind::Todo => t!("Sus tareas, con fecha y aviso", "Your tasks, with date and reminder"),
        PageKind::Devices => t!("La batería de sus aparatos", "The battery of your devices"),
        PageKind::Clipboard => t!("Los textos y las imágenes que copió", "The texts and images you copied"),
        PageKind::Agents => t!("Qué hace cada ayudante de IA", "What each AI helper is doing"),
    }
}

fn pages(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.loose_card(s.pages.order.0.len());
    let on = [
        s.pages.music,
        s.pages.pomodoro,
        s.pages.water,
        s.pages.shelf,
        s.pages.todo,
        s.pages.devices,
        s.pages.clipboard,
        s.pages.agents,
    ]
    .iter()
    .filter(|v| **v)
    .count();
    // En el orden del usuario, con ↑ y ↓ para moverlas (D128); en
    // `PAGE_KEYS`, la posición de cada una.
    let mut shift = None;
    let c = ctl.c();
    let (count, top) = (s.pages.order.0.len(), rows[0].y);
    let pitch = rows[1].y - top;
    // Se agarran por cualquier parte que no sea un control.
    let drag_id = |page: u8| wid_n("set.page.drag", page as u64);
    let mut dragged = false;
    let pressed = s
        .pages
        .order
        .0
        .iter()
        .position(|p| ui.input.down && ui.input.pressed_id == Some(drag_id(*p)));
    let released = s
        .pages
        .order
        .0
        .iter()
        .any(|p| ui.input.released.is_some_and(|(id, _)| id == drag_id(*p)));
    if let (Some(from), Some(m)) = (pressed, ui.input.mouse) {
        ctl.reorder.hold(s.pages.order.0[from], from, count, (m.y - top) / pitch);
    } else if released {
        // Soltada donde estaba, es un clic: lleva a sus ajustes.
        dragged = ctl.reorder.lifted().is_some();
        if let Some((from, to)) = ctl.reorder.drop_row() {
            s.pages.order.move_to(from, to);
        }
    } else {
        ctl.reorder.cancel();
    }
    let order = s.pages.order;
    let lifted = ctl.reorder.lifted();
    // La que se arrastra, al final: pasa por encima de las demás.
    let mut turns: Vec<(usize, u8)> = order.0.iter().copied().enumerate().collect();
    turns.sort_by_key(|(_, page)| Some(*page) == lifted);
    for (slot, page) in turns {
        let (at, moving) = ctl.reorder.place(page, slot, ui.now);
        if moving {
            ui.request_anim();
        }
        let r = Rect::new(rows[slot].x, top + at * pitch, rows[slot].w, rows[slot].h);
        let grab = ui.interact(drag_id(page), r, CursorKind::Hand);
        let up = Some(page) == lifted;
        if up {
            let shadow = Color::rgba(0.0, 0.0, 0.0, 0.18);
            ui.c.fill_rrect(r.offset(0.0, 4.0).inset(-2.0, -2.0), 8.0, shadow);
            ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.window);
        }
        card_box(ui, r, c);
        // Encima, se ve que la fila entera se puede pulsar, y cómo moverla.
        let over = !up && ui.input.mouse.is_some_and(|m| r.contains(m)) && lifted.is_none();
        let over = ui.ease(wid_n("set.page.over", page as u64), 0.0, if over { 1.0 } else { 0.0 }, 0.12);
        ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.hover.mul_alpha(0.7 * over));
        let ink = if up || grab.hovered { c.text2 } else { c.text2.with_alpha(0.4) };
        grip(ui, r, ink);
        let (key, title, icon, color) = match page {
            0 => ("set.page.music", t!("Música y vídeo", "Music & video"), Icon::Music, 0xFF375F),
            1 => ("set.page.pomodoro", "Pomodoro", Icon::Timer, 0xFF7A59),
            2 => ("set.page.water", t!("Agua", "Water"), Icon::Drop, 0x4AB3FF),
            3 => ("set.page.shelf", t!("Estante", "Shelf"), Icon::Tray, 0xFF9F0A),
            4 => ("set.page.todo", t!("Tareas", "Tasks"), Icon::ListChecks, 0xA78BFA),
            5 => ("set.page.devices", t!("Dispositivos", "Devices"), Icon::Devices, 0x30D158),
            7 => ("set.page.agents", t!("Agentes", "Agents"), Icon::Sparkle, 0xE8663C),
            _ => ("set.page.clipboard", t!("Portapapeles", "Clipboard"), Icon::Clipboard, 0x0A84FF),
        };
        let Some(kind) = PageKind::ALL.get(page as usize).copied() else {
            continue;
        };
        let value = page_on(s, kind);
        let sub = Some(page_does(kind));
        let wide = 40.0 + GO_GAP + GO_W + MOVE_W;
        let slot_r = row(ui, r, Some((icon, Color::hex(color))), title, sub, wide, c);
        let mut v = *value;
        if let Some(n) = bare_switch(ui, ctl, wid(key), slot_r, v) {
            v = n;
        }
        // La última encendida no se apaga.
        if v || on > 1 {
            *value = v;
        }
        let go = wid_n("set.page.go", page as u64);
        if go_button(ui, ctl, go, go_slot(slot_r), go_label()) || (grab.clicked && !dragged) {
            ctl.go = Some(Section::of(kind));
        }
        if over <= 0.0 {
            continue;
        }
        for (dx, by, arrow, enabled) in [
            (0.0, -1, Icon::ChevronUp, slot > 0),
            (26.0, 1, Icon::ChevronDown, slot + 1 < order.0.len()),
        ] {
            let b = Rect::new(slot_r.x + dx, slot_r.center().y - 12.0, 24.0, 24.0);
            let color = c.text2.with_alpha(if enabled { over } else { 0.25 * over });
            let id = wid_n(if by < 0 { "set.page.up" } else { "set.page.down" }, slot as u64);
            if ui.icon_button(id, b, arrow, color, 14.0).clicked && enabled {
                shift = Some((slot, by));
            }
        }
    }
    if let Some((slot, by)) = shift {
        s.pages.order.shift(slot, by);
    }
    p.note(
        ui,
        ctl,
        t!(
            "Arrastre una página para cambiar el orden, o señálela y use las flechas. Siempre queda al menos una encendida.",
            "Drag a page to change the order, or point at it and use the arrows. At least one page always stays on."
        ),
    );
    // No es una página del notch: se abre desde Tareas y desde la hora.
    let r = p.card(ui, ctl, &[RowKind::TwoLine])[0];
    let resp = ui.interact(wid("set.page.calendar"), r, CursorKind::Hand);
    let slot = row(
        ui,
        r,
        Some((Icon::Calendar, c.text)),
        Section::Calendar.title(),
        Some(t!(
            "Sus calendarios y el aviso antes de una cita",
            "Your calendars, and a notice before an appointment"
        )),
        40.0 + GO_GAP + GO_W,
        c,
    );
    if go_button(ui, ctl, wid("set.page.go.calendar"), go_slot(slot), go_label()) || resp.clicked {
        ctl.go = Some(Section::Calendar);
    }
}

fn go_label() -> &'static str {
    t!("Ajustes", "Settings")
}

/// El sitio de ese botón, a la izquierda del interruptor.
fn go_slot(slot: Rect) -> Rect {
    Rect::new(slot.right() - 40.0 - GO_GAP - GO_W, slot.y, GO_W, slot.h)
}

/// Lo que llega solo al Estante, y qué guarda.
fn shelf(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    ctl.enable(ui, s.pages.shelf);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.shelf.downloads",
        Some((Icon::Tray, Color::hex(0xFF9F0A))),
        t!("Descargas en el estante", "Downloads on the shelf"),
        Some(if s.pages.shelf {
            t!(
                "Cada archivo que descarga, en cuanto termina",
                "Every file you download, as soon as it's done"
            )
        } else {
            t!("Su página está apagada", "Its page is off")
        }),
        &mut s.shelf_downloads,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.shelf.hint",
        Some((Icon::Folder, Color::hex(0x0A84FF))),
        t!("Enseñar dónde soltar", "Show where to drop"),
        Some(if s.pages.shelf {
            t!(
                "El notch sale cuando arrastra un archivo",
                "The notch comes out when you drag a file"
            )
        } else {
            t!("Su página está apagada", "Its page is off")
        }),
        &mut s.shelf_hint,
    );
    ctl.enable(ui, true);
    p.note(
        ui,
        ctl,
        &tf!(
            "El estante guarda dónde está cada archivo, no una copia: hasta {}. Si se llena, las descargas más antiguas dejan sitio; lo que pone usted se queda. Quitar uno de aquí no lo borra del PC.",
            "The shelf remembers where each file is, not a copy: up to {}. When it is full, the oldest downloads make room; what you put there yourself stays. Taking one off here does not delete it from your PC.",
            notchi_core::shelf::MAX_ITEMS
        ),
    );
}

/// El historial del portapapeles (D142): de serie, solo en memoria.
fn clipboard(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.clip.keep",
        Some((Icon::Clipboard, Color::hex(0x0A84FF))),
        t!("Guardar el historial del portapapeles", "Save clipboard history"),
        Some(t!("Si no, se borra al cerrar Brimsy", "Otherwise it's cleared when Brimsy closes")),
        &mut s.keep_clipboard,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.clip.images",
        Some((Icon::Copy, Color::hex(0x5AC8FA))),
        t!("Imágenes en el portapapeles", "Images in the clipboard"),
        Some(t!(
            "Las capturas y las imágenes copiadas, junto a los textos",
            "Screenshots and copied images, next to the texts"
        )),
        &mut s.clip_images,
    );
    p.note(
        ui,
        ctl,
        t!(
            "Lo que los gestores de contraseñas marcan como privado nunca entra en el historial, y nada sale del PC. Las imágenes esperan en una carpeta de Brimsy, que se vacía al cerrar si no guarda el historial.",
            "Anything password managers mark as private never enters the history, and nothing leaves your PC. Images wait in a folder of Brimsy's own, which is emptied on closing unless you save the history."
        ),
    );
    let snips = (Section::AppNotices, sidebar::entry(Section::AppNotices));
    p.see(ui, ctl, t!("Una foto de cada recorte:", "A photo of every snip:"), &[snips]);
}

/// Los seis puntos que dicen que la fila `r` se puede arrastrar.
fn grip(ui: &mut Ui, r: Rect, ink: Color) {
    for i in 0..6 {
        let (col, line) = ((i % 2) as f32, (i / 2) as f32);
        let dot = Point::new(r.x + 6.5 + col * 4.0, r.center().y + (line - 1.0) * 4.0);
        ui.c.fill_circle(dot, 1.0, ink);
    }
}

/// Ajustes > Dispositivos (spec de dispositivos, 6.3).
fn devices_section(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, list: &[notchi_core::devices::Device]) {
    use notchi_core::settings::DeviceView;
    let more = [t!("Ratones, teclados, auriculares y mandos, por Bluetooth o con su propio receptor. Brimsy solo les pregunta cuánta batería les queda, y nada sale del PC. No todos lo dicen: los que callan salen sin batería. Cuando ha medido lo que gasta uno, dice también las horas que le quedan.", "Mice, keyboards, headphones and controllers, over Bluetooth or with their own receiver. Brimsy only asks how much battery they have left, and nothing leaves your PC. Not every device tells: the ones that don't are listed without a battery. Once it has measured how fast one runs down, it also says how many hours are left.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 2], &more);
    let green = Color::hex(0x30D158);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.dev.enabled",
        None,
        t!("Leer la batería", "Read device battery"),
        Some(t!("Inalámbricos, cada pocos minutos", "Wireless, every few minutes")),
        &mut s.devices.enabled,
    );
    let on = s.devices.enabled;
    // El buscador de la barra de tareas ocupa su sitio.
    let no_room = s.taskbar_row && s.taskbar_search;
    ctl.enable(ui, on && !no_room);
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.dev.bar",
        None,
        t!("Mostrar en la barra", "Show in the bar"),
        Some(if no_room {
            t!("No caben junto al buscador", "No room next to the search field")
        } else {
            t!(
                "Con su batería, en lo alto del notch",
                "With their battery, along the top of the notch"
            )
        }),
        &mut s.devices.in_bar,
    );
    ctl.enable(ui, true);

    ctl.enable(ui, on && s.pages.devices);
    let title = t!("En la página Dispositivos", "On the Devices page");
    p.header(ui, ctl, title);
    const VIEWS: [DeviceView; 2] = [DeviceView::Tiles, DeviceView::List];
    let names = [t!("Casillas", "Tiles"), t!("Lista", "List")];
    let at = VIEWS.iter().position(|v| *v == s.devices.view).unwrap_or(0);
    let picked = p.tiles(ui, ctl, ("set.dev.view", title), &names, at, |ui, i, r| {
        view_preview(ui, r, VIEWS[i])
    });
    if let Some(i) = picked {
        s.devices.view = VIEWS[i];
    }
    p.note(
        ui,
        ctl,
        t!("Un clic en un dispositivo enseña más de él; un Bluetooth de sonido se desconecta desde ahí. Con más de cuatro, las casillas se hacen filas. La batería se dibuja como la eligió en Notch cerrado.", "Click a device to see more of it; a Bluetooth audio one can be disconnected there. With more than four, the tiles become rows. The battery is drawn the way you chose under Closed notch."),
    );

    ctl.enable(ui, true);
    p.header(ui, ctl, t!("Avisos", "Notifications"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    let title = t!("Avisar al conectarse uno", "Tell me when one connects");
    gear_news(ui, ctl, rows[0], None, title, &mut s.notices);
    ctl.enable(ui, on);
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.dev.alert",
        None,
        t!("Avisar con batería baja", "Low battery alert"),
        Some(t!("Una vez, cada vez que se queda sin carga", "Once, each time one runs low")),
        &mut s.devices.low_alert,
    );
    let (lo, hi) = notchi_core::settings::LOW_THRESHOLD_RANGE;
    let mut t = s.devices.low_threshold as u32;
    let label = notchi_core::i18n::percent(t);
    stepper_row(
        ui,
        ctl,
        rows[2],
        "set.dev.threshold",
        t!("Avisar por debajo de", "Alert below"),
        Some(t!("Lo que le queda al dispositivo", "What the device has left")),
        &mut t,
        (lo as u32, hi as u32, 5),
        &label,
    );
    s.devices.low_threshold = t as u8;
    ctl.enable(ui, true);
    let notices = (Section::PcNotices, sidebar::entry(Section::PcNotices));
    p.see(ui, ctl, also_under(), &[notices]);

    p.header(ui, ctl, t!("Detectados", "Detected"));
    if list.is_empty() {
        let text = if on {
            t!(
                "Ninguno todavía. Encienda un dispositivo y espere un par de minutos.",
                "None yet. Turn a device on and give it a couple of minutes."
            )
        } else {
            t!(
                "Active «Leer la batería» y sus dispositivos salen aquí.",
                "Turn on Read device battery and your devices appear here."
            )
        };
        p.note(ui, ctl, text);
        return;
    }
    let rows = p.card(ui, ctl, &vec![RowKind::TwoLine; list.len()]);
    for (i, (d, r)) in list.iter().zip(rows).enumerate() {
        let level = d.battery.map(|b| notchi_core::i18n::percent(b.percent));
        let sub = [crate::pages::devices::via_text(d).map(str::to_string), level];
        let sub = sub.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let mut shown = !s.devices.hidden.contains(&d.id.0);
        let icon = crate::activities::device_icon(d.kind);
        let slot = row(ui, r, Some((icon, green)), &d.name, Some(&sub), SWITCH_W, ctl.c());
        if let Some(v) = toggle_switch(ui, ctl, wid_n("set.dev.show", i as u64), slot, shown) {
            shown = v;
            s.devices.hidden.retain(|h| *h != d.id.0);
            if !shown {
                s.devices.hidden.push(d.id.0.clone());
            }
        }
    }
    p.note(
        ui,
        ctl,
        t!(
            "Los que apague no salen en el notch ni avisan.",
            "The ones you turn off stay out of the notch and don't alert you."
        ),
    );
}

/// La página Dispositivos en pequeño: en casillas o en una lista.
fn view_preview(ui: &mut Ui, r: Rect, view: notchi_core::settings::DeviceView) {
    use notchi_core::settings::DeviceView;
    ui.c.fill_rrect(r, 10.0, Color::black(1.0));
    let (soft, ink, green) = (Color::white(0.16), Color::white(0.75), Color::hex(0x30D158));
    let a = r.inset(9.0, 8.0);
    for i in 0..3 {
        let i = i as f32;
        if view == DeviceView::Tiles {
            let w = (a.w - 10.0) / 3.0;
            let t = Rect::new(a.x + i * (w + 5.0), a.y, w, a.h);
            ui.c.fill_rrect(t, 5.0, soft);
            ui.c.fill_circle(Point::new(t.center().x, t.y + 9.0), 3.0, ink);
            ui.c.fill_rrect(Rect::from_center(Point::new(t.center().x, t.bottom() - 7.0), 12.0, 5.0), 1.5, green);
        } else {
            let y = a.y + 4.0 + i * 10.0;
            ui.c.fill_circle(Point::new(a.x + 5.0, y), 2.5, ink);
            ui.c.fill_rrect(Rect::new(a.x + 13.0, y - 1.5, a.w * 0.4, 3.0), 1.5, soft);
            ui.c.fill_rrect(Rect::new(a.right() - 14.0, y - 2.5, 12.0, 5.0), 1.5, green);
        }
    }
}

/// A quién calla "No molestar", como en un teléfono.
fn dnd_holds(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, q: &mut notchi_core::hush::Quiet) {
    p.header(ui, ctl, t!("Mientras está puesto, calla", "While it's on, keep away"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 7]);
    let all = [
        (
            "set.dnd.helpers",
            t!("Ayudantes de IA", "AI helpers"),
            t!(
                "Sus avisos y la mascota que trabaja con ellos",
                "Their notices, and the mascot working along"
            ),
            &mut q.helpers,
        ),
        (
            "set.dnd.mascot",
            t!("Mascota", "Mascot"),
            t!("Sus visitas y sus siestas", "Its visits and its naps"),
            &mut q.mascot,
        ),
        (
            "set.dnd.programs",
            t!("Avisos de los programas", "App notifications"),
            t!(
                "Mensajes, correo y lo demás que llega a Windows",
                "Messages, mail and whatever else Windows gets"
            ),
            &mut q.programs,
        ),
        (
            "set.dnd.pc",
            t!("PC y dispositivos", "PC and devices"),
            t!(
                "Batería, red, descargas y versiones nuevas",
                "Battery, network, downloads and updates"
            ),
            &mut q.pc,
        ),
        (
            "set.dnd.reminders",
            t!("Recordatorios", "Reminders"),
            t!(
                "Agua, tareas, citas y pausas; salen al quitarlo",
                "Water, tasks, appointments and breaks; they come out afterwards"
            ),
            &mut q.reminders,
        ),
        (
            "set.dnd.clock",
            t!("Pomodoro y temporizador", "Pomodoro and timer"),
            t!("El aviso de que se acabó el tiempo", "The notice that the time is up"),
            &mut q.clock,
        ),
        (
            "set.dnd.sounds",
            t!("Sonidos", "Sounds"),
            t!("Lo que sí sale, sale en silencio", "What does come through stays silent"),
            &mut q.sounds,
        ),
    ];
    for (r, (key, title, sub, on)) in rows.into_iter().zip(all) {
        switch_row(ui, ctl, r, key, None, title, Some(sub), on);
    }
    p.note(
        ui,
        ctl,
        t!(
            "El volumen, el brillo y sus recortes se ven siempre. También se pone con un atajo, o con un clic derecho en el icono junto al reloj.",
            "Volume, brightness and your snips always show. You can also switch it with a shortcut, or by right-clicking the icon next to the clock."
        ),
    );
}

fn notices(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let head = p.free_card(ui, ctl, notchi_core::settings_layout::ROW_H2);
    let id = wid("set.dnd");
    let text = (
        t!("No molestar", "Do not disturb"),
        t!("Calla lo que elija aquí", "Keeps away what you choose here"),
    );
    let open = ctl.fold_beside(ui, id, head, Icon::Moon, text, &mut s.dnd);
    p.under(ui, ctl, (id, head, open), INDENT, |ui, ctl, p| {
        dnd_holds(ui, ctl, p, &mut s.dnd_holds)
    });
    let keys = (Section::Shortcuts, sidebar::entry(Section::Shortcuts));
    p.see(ui, ctl, with_a_key(), &[keys]);
}

/// Lo que se dice donde nada vale sin encender antes otra cosa.
fn turn_on_first() -> &'static str {
    t!("Encienda antes:", "Turn this on first:")
}

/// Lo que se dice junto a un enlace a los atajos.
fn with_a_key() -> &'static str {
    t!("También con una tecla:", "With a key as well:")
}

/// Lo mismo, junto a uno que lleva a donde se repite el ajuste.
fn also_under() -> &'static str {
    t!("También está en:", "Also under:")
}

/// Los avisos de los programas, en lugar de los de Windows, y la foto de cada
/// recorte.
fn app_notices(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let more = [t!("Los avisos de sus programas salen en el notch y no en la esquina. Para que no salgan dos veces, Brimsy calla los de Windows con su No molestar. Al apagar esto o cerrar Brimsy, Windows queda como estaba.", "Your programs' notifications come out in the notch instead of in the corner. So they don't show twice, Brimsy silences Windows with its Do not disturb. Turn this off or close Brimsy, and Windows is back as it was.")];
    let rows = p.card_told_icons(ui, ctl, &[RowKind::TwoLine; 3], &more);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.windows_notes",
        Some((Icon::Bell, Color::hex(0x0A84FF))),
        t!("Avisos de los programas en el notch", "App notifications in the notch"),
        Some(t!(
            "Pone el No molestar de Windows mientras está encendido",
            "Keeps Windows' Do not disturb on while this is on"
        )),
        &mut s.windows_notes,
    );
    note_time(ui, ctl, rows[1], s);
    let snips = s.pages.clipboard && s.clip_images;
    ctl.enable(ui, snips);
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.snip_notice",
        Some((Icon::Scissors, Color::hex(0x30D158))),
        t!("Una foto de cada recorte", "A photo of every snip"),
        Some(if snips {
            t!(
                "Al recortar la pantalla, con botones para editarlo y guardarlo",
                "When you snip the screen, with buttons to edit and save it"
            )
        } else {
            t!(
                "Necesita la página Portapapeles con sus imágenes",
                "Needs the Clipboard page with its images"
            )
        }),
        &mut s.snip_notice,
    );
    ctl.enable(ui, true);
    if !snips {
        p.see(
            ui,
            ctl,
            t!("Encenderla en:", "Turn it on under:"),
            &[(Section::Clipboard, Section::Clipboard.title())],
        );
    }
}

/// Lo que le pasa al PC y a lo que se conecta a él.
fn pc_notices(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 4]);
    let n = &mut s.notices;
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.n.charger",
        Some((Icon::Bolt, Color::hex(0x30D158))),
        t!("Cargador", "Charger"),
        Some(t!("Al enchufarlo y al desenchufarlo", "When you plug it in or unplug it")),
        &mut n.charger,
    );
    let icon = Some((Icon::Devices, Color::hex(0x0A84FF)));
    gear_news(ui, ctl, rows[1], icon, t!("Dispositivos", "Devices"), n);
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.n.network",
        Some((Icon::Wifi, Color::hex(0x64D2FF))),
        "Internet",
        Some(t!(
            "Al perder la conexión y al volver",
            "When the connection drops and when it is back"
        )),
        &mut n.network,
    );
    switch_row(
        ui,
        ctl,
        rows[3],
        "set.in_use",
        Some((Icon::Mic, Color::hex(0xFF9F0A))),
        t!("Micrófono y cámara en uso", "Microphone and camera in use"),
        Some(t!(
            "Un punto en el notch mientras un programa los usa",
            "A dot on the notch while a program uses them"
        )),
        &mut s.in_use_dot,
    );
    let devices = (Section::Devices, Section::Devices.title());
    p.see(ui, ctl, t!("Con la batería baja:", "When a battery runs low:"), &[devices]);
}

/// Lo que enseña el notch al cambiar algo: el volumen, el brillo, una tecla.
fn huds(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 8]);
    let h = &mut s.huds;
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.h.volume",
        Some((Icon::Volume, Color::hex(0xFF375F))),
        t!("Volumen", "Volume"),
        Some(t!("Enseña el nivel en el notch", "Shows the level in the notch")),
        &mut h.volume,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.h.brightness",
        Some((Icon::Sun, Color::hex(0xFF9F0A))),
        t!("Brillo", "Brightness"),
        Some(t!("Enseña el nivel en el notch", "Shows the level in the notch")),
        &mut h.brightness,
    );
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.h.microphone",
        Some((Icon::Mic, Color::hex(0xFF453A))),
        t!("Micrófono", "Microphone"),
        Some(t!("Dice si queda silenciado o no", "Says whether it is muted or not")),
        &mut h.microphone,
    );
    switch_row(
        ui,
        ctl,
        rows[3],
        "set.h.caps",
        Some((Icon::CapsLock, Color::hex(0x8E8E93))),
        t!("Bloq Mayús", "Caps Lock"),
        Some(t!("Dice si queda activado o no", "Says whether it is on or off")),
        &mut h.caps_lock,
    );
    switch_row(
        ui,
        ctl,
        rows[4],
        "set.h.num",
        Some((Icon::NumLock, Color::hex(0x8E8E93))),
        t!("Bloq Num", "Num Lock"),
        Some(t!("Dice si queda activado o no", "Says whether it is on or off")),
        &mut h.num_lock,
    );
    switch_row(
        ui,
        ctl,
        rows[5],
        "set.h.language",
        Some((Icon::Keyboard, Color::hex(0x8E8E93))),
        t!("Idioma del teclado", "Keyboard language"),
        Some(t!("Dice a cuál ha cambiado", "Says which one you switched to")),
        &mut h.language,
    );
    switch_row(
        ui,
        ctl,
        rows[6],
        "set.h.airplane",
        Some((Icon::Plane, Color::hex(0x0A84FF))),
        t!("Modo avión", "Airplane mode"),
        Some(t!("Dice si queda activado o no", "Says whether it is on or off")),
        &mut h.airplane,
    );
    let covered = s.huds.volume || s.huds.brightness;
    ctl.enable(ui, covered);
    switch_row(
        ui,
        ctl,
        rows[7],
        "set.hide_windows_hud",
        Some((Icon::Volume, Color::hex(0x0A84FF))),
        t!("Quitar la barra de volumen de Windows", "Hide Windows' volume bar"),
        Some(t!(
            "También la del brillo; las enseña el notch",
            "The brightness one too, the notch shows them"
        )),
        &mut s.hide_windows_hud,
    );
    ctl.enable(ui, true);
    p.note(
        ui,
        ctl,
        t!(
            "Con Bloq Mayús, Bloq Num e Idioma del teclado apagados, Brimsy deja de mirar el teclado.",
            "With Caps Lock, Num Lock and Keyboard language off, Brimsy stops watching the keyboard."
        ),
    );
}

/// Las pausas para moverse, y cada cuánto si están encendidas.
fn moves(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::MOVE_RANGE;
    let m = &mut s.moves;
    let more = [t!(
        "Cinco minutos sin tocar el ratón ni el teclado ya cuentan como pausa. Durante una concentración del Pomodoro, espera.",
        "Five minutes away from the mouse and keyboard already count as a break. It waits while a Pomodoro focus is running."
    )];
    let rows = p.card_told_icons(ui, ctl, &[RowKind::TwoLine; 2][..if m.on { 2 } else { 1 }], &more);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.moves",
        Some((Icon::Coffee, Color::hex(0x30D158))),
        t!("Recordar moverse", "Remind me to move"),
        Some(t!("Tras mucho rato seguido ante el PC", "After a long stretch at the PC")),
        &mut m.on,
    );
    if let Some(r) = rows.get(1) {
        let label = format!("{} min", m.every_min);
        let title = t!("Cada", "Every");
        let range = (MOVE_RANGE.0, MOVE_RANGE.1, 5);
        let sub = t!("De uso seguido del PC", "Of using the PC without a break");
        stepper_row(ui, ctl, *r, "set.moves.every", title, Some(sub), &mut m.every_min, range, &label);
    }
    let pages = [Section::Water, Section::Todo, Section::Calendar, Section::Pomodoro].map(|s| (s, s.title()));
    p.see(ui, ctl, t!("Otros recordatorios:", "Other reminders:"), &pages);
}

/// Cuánto se quedan los avisos.
fn note_time(ui: &mut Ui, ctl: &mut Ctl, r: Rect, s: &mut Settings) {
    use notchi_core::panels::NoteTime;
    let slot = row(
        ui,
        r,
        Some((Icon::Timer, Color::hex(0xFF9F0A))),
        t!("Cuánto se quedan", "How long they stay"),
        Some(t!(
            "También los de la IA; bajo el puntero, esperan",
            "Your AI helpers' too; they wait under the pointer"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = NoteTime::ALL.map(|k| match k {
        NoteTime::Brief => t!("2,5 s", "2.5 s"),
        NoteTime::Normal => "4 s",
        NoteTime::Long => "7 s",
        NoteTime::Longer => "12 s",
    });
    let at = NoteTime::ALL.iter().position(|k| *k == s.note_time).unwrap_or(1);
    if let Some(i) = segmented(ui, ctl, wid("set.note_time"), slot, &names, at) {
        s.note_time = NoteTime::ALL[i];
    }
}

/// De qué aparatos que se conectan se avisa. Está en los avisos y en la página
/// Dispositivos.
fn gear_news(ui: &mut Ui, ctl: &mut Ctl, r: Rect, icon: Option<(Icon, Color)>, title: &str, n: &mut notchi_core::settings::NoticeToggles) {
    use notchi_core::settings::GearNews;
    let slot = row(
        ui,
        r,
        icon,
        title,
        Some(t!("Al conectarse, con su batería", "When one connects, with its battery")),
        SEGMENTED_W,
        ctl.c(),
    );
    const ALL: [GearNews; 4] = [GearNews::All, GearNews::Bluetooth, GearNews::Audio, GearNews::Off];
    let at = ALL.iter().position(|g| *g == n.gear).unwrap_or(0);
    let names = [
        t!("Todos", "All"),
        t!("Solo Bluetooth", "Bluetooth only"),
        t!("Solo sonido", "Audio only"),
        t!("Desactivado", "Off"),
    ];
    if let Some(i) = segmented(ui, ctl, wid("set.n.headphones"), slot, &names, at) {
        n.gear = ALL[i];
    }
}

/// Con qué suenan los avisos: un altavoz por juego de sonidos. Al pulsarlo se oye
/// y queda elegido.
fn alert_sound(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::AlertSound;
    use notchi_core::settings_layout::ROW_H2;
    let area = p.free_card(ui, ctl, ROW_H2 + LISTEN_H);
    row(
        ui,
        Rect::new(area.x, area.y, area.w, ROW_H2),
        Some((Icon::Bell, Color::hex(0xFF9F0A))),
        t!("Sonido de los avisos", "Alert sound"),
        Some(t!(
            "Pulse uno para elegirlo, y otra vez para oír sus otras melodías",
            "Click one to choose it, and again to hear its other tunes"
        )),
        0.0,
        ctl.c(),
    );
    let names = AlertSound::ALL.map(|v| match v {
        AlertSound::Notchi => t!("Campanas", "Bells"),
        AlertSound::Marimba => "Marimba",
        AlertSound::Glass => t!("Cristal", "Glass"),
        AlertSound::Soft => t!("Suave", "Soft"),
        AlertSound::Arcade => t!("Consola", "Arcade"),
        AlertSound::Windows => "Windows",
        AlertSound::Off => t!("Ninguno", "None"),
    });
    let w = ((area.w - 24.0) / names.len() as f32).min(96.0);
    let x0 = area.center().x - w * names.len() as f32 / 2.0;
    for (i, (sound, name)) in AlertSound::ALL.into_iter().zip(names).enumerate() {
        let r = Rect::new(x0 + w * i as f32, area.y + ROW_H2 + 2.0, w, LISTEN_H - 16.0);
        let chosen = sound == s.alert_sound;
        let silent = sound == AlertSound::Off;
        if speaker(ui, ctl, wid_n("set.alert_sound", i as u64), r, name, chosen, silent) {
            use notchi_core::chime::Chime;
            // Al cambiarlo ya suena solo (`apply_settings`); pulsado otra vez,
            // la melodía siguiente: cada aviso tiene la suya.
            ctl.tune = if chosen { (ctl.tune + 1) % Chime::ALL.len() } else { 0 };
            if chosen {
                crate::services::sound::play(Chime::ALL[ctl.tune], sound);
            }
            s.alert_sound = sound;
        }
    }
    let own = [
        (Section::Pomodoro, Section::Pomodoro.title()),
        (Section::AgentNotices, sidebar::entry(Section::AgentNotices)),
    ];
    p.see(ui, ctl, t!("Con sonido o sin él:", "With or without a sound:"), &own);
}

/// Si la hay, cuál es, su color y su nombre.
fn mascot(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.mascot",
        None,
        t!("Mascota", "Mascot"),
        Some(t!("Sale cuando no usa el PC", "Comes out when you're away")),
        &mut s.mascot,
    );
    if s.mascot {
        mascots::mascots(ui, ctl, p, s);
        let helpers = (Section::Agents, sidebar::entry(Section::Agents));
        p.see(ui, ctl, t!("Una para cada ayudante de IA:", "One for each AI helper:"), &[helpers]);
    }
}

/// Cuándo sale la mascota, y lo que hace mientras se usa el PC.
fn visits(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let more = [t!(
        "No sale con música sonando, en pantalla completa ni en minimalista.",
        "It doesn't appear while music is playing, in full screen or in minimal mode."
    )];
    if !s.mascot {
        p.see(ui, ctl, turn_on_first(), &[(Section::Mascot, sidebar::entry(Section::Mascot))]);
    }
    ctl.enable(ui, s.mascot);
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
    let sub = t!("Sin tocar el ratón ni el teclado", "Without touching the mouse or keyboard");
    let slot = row(ui, rows[0], None, t!("Sale tras", "Appears after"), Some(sub), SEGMENTED_W, ctl.c());
    let at = MASCOT_AFTER_OPTIONS.iter().position(|v| *v == s.mascot_after_s).unwrap_or(2);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.mascot.after"),
        slot,
        &["30 s", "1 min", t!("1,5 min", "1.5 min"), "3 min"],
        at,
    ) {
        s.mascot_after_s = MASCOT_AFTER_OPTIONS[i];
    }
    character(ui, ctl, p, s);
    ctl.enable(ui, true);
}

/// Lo que hace la mascota mientras se usa el PC: un carácter ya hecho y,
/// desplegado, cada cosa por separado, como lo que calla "No molestar".
fn character(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::MascotMood;
    let does = s.antics();
    let (n, all) = does.count();
    let sub = match does.any() {
        false => t!("Solo sale cuando no usa el PC", "Only appears when you're away").to_string(),
        true => tf!(
            "Hace {} de {} animaciones; pulse para elegir",
            "Does {} of {} animations; click to choose",
            n,
            all
        ),
    };
    let head = p.free_card(ui, ctl, notchi_core::settings_layout::ROW_H2);
    let id = wid("set.mascot.does");
    let text = (t!("Carácter", "Character"), sub.as_str());
    let (open, slot) = ctl.fold_with(ui, id, head, None, text, SEGMENTED_W);
    const MOODS: [MascotMood; 3] = [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful];
    let own = s.mascot_own.is_some();
    let at = MOODS
        .iter()
        .position(|v| *v == s.mascot_mood)
        .filter(|_| !own)
        .unwrap_or(MOODS.len());
    let labels = [
        t!("Tranquila", "Quiet"),
        t!("Normal", "Normal"),
        t!("Juguetona", "Playful"),
        t!("Personalizado", "Custom"),
    ];
    // Lo suyo solo se nombra: para llegar a ello están los interruptores.
    let labels = &labels[..if own { 4 } else { 3 }];
    if let Some(m) = segmented(ui, ctl, wid("set.mascot.mood"), slot, labels, at).and_then(|i| MOODS.get(i)) {
        (s.mascot_mood, s.mascot_own) = (*m, None);
    }
    p.under(ui, ctl, (id, head, open), INDENT, |ui, ctl, p| mascot_does(ui, ctl, p, s));
}

/// Cada cosa que hace, con cuándo: un grupo por fila y, desplegada, cada
/// animación suya.
fn mascot_does(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::antics::{Bit, Group};
    use notchi_core::settings_layout::ROW_H2;
    let mut a = s.antics();
    let groups = [
        (
            Group::Celebrates,
            "set.does.celebrates",
            t!("Bebe y celebra con usted", "Drinks and celebrates with you"),
            t!(
                "Agua, descansos, la última tarea, un ayudante de IA que acaba",
                "Water, breaks, the last task of the day, an AI helper that is done"
            ),
        ),
        (
            Group::Worries,
            "set.does.worries",
            t!("Se preocupa por la batería", "Worries about the battery"),
            t!(
                "La del PC y la de sus aparatos, y se alivia con el cargador",
                "Your PC's and your devices', and is relieved once you plug in"
            ),
        ),
        (
            Group::Notices,
            "set.does.notices",
            t!("Actúa en los avisos", "Acts in the notices"),
            t!(
                "Come descargas, abre regalos y fotografía recortes",
                "Eats downloads, unwraps updates, photographs snips"
            ),
        ),
        (
            Group::Lingers,
            "set.does.lingers",
            t!("Se queda al volver usted", "Stays when you come back"),
            t!(
                "Mira el puntero un momento, y bosteza si el PC durmió mucho",
                "Watches the pointer, and yawns after your PC slept long"
            ),
        ),
        (
            Group::Petted,
            "set.does.petted",
            t!("Se deja acariciar", "Likes to be petted"),
            t!(
                "Un clic la hace sonreír; demasiados la marean",
                "A click makes it smile; too many make it dizzy"
            ),
        ),
        (
            Group::Music,
            "set.does.music",
            t!("Se mece con la música", "Sways to your music"),
            t!(
                "Cuando empieza una canción, cada diez minutos como mucho",
                "When a song starts, once every ten minutes at most"
            ),
        ),
        (
            Group::Keys,
            "set.does.keys",
            t!("Contesta a teclas y atajos", "Reacts to keys and shortcuts"),
            t!(
                "Bloq Mayús, volumen, brillo, No molestar y Pomodoro",
                "Caps Lock, volume, brightness, Do not disturb and Pomodoro"
            ),
        ),
        (
            Group::Calls,
            "set.does.calls",
            t!("Se fija en la cámara y el micrófono", "Notices the camera and microphone"),
            t!(
                "Un guiño cuando un programa empieza a usarlos",
                "A wink when a program starts using them"
            ),
        ),
    ];
    let ids: Vec<_> = groups.iter().map(|g| wid(g.1)).chain([wid("set.does.helpers")]).collect();
    for (i, (g, key, title, sub)) in groups.into_iter().enumerate() {
        match g {
            Group::Celebrates => p.header(ui, ctl, t!("Mientras usa el PC", "While you use your PC")),
            // Lo que añade la Juguetona, aparte: se ve qué cambia al elegirla.
            Group::Music => p.header(ui, ctl, t!("Juguetona hace además", "Playful also does")),
            _ => {}
        }
        let mut on = a.on(g);
        let head = p.free_card(ui, ctl, ROW_H2);
        if Bit::of(g).next().is_none() {
            switch_row(ui, ctl, head, key, None, title, Some(sub), &mut on);
            a.set_group(g, on);
        } else {
            let open = ctl.fold_switch(ui, ids[i], &ids, head, title, Some(sub), &mut on);
            if on != a.on(g) {
                a.set_group(g, on);
            }
            if on {
                p.under(ui, ctl, (ids[i], head, open), INDENT, |ui, ctl, p| {
                    mascot_bits(ui, ctl, p, &mut a, g)
                });
            }
        }
    }
    p.header(ui, ctl, t!("Siempre", "Always"));
    p.fold(
        ui,
        ctl,
        "set.does.helpers",
        t!("En los avisos de sus ayudantes de IA", "In your AI helpers' notices"),
        t!(
            "Con cualquier carácter; si se apaga, da el aviso quieta",
            "With any character; switched off, it tells you without moving"
        ),
        |ui, ctl, p| {
            p.x += INDENT;
            p.w -= INDENT;
            mascot_bits(ui, ctl, p, &mut a, Group::Helpers);
        },
    );
    if a != s.antics() {
        s.set_antics(a);
    }
    p.note(
        ui,
        ctl,
        t!(
            "Abra una fila para apagar una sola animación. Pase lo que pase aquí, sale cuando no usa el PC y acompaña a sus ayudantes de IA, que tienen sus propios ajustes.",
            "Open a row to switch off a single animation. Whatever you choose here, it still comes out when you're away and works along with your AI helpers, which have their own settings."
        ),
    );
}

/// Las animaciones del grupo `g`, cada una con su interruptor.
fn mascot_bits(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, a: &mut notchi_core::antics::Antics, g: notchi_core::antics::Group) {
    use notchi_core::antics::Bit;
    let bits: Vec<Bit> = Bit::of(g).collect();
    let rows = p.card(ui, ctl, &vec![RowKind::TwoLine; bits.len()]);
    for (r, b) in rows.into_iter().zip(bits) {
        let (title, sub) = bit_text(b);
        let mut on = a.does(b);
        let slot = row(ui, r, None, title, Some(sub), SWITCH_W, ctl.c());
        if let Some(v) = toggle_switch(ui, ctl, wid_n("set.does.bit", b as u64), slot, on) {
            on = v;
            a.set_bit(b, on);
        }
    }
}

/// Cuándo sale, y qué hace.
fn bit_text(b: notchi_core::antics::Bit) -> (&'static str, &'static str) {
    use notchi_core::antics::Bit;
    match b {
        Bit::Drinks => (
            t!("Un trago de agua", "A drink of water"),
            t!("Bebe con usted", "Drinks along with you"),
        ),
        Bit::Goals => (
            t!("Algo conseguido", "Something achieved"),
            t!(
                "Su objetivo de agua, o un ayudante de IA que acaba: sonríe",
                "Your water goal, or an AI helper that is done: it beams"
            ),
        ),
        Bit::AllDone => (
            t!("La última tarea del día", "The last task of the day"),
            t!("Salta entre estrellas", "Jumps among the stars"),
        ),
        Bit::Rounds => (
            t!("Las fases del Pomodoro", "Pomodoro rounds"),
            t!(
                "Un café para descansar, y seria para concentrarse",
                "A coffee for the break, a serious look for focus"
            ),
        ),
        Bit::LowBattery => (
            t!("La batería del PC", "Your PC's battery"),
            t!(
                "Se preocupa si queda poca, hasta que llega el cargador",
                "Worries when it runs low, until you plug in"
            ),
        ),
        Bit::Charger => (
            t!("El cargador", "The charger"),
            t!(
                "Se llena de energía, y saca un escudo al llegar al límite",
                "Lights up, and holds a shield once the limit is reached"
            ),
        ),
        Bit::LowDevice => (
            t!("Un aparato con poca batería", "A device running low"),
            t!("Se queda sin fuerzas, como él", "Runs out of strength along with it"),
        ),
        Bit::Downloads => (
            t!("Descargas y archivos", "Downloads and files"),
            t!("Se come lo que llega al Estante", "Eats what lands on the Shelf"),
        ),
        Bit::Thirst => (
            t!("Hora de beber", "Time to drink"),
            t!("Mira con sed una gota", "Looks thirstily at a drop"),
        ),
        Bit::Network => (
            t!("Internet se va y vuelve", "Internet goes and comes back"),
            t!(
                "Un enchufe suelto, que se vuelve a unir",
                "A pulled plug, which clicks together again"
            ),
        ),
        Bit::Headphones => (
            t!("Auriculares conectados", "Headphones connected"),
            t!("Se pone los suyos y sigue el ritmo", "Puts on its own and nods along"),
        ),
        Bit::Controller => (
            t!("Mando conectado", "Controller connected"),
            t!("Juega un momento con él", "Plays with it for a moment"),
        ),
        Bit::Updates => (
            t!("Versiones nuevas de Brimsy", "New versions of Brimsy"),
            t!("Un regalo, y luego un gorro de fiesta", "A present, and a party hat afterwards"),
        ),
        Bit::Tasks => (
            t!("Tareas a su hora y temporizadores", "Tasks that are due, and timers"),
            t!(
                "Un despertador; un guiño si está hecha, un bostezo si espera",
                "An alarm clock; a wink when it's done, a yawn when it's snoozed"
            ),
        ),
        Bit::Questions => (
            t!("Preguntas de Brimsy", "Questions from Brimsy"),
            t!("Su cara sigue el ratón al Sí o al No", "Its face follows your mouse to Yes or No"),
        ),
        Bit::Snips => (
            t!("Recortes de pantalla", "Screen snips"),
            t!("Hace la foto con su cámara", "Takes the photo with its camera"),
        ),
        Bit::Stays => (
            t!("Tras el saludo", "After saying hello"),
            t!("Se queda un momento mirando el puntero", "Stays a moment and watches the pointer"),
        ),
        Bit::WakesUp => (
            t!("Cuando el PC durmió mucho", "When your PC slept long"),
            t!("Bosteza y se despereza", "Yawns and stretches"),
        ),
        Bit::Dizzy => (
            t!("Muchos clics seguidos", "Many clicks in a row"),
            t!("Se marea", "Makes it dizzy"),
        ),
        Bit::CapsLock => (
            t!("Bloq Mayús", "Caps Lock"),
            t!("Grita, y al quitarlo suelta el aire", "Shouts, and breathes out when it's off"),
        ),
        Bit::NumLock => (
            t!("Bloq Num", "Num Lock"),
            t!(
                "Suma las teclas con la cabeza, y al quitarlo suelta el aire",
                "Nods along as the keys light up, and breathes out when it's off"
            ),
        ),
        Bit::Airplane => (
            t!("Modo avión", "Airplane mode"),
            t!(
                "Ve despegar un avión de papel, y lo ve aterrizar",
                "Watches a paper plane take off, and land again"
            ),
        ),
        Bit::MicMute => (
            t!("Micrófono silenciado", "Microphone muted"),
            t!(
                "Mira cómo lo tachan, y le guiña al volver",
                "Watches it get crossed out, and winks when it's back"
            ),
        ),
        Bit::Loud => (
            t!("Sonido muy alto", "Very loud sound"),
            t!("El altavoz la echa para atrás", "The speaker blows it back"),
        ),
        Bit::Mute => (
            t!("Sonido silenciado", "Sound muted"),
            t!(
                "Un aspa le tapa la boca, y al volver toma aire",
                "A cross covers its mouth, and it breathes again when sound returns"
            ),
        ),
        Bit::Bright => (
            t!("Pantalla muy brillante", "Very bright screen"),
            t!("Se pone gafas de sol", "Puts on sunglasses"),
        ),
        Bit::Dark => (
            t!("Pantalla muy oscura", "Very dark screen"),
            t!("Se le ponen los ojos enormes", "Its eyes grow huge"),
        ),
        Bit::Dnd => (
            t!("No molestar", "Do not disturb"),
            t!(
                "Se pone un antifaz, y al quitarlo se despereza",
                "Puts on a sleep mask, and stretches when it's over"
            ),
        ),
        Bit::Timer => (
            t!("El atajo del Pomodoro", "The Pomodoro shortcut"),
            t!(
                "Seria, con un café o en pausa, según lo que empiece",
                "A serious look, a coffee or a rest, depending on what starts"
            ),
        ),
        Bit::Camera => (t!("Cámara", "Camera"), t!("Le guiña un ojo", "Winks at it")),
        Bit::Microphone => (
            t!("Micrófono", "Microphone"),
            t!("Ladea la cabeza y escucha", "Tilts its head and listens"),
        ),
        Bit::HelperWaits => (
            t!("Le espera a usted", "Waiting for you"),
            t!("Da saltitos para que la vea", "Hops to get your attention"),
        ),
        Bit::HelperDone => (
            t!("Acabó su trabajo", "Finished its work"),
            t!("Lo celebra en el aviso", "Cheers in the notice"),
        ),
        Bit::HelperFails => (
            t!("Se paró por un error", "Stopped by an error"),
            t!("Se asusta y se encoge", "Gets a fright and shrinks"),
        ),
    }
}

fn music(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.lyrics",
        None,
        t!("Letras", "Lyrics"),
        Some(t!("Letras sincronizadas en la página Música", "Synced lyrics on the Music page")),
        &mut s.lyrics_online,
    );
    p.note(
        ui,
        ctl,
        t!(
            "Lo único que Brimsy envía por Internet: el título, el artista, el álbum y la duración de la canción, a LRCLIB.",
            "The only thing Brimsy sends over the internet: the song's title, artist, album and length, to LRCLIB."
        ),
    );
    p.header(ui, ctl, t!("Con el notch cerrado", "On the closed notch"));
    while_playing(ui, ctl, p, s);
    let closed = (Section::Playing, sidebar::entry(Section::Playing));
    p.see(ui, ctl, also_under(), &[closed]);
}

fn playing(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    while_playing(ui, ctl, p, s);
    let music = (Section::Music, Section::Music.title());
    p.see(ui, ctl, also_under(), &[music]);
}

/// Lo que enseña el notch cerrado mientras suena algo. Con la carátula, el
/// título, la miniatura o el ecualizador, Brimsy mira lo que suena (D161).
/// Está con lo del notch cerrado y con lo de la música.
fn while_playing(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.equalizer",
        None,
        t!("Ecualizador", "Equalizer"),
        Some(t!("Barras que se mueven con la música", "Bars that move with the music")),
        &mut s.equalizer,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.video_thumb",
        None,
        t!("Miniatura del vídeo", "Video thumbnail"),
        Some(t!(
            "Una imagen del vídeo que está viendo",
            "A picture of the video you are watching"
        )),
        &mut s.video_thumb,
    );
    // Los dos en una lista: cuatro formas de verla, y una sola fila.
    let slot = row(
        ui,
        rows[2],
        None,
        t!("Canción", "Song"),
        Some(t!(
            "Mientras suena, en vez de la batería y la hora",
            "While it plays, instead of the battery and the clock"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    const SONG: [(bool, bool); 4] = [(true, true), (true, false), (false, true), (false, false)];
    let labels = [
        t!("Carátula y título", "Cover and title"),
        t!("Solo la carátula", "Cover only"),
        t!("Solo el título", "Title only"),
        t!("Nada", "Off"),
    ];
    let at = SONG.iter().position(|v| *v == (s.closed_cover, s.closed_music)).unwrap_or(0);
    if let Some(i) = segmented(ui, ctl, wid("set.closed_song"), slot, &labels, at) {
        (s.closed_cover, s.closed_music) = SONG[i];
    }
}

fn pomodoro(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    // El preajuste rellena todo; tocar cualquier valor lo deja en
    // "Personalizado" (D126).
    let more = [t!("Elija uno y se ponen las duraciones, los nombres y el inicio automático de abajo. Si después cambia algo, pasa a «Personalizado» y se queda como lo deje.", "Pick one and it fills in the durations, names and auto start below. Change anything afterwards and it becomes Custom, and stays the way you leave it.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
    let pm = &mut s.pomodoro;
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Preajuste", "Preset"),
        Some(t!("Rellena todo de golpe", "Sets everything at once")),
        SEGMENTED_W,
        ctl.c(),
    );
    let mut labels: Vec<&str> = Preset::ALL.iter().map(|p| p.label()).collect();
    labels.push(t!("Personalizado", "Custom"));
    let at = Preset::of(pm).map_or(Preset::ALL.len(), |p| Preset::ALL.iter().position(|x| *x == p).unwrap_or(0));
    if let Some(i) = dropdown(ui, ctl, wid("set.pomo.preset"), slot, &labels, at) {
        if let Some(preset) = Preset::ALL.get(i) {
            preset.apply(pm);
        }
    }

    p.header(ui, ctl, t!("Duraciones", "Durations"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 4]);
    let l = format!("{} min", pm.focus_min);
    let title = phase_name(pm, Phase::Focus).to_string();
    stepper_row(
        ui,
        ctl,
        rows[0],
        "set.pomo.focus",
        &title,
        Some(t!("Un rato de trabajo", "One stretch of work")),
        &mut pm.focus_min,
        (1, 120, 5),
        &l,
    );
    let l = format!("{} min", pm.short_min);
    let title = phase_name(pm, Phase::ShortBreak).to_string();
    stepper_row(
        ui,
        ctl,
        rows[1],
        "set.pomo.short",
        &title,
        Some(t!("Después de cada uno", "After each one")),
        &mut pm.short_min,
        (1, 60, 1),
        &l,
    );
    let l = format!("{} min", pm.long_min);
    ctl.enable(ui, pm.long_every > 0);
    let title = phase_name(pm, Phase::LongBreak).to_string();
    stepper_row(
        ui,
        ctl,
        rows[2],
        "set.pomo.long",
        &title,
        Some(t!("En lugar del corto, de vez en cuando", "Instead of the short one, now and then")),
        &mut pm.long_min,
        (1, 60, 5),
        &l,
    );
    ctl.enable(ui, true);
    let l = match pm.long_every {
        0 => t!("Nunca", "Never").to_string(),
        1 => t!("Cada vez", "Every time").to_string(),
        n => notchi_core::tf!("Cada {}", "Every {}", n),
    };
    stepper_row(
        ui,
        ctl,
        rows[3],
        "set.pomo.every",
        t!("Frecuencia del largo", "Long break frequency"),
        Some(t!("Tras cuántos ratos de trabajo", "After how many stretches of work")),
        &mut pm.long_every,
        (0, 8, 1),
        &l,
    );

    p.header(ui, ctl, t!("Nombres de las fases", "Phase names"));
    // Los nombres de las fases; vacíos, los de siempre.
    let rows = p.card(ui, ctl, &[RowKind::Plain; 3]);
    let look = field_look(ctl);
    for (r, key, title, buf, phase) in [
        (
            rows[0],
            "set.pomo.name.focus",
            t!("Nombre de la concentración", "Focus name"),
            &mut pm.focus_name,
            Phase::Focus,
        ),
        (
            rows[1],
            "set.pomo.name.short",
            t!("Nombre del descanso", "Break name"),
            &mut pm.short_name,
            Phase::ShortBreak,
        ),
        (
            rows[2],
            "set.pomo.name.long",
            t!("Nombre del descanso largo", "Long break name"),
            &mut pm.long_name,
            Phase::LongBreak,
        ),
    ] {
        let slot = row(ui, r, None, title, None, FIELD_W, ctl.c());
        let field = Rect::new(slot.right() - FIELD_W, slot.center().y - 15.0, FIELD_W, 30.0);
        ui.text_field_with(wid(key), field, buf, phase.label(), PHASE_NAME_MAX, &look);
    }
    p.note(
        ui,
        ctl,
        t!(
            "Déjelo vacío para usar el nombre de siempre.",
            "Leave it empty to use the usual name."
        ),
    );

    p.header(ui, ctl, t!("Inicio automático", "Auto start"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.pomo.auto",
        None,
        t!("Descansos solos", "Auto-start breaks"),
        Some(t!("Si no, espera a que pulse iniciar", "Otherwise it waits for you to press start")),
        &mut pm.auto_breaks,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.pomo.autofocus",
        None,
        t!("Concentración sola", "Auto-start focus"),
        Some(t!("En cuanto acaba el descanso", "As soon as the break is over")),
        &mut pm.auto_focus,
    );
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.pomo.launch",
        None,
        t!("Empezar al iniciar Brimsy", "Start when Brimsy opens"),
        Some(t!("La concentración empieza al arrancar", "Focus begins as soon as it starts")),
        &mut pm.start_on_launch,
    );

    p.header(ui, ctl, t!("Al acabar cada fase", "When a phase ends"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.pomo.open",
        None,
        t!("Avisar en el notch", "Notice in the notch"),
        Some(t!("Con un botón para seguir", "With a button to carry on")),
        &mut pm.open_on_end,
    );
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.pomo.sound",
        None,
        t!("Sonido", "Sound"),
        Some(t!("El que eligió en Avisos", "The one you chose under Notifications")),
        &mut pm.sound,
    );
    let sound = (Section::NoticeSound, Section::NoticeSound.title());
    p.see(ui, ctl, t!("Qué sonido es:", "Which sound that is:"), &[sound]);
}

/// Los colores de un campo de texto en Ajustes, con su tema (D126).
fn field_look(ctl: &Ctl) -> FieldLook {
    let c = ctl.c();
    FieldLook {
        bg: c.hover,
        hover: c.hover,
        focus: c.card,
        border: c.selected,
        text: c.text,
        faint: c.text2,
        selection: c.selected.with_alpha(0.3),
        caret: c.text,
    }
}

fn water(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    let w = &mut s.water;
    let l = format!("{} ml", w.goal_ml);
    stepper_row(
        ui,
        ctl,
        rows[0],
        "set.water.goal",
        t!("Objetivo diario", "Daily goal"),
        Some(t!("La barra se llena al llegar", "The bar is full when you reach it")),
        &mut w.goal_ml,
        (250, 5000, 250),
        &l,
    );
    let l = format!("{} ml", w.sip_ml);
    stepper_row(
        ui,
        ctl,
        rows[1],
        "set.water.sip",
        t!("Tamaño del trago", "Sip size"),
        Some(t!("Lo que suma cada toque en Beber", "What each tap on Drink adds")),
        &mut w.sip_ml,
        (50, 1000, 50),
        &l,
    );
    let more = [t!("El tiempo cuenta desde el último trago o el último aviso: si bebe antes, el siguiente se retrasa. Fuera de las horas de abajo no avisa.", "The time counts from your last drink or the last reminder: drink earlier and the next one moves back. It stays quiet outside the hours below.")];
    let kinds = [RowKind::TwoLine; 4];
    let rows = p.card_told(ui, ctl, &kinds, &more);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.water.reminders",
        None,
        t!("Recordatorios", "Reminders"),
        Some(t!("Un aviso en el notch para beber", "A nudge in the notch to drink")),
        &mut w.reminders,
    );
    // Sin recordatorios, sus horas no hacen nada.
    ctl.enable(ui, w.reminders);
    // Cada hora se para antes de la otra: nunca se cruzan (D108).
    let (from_range, to_range) = water_hour_ranges(w.from_hour, w.to_hour);
    let mut from = w.from_hour as u32;
    let l = format!("{from}:00");
    stepper_row(
        ui,
        ctl,
        rows[1],
        "set.water.from",
        t!("Desde", "From"),
        Some(t!("Antes de esta hora no avisa", "No reminders before this time")),
        &mut from,
        (from_range.0, from_range.1, 1),
        &l,
    );
    w.from_hour = from as u8;
    let mut to = w.to_hour as u32;
    let l = format!("{to}:00");
    stepper_row(
        ui,
        ctl,
        rows[2],
        "set.water.to",
        t!("Hasta", "Until"),
        Some(t!("Después de esta hora tampoco", "And none after this one")),
        &mut to,
        (to_range.0, to_range.1, 1),
        &l,
    );
    w.to_hour = to as u8;
    let l = format!("{} min", w.every_min);
    stepper_row(
        ui,
        ctl,
        rows[3],
        "set.water.every",
        t!("Cada", "Every"),
        Some(t!("Desde el último trago", "Since your last drink")),
        &mut w.every_min,
        (15, 240, 15),
        &l,
    );
    ctl.enable(ui, true);
}

fn todo(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    let t = &mut s.todo;
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.todo.alerts",
        None,
        t!("Avisos de «Es la hora»", "\"It's time\" alerts"),
        Some(t!(
            "Un aviso cuando llega la hora de una tarea",
            "An alert when a task's time comes"
        )),
        &mut t.alerts,
    );
    let l = format!("{} min", t.snooze_min);
    ctl.enable(ui, t.alerts);
    stepper_row(
        ui,
        ctl,
        rows[1],
        "set.todo.snooze",
        t!("Posponer", "Snooze"),
        Some(t!(
            "Cuánto espera antes de volver a avisar",
            "How long it waits before it alerts again"
        )),
        &mut t.snooze_min,
        (1, 60, 5),
        &l,
    );
    ctl.enable(ui, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::Input;
    use windows::Win32::Foundation::{HWND, RECT};

    /// La ventana reducida a una sección: se dibuja, se pulsa, y se mira a
    /// dónde lleva y qué cambió.
    struct One {
        gfx: Gfx,
        input: Input,
        hits: Vec<crate::ui::Hit>,
        ctl: Ctl,
        s: Settings,
    }

    impl One {
        fn new(s: Settings) -> Self {
            let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
            gfx.set_surface(900, 900).unwrap();
            let (input, hits, ctl) = (Input::default(), Vec::new(), Ctl::default());
            Self { gfx, input, hits, ctl, s }
        }

        fn frame(&mut self, section: Section) -> Option<Section> {
            let mut canvas = self.gfx.begin(RECT::default()).unwrap();
            self.hits.clear();
            let mut ui = Ui::new(&mut canvas, &mut self.input, &mut self.hits, 1.0);
            self.ctl.begin(&notchi_core::settings_theme::LIGHT, 1.0, (900.0, 900.0));
            let area = Rect::new(0.0, 0.0, 640.0, 900.0);
            let (new, _) = draw(&mut ui, &mut self.ctl, area, 0.0, section, &self.s, &[], &[]);
            self.ctl.finish(&mut ui);
            drop(canvas);
            self.gfx.end().unwrap();
            self.input.end_frame();
            self.s = new.unwrap_or_else(|| self.s.clone());
            self.ctl.go.take()
        }

        /// Aprieta en el centro de `id`, mueve `by` hacia abajo y suelta.
        fn press(&mut self, section: Section, id: crate::ui::WidgetId, by: f32) -> Option<Section> {
            self.frame(section);
            let r = self.hits.iter().find(|h| h.id == id).expect("dibujado").rect;
            let at = Point::new(r.x + 60.0, r.center().y);
            (self.input.mouse, self.input.down, self.input.pressed_id) = (Some(at), true, Some(id));
            self.frame(section);
            self.input.mouse = Some(Point::new(at.x, at.y + by));
            self.frame(section);
            (self.input.down, self.input.pressed_id) = (false, None);
            self.input.released = Some((id, Point::new(at.x, at.y + by)));
            self.input.clicked = Some((id, crate::ui::MouseButton::Left));
            self.frame(section)
        }
    }

    #[test]
    fn a_page_opens_with_a_click_and_moves_with_a_drag() {
        for page in PageKind::ALL {
            let mut w = One::new(Settings::default());
            let order = w.s.pages.order;
            let id = wid_n("set.page.drag", page.index() as u64);
            assert_eq!(w.press(Section::Pages, id, 0.0), Some(Section::of(page)));
            assert_eq!(w.s.pages.order, order);
            let down = if order.0[0] as usize == page.index() { 90.0 } else { -90.0 };
            assert_eq!(w.press(Section::Pages, id, down), None, "{page:?}: arrastrarla no la abre");
            assert_ne!(w.s.pages.order, order);
        }
    }

    #[test]
    fn a_page_that_is_off_says_so_and_can_be_turned_on() {
        let mut s = Settings::default();
        s.pages.water = false;
        let mut w = One::new(s);
        let on = wid_n("set.page.turn_on", Section::Water as u64);
        w.press(Section::Water, on, 0.0);
        assert!(w.s.pages.water);
        w.frame(Section::Water);
        assert!(w.hits.iter().all(|h| h.id != on), "encendida, no dice nada");
    }

    /// Lo que se ve a la vez no comparte nombre: un clic movería las dos cosas.
    #[test]
    fn no_page_has_two_controls_with_the_same_name() {
        let mut s = Settings::default();
        // Apagadas, cada una trae su aviso.
        s.pages.water = false;
        s.pages.shelf = false;
        for s in [s, Settings::default()] {
            let mut w = One::new(s);
            for first in Section::ALL {
                let mut seen = Vec::new();
                for section in sidebar::page_of(first) {
                    w.frame(*section);
                    for h in &w.hits {
                        assert!(!seen.contains(&h.id), "{section:?} repite un control de su página");
                    }
                    seen.extend(w.hits.iter().map(|h| h.id));
                }
            }
        }
    }

    #[test]
    fn the_lock_key_is_with_moving_aside_and_with_the_shortcuts() {
        use notchi_core::shortcuts::Action;
        let mut w = One::new(Settings::default());
        let key = wid_n("set.key", Action::Aside.index() as u64);
        for section in [Section::Aside, Section::Shortcuts] {
            w.frame(section);
            assert_eq!(w.hits.iter().filter(|h| h.id == key).count(), 1, "{section:?}");
        }
    }

    #[test]
    fn what_can_be_sought_in_two_places_leads_to_the_other_one() {
        for (from, to) in [
            (Section::Playing, Section::Music),
            (Section::Music, Section::Playing),
            (Section::Opening, Section::Shortcuts),
            (Section::Devices, Section::PcNotices),
            (Section::PcNotices, Section::Devices),
        ] {
            let mut w = One::new(Settings::default());
            let id = wid_n("set.see", (from as u64) << 16 | to as u64);
            w.frame(from);
            w.input.clicked = Some((id, crate::ui::MouseButton::Left));
            assert_eq!(w.frame(from), Some(to), "{from:?}");
        }
    }

    /// El alto de la página del aspecto con `style`, y el cristal parado por `off`.
    fn look_height(style: Style, off: Option<GlassOff>) -> f32 {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(900, 700).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let (mut input, mut hits) = (Input::default(), Vec::new());
        let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
        let mut ctl = Ctl::default();
        ctl.begin(&notchi_core::settings_theme::LIGHT, 1.0, (900.0, 700.0));
        ctl.glass_off = off;
        let s = Settings {
            style,
            ..Default::default()
        };
        let area = Rect::new(0.0, 0.0, 640.0, 700.0);
        draw(&mut ui, &mut ctl, area, 0.0, Section::Appearance, &s, &[], &[]).1
    }

    #[test]
    fn the_look_says_when_its_glass_cannot_run() {
        for style in [Style::Frost, Style::Liquid] {
            let plain = look_height(style, None);
            for off in [
                GlassOff::OldWindows,
                GlassOff::NotHidden,
                GlassOff::Rotated,
                GlassOff::NoCopy,
                GlassOff::NoGraphics,
            ] {
                assert!(look_height(style, Some(off)) > plain, "{style:?} {off:?}");
            }
        }
        let light = look_height(Style::Light, None);
        assert_eq!(
            look_height(Style::Light, Some(GlassOff::NoCopy)),
            light,
            "sin cristal no hay nada que contar"
        );
    }
}
