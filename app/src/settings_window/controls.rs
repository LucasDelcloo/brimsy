//! Los controles de la ventana de Configuración (spec de ajustes, 5.2; D107),
//! con la forma de los de Rusty Files y Windows 11 (D145) y sobre el mismo
//! `Ui` que el notch: interruptor, deslizador, lista desplegable, contador
//! (− y +), botón, fila y tarjeta.
//!
//! `Ctl` es lo que sobrevive entre fotogramas: el control con el foco del
//! teclado (su orden de dibujo), la tecla que le toca, las animaciones y la
//! lista desplegada. Cada control enfocable pide su turno con `focus`; el
//! anillo azul y la lista se pintan al final (`finish`), encima de todo.

use crate::gfx::{scale_about, TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::{wid_n, CursorKind, Ui, WidgetId};
use notchi_core::fade::{Fade, SWITCH_S};
use notchi_core::geom::{lerp, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::settings_layout::{list_move, step_value, ListMove};
use notchi_core::settings_theme::SettingsColors;
use std::collections::HashMap;

/// Lo que tarda una lista en desplegarse y en irse (s). Se va antes: ya se
/// ha elegido.
const MENU_IN_S: f64 = 0.15;
const MENU_OUT_S: f64 = 0.10;
/// El tamaño desde el que se despliega.
const MENU_FROM: f32 = 0.96;
/// Mantener pulsado − o +: espera antes de repetir y ritmo de repetición (s).
const HOLD_DELAY: f64 = 0.45;
const HOLD_EVERY: f64 = 0.08;
/// Alto de cada opción de una lista desplegada.
const MENU_ITEM_H: f32 = 32.0;
/// Radio de los botones y las listas (Fluent).
const BTN_R: f32 = 4.0;
/// Alto de los botones, las listas y el contador.
const BTN_H: f32 = 32.0;
/// Lo que dice el interruptor a su izquierda.
const ON: Text = Text::new("Activado", "On");
const OFF: Text = Text::new("Desactivado", "Off");
/// Ancho que reserva el texto del interruptor.
pub const SWITCH_LABEL_W: f32 = 84.0;

/// Una tecla para el control con el foco (D107): Espacio o Enter lo
/// activan; las flechas lo mueven (deslizador, segmentos, listas, contador).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtlKey {
    Activate,
    Prev,
    Next,
}

/// Una lista desplegada: la de qué control, dónde está su botón, sus
/// opciones y la elegida.
struct Popup {
    id: WidgetId,
    anchor: Rect,
    labels: Vec<String>,
    selected: usize,
}

/// Dónde va la lista desplegada desde `anchor`, de `n` opciones, en una
/// ventana de `size`: debajo de su botón si cabe; si no, encima.
fn menu_rect(anchor: Rect, n: usize, size: (f32, f32)) -> Rect {
    let w = anchor.w.max(160.0);
    let h = n as f32 * MENU_ITEM_H + 8.0;
    let x = (anchor.right() - w).clamp(8.0, (size.0 - w - 8.0).max(8.0));
    let below = anchor.bottom() + 4.0;
    let y = if below + h <= size.1 - 8.0 {
        below
    } else {
        (anchor.y - 4.0 - h).max(8.0)
    };
    Rect::new(x, y, w, h)
}

/// La casilla de un atajo que espera sus teclas.
pub struct Record {
    pub action: notchi_core::shortcuts::Action,
    /// Su casilla: la misma acción puede tener una en dos secciones.
    pub field: crate::ui::WidgetId,
    /// Los modificadores que se mantienen pulsados.
    pub held: u8,
    /// Ya está: estas teclas, o ninguna.
    pub done: Option<Option<notchi_core::shortcuts::Chord>>,
    /// Por qué no valen las que se pulsaron.
    pub wrong: Option<String>,
}

impl Record {
    pub fn new(action: notchi_core::shortcuts::Action, field: crate::ui::WidgetId) -> Self {
        Self {
            action,
            field,
            held: 0,
            done: None,
            wrong: None,
        }
    }
}

/// Una fila con más explicación: dónde está y cuánto se ha desplegado.
#[derive(Clone, Copy)]
struct Told {
    at: Rect,
    text: &'static str,
    open: f32,
    lit: bool,
}

thread_local! {
    /// Las de la tarjeta que se dibuja: `row` les pone su flecha.
    static TOLD: std::cell::RefCell<Vec<Told>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// De un icono de fila a su título.
pub const ICON_STEP: f32 = 18.0 + 16.0;
/// Lo que baja la explicación desde el pie de su fila, y el aire de debajo.
const TOLD_UP: f32 = 8.0;
const TOLD_PAD: f32 = 14.0;

/// Lo movido a mano de un estilo.
#[derive(Clone, Copy)]
pub enum Own {
    Glass(notchi_core::glass_prefs::GlassPrefs),
    Solid(notchi_core::style_presets::SolidPrefs),
}

/// Una fila, por su sección y su título; sin título, la sección entera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub section: super::Section,
    pub row: Option<&'static str>,
}

#[derive(Default)]
pub struct Ctl {
    /// Las filas que se dibujan ahora no hacen nada (`enable`).
    off: Option<Off>,
    /// El control con el foco del teclado, por su orden en el fotograma.
    pub focus: Option<usize>,
    /// Cuántos controles enfocables tuvo el último fotograma.
    pub count: usize,
    /// La tecla pendiente para el control con el foco.
    pub key: Option<CtlKey>,
    /// Dónde quedó el control con el foco (para desplazar el panel hasta él).
    pub focus_rect: Option<Rect>,
    /// Las páginas mientras se arrastran.
    pub reorder: notchi_core::reorder::Reorder,
    counter: usize,
    ring: Option<(Rect, f32)>,
    /// Posición animada (0 a 1) de cada interruptor.
    anim: HashMap<WidgetId, Fade>,
    now: f64,
    /// La lista abierta este fotograma y la que se pinta al final.
    open: Option<WidgetId>,
    popup: Option<Popup>,
    /// Cuánto se ha desplegado la lista abierta (0 a 1).
    unfold: Option<Fade>,
    /// La lista que se acaba de cerrar con el ratón, mientras se va.
    leaving: Option<(Popup, Fade)>,
    /// La opción señalada de la lista abierta (con el ratón o el teclado),
    /// de cuántas, y dónde estaba el ratón: solo señala si se mueve.
    cursor: usize,
    options: usize,
    menu_mouse: Option<Point>,
    /// La opción elegida en la lista, que su control recoge en el siguiente.
    picked: Option<(WidgetId, usize)>,
    /// El − o + que se mantiene pulsado y cuándo vuelve a contar.
    hold: Option<(WidgetId, f64)>,
    size: (f32, f32),
    colors: Option<&'static SettingsColors>,
    /// Unos ajustes provisionales de este fotograma (un deslizador del
    /// cristal arrastrándose): la app dibuja el notch con ellos sin guardar
    /// (D133).
    pub preview: Option<notchi_core::settings::Settings>,
    /// La sección a la que lleva el botón que se acaba de pulsar.
    pub go: Option<super::Section>,
    /// Lo mismo, a una de sus filas.
    pub find: Option<Target>,
    /// La lista elegida en Novedades.
    pub news: usize,
    /// La melodía del sonido elegido que se oyó la última.
    pub tune: usize,
    /// La casilla que escucha, si hay.
    pub record: Option<Record>,
    /// Los atajos que ya tenía otro programa.
    pub taken: Vec<notchi_core::shortcuts::Action>,
    /// Por qué no se ve el cristal elegido, si no puede.
    pub glass_off: Option<notchi_core::glass::GlassOff>,
    /// Las explicaciones desplegadas.
    told: std::collections::HashSet<WidgetId>,
    /// Lo que mide desplegada cada fila que guarda otras.
    folds: HashMap<WidgetId, f32>,
    /// Lo que el usuario tenía a su gusto en cada estilo antes de probar una
    /// combinación, mientras la ventana siga abierta.
    pub own: HashMap<notchi_core::settings::Style, Own>,
    /// La sección que se dibuja: la misma explicación puede salir en dos de
    /// una página, y cada una se despliega por su cuenta.
    pub place: u64,
    /// La fila con flecha que se acaba de desplegar (para la guía).
    pub unfolded: Option<WidgetId>,
}

impl Ctl {
    /// Al empezar cada fotograma: los colores, la hora y el tamaño de la ventana.
    pub fn begin(&mut self, colors: &'static SettingsColors, now: f64, size: (f32, f32)) {
        self.colors = Some(colors);
        self.now = now;
        self.size = size;
        self.counter = 0;
        self.ring = None;
        self.focus_rect = None;
        self.popup = None;
        self.preview = None;
        self.unfolded = None;
    }

    pub fn c(&self) -> &'static SettingsColors {
        self.colors.unwrap_or(&notchi_core::settings_theme::LIGHT)
    }

    /// Cuántos controles enfocables van dibujados en este fotograma.
    pub fn drawn(&self) -> usize {
        self.counter
    }

    /// Tab o Mayús+Tab: el foco pasa al siguiente control (o al anterior).
    pub fn move_focus(&mut self, back: bool) {
        self.focus = notchi_core::settings_layout::next_focus(self.focus, self.count, back);
        self.close_menu();
    }

    /// Si hay una lista abierta (Escape la cierra antes que la ventana).
    pub fn menu_open(&self) -> bool {
        self.open.is_some()
    }

    /// Cierra la lista en el acto: con el teclado, o porque lo de debajo
    /// cambia.
    pub fn close_menu(&mut self) {
        self.open = None;
        self.leaving = None;
    }

    /// El teclado señala otra opción de la lista abierta.
    pub fn menu_move(&mut self, m: ListMove) {
        self.cursor = list_move(self.cursor, self.options, m);
    }

    /// El teclado elige la opción señalada.
    pub fn menu_pick(&mut self) {
        if let Some(id) = self.open {
            self.picked = Some((id, self.cursor));
            self.close_menu();
        }
    }

    /// Abre la lista de `id`, con `selected` señalada. Con el ratón se
    /// despliega; con el teclado aparece en el acto.
    fn open_menu(&mut self, ui: &mut Ui, id: WidgetId, selected: usize, by_key: bool) {
        self.close_menu();
        self.open = Some(id);
        self.cursor = selected;
        self.menu_mouse = ui.input.mouse;
        let mut unfold = Fade::still(if by_key { 1.0 } else { 0.0 });
        unfold.aim(1.0, MENU_IN_S, self.now);
        self.unfold = Some(unfold);
        ui.request_repaint();
    }

    /// La lista `p` se cierra con el ratón: se va en un momento.
    fn dismiss(&mut self, ui: &mut Ui, p: Popup) {
        let mut fade = Fade::still(self.unfold.map_or(1.0, |f| f.at(self.now)));
        fade.aim(0.0, MENU_OUT_S, self.now);
        self.open = None;
        self.leaving = Some((p, fade));
        ui.request_repaint();
    }

    /// El turno de un control enfocable: si tiene el foco, deja su anillo
    /// para el final y devuelve la tecla que le toca.
    pub fn focus(&mut self, r: Rect, radius: f32) -> (bool, Option<CtlKey>) {
        if self.off.is_some() {
            return (false, None);
        }
        let i = self.counter;
        self.counter += 1;
        if self.focus != Some(i) {
            return (false, None);
        }
        self.ring = Some((r, radius));
        self.focus_rect = Some(r);
        (true, self.key.take())
    }

    /// Lleva la animación de `id` hacia `target` y devuelve dónde está.
    fn slide(&mut self, ui: &mut Ui, id: WidgetId, target: f32) -> f32 {
        let fade = self.anim.entry(id).or_insert(Fade::still(target));
        fade.aim(target, SWITCH_S, self.now);
        if !fade.done(self.now) {
            ui.request_anim();
        }
        fade.at(self.now)
    }

    /// Uno al pulsar (`hit`), y de ahí baja a cero en `secs`.
    fn flash(&mut self, ui: &mut Ui, id: WidgetId, hit: bool, secs: f64) -> f32 {
        if hit {
            self.anim.insert(id, Fade::still(1.0));
        }
        let Some(fade) = self.anim.get_mut(&id) else { return 0.0 };
        fade.aim(0.0, secs, self.now);
        if !fade.done(self.now) {
            ui.request_anim();
        }
        fade.at(self.now)
    }

    /// Al terminar el fotograma: el anillo del foco y la lista desplegada,
    /// encima de todo lo demás.
    pub fn finish(&mut self, ui: &mut Ui) {
        self.count = self.counter;
        self.key = None;
        // Aquí y no en cada control: el que se suelta aún tiene que saber que
        // ya contó al pulsarlo, y otro dibujado antes no puede borrárselo.
        if !ui.input.down {
            self.hold = None;
        }
        if self.focus.is_some_and(|f| f >= self.count) {
            self.focus = None;
        }
        let c = self.c();
        if let Some((r, radius)) = self.ring {
            // El anillo de foco de Fluent: una raya del color del texto.
            ui.c.stroke_rrect(r.inset(-3.0, -3.0), radius + 3.0, c.text, 2.0);
        }
        if let Some((p, fade)) = self.leaving.take() {
            if !fade.done(self.now) {
                self.draw_menu(ui, &p, fade.at(self.now));
                ui.request_anim();
                self.leaving = Some((p, fade));
            }
        }
        if let Some(p) = self.popup.take() {
            self.menu(ui, p);
        }
    }

    /// La lista abierta: el ratón señala y elige, y un clic fuera la cierra
    /// sin tocar lo de debajo.
    fn menu(&mut self, ui: &mut Ui, p: Popup) {
        self.options = p.labels.len();
        let all = Rect::new(0.0, 0.0, self.size.0, self.size.1);
        if ui.interact(wid_n("set.menu.out", p.id), all, CursorKind::Arrow).clicked {
            return self.dismiss(ui, p);
        }
        let menu = menu_rect(p.anchor, p.labels.len(), self.size);
        let moved = self.menu_mouse != ui.input.mouse;
        self.menu_mouse = ui.input.mouse;
        for i in 0..p.labels.len() {
            let resp = ui.interact(wid_n("set.menu.item", p.id ^ i as u64), menu_item(menu, i), CursorKind::Hand);
            if resp.hovered && moved {
                self.cursor = i;
            }
            if resp.clicked {
                self.picked = Some((p.id, i));
                return self.dismiss(ui, p);
            }
        }
        let unfold = self.unfold.unwrap_or(Fade::still(1.0));
        if !unfold.done(self.now) {
            ui.request_anim();
        }
        self.draw_menu(ui, &p, unfold.at(self.now));
    }

    /// Pinta la lista `p`, desplegada hasta `shown` (0 a 1): crece desde su
    /// botón mientras aparece.
    fn draw_menu(&self, ui: &mut Ui, p: &Popup, shown: f32) {
        let menu = menu_rect(p.anchor, p.labels.len(), self.size);
        if shown >= 1.0 {
            return self.menu_face(ui, p, menu);
        }
        let near = if menu.y >= p.anchor.y { menu.y } else { menu.bottom() };
        let from = Point::new(p.anchor.center().x, near);
        let bounds = menu.inset(-4.0, -8.0);
        let (hits, now) = (&mut Vec::new(), ui.now);
        let input = &mut *ui.input;
        ui.c.layered(bounds, shown, scale_about(from, lerp(MENU_FROM, 1.0, shown)), |canvas| {
            self.menu_face(&mut Ui::new(canvas, input, hits, now), p, menu);
        });
    }

    fn menu_face(&self, ui: &mut Ui, p: &Popup, menu: Rect) {
        let c = self.c();
        ui.c.fill_rrect(menu.offset(0.0, 4.0).inset(-2.0, -2.0), 10.0, Color::rgba(0.0, 0.0, 0.0, 0.18));
        ui.c.fill_rrect(menu, 8.0, c.segment);
        ui.c.stroke_rrect(menu, 8.0, c.border, 1.0);
        for (i, label) in p.labels.iter().enumerate() {
            let r = menu_item(menu, i);
            if i == self.cursor {
                ui.c.fill_rrect(r, BTN_R, c.hover);
            }
            // La elegida, con la raya de énfasis de Fluent.
            if i == p.selected {
                ui.c.fill_rrect(Rect::new(r.x, r.center().y - 8.0, 3.0, 16.0), 1.5, c.selected);
            }
            ui.c.text(
                label,
                Rect::new(r.x + 14.0, r.y, r.w - 20.0, r.h),
                &TextStyle::new(14.0).color(c.text),
            );
        }
    }
}

impl Ctl {
    /// Pliega todas las explicaciones.
    pub fn fold_all(&mut self) {
        self.told.clear();
    }

    /// Despliega la fila `id` (el buscador lleva a algo de dentro).
    pub fn unfold(&mut self, id: WidgetId) {
        self.told.insert(id);
    }

    /// La cabeza de una fila que guarda otras: un clic la abre o la cierra.
    /// Devuelve cuánto se ha desplegado (0 a 1).
    pub fn fold_head(&mut self, ui: &mut Ui, id: WidgetId, r: Rect, title: &str, sub: &str) -> f32 {
        let c = self.c();
        let resp = ui.interact(id, r, CursorKind::Hand);
        let (_, key) = self.focus(r, notchi_core::settings_layout::CARD_R);
        if (resp.clicked || key == Some(CtlKey::Activate)) && !self.told.remove(&id) {
            self.told.insert(id);
            self.unfolded = Some(id);
        }
        let open = self.slide(ui, id, if self.told.contains(&id) { 1.0 } else { 0.0 });
        if resp.hovered {
            ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.hover);
        }
        row(ui, r, None, title, Some(sub), 40.0, c);
        chevron(
            ui,
            Point::new(r.right() - 26.0, r.center().y),
            open,
            if resp.hovered { c.text } else { c.text2 },
        );
        open
    }

    /// Una fila con su interruptor que, encendida, guarda otras debajo: al
    /// encenderla salen solas, y un clic en la fila las abre o las cierra.
    /// Solo una de `all` está abierta. Devuelve cuánto se ha desplegado.
    #[allow(clippy::too_many_arguments)]
    pub fn fold_switch(
        &mut self,
        ui: &mut Ui,
        id: WidgetId,
        all: &[WidgetId],
        r: Rect,
        title: &str,
        sub: Option<&str>,
        on: &mut bool,
    ) -> f32 {
        let c = self.c();
        let mut flip = false;
        if *on {
            let resp = ui.interact(id, r, CursorKind::Hand);
            let (_, key) = self.focus(r, notchi_core::settings_layout::CARD_R);
            flip = resp.clicked || key == Some(CtlKey::Activate);
            if resp.hovered {
                ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.hover);
            }
        }
        let slot = row(ui, r, None, title, sub, 40.0 + 12.0 + SWITCH_LABEL_W, c);
        let mut want = self.told.contains(&id) != flip;
        if let Some(v) = toggle_switch(ui, self, crate::ui::wid_in(id, ".on", 0), slot, *on) {
            *on = v;
            want = v;
        }
        want &= *on;
        if want && !self.told.contains(&id) {
            self.told.retain(|t| !all.contains(t));
            self.told.insert(id);
            self.unfolded = Some(id);
            // La que se cierra más arriba ya se dibujó en este fotograma.
            ui.request_anim();
        } else if !want {
            self.told.remove(&id);
        }
        let open = self.slide(ui, id, if want { 1.0 } else { 0.0 });
        if *on {
            // Detrás del título, como en las demás filas que se despliegan.
            let w = ui.c.measure(title, &TextStyle::new(14.0), r.w).0;
            let y = if sub.is_some() { r.y + 23.0 } else { r.center().y + 1.0 };
            chevron(ui, Point::new(r.x + 18.0 + w + 13.0, y), open, c.text2);
        }
        open
    }

    /// Una fila con su interruptor que guarda otras debajo, encendida o no: un
    /// clic en la fila las abre o las cierra. Devuelve cuánto se ha desplegado.
    pub fn fold_beside(&mut self, ui: &mut Ui, id: WidgetId, r: Rect, icon: Icon, text: (&str, &str), on: &mut bool) -> f32 {
        let icon = Some((icon, self.c().text));
        let (open, slot) = self.fold_with(ui, id, r, icon, text, 40.0 + 12.0 + SWITCH_LABEL_W);
        if let Some(v) = toggle_switch(ui, self, crate::ui::wid_in(id, ".on", 0), slot, *on) {
            *on = v;
        }
        open
    }

    /// Lo mismo, con el control que sea en el hueco de la derecha, de `w`.
    /// Devuelve también ese hueco.
    pub fn fold_with(
        &mut self,
        ui: &mut Ui,
        id: WidgetId,
        r: Rect,
        icon: Option<(Icon, Color)>,
        (title, sub): (&str, &str),
        w: f32,
    ) -> (f32, Rect) {
        let c = self.c();
        let resp = ui.interact(id, r, CursorKind::Hand);
        let (_, key) = self.focus(r, notchi_core::settings_layout::CARD_R);
        if (resp.clicked || key == Some(CtlKey::Activate)) && !self.told.remove(&id) {
            self.told.insert(id);
            self.unfolded = Some(id);
        }
        let open = self.slide(ui, id, if self.told.contains(&id) { 1.0 } else { 0.0 });
        if resp.hovered {
            ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.hover);
        }
        let slot = row(ui, r, icon, title, Some(sub), w, c);
        let left = r.x + 18.0 + if icon.is_some() { ICON_STEP } else { 0.0 };
        let w = ui.c.measure(title, &TextStyle::new(14.0), r.w).0;
        let ink = if resp.hovered { c.text } else { c.text2 };
        chevron(ui, Point::new(left + w + 13.0, r.y + 23.0), open, ink);
        (open, slot)
    }

    pub fn fold_height(&self, id: WidgetId) -> f32 {
        self.folds.get(&id).copied().unwrap_or(0.0)
    }

    /// Apunta lo que mide; `true` si no era lo que se sabía.
    pub fn set_fold_height(&mut self, id: WidgetId, h: f32) -> bool {
        self.folds.insert(id, h) != Some(h)
    }

    /// Las filas `heads` (seguidas, de arriba abajo), con lo que hay que
    /// explicar de cada una ("" si nada): un clic en la fila, o su flecha, lo
    /// despliega debajo. Dibuja las tarjetas y devuelve la cabeza de cada fila
    /// y dónde acaba la última.
    pub fn told(&mut self, ui: &mut Ui, heads: &[Rect], more: &[&'static str], indent: f32) -> (Vec<Rect>, f32) {
        let c = self.c();
        let mut down = 0.0;
        let mut out = Vec::with_capacity(heads.len());
        TOLD.with_borrow_mut(Vec::clear);
        for (i, head) in heads.iter().enumerate() {
            let head = head.offset(0.0, down);
            let text = more.get(i).copied().unwrap_or("");
            out.push(head);
            if text.is_empty() {
                card_box(ui, head, c);
                continue;
            }
            let id = crate::ui::wid_in(wid_n(text, i as u64), "@", self.place);
            let resp = ui.interact(id, head, CursorKind::Hand);
            let (_, key) = self.focus(head, notchi_core::settings_layout::CARD_R);
            if (resp.clicked || key == Some(CtlKey::Activate)) && !self.told.remove(&id) {
                self.told.insert(id);
                self.unfolded = Some(id);
            }
            let open = self.slide(ui, id, if self.told.contains(&id) { 1.0 } else { 0.0 });
            let mut full = head;
            if open > 0.0 {
                let st = TextStyle::new(12.0).color(c.text2).wrap().top();
                let w = head.w - 36.0 - indent;
                let h = ui.c.measure(text, &st, w).1;
                full.h += (h + TOLD_PAD - TOLD_UP) * open;
                card_box(ui, full, c);
                ui.c.clip(full);
                let at = Rect::new(head.x + 18.0 + indent, head.bottom() - TOLD_UP, w, h + 2.0);
                ui.c.with_alpha(open, |c| c.text(text, at, &st));
                ui.c.unclip();
            } else {
                card_box(ui, full, c);
            }
            down += full.h - head.h;
            let lit = resp.hovered;
            TOLD.with_borrow_mut(|t| t.push(Told { at: head, text, open, lit }));
        }
        // Con lo que haya crecido la última.
        let end = heads.last().map_or(0.0, |r| r.bottom()) + down;
        (out, end)
    }
}

/// La flecha de una fila que se despliega: abajo, y arriba si ya lo está.
fn chevron(ui: &mut Ui, at: Point, open: f32, ink: Color) {
    let dy = lerp(2.0, -2.0, open);
    let tip = Point::new(at.x, at.y + dy);
    for dx in [-4.0, 4.0] {
        ui.c.line(Point::new(at.x + dx, at.y - dy), tip, ink, 1.4);
    }
}

/// El hueco de la opción `i` en la lista `menu`.
fn menu_item(menu: Rect, i: usize) -> Rect {
    Rect::new(menu.x + 4.0, menu.y + 4.0 + i as f32 * MENU_ITEM_H, menu.w - 8.0, MENU_ITEM_H)
}

/// Una tarjeta suelta: fondo y borde de 1 dp.
pub fn card_box(ui: &mut Ui, r: Rect, c: &SettingsColors) {
    let radius = notchi_core::settings_layout::CARD_R;
    ui.c.fill_rrect(r, radius, c.card);
    ui.c.stroke_rrect(r.inset(0.5, 0.5), radius - 0.5, c.border, 1.0);
}

/// Lo que se guarda mientras se dibujan filas apagadas.
struct Off {
    mouse: Option<Point>,
    alpha: f32,
    hits: usize,
}

/// Cuánto se ve una fila apagada.
const OFF_ALPHA: f32 = 0.4;

impl Ctl {
    /// De aquí en adelante, filas que sirven o que no: las que dependen de
    /// un interruptor apagado se ven tenues y ni el ratón ni el teclado las
    /// tocan. Quien las apaga las vuelve a encender.
    pub fn enable(&mut self, ui: &mut Ui, on: bool) {
        if !on && self.off.is_none() {
            self.off = Some(Off {
                mouse: ui.input.mouse.take(),
                alpha: ui.c.alpha(),
                hits: ui.hits.len(),
            });
            ui.c.set_alpha(OFF_ALPHA);
        } else if on {
            if let Some(off) = self.off.take() {
                ui.input.mouse = off.mouse;
                ui.c.set_alpha(off.alpha);
                ui.hits.truncate(off.hits);
            }
        }
    }
}

/// Una fila: icono monocromo (opcional; su color ya no se usa, D145),
/// título y una línea de explicación debajo. Devuelve el hueco de la
/// derecha, de `ctl_w` de ancho, donde va su control; el texto ocupa el
/// resto.
pub fn row(ui: &mut Ui, r: Rect, icon: Option<(Icon, Color)>, title: &str, subtitle: Option<&str>, ctl_w: f32, c: &SettingsColors) -> Rect {
    let told = TOLD.with_borrow(|t| t.iter().find(|t| t.at == r).copied());
    match told {
        // Lo que está plegado también se encuentra.
        Some(t) => super::search::note(title, Some(&format!("{} {}", subtitle.unwrap_or(""), t.text)), r),
        None => super::search::note(title, subtitle, r),
    }
    let mut x = r.x + 18.0;
    if let Some((ico, _)) = icon {
        ui.c.icon(ico, Rect::new(x, r.center().y - 9.0, 18.0, 18.0), c.text);
        x += ICON_STEP;
    }
    let right_w = ctl_w.min(r.w * 0.6);
    let text_w = (r.right() - right_w - 36.0 - x).max(40.0);
    let title_st = TextStyle::new(14.0).color(c.text);
    #[cfg(test)]
    super::search::check_room(ui, title, subtitle, text_w);
    match subtitle {
        Some(sub) => {
            ui.c.text(title, Rect::new(x, r.y + 12.0, text_w, 20.0), &title_st);
            ui.c.text(sub, Rect::new(x, r.y + 33.0, text_w, 18.0), &TextStyle::new(12.0).color(c.text2));
        }
        None => ui.c.text(title, Rect::new(x, r.y, text_w, r.h), &title_st),
    }
    if let Some(t) = told {
        let w = ui.c.measure(title, &title_st, text_w).0.min(text_w - 14.0);
        let y = if subtitle.is_some() { r.y + 23.0 } else { r.center().y + 1.0 };
        chevron(ui, Point::new(x + w + 13.0, y), t.open, if t.lit { c.text } else { c.text2 });
    }
    Rect::new(r.right() - right_w - 18.0, r.y, right_w, r.h)
}

/// El interruptor de Fluent (40 × 20), pegado a la derecha de `slot`, con
/// "Activado" o "Desactivado" a su izquierda, como en Rusty Files. Devuelve
/// el valor nuevo al pulsarlo; la bola se desliza y frena al llegar.
pub fn toggle_switch(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, on: bool) -> Option<bool> {
    let label = Rect::new(slot.right() - 40.0 - 12.0 - SWITCH_LABEL_W, slot.y, SWITCH_LABEL_W, slot.h);
    switch(ui, ctl, id, slot, on, Some(label))
}

/// El mismo sin el texto, donde la fila lleva más cosas a la derecha.
pub fn bare_switch(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, on: bool) -> Option<bool> {
    switch(ui, ctl, id, slot, on, None)
}

fn switch(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, on: bool, label: Option<Rect>) -> Option<bool> {
    let c = ctl.c();
    let r = Rect::new(slot.right() - 40.0, slot.center().y - 10.0, 40.0, 20.0);
    // El texto también lo cambia, como en Windows.
    let x = label.map_or(r.x - 6.0, |l| l.x);
    let resp = ui.interact(id, Rect::new(x, r.y - 6.0, r.right() - x, r.h + 12.0), CursorKind::Hand);
    let (_, key) = ctl.focus(r, r.h / 2.0);
    let flipped = resp.clicked || key == Some(CtlKey::Activate);
    let target = if on != flipped { 1.0 } else { 0.0 };
    let t = ctl.slide(ui, id, target);
    let shown_on = on != flipped;
    if let Some(label) = label {
        ui.c.text(
            if shown_on { &ON } else { &OFF },
            label,
            &TextStyle::new(14.0).color(c.text2).right(),
        );
    }
    if t > 0.0 {
        ui.c.fill_rrect(r, r.h / 2.0, c.on.with_alpha(t));
    }
    if t < 1.0 {
        let hover = if resp.hovered { c.hover } else { Color::rgba(0.0, 0.0, 0.0, 0.0) };
        ui.c.fill_rrect(r, r.h / 2.0, hover);
        ui.c.stroke_rrect(r.inset(0.5, 0.5), r.h / 2.0 - 0.5, c.off.with_alpha(1.0 - t), 1.0);
    }
    let d = if resp.hovered { 14.0 } else { 12.0 };
    let kx = r.x + 4.0 + d / 2.0 + t * (r.w - 8.0 - d);
    let knob = Color::lerp(c.off, c.accent_text, t);
    ui.c.fill_circle(Point::new(kx, r.center().y), d / 2.0, knob);
    flipped.then_some(!on)
}

/// Un deslizador de `min` a `max` en pasos de `step` (`range`). Mientras se arrastra
/// enseña el valor bajo el ratón; lo devuelve al soltar (o con las flechas).
pub fn slider(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: f32, range: (f32, f32, f32)) -> Option<f32> {
    slider_live(ui, ctl, id, slot, value, range).done
}

/// Lo que da un deslizador en un fotograma: el valor provisional mientras se
/// arrastra (para la vista en directo del cristal, D133) y el que se entrega
/// al soltar o con las flechas, si cambió.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderOut {
    pub held: Option<f32>,
    pub done: Option<f32>,
}

/// `held`: bajo el ratón pulsado; `released`: donde se soltó; `keyed`: con
/// las flechas. Soltar acaba la vista previa; lo que no cambia `value` no se
/// entrega.
fn drag_outcome(held: Option<f32>, released: Option<f32>, keyed: Option<f32>, value: f32) -> SliderOut {
    SliderOut {
        held: held.filter(|_| released.is_none()),
        done: released.or(keyed).filter(|v| (v - value).abs() > f32::EPSILON),
    }
}

/// Como [`slider`], y además el valor mientras se arrastra.
pub fn slider_live(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: f32, range: (f32, f32, f32)) -> SliderOut {
    let (min, max, step) = range;
    let c = ctl.c();
    let track = Rect::new(slot.x + 12.0, slot.center().y - 2.0, slot.w - 24.0, 4.0);
    let hit = Rect::new(slot.x, slot.center().y - 14.0, slot.w, 28.0);
    let resp = ui.interact(id, hit, CursorKind::Hand);
    let (_, key) = ctl.focus(hit, 14.0);
    let snap = |v: f32| (((v - min) / step).round() * step + min).clamp(min, max);
    let at = |x: f32| snap(min + ((x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0) * (max - min));
    let held = if resp.pressed { ui.input.mouse.map(|m| at(m.x)) } else { None };
    let released = ui.input.released.filter(|(rid, _)| *rid == id).map(|(_, p)| at(p.x));
    let keyed = match key {
        Some(CtlKey::Prev) => Some(snap(value - step)),
        Some(CtlKey::Next) => Some(snap(value + step)),
        _ => None,
    };
    let shown = held.or(released).or(keyed).unwrap_or(value);
    let f = if max > min { (shown - min) / (max - min) } else { 0.0 };
    // El deslizador de Fluent: pista de 4 dp y bola de 20 dp con el centro
    // de énfasis, que crece bajo el puntero.
    ui.c.fill_rrect(track, 2.0, c.off.with_alpha(0.55));
    ui.c.fill_rrect(Rect::new(track.x, track.y, track.w * f, track.h), 2.0, c.selected);
    let knob = Point::new(track.x + track.w * f, track.center().y);
    ui.c.fill_circle(knob, 10.0, c.segment);
    ui.c.stroke_circle(knob, 10.0, c.border, 1.0);
    let inner = if resp.pressed {
        5.0
    } else if resp.hovered {
        7.0
    } else {
        6.0
    };
    ui.c.fill_circle(knob, inner, c.selected);
    if held.is_some() {
        ui.request_anim();
    }
    drag_outcome(held, released, keyed, value)
}

/// Las opciones de una fila. En Rusty Files son una lista desplegable
/// (D145): el antiguo control segmentado de iOS se dibuja como `dropdown`,
/// con el ancho de la opción más larga para que no baile al cambiar.
pub fn segmented(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, labels: &[&str], selected: usize) -> Option<usize> {
    dropdown(ui, ctl, id, slot, labels, selected)
}

/// La lista desplegable de Rusty Files: un botón con el valor elegido y la
/// doble flecha; al pulsarlo abre las opciones encima de todo. Devuelve la
/// opción elegida.
pub fn dropdown(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, labels: &[&str], selected: usize) -> Option<usize> {
    let c = ctl.c();
    let st = TextStyle::new(14.0).color(c.text);
    let label = labels.get(selected).copied().unwrap_or("");
    // Todo el hueco: las listas de una página quedan igual de anchas, digan
    // lo que digan sus opciones.
    let w = slot.w;
    let r = Rect::new(slot.x, slot.center().y - BTN_H / 2.0, w, BTN_H);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, resp.hovered || ctl.open == Some(id), resp.pressed, c);
    ui.c.text(label, Rect::new(r.x + 12.0, r.y, w - 40.0, r.h), &st);
    // La doble flecha (arriba y abajo).
    let (ax, ay) = (r.right() - 16.0, r.center().y);
    for dir in [-1.0f32, 1.0] {
        let tip = Point::new(ax, ay + dir * 6.5);
        let a = Point::new(ax - 3.5, ay + dir * 3.0);
        let b = Point::new(ax + 3.5, ay + dir * 3.0);
        ui.c.line(a, tip, c.text2, 1.4);
        ui.c.line(tip, b, c.text2, 1.4);
    }
    if resp.clicked || key == Some(CtlKey::Activate) {
        ctl.open_menu(ui, id, selected, !resp.clicked);
    }
    let n = labels.len();
    let mut out = match key {
        Some(CtlKey::Prev) if selected > 0 => Some(selected - 1),
        Some(CtlKey::Next) if selected + 1 < n => Some(selected + 1),
        _ => None,
    };
    if ctl.open == Some(id) {
        ctl.popup = Some(Popup {
            id,
            anchor: r,
            labels: labels.iter().map(|s| s.to_string()).collect(),
            selected,
        });
    }
    if let Some((pid, i)) = ctl.picked {
        if pid == id {
            ctl.picked = None;
            if i != selected {
                out = Some(i);
            }
        }
    }
    out
}

/// Un número (`label`, ya escrito con su unidad) y el contador − + de iOS,
/// de `min` a `max` en pasos de `step` (`range`). Mantener pulsado un botón
/// repite. Devuelve el valor nuevo, siempre dentro del rango.
pub fn stepper(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, value: u32, range: (u32, u32, u32), label: &str) -> Option<u32> {
    let c = ctl.c();
    let r = Rect::new(slot.right() - 88.0, slot.center().y - BTN_H / 2.0, 88.0, BTN_H);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, false, false, c);
    let half = r.w / 2.0;
    ui.c.line(
        Point::new(r.x + half, r.y + 6.0),
        Point::new(r.x + half, r.bottom() - 6.0),
        c.border,
        1.0,
    );
    let mut out = match key {
        Some(CtlKey::Prev) => Some(step_value(value, false, range)),
        Some(CtlKey::Next) | Some(CtlKey::Activate) => Some(step_value(value, true, range)),
        _ => None,
    };
    for (i, (icon, up)) in [(Icon::Minus, false), (Icon::Plus, true)].into_iter().enumerate() {
        let br = Rect::new(r.x + i as f32 * half, r.y, half, r.h);
        let bid = wid_n("set.step", id ^ i as u64);
        let resp = ui.interact(bid, br, CursorKind::Hand);
        let next = step_value(value, up, range);
        let can = next != value;
        let now = ui.now;
        let held_here = ctl.hold.filter(|(h, _)| *h == bid);
        let due = held_here.is_some_and(|(_, at)| now >= at);
        let just = resp.pressed && ui.input.just_pressed;
        if can && stepper_fires(just, resp.pressed, resp.clicked, held_here.is_some(), due) {
            out = Some(next);
            if resp.pressed {
                ctl.hold = Some((bid, now + if just { HOLD_DELAY } else { HOLD_EVERY }));
            }
        }
        if resp.pressed && can {
            ui.c.fill_rrect(br.inset(2.0, 2.0), BTN_R, c.hover);
            ui.request_anim();
        } else if resp.hovered && can {
            ui.c.fill_rrect(br.inset(2.0, 2.0), BTN_R, c.hover);
        }
        let color = if can { c.text } else { c.text2.with_alpha(0.35) };
        ui.c.icon(icon, Rect::from_center(br.center(), 14.0, 14.0), color);
    }
    let st = TextStyle::new(14.0).color(c.text2).tabular().right();
    ui.c.text(label, Rect::new(slot.x, slot.y, r.x - slot.x - 12.0, slot.h), &st);
    out.filter(|v| *v != value)
}

/// Una opción con dibujo (las miniaturas de los estilos): se elige con un
/// clic, o con Espacio o Enter si tiene el foco; la elegida lleva el anillo
/// azul. Quien llama dibuja dentro de `r`. Devuelve si se eligió ahora.
pub fn choice_tile(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, r: Rect, selected: bool) -> bool {
    let c = ctl.c();
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, 10.0);
    if selected {
        ui.c.stroke_rrect(r.inset(-3.5, -3.5), 11.0, c.selected, 2.0);
    } else if resp.hovered {
        ui.c.stroke_rrect(r.inset(-3.5, -3.5), 11.0, c.off.with_alpha(0.4), 1.0);
    }
    (resp.clicked || key == Some(CtlKey::Activate)) && !selected
}

/// Lo que se ve sonar un altavoz tras pulsarlo.
const HEARD_S: f64 = 0.9;

/// Un altavoz con el nombre de su sonido debajo. `chosen`: es el que está puesto;
/// `silent`: el de no sonar. Devuelve si se pulsó.
pub fn speaker(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, r: Rect, name: &str, chosen: bool, silent: bool) -> bool {
    let c = ctl.c();
    let resp = ui.interact(id, r, CursorKind::Hand);
    let at = Rect::from_center(Point::new(r.center().x, r.y + 20.0), 40.0, 40.0);
    let (_, key) = ctl.focus(at, 20.0);
    let hit = resp.clicked || key == Some(CtlKey::Activate);
    // Se enciende de golpe y se apaga despacio.
    let lit = ctl.flash(ui, id, hit && !silent, HEARD_S);
    let ring = ui.ease(id, 0.0, if chosen { 1.0 } else { 0.0 }, 0.16);
    let side = if resp.pressed { 38.0 } else { 40.0 };
    let face = Rect::from_center(at.center(), side, side);
    ui.c.fill_rrect(face, side / 2.0, if resp.hovered { c.selected.with_alpha(0.16) } else { c.hover });
    ui.c.fill_rrect(face, side / 2.0, c.selected.with_alpha(lit));
    // El elegido lleva un aro, y se ve de un vistazo.
    ui.c.stroke_rrect(face.inset(-3.0, -3.0), side / 2.0 + 3.0, c.selected.with_alpha(ring), 2.0);
    let ink = Color::lerp(if chosen { c.selected } else { c.text }, c.accent_text, lit);
    let icon = if silent {
        Icon::VolumeMute
    } else if lit > 0.0 || resp.hovered || chosen {
        Icon::Volume
    } else {
        Icon::VolumeLow
    };
    ui.c.icon(icon, Rect::from_center(at.center(), 18.0, 18.0), ink);
    let weight = if chosen { Weight::Semibold } else { Weight::Regular };
    let st = TextStyle::new(12.0).weight(weight).color(c.text).center();
    ui.c.text(name, Rect::new(r.x, at.bottom() + 7.0, r.w, 18.0), &st);
    hit
}

/// Un botón de Fluent (fondo, borde y 4 dp de radio), como los de Rusty
/// Files ("Abrir", "Restablecer").
pub fn link_button(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, label: &str) -> bool {
    let c = ctl.c();
    let st = TextStyle::new(14.0).color(c.text);
    let tw = ui.c.measure(label, &st, slot.w).0;
    let w = (tw + 24.0).max(80.0).min(slot.w);
    let r = Rect::new(slot.right() - w, slot.center().y - BTN_H / 2.0, w, BTN_H);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, resp.hovered, resp.pressed, c);
    ui.c.text(label, r, &st.center());
    resp.clicked || key == Some(CtlKey::Activate)
}

/// Una fila que se pulsa entera: su icono delante y detrás `end`, que dice si
/// abre algo fuera o sigue aquí.
#[allow(clippy::too_many_arguments)]
pub fn link_row(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, r: Rect, icon: Icon, title: &str, sub: Option<&str>, end: Icon) -> bool {
    use notchi_core::settings_layout::CARD_R;
    let c = ctl.c();
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, CARD_R);
    if resp.hovered {
        ui.c.fill_rrect(r, CARD_R, c.hover);
    }
    let slot = row(ui, r, Some((icon, c.text)), title, sub, 16.0, c);
    let at = Rect::new(slot.x, slot.center().y - 8.0, 16.0, 16.0);
    ui.c.icon(end, at, if resp.hovered { c.text } else { c.text2 });
    resp.clicked || key == Some(CtlKey::Activate)
}

/// Un botón que lleva más abajo o a otra página, con su flecha, pegado a la
/// derecha de `slot`.
pub fn go_button(ui: &mut Ui, ctl: &mut Ctl, id: WidgetId, slot: Rect, label: &str) -> bool {
    let c = ctl.c();
    let st = TextStyle::new(13.0).color(c.text);
    let w = (ui.c.measure(label, &st, slot.w).0 + 36.0).min(slot.w);
    let r = Rect::new(slot.right() - w, slot.center().y - BTN_H / 2.0, w, BTN_H);
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, BTN_R);
    button_face(ui, r, resp.hovered, resp.pressed, c);
    ui.c.text(label, Rect::new(r.x + 12.0, r.y, w - 32.0, r.h), &st);
    let arrow = Rect::new(r.right() - 19.0, r.center().y - 5.5, 11.0, 11.0);
    ui.c.icon(Icon::ChevronRight, arrow, if resp.hovered { c.text } else { c.text2 });
    resp.clicked || key == Some(CtlKey::Activate)
}

/// La cara de un botón de Fluent: fondo, un poco más claro bajo el puntero,
/// y borde de 1 dp.
fn button_face(ui: &mut Ui, r: Rect, hovered: bool, pressed: bool, c: &SettingsColors) {
    ui.c.fill_rrect(r, BTN_R, c.hover);
    if hovered || pressed {
        ui.c.fill_rrect(r, BTN_R, c.hover);
    }
    ui.c.stroke_rrect(r.inset(0.5, 0.5), BTN_R - 0.5, c.border, 1.0);
}

/// Un valor de solo lectura a la derecha de la fila (la versión).
pub fn value_text(ui: &mut Ui, slot: Rect, text: &str, c: &SettingsColors) {
    ui.c.text(text, slot, &TextStyle::new(14.0).color(c.text2).right());
}

/// Si un botón del contador cuenta en este fotograma: al pulsarlo, al
/// repetir mientras se mantiene, o al soltar un toque tan rápido (touchpad)
/// que el fotograma de la pulsación no llegó a verlo.
fn stepper_fires(just_pressed: bool, pressed: bool, clicked: bool, fired_on_press: bool, repeat_due: bool) -> bool {
    if pressed {
        just_pressed || repeat_due
    } else {
        clicked && !fired_on_press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un clic en cualquiera de los de una página suma un paso: los de encima,
    /// que se dibujan antes, no hacen que cuente otra vez al soltar.
    #[test]
    fn a_click_is_one_step_wherever_it_is_on_the_page() {
        use windows::Win32::Foundation::{HWND, RECT};
        let mut gfx = crate::gfx::Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(400, 200).unwrap();
        for which in 0..3 {
            let (mut ctl, mut input, mut hits) = (Ctl::default(), crate::ui::Input::default(), Vec::new());
            let mut values = [5u32; 3];
            let slot = |i: usize| Rect::new(100.0, 10.0 + 50.0 * i as f32, 280.0, 40.0);
            let plus = Point::new(slot(which).right() - 20.0, slot(which).center().y);
            // Quieto, pulsado dos fotogramas, soltado, y quieto.
            for (i, down) in [false, true, true, false, false].into_iter().enumerate() {
                let was = input.down;
                input.mouse = Some(plus);
                input.down = down;
                let under = hits.iter().rev().find(|h: &&crate::ui::Hit| h.rect.contains(plus)).map(|h| h.id);
                if down && !was {
                    (input.just_pressed, input.pressed_id) = (true, under);
                } else if was && !down {
                    input.clicked = input.pressed_id.take().map(|id| (id, crate::ui::MouseButton::Left));
                }
                hits.clear();
                let now = 1.0 + 0.03 * i as f64;
                let mut canvas = gfx.begin(RECT::default()).unwrap();
                let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, now);
                ctl.begin(&notchi_core::settings_theme::LIGHT, now, (400.0, 200.0));
                for (n, v) in values.iter_mut().enumerate() {
                    if let Some(to) = stepper(&mut ui, &mut ctl, wid_n("test.step", n as u64), slot(n), *v, (1, 60, 1), "") {
                        *v = to;
                    }
                }
                ctl.finish(&mut ui);
                drop(canvas);
                gfx.end().unwrap();
                input.end_frame();
            }
            let mut want = [5; 3];
            want[which] = 6;
            assert_eq!(values, want, "el {which}");
        }
    }

    #[test]
    fn a_quick_tap_still_counts_once() {
        // Pulsación vista: cuenta al pulsar, no otra vez al soltar.
        assert!(stepper_fires(true, true, false, false, false));
        assert!(!stepper_fires(false, false, true, true, false));
        // Toque de touchpad: el botón subió antes del fotograma; queda el clic.
        assert!(stepper_fires(false, false, true, false, false));
        // Mantenido: solo cuando toca repetir.
        assert!(!stepper_fires(false, true, false, true, false));
        assert!(stepper_fires(false, true, false, true, true));
    }

    /// Las flechas señalan sin salirse, y Enter entrega la señalada a su
    /// control y cierra la lista.
    #[test]
    fn a_list_is_used_with_the_keyboard() {
        let mut ctl = Ctl {
            open: Some(7),
            cursor: 1,
            options: 3,
            ..Ctl::default()
        };
        ctl.menu_move(ListMove::Down);
        ctl.menu_move(ListMove::Down);
        assert_eq!(ctl.cursor, 2);
        ctl.menu_pick();
        assert_eq!(ctl.picked, Some((7, 2)));
        assert!(!ctl.menu_open());
        // Cerrada, Enter ya no es suyo.
        ctl.picked = None;
        ctl.menu_pick();
        assert_eq!(ctl.picked, None);
    }

    #[test]
    fn a_list_opens_below_its_button_or_above_if_it_does_not_fit() {
        let size = (800.0, 600.0);
        let high = menu_rect(Rect::new(600.0, 100.0, 120.0, 32.0), 4, size);
        assert_eq!(high.y, 136.0);
        assert_eq!(high.right(), 720.0, "alineada con el borde derecho del botón");
        let low = menu_rect(Rect::new(600.0, 540.0, 120.0, 32.0), 4, size);
        assert_eq!(low.bottom(), 536.0);
    }

    #[test]
    fn slider_reports_while_held() {
        let out = drag_outcome(Some(0.5), None, None, 1.0);
        assert_eq!(out.held, Some(0.5));
        assert_eq!(out.done, None);
    }

    #[test]
    fn preview_ends_when_the_drag_ends() {
        // Al soltar: el valor se entrega y la vista previa se acaba.
        let out = drag_outcome(Some(0.7), Some(0.7), None, 1.0);
        assert_eq!(out.held, None);
        assert_eq!(out.done, Some(0.7));
        // Soltado donde estaba: ni se entrega ni queda vista previa.
        let out = drag_outcome(None, Some(1.0), None, 1.0);
        assert_eq!((out.held, out.done), (None, None));
        // Con las flechas: se entrega sin vista previa.
        let out = drag_outcome(None, None, Some(1.05), 1.0);
        assert_eq!((out.held, out.done), (None, Some(1.05)));
    }
}
