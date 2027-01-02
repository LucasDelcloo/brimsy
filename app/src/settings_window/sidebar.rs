//! La columna izquierda: los apartados, uno por fila y siempre a la vista. Las
//! páginas del notch no salen aquí: se llega a ellas desde la lista de Páginas.

use super::Section;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::{wid_n, CursorKind, Ui};
use notchi_core::geom::Rect;
use notchi_core::settings_layout::{clamp_scroll, SIDEBAR_GAP, SIDEBAR_ITEM_H, SIDEBAR_TOP, SIDEBAR_W};
use notchi_core::settings_theme::SettingsColors;
use windows::Win32::Foundation::BOOL;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// Los apartados, con lo que lleva cada uno en su página, de arriba abajo. Se
/// llaman como su primera sección.
const ENTRIES: [(Icon, &[Section]); 12] = [
    (Icon::Gear, &[Section::General, Section::Display]),
    (Icon::Expand, &[Section::Opening, Section::Aside, Section::Hiding]),
    (Icon::Palette, &[Section::Appearance, Section::Shape]),
    (Icon::Collapse, &[Section::Closed, Section::Clock, Section::Playing]),
    (Icon::Face, &[Section::Mascot]),
    (Icon::Windows, &[Section::Taskbar]),
    (Icon::Copy, &[Section::Pages]),
    (
        Icon::Bell,
        &[Section::Notices, Section::AppNotices, Section::NoticeSound, Section::Breaks],
    ),
    (Icon::Laptop, &[Section::PcNotices, Section::Huds, Section::Snips]),
    (Icon::Sparkle, &[Section::Agents, Section::AgentNotices]),
    (Icon::Keyboard, &[Section::Shortcuts]),
    (Icon::Info, &[Section::About, Section::News]),
];

/// Lo que se abre desde la lista de Páginas: cada una, sola en la suya.
const PAGES: [Section; 9] = [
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

/// Margen al final de la lista.
const BOTTOM: f32 = 12.0;

/// Si a `s` se llega desde la lista de Páginas.
pub fn in_pages(s: Section) -> bool {
    PAGES.contains(&s)
}

/// El apartado de `s`, por su orden en la lista.
pub fn group_of(s: Section) -> usize {
    let s = if in_pages(s) { Section::Pages } else { s };
    ENTRIES.iter().position(|(_, all)| all.contains(&s)).unwrap_or(0)
}

/// Las secciones que comparten página con `s`, por orden.
pub fn page_of(s: Section) -> &'static [Section] {
    match PAGES.iter().position(|x| *x == s) {
        Some(i) => &PAGES[i..=i],
        None => ENTRIES[group_of(s)].1,
    }
}

/// Flecha arriba o abajo: el apartado siguiente o el anterior, dando la vuelta.
pub fn step(s: Section, down: bool) -> Section {
    let (n, i) = (ENTRIES.len(), group_of(s));
    ENTRIES[if down { (i + 1) % n } else { (i + n - 1) % n }].1[0]
}

fn row_at(i: usize, scroll: f32) -> Rect {
    let y = SIDEBAR_TOP - scroll + i as f32 * (SIDEBAR_ITEM_H + SIDEBAR_GAP);
    Rect::new(12.0, y, SIDEBAR_W - 24.0, SIDEBAR_ITEM_H)
}

#[derive(Default)]
pub struct Sidebar {
    scroll: f32,
    /// La elección se movió sin el ratón: que quede a la vista.
    follow: bool,
}

impl Sidebar {
    pub fn keep_in_view(&mut self) {
        self.follow = true;
    }

    /// Dibuja la lista en una ventana de alto `h`, con el apartado de
    /// `section` elegido (y con el anillo del teclado si `ring`); devuelve a
    /// dónde ir si se hizo clic, aunque sea el elegido.
    pub fn draw(&mut self, ui: &mut Ui, c: &SettingsColors, h: f32, section: Section, ring: bool) -> Option<Section> {
        let at = group_of(section);
        let height = row_at(ENTRIES.len() - 1, 0.0).bottom() + BOTTOM;
        let wheel = ui.wheel_in(Rect::new(0.0, 0.0, SIDEBAR_W, h));
        self.scroll = clamp_scroll(self.scroll - wheel * super::WHEEL_STEP, height, h);
        if std::mem::take(&mut self.follow) {
            let r = row_at(at, self.scroll);
            let over = (r.bottom() - (h - 12.0)).max(0.0) - (SIDEBAR_TOP + 4.0 - r.y).max(0.0);
            self.scroll = clamp_scroll(self.scroll + over, height, h);
        }
        // Por encima queda el título, que no se desplaza.
        let list = Rect::new(0.0, SIDEBAR_TOP - 4.0, SIDEBAR_W, (h - SIDEBAR_TOP + 4.0).max(0.0));
        ui.c.clip(list);
        let mut go = None;
        for (i, (icon, sections)) in ENTRIES.iter().enumerate() {
            let r = row_at(i, self.scroll);
            if r.bottom() <= list.y {
                continue;
            }
            let resp = ui.interact(wid_n("set.group", i as u64), r, CursorKind::Hand);
            if i == at {
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(r, 4.0, c.hover);
                ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
            } else if resp.hovered {
                ui.c.fill_rrect(r, 4.0, c.hover);
            }
            ui.c.icon(*icon, Rect::new(r.x + 14.0, r.center().y - 8.0, 16.0, 16.0), c.text);
            let st = TextStyle::new(14.0).weight(Weight::Regular).color(c.text);
            ui.c.text(sections[0].title(), Rect::new(r.x + 44.0, r.y, r.w - 48.0, r.h), &st);
            if resp.clicked {
                go = Some(sections[0]);
            }
        }
        if ring {
            ui.c.stroke_rrect(row_at(at, self.scroll).inset(-1.0, -1.0), 5.0, c.text, 2.0);
        }
        ui.c.unclip();
        go
    }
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
    fn every_section_has_one_place() {
        let places = || ENTRIES.iter().flat_map(|(_, all)| all.iter()).chain(PAGES.iter());
        for s in Section::ALL {
            assert_eq!(places().filter(|x| **x == s).count(), 1, "{s:?}");
            assert!(page_of(s).contains(&s));
        }
        assert_eq!(places().count(), Section::ALL.len());
    }

    #[test]
    fn every_entry_has_its_own_icon() {
        for (i, (a, _)) in ENTRIES.iter().enumerate() {
            assert!(ENTRIES[i + 1..].iter().all(|(b, _)| a != b), "{a:?}");
        }
    }

    #[test]
    fn a_page_is_alone_and_belongs_to_pages() {
        assert_eq!(page_of(Section::Water), [Section::Water]);
        assert_eq!(group_of(Section::Water), group_of(Section::Pages));
        assert_eq!(page_of(Section::Huds)[0], Section::PcNotices);
    }

    #[test]
    fn the_arrows_go_round_the_entries() {
        assert_eq!(step(Section::General, false), Section::About);
        assert_eq!(step(Section::News, true), Section::General);
        assert_eq!(step(Section::Hiding, true), Section::Appearance);
        assert_eq!(step(Section::Water, true), Section::Notices);
    }

    #[test]
    fn every_entry_fits_without_scrolling() {
        assert!(row_at(ENTRIES.len() - 1, 0.0).bottom() + BOTTOM <= super::super::SIZE.1);
    }
}
