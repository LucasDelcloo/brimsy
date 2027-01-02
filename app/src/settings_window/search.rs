//! El buscador de la ventana de ajustes: un campo sobre la lista de
//! secciones y, mientras hay algo escrito, las filas que responden.
//!
//! No hay una lista aparte de los ajustes: al buscar, cada sección se dibuja
//! una vez sin que se vea y sus filas se apuntan (`note`).

use super::controls::{Ctl, Target};
use super::{sections, sidebar, Section, SIDEBAR_W};
use crate::gfx::TextStyle;
use crate::ui::{wid, wid_n, CursorKind, FieldEdit, FieldLook, Input, Ui, WidgetId};
use crate::window::Display;
use notchi_core::geom::{Point, Rect};
use notchi_core::settings::Settings;
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_TOP};
use notchi_core::settings_search::rank;
use notchi_core::settings_theme::SettingsColors;
use notchi_core::textedit::TextEdit;
use notchi_core::{t, tf};
use std::cell::RefCell;

/// Lo más largo que se puede buscar.
const MAX_CHARS: usize = 40;
/// Alto de un resultado, con su hueco.
const ITEM_H: f32 = 46.0;
/// Lo que se queda marcada la fila encontrada, contando lo que la página
/// tarda en llegar, y lo que tarda en irse (s).
const LIT_S: f64 = 1.5;
const LIT_OUT_S: f64 = 0.4;

struct Noted {
    title: String,
    detail: String,
    rect: Rect,
    fold: Vec<WidgetId>,
}

thread_local! {
    static NOTED: RefCell<Option<Vec<Noted>>> = const { RefCell::new(None) };
    /// Las filas plegadas de las que se dibuja lo de dentro, de fuera adentro,
    /// y dónde está la de fuera.
    static INSIDE: RefCell<(Vec<WidgetId>, Rect)> = const { RefCell::new((Vec::new(), Rect::new(0.0, 0.0, 0.0, 0.0))) };
}

/// Si se está buscando: las filas plegadas también se dibujan, para apuntarlas.
pub fn looking() -> bool {
    NOTED.with_borrow(Option::is_some)
}

/// Dibuja lo de dentro de la fila `fold`: lo que se encuentre lleva a ella.
pub fn inside(fold: WidgetId, head: Rect, body: impl FnOnce()) {
    INSIDE.with_borrow_mut(|(folds, at)| {
        if folds.is_empty() {
            *at = head;
        }
        folds.push(fold);
    });
    body();
    INSIDE.with_borrow_mut(|(folds, _)| folds.pop());
}

/// Una fila (o un rótulo) que se está dibujando. Solo se apunta al buscar.
pub fn note(title: &str, detail: Option<&str>, rect: Rect) {
    let (fold, rect) = INSIDE.with_borrow(|(folds, head)| match folds.is_empty() {
        true => (Vec::new(), rect),
        false => (folds.clone(), *head),
    });
    NOTED.with_borrow_mut(|n| {
        if let Some(n) = n {
            n.push(Noted {
                title: title.to_string(),
                detail: detail.unwrap_or_default().to_string(),
                rect,
                fold,
            });
        }
    });
}

/// Un resultado: dónde está y el alto de su sección.
struct Found {
    section: Section,
    title: String,
    rect: Rect,
    fold: Vec<WidgetId>,
    content_h: f32,
}

/// Lo que hace falta para dibujar las secciones.
pub struct Page<'a> {
    pub size: (f32, f32),
    /// El alto de la página que no tapa la guía.
    pub view: f32,
    pub settings: &'a Settings,
    pub displays: &'a [Display],
    pub devices: &'a [notchi_core::devices::Device],
}

/// A dónde ir: la sección, y cuánto más abajo de su título.
pub struct Jump {
    pub section: Section,
    pub scroll: f32,
    /// Las filas que hay que desplegar para verlo, de fuera adentro.
    pub fold: Vec<WidgetId>,
}

#[derive(Default)]
pub struct Search {
    text: String,
    /// Lo que se buscó la última vez, y lo que se encontró, por orden.
    asked: String,
    found: Vec<Found>,
    /// El resultado señalado con las flechas.
    cursor: usize,
    /// Enter: ir al señalado al pintar.
    go: bool,
    /// La fila encontrada (en su sección) y desde cuándo se marca.
    lit: Option<(Section, Rect, f64)>,
}

fn field() -> WidgetId {
    wid("set.search")
}

impl Search {
    /// Si la lista de secciones deja su sitio a los resultados.
    pub fn active(&self) -> bool {
        !self.text.trim().is_empty()
    }

    /// Si hay resultados a la vista.
    pub fn any(&self) -> bool {
        self.active() && !self.found.is_empty()
    }

    pub fn focused(&self, input: &Input) -> bool {
        input.focused == Some(field())
    }

    /// Ctrl+F: el teclado, al campo, con lo escrito seleccionado.
    pub fn focus(&self, input: &mut Input) {
        let mut edit = TextEdit::new(&self.text, MAX_CHARS);
        edit.select_all();
        input.focused = Some(field());
        input.edit = Some(FieldEdit {
            id: field(),
            edit,
            scroll: 0.0,
            measures: Default::default(),
        });
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Arriba o abajo entre los resultados.
    pub fn step(&mut self, down: bool) {
        let n = self.found.len().max(1);
        self.cursor = if down { (self.cursor + 1) % n } else { (self.cursor + n - 1) % n };
    }

    pub fn open(&mut self) {
        self.go = true;
    }

    /// Dibuja el campo y los resultados, encima de la lista de secciones.
    pub fn draw(&mut self, ui: &mut Ui, c: &'static SettingsColors, page: &Page) -> Option<Jump> {
        self.draw_field(ui, c);
        if self.text != self.asked {
            self.asked = self.text.clone();
            self.cursor = 0;
            self.look(ui, c, page);
        }
        let go = std::mem::take(&mut self.go);
        if !self.active() {
            return None;
        }
        let list = Rect::new(0.0, SIDEBAR_TOP - 6.0, SIDEBAR_W, (page.size.1 - SIDEBAR_TOP + 6.0).max(0.0));
        ui.interact(wid("set.search.list"), list, CursorKind::Arrow);
        ui.c.fill_rect(list, c.window);
        if self.found.is_empty() {
            let st = TextStyle::new(13.0).color(c.text2).wrap().top();
            let text = tf!("Nada con «{}»", "Nothing for \"{}\"", self.text.trim());
            ui.c.text(&text, Rect::new(22.0, SIDEBAR_TOP + 4.0, SIDEBAR_W - 44.0, 60.0), &st);
            return None;
        }
        let fits = (((page.size.1 - SIDEBAR_TOP - 28.0) / ITEM_H) as usize).max(1);
        // Con las flechas, la lista sigue al señalado.
        let first = (self.cursor + 1).saturating_sub(fits);
        let mut chosen = go.then_some(self.cursor);
        for (k, (i, f)) in self.found.iter().enumerate().skip(first).take(fits).enumerate() {
            let r = Rect::new(12.0, SIDEBAR_TOP + k as f32 * ITEM_H, SIDEBAR_W - 24.0, ITEM_H - 2.0);
            let resp = ui.interact(wid_n("set.search.item", i as u64), r, CursorKind::Hand);
            if i == self.cursor {
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
            } else if resp.hovered {
                ui.c.fill_rrect(r, 4.0, c.hover);
            }
            let line = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y, r.w - 20.0, h);
            ui.c.text(&f.title, line(5.0, 18.0), &TextStyle::new(13.0).color(c.text));
            // La sección misma no tiene una fila que marcar.
            let place = if f.rect.h > 0.0 {
                sidebar::path(f.section)
            } else if f.title == sidebar::entry(f.section) {
                t!("Toda la sección", "Whole section").to_string()
            } else {
                sidebar::entry(f.section).to_string()
            };
            ui.c.text(&place, line(23.0, 16.0), &TextStyle::new(11.0).color(c.text2));
            if resp.clicked {
                chosen = Some(i);
            }
        }
        let more = self.found.len().saturating_sub(first + fits);
        if more > 0 {
            let r = Rect::new(24.0, SIDEBAR_TOP + fits as f32 * ITEM_H, SIDEBAR_W - 36.0, 20.0);
            ui.c.text(&tf!("{} más", "{} more", more), r, &TextStyle::new(11.0).color(c.text2));
        }
        let i = chosen?;
        self.cursor = i;
        let (section, title) = self.found.get(i).map(|f| (f.section, f.title.clone()))?;
        // Los ajustes pudieron cambiar desde que se buscó: la fila, donde esté.
        self.look(ui, c, page);
        let f = self.found.iter().find(|f| f.section == section && f.title == title)?;
        self.lit = (f.rect.h > 0.0).then_some((section, f.rect, ui.now));
        ui.request_repaint();
        Some(Jump {
            section,
            scroll: clamp_scroll(f.rect.y - page.view * 0.3, f.content_h, page.view),
            fold: f.fold.clone(),
        })
    }

    fn draw_field(&mut self, ui: &mut Ui, c: &SettingsColors) {
        let r = Rect::new(12.0, 54.0, SIDEBAR_W - 24.0, 30.0);
        let look = FieldLook {
            bg: c.hover,
            hover: c.hover,
            focus: c.card,
            border: c.selected,
            text: c.text,
            faint: c.text2,
            selection: c.selected.with_alpha(0.3),
            caret: c.text,
        };
        let hint = t!("Buscar", "Search");
        ui.text_field_with(field(), r, &mut self.text, hint, MAX_CHARS, &look);
        let at = Point::new(r.right() - 16.0, r.center().y);
        if self.text.is_empty() {
            ui.c.stroke_circle(Point::new(at.x - 1.0, at.y - 1.0), 5.0, c.text2, 1.3);
            ui.c.line(Point::new(at.x + 2.8, at.y + 2.8), Point::new(at.x + 5.6, at.y + 5.6), c.text2, 1.3);
            return;
        }
        // La cruz que lo vacía.
        let x = Rect::from_center(at, 22.0, 22.0);
        let resp = ui.interact(wid("set.search.clear"), x, CursorKind::Hand);
        let ink = if resp.hovered { c.text } else { c.text2 };
        for d in [-3.5, 3.5] {
            ui.c.line(Point::new(at.x - 3.5, at.y - d), Point::new(at.x + 3.5, at.y + d), ink, 1.4);
        }
        if resp.clicked {
            self.text.clear();
            ui.input.focused = None;
            ui.input.edit = None;
            ui.request_repaint();
        }
    }

    /// Dibuja todas las secciones donde no se ven, con un ratón y un teclado
    /// aparte, y se queda con las filas que responden.
    fn look(&mut self, ui: &mut Ui, c: &'static SettingsColors, page: &Page) {
        self.found.clear();
        if !self.active() {
            return;
        }
        let mut found = Vec::new();
        for section in Section::ALL {
            let (mut noted, content_h) = rows_of(ui, c, page, section);
            // Lo que cuenta Novedades está en su sección de verdad.
            if section == Section::News {
                noted.clear();
            }
            // Su apartado, si es la primera de él, la sección misma y sus filas.
            let whole = |title: &str| Noted {
                title: title.to_string(),
                detail: String::new(),
                rect: Rect::new(SIDEBAR_W, 0.0, 0.0, 0.0),
                fold: Vec::new(),
            };
            let entry = (sidebar::page_of(section)[0] == section).then(|| whole(sidebar::entry(section)));
            let (path, from) = (sidebar::path(section), found.len());
            for n in entry.into_iter().chain([whole(section.title())]).chain(noted) {
                let Some(rank) = rank(&self.asked, &n.title, &n.detail, &path) else {
                    continue;
                };
                if found[from..].iter().any(|(_, f): &(u32, Found)| f.title == n.title) {
                    continue;
                }
                let (title, rect, fold) = (n.title, n.rect, n.fold);
                found.push((
                    rank,
                    Found {
                        section,
                        title,
                        rect,
                        fold,
                        content_h,
                    },
                ));
            }
        }
        // Estable: a igual rango, el orden de las secciones.
        found.sort_by_key(|(rank, _)| *rank);
        self.found = found.into_iter().map(|(_, f)| f).collect();
        self.cursor = self.cursor.min(self.found.len().saturating_sub(1));
    }

    /// Dónde está una fila que se conoce por su título, y la deja marcada.
    /// `None` si ahora no está: un ayudante sin conectar esconde las suyas.
    pub fn locate(&mut self, ui: &mut Ui, c: &'static SettingsColors, page: &Page, to: Target) -> Option<Jump> {
        let title = to.row?;
        let (noted, content_h) = rows_of(ui, c, page, to.section);
        let n = noted.into_iter().find(|n| n.title == title)?;
        self.lit = Some((to.section, n.rect, ui.now));
        Some(Jump {
            section: to.section,
            scroll: clamp_scroll(n.rect.y - page.view * 0.3, content_h, page.view),
            fold: n.fold,
        })
    }

    /// La marca de la fila encontrada; `scroll` dice cuánto se ha desplazado
    /// su sección, si está en la página.
    pub fn draw_lit(&mut self, ui: &mut Ui, c: &SettingsColors, scroll: impl FnOnce(Section) -> Option<f32>) {
        let Some((at, r, t0)) = self.lit else { return };
        let left = 1.0 - ((ui.now - t0 - LIT_S) / LIT_OUT_S).clamp(0.0, 1.0) as f32;
        let Some(scroll) = scroll(at).filter(|_| left > 0.0) else {
            self.lit = None;
            return;
        };
        let r = r.offset(0.0, -scroll);
        ui.c.fill_rrect(r, 8.0, c.selected.with_alpha(0.12 * left));
        ui.c.stroke_rrect(r, 8.0, c.selected.with_alpha(left), 2.0);
        ui.request_anim();
    }
}

/// Las filas de una sección con todo plegado, y su alto: la dibuja donde no se
/// ve.
fn rows_of(ui: &mut Ui, c: &'static SettingsColors, page: &Page, section: Section) -> (Vec<Noted>, f32) {
    let area = Rect::new(SIDEBAR_W, 0.0, page.size.0 - SIDEBAR_W, page.size.1);
    let (mut input, mut hits) = (Input::default(), Vec::new());
    ui.c.clip(Rect::new(0.0, 0.0, 0.0, 0.0));
    let mut apart = Ui::new(ui.c, &mut input, &mut hits, ui.now);
    let mut ctl = Ctl::default();
    ctl.begin(c, ui.now, page.size);
    NOTED.set(Some(Vec::new()));
    let (_, content_h) = sections::draw(&mut apart, &mut ctl, area, 0.0, section, page.settings, page.displays, page.devices);
    ui.c.unclip();
    (NOTED.take().unwrap_or_default(), content_h)
}

#[cfg(test)]
thread_local! {
    /// Lo que no cabe en su fila: el texto y lo que le sobra.
    static CUT: RefCell<Vec<(String, f32)>> = const { RefCell::new(Vec::new()) };
}

/// En las pruebas, apunta los textos que saldrían cortados.
#[cfg(test)]
pub fn check_room(ui: &mut Ui, title: &str, subtitle: Option<&str>, w: f32) {
    let lines = [(Some(title), 14.0), (subtitle, 12.0)];
    for (text, size) in lines.into_iter().filter_map(|(t, size)| Some((t?, size))) {
        let need = ui.c.measure(text, &TextStyle::new(size), 4000.0).0;
        if need > w {
            CUT.with_borrow_mut(|c| c.push((text.to_string(), need - w)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use notchi_core::i18n::{scoped, Lang};
    use windows::Win32::Foundation::{HWND, RECT};

    /// Lo que cuenta Novedades lleva a una fila que existe, se hable lo que se
    /// hable.
    #[test]
    fn every_link_of_the_news_finds_its_row() {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(200, 200).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let mut settings = Settings::default();
        *settings.agent_links.at(notchi_core::agent_hooks::Helper::Claude) = true;
        let page = Page {
            size: (super::super::SIZE.0 - 16.0, super::super::SIZE.1),
            view: 600.0,
            settings: &settings,
            displays: &[],
            devices: &[],
        };
        let mut lost = Vec::new();
        for l in Lang::ALL {
            let _l = scoped(l);
            for to in sections::news::targets().into_iter().filter(|t| t.row.is_some()) {
                let (mut input, mut hits) = (Input::default(), Vec::new());
                let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
                let c = &notchi_core::settings_theme::DARK;
                if Search::default().locate(&mut ui, c, &page, to).is_none() {
                    lost.push((l, to));
                }
            }
        }
        assert!(lost.is_empty(), "{lost:#?}");
    }

    /// Los nombres de la lista se encuentran, los de los apartados también, y
    /// llevan a lo suyo.
    #[test]
    fn every_name_in_the_list_is_found() {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(200, 200).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let settings = Settings::default();
        let page = Page {
            size: (super::super::SIZE.0 - 16.0, super::super::SIZE.1),
            view: 600.0,
            settings: &settings,
            displays: &[],
            devices: &[],
        };
        let c = &notchi_core::settings_theme::DARK;
        for section in [Section::Opening, Section::Aside, Section::Visits, Section::Pages, Section::Notices] {
            for word in [sidebar::entry(section), section.title()] {
                let (mut input, mut hits) = (Input::default(), Vec::new());
                let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
                let mut search = Search {
                    asked: word.to_string(),
                    text: word.to_string(),
                    ..Search::default()
                };
                search.look(&mut ui, c, &page);
                let f = search.found.iter().find(|f| f.title == word).expect(word);
                assert_eq!(sidebar::entry(f.section), sidebar::entry(section), "{word}");
            }
        }
    }

    /// Una frase cortada no explica nada. A lo ancho que se abre la ventana.
    #[test]
    fn every_row_says_all_it_has_to_say() {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(200, 200).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let mut long = Vec::new();
        let mut settings = Settings::default();
        *settings.agent_links.at(notchi_core::agent_hooks::Helper::Claude) = true;
        let size = (super::super::SIZE.0 - 16.0, super::super::SIZE.1);
        let area = Rect::new(SIDEBAR_W, 0.0, size.0 - SIDEBAR_W, size.1);
        for l in Lang::ALL {
            let _l = scoped(l);
            for section in Section::ALL {
                let (mut input, mut hits) = (Input::default(), Vec::new());
                let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
                let mut ctl = Ctl::default();
                ctl.begin(&notchi_core::settings_theme::DARK, 1.0, size);
                NOTED.set(Some(Vec::new()));
                sections::draw(&mut ui, &mut ctl, area, 0.0, section, &settings, &[], &[]);
                NOTED.take();
                long.extend(CUT.take().into_iter().map(|(t, more)| format!("{l:?} {section:?} +{more:.0}: {t}")));
            }
        }
        assert!(long.is_empty(), "{long:#?}");
    }
}
