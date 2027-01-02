//! La barra de Páginas: pasada la lista, dice de qué página son los ajustes
//! que se ven y lleva de vuelta a ella. En la columna izquierda Páginas es una
//! sola fila, así que es la única vuelta que no pide desplazarse.

use super::controls::{Ctl, CtlKey};
use super::{sidebar, Section};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::{wid, CursorKind, Ui};
use notchi_core::geom::Rect;
use notchi_core::settings_layout::PAD;
use notchi_core::settings_page::under_bar;
use notchi_core::settings_tree::Fold;
use notchi_core::t;

/// Alto de la barra (dp).
pub const H: f32 = 44.0;
const BTN_H: f32 = 30.0;

/// Lo que tapa la barra al llegar a `s`: su título queda justo debajo.
pub fn above(s: Section) -> f32 {
    if sidebar::is_folded_away(s) {
        H
    } else {
        0.0
    }
}

pub struct Back {
    up: Fold,
    /// La página que se lee, cuando su título ya no se ve.
    name: Option<Section>,
    /// La última que dijo, mientras se va.
    last: Section,
    /// A dónde llevó el último clic, hasta que se desplaza a mano. Las últimas
    /// no llegan a lo alto: sin esto, la barra diría otra.
    sought: Option<Section>,
}

impl Default for Back {
    fn default() -> Self {
        Self {
            up: Fold::still(false),
            name: None,
            last: Section::Pages,
            sought: None,
        }
    }
}

impl Back {
    /// Otra página: la barra no se va deslizando sobre ella.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Se va a `to`.
    pub fn seek(&mut self, to: Section) {
        self.sought = Some(to);
    }

    /// Se desplazó a mano.
    pub fn let_go(&mut self) {
        self.sought = None;
    }

    /// Lo que ocupa de lo alto de la página.
    pub fn room(&self, now: f64) -> f32 {
        H * self.up.shown(now)
    }

    /// Con las secciones de `shown` ya colocadas en `tops`: si hace falta, y
    /// qué dice. `still`: ya no se desliza. Devuelve si hay que volver a
    /// pintar.
    pub fn follow(&mut self, shown: &[Section], tops: &[f32], scroll: f32, still: bool, now: f64) -> bool {
        let (up, name) = (self.up.is_open(), self.name);
        let at = under_bar(tops, scroll + H);
        let here = shown.get(at.section).copied().filter(|s| sidebar::is_folded_away(*s));
        if sidebar::animations() {
            self.up.set(here.is_some(), now);
        } else if up != here.is_some() {
            self.up = Fold::still(here.is_some());
        }
        let lower = shown
            .iter()
            .skip(at.section + 1)
            .copied()
            .find(|s| still && Some(*s) == self.sought);
        self.name = here.and_then(|s| lower.or(at.title_gone.then_some(s)));
        self.last = self.name.unwrap_or(self.last);
        (up, name) != (self.up.is_open(), self.name)
    }

    /// La dibuja en lo alto de `panel`; devuelve si se pulsó.
    pub fn draw(&self, ui: &mut Ui, ctl: &mut Ctl, panel: Rect) -> bool {
        let room = self.room(ui.now);
        if self.up.moving(ui.now) {
            ui.request_anim();
        }
        let name = ui.ease(wid("set.back.name"), 0.0, self.name.is_some() as u8 as f32, 0.12);
        if room <= 0.0 {
            return false;
        }
        let c = ctl.c();
        ui.c.clip(Rect::new(panel.x, panel.y, panel.w, room));
        // Baja desde el borde, de una pieza.
        let bar = Rect::new(panel.x, panel.y + room - H, panel.w, H);
        // Un clic en ella no llega a lo que pasa por debajo.
        ui.interact(wid("set.back.bar"), bar, CursorKind::Arrow);
        ui.c.fill_rect(Rect::new(bar.x, bar.bottom() - 1.0, bar.w, 1.0), c.border);
        let label = t!("Todas las páginas", "All pages");
        let st = TextStyle::new(13.0).color(c.text);
        let w = ui.c.measure(label, &st, bar.w).0 + 36.0;
        let r = Rect::new(bar.x + PAD - 8.0, bar.center().y - BTN_H / 2.0, w, BTN_H);
        let resp = ui.interact(wid("set.back"), r, CursorKind::Hand);
        let (_, key) = ctl.focus(r, 4.0);
        let over = ui.ease(wid("set.back"), 0.0, resp.hovered as u8 as f32, 0.12);
        ui.c.fill_rrect(r, 4.0, c.hover.mul_alpha(over));
        ui.c.icon(Icon::ChevronLeft, Rect::new(r.x + 7.0, r.center().y - 6.0, 12.0, 12.0), c.text2);
        ui.c.text(label, Rect::new(r.x + 24.0, r.y, w - 30.0, r.h), &st);
        if name > 0.0 {
            let side = r.right() - bar.x + 12.0;
            let st = TextStyle::new(14.0).weight(Weight::Semibold).color(c.text.mul_alpha(name));
            ui.c.text(self.last.title(), bar.inset(side, 0.0), &st.center());
        }
        ui.c.unclip();
        resp.clicked || key == Some(CtlKey::Activate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPS: [f32; 3] = [0.0, 900.0, 1300.0];
    const PAGES: [Section; 3] = [Section::Pages, Section::Music, Section::Pomodoro];

    fn at(scroll: f32) -> (bool, Option<Section>) {
        let mut b = Back::default();
        b.follow(&PAGES, &TOPS, scroll, true, 1.0);
        (b.up.is_open(), b.name)
    }

    #[test]
    fn it_comes_once_the_list_is_gone_and_names_what_is_read() {
        assert_eq!(at(0.0), (false, None));
        assert_eq!(at(800.0), (false, None), "aún se ve el final de la lista");
        // Al llegar con un clic, el título está justo debajo: no se repite.
        assert_eq!(at(900.0 - above(Section::Music)), (true, None));
        assert_eq!(at(1000.0), (true, Some(Section::Music)));
        assert_eq!(at(1300.0 - H), (true, None));
        assert_eq!(at(1400.0), (true, Some(Section::Pomodoro)));
    }

    #[test]
    fn a_page_too_low_to_reach_the_top_is_named_until_you_scroll() {
        let mut b = Back::default();
        b.seek(Section::Pomodoro);
        // De camino, lo que pasa por lo alto.
        b.follow(&PAGES, &TOPS, 1000.0, false, 1.0);
        assert_eq!(b.name, Some(Section::Music));
        b.follow(&PAGES, &TOPS, 1000.0, true, 1.0);
        assert_eq!(b.name, Some(Section::Pomodoro));
        b.let_go();
        b.follow(&PAGES, &TOPS, 1000.0, true, 1.0);
        assert_eq!(b.name, Some(Section::Music));
        // De vuelta en la lista, no hay barra.
        b.seek(Section::Pages);
        b.follow(&PAGES, &TOPS, 0.0, true, 1.0);
        assert_eq!((b.up.is_open(), b.name), (false, None));
    }

    #[test]
    fn the_other_entries_have_no_bar() {
        for s in Section::ALL {
            let pages = sidebar::page_of(s)[0] == Section::Pages;
            assert_eq!(above(s) > 0.0, pages && s != Section::Pages, "{s:?}");
        }
        let mut b = Back::default();
        b.follow(&[Section::Notices, Section::Huds], &[0.0, 500.0], 700.0, true, 1.0);
        assert!(!b.up.is_open());
    }
}
