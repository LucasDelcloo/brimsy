//! Página Portapapeles (spec `2026-12-21-rustyfiles-portapapeles-design.md`,
//! 3; D142): lo último que se copió, los textos en una lista y las imágenes en
//! una tira de tarjetas, con dos botones arriba para ir de una a otra. Un clic
//! lo vuelve a copiar; la chincheta lo fija (y lo pone primero); la ✕ lo quita;
//! Vaciar (armado 3 s, como en el Shelf) quita lo no fijado. Las imágenes
//! además se eligen de varias en varias y se sacan arrastrando.

use crate::commands::{ClipCmd, Command};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, PillStyle, Ui};
use notchi_core::cliphist::{age_label, ClipImage};
use notchi_core::geom::{lerp, palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::row_scroll::RowScroll;
use notchi_core::shelf::Selection;
use notchi_core::shuffle::Shuffle;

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
const SELECT: Text = Text::new("Elegir varias", "Select several");
const SELECTED: Text = Text::new("elegidos", "selected");
const SELECTED_ONE: Text = Text::new("elegido", "selected");
const COPY: Text = Text::new("Copiar", "Copy");
const REMOVE: Text = Text::new("Quitar", "Remove");
const DONE: Text = Text::new("Hecho", "Done");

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
/// Las tarjetas: apaisadas, como casi todas las capturas.
const CARD_W: f32 = 68.0;
const THUMB_W: f32 = 62.0;
const THUMB_H: f32 = 46.0;
const THUMB_R: f32 = 7.0;
const MARK: f32 = 14.0;
/// Lo que hay que mover una tarjeta pulsada para sacarla (como en el Shelf).
const DRAG_START: f32 = 4.0;

/// El azul de la página (el de su interruptor en Ajustes).
pub const ACCENT: Color = Color::hex(0x0A84FF);

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct ClipUi {
    rows: SoftRows,
    /// Se ven las imágenes, no los textos.
    pub images: bool,
    scroll: RowScroll,
    shuffle: Shuffle,
    pub selection: Selection,
    /// Hasta cuándo un clic en Vaciar vacía (0: no está armado).
    pub clear_armed_until: f64,
    /// Hasta cuándo la fila de arriba dice "Copiado".
    pub copied_until: f64,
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
    let to = if cu.images { 1.0 } else { 0.0 };
    let t = match both {
        true => tabs(ui, cu, Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h)),
        false => 0.0,
    };
    // Lo que entra viene del lado de su botón.
    let here = 1.0 - (t - to).abs();
    let (outer, alpha) = (ui.c.save_transform(), ui.c.alpha());
    ui.c.translate((to * 2.0 - 1.0) * TAB_SHIFT * (1.0 - here), 0.0);
    ui.c.set_alpha(alpha * here);
    if st.ui.clipboard.images {
        draw_images(ui, st, body);
    } else {
        draw_texts(ui, st, body);
    }
    ui.c.set_alpha(alpha);
    ui.c.restore_transform(outer);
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
        }
    }
    // El resalte va de uno a otro.
    let t = ui.ease(wid("clip.tab.at"), 0.0, if cu.images { 1.0 } else { 0.0 }, TAB_S);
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
    ui.c.text(text, Rect::new(row.x, row.y, 104.0, row.h), &TextStyle::new(TEXT_SIZE).color(color));
}

/// La medida y cuándo se copió: "1920 × 1080 · 5 min".
fn image_label(c: &ClipImage, wall: i64) -> String {
    format!("{} × {} · {}", c.w, c.h, age_label(wall, c.at))
}

fn draw_images(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let (now, wall) = (ui.now, st.wall as i64);
    let row = Rect::new(body.x + TOP_ROW.x, body.y + TOP_ROW.y, TOP_ROW.w, TOP_ROW.h);
    let strip = Rect::new(body.x + LIST.x, body.y + LIST.y, LIST.w, LIST.h);
    let cu = &mut st.ui.clipboard;
    let order: Vec<u64> = st.clips.ordered_images().map(|c| c.id).collect();
    cu.selection.retain(&order);
    if order.is_empty() {
        cu.selection.exit();
        cu.shuffle = Shuffle::default();
        return empty(ui, body, &NO_IMAGES);
    }
    let mut cmds = Vec::new();

    let edges = even(order.len(), CARD_W);
    let max = (edges[order.len()] - strip.w).max(0.0);
    if max > 0.0 {
        let w = ui.wheel_in(strip);
        if w != 0.0 {
            cu.scroll.wheel(w, CARD_W, max, now);
        }
    }
    let calm = ui.input.calm;
    let gliding = cu.scroll.step(max, now, calm, |x| ((x / CARD_W).round() * CARD_W).min(max));
    cu.shuffle.place(&order, &edges, now);
    if gliding || (!calm && cu.shuffle.moving(now)) {
        ui.request_anim();
    }
    let s = ui.c.scale();
    let scroll = (cu.scroll.at() * s).round() / s;

    let mut over = None;
    let mut want = Vec::new();
    // Las marcas asoman un poco por arriba.
    ui.c.clip(Rect::new(strip.x, strip.y - 6.0, strip.w, strip.h + 6.0));
    for (i, c) in st.clips.ordered_images().enumerate() {
        let (dx, fresh) = if calm { (0.0, 1.0) } else { cu.shuffle.at(i, now) };
        let card = Rect::new(strip.x + edges[i] - scroll + dx, strip.y, CARD_W, strip.h);
        let left = card.x.max(strip.x);
        let seen = Rect::new(left, card.y, (card.right().min(strip.right()) - left).max(0.0), card.h);
        if seen.w < 0.5 {
            continue;
        }
        let id = c.id;
        let resp = ui.interact(wid_n("clip.card", id), seen, CursorKind::Hand);
        let pic = Rect::new(card.center().x - THUMB_W / 2.0, card.y + 1.0, THUMB_W, THUMB_H);
        // Las marcas de las esquinas: elegida, o fijar y quitar. Asoman un poco
        // de la tarjeta, y sobre ellas el puntero sigue estando en ella.
        let mark = |x: f32| Rect::from_center(Point::new(x, pic.y + 2.0), MARK, MARK);
        let (pin_r, close_r) = (mark(pic.x + 4.0), mark(pic.right() - 4.0));
        let on_mark = !cu.selection.on && (ui.hovered(pin_r) || ui.hovered(close_r));
        let hovered = resp.hovered || on_mark;
        let lit = ui.ease(wid_n("clip.card.lit", id), 0.0, if hovered { 1.0 } else { 0.0 }, 0.12);
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * fresh);
        ui.c.fill_rrect(card.inset(0.5, -1.0), 9.0, Color::white(0.07 * lit));
        ui.c.fill_rrect(pic, THUMB_R, Color::white(0.10));
        let path = crate::services::clip_images::path_of(&c.name).to_string_lossy().into_owned();
        match st.shelf_thumbs.get(&path) {
            Some(Some(img)) => ui.c.image(img, pic, THUMB_R),
            Some(None) => {}
            None => want.push(c.name.clone()),
        }
        // Una captura negra no se pierde en el notch.
        ui.c.stroke_rrect(pic, THUMB_R, Color::white(0.12), 1.0);
        let chosen = cu.selection.contains(id);
        if chosen {
            ui.c.stroke_rrect(pic.inset(-1.0, -1.0), THUMB_R + 1.0, ACCENT, 2.0);
        }
        let age = Rect::new(card.x, pic.bottom() + 3.0, card.w, 13.0);
        ui.c.text(
            &age_label(wall, c.at),
            age,
            &TextStyle::new(AGE_SIZE).color(palette::TEXT_FAINT).center(),
        );

        if cu.selection.on {
            if chosen {
                disc(ui, close_r, ACCENT, Icon::Check, palette::ON_ACCENT);
            }
        } else {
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
        } else if resp.clicked && !on_mark {
            if ui.input.shift {
                cu.selection.extend_to(id, &order);
            } else if cu.selection.on || ui.input.ctrl {
                cu.selection.toggle(id);
            } else {
                cmds.push(ClipCmd::CopyImages(vec![id]));
                cu.copied_until = now + COPIED_S;
            }
        }
    }
    ui.c.unclip();
    if !want.is_empty() {
        cmds.push(ClipCmd::WantThumbs(want));
    }

    // La fila de arriba.
    let mut right = row.right();
    if cu.selection.on {
        let w = ui.pill_width(&DONE, false, true);
        let r = Rect::new(right - w, row.center().y - PILL_H / 2.0, w, PILL_H);
        right = r.x - 2.0;
        let done = ui.pill(wid("clip.done"), r, &DONE, None, PillStyle::Primary(ACCENT)).clicked;
        let ids: Vec<u64> = order.iter().copied().filter(|i| cu.selection.contains(*i)).collect();
        if !ids.is_empty() {
            if tool(ui, "clip.sel.remove", &mut right, row, Icon::Trash, &REMOVE) {
                cmds.push(ClipCmd::RemoveImages(ids.clone()));
                cu.selection.exit();
            }
            if tool(ui, "clip.sel.copy", &mut right, row, Icon::Copy, &COPY) {
                cmds.push(ClipCmd::CopyImages(ids));
                cu.copied_until = now + COPIED_S;
                cu.selection.exit();
            }
        }
        if done {
            cu.selection.exit();
        }
    } else {
        if st.clips.images.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row) {
            cu.scroll.back_up();
            cmds.push(ClipCmd::ClearImages);
        }
        if tool(ui, "clip.select", &mut right, row, Icon::ListChecks, &SELECT) {
            cu.selection.on = true;
        }
    }
    if now < cu.copied_until {
        say(ui, row, &COPIED, ACCENT);
    } else if cu.selection.on {
        say(ui, row, &selected_label(cu.selection.ids().len()), ACCENT);
    } else if let Some(line) = over {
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

fn selected_label(n: usize) -> String {
    match notchi_core::i18n::plural(n) {
        true => format!("{n} {SELECTED}"),
        false => format!("{n} {SELECTED_ONE}"),
    }
}

fn draw_texts(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |r: Rect| Rect::new(body.x + r.x, body.y + r.y, r.w, r.h);
    let now = ui.now;
    let wall = st.wall as i64;
    let mut cmds = Vec::new();
    let cu = &mut st.ui.clipboard;

    let n = st.clips.items.len();
    let list = at(LIST);
    if n == 0 {
        cu.rows.reset();
        return empty(ui, body, &EMPTY);
    }

    let edges = even(n, ROW_H);
    let view = cu.rows.begin(ui, list, ROW_H, &edges, |_| true);
    for (i, clip) in st.clips.ordered().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let (r, shown) = (look.r, look.shown);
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

    // La fila de arriba: el contador (o "Copiado") y Vaciar si hay sin fijar.
    let cu = &mut st.ui.clipboard;
    let row = at(TOP_ROW);
    let mut right = row.right();
    if st.clips.items.iter().any(|c| !c.pinned) && clear_button(ui, &mut cu.clear_armed_until, &mut right, row) {
        cu.rows.back_up();
        cmds.push(Command::Clip(ClipCmd::Clear));
    }
    if now < cu.copied_until {
        say(ui, row, &COPIED, ACCENT);
    } else {
        say(ui, row, &count_label(n), palette::TEXT_DIM);
    }

    st.cmds.extend(cmds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_singular_for_one() {
        assert_eq!(count_label(1), "1 copiado");
        assert_eq!(count_label(4), "4 copiados");
        assert_eq!(selected_label(1), "1 elegido");
        assert_eq!(selected_label(3), "3 elegidos");
    }
}
