//! La columna izquierda: los apartados, y debajo del que se está leyendo, lo
//! que lleva dentro. Un clic baja hasta ello, y al desplazar la página la marca
//! va con ella.

use super::Section;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::{wid_n, CursorKind, Ui};
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_TOP, SIDEBAR_W};
use notchi_core::settings_theme::SettingsColors;
use notchi_core::settings_tree::{lay_out, step, Fold};
use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// Los apartados, con lo que lleva cada uno en su página, de arriba abajo.
/// Con una sola sección, el apartado es esa sección.
const ENTRIES: [(Icon, Text, &[Section]); 11] = [
    (
        Icon::Gear,
        Text::new("General", "General"),
        &[Section::General, Section::Display, Section::Backup],
    ),
    (
        Icon::Expand,
        Text::new("Comportamiento", "Behavior"),
        &[Section::Opening, Section::Aside, Section::Hiding],
    ),
    (
        Icon::Palette,
        Text::new("Apariencia", "Appearance"),
        &[Section::Appearance, Section::Shape],
    ),
    (
        Icon::Collapse,
        Text::new("Notch cerrado", "Closed notch"),
        &[Section::Closed, Section::Battery, Section::Clock, Section::Playing],
    ),
    (Icon::Face, Text::new("Mascota", "Mascot"), &[Section::Mascot, Section::Visits]),
    (
        Icon::Windows,
        Text::new("Barra de tareas", "Taskbar"),
        &[Section::Taskbar, Section::Panels, Section::FullBar],
    ),
    (
        Icon::Copy,
        Text::new("Páginas", "Pages"),
        &[
            Section::Pages,
            Section::Music,
            Section::Pomodoro,
            Section::Water,
            Section::Shelf,
            Section::Todo,
            Section::Calendar,
            Section::Devices,
            Section::Clipboard,
            Section::AgentPage,
        ],
    ),
    (
        Icon::Bell,
        Text::new("Avisos y HUD", "Notifications and HUD"),
        &[
            Section::Notices,
            Section::AppNotices,
            Section::PcNotices,
            Section::Huds,
            Section::NoticeSound,
            Section::Breaks,
        ],
    ),
    (
        Icon::Sparkle,
        Text::new("Ayudantes de IA", "AI helpers"),
        &[Section::Agents, Section::AgentNotices],
    ),
    (Icon::Keyboard, Text::new("Atajos de teclado", "Shortcuts"), &[Section::Shortcuts]),
    (
        Icon::Info,
        Text::new("Acerca de", "About"),
        &[Section::About, Section::Help, Section::News],
    ),
];

/// Dónde está `s`: su apartado y su puesto en él.
fn place(s: Section) -> (usize, usize) {
    ENTRIES
        .iter()
        .enumerate()
        .find_map(|(g, (_, _, all))| all.iter().position(|x| *x == s).map(|i| (g, i)))
        .unwrap_or((0, 0))
}

/// El apartado de `s`, por su orden en la lista.
pub fn group_of(s: Section) -> usize {
    place(s).0
}

/// Cómo se llama el apartado de `s`.
pub fn entry(s: Section) -> &'static str {
    ENTRIES[group_of(s)].1.get()
}

/// Las secciones que comparten página con `s`, por orden.
pub fn page_of(s: Section) -> &'static [Section] {
    ENTRIES[group_of(s)].2
}

/// Cómo llamar a `s` desde otra página: la primera de un apartado, como él.
pub fn name_from_afar(s: Section) -> &'static str {
    match place(s) {
        (_, 0) => entry(s),
        _ => s.title(),
    }
}

/// El camino hasta `s`, para los resultados del buscador.
pub fn path(s: Section) -> String {
    match page_of(s).len() {
        1 => entry(s).to_string(),
        _ => format!("{} › {}", entry(s), s.title()),
    }
}

/// Cuántas secciones enseña el apartado `g` en la lista. Páginas es una sola
/// fila: la lista de páginas ya está en lo alto de la suya, y eran diez.
fn listed(g: usize) -> usize {
    match ENTRIES[g].2 {
        [Section::Pages, ..] => 1,
        all => all.len(),
    }
}

/// Si `s` no tiene fila en la lista, y se llega por la página de su apartado.
pub fn is_folded_away(s: Section) -> bool {
    let (g, i) = place(s);
    i >= listed(g)
}

fn counts() -> [usize; ENTRIES.len()] {
    std::array::from_fn(listed)
}

pub struct Sidebar {
    folds: [Fold; ENTRIES.len()],
    scroll: f32,
    /// La elección se movió sin el ratón: que quede a la vista.
    follow: bool,
    /// Se acaba de abrir un apartado: que se vea entero, si cabe.
    whole: bool,
    /// El apartado de la sección elegida la última vez.
    group: Option<usize>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            folds: [Fold::still(false); ENTRIES.len()],
            scroll: 0.0,
            follow: false,
            whole: false,
            group: None,
        }
    }
}

impl Sidebar {
    fn set(&mut self, g: usize, open: bool, now: Option<f64>) {
        match now {
            Some(now) => self.folds[g].set(open, now),
            None => self.folds[g] = Fold::still(open),
        }
    }

    /// Se está en el apartado `g`: al llegar desde otro se despliega, y los
    /// demás se recogen, para que la lista no crezca con cada visita.
    fn enter(&mut self, g: usize, now: Option<f64>) {
        if self.group.replace(g) == Some(g) {
            return;
        }
        for i in 0..ENTRIES.len() {
            self.set(i, i == g, now);
        }
        self.whole = true;
    }

    /// Flecha arriba o abajo: la sección a la que se pasa. Con el teclado, sin
    /// animación.
    pub fn step(&mut self, s: Section, down: bool) -> Section {
        self.follow = true;
        let (g, i) = step(&counts(), &self.folds.map(|f| f.is_open()), place(s), down);
        self.enter(g, None);
        ENTRIES[g].2[i]
    }

    /// Flecha derecha o izquierda: despliega o recoge el apartado de `s`. Con
    /// el teclado, sin animación.
    pub fn unfold(&mut self, s: Section, open: bool) {
        self.follow = true;
        self.whole = open;
        self.set(group_of(s), open, None);
    }

    /// La elección cambió sin el ratón en la lista: que quede a la vista.
    pub fn keep_in_view(&mut self) {
        self.follow = true;
    }

    /// Dibuja la lista en una ventana de alto `h`, con `section` elegida (y
    /// con el anillo del teclado si `ring`); devuelve a dónde ir si se hizo
    /// clic, aunque sea la elegida.
    pub fn draw(&mut self, ui: &mut Ui, c: &SettingsColors, h: f32, section: Section, ring: bool) -> Option<Section> {
        let mut go = None;
        let now = ui.now;
        let at = place(section);
        if self.group != Some(at.0) {
            // Al abrir la ventana ya está desplegado; al cambiar, se ve.
            let glide = self.group.is_some() && animations();
            self.enter(at.0, glide.then_some(now));
        }
        let shown = self.folds.map(|f| f.shown(now));
        let moving = self.folds.iter().any(|f| f.moving(now));
        let height = lay_out(&counts(), &shown, 0.0).height;
        let wheel = ui.wheel_in(Rect::new(0.0, 0.0, SIDEBAR_W, h));
        if wheel != 0.0 {
            (self.follow, self.whole) = (false, false);
        }
        self.scroll = clamp_scroll(self.scroll - wheel * super::WHEEL_STEP, height, h);
        if moving {
            ui.request_anim();
        }
        if std::mem::take(&mut self.follow) || self.whole {
            let tree = lay_out(&counts(), &shown, self.scroll);
            let (low, high) = (h - 12.0, SIDEBAR_TOP + 4.0);
            let mut over = tree.row_of(at).map_or(0.0, |r| (r.bottom() - low).max(0.0) - (high - r.y).max(0.0));
            if self.whole {
                // Hasta su última sección, sin que se vaya su nombre.
                let (end, head) = (tree.windows[at.0].bottom(), tree.row_of((at.0, usize::MAX)));
                let room = head.map_or(0.0, |r| r.y - high);
                over = over.max((end - low).min(room));
                // Lo que se recoge por encima no se lleva su nombre.
                if room < 0.0 {
                    over = room;
                }
            }
            self.scroll = clamp_scroll(self.scroll + over, height, h);
        }
        self.whole &= moving;
        let tree = lay_out(&counts(), &shown, self.scroll);
        // Por encima queda el título, que no se desplaza.
        let list = Rect::new(0.0, SIDEBAR_TOP - 4.0, SIDEBAR_W, (h - SIDEBAR_TOP + 4.0).max(0.0));
        ui.c.clip(list);
        for (g, window) in tree.windows.iter().enumerate().filter(|(_, w)| w.h > 0.0) {
            // La línea que une las secciones con su apartado.
            let x = window.x + 22.0;
            ui.c.fill_rect(Rect::new(x - 0.5, window.y, 1.0, (window.h - 6.0).max(0.0)), c.border);
            ui.c.clip(*window);
            for row in tree.rows.iter().filter(|r| r.group == g) {
                let Some(i) = row.child else { continue };
                let s = ENTRIES[g].2[i];
                // A medio desplegar aún no se puede pulsar.
                let ready = shown[g] >= 1.0 && row.rect.bottom() > list.y;
                let id = wid_n("set.sec", s as u64);
                let resp = ready.then(|| ui.interact(id, row.rect, CursorKind::Hand));
                mark(ui, c, row.rect, s == section, resp.is_some_and(|r| r.hovered));
                let ink = if s == section { c.text } else { c.text2 };
                text(ui, s.title(), row.rect, 12.0, 8.0, TextStyle::new(13.0).color(ink));
                if resp.is_some_and(|r| r.clicked) {
                    go = Some(s);
                }
            }
            ui.c.unclip();
        }
        for row in tree.rows.iter().filter(|r| r.child.is_none()) {
            let (g, r) = (row.group, row.rect);
            let (icon, title, sections) = &ENTRIES[g];
            let resp = (r.bottom() > list.y).then(|| ui.interact(wid_n("set.group", g as u64), r, CursorKind::Hand));
            let (here, more) = (at.0 == g, listed(g) > 1);
            // Recogido, el apartado lleva la marca de su sección elegida.
            let selected = here && (!more || !self.folds[g].is_open());
            mark(ui, c, r, selected, resp.is_some_and(|r| r.hovered));
            ui.c.icon(*icon, Rect::new(r.x + 14.0, r.center().y - 8.0, 16.0, 16.0), c.text);
            let weight = if here { Weight::Semibold } else { Weight::Regular };
            let st = TextStyle::new(14.0).weight(weight).color(c.text);
            text(ui, title.get(), r, 44.0, if more { 26.0 } else { 4.0 }, st);
            if more {
                chevron(ui, Point::new(r.right() - 18.0, r.center().y), shown[g], c.text2);
            }
            if resp.is_some_and(|r| r.clicked) {
                // En otra página, se va a ella; en esta, se recoge o se abre.
                if here && more {
                    let open = !self.folds[g].is_open();
                    self.set(g, open, animations().then_some(now));
                    self.whole = open;
                    ui.request_anim();
                } else {
                    go = Some(sections[0]);
                }
            }
        }
        if ring {
            if let Some(r) = tree.row_of(at) {
                ui.c.stroke_rrect(r.inset(-1.0, -1.0), 5.0, c.text, 2.0);
            }
        }
        ui.c.unclip();
        go
    }
}

/// El fondo de una fila: la elegida, resaltada y con la raya de énfasis.
fn mark(ui: &mut Ui, c: &SettingsColors, r: Rect, selected: bool, hovered: bool) {
    if selected {
        ui.c.fill_rrect(r, 4.0, c.hover);
        ui.c.fill_rrect(r, 4.0, c.hover);
        ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
    } else if hovered {
        ui.c.fill_rrect(r, 4.0, c.hover);
    }
}

fn text(ui: &mut Ui, s: &str, r: Rect, left: f32, right: f32, st: TextStyle) {
    ui.c.text(s, Rect::new(r.x + left, r.y, r.w - left - right, r.h), &st);
}

/// La flecha del apartado: a la derecha recogido, hacia abajo desplegado.
fn chevron(ui: &mut Ui, at: Point, open: f32, ink: Color) {
    let (sin, cos) = (open * std::f32::consts::FRAC_PI_2).sin_cos();
    let p = |x: f32, y: f32| Point::new(at.x + x * cos - y * sin, at.y + x * sin + y * cos);
    ui.c.line(p(-2.0, -4.0), p(2.0, 0.0), ink, 1.4);
    ui.c.line(p(2.0, 0.0), p(-2.0, 4.0), ink, 1.4);
}

/// "Efectos de animación" de Windows.
pub fn animations() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut BOOL as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::{Hit, Input, MouseButton};
    use notchi_core::i18n::{scoped, Lang};
    use notchi_core::settings_theme::LIGHT;
    use windows::Win32::Foundation::{HWND, RECT};

    #[test]
    fn every_section_has_one_place() {
        let places = || ENTRIES.iter().flat_map(|(_, _, all)| all.iter());
        for s in Section::ALL {
            assert_eq!(places().filter(|x| **x == s).count(), 1, "{s:?}");
            assert!(page_of(s).contains(&s));
        }
        assert_eq!(places().count(), Section::ALL.len());
    }

    #[test]
    fn every_entry_has_its_own_icon_and_name() {
        for (i, (a, name, _)) in ENTRIES.iter().enumerate() {
            let rest = &ENTRIES[i + 1..];
            assert!(rest.iter().all(|(b, other, _)| a != b && name.get() != other.get()), "{a:?}");
        }
    }

    /// Lo que se lee en la lista no se repite debajo de su propio nombre.
    #[test]
    fn no_section_says_its_entry_again() {
        for l in Lang::ALL {
            let _l = scoped(l);
            for (_, name, all) in ENTRIES.iter().filter(|(_, _, all)| all.len() > 1) {
                for (i, s) in all.iter().enumerate() {
                    assert_ne!(s.title(), name.get(), "{l:?}");
                    assert!(all[i + 1..].iter().all(|o| o.title() != s.title()), "{l:?} {s:?}");
                }
            }
        }
    }

    /// Un nombre cortado no dice a dónde lleva.
    #[test]
    fn every_name_fits_in_the_list() {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(300, 200).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let (mut input, mut hits) = (Input::default(), Vec::new());
        let ui = &mut Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
        let tree = lay_out(&counts(), &[1.0; ENTRIES.len()], 0.0);
        let mut long = Vec::new();
        for l in Lang::ALL {
            let _l = scoped(l);
            for row in &tree.rows {
                let (_, name, all) = &ENTRIES[row.group];
                let (name, st, room) = match row.child {
                    Some(i) => (all[i].title(), TextStyle::new(13.0), row.rect.w - 20.0),
                    None => (name.get(), TextStyle::new(14.0).weight(Weight::Semibold), row.rect.w - 70.0),
                };
                let need = ui.c.measure(name, &st, 1000.0).0;
                if need > room {
                    long.push(format!("{l:?} +{:.0}: {name}", need - room));
                }
            }
        }
        assert!(long.is_empty(), "{long:#?}");
    }

    #[test]
    fn from_afar_the_first_section_is_its_entry() {
        let _en = scoped(Lang::En);
        assert_eq!(name_from_afar(Section::Opening), "Behavior");
        assert_eq!(name_from_afar(Section::Aside), "Out of the way");
        assert_eq!(path(Section::Aside), "Behavior › Out of the way");
        assert_eq!(path(Section::Shortcuts), "Shortcuts");
    }

    #[test]
    fn only_the_entry_in_use_is_open() {
        let mut s = Sidebar::default();
        let open = |s: &Sidebar| (0..ENTRIES.len()).filter(|g| s.folds[*g].is_open()).collect::<Vec<_>>();
        s.enter(group_of(Section::Visits), None);
        assert_eq!(open(&s), [group_of(Section::Mascot)]);
        // Recogido a mano, se queda así mientras no se vaya a otro.
        s.unfold(Section::Visits, false);
        s.enter(group_of(Section::Mascot), None);
        assert!(open(&s).is_empty());
        s.enter(group_of(Section::Huds), None);
        assert_eq!(open(&s), [group_of(Section::Notices)]);
    }

    #[test]
    fn the_arrows_walk_the_open_entry_and_then_the_next_one() {
        let mut s = Sidebar::default();
        s.enter(group_of(Section::Opening), None);
        let mut at = Section::Opening;
        let mut seen = Vec::new();
        for _ in 0..4 {
            at = s.step(at, true);
            seen.push(at);
        }
        assert_eq!(seen, [Section::Aside, Section::Hiding, Section::Appearance, Section::Shape]);
        assert_eq!(s.step(Section::Appearance, false), Section::Opening);
    }

    #[test]
    fn pages_is_one_row_that_leads_back_to_its_list() {
        let (mut list, mut input) = (Sidebar::default(), Input::default());
        let (hits, _) = settle(&mut list, &mut input, Section::Water, 700.0, 1.0);
        for s in page_of(Section::Pages) {
            assert!(hits.iter().all(|x| x.id != wid_n("set.sec", *s as u64)), "{s:?}");
        }
        input.clicked = Some((wid_n("set.group", group_of(Section::Pages) as u64), MouseButton::Left));
        let (_, go) = settle(&mut list, &mut input, Section::Water, 700.0, 5.0);
        assert_eq!(go, Some(Section::Pages));
        assert_eq!(list.step(Section::Water, true), Section::Notices);
        assert_eq!(list.step(Section::Water, false), Section::Taskbar);
    }

    /// Dibuja la lista hasta que se queda quieta, y devuelve sus filas.
    fn settle(list: &mut Sidebar, input: &mut Input, section: Section, h: f32, t0: f64) -> (Vec<Hit>, Option<Section>) {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(300, h as i32).unwrap();
        let (mut hits, mut go) = (Vec::new(), None);
        for i in 0..40 {
            hits.clear();
            let mut canvas = gfx.begin(RECT::default()).unwrap();
            let mut ui = Ui::new(&mut canvas, input, &mut hits, t0 + i as f64 / 60.0);
            go = go.or(list.draw(&mut ui, &LIGHT, h, section, false));
            drop(canvas);
            gfx.end().unwrap();
            input.end_frame();
        }
        (hits, go)
    }

    #[test]
    fn opening_the_longest_entry_shows_as_much_of_it_as_fits() {
        let h = super::super::MIN.1;
        let (mut list, mut input) = (Sidebar::default(), Input::default());
        settle(&mut list, &mut input, Section::General, h, 1.0);
        let (hits, _) = settle(&mut list, &mut input, Section::Notices, h, 5.0);
        let find = |id| hits.iter().find(|x| x.id == id).map(|x| x.rect);
        let head = find(wid_n("set.group", group_of(Section::Notices) as u64)).expect("su nombre");
        assert!(head.y >= SIDEBAR_TOP, "{head:?}");
        let end = find(wid_n("set.sec", Section::Breaks as u64)).expect("la última");
        assert!(end.bottom() <= h || head.y < SIDEBAR_TOP + 8.0, "{head:?} {end:?}");
    }

    #[test]
    fn a_click_on_the_open_entry_folds_it_and_one_on_another_goes_there() {
        let (mut list, mut input) = (Sidebar::default(), Input::default());
        let click = |id| Some((id, MouseButton::Left));
        settle(&mut list, &mut input, Section::Aside, 700.0, 1.0);
        input.clicked = click(wid_n("set.group", group_of(Section::Aside) as u64));
        let (hits, go) = settle(&mut list, &mut input, Section::Aside, 700.0, 5.0);
        assert_eq!(go, None, "ya se está en ella");
        assert!(hits.iter().all(|x| x.id != wid_n("set.sec", Section::Aside as u64)), "recogida");
        input.clicked = click(wid_n("set.group", group_of(Section::Huds) as u64));
        let (_, go) = settle(&mut list, &mut input, Section::Aside, 700.0, 9.0);
        assert_eq!(go, Some(Section::Notices));
        input.clicked = click(wid_n("set.group", group_of(Section::Shortcuts) as u64));
        let (_, go) = settle(&mut list, &mut input, Section::Aside, 700.0, 13.0);
        assert_eq!(go, Some(Section::Shortcuts));
    }
}
