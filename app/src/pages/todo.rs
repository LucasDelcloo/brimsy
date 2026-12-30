//! La página To-do (spec del planificador, 6.1): el contador de hoy, el
//! campo para apuntar al vuelo y las tareas de hoy y las atrasadas, con
//! check. La fila de una tarea (`entry_row`) la comparte el planificador.

use crate::commands::{Command, TodoCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::rows::{even, RowLook, SoftRows};
use crate::state::AppState;
use crate::ui::{wid, wid_in, PillStyle, Ui, WidgetId};
use notchi_core::datetime::Date;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::memo::Memo;
use notchi_core::todo::{fmt_due, fmt_time, parse_quick_add, DayEntry, EntrySource, EntryState, ListColor, MAX_OPEN, MAX_TITLE};

// Textos de la interfaz (en español, D111).
const TODAY: Text = Text::new("hoy", "today");
const ADD_PLACEHOLDER: Text = Text::new("Añadir una tarea…", "Add a task…");
const NOTHING: Text = Text::new("Nada para hoy", "Nothing for today");
const FULL: Text = Text::new("Lleno", "Full");
const PLANNER: Text = Text::new("Calendario", "Calendar");
// Lo que pide el segundo clic del cubo: va en los 64 dp de la derecha.
const SURE: Text = Text::new("¿Eliminar?", "Delete?");

/// Contador, campo y filas (dp, relativos al cuerpo de 420×140).
const COUNTER: (f32, f32, f32, f32) = (40.0, 40.0, 64.0, 22.0);
const COUNTER_SIZE: f32 = 11.5;
/// Lo que queda al menos entre el contador y el campo.
const COUNTER_GAP: f32 = 12.0;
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
/// Los botones que salen al pasar el ratón: el lápiz y el cubo.
const TOOL_W: f32 = 22.0;
const TOOL_ICON: f32 = 13.0;
/// Lo que tarda el check en dibujarse, y lo que la tarea hecha se queda en su
/// sitio antes de irse con las demás hechas (s).
const TICK_S: f64 = 0.32;
const HELD_S: f64 = 0.6;
/// Un segundo clic antes de esto es el de un doble clic, no un "sí" (s).
const SURE_AFTER_S: f64 = 0.35;
/// Opacidad de una ocurrencia futura de una repetida.
const PROJECTED_ALPHA: f32 = 0.45;

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct TodoUi {
    /// Lo que se está escribiendo en el campo.
    pub add_buf: String,
    pub rows: SoftRows,
    pub tools: RowTools,
    /// El círculo de la primera sin hacer, si se ve: el que enseña la visita.
    pub open_at: Option<Point>,
    /// El contador (hechas, total) por (revisión del almacén, hoy) (O25).
    pub counter: Memo<(u64, Date), (usize, usize)>,
}

/// Una tarea recién marcada: se queda donde estaba mientras se ve el check,
/// aunque en su lista ya no salga o haya bajado con las hechas.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    list: WidgetId,
    id: u64,
    day: Date,
    /// Su puesto en la lista.
    at: usize,
    since: f64,
    title: String,
    time: Option<u16>,
    color: ListColor,
}

/// Lo que se está haciendo con una fila: marcarla, cambiarle el nombre o
/// eliminarla. Una fila es la de una lista (`WidgetId`) y una tarea.
#[derive(Debug, Default)]
pub struct RowTools {
    held: Vec<Held>,
    /// El título de antes, para devolverlo con Escape.
    renaming: Option<(WidgetId, u64, String)>,
    name_buf: String,
    /// El cubo pulsado una vez, y cuándo.
    sure: Option<(WidgetId, u64, f64)>,
}

/// Las tareas recién marcadas de una lista, para ponerlas en su sitio.
pub struct HeldRows(Vec<Held>);

impl RowTools {
    /// Las de `lists` que siguen en su sitio. Suelta las que ya cumplieron.
    pub fn held(&mut self, ui: &mut Ui, lists: &[WidgetId]) -> HeldRows {
        let now = ui.now;
        self.held.retain(|h| now - h.since < HELD_S);
        let mine: Vec<Held> = self.held.iter().filter(|h| lists.contains(&h.list)).cloned().collect();
        if !mine.is_empty() {
            ui.request_anim();
        }
        HeldRows(mine)
    }

    fn since(&self, row: (WidgetId, u64)) -> Option<f64> {
        self.held.iter().find(|h| (h.list, h.id) == row).map(|h| h.since)
    }
}

impl HeldRows {
    /// Los días en que hay alguna.
    pub fn days(&self) -> impl Iterator<Item = Date> + '_ {
        self.0.iter().map(|h| h.day)
    }

    /// Las devuelve a su puesto en `entries`, la lista del día `day`.
    pub fn put_back<'a>(&'a self, entries: &mut Vec<DayEntry<'a>>, day: Date) {
        for h in self.0.iter().filter(|h| h.day == day) {
            entries.retain(|e| e.source != EntrySource::Task(h.id));
            let e = DayEntry {
                source: EntrySource::Task(h.id),
                title: &h.title,
                time: h.time,
                color: h.color,
                state: EntryState::Done,
            };
            entries.insert(h.at.min(entries.len()), e);
        }
    }
}

/// La lista en la que va una fila: `key` separa los ids de los widgets de
/// cada una, y `day` es su día (`today`, el de hoy).
#[derive(Clone, Copy)]
pub struct RowList {
    pub key: WidgetId,
    pub today: Date,
    pub day: Date,
    pub size: f32,
}

/// Lo que se hizo con una fila este frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct RowResp {
    /// Clic en el título.
    pub opened: bool,
    /// Con el botón pulsado sobre el título: cuánto se movió el puntero
    /// (para arrastrar la fila, D74).
    pub drag: Option<(f32, f32)>,
}

/// La fila `at` de `list`: el check del color de su lista, el título (tachado
/// si está hecha) y a la derecha la hora, o la fecha en rojo si está atrasada.
/// Bajo el puntero, la hora deja sitio al lápiz y al cubo.
pub fn entry_row(
    ui: &mut Ui,
    list: &RowList,
    at: usize,
    e: &DayEntry,
    look: &RowLook,
    tools: &mut RowTools,
    cmds: &mut Vec<Command>,
) -> RowResp {
    let r = look.r;
    let EntrySource::Task(id) = e.source;
    let row = (list.key, id);
    let check_r = Rect::new(r.x, r.y, CHECK_W, r.h);
    let title_r = Rect::new(r.x + CHECK_W, r.y, (r.w - CHECK_W - LABEL_W).max(0.0), r.h);
    let label_r = Rect::new(r.right() - LABEL_W, r.y, LABEL_W, r.h);
    let done = e.state == EntryState::Done;
    // Una ocurrencia futura de una repetida: atenuada y sin check (D69).
    let projected = e.state == EntryState::Projected;
    let fade = if projected { PROJECTED_ALPHA } else { 1.0 };
    // El check que se está dibujando, de 0 a 1.
    let tick = tools.since(row).map_or(1.0, |t0| ((ui.now - t0) / TICK_S).clamp(0.0, 1.0) as f32);

    let check = if projected {
        Default::default()
    } else {
        ui.button(wid_in(list.key, ".check", id), look.seen(check_r))
    };
    let color = e.color.color();
    let icon_color = if check.hovered { color } else { color.mul_alpha(0.85 * fade) };
    draw_check(ui, check_r.center(), done, tick, icon_color.mul_alpha(look.shown));
    if check.clicked {
        cmds.extend(check_cmd(e, list.day));
        tools.held.retain(|h| (h.list, h.id) != row);
        if !done && !ui.input.calm {
            tools.held.push(Held {
                list: list.key,
                id,
                day: list.day,
                at,
                since: ui.now,
                title: e.title.to_string(),
                time: e.time,
                color: e.color,
            });
            ui.request_repaint();
        }
    }

    if tools.renaming.as_ref().is_some_and(|(l, i, _)| (*l, *i) == row) {
        let field = Rect::new(r.x + CHECK_W, r.y, r.w - CHECK_W, r.h);
        rename(ui, row, field, tools, cmds);
        return RowResp::default();
    }

    let title = ui.button(wid_in(list.key, ".title", id), look.seen(title_r));
    let struck = if done { ((tick - 0.2) / 0.8).clamp(0.0, 1.0) } else { 0.0 };
    let text = Color::lerp(palette::TEXT.mul_alpha(fade), palette::TEXT_DIM, struck).mul_alpha(look.alpha);
    let st = TextStyle::new(list.size).color(text);
    let text_r = Rect::new(title_r.x + 2.0, title_r.y, (title_r.w - 4.0).max(0.0), title_r.h);
    look.text(ui, text_r, |ui, r| {
        ui.c.text(e.title, r, &st);
        if struck > 0.0 {
            let (w, _) = ui.c.measure(e.title, &st, r.w);
            let y = r.center().y;
            let to = r.x + w.min(r.w) * ease_out(struck);
            ui.c.line(Point::new(r.x, y), Point::new(to, y), text, 1.0);
        }
    });

    let hot = !projected && title.drag.is_none() && ui.hovered(look.seen(r));
    let on = ui.fade_in(wid_in(list.key, ".tools", id), hot);
    let (label, label_color) = match e.state {
        EntryState::Overdue(d) => (fmt_due(d, list.today), palette::RED),
        _ => (e.time.map(fmt_time).unwrap_or_default(), palette::TEXT_DIM.mul_alpha(fade)),
    };
    if !label.is_empty() && on < 1.0 {
        let color = label_color.mul_alpha(look.shown * (1.0 - on));
        ui.c.text(&label, label_r, &TextStyle::new(LABEL_SIZE).color(color).right());
    }
    if hot {
        row_tools(ui, row, e, label_r, look, on, tools, cmds);
    } else if tools.sure.is_some_and(|(l, i, _)| (l, i) == row) {
        tools.sure = None;
    }
    RowResp {
        opened: title.clicked,
        drag: title.drag,
    }
}

/// Sale rápido y frena.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// El círculo de una tarea en `c`. Al marcarla (`tick` de 0 a 1), el check se
/// traza, el círculo da un pequeño salto y de él sale un anillo.
fn draw_check(ui: &mut Ui, c: Point, done: bool, tick: f32, color: Color) {
    let at = Rect::from_center(c, CHECK_ICON, CHECK_ICON);
    if !done || tick >= 1.0 {
        ui.c.icon(if done { Icon::CheckCircle } else { Icon::Circle }, at, color);
        return;
    }
    let out = ease_out(tick);
    ui.c.stroke_circle(c, CHECK_ICON / 2.0 + 4.0 * out, color.mul_alpha(0.6 * (1.0 - tick)), 1.4);
    let outer = ui.c.save_transform();
    ui.c.scale_about(c, 1.0 + 0.16 * (tick * std::f32::consts::PI).sin());
    ui.c.icon(Icon::Circle, at, color);
    // El mismo trazo que `Icon::CheckCircle`, de un extremo al otro.
    let s = CHECK_ICON / 24.0;
    let p = [(8.0, 12.3), (10.8, 15.1), (16.3, 9.5)].map(|(x, y)| Point::new(at.x + x * s, at.y + y * s));
    let mut left = out * (p[0].dist(p[1]) + p[1].dist(p[2]));
    for (a, b) in [(p[0], p[1]), (p[1], p[2])] {
        let len = a.dist(b);
        let k = (left / len).clamp(0.0, 1.0);
        if k > 0.0 {
            let to = Point::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k);
            ui.c.line(a, to, color, crate::icons::STROKE * s);
        }
        left -= len;
    }
    ui.c.restore_transform(outer);
}

/// El lápiz y el cubo de una fila, en `r`. El cubo pregunta: el segundo clic
/// elimina, y al irse el puntero se olvida.
#[allow(clippy::too_many_arguments)]
fn row_tools(
    ui: &mut Ui,
    row: (WidgetId, u64),
    e: &DayEntry,
    r: Rect,
    look: &RowLook,
    on: f32,
    tools: &mut RowTools,
    cmds: &mut Vec<Command>,
) {
    let alpha = on * look.shown;
    let trash = wid_in(row.0, ".delete", row.1);
    if let Some(since) = tools.sure.filter(|(l, i, _)| (*l, *i) == row).map(|s| s.2) {
        let pill = r.inset(0.0, 1.0);
        let resp = ui.button(trash, look.seen(pill));
        let fill = if resp.hovered { 0.34 } else { 0.24 };
        ui.c.fill_rrect(pill, pill.h / 2.0, palette::RED.with_alpha(fill * alpha));
        let st = TextStyle::new(LABEL_SIZE).weight(Weight::Semibold).center();
        ui.c.text(&SURE, pill, &st.color(palette::RED.mul_alpha(alpha)));
        if resp.clicked && ui.now - since > SURE_AFTER_S {
            tools.sure = None;
            cmds.push(Command::Todo(TodoCmd::Delete(row.1)));
        }
        return;
    }
    let at = |i: f32| Rect::from_center(Point::new(r.right() - TOOL_W * (i + 0.5), r.center().y), TOOL_W, r.h.min(TOOL_W));
    let dim = palette::TEXT_DIM.mul_alpha(alpha);
    let pencil = ui.icon_button(wid_in(row.0, ".rename", row.1), at(1.0), Icon::Pencil, dim, TOOL_ICON);
    if pencil.clicked {
        tools.renaming = Some((row.0, row.1, e.title.to_string()));
        tools.name_buf = e.title.to_string();
        ui.focus_field(wid_in(row.0, ".name", row.1), e.title, MAX_TITLE);
    }
    if ui.icon_button(trash, at(0.0), Icon::Trash, dim, TOOL_ICON).clicked {
        tools.sure = Some((row.0, row.1, ui.now));
        ui.request_repaint();
    }
}

/// El campo con el nombre de una tarea, en su propia fila. Lo escrito se
/// guarda al momento, así que un clic fuera o cerrar el notch no lo pierde;
/// Escape, o dejarlo vacío, devuelve el de antes.
fn rename(ui: &mut Ui, row: (WidgetId, u64), r: Rect, tools: &mut RowTools, cmds: &mut Vec<Command>) {
    let Some((_, id, before)) = tools.renaming.clone() else { return };
    let f = ui.text_field(wid_in(row.0, ".name", id), r, &mut tools.name_buf, &before, MAX_TITLE);
    if f.changed || f.cancelled {
        let keep = f.cancelled || tools.name_buf.trim().is_empty();
        let title = if keep { before } else { tools.name_buf.clone() };
        cmds.push(Command::Todo(TodoCmd::SetTitle(id, title)));
    }
    if f.submitted {
        ui.blur();
    }
    if f.submitted || !f.focused {
        tools.renaming = None;
        ui.request_repaint();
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

/// Qué tarea hay en cada fila.
pub fn row_ids(entries: &[DayEntry]) -> Vec<u64> {
    let id = |e: &DayEntry| {
        let EntrySource::Task(id) = e.source;
        id
    };
    entries.iter().map(id).collect()
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |(x, y, w, h): (f32, f32, f32, f32)| Rect::new(body.x + x, body.y + y, w, h);
    let today = Date::of(&st.local);
    let mut cmds = Vec::new();

    // Con 200 abiertas no cabe otra: el contador lo dice y el campo conserva
    // lo escrito (D72).
    let full = st.store.todo.open_count() >= MAX_OPEN;
    let (count, ink) = if full {
        (format!("{FULL} ({MAX_OPEN})"), palette::RED)
    } else {
        let todo = &st.store.todo;
        let (done, total) = *st.ui.todo.counter.get((st.store_rev, today), || todo.counter(today));
        (format!("{done}/{total} {TODAY}"), palette::TEXT_DIM)
    };
    let counter = TextStyle::new(COUNTER_SIZE).color(ink);
    let (count_w, _) = ui.c.measure(&count, &counter, FIELD.2);
    ui.c.text(
        &count,
        at((COUNTER.0, COUNTER.1, COUNTER.2.max(count_w + 2.0), COUNTER.3)),
        &counter,
    );
    // "10/12 vandaag" es más largo que "10/12 hoy": el campo le deja sitio.
    let field_x = FIELD.0.max((COUNTER.0 + count_w + COUNTER_GAP).ceil());
    let field = (field_x, FIELD.1, FIELD.0 + FIELD.2 - field_x, FIELD.3);

    // Apuntar al vuelo: a hoy, o a "No date" si empieza por `-`; el campo
    // se queda listo para la siguiente.
    let field = ui.text_field(wid("todo.add"), at(field), &mut st.ui.todo.add_buf, &ADD_PLACEHOLDER, MAX_TITLE);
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
    let list = RowList {
        key: wid("todo"),
        today,
        day: today,
        size: ROW_SIZE,
    };
    let held = st.ui.todo.tools.held(ui, &[list.key]);
    let mut entries = st.store.todo.today_view(today);
    held.put_back(&mut entries, today);
    if entries.is_empty() {
        let st = TextStyle::new(EMPTY_SIZE).color(palette::TEXT_DIM).center();
        ui.c.text(&NOTHING, rows, &st);
    }
    let edges = even(entries.len(), ROW_H);
    st.ui.todo.rows.arrange(&row_ids(&entries), &edges, ui.now);
    let view = st.ui.todo.rows.begin(ui, rows, ROW_H, &edges, |_| true);
    st.ui.todo.open_at = None;
    for (i, e) in entries.iter().enumerate() {
        let Some(look) = view.row(i) else { continue };
        let resp = entry_row(ui, &list, i, e, &look, &mut st.ui.todo.tools, &mut cmds);
        let circle = Point::new(look.r.x + CHECK_W / 2.0, look.r.center().y);
        if matches!(e.state, EntryState::Open | EntryState::Overdue(_)) && rows.contains(circle) {
            st.ui.todo.open_at.get_or_insert(circle);
        }
        let EntrySource::Task(id) = e.source;
        // El título abre el planificador con la tarea en el editor.
        if resp.opened {
            cmds.push(Command::OpenPlanner(Some(id)));
        }
    }
    view.end(ui);
    st.cmds.extend(cmds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_just_checked_keeps_its_place() {
        let day = Date {
            year: 2026,
            month: 12,
            day: 24,
        };
        let entry = |id, state| DayEntry {
            source: EntrySource::Task(id),
            title: "x",
            time: None,
            color: ListColor::ALL[0],
            state,
        };
        let held = HeldRows(vec![Held {
            list: 7,
            id: 2,
            day,
            at: 1,
            since: 0.0,
            title: "Two".into(),
            time: None,
            color: ListColor::ALL[0],
        }]);
        // Hecha, había bajado al final.
        let mut rows = vec![entry(1, EntryState::Open), entry(3, EntryState::Open), entry(2, EntryState::Done)];
        held.put_back(&mut rows, day);
        assert_eq!(row_ids(&rows), [1, 2, 3]);
        assert_eq!((rows[1].title, rows[1].state), ("Two", EntryState::Done));
        // "Sin fecha" ya no la tiene: vuelve, aunque quede sola.
        let mut rows = Vec::new();
        held.put_back(&mut rows, day);
        assert_eq!(row_ids(&rows), [2]);
        // Otro día no la recibe.
        let mut rows = Vec::new();
        held.put_back(&mut rows, day.add_days(1));
        assert!(rows.is_empty());
    }
}
