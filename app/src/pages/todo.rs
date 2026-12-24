//! La página To-do (spec del planificador, 6.1): el contador de hoy, el
//! campo para apuntar al vuelo y las tareas de hoy y las atrasadas, con
//! check. La fila de una tarea (`entry_row`) la comparte el planificador.

use crate::commands::{Command, TodoCmd};
use crate::gfx::TextStyle;
use crate::icons::Icon;
use crate::rows::{even, RowLook, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_in, PillStyle, Ui, WidgetId};
use notchi_core::datetime::Date;
use notchi_core::geom::{palette, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::memo::Memo;
use notchi_core::todo::{fmt_due, fmt_time, parse_quick_add, DayEntry, EntrySource, EntryState, MAX_OPEN, MAX_TITLE};

// Textos de la interfaz (en español, D111).
const TODAY: Text = Text::new("hoy", "today");
const ADD_PLACEHOLDER: Text = Text::new("Añadir una tarea…", "Add a task…");
const NOTHING: Text = Text::new("Nada para hoy", "Nothing for today");
const FULL: Text = Text::new("Lleno", "Full");
const PLANNER: Text = Text::new("Calendario", "Calendar");

/// Contador, campo y filas (dp, relativos al cuerpo de 420×140).
const COUNTER: (f32, f32, f32, f32) = (40.0, 40.0, 64.0, 22.0);
const COUNTER_SIZE: f32 = 11.5;
const FIELD: (f32, f32, f32, f32) = (108.0, 40.0, 164.0, 22.0);
const PLANNER_PILL: (f32, f32, f32, f32) = (278.0, 40.0, 102.0, 22.0);
const ROWS: (f32, f32, f32, f32) = (40.0, 66.0, 340.0, 60.0);
const ROW_H: f32 = 20.0;
const ROW_SIZE: f32 = 12.5;
const EMPTY_SIZE: f32 = 12.0;

/// Fila de una tarea: zona del check a la izquierda, ancho de la etiqueta de
/// la derecha (hora o fecha de una atrasada) y su tamaño.
const CHECK_W: f32 = 20.0;
const CHECK_ICON: f32 = 14.0;
const LABEL_W: f32 = 64.0;
const LABEL_SIZE: f32 = 11.0;
/// Opacidad de una ocurrencia futura de una repetida.
const PROJECTED_ALPHA: f32 = 0.45;

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct TodoUi {
    /// Lo que se está escribiendo en el campo.
    pub add_buf: String,
    pub rows: SoftRows,
    /// El contador (hechas, total) por (revisión del almacén, hoy) (O25).
    pub counter: Memo<(u64, Date), (usize, usize)>,
}

/// Lo que se hizo con una fila este frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct RowResp {
    /// Clic en el check.
    pub toggled: bool,
    /// Clic en el título.
    pub opened: bool,
    /// Con el botón pulsado sobre el título: cuánto se movió el puntero
    /// (para arrastrar la fila, D74).
    pub drag: Option<(f32, f32)>,
}

/// Una fila de tarea: el check del color de su lista, el título (tachado si
/// está hecha) y a la derecha la hora, o la fecha en rojo si está atrasada.
/// `key` separa los ids de los widgets de cada lista.
pub fn entry_row(ui: &mut Ui, key: WidgetId, e: &DayEntry, look: &RowLook, today: Date, size: f32) -> RowResp {
    let r = look.r;
    let EntrySource::Task(id) = e.source;
    let check_r = Rect::new(r.x, r.y, CHECK_W, r.h);
    let title_r = Rect::new(r.x + CHECK_W, r.y, (r.w - CHECK_W - LABEL_W).max(0.0), r.h);
    let label_r = Rect::new(r.right() - LABEL_W, r.y, LABEL_W, r.h);
    let done = e.state == EntryState::Done;
    // Una ocurrencia futura de una repetida: atenuada y sin check (D69).
    let projected = e.state == EntryState::Projected;
    let fade = if projected { PROJECTED_ALPHA } else { 1.0 };

    let title = ui.button(wid_in(key, ".title", id), look.seen(title_r));
    let check = if projected {
        Default::default()
    } else {
        ui.button(wid_in(key, ".check", id), look.seen(check_r))
    };
    let color = e.color.color();
    let icon = if done { Icon::CheckCircle } else { Icon::Circle };
    let icon_color = if check.hovered { color } else { color.mul_alpha(0.85 * fade) };
    ui.c.icon(
        icon,
        Rect::from_center(check_r.center(), CHECK_ICON, CHECK_ICON),
        icon_color.mul_alpha(look.shown),
    );

    let text = if done { palette::TEXT_DIM } else { palette::TEXT.mul_alpha(fade) };
    let text = text.mul_alpha(look.alpha);
    let st = TextStyle::new(size).color(text);
    let text_r = Rect::new(title_r.x + 2.0, title_r.y, (title_r.w - 4.0).max(0.0), title_r.h);
    look.text(ui, text_r, |ui, r| {
        ui.c.text(e.title, r, &st);
        if done {
            let (w, _) = ui.c.measure(e.title, &st, r.w);
            let y = r.center().y;
            ui.c.line(Point::new(r.x, y), Point::new(r.x + w.min(r.w), y), text, 1.0);
        }
    });

    let (label, label_color) = match e.state {
        EntryState::Overdue(d) => (fmt_due(d, today), palette::RED),
        _ => (e.time.map(fmt_time).unwrap_or_default(), palette::TEXT_DIM.mul_alpha(fade)),
    };
    if !label.is_empty() {
        ui.c.text(
            &label,
            label_r,
            &TextStyle::new(LABEL_SIZE).color(label_color.mul_alpha(look.shown)).right(),
        );
    }
    RowResp {
        toggled: check.clicked,
        opened: title.clicked,
        drag: title.drag,
    }
}

/// Lo que hace el check de una fila del día `day`: una hecha se reabre (en
/// una repetida, se quita la marca de ese día); una abierta o atrasada se
/// marca; una ocurrencia futura no hace nada (D68, D69).
pub fn check_cmd(e: &DayEntry, day: Date) -> Option<Command> {
    let EntrySource::Task(id) = e.source;
    match e.state {
        EntryState::Done => Some(Command::Todo(TodoCmd::Uncheck(id, day))),
        EntryState::Projected => None,
        EntryState::Open | EntryState::Overdue(_) => Some(Command::Todo(TodoCmd::Check(id))),
    }
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let today = Date::of(&st.local);
    let mut cmds = Vec::new();

    // Con 200 abiertas no cabe otra: el contador lo dice y el campo conserva
    // lo escrito (D72).
    let full = st.store.todo.open_count() >= MAX_OPEN;
    if full {
        let st = TextStyle::new(COUNTER_SIZE).color(palette::RED);
        ui.c.text(&format!("{FULL} ({MAX_OPEN})"), at(COUNTER), &st);
    } else {
        let todo = &st.store.todo;
        let (done, total) = *st.ui.todo.counter.get((st.store_rev, today), || todo.counter(today));
        let counter = TextStyle::new(COUNTER_SIZE).color(palette::TEXT_DIM);
        ui.c.text(&format!("{done}/{total} {TODAY}"), at(COUNTER), &counter);
    }

    // Apuntar al vuelo: a hoy, o a "No date" si empieza por `-`; el campo
    // se queda listo para la siguiente.
    let field = ui.text_field(wid("todo.add"), at(FIELD), &mut st.ui.todo.add_buf, &ADD_PLACEHOLDER, MAX_TITLE);
    if field.submitted && !full {
        if let Some((title, no_date)) = parse_quick_add(&st.ui.todo.add_buf) {
            let date = (!no_date).then_some(today);
            cmds.push(Command::Todo(TodoCmd::Add { title, date }));
        }
        st.ui.todo.add_buf.clear();
    }

    let planner = ui.pill(
        wid("todo.planner"),
        at(PLANNER_PILL),
        &PLANNER,
        Some(Icon::Expand),
        PillStyle::Neutral,
    );
    if planner.clicked {
        cmds.push(Command::OpenPlanner(None));
    }

    let rows = at(ROWS);
    let entries = st.store.todo.today_view(today);
    if entries.is_empty() {
        let st = TextStyle::new(EMPTY_SIZE).color(palette::TEXT_DIM).center();
        ui.c.text(&NOTHING, rows, &st);
    }
    let edges = even(entries.len(), ROW_H);
    let view = st.ui.todo.rows.begin(ui, rows, ROW_H, &edges, |_| true);
    for (i, e) in entries.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let resp = entry_row(ui, wid("todo"), e, &look, today, ROW_SIZE);
        let EntrySource::Task(id) = e.source;
        if resp.toggled {
            cmds.extend(check_cmd(e, today));
        }
        // El título abre el planificador con la tarea en el editor.
        if resp.opened {
            cmds.push(Command::OpenPlanner(Some(id)));
        }
    }
    view.end(ui);
    st.cmds.extend(cmds);
}
