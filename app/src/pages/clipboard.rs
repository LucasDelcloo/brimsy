//! Página Portapapeles (spec `2026-12-21-rustyfiles-portapapeles-design.md`,
//! 3; D142): lo último que se copió como texto, las fijadas arriba. Un clic
//! en una fila la vuelve a copiar; la chincheta la fija; la ✕ la quita;
//! Vaciar (armado 3 s, como en el Shelf) quita las no fijadas.

use crate::commands::{ClipCmd, Command};
use crate::gfx::TextStyle;
use crate::icons::Icon;
use crate::rows::{even, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, PillStyle, Ui};
use notchi_core::cliphist::age_label;
use notchi_core::geom::{palette, Color, Rect};
use notchi_core::i18n::Text;

// Textos de la interfaz.
const EMPTY: Text = Text::new("Todavía no se ha copiado nada", "Nothing copied yet");
const ONE: Text = Text::new("1 copiado", "1 copied");
const MANY: Text = Text::new("copiados", "copied");
const COPIED: Text = Text::new("Copiado", "Copied");
const CLEAR: Text = Text::new("Borrar todo", "Clear all");
const SURE: Text = Text::new("¿Seguro?", "Sure?");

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

/// El azul de la página (el de su interruptor en Ajustes).
pub const ACCENT: Color = Color::hex(0x0A84FF);

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct ClipUi {
    rows: SoftRows,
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
    let at = |r: Rect| Rect::new(body.x + r.x, body.y + r.y, r.w, r.h);
    let now = ui.now;
    let wall = st.wall as i64;
    let mut cmds = Vec::new();
    let cu = &mut st.ui.clipboard;
    if cu.clear_armed_until != 0.0 && now > cu.clear_armed_until {
        cu.clear_armed_until = 0.0;
    }

    let n = st.clips.items.len();
    let list = at(LIST);
    if n == 0 {
        cu.rows.reset();
        let content = Rect::new(list.x, at(TOP_ROW).y, list.w, list.bottom() - at(TOP_ROW).y);
        let icon = Rect::new(
            content.center().x - EMPTY_ICON / 2.0,
            content.center().y - EMPTY_ICON,
            EMPTY_ICON,
            EMPTY_ICON,
        );
        ui.c.icon(Icon::Clipboard, icon, palette::TEXT_FAINT);
        let text = Rect::new(content.x, icon.bottom() + 4.0, content.w, 16.0);
        ui.c.text(&EMPTY, text, &TextStyle::new(TEXT_SIZE).color(palette::TEXT_DIM).center());
        return;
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
    let mut left = row.right();
    if st.clips.items.iter().any(|c| !c.pinned) {
        let armed = cu.clear_armed_until > 0.0;
        let label = if armed { SURE } else { CLEAR };
        let w = ui.pill_width(&label, false, true);
        let r = Rect::new(row.right() - w, row.center().y - PILL_H / 2.0, w, PILL_H);
        let style = if armed {
            PillStyle::UtilityAccent(palette::RED)
        } else {
            PillStyle::Utility
        };
        if ui.pill(wid("clip.clear"), r, &label, None, style).clicked {
            if armed {
                cu.clear_armed_until = 0.0;
                cu.rows.back_up();
                cmds.push(Command::Clip(ClipCmd::Clear));
            } else {
                cu.clear_armed_until = now + CLEAR_ARM_S;
            }
        }
        left = r.x;
    }
    let label_r = Rect::new(row.x, row.y, (left - 6.0 - row.x).max(0.0), row.h);
    if now < cu.copied_until {
        ui.c.text(&COPIED, label_r, &TextStyle::new(TEXT_SIZE).color(ACCENT));
    } else {
        ui.c.text(&count_label(n), label_r, &TextStyle::new(TEXT_SIZE).color(palette::TEXT_DIM));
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
    }
}
