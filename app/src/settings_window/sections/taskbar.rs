//! La fila de arriba como barra de tareas, y a lo ancho de la pantalla.

use super::*;
use notchi_core::panels::{BackArrow, PullPick, RadioColors, WayUp};
use notchi_core::settings::TopBar;

pub(super) fn taskbar(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let more = [t!("La fila de arriba del notch abierto hace de barra de tareas: cada icono abre su panel dentro del notch. La barra de tareas de Windows sigue donde estaba.", "The top row of the open notch works as a taskbar: each icon opens its panel inside the notch. Windows' own taskbar stays where it was.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.taskbar_row",
        None,
        t!("Barra de tareas en el notch", "Taskbar in the notch"),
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
    ctl.enable(ui, true);
}

/// Si la fila está apagada, con qué se enciende: lo demás del apartado es suyo.
fn needs_the_row(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &Settings) {
    if !s.taskbar_row {
        let row = (Section::Taskbar, t!("Barra de tareas en el notch", "Taskbar in the notch"));
        p.see(ui, ctl, turn_on_first(), &[row]);
    }
    ctl.enable(ui, s.taskbar_row);
}

/// La fila, de lado a lado de la pantalla.
pub(super) fn full_bar(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    needs_the_row(ui, ctl, p, s);
    const BARS: [TopBar; 3] = [TopBar::Off, TopBar::Always, TopBar::AutoHide];
    let at = BARS.iter().position(|b| *b == s.top_bar).unwrap_or(0);
    let names = [t!("Apagada", "Off"), t!("Siempre", "Always"), t!("Se esconde", "Hides itself")];
    let title = t!("Barra completa", "Full-width bar");
    let picked = p.tiles(ui, ctl, ("set.top_bar", title), &names, at, |ui, i, r| bar_preview(ui, r, BARS[i]));
    if let Some(i) = picked {
        s.top_bar = BARS[i];
    }
    p.note(
        ui,
        ctl,
        t!(
            "La fila, de lado a lado de la pantalla. Si se esconde, queda una raya fina: lleve el puntero al borde de arriba y baja.",
            "The row, from one side of the screen to the other. When it hides, a thin line stays: move the pointer to the top edge and it comes down."
        ),
    );
    ctl.enable(ui, true);
}

/// La fila a lo ancho, como queda en la pantalla.
fn bar_preview(ui: &mut Ui, r: Rect, bar: TopBar) {
    desk(ui, r);
    ui.c.clip(r);
    let ink = Color::white(0.85);
    if bar == TopBar::AutoHide {
        // La barra que baja, y la raya que queda.
        ui.c.fill_rect(Rect::new(r.x, r.y, r.w, 9.0), Color::black(0.35));
        ui.c.fill_rect(Rect::new(r.x, r.y, r.w, 2.5), Color::black(1.0));
    } else if bar == TopBar::Always {
        ui.c.fill_rect(Rect::new(r.x, r.y, r.w, 9.0), Color::black(1.0));
        for x in [r.x + 9.0, r.right() - 21.0, r.right() - 15.0, r.right() - 9.0] {
            ui.c.fill_circle(Point::new(x, r.y + 4.5), 1.5, ink);
        }
    } else {
        ui.c.fill_rrect(
            Rect::from_center(Point::new(r.center().x, r.y), r.w * 0.4, 18.0),
            5.0,
            Color::black(1.0),
        );
    }
    ui.c.unclip();
}

/// Cómo se entra en los paneles de la fila y cómo se vuelve.
pub(super) fn panels(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    needs_the_row(ui, ctl, p, s);
    let more = [
        "",
        "",
        t!("Un panel es más alto que las páginas. Al volver, el notch se encoge y el puntero puede quedar fuera: esto es lo que espera antes de cerrarse.", "A panel is taller than the pages. When you go back, the notch shrinks and the pointer may end up outside it: this is how long it waits before closing."),
        t!("Apagado, un clic en una red o un dispositivo abre sus opciones: conectar, desconectar y si la red se conecta sola. Encendido, un clic conecta ya; el botón derecho abre las opciones.", "When off, a click on a network or a device opens its options: connect, disconnect and whether the network connects automatically. When on, a click connects at once, and a right-click opens the options."),
        "",
    ];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 5], &more);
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
    switch_row(
        ui,
        ctl,
        rows[3],
        "set.one_click_connect",
        None,
        t!("Conectar con un clic", "Connect with one click"),
        Some(t!("Redes Wi-Fi y sonido Bluetooth", "Wi-Fi networks and Bluetooth audio")),
        &mut s.one_click_connect,
    );
    let slot = row(
        ui,
        rows[4],
        None,
        t!("Colores del panel de red", "Network panel colours"),
        Some(t!("Wi-Fi y Bluetooth", "Wi-Fi and Bluetooth")),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = RadioColors::ALL.map(|c| match c {
        RadioColors::Own => t!("Azul y violeta", "Blue and purple"),
        RadioColors::Blue => t!("Todo azul", "All blue"),
        RadioColors::Theme => t!("Como Rusty Files", "Like Rusty Files"),
    });
    let at = RadioColors::ALL.iter().position(|c| *c == s.radio_colors).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.radio_colors"), slot, &names, at) {
        s.radio_colors = RadioColors::ALL[i];
    }
    ctl.enable(ui, true);
}
