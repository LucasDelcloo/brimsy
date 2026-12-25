//! La fila de arriba como barra de tareas, y a lo ancho de la pantalla.

use super::*;
use notchi_core::panels::{BackArrow, PullPick, WayUp};
use notchi_core::settings::TopBar;

pub(super) fn taskbar(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.taskbar_row",
        None,
        t!("Barra de tareas en el notch (en prueba)", "Taskbar in the notch (experimental)"),
        Some(t!(
            "Inicio, iconos del sistema, reloj y avisos",
            "Start, system icons, clock and notifications"
        )),
        &mut s.taskbar_row,
    );
    ctl.enable(ui, s.taskbar_row);
    // Solo un dock que sabe quitar sus islas: con los demás no haría nada.
    let dock = crate::services::rusty_dock::standing();
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3][..if dock.puts_sides_away { 3 } else { 2 }]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.taskbar_search",
        None,
        t!("Buscador en la fila", "Search field in the row"),
        Some(t!("Junto al botón de Inicio", "Beside the Start button")),
        &mut s.taskbar_search,
    );
    ctl.enable(ui, s.taskbar_row && !dock.opens_start);
    switch_row(
        ui,
        ctl,
        rows[1],
        "set.taskbar_win_key",
        None,
        t!("Tecla de Windows", "Windows key"),
        Some(if dock.opens_start {
            t!("Ahora abre el Inicio de Rusty Files", "Opens Rusty Files' Start now")
        } else {
            t!("Abre el Inicio del notch", "Opens Start in the notch")
        }),
        &mut s.taskbar_win_key,
    );
    ctl.enable(ui, s.taskbar_row);
    if dock.puts_sides_away {
        switch_row(
            ui,
            ctl,
            rows[2],
            "set.taskbar_hides_dock",
            None,
            t!("Quitar las islas laterales de Rusty Files", "Put Rusty Files' side islands away"),
            Some(t!("Mientras la fila hace su trabajo", "While the row does their work")),
            &mut s.taskbar_hides_dock,
        );
    }
    panels(ui, ctl, p, s);
    p.header(ui, ctl, t!("A lo ancho de la pantalla", "Across the screen"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Barra completa (en prueba)", "Full-width bar (experimental)"),
        Some(t!("La fila, de lado a lado arriba", "The row, from side to side at the top")),
        SEGMENTED_W,
        ctl.c(),
    );
    const BARS: [TopBar; 3] = [TopBar::Off, TopBar::Always, TopBar::AutoHide];
    let at = BARS.iter().position(|b| *b == s.top_bar).unwrap_or(0);
    let names = [t!("Apagada", "Off"), t!("Siempre", "Always"), t!("Se esconde", "Hides itself")];
    if let Some(i) = dropdown(ui, ctl, wid("set.top_bar"), slot, &names, at) {
        s.top_bar = BARS[i];
    }
    p.note(
        ui,
        ctl,
        t!(
            "Si se esconde, queda una raya fina: lleve el puntero al borde de arriba y baja.",
            "When it hides, a thin line stays: move the pointer to the top edge and it comes down."
        ),
    );
    ctl.enable(ui, true);
}

/// Cómo se entra en los paneles de la fila y cómo se vuelve.
fn panels(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Paneles", "Panels"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Deslizar hacia abajo abre", "Swiping down opens"),
        Some(t!("Con dos dedos, en una página", "With two fingers, on a page")),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = PullPick::ALL.map(|k| match k {
        PullPick::Off => t!("Nada", "Off"),
        PullPick::Start => t!("Inicio", "Start"),
        PullPick::More => t!("Más", "More"),
        PullPick::Wifi => "Wi-Fi",
        PullPick::Bluetooth => "Bluetooth",
        PullPick::Volume => t!("Sonido", "Sound"),
        PullPick::Battery => t!("Batería", "Battery"),
        PullPick::Calendar => t!("Calendario", "Calendar"),
        PullPick::Notifications => t!("Avisos", "Notifications"),
    });
    let at = PullPick::ALL.iter().position(|k| *k == s.pull_down).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.pull_down"), slot, &names, at) {
        s.pull_down = PullPick::ALL[i];
    }
    let slot = row(
        ui,
        rows[1],
        None,
        t!("Flecha para volver", "Arrow back to the pages"),
        Some(t!("Deslizar hacia arriba hace lo mismo", "Swiping up does the same")),
        SEGMENTED_W,
        ctl.c(),
    );
    const ARROWS: [BackArrow; 3] = [BackArrow::Auto, BackArrow::On, BackArrow::Off];
    let names = [
        t!("Sin panel táctil", "Without a touchpad"),
        t!("Siempre", "Always"),
        t!("Nunca", "Never"),
    ];
    let at = ARROWS.iter().position(|a| *a == s.back_arrow).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.back_arrow"), slot, &names, at) {
        s.back_arrow = ARROWS[i];
    }
    let slot = row(
        ui,
        rows[2],
        None,
        t!("Esperar al puntero", "Wait for the pointer"),
        Some(t!(
            "Si al volver queda por debajo del notch",
            "When going back leaves it below the notch"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = WayUp::ALL.map(|w| match w {
        WayUp::Off => t!("Nada", "Off"),
        WayUp::Short => t!("Un poco", "A moment"),
        WayUp::Normal => "Normal",
        WayUp::Long => t!("Mucho", "Long"),
    });
    let at = WayUp::ALL.iter().position(|w| *w == s.way_up).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.way_up"), slot, &names, at) {
        s.way_up = WayUp::ALL[i];
    }
}
