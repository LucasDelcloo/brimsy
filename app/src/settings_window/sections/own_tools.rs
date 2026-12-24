//! Las herramientas del usuario: un script o programa suyo que avisa con
//! `--helper <id>`. Se apuntan, se prueban y se quitan aquí.

use super::{field_look, Panel, FIELD_W};
use crate::settings_window::controls::{link_button, row, toggle_switch, Ctl, SWITCH_LABEL_W};
use crate::ui::{wid, wid_n, Ui};
use notchi_core::geom::Rect;
use notchi_core::settings::{Settings, CUSTOM_MAX, CUSTOM_NAME_MAX};
use notchi_core::settings_layout::RowKind;
use notchi_core::t;
use std::cell::{Cell, RefCell};

/// Lo que ocupan un botón y el interruptor con su texto.
const TOOL_W: f32 = 240.0;
const ADD_W: f32 = 90.0;

thread_local! {
    /// La abierta, por su clave.
    static OPEN: Cell<Option<u64>> = const { Cell::new(None) };
    /// Aquella cuya orden se acaba de copiar.
    static COPIED: Cell<Option<u64>> = const { Cell::new(None) };
    /// El nombre que se está escribiendo para una nueva.
    static NEW: RefCell<String> = const { RefCell::new(String::new()) };
}

enum Line {
    Tool(usize),
    Command(usize),
    Actions(usize),
    Add,
}

pub(super) fn own_tools(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::agent::Who;
    p.header(ui, ctl, t!("Sus herramientas", "Your own tools"));
    let key_of = |w: Who| match w {
        Who::Own(key) => key,
        Who::Built(_) => 0,
    };
    let open = OPEN.get();
    let mut lines = Vec::new();
    let mut kinds = Vec::new();
    for (i, c) in s.custom_helpers.iter().enumerate() {
        lines.push(Line::Tool(i));
        kinds.push(RowKind::Plain);
        if open == Some(key_of(c.who())) {
            lines.extend([Line::Command(i), Line::Actions(i)]);
            kinds.extend([RowKind::TwoLine, RowKind::Plain]);
        }
    }
    if s.custom_helpers.len() < CUSTOM_MAX {
        lines.push(Line::Add);
        kinds.push(RowKind::Plain);
    }
    let rows = p.card(ui, ctl, &kinds);
    let mut remove = None;
    let mut add = false;
    for (line, r) in lines.iter().zip(rows) {
        match *line {
            Line::Tool(i) => {
                let c = &mut s.custom_helpers[i];
                let key = key_of(c.who());
                let slot = row(ui, r, None, c.shown_name(), None, TOOL_W, ctl.c());
                let left = Rect::new(slot.x, slot.y, slot.w - 40.0 - 12.0 - SWITCH_LABEL_W - 8.0, slot.h);
                let label = if open == Some(key) {
                    t!("Cerrar", "Close")
                } else {
                    t!("Detalles", "Details")
                };
                if link_button(ui, ctl, wid_n("set.tools.open", key), left, label) {
                    OPEN.set((open != Some(key)).then_some(key));
                    COPIED.set(None);
                }
                if let Some(on) = toggle_switch(ui, ctl, wid_n("set.tools.on", key), slot, c.on) {
                    c.on = on;
                }
            }
            Line::Command(i) => {
                let c = &s.custom_helpers[i];
                let key = key_of(c.who());
                let sub = if COPIED.get() == Some(key) {
                    t!("Copiada. En cmd, sin el & del principio", "Copied. In cmd, drop the leading &")
                } else {
                    t!(
                        "Para PowerShell; en cmd, sin el & del principio",
                        "For PowerShell; in cmd, drop the leading &"
                    )
                };
                let title = t!("Al acabar, lance", "When it ends, run");
                let slot = row(ui, r, None, title, Some(sub), FIELD_W, ctl.c());
                let label = t!("Copiar la orden", "Copy command");
                if link_button(ui, ctl, wid_n("set.tools.copy", key), slot, label) {
                    ui.input.copy_out = Some(crate::agent_link::command_line(&c.id));
                    COPIED.set(Some(key));
                }
            }
            Line::Actions(i) => {
                let c = &s.custom_helpers[i];
                let key = key_of(c.who());
                let slot = row(ui, r, None, "", None, TOOL_W, ctl.c());
                let half = |x| Rect::new(x, slot.y, slot.w / 2.0 - 4.0, slot.h);
                // Apagada no se vería nada: no hay qué probar.
                if c.on && link_button(ui, ctl, wid_n("set.tools.test", key), half(slot.x), t!("Probar", "Test")) {
                    crate::agent_link::test(&c.id, "");
                }
                let right = half(slot.x + slot.w / 2.0 + 4.0);
                if link_button(ui, ctl, wid_n("set.tools.remove", key), right, t!("Quitar", "Remove")) {
                    remove = Some(i);
                }
            }
            Line::Add => {
                let slot = row(ui, r, None, t!("Añadir una", "Add a tool"), None, FIELD_W + ADD_W, ctl.c());
                let field = Rect::new(slot.right() - ADD_W - FIELD_W, slot.center().y - 15.0, FIELD_W, 30.0);
                NEW.with_borrow_mut(|name| {
                    let hint = t!("Nombre", "Name");
                    let resp = ui.text_field_with(wid("set.tools.new"), field, name, hint, CUSTOM_NAME_MAX, &field_look(ctl));
                    add |= resp.submitted;
                });
                let right = Rect::new(slot.right() - ADD_W, slot.y, ADD_W, slot.h);
                add |= link_button(ui, ctl, wid("set.tools.add"), right, t!("Añadir", "Add"));
            }
        }
    }
    if let Some(i) = remove {
        s.custom_helpers.remove(i);
        OPEN.set(None);
    }
    if add {
        NEW.with_borrow_mut(|name| {
            if s.add_custom(name) {
                name.clear();
                // Abierta, con la orden a mano.
                OPEN.set(s.custom_helpers.last().map(|c| key_of(c.who())));
                COPIED.set(None);
            }
        });
    }
    p.note(
        ui,
        ctl,
        t!(
            "Para un script o programa suyo. En vez de done vale working, reading, writing, running, searching, waiting, failed o stopped. Con --session y --folder se distinguen varios trabajos.",
            "For a script or program of your own. Instead of done you can send working, reading, writing, running, searching, waiting, failed or stopped. Use --session and --folder to tell jobs apart."
        ),
    );
}
