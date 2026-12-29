//! Las herramientas del usuario: un script o programa suyo que avisa con
//! `--helper <id>`. Se apuntan, se prueban y se quitan aquí.

use super::{field_look, Panel, FIELD_W};
use crate::settings_window::controls::{link_button, row, toggle_switch, Ctl, SWITCH_LABEL_W};
use crate::ui::{wid, wid_n, Ui, WidgetId};
use notchi_core::geom::Rect;
use notchi_core::settings::{Settings, CUSTOM_MAX, CUSTOM_NAME_MAX};
use notchi_core::settings_layout::RowKind;
use notchi_core::t;
use std::cell::{Cell, RefCell};

/// Lo que ocupan un botón y el interruptor con su texto.
const TOOL_W: f32 = 240.0;
const ADD_W: f32 = 90.0;
const TEST_W: f32 = 80.0;
const COPY_W: f32 = 130.0;

thread_local! {
    /// La abierta, por su clave.
    static OPEN: Cell<Option<u64>> = const { Cell::new(None) };
    /// Aquella cuya orden se acaba de copiar.
    static COPIED: Cell<Option<u64>> = const { Cell::new(None) };
    /// El nombre que se está escribiendo para una nueva.
    static NEW: RefCell<String> = const { RefCell::new(String::new()) };
}

/// El campo del nombre: aquí Enter apunta la herramienta, no suelta el campo.
pub(in crate::settings_window) fn new_field() -> WidgetId {
    wid("set.tools.new")
}

enum Line {
    Tool(usize),
    Command(usize),
    Remove(usize),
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
            lines.extend([Line::Command(i), Line::Remove(i)]);
            kinds.extend([RowKind::TwoLine, RowKind::Plain]);
        }
    }
    if s.custom_helpers.len() < CUSTOM_MAX {
        lines.push(Line::Add);
        kinds.push(RowKind::TwoLine);
    }
    let more: Vec<&'static str> = lines
        .iter()
        .map(|l| match l {
            Line::Command(_) => t!("En vez de done vale working, reading, writing, running, searching, waiting, failed o stopped. Con --session y --folder se distinguen varios trabajos. Con --progress 45 y --detail \"Copiando\" se ve por dónde va. En cmd, sin el & del principio.", "Instead of done you can send working, reading, writing, running, searching, waiting, failed or stopped. Use --session and --folder to tell jobs apart. Add --progress 45 and --detail \"Copying\" to show how far it is. In cmd, drop the leading &."),
            Line::Add => t!("Póngale un nombre y Brimsy le da una orden. Láncela al final de su script, y el notch avisa de que ha acabado, con su propia mascota si quiere.", "Give it a name and Brimsy gives you a command. Run it at the end of your script, and the notch tells you it is done, with a mascot of its own if you like."),
            _ => "",
        })
        .collect();
    let rows = p.card_told(ui, ctl, &kinds, &more);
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
                    t!("Copiada", "Copied")
                } else {
                    t!("Para PowerShell", "For PowerShell")
                };
                let title = t!("Al acabar, lance", "When it ends, run");
                let slot = row(ui, r, None, title, Some(sub), TEST_W + 8.0 + COPY_W, ctl.c());
                // Apagada no se vería nada: no hay qué probar.
                let left = Rect::new(slot.x, slot.y, TEST_W, slot.h);
                if c.on && link_button(ui, ctl, wid_n("set.tools.test", key), left, t!("Probar", "Test")) {
                    crate::agent_link::test(&c.id, "");
                }
                let right = Rect::new(slot.right() - COPY_W, slot.y, COPY_W, slot.h);
                let label = t!("Copiar la orden", "Copy command");
                if link_button(ui, ctl, wid_n("set.tools.copy", key), right, label) {
                    ui.input.copy_out = Some(crate::agent_link::command_line(&c.id));
                    COPIED.set(Some(key));
                }
            }
            Line::Remove(i) => {
                let key = key_of(s.custom_helpers[i].who());
                let title = t!("Quitar esta herramienta", "Remove this tool");
                let slot = row(ui, r, None, title, None, FIELD_W, ctl.c());
                if link_button(ui, ctl, wid_n("set.tools.remove", key), slot, t!("Quitar", "Remove")) {
                    remove = Some(i);
                }
            }
            Line::Add => {
                let slot = row(
                    ui,
                    r,
                    None,
                    t!("Añadir una", "Add a tool"),
                    Some(t!("Un script o programa suyo", "A script or program of yours")),
                    FIELD_W + 8.0 + ADD_W,
                    ctl.c(),
                );
                let field = Rect::new(slot.right() - ADD_W - 8.0 - FIELD_W, slot.center().y - 15.0, FIELD_W, 30.0);
                NEW.with_borrow_mut(|name| {
                    let hint = t!("Nombre", "Name");
                    let resp = ui.text_field_with(new_field(), field, name, hint, CUSTOM_NAME_MAX, &field_look(ctl));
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
}
