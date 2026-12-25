//! Lo que hay en cada sección de la ventana de ajustes (spec de ajustes,
//! 5.3; D108). Cada sección dibuja sus tarjetas de arriba abajo sobre un
//! `Panel` y cambia una copia de los ajustes; `draw` devuelve la copia si
//! algo cambió.

use super::controls::{
    card_box, choice_tile, dropdown, link_button, row, segmented, slider, stepper, toggle_switch, value_text, Ctl, SWITCH_LABEL_W,
};
use super::Section;
use notchi_core::i18n::Text;
use notchi_core::t;

mod about;
mod agents;
mod general;
mod glass_controls;
mod news;
pub mod reset;
pub mod shortcuts;
mod taskbar;
mod updates;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::{wid, wid_n, CursorKind, FieldLook, Ui};
use crate::window::Display;
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::pomodoro::{phase_name, Phase, Preset};
use notchi_core::settings::{
    choose_monitor, BatteryStyle, ClosedBattery, DateFormat, MonitorChoice, Settings, Style, TimeFormat, MASCOT_AFTER_OPTIONS,
    PHASE_NAME_MAX,
};
use notchi_core::settings_layout::{fit_monitors, lay_out, water_hour_ranges, CardSpec, RowKind, CARD_GAP, PAD};

mod mascots;
pub(super) mod own_tools;

/// Anchos del control a la derecha de cada fila.
const SWITCH_W: f32 = 40.0 + 12.0 + SWITCH_LABEL_W;
const STEPPER_W: f32 = 180.0;
/// De las listas desplegables: lo justo para la opción más larga, para que la
/// explicación quepa también con la ventana en su ancho mínimo.
const SEGMENTED_W: f32 = 190.0;
const SLIDER_W: f32 = 200.0;
const LINK_W: f32 = 200.0;
const FIELD_W: f32 = 200.0;
/// Las flechas de mover una página (D128).
const MOVE_W: f32 = 62.0;
/// Alto del dibujo de los monitores y de la miniatura del estilo.
const MONITORS_H: f32 = 170.0;
const STYLE_H: f32 = 112.0;
/// Una tarjeta de casillas con su nombre debajo.
const TILES_H: f32 = 98.0;
/// Donde empieza la primera tarjeta, bajo el título de la sección.
const TOP: f32 = 84.0;

/// El panel derecho mientras se dibuja: su borde izquierdo, su ancho y por
/// dónde va (ya con el desplazamiento restado).
struct Panel {
    x: f32,
    w: f32,
    y: f32,
    /// Si lo último fue una tarjeta: la nota se pega a ella; tras un
    /// rótulo va en su sitio.
    after_card: bool,
}

impl Panel {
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
        let spec = CardSpec {
            rows: rows.to_vec(),
            footer_lines: 0,
        };
        let (mut rows, _, _) = lay_out(&[spec], self.w, self.y);
        let rows: Vec<Rect> = rows.remove(0).into_iter().map(|r| r.offset(self.x, 0.0)).collect();
        if rows.is_empty() {
            return rows;
        }
        let (rows, end) = ctl.told(ui, &rows, more, indent);
        self.y = end + CARD_GAP;
        self.after_card = true;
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
        let spec = CardSpec {
            rows: vec![RowKind::Plain; n],
            footer_lines: 0,
        };
        let (mut rows, boxes, _) = lay_out(&[spec], self.w, self.y);
        self.y = boxes[0].bottom() + CARD_GAP;
        self.after_card = true;
        rows.remove(0).into_iter().map(|r| r.offset(self.x, 0.0)).collect()
    }

    /// Una tarjeta de alto libre (el dibujo de los monitores, los estilos).
    fn free_card(&mut self, ui: &mut Ui, ctl: &Ctl, h: f32) -> Rect {
        let r = Rect::new(self.x + PAD, self.y, self.w - 2.0 * PAD, h);
        card_box(ui, r, ctl.c());
        self.y = r.bottom() + CARD_GAP;
        self.after_card = true;
        r
    }

    /// El rótulo de un grupo de tarjetas, en seminegrita como los de Rusty
    /// Files.
    fn header(&mut self, ui: &mut Ui, ctl: &Ctl, text: &str) {
        let st = TextStyle::new(14.0).weight(Weight::Semibold).color(ctl.c().text);
        super::search::note(
            text,
            None,
            Rect::new(self.x + PAD - 6.0, self.y - 4.0, self.w - 2.0 * PAD + 12.0, 28.0),
        );
        ui.c.text(text, Rect::new(self.x + PAD + 2.0, self.y, self.w - 2.0 * PAD - 4.0, 20.0), &st);
        self.y += 28.0;
        self.after_card = false;
    }

    /// La nota gris debajo de la tarjeta anterior.
    fn note(&mut self, ui: &mut Ui, ctl: &Ctl, text: &str) {
        let st = TextStyle::new(12.0).color(ctl.c().text2).wrap().top();
        let w = self.w - 2.0 * PAD - 4.0;
        let h = ui.c.measure(text, &st, w).1;
        if self.after_card {
            self.y -= CARD_GAP - 8.0;
        }
        ui.c.text(text, Rect::new(self.x + PAD + 2.0, self.y, w, h + 2.0), &st);
        self.y += h + CARD_GAP;
        self.after_card = false;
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
    let title = TextStyle::new(28.0).weight(Weight::Semibold).color(c.text);
    ui.c.text(
        super::sidebar::label(section),
        Rect::new(area.x + PAD, 26.0 - scroll, area.w - 2.0 * PAD, 40.0),
        &title,
    );
    if let Some(group) = super::sidebar::parent(section) {
        let r = Rect::new(area.x + PAD + 1.0, 12.0 - scroll, area.w - 2.0 * PAD, 16.0);
        ui.c.text(group, r, &TextStyle::new(12.0).color(c.text2));
    }
    let mut p = Panel {
        x: area.x,
        w: area.w,
        y: TOP - scroll,
        after_card: false,
    };
    match section {
        Section::General => general::general(ui, ctl, &mut p, &mut s),
        Section::Shortcuts => shortcuts::shortcuts(ui, ctl, &mut p, &mut s),
        Section::Display => display(ui, ctl, &mut p, &mut s, displays),
        Section::Appearance => appearance(ui, ctl, &mut p, &mut s),
        Section::Shape => shape(ui, ctl, &mut p, &mut s),
        Section::Taskbar => taskbar::taskbar(ui, ctl, &mut p, &mut s),
        Section::News => news::news(ui, ctl, &mut p),
        Section::Clock => clock(ui, ctl, &mut p, &mut s),
        Section::Hiding => hiding(ui, ctl, &mut p, &mut s),
        Section::Pages => pages(ui, ctl, &mut p, &mut s),
        Section::Notices => notices(ui, ctl, &mut p, &mut s),
        Section::Agents => agents::agents(ui, ctl, &mut p, &mut s),
        Section::AgentPage => agents::agent_page(ui, ctl, &mut p, &mut s),
        Section::AgentNotices => agents::agent_notices(ui, ctl, &mut p, &mut s),
        Section::Devices => devices_section(ui, ctl, &mut p, &mut s, devices),
        Section::Mascot => mascot(ui, ctl, &mut p, &mut s),
        Section::Music => music(ui, ctl, &mut p, &mut s),
        Section::Pomodoro => pomodoro(ui, ctl, &mut p, &mut s),
        Section::Water => water(ui, ctl, &mut p, &mut s),
        Section::Todo => todo(ui, ctl, &mut p, &mut s),
        Section::About => about::about(ui, ctl, &mut p, &mut s),
    }
    let content_h = p.y + scroll - CARD_GAP + PAD;
    ((s != *settings).then_some(s), content_h)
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
    let chosen = choose_monitor(&s.monitor, &list).map(|d| d.0.clone());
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
    let mut main = s.monitor == MonitorChoice::Primary;
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.monitor.main",
        None,
        t!("Seguir a la pantalla principal", "Follow the main display"),
        Some(t!(
            "Si cambia la principal, el notch se va con ella",
            "If the main display changes, the notch moves with it"
        )),
        &mut main,
    );
    if main != (s.monitor == MonitorChoice::Primary) {
        s.monitor = if main {
            MonitorChoice::Primary
        } else {
            displays
                .iter()
                .find(|d| Some(d.id.as_str()) == chosen.as_deref())
                .map_or(MonitorChoice::Primary, |d| MonitorChoice::Device {
                    id: d.id.clone(),
                    name: d.name.clone(),
                })
        };
    }
}

/// Las miniaturas de los estilos (D112). Como complemento, la primera es
/// "Rusty Files" (D157): elegirla sigue su skin; elegir otra la deja.
fn styles(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let c = ctl.c();
    p.header(ui, ctl, t!("Estilo", "Style"));
    let area = p.free_card(ui, ctl, STYLE_H);
    const STYLES: [(Style, Text); 5] = [
        (Style::Classic, Text::new("Clásico", "Classic")),
        (Style::Smoke, Text::new("Ahumado", "Smoked")),
        (Style::Frost, Text::new("Esmerilado", "Frosted")),
        (Style::Liquid, Text::new("Líquido", "Liquid")),
        (Style::Light, Text::new("Claro", "Light")),
    ];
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
    // Los ajustes del cristal elegido (D133); con la skin de Rusty Files, el
    // cristal es el suyo y no salen.
    if !follows_rusty_skin(s) {
        glass_controls::draw(ui, ctl, p, s);
    }
}

/// El tamaño del notch y lo que enseña cerrado.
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
    battery(ui, ctl, p, s);
    p.header(ui, ctl, t!("Notch cerrado", "Closed notch"));
    let title = t!("Minimalista", "Minimal");
    let names = [t!("Normal", "Normal"), title];
    let picked = p.tiles(ui, ctl, ("set.minimal", title), &names, usize::from(s.minimal), |ui, i, r| {
        if i == 0 {
            let n = small_notch(ui, r, 0.56, 0.32);
            ui.c.fill_rrect(Rect::from_center(n.center(), 16.0, 3.0), 1.5, Color::white(0.85));
        } else {
            small_notch(ui, r, 0.34, 0.09);
        }
    });
    if let Some(i) = picked {
        s.minimal = i == 1;
    }
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Batería", "Battery"),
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
}

/// Cómo se dibuja la batería, cada una con su muestra.
fn battery(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Batería", "Battery"));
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
    if s.style.is_glass() && !s.hide_in_capture {
        p.note(ui, ctl, t!("Sin ocultarse en capturas, el Esmerilado y el Líquido se ven como el Ahumado: el cristal necesita copiar lo que hay detrás sin copiarse a sí mismo.", "If the notch isn't hidden from captures, Frosted and Liquid look like Smoked: the glass has to copy what's behind it without copying itself."));
    }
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
        let ink = if up || grab.hovered { c.text2 } else { c.text2.with_alpha(0.4) };
        grip(ui, r, ink);
        let (key, title, icon, color) = match page {
            0 => ("set.page.music", t!("Música y vídeo", "Music & video"), Icon::Music, 0xFF375F),
            1 => ("set.page.pomodoro", "Pomodoro", Icon::Timer, 0xFF7A59),
            2 => ("set.page.water", t!("Agua", "Water"), Icon::Drop, 0x4AB3FF),
            3 => ("set.page.shelf", t!("Estante", "Shelf"), Icon::Tray, 0xFF9F0A),
            4 => ("set.page.todo", t!("Tareas", "Tasks"), Icon::ListChecks, 0xA78BFA),
            5 => ("set.page.devices", t!("Dispositivos", "Devices"), Icon::Battery, 0x30D158),
            7 => ("set.page.agents", t!("Agentes", "Agents"), Icon::Sparkle, 0xE8663C),
            _ => ("set.page.clipboard", t!("Portapapeles", "Clipboard"), Icon::Clipboard, 0x0A84FF),
        };
        let value = match page {
            0 => &mut s.pages.music,
            1 => &mut s.pages.pomodoro,
            2 => &mut s.pages.water,
            3 => &mut s.pages.shelf,
            4 => &mut s.pages.todo,
            5 => &mut s.pages.devices,
            7 => &mut s.pages.agents,
            _ => &mut s.pages.clipboard,
        };
        let slot_r = row(ui, r, Some((icon, Color::hex(color))), title, None, SWITCH_W + MOVE_W, c);
        let mut v = *value;
        if let Some(n) = toggle_switch(ui, ctl, wid(key), slot_r, v) {
            v = n;
        }
        // La última encendida no se apaga.
        if v || on > 1 {
            *value = v;
        }
        for (dx, by, arrow, enabled) in [
            (0.0, -1, Icon::ChevronUp, slot > 0),
            (26.0, 1, Icon::ChevronDown, slot + 1 < order.0.len()),
        ] {
            let b = Rect::new(slot_r.x + dx, slot_r.center().y - 12.0, 24.0, 24.0);
            let color = if enabled { c.text2 } else { c.text2.with_alpha(0.25) };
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
            "Arrastre una página, o use las flechas, para cambiar el orden. Siempre queda al menos una encendida.",
            "Drag a page, or use the arrows, to change the order. At least one page always stays on."
        ),
    );
    // El historial del portapapeles (D142): de serie, solo en memoria.
    p.header(ui, ctl, t!("Privacidad", "Privacy"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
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
    p.note(
        ui,
        ctl,
        t!(
            "Lo que los gestores de contraseñas marcan como privado nunca entra en el historial, y nada sale del PC. Las imágenes esperan en una carpeta de Brimsy, que se vacía al cerrar si no guarda el historial.",
            "Anything password managers mark as private never enters the history, and nothing leaves your PC. Images wait in a folder of Brimsy's own, which is emptied on closing unless you save the history."
        ),
    );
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
    let more = [t!("Ratones, teclados, auriculares y mandos, por Bluetooth o con su propio receptor. Brimsy solo les pregunta cuánta batería les queda, y nada sale del PC. No todos lo dicen: los que callan no salen aquí.", "Mice, keyboards, headphones and controllers, over Bluetooth or with their own receiver. Brimsy only asks how much battery they have left, and nothing leaves your PC. Not every device tells: the ones that don't are not listed here.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 3], &more);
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
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.dev.page",
        None,
        t!("Página Dispositivos", "Devices page"),
        Some(t!("Con la batería de cada uno", "Lists each one with its battery")),
        &mut s.pages.devices,
    );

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
        t!("Un clic en un dispositivo enseña más de él; un Bluetooth de sonido se desconecta desde ahí. Con más de cuatro, las casillas se hacen filas. La batería se dibuja como la eligió en Tamaño y contenido.", "Click a device to see more of it; a Bluetooth audio one can be disconnected there. With more than four, the tiles become rows. The battery is drawn the way you chose under Size and content."),
    );

    ctl.enable(ui, true);
    p.header(ui, ctl, t!("Avisos", "Notifications"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    ctl.enable(ui, on);
    switch_row(
        ui,
        ctl,
        rows[0],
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
        rows[1],
        "set.dev.threshold",
        t!("Avisar por debajo de", "Alert below"),
        Some(t!("Lo que le queda al dispositivo", "What the device has left")),
        &mut t,
        (lo as u32, hi as u32, 5),
        &label,
    );
    s.devices.low_threshold = t as u8;
    ctl.enable(ui, true);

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

fn notices(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let more = [t!("Los recordatorios de agua, tareas y Pomodoro esperan y salen al quitarlo; los demás avisos se pierden. También se pone con un clic derecho en el icono junto al reloj, o con un atajo.", "Water, task and Pomodoro reminders wait and come out when you turn it off; other notices are dropped. You can also switch it from the icon next to the clock with a right-click, or with a shortcut.")];
    let rows = p.card_told_icons(ui, ctl, &[RowKind::TwoLine; 2], &more);
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.in_use",
        Some((Icon::Mic, Color::hex(0xFF9F0A))),
        t!("Micrófono y cámara en uso", "Microphone and camera in use"),
        Some(t!(
            "Un punto en el notch mientras un programa los usa",
            "A dot on the notch while a program uses them"
        )),
        &mut s.in_use_dot,
    );
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.dnd",
        Some((Icon::Moon, Color::hex(0xBF5AF2))),
        t!("No molestar", "Do not disturb"),
        Some(t!(
            "Nada sale ni suena, y la mascota no viene; los recordatorios esperan",
            "Nothing pops up or rings, and the mascot stays away; reminders wait"
        )),
        &mut s.dnd,
    );
    p.header(ui, ctl, t!("En lugar de los de Windows", "Instead of Windows' own"));
    let more = [t!("Los avisos de sus programas salen en el notch y no en la esquina. Para que no salgan dos veces, Brimsy calla los de Windows con su No molestar. Al apagar esto o cerrar Brimsy, Windows queda como estaba.", "Your programs' notifications come out in the notch instead of in the corner. So they don't show twice, Brimsy silences Windows with its Do not disturb. Turn this off or close Brimsy, and Windows is back as it was.")];
    let rows = p.card_told_icons(ui, ctl, &[RowKind::TwoLine; 2], &more);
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
    let covered = s.huds.volume || s.huds.brightness;
    ctl.enable(ui, covered);
    switch_row(
        ui,
        ctl,
        rows[1],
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
    p.header(ui, ctl, t!("Avisos", "Notifications"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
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
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.n.headphones",
        Some((Icon::Headphones, Color::hex(0x0A84FF))),
        t!("Auriculares", "Headphones"),
        Some(t!(
            "Al conectarse por Bluetooth, con su batería",
            "When they connect over Bluetooth, with their battery"
        )),
        &mut n.headphones,
    );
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
    alert_sound(ui, ctl, p, s);
    p.header(ui, ctl, t!("Al cambiar algo", "When you change something"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 4]);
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
        "set.h.caps",
        Some((Icon::CapsLock, Color::hex(0x8E8E93))),
        t!("Bloq Mayús", "Caps Lock"),
        Some(t!("Dice si queda activado o no", "Says whether it is on or off")),
        &mut h.caps_lock,
    );
    switch_row(
        ui,
        ctl,
        rows[3],
        "set.h.language",
        Some((Icon::Keyboard, Color::hex(0x8E8E93))),
        t!("Idioma del teclado", "Keyboard language"),
        Some(t!("Dice a cuál ha cambiado", "Says which one you switched to")),
        &mut h.language,
    );
    p.note(
        ui,
        ctl,
        t!(
            "Con Bloq Mayús e Idioma del teclado apagados, Brimsy deja de mirar el teclado.",
            "With Caps Lock and Keyboard language off, Brimsy stops watching the keyboard."
        ),
    );
    moves(ui, ctl, p, s);
}

/// Las pausas para moverse, y cada cuánto si están encendidas.
fn moves(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::MOVE_RANGE;
    let m = &mut s.moves;
    p.header(ui, ctl, t!("Pausas", "Breaks"));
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
}

/// Con qué suenan los avisos; al elegir uno, se oye.
fn alert_sound(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::AlertSound;
    p.header(ui, ctl, t!("Sonido", "Sound"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        Some((Icon::Bell, Color::hex(0xFF9F0A))),
        t!("Sonido de los avisos", "Alert sound"),
        Some(t!("Al elegir uno, se oye", "You hear it when you pick one")),
        SEGMENTED_W,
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
    let at = AlertSound::ALL.iter().position(|v| *v == s.alert_sound).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.alert_sound"), slot, &names, at) {
        s.alert_sound = AlertSound::ALL[i];
    }
}

fn mascot(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let more = [t!(
        "No sale con música sonando, en pantalla completa ni en minimalista.",
        "It doesn't appear while music is playing, in full screen or in minimal mode."
    )];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 2], &more);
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
    let sub = t!("Sin tocar el ratón ni el teclado", "Without touching the mouse or keyboard");
    let slot = row(ui, rows[1], None, t!("Sale tras", "Appears after"), Some(sub), SEGMENTED_W, ctl.c());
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
    if s.mascot {
        mascots::mascots(ui, ctl, p, s);
        mascot_visits(ui, ctl, p, s);
    }
}

/// Si la mascota viene también mientras se usa el PC; al elegirlo, saluda.
fn mascot_visits(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::MascotMood;
    p.header(ui, ctl, t!("Visitas", "Visits"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Carácter", "Character"),
        Some(match s.mascot_mood {
            MascotMood::Quiet => t!("Solo sale cuando no usa el PC", "Only appears when you're away"),
            MascotMood::Normal => t!(
                "Viene al beber, al acabar o con poca batería",
                "Drops by for water, focus and battery"
            ),
            MascotMood::Playful => t!("Viene también con la música", "Also drops by when music starts"),
        }),
        SEGMENTED_W,
        ctl.c(),
    );
    const MOODS: [MascotMood; 3] = [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful];
    let at = MOODS.iter().position(|v| *v == s.mascot_mood).unwrap_or(0);
    let labels = [t!("Tranquila", "Quiet"), t!("Normal", "Normal"), t!("Juguetona", "Playful")];
    if let Some(i) = segmented(ui, ctl, wid("set.mascot.mood"), slot, &labels, at) {
        s.mascot_mood = MOODS[i];
    }
    if s.mascot_mood != MascotMood::Quiet {
        p.note(
            ui,
            ctl,
            t!(
                "Haga clic en la mascota para acariciarla. Viene también en minimalista.",
                "Click the mascot to pet it. It drops by in minimal mode too."
            ),
        );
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
    // Sin la página ni el ecualizador nadie mira lo que suena: la miniatura no
    // podría salir, y su fila tampoco (D161).
    let thumb = s.pages.music || s.equalizer;
    p.header(ui, ctl, t!("Notch cerrado", "Closed notch"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2][..if thumb { 2 } else { 1 }]);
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
    if thumb {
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
        t!("Desplegar el notch", "Show the notch"),
        Some(t!("Se abre solo unos segundos", "It opens by itself for a few seconds")),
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
    let kinds = [RowKind::TwoLine, RowKind::Plain, RowKind::Plain, RowKind::TwoLine];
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
        None,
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
        None,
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
