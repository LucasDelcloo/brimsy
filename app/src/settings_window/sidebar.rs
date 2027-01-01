//! La columna izquierda: los grupos de secciones, que se despliegan.

use super::Section;
use crate::gfx::{TextStyle, Weight};
use crate::ui::{wid_n, CursorKind, Ui};
use notchi_core::geom::{Color, Point, Rect};
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_TOP, SIDEBAR_W};
use notchi_core::settings_theme::SettingsColors;
use notchi_core::settings_tree::{lay_out, step, Fold};
use notchi_core::t;
use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// Los grupos. El nombre y el icono de cada uno son los de su primera
/// sección; con una sola, el grupo es esa sección.
const GROUPS: [&[Section]; 6] = [
    &[Section::General, Section::Hiding, Section::Shortcuts, Section::Display],
    &[
        Section::Appearance,
        Section::Shape,
        Section::Taskbar,
        Section::Clock,
        Section::Mascot,
    ],
    &[Section::Pages],
    &[
        Section::Notices,
        Section::AppNotices,
        Section::PcNotices,
        Section::NoticeSound,
        Section::Huds,
        Section::Breaks,
    ],
    &[Section::Agents, Section::AgentNotices],
    &[Section::About, Section::News],
];

/// Las que se abren desde la lista de Páginas: no salen en la columna, que
/// marca «Páginas», y cada una es su propia página. El calendario no es una de
/// las del notch, pero también se entra por ahí.
const SUBPAGES: [Section; 9] = [
    Section::Music,
    Section::Pomodoro,
    Section::Water,
    Section::Shelf,
    Section::Todo,
    Section::Devices,
    Section::Clipboard,
    Section::AgentPage,
    Section::Calendar,
];

/// A dónde vuelve `s`, si se abrió desde la lista de otra.
pub fn back_of(s: Section) -> Option<Section> {
    SUBPAGES.contains(&s).then_some(Section::Pages)
}

/// Cómo se llega a una sección.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Land {
    /// Por donde se vuelve: «‹ Páginas», la flecha, la columna. Si es a la
    /// lista desde una de las suyas, sigue donde se dejó.
    Back,
    /// A un sitio, tantos puntos más abajo de su título: el buscador,
    /// Novedades, la guía.
    Below(f32),
}

/// Por dónde queda la página al pasar de `from` a `to`, que no comparten
/// página, y cuánto más abajo del título de `to` hay que deslizarse; None si
/// ya se está donde se dejó la lista (`kept`).
pub fn turn(from: Section, to: Section, land: Land, scroll: f32, kept: &mut f32) -> (f32, Option<f32>) {
    if land == Land::Back && back_of(from) == Some(to) {
        return (*kept, (*kept <= 0.0).then_some(0.0));
    }
    // Entre una página y otra de la lista, lo guardado sigue valiendo.
    if back_of(from).is_none() && back_of(to).is_some() {
        *kept = if back_of(to) == Some(from) { scroll } else { 0.0 };
    }
    let below = match land {
        Land::Back => 0.0,
        Land::Below(below) => below,
    };
    (0.0, Some(below))
}

/// Dónde empieza «‹ Páginas» en una de las páginas.
pub const BACK_Y: f32 = 6.0;

/// Cuánto baja la cabecera de `s` para dejarle sitio encima a «‹ Páginas».
pub fn head_drop(s: Section) -> f32 {
    if back_of(s).is_some() {
        16.0
    } else {
        0.0
    }
}

/// Los grupos desplegados (un bit cada uno), mientras Notchi siga en marcha:
/// la ventana se rehace cada vez que se abre.
static OPEN: AtomicU8 = AtomicU8::new(1);

/// Dónde está `s`: su grupo y su puesto en él.
fn place(s: Section) -> (usize, usize) {
    let s = back_of(s).unwrap_or(s);
    GROUPS
        .iter()
        .enumerate()
        .find_map(|(g, group)| group.iter().position(|x| *x == s).map(|i| (g, i)))
        .unwrap_or((0, 0))
}

fn group_title(g: usize) -> &'static str {
    GROUPS[g][0].title()
}

/// Cómo se llama `s` en la lista y en su página. La primera de un grupo no
/// repite el nombre del grupo.
pub fn label(s: Section) -> &'static str {
    match s {
        Section::General => t!("Comportamiento", "Behavior"),
        Section::Appearance => t!("Aspecto", "Look"),
        Section::Notices => t!("No molestar", "Do not disturb"),
        Section::Agents => t!("Conexiones", "Connections"),
        Section::About => t!("Versión", "Version"),
        s => s.title(),
    }
}

/// El grupo, para encima del título de la primera de su página; None en las
/// demás, y si está sola.
pub fn parent(s: Section) -> Option<&'static str> {
    let (g, i) = place(s);
    (GROUPS[g].len() > 1 && i == 0).then(|| group_title(g))
}

/// Las secciones que comparten página con `s`, por orden.
pub fn page_of(s: Section) -> &'static [Section] {
    match SUBPAGES.iter().position(|x| *x == s) {
        Some(i) => &SUBPAGES[i..=i],
        None => GROUPS[place(s).0],
    }
}

/// El grupo de `s`, por su orden en la lista.
pub fn group_of(s: Section) -> usize {
    place(s).0
}

fn counts() -> [usize; GROUPS.len()] {
    std::array::from_fn(|g| GROUPS[g].len())
}

pub struct Sidebar {
    folds: [Fold; GROUPS.len()],
    scroll: f32,
    /// Las flechas movieron la elección: que quede a la vista.
    follow: bool,
    /// El grupo de la sección elegida la última vez.
    group: Option<usize>,
}

impl Default for Sidebar {
    fn default() -> Self {
        let open = OPEN.load(Ordering::Relaxed);
        Self {
            folds: std::array::from_fn(|g| Fold::still(open & (1 << g) != 0)),
            scroll: 0.0,
            follow: false,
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
        let bits = self.folds.iter().enumerate().fold(0, |b, (i, f)| b | (f.is_open() as u8) << i);
        OPEN.store(bits, Ordering::Relaxed);
    }

    /// Se está en el grupo `g`: al llegar desde otro, los demás se recogen,
    /// para que la lista no crezca con cada visita.
    fn enter(&mut self, g: usize, now: Option<f64>) {
        if self.group.replace(g) == Some(g) {
            return;
        }
        for other in (0..GROUPS.len()).filter(|o| *o != g) {
            if self.folds[other].is_open() {
                self.set(other, false, now);
            }
        }
    }

    /// Flecha arriba o abajo: la sección a la que se pasa. Con el teclado, sin
    /// animación.
    pub fn step(&mut self, s: Section, down: bool) -> Section {
        self.follow = true;
        let (g, i) = step(&counts(), &self.folds.map(|f| f.is_open()), place(s), down);
        self.enter(g, None);
        GROUPS[g][i]
    }

    /// Flecha derecha o izquierda: despliega o recoge el grupo de `s`. Con el
    /// teclado, sin animación.
    pub fn unfold(&mut self, s: Section, open: bool) {
        self.follow = true;
        self.set(place(s).0, open, None);
    }

    /// Un botón de una página lleva a `s`: su grupo se despliega.
    pub fn reveal(&mut self, s: Section, now: f64) {
        self.follow = true;
        self.set(place(s).0, true, animations().then_some(now));
    }

    /// La elección cambió al desplazar la página: que quede a la vista.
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
            // Al abrir la ventana ya están recogidos; al cambiar, se ve.
            let glide = self.group.is_some() && animations();
            self.enter(at.0, glide.then_some(now));
        }
        let shown = self.folds.map(|f| f.shown(now));
        if self.folds.iter().any(|f| f.moving(now)) {
            ui.request_anim();
            // Lo que se recoge por encima no se lleva la elegida de la vista.
            self.follow = true;
        }
        let height = lay_out(&counts(), &shown, 0.0).height;
        let wheel = ui.wheel_in(Rect::new(0.0, 0.0, SIDEBAR_W, h));
        self.scroll = clamp_scroll(self.scroll - wheel * super::WHEEL_STEP, height, h);
        if std::mem::take(&mut self.follow) {
            if let Some(r) = lay_out(&counts(), &shown, self.scroll).row_of(at) {
                let over = (r.bottom() - (h - 12.0)).max(0.0) - (SIDEBAR_TOP + 4.0 - r.y).max(0.0);
                self.scroll = clamp_scroll(self.scroll + over, height, h);
            }
        }
        let tree = lay_out(&counts(), &shown, self.scroll);
        // Por encima queda el título, que no se desplaza.
        let list = Rect::new(0.0, SIDEBAR_TOP - 4.0, SIDEBAR_W, (h - SIDEBAR_TOP + 4.0).max(0.0));
        ui.c.clip(list);
        for (g, window) in tree.windows.iter().enumerate().filter(|(_, w)| w.h > 0.0) {
            // La línea que une las secciones con su grupo.
            let x = window.x + 22.0;
            ui.c.fill_rect(Rect::new(x - 0.5, window.y, 1.0, (window.h - 6.0).max(0.0)), c.border);
            ui.c.clip(*window);
            for row in tree.rows.iter().filter(|r| r.group == g) {
                let Some(i) = row.child else { continue };
                let s = GROUPS[g][i];
                // A medio desplegar aún no se puede pulsar.
                let ready = shown[g] >= 1.0 && row.rect.bottom() > list.y;
                let id = wid_n("set.sec", s as u64);
                let resp = ready.then(|| ui.interact(id, row.rect, CursorKind::Hand));
                mark(ui, c, row.rect, s == section, resp.is_some_and(|r| r.hovered));
                let ink = if s == section { c.text } else { c.text2 };
                text(ui, label(s), row.rect, 12.0, 8.0, 13.0, ink);
                if resp.is_some_and(|r| r.clicked) {
                    go = Some(s);
                }
            }
            ui.c.unclip();
        }
        for row in tree.rows.iter().filter(|r| r.child.is_none()) {
            let (g, r) = (row.group, row.rect);
            let sections = GROUPS[g];
            let resp = (r.bottom() > list.y).then(|| ui.interact(wid_n("set.group", g as u64), r, CursorKind::Hand));
            let open = self.folds[g].is_open();
            // Recogido, el grupo lleva la marca de su sección elegida.
            let selected = at.0 == g && (sections.len() == 1 || !open);
            mark(ui, c, r, selected, resp.is_some_and(|r| r.hovered));
            ui.c.icon(sections[0].icon(), Rect::new(r.x + 14.0, r.center().y - 8.0, 16.0, 16.0), c.text);
            let more = sections.len() > 1;
            text(ui, group_title(g), r, 44.0, if more { 32.0 } else { 4.0 }, 14.0, c.text);
            if more {
                chevron(ui, Point::new(r.right() - 18.0, r.center().y), shown[g], c.text2);
            }
            if resp.is_some_and(|r| r.clicked) {
                // En otra página, primero se va a ella; en esta, se recoge.
                let elsewhere = at.0 != g;
                if more && !(elsewhere && open) {
                    self.set(g, !open, animations().then_some(now));
                    ui.request_anim();
                }
                // Desde una de las páginas, el clic vuelve a la lista.
                if elsewhere || back_of(section).is_some() {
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

fn text(ui: &mut Ui, s: &str, r: Rect, left: f32, right: f32, size: f32, ink: Color) {
    let st = TextStyle::new(size).weight(Weight::Regular).color(ink);
    ui.c.text(s, Rect::new(r.x + left, r.y, r.w - left - right, r.h), &st);
}

/// La flecha del grupo: a la derecha recogido, hacia abajo desplegado.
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

    #[test]
    fn every_section_is_in_one_group() {
        for s in Section::ALL {
            let n = GROUPS.iter().flat_map(|g| g.iter()).chain(&SUBPAGES).filter(|x| **x == s).count();
            assert_eq!(n, 1, "{s:?}");
        }
        assert_eq!(counts().iter().sum::<usize>() + SUBPAGES.len(), Section::ALL.len());
    }

    #[test]
    fn arriving_from_another_group_closes_the_rest() {
        let mut s = Sidebar::default();
        s.enter(0, None);
        s.unfold(Section::General, true);
        s.unfold(Section::Pages, true);
        s.enter(2, None);
        assert_eq!(s.folds.map(|f| f.is_open()), [false, false, true, false, false, false]);
        // En el mismo grupo no se toca nada; en uno de una sección, se recoge.
        s.enter(2, None);
        assert!(s.folds[2].is_open());
        assert_eq!(s.step(Section::AgentPage, true), Section::Notices);
        assert!(s.folds.iter().all(|f| !f.is_open()));
    }

    #[test]
    fn labels_do_not_repeat() {
        let _en = notchi_core::i18n::scoped(notchi_core::i18n::Lang::En);
        for (i, a) in Section::ALL.iter().enumerate() {
            assert_ne!(Some(label(*a)), parent(*a), "{a:?}");
            for b in &Section::ALL[i + 1..] {
                assert_ne!(label(*a), label(*b));
            }
        }
        assert_eq!(parent(Section::Pages), None, "está sola");
        assert_eq!(parent(Section::Water), None, "ya lleva «‹ Pages»");
        assert_eq!(parent(Section::About), Some("About"));
    }

    #[test]
    fn a_page_opens_on_its_own_and_goes_back_to_the_list() {
        for s in SUBPAGES {
            assert_eq!(page_of(s), [s]);
            assert_eq!(back_of(s), Some(Section::Pages));
            assert_eq!(group_of(s), group_of(Section::Pages), "la columna marca Páginas");
        }
        assert_eq!(page_of(Section::Pages), [Section::Pages]);
        assert_eq!(back_of(Section::Pages), None);
        assert_eq!(back_of(Section::News), None);
    }

    #[test]
    fn going_back_finds_the_list_where_it_was_left() {
        use Section::{General, Pages, Shelf, Water};
        let mut kept = 0.0;
        assert_eq!(turn(Pages, Water, Land::Back, 180.0, &mut kept), (0.0, Some(0.0)));
        assert_eq!(turn(Water, Shelf, Land::Back, 40.0, &mut kept), (0.0, Some(0.0)));
        assert_eq!(turn(Shelf, Pages, Land::Back, 25.0, &mut kept), (180.0, None));
        // Abierta desde otra parte, no hay sitio al que volver.
        assert_eq!(turn(General, Water, Land::Back, 90.0, &mut kept), (0.0, Some(0.0)));
        assert_eq!(turn(Water, Pages, Land::Back, 25.0, &mut kept), (0.0, Some(0.0)));
        assert_eq!(turn(Pages, General, Land::Back, 180.0, &mut kept), (0.0, Some(0.0)));
    }

    #[test]
    fn a_search_result_in_the_list_does_not_bring_the_old_scroll() {
        use Section::{Calendar, Pages};
        let mut kept = 0.0;
        // La lista abajo del todo, se abre el Calendario y se busca algo de
        // una fila de arriba, o «toda la sección».
        turn(Pages, Calendar, Land::Back, 420.0, &mut kept);
        for below in [0.0, 96.0] {
            assert_eq!(turn(Calendar, Pages, Land::Below(below), 0.0, &mut kept), (0.0, Some(below)));
        }
    }

    #[test]
    fn the_back_button_sits_above_the_title() {
        use super::super::controls::BTN_H;
        for s in SUBPAGES {
            assert!(BACK_Y + BTN_H <= super::super::sections::TITLE_Y + head_drop(s), "{s:?}");
        }
        assert_eq!(head_drop(Section::Pages), 0.0);
    }
}
