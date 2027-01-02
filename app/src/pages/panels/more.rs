//! El panel de la flecha: lo que se busca a menudo y no tiene icono propio en la
//! fila. Botones rápidos con su nombre, el brillo, el modo de energía y los
//! iconos de los programas de fondo. Todo pasa aquí mismo.

use super::*;
use crate::ui::WidgetId;
use notchi_core::panels::{gathered, Quick, Tray};

/// Un botón con su icono y su nombre debajo, y cuántos van en una fila.
const TALL: f32 = 46.0;
const ACROSS: usize = 4;
/// El título de los programas de fondo, el hueco de cada uno y sus filas.
const HEAD: f32 = 22.0;
const SLOT: f32 = 33.0;
const LINES: usize = 2;
const SCREENS: usize = 2;
/// El ancho con el que se cuentan las filas antes de dibujar: el normal.
const USUAL_W: f32 = super::super::PAGE_W - 2.0 * SIDE;

fn slots(w: f32) -> usize {
    (w / SLOT) as usize
}

fn tiles_h(d: &Data) -> f32 {
    let q = d.quick.as_ref();
    let some = |yes: bool| yes as usize;
    let n = 4
        + some(q.is_none_or(|q| q.night.is_some()))
        + some(q.is_none_or(|q| q.airplane().is_some()))
        + some(q.is_none_or(|q| q.quiet.is_some()))
        + some(d.power.as_ref().is_some_and(|p| p.limit.is_some()));
    let rows = n.div_ceil(ACROSS) as f32;
    rows * TALL + (rows - 1.0) * BETWEEN
}

fn tray_h(tray: &Option<Vec<Tray>>, open: Option<&Tray>) -> f32 {
    match tray {
        Some(t) if t.is_empty() => 0.0,
        Some(t) => GAP + HEAD + gathered(t, open).len().div_ceil(slots(USUAL_W)).min(LINES) as f32 * SLOT,
        // Sin quien los cuente (otro programa los oye antes), un botón que los abre donde estén.
        None => GAP + PILL,
    }
}

pub fn height(d: &Data, ui: &PanelsUi) -> f32 {
    let p = d.power.as_ref();
    let bright = p.is_some_and(|p| p.brightness.is_some()) as usize + p.map_or(0, |p| p.screens.len().min(SCREENS));
    let bright = if bright > 0 { BETWEEN + bright as f32 * ROW } else { 0.0 };
    let modes = if p.is_some_and(|p| p.mode.is_some()) {
        BETWEEN + MODES
    } else {
        0.0
    };
    tiles_h(d) + bright + modes + tray_h(&d.tray, ui.crowd.as_ref())
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let tall = tiles_h(&st.panels);
    let top = Rect::new(area.x, area.y, area.w, tall);
    let q = st.panels.quick.clone().unwrap_or_default();
    if st.ui.panels.projecting {
        project(ui, st, top, &q);
    } else {
        tiles(ui, st, top, &q);
    }
    let mut y = top.bottom();
    let p = st.panels.power.clone().unwrap_or_default();
    if p.brightness.is_some() || !p.screens.is_empty() {
        y += BETWEEN;
        if let Some(b) = p.brightness {
            own_screen(ui, st, Rect::new(area.x, y, area.w, ROW), b, !p.screens.is_empty());
            y += ROW;
        }
        for (i, s) in p.screens.iter().take(SCREENS).enumerate() {
            other_screen(ui, st, Rect::new(area.x, y, area.w, ROW), i, s);
            y += ROW;
        }
    }
    if let Some(mode) = p.mode {
        modes(ui, st, Rect::new(area.x, y + BETWEEN, area.w, MODES), mode);
        y += BETWEEN + MODES;
    }
    let rest = Rect::new(area.x, y + GAP, area.w, area.bottom() - y - GAP);
    match st.panels.tray.clone() {
        Some(all) if !all.is_empty() => tray(ui, st, rest, &all),
        Some(_) => {}
        None => {
            let label = t!("Mostrar los iconos ocultos", "Show the hidden icons");
            let w = ui.pill_width(label, false, true);
            let r = Rect::new(rest.center().x - w / 2.0, rest.y, w, PILL);
            if ui.pill(wid("panel.hidden"), r, label, None, PillStyle::Utility).clicked {
                st.cmd(Command::HiddenIcons);
            }
        }
    }
}

/// Un botón rápido: su dibujo, su nombre, su color si está encendido y lo que
/// hace; sin nada que hacer, enseña las pantallas.
struct Tile {
    icon: Icon,
    label: &'static str,
    tip: Option<&'static str>,
    lit: Option<Color>,
    what: Option<Command>,
}

fn tiles(ui: &mut Ui, st: &mut AppState, r: Rect, q: &Quick) {
    let tile = |icon, label, lit: Option<Color>, what| Tile {
        icon,
        label,
        tip: None,
        lit,
        what: Some(what),
    };
    let ask = |d: Do| Command::Panel(d);
    let mut all = vec![tile(
        Icon::Contrast,
        t!("Modo oscuro", "Dark mode"),
        q.dark.then_some(palette::TASK_VIOLET),
        ask(Do::Dark(!q.dark)),
    )];
    if let Some(on) = q.night {
        let lit = on.then_some(palette::TASK_CORAL);
        all.push(tile(Icon::Sunset, t!("Luz nocturna", "Night light"), lit, ask(Do::Night(!on))));
    }
    // Con los avisos en el notch, Windows calla siempre: cuenta lo del notch.
    if let Some(on) = q.quiet.and(st.quiet()) {
        let icon = if on { Icon::MoonFill } else { Icon::Moon };
        let lit = on.then_some(palette::BLUE);
        all.push(Tile {
            tip: Some(t!("Los avisos se guardan sin enseñarse", "Notifications are kept without showing")),
            ..tile(icon, t!("No molestar", "Do not disturb"), lit, ask(Do::Quiet(!on)))
        });
    }
    let awake = st.awake;
    all.push(Tile {
        tip: Some(match awake {
            true => t!(
                "El PC sigue despierto hasta que lo quites",
                "The PC stays awake until you turn this off"
            ),
            false => t!("Mantener el PC despierto", "Keep the PC awake"),
        }),
        ..tile(
            Icon::Coffee,
            t!("Despierto", "Stay awake"),
            awake.then_some(palette::TASK_SUN),
            Command::KeepAwake(!awake),
        )
    });
    if let Some(on) = q.airplane() {
        let lit = on.then_some(palette::CYAN);
        all.push(tile(Icon::Plane, t!("Modo avión", "Airplane mode"), lit, ask(Do::Airplane(!on))));
    }
    all.push(Tile {
        what: None,
        ..tile(Icon::Project, t!("Proyectar", "Project"), None, Command::HiddenIcons)
    });
    all.push(tile(Icon::Scissors, t!("Recortar", "Snip"), None, Command::OpenUri(Uri::Snip)));
    if let Some(on) = st.panels.power.as_ref().and_then(|p| p.limit) {
        let waiting = st.limit_ask == LimitAsk::Waiting;
        all.push(Tile {
            tip: Some(match st.limit_ask {
                LimitAsk::Waiting => t!("Esperando el permiso de Windows…", "Waiting for Windows' permission…"),
                LimitAsk::Failed => t!("No se pudo cambiar", "It could not be changed"),
                LimitAsk::No if on => t!(
                    "La carga para en el 80 %. Windows pide permiso para cambiarlo",
                    "Charging stops at 80%. Windows asks for permission to change it"
                ),
                LimitAsk::No => t!(
                    "Parar la carga en el 80 %. Windows pide permiso",
                    "Stop charging at 80%. Windows asks for permission"
                ),
            }),
            what: (!waiting).then_some(Command::ChargeLimit(!on)),
            ..tile(
                Icon::Shield,
                t!("Límite de carga", "Charge limit"),
                on.then_some(palette::TASK_MINT),
                Command::ChargeLimit(!on),
            )
        });
    }
    let rows = all.len().div_ceil(ACROSS);
    let n = all.len();
    for (i, t) in all.into_iter().enumerate() {
        let row = i / ACROSS;
        // Una fila a medias se reparte el ancho entero.
        let across = if row + 1 == rows { n - row * ACROSS } else { ACROSS };
        let w = (r.w - BETWEEN * (across - 1) as f32) / across as f32;
        let b = Rect::new(
            r.x + (i % ACROSS) as f32 * (w + BETWEEN),
            r.y + row as f32 * (TALL + BETWEEN),
            w,
            TALL,
        );
        let id = wid_n("panel.quick", wid(t.label));
        let clicked = tile_face(ui, id, b, t.icon, t.label, t.lit);
        if let Some(text) = t.tip {
            crate::tips::tip(ui, id, b, || text.into());
        }
        if !clicked {
            continue;
        }
        match t.what {
            Some(what) => st.cmd(what),
            None if matches!(t.icon, Icon::Project) => {
                st.ui.panels.projecting = true;
                ui.request_repaint();
            }
            None => {}
        }
    }
}

fn tile_face(ui: &mut Ui, id: WidgetId, r: Rect, icon: Icon, label: &str, lit: Option<Color>) -> bool {
    let (clicked, ink) = key(ui, id, r, lit);
    let c = Point::new(r.center().x, r.y + 16.0);
    ui.c.icon(icon, Rect::from_center(c, 17.0, 17.0), ink);
    let text = if lit.is_some() { palette::TEXT } else { palette::TEXT_DIM };
    let tr = Rect::new(r.x + 3.0, r.y + 27.0, r.w - 6.0, 14.0);
    ui.c.text(label, tr, &line(10.5).color(text).center());
    clicked
}

/// En qué pantallas se ve, en el sitio de los botones. Sin una segunda, lo dice
/// y ofrece buscarla sin cable: eso solo lo sabe hacer la ventana de Windows.
fn project(ui: &mut Ui, st: &mut AppState, r: Rect, q: &Quick) {
    let back = Rect::new(r.x, r.y, 28.0, 28.0);
    if ui
        .icon_button(wid("panel.project.back"), back, Icon::ChevronLeft, palette::TEXT_DIM, 14.0)
        .clicked
    {
        st.ui.panels.projecting = false;
        ui.request_repaint();
    }
    let title = Rect::new(back.right() + BETWEEN, back.y, 160.0, back.h);
    ui.c.text(t!("Proyectar", "Project"), title, &strong(13.0));
    let below = Rect::new(r.x, r.bottom() - TALL, r.w, TALL);
    let Some(now) = q.show else {
        let label = t!("Buscar sin cable", "Look for wireless");
        let w = ui.pill_width(label, false, true);
        let pill = Rect::new(below.right() - w, below.center().y - PILL / 2.0, w, PILL);
        let id = wid("panel.project.cast");
        if ui.pill_button(id, pill, label, None, palette::SURFACE, palette::TEXT_DIM).clicked {
            st.cmd(Command::OpenUri(Uri::Cast));
        }
        let text = Rect::new(below.x + 4.0, below.y, below.w - w - 14.0, below.h);
        let none = t!("No hay una segunda pantalla", "No second screen connected");
        ui.c.text(none, text, &line(12.0).color(palette::TEXT_DIM));
        return;
    };
    let all = [
        (Show::Pc, t!("Solo el PC", "PC only")),
        (Show::Same, t!("Duplicar", "Duplicate")),
        (Show::Wide, t!("Ampliar", "Extend")),
        (Show::Other, t!("Solo la segunda", "Second only")),
    ];
    let w = (below.w - BETWEEN * 3.0) / 4.0;
    for (i, (show, label)) in all.into_iter().enumerate() {
        let b = Rect::new(below.x + i as f32 * (w + BETWEEN), below.y, w, below.h);
        let lit = (show == now).then_some(palette::BLUE);
        let (clicked, ink) = key(ui, wid_n("panel.project", i as u64), b, lit);
        ui.c.text(label, b.inset(4.0, 0.0), &strong(11.0).color(ink).center());
        if clicked && show != now {
            st.cmd(Command::Panel(Do::Show(show)));
        }
    }
}

/// Los programas de fondo: un clic hace lo que haría en la barra de tareas, y
/// el derecho abre el menú de cada uno.
fn tray(ui: &mut Ui, st: &mut AppState, r: Rect, all: &[Tray]) {
    ui.c.line(
        Point::new(r.x, r.y - GAP / 2.0),
        Point::new(r.right(), r.y - GAP / 2.0),
        Color::white(0.08),
        1.0,
    );
    let title = t!("Programas de fondo", "Background programs");
    let head = Rect::new(r.x, r.y, r.w, HEAD - 2.0);
    ui.c.text(title, head, &strong(11.5).color(palette::TEXT_DIM));
    let across = slots(r.w);
    let w = r.w / across as f32;
    let open = st.ui.panels.crowd.clone();
    for (i, (t, many)) in gathered(all, open.as_ref()).into_iter().take(across * LINES).enumerate() {
        let b = Rect::new(r.x + (i % across) as f32 * w, r.y + HEAD + (i / across) as f32 * SLOT, w, SLOT);
        let face = Rect::from_center(b.center(), 30.0, 30.0);
        let id = wid_n("panel.tray", t.key);
        let resp = ui.button(id, b);
        if resp.pressed || resp.hovered {
            let fill = if resp.pressed {
                palette::SURFACE_PRESSED
            } else {
                palette::SURFACE_HOVER
            };
            ui.c.fill_rrect(face, 8.0, fill);
        }
        let name = notchi_core::panels::one_line(&t.tip);
        app_icon(ui, st, &t.icon, &name, b.center(), 17.0, COLORS[i % COLORS.len()], 1.0);
        if !name.is_empty() {
            crate::tips::tip(ui, id, b, || name.clone());
        }
        // El número está encima del icono: su clic es solo suyo.
        let shown = open.as_ref().is_some_and(|o| o.alike(t));
        // Muchos programas solo se abren con dos clics: el segundo también cuenta.
        let twice = ui.input.doubled == Some(id);
        if many > 0 && count(ui, t.key, b.center(), many, shown) {
            st.ui.panels.crowd = if shown { None } else { Some(t.clone()) };
            ui.request_repaint();
        } else if resp.clicked || resp.rclicked || twice {
            st.cmd(Command::Panel(Do::Tray(t.key, resp.rclicked)));
        }
    }
}

/// Cuántos hay como este, en su esquina; `true` si se pulsa, para verlos todos
/// o volver a juntarlos.
fn count(ui: &mut Ui, key: u64, icon: Point, n: usize, open: bool) -> bool {
    let style = strong(9.0).center();
    let text = n.to_string();
    let w = (ui.c.measure(&text, &style, 40.0).0 + 7.0).max(13.0);
    let r = Rect::from_center(Point::new(icon.x + 10.0, icon.y - 8.5), w, 13.0);
    let (id, hit) = (wid_n("panel.tray.count", key), r.inset(-2.0, -2.0));
    let resp = ui.button(id, hit);
    let fill = if open || resp.hovered {
        palette::BLUE
    } else {
        Color::hex(0x5A5A60)
    };
    ui.own_colors(|ui, _| {
        ui.c.fill_rrect(r.inset(-1.5, -1.5), 8.0, Color::black(0.55));
        ui.c.fill_rrect(r, 6.5, fill);
        ui.c.text(&text, r, &style.color(Color::white(1.0)));
    });
    crate::tips::tip(ui, id, hit, || match open {
        true => t!("Juntarlos", "Group them").into(),
        false => t!("Verlos todos", "Show them all").into(),
    });
    resp.clicked
}

/// Si `id` es uno de estos iconos: el clic derecho es suyo.
pub fn is_tray(id: WidgetId, d: &Data) -> bool {
    d.tray.iter().flatten().any(|t| wid_n("panel.tray", t.key) == id)
}
