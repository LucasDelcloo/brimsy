//! Página Portapapeles (spec `2026-12-21-rustyfiles-portapapeles-design.md`,
//! 3; D142): lo último que se copió, los textos en una lista y las imágenes en
//! una tira de tarjetas, con dos botones arriba para ir de una a otra. Un clic
//! lo vuelve a copiar (y elige la imagen; dos la abren); la chincheta lo fija (y lo pone primero); la ✕ lo quita;
//! Vaciar (armado 3 s, como en el Shelf) quita lo no fijado. Las imágenes
//! además se eligen de varias en varias y se sacan arrastrando, y de una se
//! puede copiar el texto que se lee en ella. Los textos se buscan (`Finder`).

use crate::commands::{ClipCmd, Command};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::image_text::{self, Reading};
use crate::rows::{even, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, FieldLook, KeyInput, PillStyle, Ui, WidgetId};
use notchi_core::clip_search::{ClipSearch, MAX_QUERY};
use notchi_core::cliphist::{age_label, Clip, ClipHistory, ClipImage};
use notchi_core::fade::Glide;
use notchi_core::geom::{lerp, palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::row_scroll::RowScroll;
use notchi_core::shelf::Selection;
use notchi_core::shelf_layout::{card_rect, max_scroll, pitch, stop, STRIP};
use notchi_core::shuffle::Shuffle;
use notchi_core::textedit::TextEdit;

// Textos de la interfaz.
const EMPTY: Text = Text::new("Todavía no se ha copiado nada", "Nothing copied yet");
const ONE: Text = Text::new("1 copiado", "1 copied");
const MANY: Text = Text::new("copiados", "copied");
const COPIED: Text = Text::new("Copiado", "Copied");
const CLEAR: Text = Text::new("Borrar todo", "Clear all");
const SURE: Text = Text::new("¿Seguro?", "Sure?");
const TEXTS: Text = Text::new("Texto", "Text");
const IMAGES: Text = Text::new("Imágenes", "Images");
const NO_IMAGES: Text = Text::new(
    "Las capturas y las imágenes copiadas salen aquí",
    "Screenshots and copied images appear here",
);
const SELECTED: Text = Text::new("elegidos", "selected");
const SELECTED_ONE: Text = Text::new("elegido", "selected");
const OPEN: Text = Text::new("Abrir", "Open");
const REMOVE: Text = Text::new("Quitar", "Remove");
const FIND: Text = Text::new("Buscar", "Search");
const FIND_HINT: Text = Text::new("Buscar en lo copiado", "Search what you copied");
const NOT_FOUND: Text = Text::new("Nada encontrado", "Nothing found");

/// La fila de arriba y la lista, relativas al cuerpo (las del Shelf).
const TOP_ROW: Rect = Rect::new(40.0, 36.0, 340.0, 18.0);
const LIST: Rect = Rect::new(40.0, 58.0, 340.0, 66.0);
const ROW_H: f32 = 22.0;
const AGE_W: f32 = 40.0;
const BTN: f32 = 18.0;
const ICON: f32 = 11.0;
const EMPTY_ICON: f32 = 18.0;
const TEXT_SIZE: f32 = 11.5;
const AGE_SIZE: f32 = 9.5;
const PILL_H: f32 = 20.0;
/// Lo que ocupa a la izquierda lo que dice la fila de arriba.
const SAY_W: f32 = 104.0;
/// Cuánto dura Vaciar armado y cuánto se ve "Copiado".
const CLEAR_ARM_S: f64 = 3.0;
const COPIED_S: f64 = 1.5;

/// Los dos botones del centro.
const TAB_H: f32 = 20.0;
const TAB_PAD: f32 = 10.0;
const TAB_SIZE: f32 = 10.5;
const TAB_S: f64 = 0.2;
/// Lo que se corre el contenido al cambiar de uno a otro.
const TAB_SHIFT: f32 = 14.0;
/// La imagen llena el ancho de su tarjeta (las del Shelf), menos este borde.
pub const PIC_IN: f32 = 4.0;
pub const PIC_H: f32 = 47.0;
const CARD_R: f32 = 10.0;
pub const PIC_R: f32 = 7.0;
const SELECT_S: f64 = 0.14;
/// Lo que ocupa una imagen en la tarjeta más ancha: su miniatura cubre tanto.
pub const PIC_MAX: f32 = 74.0;
const MARK: f32 = 14.0;
/// Lo que hay que mover una tarjeta pulsada para sacarla (como en el Shelf).
const DRAG_START: f32 = 4.0;

/// El azul de la página (el de su interruptor en Ajustes).
pub const ACCENT: Color = Color::hex(0x0A84FF);

/// El texto entero de una fila cortada, debajo de la lista: el notch se alarga
/// lo que haga falta y las filas no se mueven de debajo del puntero.
const FULL_GAP: f32 = 5.0;
const FULL_PAD: (f32, f32) = (10.0, 7.0);
const FULL_SIZE: f32 = 11.0;
const FULL_SPACING: f32 = 1.35;
/// Como mucho estas líneas a la vez; el resto, con la rueda sobre el texto.
const FULL_LINES: f32 = 10.0;
/// Lo que espera el puntero quieto en una fila para enseñarlo, y lo que tarda
/// en cambiar de una a otra o en recogerse: por el camino se pasa por otras.
const FULL_AFTER_S: f64 = 0.45;
const FULL_NEXT_S: f64 = 0.3;
const FULL_FADE_S: f64 = 0.16;

/// Lo que tarda el buscador en salir de su botón hasta llenar la fila, y en
/// volver a él.
const FIND_OPEN_S: f64 = 0.2;
const FIND_CLOSE_S: f64 = 0.15;
/// Dónde empieza lo escrito, tras la lupa, y lo que dice a la derecha.
const FIND_TEXT_X: f32 = 14.0;
const FIND_SAY_W: f32 = 64.0;
/// Cuánto se ve en qué quedó copiar el texto de una imagen.
const READ_S: f64 = 3.0;

/// Dónde está el puntero, para el texto entero.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// Sobre una fila cortada.
    Cut(u64),
    /// Sobre el propio texto entero: se queda.
    Full,
    Away,
}

/// El texto entero a la vista.
#[derive(Debug, Default)]
struct Reader {
    /// El de esta entrada.
    open: Option<u64>,
    /// El último que se vio: se funde mientras se recoge.
    last: Option<u64>,
    /// Hacia dónde va, y desde cuándo.
    next: Option<(Option<u64>, f64)>,
    /// Lo que alarga el notch.
    tall: f32,
    scroll: RowScroll,
}

impl Reader {
    /// El puntero está en `at` en `now`. Devuelve si espera a que pase el rato.
    fn step(&mut self, at: At, now: f64) -> bool {
        let to = match at {
            At::Cut(id) => Some(id),
            At::Full => self.open,
            At::Away => None,
        };
        if to == self.open {
            self.next = None;
            return false;
        }
        let since = match self.next {
            Some((n, since)) if n == to => since,
            _ => now,
        };
        let wait = if self.open.is_some() { FULL_NEXT_S } else { FULL_AFTER_S };
        if now - since < wait {
            self.next = Some((to, since));
            return true;
        }
        self.next = None;
        self.open = to;
        self.last = to.or(self.last);
        if to.is_some() {
            self.scroll = RowScroll::default();
        }
        false
    }
}

/// El buscador de los textos: un campo que sale de su botón.
#[derive(Debug, Default)]
struct Finder {
    open: bool,
    text: String,
    /// De su botón (0) a toda la fila (1).
    grow: Glide,
    search: ClipSearch,
}

impl Finder {
    fn close(&mut self) {
        self.open = false;
        self.text.clear();
        self.search = ClipSearch::default();
    }

    /// Hay algo escrito que buscar.
    fn asks(&self) -> bool {
        self.open && !self.text.trim().is_empty()
    }
}

/// El campo del buscador.
fn field() -> WidgetId {
    wid("clip.find.field")
}

/// Quien tiene el teclado con el buscador aún cerrado: la primera letra lo abre.
pub fn keys() -> WidgetId {
    wid("clip.keys")
}

/// Si `id` tiene el teclado para buscar aquí.
pub fn is_finding(id: WidgetId) -> bool {
    id == keys() || id == field()
}

/// Si en la página que se abre hay textos en los que buscar.
pub fn can_find(st: &AppState) -> bool {
    !st.ui.clipboard.images && !st.clips.items.is_empty()
}

/// Lo que se escribió con el buscador cerrado. Los espacios sueltos no lo abren.
fn typed(keys: &[KeyInput]) -> Option<String> {
    let mut edit = TextEdit::new("", MAX_QUERY);
    for k in keys {
        match k {
            KeyInput::Char(c) => edit.insert(c.encode_utf8(&mut [0; 4])),
            KeyInput::Backspace => edit.backspace(),
            _ => false,
        };
    }
    Some(edit.text()).filter(|t| !t.trim().is_empty())
}

/// Copiar el texto de una imagen: de cuál, en qué quedó y hasta cuándo se dice.
#[derive(Clone, Copy, Debug)]
struct Read {
    id: u64,
    state: Reading,
    until: f64,
}

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct ClipUi {
    rows: SoftRows,
    /// Se ven las imágenes, no los textos.
    pub images: bool,
    /// El resalte, de un botón al otro. Aquí, y no en la ventana, para que la
    /// página que se va siga enseñando lo que enseñaba.
    tab: Glide,
    scroll: RowScroll,
    shuffle: Shuffle,
    pub selection: Selection,
    /// Hasta cuándo un clic en Vaciar vacía (0: no está armado).
    pub clear_armed_until: f64,
    /// Hasta cuándo la fila de arriba dice "Copiado".
    pub copied_until: f64,
    reader: Reader,
    find: Finder,
    read: Option<Read>,
}

impl ClipUi {
    /// Lo que la página pide de más a lo alto.
    pub fn extra(&self) -> f32 {
        match self.reader.open {
            Some(_) if !self.images => self.reader.tall,
            _ => 0.0,
        }
    }

    /// La primera imagen sin elegir, si se ve entera.
    pub fn free_card(&self, clips: &ClipHistory, body: Rect) -> Option<Rect> {
        let i = clips.ordered_images().position(|c| !self.selection.contains(c.id))?;
        let card = card_rect(body, i, clips.images.len(), self.scroll.at());
        let left = body.x + STRIP.x;
        (card.x >= left - 1.0 && card.right() <= left + STRIP.w + 1.0).then_some(card)
    }

    /// Recoge el texto entero (al abrir el notch o cambiar de página).
    pub fn fold(&mut self) {
        self.reader = Reader::default();
    }

    /// La página se abre de nuevo: sin búsqueda ni texto entero.
    pub fn start_over(&mut self) {
        self.fold();
        if self.find.open {
            self.rows.reset();
        }
        self.find = Finder::default();
    }

    #[cfg(test)]
    pub fn open_find(&mut self) {
        self.find.open = true;
    }

    pub fn read_started(&mut self, id: u64) {
        self.read = Some(Read {
            id,
            state: Reading::Busy,
            until: f64::MAX,
        });
    }

    /// Si se espera el texto de la imagen `id`.
    pub fn is_reading(&self, id: u64) -> bool {
        self.read.as_ref().is_some_and(|r| r.id == id && r.state == Reading::Busy)
    }

    /// Ya no se quiere el texto de la imagen `id`: ni se copia ni se dice nada.
    pub fn read_dropped(&mut self, id: u64) {
        if self.is_reading(id) {
            self.read = None;
        }
    }

    /// Lo que se leyó en la imagen `id`. Si entretanto se pidió otra, no se dice.
    pub fn read_done(&mut self, id: u64, state: Reading, now: f64) {
        if let Some(r) = self.read.as_mut().filter(|r| r.id == id) {
            (r.state, r.until) = (state, now + READ_S);
        }
    }
}

/// Lo que dice la fila de arriba sin nada más que contar.
fn count_label(n: usize) -> String {
    if n == 1 {
        ONE.to_string()
    } else {
        format!("{n} {MANY}")
    }
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    // Sin imágenes que guardar ni guardadas, la página es la de los textos.
    let both = st.settings.clip_images || !st.clips.images.is_empty();
    st.ui.clipboard.images &= both;
    let now = ui.now;
    let cu = &mut st.ui.clipboard;
    if cu.clear_armed_until != 0.0 && now > cu.clear_armed_until {
        cu.clear_armed_until = 0.0;
    }
    if cu.read.is_some_and(|r| now > r.until) {
        cu.read = None;
    }
    let (goal, secs) = if cu.find.open { (1.0, FIND_OPEN_S) } else { (0.0, FIND_CLOSE_S) };
    let wide = ui.glide(&mut cu.find.grow, goal, secs);
    // El buscador ocupa la fila entera: los dos botones le dejan sitio.
    let t = match both && wide < 1.0 {
        true => faded(ui, left_of_row(wide), |ui| {
            tabs(ui, cu, Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h))
        }),
        false => 0.0,
    };
    // Lo que entra viene del lado de su botón. Después de ellos: un clic ya
    // cambió de lista.
    let to = if cu.images { 1.0 } else { 0.0 };
    let here = 1.0 - (t - to).abs();
    let (outer, alpha) = (ui.c.save_transform(), ui.c.alpha());
    ui.c.translate((to * 2.0 - 1.0) * TAB_SHIFT * (1.0 - here), 0.0);
    ui.c.set_alpha(alpha * here);
    if st.ui.clipboard.images {
        draw_images(ui, st, body);
    } else {
        draw_texts(ui, st, body, wide);
    }
    ui.c.set_alpha(alpha);
    ui.c.restore_transform(outer);
    // Lo que se dice un momento se quita solo, también sin mover el puntero.
    let c = &st.ui.clipboard;
    if now < c.copied_until || c.clear_armed_until > 0.0 || c.read.as_ref().is_some_and(|r| r.state != Reading::Busy) {
        ui.request_live_fps(4.0);
    }
}

/// Dibuja `f` con esa opacidad, sobre la que ya hubiera.
fn faded<R>(ui: &mut Ui, by: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    let alpha = ui.c.alpha();
    ui.c.set_alpha(alpha * by);
    let out = f(ui);
    ui.c.set_alpha(alpha);
    out
}

/// Los dos botones, en el centro de la fila de arriba. Devuelve dónde está el
/// resalte, de 0 (textos) a 1 (imágenes).
fn tabs(ui: &mut Ui, cu: &mut ClipUi, row: Rect) -> f32 {
    let style = TextStyle::new(TAB_SIZE).weight(Weight::Semibold).center();
    let w = [&TEXTS, &IMAGES].map(|l| ui.c.measure(l, &style, 200.0).0.ceil() + 2.0 * TAB_PAD);
    let all = Rect::from_center(row.center(), w[0] + w[1], TAB_H);
    let spots = [Rect::new(all.x, all.y, w[0], TAB_H), Rect::new(all.x + w[0], all.y, w[1], TAB_H)];
    let mut hot = [false; 2];
    for (i, r) in spots.into_iter().enumerate() {
        let resp = ui.button(wid_n("clip.tab", i as u64), r);
        hot[i] = resp.hovered;
        if resp.clicked && cu.images != (i == 1) {
            cu.images = i == 1;
            cu.clear_armed_until = 0.0;
            cu.selection.exit();
            cu.fold();
        }
    }
    // El resalte va de uno a otro.
    let t = ui.glide(&mut cu.tab, if cu.images { 1.0 } else { 0.0 }, TAB_S);
    ui.c.fill_rrect(all, TAB_H / 2.0, palette::SURFACE);
    let thumb = Rect::new(lerp(spots[0].x, spots[1].x, t), all.y, lerp(w[0], w[1], t), TAB_H);
    ui.c.fill_rrect(thumb.inset(1.5, 1.5), TAB_H / 2.0 - 1.5, palette::SURFACE_PRESSED);
    for (i, label) in [&TEXTS, &IMAGES].into_iter().enumerate() {
        let on = if i == 0 { 1.0 - t } else { t };
        let lit = if hot[i] { 1.0 } else { on };
        ui.c.text(label, spots[i], &style.color(Color::lerp(palette::TEXT_DIM, palette::TEXT, lit)));
    }
    t
}

/// El icono y la frase de una lista sin nada.
fn empty(ui: &mut Ui, body: Rect, line: &str) {
    let (row, list) = (TOP_ROW, LIST);
    let content = Rect::new(body.x + list.x, body.y + row.bottom(), list.w, list.bottom() - row.bottom());
    let c = content.center();
    let icon = Rect::new(c.x - EMPTY_ICON / 2.0, c.y - EMPTY_ICON, EMPTY_ICON, EMPTY_ICON);
    ui.c.icon(Icon::Clipboard, icon, palette::TEXT_FAINT);
    let text = Rect::new(content.x, icon.bottom() + 4.0, content.w, 16.0);
    ui.c.text(line, text, &TextStyle::new(TEXT_SIZE).color(palette::TEXT_DIM).center());
}

/// Un botón de solo icono de la fila de arriba, con su rótulo. Los pone de
/// derecha a izquierda desde `right`.
fn tool(ui: &mut Ui, id: &str, right: &mut f32, row: Rect, icon: Icon, label: &Text) -> bool {
    let r = Rect::new(*right - PILL_H, row.center().y - PILL_H / 2.0, PILL_H, PILL_H);
    *right = r.x - 2.0;
    let clicked = ui.icon_button(wid(id), r, icon, palette::TEXT_DIM, 13.0).clicked;
    crate::tips::tip(ui, wid(id), r, || label.to_string());
    clicked
}

/// El botón de copiar el texto de una imagen. En qué quedó lo dice él mismo, sin
/// esperar a que el puntero se pare. `true` si se pulsó.
fn read_tool(ui: &mut Ui, right: &mut f32, row: Rect, read: Option<Read>) -> bool {
    let r = Rect::new(*right - PILL_H, row.center().y - PILL_H / 2.0, PILL_H, PILL_H);
    *right = r.x - 2.0;
    let id = wid("clip.sel.read");
    let (icon, color) = image_text::face(read.map(|r| r.state), palette::TEXT_DIM);
    let clicked = ui.icon_button(id, r, icon, color, 13.0).clicked;
    let Some(read) = read else {
        crate::tips::tip(ui, id, r, || image_text::label().to_string());
        return clicked;
    };
    crate::tips::say(ui, r, read.state.words());
    if read.state == Reading::Busy {
        return false;
    }
    // Se quita a su hora sin que nada más se mueva.
    ui.request_live_fps(4.0);
    clicked
}

/// Vaciar: la papelera y, armada, "¿Seguro?". `true` si hay que vaciar.
fn clear_button(ui: &mut Ui, armed_until: &mut f64, right: &mut f32, row: Rect) -> bool {
    if *armed_until <= 0.0 {
        if tool(ui, "clip.clear", right, row, Icon::Trash, &CLEAR) {
            *armed_until = ui.now + CLEAR_ARM_S;
        }
        return false;
    }
    let w = ui.pill_width(&SURE, false, true);
    let r = Rect::new(*right - w, row.center().y - PILL_H / 2.0, w, PILL_H);
    *right = r.x - 2.0;
    let sure = ui
        .pill(wid("clip.sure"), r, &SURE, None, PillStyle::UtilityAccent(palette::RED))
        .clicked;
    if sure {
        *armed_until = 0.0;
    }
    sure
}

/// La fila de arriba a la izquierda, hasta los botones del centro.
fn say(ui: &mut Ui, row: Rect, text: &str, color: Color) {
    ui.c.text(text, Rect::new(row.x, row.y, SAY_W, row.h), &TextStyle::new(TEXT_SIZE).color(color));
}

/// La medida y cuándo se copió: "1920 × 1080 · 5 min".
fn image_label(c: &ClipImage, wall: i64) -> String {
    format!("{} × {} · {}", c.w, c.h, age_label(wall, c.at))
}

/// Los botones de la imagen elegida: copiar su texto, abrirla y quitarla.
pub fn tools_rect(body: Rect) -> Rect {
    let row = Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h);
    let w = 3.0 * PILL_H + 2.0 * 2.0;
    Rect::new(row.right() - w, row.center().y - PILL_H / 2.0, w, PILL_H)
}

fn draw_images(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let (now, wall) = (ui.now, st.wall as i64);
    let row = Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h);
    let strip = Rect::new(body.x + STRIP.x, body.y + STRIP.y, STRIP.w, STRIP.h);
    let cu = &mut st.ui.clipboard;
    let order: Vec<u64> = st.clips.ordered_images().map(|c| c.id).collect();
    cu.selection.retain(&order);
    if order.is_empty() {
        cu.selection.exit();
        cu.shuffle = Shuffle::default();
        return empty(ui, body, &NO_IMAGES);
    }
    let mut cmds = Vec::new();

    // Un clic al lado de las tarjetas (o en lo que dice la fila) las suelta.
    let label = Rect::new(row.x, row.y, SAY_W, row.h);
    for (i, r) in [strip, label].into_iter().enumerate() {
        if ui.interact(wid_n("clip.empty", i as u64), r, CursorKind::Arrow).clicked {
            cu.selection.exit();
        }
    }

    let pitch = pitch(order.len());
    let edges = even(order.len(), pitch);
    let max = max_scroll(order.len());
    if max > 0.0 {
        let w = ui.wheel_in(strip);
        if w != 0.0 {
            cu.scroll.wheel_to_stops(w, pitch, max, now, |x| stop(x, order.len()));
        }
    }
    let calm = ui.input.calm;
    let gliding = cu.scroll.step(max, now, calm, |x| stop(x, order.len()));
    cu.shuffle.place(&order, &edges, now);
    if gliding || (!calm && cu.shuffle.moving(now)) {
        ui.request_anim();
    }
    let s = ui.c.scale();
    let scroll = (cu.scroll.at() * s).round() / s;

    let mut over = None;
    let mut want = Vec::new();
    ui.c.clip(strip);
    for (i, c) in st.clips.ordered_images().enumerate() {
        let (dx, fresh) = if calm { (0.0, 1.0) } else { cu.shuffle.at(i, now) };
        let card = card_rect(body, i, order.len(), scroll).offset(dx, 0.0);
        let left = card.x.max(strip.x);
        let seen = Rect::new(left, card.y, (card.right().min(strip.right()) - left).max(0.0), card.h);
        if seen.w < 0.5 {
            continue;
        }
        let id = c.id;
        let pic = Rect::new(card.x + PIC_IN, card.y + PIC_IN, card.w - 2.0 * PIC_IN, PIC_H);
        // Las marcas de las esquinas, fijar y quitar: sobre ellas el puntero
        // sigue estando en la tarjeta.
        let mark = |x: f32| Rect::from_center(Point::new(x, pic.y + 9.0), MARK, MARK);
        let (pin_r, close_r) = (mark(pic.x + 9.0), mark(pic.right() - 9.0));
        let on_mark = ui.hovered(pin_r) || ui.hovered(close_r);
        let path = crate::services::clip_images::path_of(&c.name).to_string_lossy().into_owned();
        let thumb = st.shelf_thumbs.get(&path);
        if thumb.is_none() {
            want.push(c.name.clone());
        }
        let chosen = cu.selection.contains(id);
        let to = if chosen { 1.0 } else { 0.0 };
        let chosen_t = ui.ease(wid_n("clip.card.mark", id), 0.0, to, SELECT_S);
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * fresh);
        let card_id = wid_n("clip.card", id);
        let resp = ui.tile_in(card_id, seen, card, CARD_R, palette::SURFACE, |ui, _| {
            if chosen_t > 0.0 {
                ui.c.fill_rrect(card, CARD_R, ACCENT.with_alpha(0.28 * chosen_t));
            }
            ui.c.fill_rrect(pic, PIC_R, Color::white(0.06));
            if let Some(Some(img)) = thumb {
                ui.c.image(img, pic, PIC_R);
            }
            // Una captura negra no se pierde en el notch.
            ui.c.stroke_rrect(pic, PIC_R, Color::white(0.12), 1.0);
            if chosen_t > 0.0 {
                let edge = card.inset(0.75, 0.75);
                ui.c.stroke_rrect(edge, CARD_R - 0.75, ACCENT.with_alpha(chosen_t), 1.5);
            }
            let age = Rect::new(card.x, pic.bottom() + 1.0, card.w, 13.0);
            let style = TextStyle::new(AGE_SIZE).color(palette::TEXT_DIM).center();
            ui.c.text(&age_label(wall, c.at), age, &style);
        });
        let hovered = resp.hovered || on_mark && seen.contains(ui.input.mouse.unwrap_or(Point::new(-1.0, -1.0)));

        if c.pinned || hovered {
            let b = ui.button(wid_n("clip.card.pin", id), pin_r);
            let (icon, fill) = if c.pinned {
                (Icon::PinFill, ACCENT)
            } else {
                (Icon::Pin, disc_fill(b.hovered))
            };
            disc(ui, pin_r, fill, icon, palette::TEXT);
            if b.clicked {
                cmds.push(ClipCmd::PinImage(id, !c.pinned));
            }
        }
        if hovered {
            let b = ui.button(wid_n("clip.card.close", id), close_r);
            disc(ui, close_r, disc_fill(b.hovered), Icon::Close, palette::TEXT);
            if b.clicked {
                cmds.push(ClipCmd::RemoveImages(vec![id]));
            }
        }
        ui.c.set_alpha(alpha);
        if hovered {
            over = Some(image_label(c, wall));
        }
        if resp.drag.is_some_and(|(dx, dy)| dx * dx + dy * dy >= DRAG_START * DRAG_START) {
            let ids = match chosen {
                true => order.iter().copied().filter(|i| cu.selection.contains(*i)).collect(),
                false => vec![id],
            };
            cmds.push(ClipCmd::DragImages(ids));
        } else {
            let (ctrl, shift) = (ui.input.ctrl, ui.input.shift);
            if resp.clicked {
                // Lo elegido se copia ya: es a lo que se viene aquí.
                cu.selection.click(id, ctrl, shift, &order);
                let ids = chosen_in(&cu.selection, &order);
                if !ids.is_empty() {
                    cmds.push(ClipCmd::CopyImages(ids));
                    cu.copied_until = now + COPIED_S;
                }
            }
            if ui.input.doubled == Some(card_id) && !ctrl && !shift {
                cmds.push(ClipCmd::OpenImage(id));
            }
        }
    }
    ui.c.unclip();
    if !want.is_empty() {
        cmds.push(ClipCmd::WantThumbs(want));
    }

    // La fila de arriba.
    let mut right = row.right();
    let ids = chosen_in(&cu.selection, &order);
    if !ids.is_empty() {
        if tool(ui, "clip.sel.remove", &mut right, row, Icon::Trash, &REMOVE) {
            cmds.push(ClipCmd::RemoveImages(ids.clone()));
            cu.selection.exit();
        }
        if let [id] = ids[..] {
            if tool(ui, "clip.sel.open", &mut right, row, Icon::Open, &OPEN) {
                cmds.push(ClipCmd::OpenImage(id));
            }
            if read_tool(ui, &mut right, row, cu.read.filter(|r| r.id == id)) {
                cmds.push(ClipCmd::ReadImage(id));
            }
        }
    } else if st.clips.images.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row) {
        cu.scroll.back_up();
        cmds.push(ClipCmd::ClearImages);
    }
    // Con una elegida la fila habla de ella: es lo que se abre y se quita.
    let sole = match ids[..] {
        [id] => st.clips.image(id).map(|c| image_label(c, wall)),
        _ => None,
    };
    if now < cu.copied_until {
        say(ui, row, &COPIED, ACCENT);
    } else if ids.len() > 1 {
        say(ui, row, &selected_label(ids.len()), ACCENT);
    } else if let Some(line) = sole.or(over) {
        say(ui, row, &line, palette::TEXT);
    } else {
        say(ui, row, &count_label(order.len()), palette::TEXT_DIM);
    }
    st.cmds.extend(cmds.into_iter().map(Command::Clip));
}

/// Una marca de una esquina: un círculo con su icono.
fn disc(ui: &mut Ui, r: Rect, fill: Color, icon: Icon, ink: Color) {
    ui.c.fill_circle(r.center(), r.w / 2.0, fill);
    ui.c.icon(icon, Rect::from_center(r.center(), 8.0, 8.0), ink);
}

/// Opaco: debajo hay una imagen cualquiera.
fn disc_fill(hovered: bool) -> Color {
    Color::hex(if hovered { 0x7A7A7E } else { 0x545458 })
}

/// Las elegidas, en el orden en que se ven.
fn chosen_in(s: &Selection, order: &[u64]) -> Vec<u64> {
    order.iter().copied().filter(|i| s.contains(*i)).collect()
}

fn selected_label(n: usize) -> String {
    match notchi_core::i18n::plural(n) {
        true => format!("{n} {SELECTED}"),
        false => format!("{n} {SELECTED_ONE}"),
    }
}

/// La fila de arriba de los textos: el contador (o "Copiado"), la lupa y Vaciar
/// si hay sin fijar. Al buscar, el campo sale de la lupa y la ocupa entera.
/// Devuelve si se pulsó Enter en él.
fn texts_row(ui: &mut Ui, cu: &mut ClipUi, row: Rect, clips: &[&Clip], wide: f32, cmds: &mut Vec<Command>) -> bool {
    let now = ui.now;
    let mut right = row.right();
    if wide < 1.0 {
        let clear = faded(ui, left_of_row(wide), |ui| {
            if now < cu.copied_until {
                say(ui, row, &COPIED, ACCENT);
            } else {
                say(ui, row, &count_label(clips.len()), palette::TEXT_DIM);
            }
            clips.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row)
        });
        if clear {
            cu.rows.back_up();
            cmds.push(Command::Clip(ClipCmd::Clear));
        }
        // "¿Seguro?" necesita su sitio.
        if cu.clear_armed_until > 0.0 {
            return false;
        }
    }
    // Recién abierto aún no ha crecido, pero ya atiende las teclas.
    if wide <= 0.0 && !cu.find.open {
        if tool(ui, "clip.find", &mut right, row, Icon::Search, &FIND) {
            open_finder(ui, cu, String::new());
        }
        return false;
    }
    if wide >= 1.0 && clips.iter().any(|c| !c.pinned) {
        // La lupa está a la izquierda de la papelera, aunque ya no se vean.
        right -= PILL_H + 2.0;
    }
    let from = Rect::new(right - PILL_H, row.center().y - PILL_H / 2.0, PILL_H, PILL_H);
    finder(ui, cu, row, from, wide)
}

/// Cuánto queda de lo que había en la fila: se va en la primera mitad, antes de
/// que el campo ponga encima lo suyo.
fn left_of_row(wide: f32) -> f32 {
    (1.0 - 2.0 * wide).max(0.0)
}

/// Abre el buscador con `text` y le da el teclado.
fn open_finder(ui: &mut Ui, cu: &mut ClipUi, text: String) {
    cu.find.open = true;
    cu.clear_armed_until = 0.0;
    // Vacío, para que el campo ponga lo escrito con el cursor detrás y sin
    // elegirlo: la letra siguiente se añade.
    ui.focus_field(field(), "", MAX_QUERY);
    cu.find.text = text;
}

/// El campo del buscador, entre su botón (`from`) y la fila entera. Devuelve si
/// se pulsó Enter.
fn finder(ui: &mut Ui, cu: &mut ClipUi, row: Rect, from: Rect, wide: f32) -> bool {
    // Sin animaciones, aparece en su sitio.
    let k = if ui.input.calm { 1.0 } else { wide };
    let x = lerp(from.x, row.x, k);
    let bar = Rect::new(x, from.y, lerp(from.right(), row.right(), k) - x, from.h);
    let glyph = Rect::from_center(Point::new(bar.x + PILL_H / 2.0, bar.center().y), 13.0, 13.0);
    if !cu.find.open {
        // De vuelta a su botón, que ya se puede pulsar otra vez.
        if ui.button(wid("clip.find"), from).clicked {
            open_finder(ui, cu, String::new());
        }
        faded(ui, wide, |ui| ui.c.fill_rrect(bar, PILL_H / 2.0, FieldLook::NOTCH.bg));
        let ink = if ui.input.calm { wide } else { 1.0 };
        ui.c.icon(Icon::Search, glyph, palette::TEXT_DIM.mul_alpha(ink));
        return false;
    }
    // Lo que tapa ya no se pulsa.
    ui.interact(wid("clip.find.bar"), Rect::new(row.x, from.y, row.w, from.h), CursorKind::Arrow);
    let focused = ui.input.focused == Some(field());
    let (bg, border) = match focused {
        true => (FieldLook::NOTCH.focus, FieldLook::NOTCH.border),
        false => (FieldLook::NOTCH.bg, Color::white(0.0)),
    };
    let ink = if ui.input.calm { wide } else { 1.0 };
    faded(ui, wide, |ui| {
        ui.c.fill_rrect(bar, PILL_H / 2.0, bg);
        ui.c.stroke_rrect(bar.inset(0.5, 0.5), PILL_H / 2.0 - 0.5, border, 1.0);
    });
    ui.c.icon(Icon::Search, glyph, palette::TEXT_DIM.mul_alpha(ink));
    // El campo tiene ya su ancho y atiende las teclas: la barra lo destapa.
    let clear = Color::white(0.0);
    let look = FieldLook {
        bg: clear,
        hover: clear,
        focus: clear,
        border: clear,
        ..FieldLook::NOTCH
    };
    let r = Rect::new(bar.x + FIND_TEXT_X, bar.y, row.w - FIND_TEXT_X - FIND_SAY_W - PILL_H, bar.h);
    ui.c.clip(bar);
    let got = faded(ui, wide, |ui| {
        ui.text_field_with(field(), r, &mut cu.find.text, &FIND_HINT, MAX_QUERY, &look)
    });
    ui.c.unclip();
    let close_r = Rect::new(bar.right() - PILL_H, bar.y, PILL_H, PILL_H);
    let close = faded(ui, wide, |ui| {
        ui.icon_button(wid("clip.find.close"), close_r, Icon::Close, palette::TEXT_DIM, 8.0)
    });
    if got.changed {
        // Otra lista: desde arriba, y sin el texto entero de una que ya no está.
        cu.rows.reset();
        cu.fold();
    }
    if got.cancelled || close.clicked {
        cu.find.close();
        cu.rows.reset();
        cu.fold();
        ui.blur();
        ui.request_repaint();
    }
    got.submitted
}

fn draw_texts(ui: &mut Ui, st: &mut AppState, body: Rect, wide: f32) {
    let at = |r: Rect| Rect::new(body.x + r.x, body.y + r.y, r.w, r.h);
    let now = ui.now;
    let wall = st.wall as i64;
    let mut cmds = Vec::new();
    let cu = &mut st.ui.clipboard;

    let list = at(LIST);
    if st.clips.items.is_empty() {
        cu.rows.reset();
        cu.start_over();
        // Se vació mientras se buscaba: el teclado vuelve a quien lo tenía.
        if ui.input.focused.is_some_and(is_finding) {
            ui.blur();
        }
        return empty(ui, body, &EMPTY);
    }

    // Con el teclado ya en el notch, escribir abre el buscador.
    if let Some(text) = typed(&ui.key_focus(keys(), false)) {
        open_finder(ui, cu, text);
    }
    let all: Vec<&Clip> = st.clips.ordered().collect();
    let row = at(TOP_ROW);
    let entered = texts_row(ui, cu, row, &all, wide, &mut cmds);
    let asks = cu.find.asks();
    let clips: Vec<&Clip> = match asks {
        true => {
            let found = cu.find.search.find(&cu.find.text, &st.clips);
            found.iter().filter_map(|id| st.clips.get(*id)).collect()
        }
        false => all,
    };
    let n = clips.len();
    let typing = asks && ui.input.focused == Some(field());
    if let Some(first) = clips.first().filter(|_| asks && entered) {
        // Como un clic en ella: se copia, y el teclado vuelve a donde se pega.
        cmds.push(Command::Clip(ClipCmd::Copy(first.id)));
        cu.copied_until = now + COPIED_S;
        ui.blur();
    }
    if cu.find.open {
        let r = Rect::new(row.right() - PILL_H - FIND_SAY_W, row.y, FIND_SAY_W, row.h);
        let style = TextStyle::new(FULL_SIZE).right();
        faded(ui, wide, |ui| {
            if now < cu.copied_until {
                ui.c.text(&COPIED, r, &style.color(ACCENT));
            } else if asks && n > 0 {
                ui.c.text(&n.to_string(), r, &style.color(palette::TEXT_DIM).tabular());
            }
        });
    }
    if n == 0 {
        let style = TextStyle::new(TEXT_SIZE).color(palette::TEXT_DIM).center();
        ui.c.text(&NOT_FOUND, list, &style);
    }

    let edges = even(n, ROW_H);
    let view = cu.rows.begin(ui, list, ROW_H, &edges, |_| true);
    let mut pointer = At::Away;
    for (i, clip) in clips.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let (r, shown) = (look.r, look.shown);
        if i == 0 && typing {
            // La que copia Enter.
            ui.c.fill_rrect(r.inset(-2.0, -1.0), 8.0, Color::white(0.06 * shown));
        }
        let id = clip.id;
        let resp = ui.interact(wid_n("clip.row", id), look.seen(r), CursorKind::Hand);
        let pin_r = Rect::new(r.x, r.center().y - BTN / 2.0, BTN, BTN);
        let close_r = Rect::new(r.right() - BTN, r.center().y - BTN / 2.0, BTN, BTN);
        let over = resp.hovered;
        // La chincheta: siempre en las fijadas, con el puntero en las demás.
        if clip.pinned || over {
            let (icon, color) = if clip.pinned {
                (Icon::PinFill, ACCENT)
            } else {
                (Icon::Pin, palette::TEXT_DIM)
            };
            if ui
                .icon_button(wid_n("clip.pin", id), pin_r, icon, color.mul_alpha(shown), ICON)
                .clicked
            {
                cmds.push(Command::Clip(ClipCmd::Pin(id, !clip.pinned)));
            }
        }
        let text_x = pin_r.right() + 4.0;
        let right = if over { close_r.x - 4.0 } else { r.right() };
        let age_r = Rect::new(right - AGE_W, r.y, AGE_W, r.h);
        let text_r = Rect::new(text_x, r.y, (age_r.x - 6.0 - text_x).max(0.0), r.h);
        let style = TextStyle::new(TEXT_SIZE).color(palette::TEXT.mul_alpha(look.alpha));
        look.text(ui, text_r, |ui, r| ui.c.text(&clip.line, r, &style));
        if ui.hovered(look.seen(r)) && ui.c.measure(&clip.line, &style, 10_000.0).0 > text_r.w + 0.5 {
            pointer = At::Cut(id);
        }
        ui.c.text(
            &age_label(wall, clip.at),
            age_r,
            &TextStyle::new(AGE_SIZE).color(palette::TEXT_FAINT.mul_alpha(shown)).right(),
        );
        if over
            && ui
                .icon_button(wid_n("clip.close", id), close_r, Icon::Close, palette::TEXT_DIM, 8.0)
                .clicked
        {
            cmds.push(Command::Clip(ClipCmd::Remove(id)));
        } else if resp.clicked && !ui.hovered(pin_r) && !ui.hovered(close_r) {
            cmds.push(Command::Clip(ClipCmd::Copy(id)));
            st.ui.clipboard.copied_until = now + COPIED_S;
        }
    }
    view.end(ui);
    if let Some(id) = draw_full(ui, st, list, pointer) {
        cmds.push(Command::Clip(ClipCmd::Copy(id)));
        st.ui.clipboard.copied_until = now + COPIED_S;
    }

    st.cmds.extend(cmds);
}

/// El texto entero de la fila cortada en la que se para el puntero. Un clic en
/// él también lo copia: devuelve cuál.
fn draw_full(ui: &mut Ui, st: &mut AppState, list: Rect, pointer: At) -> Option<u64> {
    let now = ui.now;
    let reader = &mut st.ui.clipboard.reader;
    // Lo que se quitó de la lista ya no se enseña.
    reader.open = reader.open.filter(|id| st.clips.get(*id).is_some());
    let box_h = (reader.tall - FULL_GAP).max(0.0);
    let r = Rect::new(list.x, list.bottom() + FULL_GAP, list.w, box_h);
    // Con el hueco que lo separa de la lista: por ahí se llega.
    let zone = Rect::new(r.x, list.bottom(), r.w, box_h + FULL_GAP);
    let at = if reader.open.is_some() && ui.hovered(zone) {
        At::Full
    } else {
        pointer
    };
    let was = reader.open;
    if reader.step(at, now) {
        ui.request_live_fps(30.0);
    }
    if reader.open != was {
        // El notch cambia de alto en el fotograma siguiente.
        ui.request_anim();
    }

    let to = if reader.open.is_some() { 1.0 } else { 0.0 };
    let on = ui.ease(wid("clip.full"), 0.0, to, FULL_FADE_S);
    let clip = reader.last.filter(|_| on > 0.0 || to > 0.0).and_then(|id| st.clips.get(id))?;
    let style = TextStyle::new(FULL_SIZE)
        .line_spacing(FULL_SPACING)
        .wrap()
        .top()
        .color(palette::TEXT);
    let text = clip.text.trim_end();
    let w = r.w - 2.0 * FULL_PAD.0;
    let line = FULL_SIZE * FULL_SPACING;
    let whole = ui.c.measure(text, &style, w).1;
    let seen = whole.min(line * FULL_LINES);
    if reader.open.is_some() {
        reader.tall = (seen + 2.0 * FULL_PAD.1 + FULL_GAP).ceil();
    }
    let r = Rect::new(r.x, r.y, r.w, reader.tall - FULL_GAP);

    let resp = ui.button(wid("clip.full.copy"), r);
    let max = whole - seen;
    if max > 0.5 {
        let notches = ui.wheel_in(r);
        if notches != 0.0 {
            reader.scroll.wheel(notches, 3.0 * line, max, now);
        }
    }
    if reader.scroll.step(max, now, ui.input.calm, |y| y) {
        ui.request_anim();
    }
    let alpha = ui.c.alpha();
    ui.c.set_alpha(alpha * on);
    let lit = ui.ease(wid("clip.full.lit"), 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12);
    ui.c.fill_rrect(r, CARD_R, Color::white(0.08 + 0.03 * lit));
    let inner = r.inset(FULL_PAD.0, FULL_PAD.1);
    ui.c.clip(inner);
    let scroll = reader.scroll.at();
    ui.c.text(text, Rect::new(inner.x, inner.y - scroll, w, whole + line), &style);
    ui.c.unclip();
    if max > 0.5 {
        // Por dónde va, en el borde.
        let bar = (seen / whole * seen).max(12.0);
        let y = inner.y + (seen - bar) * (scroll / max).clamp(0.0, 1.0);
        ui.c.fill_rrect(Rect::new(r.right() - 5.0, y, 2.0, bar), 1.0, Color::white(0.28));
    }
    ui.c.set_alpha(alpha);
    resp.clicked.then_some(clip.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_text_waits_for_the_pointer_to_rest() {
        let mut r = Reader::default();
        assert!(r.step(At::Cut(1), 10.0) && r.step(At::Cut(1), 10.4));
        assert!(!r.step(At::Cut(1), 10.5));
        assert_eq!(r.open, Some(1));
        // De camino al texto se pasa por otra fila: no cambia.
        r.step(At::Cut(2), 11.0);
        r.step(At::Full, 11.1);
        r.step(At::Cut(2), 11.35);
        assert_eq!(r.open, Some(1));
        r.step(At::Cut(2), 11.7);
        assert_eq!(r.open, Some(2));
        r.step(At::Away, 12.0);
        r.step(At::Away, 12.4);
        assert_eq!((r.open, r.last), (None, Some(2)), "se funde mientras se recoge");
    }

    #[test]
    fn only_the_texts_make_the_notch_taller() {
        let mut cu = ClipUi::default();
        cu.reader.tall = 60.0;
        assert_eq!(cu.extra(), 0.0);
        cu.reader.open = Some(1);
        assert_eq!(cu.extra(), 60.0);
        cu.images = true;
        assert_eq!(cu.extra(), 0.0);
        cu.images = false;
        cu.fold();
        assert_eq!(cu.extra(), 0.0);
    }

    #[test]
    fn typing_opens_the_search_with_what_was_typed() {
        let k = |s: &str| s.chars().map(KeyInput::Char).collect::<Vec<_>>();
        assert_eq!(typed(&k("é")).as_deref(), Some("é"));
        assert_eq!(typed(&k("ab")).as_deref(), Some("ab"), "dos en el mismo fotograma");
        assert_eq!(typed(&k(" ")), None);
        assert_eq!(typed(&[KeyInput::Enter, KeyInput::Backspace, KeyInput::Down]), None);
        assert_eq!(typed(&k(&"x".repeat(200))).unwrap().len(), MAX_QUERY);
    }

    #[test]
    fn opening_the_page_again_forgets_the_search() {
        let mut cu = ClipUi::default();
        cu.find.open = true;
        cu.find.text = "note".into();
        assert!(cu.find.asks());
        cu.fold();
        assert!(cu.find.open, "la página que se va conserva lo que enseña");
        cu.start_over();
        assert!(!cu.find.open && !cu.find.asks());
        assert_eq!(cu.find.grow.toward(0.0, FIND_CLOSE_S, 5.0), (0.0, false), "sin encoger");
    }

    #[test]
    fn a_result_is_told_for_the_image_that_asked() {
        let mut cu = ClipUi::default();
        cu.read_done(3, Reading::Done, 1.0);
        assert!(cu.read.is_none(), "nadie lo pidió aquí");
        cu.read_started(3);
        cu.read_done(4, Reading::Done, 1.0);
        assert_eq!(cu.read.unwrap().state, Reading::Busy);
        cu.read_done(3, Reading::Nothing, 1.0);
        let r = cu.read.unwrap();
        assert_eq!((r.state, r.until), (Reading::Nothing, 1.0 + READ_S));
        cu.read_dropped(3);
        assert!(cu.read.is_some(), "lo ya dicho se queda");
        cu.read_started(3);
        cu.read_dropped(4);
        assert!(cu.is_reading(3), "era otra");
        cu.read_dropped(3);
        assert!(cu.read.is_none());
    }

    #[test]
    fn the_count_is_singular_for_one() {
        assert_eq!(count_label(1), "1 copiado");
        assert_eq!(count_label(4), "4 copiados");
        assert_eq!(selected_label(1), "1 elegido");
        assert_eq!(selected_label(3), "3 elegidos");
    }
}
