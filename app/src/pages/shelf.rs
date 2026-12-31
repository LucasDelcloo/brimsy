//! Página Shelf (spec del Shelf 6.1 y 6.4, D82): la fila de arriba con el
//! contador (o el nombre de la tarjeta bajo el puntero) y los botones; y la
//! tira de tarjetas que se desplaza de lado con la rueda. Como en el
//! Explorador, un clic elige y dos abren.

use crate::commands::{Command, ShelfCmd};
use crate::gfx::{Canvas, Image, TextStyle};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, PillStyle, Ui};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::row_scroll::RowScroll;
use notchi_core::shelf::{drop_label, fmt_size, path_name, title_and_kind, DropVerdict, ItemKind, PathInfo, Selection, ShelfItem};
use notchi_core::shelf_layout::{card_rect, close_rect, max_scroll, pitch, stop, thumb_rect, visible_range, STRIP, TOP_ROW, VISIBLE};
use notchi_core::shell_app::is_shell_app;
use notchi_core::t;

// Textos de la interfaz.
const ONE_ITEM: Text = Text::new("1 elemento", "1 item");
const ITEMS: Text = Text::new("elementos", "items");
const CLEAR: Text = Text::new("Quitar todo", "Remove all");
const SURE: Text = Text::new("¿Seguro?", "Sure?");
const SELECTED: Text = Text::new("elegidos", "selected");
const SELECTED_ONE: Text = Text::new("elegido", "selected");
const REMOVE: Text = Text::new("Quitar", "Remove");
const OPEN: Text = Text::new("Abrir", "Open");
const FOLDER: Text = Text::new("Carpeta", "Folder");
const MISSING: Text = Text::new("No está", "Missing");
const SHOW: Text = Text::new("Ver en su carpeta", "Show in folder");
const COPY_PATH: Text = Text::new("Copiar la ruta", "Copy path");
const COPY_PATHS: Text = Text::new("Copiar las rutas", "Copy paths");
const ZIP: Text = Text::new("Hacer un zip", "Make a zip");
const ZIPPING: Text = Text::new("Haciendo el zip…", "Making the zip…");
const COPIED: Text = Text::new("Copiado", "Copied");
const EMPTY: Text = Text::new("Suelte aquí archivos o carpetas", "Drop files or folders here");

/// Lo que hay que mover el puntero con una tarjeta pulsada para empezar a
/// sacarla (como al arrastrar una tarea en el planificador, D74).
const DRAG_START: f32 = 4.0;
/// Cuánto dura la animación de vaciar (D86).
const CLEAR_S: f64 = 0.22;
/// Cuánto suben las tarjetas al vaciar.
const CLEAR_RISE: f32 = 10.0;
/// Cuánto dura Clear armado ("Sure?") esperando el segundo clic (D82).
const CLEAR_ARM_S: f64 = 3.0;
/// Cuánto se ve "Copiado", y en qué quedó un zip.
const COPIED_S: f64 = 1.5;
const ZIPPED_S: f64 = 4.0;
/// Opacidad de una tarjeta cuyo archivo ya no está.
const MISSING_ALPHA: f32 = 0.38;

const ROW_SIZE: f32 = 11.5;
const NAME_SIZE: f32 = 10.0;
const META_SIZE: f32 = 9.0;
const PILL_H: f32 = 20.0;
const PILL_GAP: f32 = 6.0;
const TOOL_GAP: f32 = 2.0;
const TOOL_ICON: f32 = 13.0;
const CARD_RADIUS: f32 = 10.0;
const THUMB_RADIUS: f32 = 7.0;
const ICON_SIZE: f32 = 22.0;
const CLOSE_ICON: f32 = 8.0;
const EMPTY_ICON: f32 = 18.0;

/// La zona de soltar, relativa al cuerpo (D83).
const DROP_ZONE: Rect = Rect::new(30.0, 34.0, 360.0, 90.0);
const DROP_RADIUS: f32 = 14.0;
const DROP_SIZE: f32 = 12.0;

/// Cuánto tarda una tarjeta en marcarse o soltarse.
const SELECT_S: f64 = 0.14;

/// El violeta de la selección y de la zona de soltar.
pub const ACCENT: Color = palette::TASK_VIOLET;

/// Estado transitorio de la página.
#[derive(Debug, Default)]
pub struct ShelfUi {
    /// Desplazamiento de la tira.
    scroll: RowScroll,
    pub selection: Selection,
    /// Hasta cuándo un clic en Clear vacía el Shelf (0: no está armado).
    pub clear_armed_until: f64,
    /// Vaciando: cuándo empezó, las tarjetas que había y el desplazamiento.
    /// El Shelf ya está vacío; esto solo dibuja su despedida (D86).
    pub clearing: Option<(f64, Vec<ShelfItem>, f32)>,
    /// Hasta cuándo la fila de arriba dice "Copiado".
    copied_until: f64,
    /// Hay un zip en marcha.
    zipping: bool,
    /// En qué quedó el último, y hasta cuándo se dice (0: aún no se ha visto).
    zipped: Option<(ZipEnd, f64)>,
}

impl ShelfUi {
    pub fn copied(&mut self, now: f64) {
        self.copied_until = now + COPIED_S;
    }

    /// `false` si ya hay uno en marcha.
    pub fn zip_started(&mut self) -> bool {
        self.zipped = None;
        !std::mem::replace(&mut self.zipping, true)
    }

    /// Acabó. `end`: lo que queda por decir, si no salió su aviso.
    pub fn zip_done(&mut self, end: Option<ZipEnd>) {
        self.zipping = false;
        self.zipped = end.map(|e| (e, 0.0));
    }

    /// Lo que toca decir de un zip acabado. El rato cuenta desde que se ve.
    fn zip_news(&mut self, now: f64) -> Option<ZipEnd> {
        let (end, until) = self.zipped.as_mut()?;
        if *until == 0.0 {
            *until = now + ZIPPED_S;
        }
        let end = (now < *until).then_some(*end);
        if end.is_none() {
            self.zipped = None;
        }
        end
    }
}

/// En qué quedó un zip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZipEnd {
    /// Hecho y en el Estante.
    Ready,
    /// Hecho, pero en el Estante no cabe: está en su carpeta.
    Full,
    Failed,
}

impl ZipEnd {
    pub fn words(self) -> &'static str {
        match self {
            ZipEnd::Ready => t!("Zip listo", "Zip ready"),
            ZipEnd::Full => t!("Zip listo, pero el estante está lleno", "Zip ready, but the shelf is full"),
            ZipEnd::Failed => t!("No se pudo hacer el zip", "Could not make the zip"),
        }
    }
}

/// Lo que lleva hecho la animación de vaciar (0..1), o None al acabar.
fn clear_progress(started: f64, now: f64) -> Option<f32> {
    let t = now - started;
    (t < CLEAR_S).then(|| ((t / CLEAR_S) as f32).max(0.0))
}

/// La cara de una tarjeta: miniatura o icono, nombre y la línea de debajo.
fn card_face(c: &mut Canvas, card: Rect, name: &str, meta: &Meta, folder: bool, thumb: Option<&Image>) {
    let t = thumb_rect(card);
    match thumb {
        Some(img) => c.image(img, t, THUMB_RADIUS),
        None => {
            let icon = if folder { Icon::Folder } else { Icon::File };
            c.icon(icon, Rect::from_center(t.center(), ICON_SIZE, ICON_SIZE), palette::TEXT_DIM);
        }
    }
    let name_r = Rect::new(card.x + 5.0, t.bottom(), card.w - 10.0, 13.0);
    let name = if folder { name } else { title_and_kind(name).0 };
    c.text(name, name_r, &TextStyle::new(NAME_SIZE).color(palette::TEXT).center());
    let meta_r = Rect::new(card.x + 4.0, name_r.bottom() - 1.0, card.w - 8.0, 11.0);
    let style = TextStyle::new(META_SIZE).color(palette::TEXT_DIM).center();
    // El tipo, si cabe entero: el tamaño importa más.
    let long = meta.kind.as_ref().map(|k| format!("{k} · {}", meta.size));
    let long = long.filter(|l| c.measure(l, &style, 400.0).0 <= meta_r.w);
    c.text(long.as_ref().unwrap_or(&meta.size), meta_r, &style);
}

/// La línea de debajo de una tarjeta: "DOCX · 564 KB".
struct Meta {
    kind: Option<String>,
    size: String,
}

impl Meta {
    fn of(item: &ShelfItem, info: Option<&PathInfo>) -> Self {
        let sized = item.kind == ItemKind::File && matches!(info, Some(PathInfo::File(_)));
        let kind = sized.then(|| title_and_kind(&path_name(&item.path)).1).flatten();
        Self {
            kind,
            size: meta(item, info),
        }
    }
}

/// El tamaño, o por qué no lo hay.
fn meta(item: &ShelfItem, info: Option<&PathInfo>) -> String {
    match (item.kind, info) {
        (_, Some(PathInfo::Missing)) => MISSING.to_string(),
        (ItemKind::Folder, _) | (_, Some(PathInfo::Folder)) => FOLDER.to_string(),
        (_, Some(PathInfo::File(n))) => fmt_size(*n),
        (ItemKind::File, None) => String::new(),
    }
}

fn info<'a>(st: &'a AppState, item: &ShelfItem) -> Option<&'a PathInfo> {
    st.shelf_info.get(&item.path)
}

/// Dibuja la página sobre `body` y atiende su entrada.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let at = |r: Rect| Rect::new(body.x + r.x, body.y + r.y, r.w, r.h);
    let mut cmds = Vec::new();
    let now = ui.now;

    // Lo que ya no está en el Shelf sale de la selección.
    let order: Vec<u64> = st.store.shelf.items.iter().map(|i| i.id).collect();
    st.ui.shelf.selection.retain(&order);
    if st.ui.shelf.clear_armed_until != 0.0 && now > st.ui.shelf.clear_armed_until {
        st.ui.shelf.clear_armed_until = 0.0;
    }

    // Un arrastre de archivos encima: solo la zona de soltar, con lo que
    // pasaría al soltar (D83).
    if let Some(v) = st.drop_zone {
        draw_drop_zone(ui, st, at(DROP_ZONE), v);
        return;
    }
    // Recién soltados: la mascota se los traga, y salen las tarjetas.
    if let Some(at_s) = st.gulp_at {
        let t = (now - at_s) as f32;
        if (0.0..notchi_core::scenes::GULP_S as f32).contains(&t) {
            draw_gulp(ui, at(DROP_ZONE), t);
            ui.request_live();
            return;
        }
        st.gulp_at = None;
    }

    let n = order.len();
    let strip = at(STRIP);
    // Vaciando: las tarjetas que había suben y se funden (D86).
    if let Some((started, ghosts, ghost_scroll)) = &st.ui.shelf.clearing {
        if let Some(p) = clear_progress(*started, now) {
            ui.c.clip(strip);
            for i in visible_range(ghosts.len(), *ghost_scroll) {
                let item = &ghosts[i];
                let card = card_rect(body, i, ghosts.len(), *ghost_scroll).offset(0.0, -CLEAR_RISE * p);
                let info = info(st, item);
                let folder = item.kind == ItemKind::Folder || matches!(info, Some(PathInfo::Folder));
                let thumb = st.shelf_thumbs.get(&item.path).and_then(|t| t.clone());
                let (name, meta) = (path_name(&item.path), Meta::of(item, info));
                ui.c.with_alpha(1.0 - p, |c| {
                    c.fill_rrect(card, CARD_RADIUS, palette::SURFACE);
                    card_face(c, card, &name, &meta, folder, thumb.as_ref())
                });
            }
            ui.c.unclip();
            ui.request_anim();
            return;
        }
        st.ui.shelf.clearing = None;
    }
    if n == 0 {
        st.ui.shelf.scroll = RowScroll::default();
        st.ui.shelf.selection.exit();
        let content = Rect::new(strip.x, at(TOP_ROW).y, strip.w, strip.bottom() - at(TOP_ROW).y);
        let icon = Rect::new(
            content.center().x - EMPTY_ICON / 2.0,
            content.center().y - EMPTY_ICON,
            EMPTY_ICON,
            EMPTY_ICON,
        );
        ui.c.icon(Icon::Tray, icon, palette::TEXT_FAINT);
        let text = Rect::new(content.x, icon.bottom() + 4.0, content.w, 16.0);
        ui.c.text(&EMPTY, text, &TextStyle::new(ROW_SIZE).color(palette::TEXT_DIM).center());
        return;
    }

    // La rueda solo desplaza si no caben todas; si caben, cambia de página.
    if n > VISIBLE {
        let w = ui.wheel_in(strip);
        if w != 0.0 {
            st.ui.shelf.scroll.wheel_to_stops(w, pitch(n), max_scroll(n), now, |x| stop(x, n));
        }
    }
    if st.ui.shelf.scroll.step(max_scroll(n), now, ui.input.calm, |x| stop(x, n)) {
        ui.request_anim();
    }
    let s = ui.c.scale();
    let scroll = (st.ui.shelf.scroll.at() * s).round() / s;

    // Un clic al lado de las tarjetas suelta la selección. Va antes que ellas:
    // lo que se pone después queda encima.
    let around = Rect::new(strip.x, at(TOP_ROW).y, strip.w, strip.bottom() - at(TOP_ROW).y);
    if ui.interact(wid("shelf.empty"), around, CursorKind::Arrow).clicked {
        st.ui.shelf.selection.exit();
    }

    // Las tarjetas, recortadas a la tira.
    let mut hovered: Option<usize> = None;
    let mut close_for: Option<(u64, Rect)> = None;
    let mut want = Vec::new();
    ui.c.clip(strip);
    for i in visible_range(n, scroll) {
        let item = &st.store.shelf.items[i];
        let card = card_rect(body, i, n, scroll);
        let id = item.id;
        let close = close_rect(card);
        let info = info(st, item);
        let missing = matches!(info, Some(PathInfo::Missing));
        let selected = st.ui.shelf.selection.contains(id);
        let alpha = if missing { MISSING_ALPHA } else { 1.0 };
        let name = path_name(&item.path);
        let meta = Meta::of(item, info);
        let folder = item.kind == ItemKind::Folder || matches!(info, Some(PathInfo::Folder));
        // Miniaturas solo de los archivos a la vista que no faltan (D84).
        let thumb = if folder || missing {
            None
        } else {
            match st.shelf_thumbs.get(&item.path) {
                Some(t) => t.clone(),
                None => {
                    want.push(item.path.clone());
                    None
                }
            }
        };
        let card_id = wid_n("shelf.card", id);
        let mark = ui.ease(wid_n("shelf.mark", id), 0.0, if selected { 1.0 } else { 0.0 }, SELECT_S);
        let resp = ui.tile(card_id, card, CARD_RADIUS, palette::SURFACE, |ui, _| {
            if mark > 0.0 {
                // El borde va por dentro: la tira recorta lo que asoma.
                ui.c.fill_rrect(card, CARD_RADIUS, ACCENT.with_alpha(0.22 * mark));
                ui.c.stroke_rrect(card.inset(0.75, 0.75), CARD_RADIUS - 0.75, ACCENT.with_alpha(mark), 1.5);
            }
            ui.c.with_alpha(alpha, |c| card_face(c, card, &name, &meta, folder, thumb.as_ref()));
        });
        if resp.hovered || ui.hovered(close) {
            hovered = Some(i);
            close_for = Some((id, close));
        }
        // Pulsada y movida 4 dp: sacarla, con las demás seleccionadas si lo
        // está (D85). Las que faltan no se sacan.
        if let Some((dx, dy)) = resp.drag {
            if dx * dx + dy * dy >= DRAG_START * DRAG_START && !missing {
                let ids = if selected {
                    order.iter().copied().filter(|i| st.ui.shelf.selection.contains(*i)).collect()
                } else {
                    vec![id]
                };
                cmds.push(Command::Shelf(ShelfCmd::DragOut(ids)));
            }
        }
        let (ctrl, shift) = (ui.input.ctrl, ui.input.shift);
        if resp.clicked {
            st.ui.shelf.selection.click(id, ctrl, shift, &order);
        }
        // Dos clics abren con su programa; una que falta no hace nada.
        if ui.input.doubled == Some(card_id) && !ctrl && !shift && !missing {
            cmds.push(Command::Shelf(ShelfCmd::Open(id)));
        }
    }
    ui.c.unclip();
    if !want.is_empty() {
        cmds.push(Command::Shelf(ShelfCmd::WantThumbs(want)));
    }

    // El ✕ de la tarjeta bajo el puntero, por encima de ella.
    if let Some((id, close)) = close_for.filter(|(_, r)| r.center().x >= strip.x && r.center().x <= strip.right()) {
        let resp = ui.button(wid_n("shelf.close", id), close);
        let fill = if resp.hovered { Color::white(0.40) } else { Color::white(0.28) };
        ui.c.fill_circle(close.center(), close.w / 2.0, fill);
        ui.c.icon(
            Icon::Close,
            Rect::from_center(close.center(), CLOSE_ICON, CLOSE_ICON),
            palette::TEXT,
        );
        if resp.clicked {
            cmds.push(Command::Shelf(ShelfCmd::Remove(vec![id])));
        }
    }

    // La fila de arriba.
    let row = at(TOP_ROW);
    let pill_r = |ui: &mut Ui, right: f32, label: &str| {
        let w = ui.pill_width(label, false, true);
        Rect::new(right - w, row.center().y - PILL_H / 2.0, w, PILL_H)
    };
    // Lo elegido: se abre (si es una) o se quita. La selección se suelta con
    // un clic al lado. Mientras dura, la fila habla de ella y no de la tarjeta
    // bajo el puntero: es lo que abren y quitan los botones.
    let chosen = st.ui.shelf.selection.ids().to_vec();
    let sole = match chosen[..] {
        [id] => st.store.shelf.items.iter().position(|i| i.id == id),
        _ => None,
    };
    let mut left = row.right();
    if !chosen.is_empty() {
        let remove_r = pill_r(ui, left, &REMOVE);
        if ui.pill(wid("shelf.remove"), remove_r, &REMOVE, None, PillStyle::Utility).clicked {
            cmds.push(Command::Shelf(ShelfCmd::Remove(chosen.clone())));
            st.ui.shelf.selection.exit();
        }
        left = remove_r.x;
        let there = |i: &usize| !matches!(info(st, &st.store.shelf.items[*i]), Some(PathInfo::Missing));
        if let Some(i) = sole.filter(there) {
            let open_r = pill_r(ui, left - PILL_GAP, &OPEN);
            if ui.pill(wid("shelf.open"), open_r, &OPEN, None, PillStyle::Primary(ACCENT)).clicked {
                cmds.push(Command::Shelf(ShelfCmd::Open(st.store.shelf.items[i].id)));
            }
            left = open_r.x;
        }
        // Con lo que falta no se puede hacer nada más que quitarlo.
        let items = st.store.shelf.items.iter().enumerate();
        let ids: Vec<u64> = items
            .filter(|(i, item)| chosen.contains(&item.id) && there(i) && !is_shell_app(&item.path))
            .map(|(_, item)| item.id)
            .collect();
        if !ids.is_empty() {
            left -= PILL_GAP - TOOL_GAP;
            cmds.extend(tools(ui, &mut left, row, ids, st.ui.shelf.zipping));
        }
    } else {
        let armed = st.ui.shelf.clear_armed_until > 0.0;
        let clear_label = if armed { SURE } else { CLEAR };
        let clear_r = pill_r(ui, left, &clear_label);
        let style = if armed {
            PillStyle::UtilityAccent(palette::RED)
        } else {
            PillStyle::Utility
        };
        if ui.pill(wid("shelf.clear"), clear_r, &clear_label, None, style).clicked {
            if armed {
                st.ui.shelf.clear_armed_until = 0.0;
                // Se vacía ya; la página solo dibuja la despedida.
                st.ui.shelf.clearing = Some((now, st.store.shelf.items.clone(), scroll));
                cmds.push(Command::Shelf(ShelfCmd::Clear));
            } else {
                st.ui.shelf.clear_armed_until = now + CLEAR_ARM_S;
            }
        }
        left = clear_r.x;
    }
    let label_r = Rect::new(row.x, row.y, (left - PILL_GAP - row.x).max(0.0), row.h);
    if let Some(end) = st.ui.shelf.zip_news(now) {
        crate::tips::say(ui, label_r, end.words());
        // Se quita a su hora sin que nada más se mueva.
        ui.request_live_fps(4.0);
    }
    let style = TextStyle::new(ROW_SIZE);
    let (label, color) = if now < st.ui.shelf.copied_until {
        ui.request_live_fps(4.0);
        (COPIED.to_string(), ACCENT)
    } else {
        match sole.or(hovered.filter(|_| chosen.is_empty())) {
            Some(i) => {
                let item = &st.store.shelf.items[i];
                let m = meta(item, info(st, item));
                let name = path_name(&item.path);
                let long = format!("{name} · {m}");
                // Con los botones queda menos sitio: el tamaño ya está en la tarjeta.
                let fits = !m.is_empty() && ui.c.measure(&long, &style, 1000.0).0 <= label_r.w;
                (if fits { long } else { name }, palette::TEXT)
            }
            None if !chosen.is_empty() => (selected_label(chosen.len()), ACCENT),
            None if n == 1 => (ONE_ITEM.to_string(), palette::TEXT_DIM),
            None => (format!("{n} {ITEMS}"), palette::TEXT_DIM),
        }
    };
    ui.c.text(&label, label_r, &style.color(color));
    // Lo que se dice un momento se quita solo, también sin mover el puntero.
    let c = &st.ui.shelf;
    if now < c.copied_until || c.clear_armed_until > 0.0 {
        ui.request_live_fps(4.0);
    }

    st.cmds.extend(cmds);
}

/// Los botones de solo icono de lo elegido, de derecha a izquierda desde `left`.
fn tools(ui: &mut Ui, left: &mut f32, row: Rect, ids: Vec<u64>, zipping: bool) -> Option<Command> {
    let mut tool = |id: &str, icon: Icon, label: &Text, off: bool| {
        let r = Rect::new(*left - TOOL_GAP - PILL_H, row.center().y - PILL_H / 2.0, PILL_H, PILL_H);
        *left = r.x;
        let ink = if off { palette::DISABLED } else { palette::TEXT_DIM };
        let clicked = ui.icon_button(wid(id), r, icon, ink, TOOL_ICON).clicked;
        if off && ui.hovered(r) {
            // Se acaba de pulsar ahí: se dice ya.
            crate::tips::say(ui, r, label);
        } else {
            crate::tips::tip(ui, wid(id), r, || label.to_string());
        }
        clicked && !off
    };
    let zip = tool("shelf.zip", Icon::Zip, if zipping { &ZIPPING } else { &ZIP }, zipping);
    let copy = tool(
        "shelf.copy",
        Icon::Copy,
        if ids.len() == 1 { &COPY_PATH } else { &COPY_PATHS },
        false,
    );
    let show = tool("shelf.show", Icon::Folder, &SHOW, false);
    let cmd = match (zip, copy, show) {
        (true, ..) => ShelfCmd::Zip(ids),
        (_, true, _) => ShelfCmd::CopyPaths(ids),
        (.., true) => ShelfCmd::ShowInFolder(ids),
        _ => return None,
    };
    Some(Command::Shelf(cmd))
}

/// La zona de soltar: violeta si cabe, naranja si no.
fn draw_drop_zone(ui: &mut Ui, st: &AppState, zone: Rect, v: DropVerdict) {
    let color = if matches!(v, DropVerdict::Keep(_)) {
        ACCENT
    } else {
        palette::ORANGE
    };
    ui.c.fill_rrect(zone, DROP_RADIUS, color.with_alpha(0.10));
    ui.c.stroke_rrect(zone, DROP_RADIUS, color.mul_alpha(0.8), 1.5);
    let fits = matches!(v, DropVerdict::Keep(_));
    let mut label_y = zone.center().y + 4.0;
    if fits && notchi_core::acting::Play::Catch.comes(&st.settings) {
        // La mascota, con la boca abierta y mirando la caja.
        let t = if ui.input.calm { 9.0 } else { (ui.now - st.drop_since) as f32 };
        let face = mouth_of(zone);
        let pose = notchi_core::scenes::catching(t, (0.35, -0.85));
        draw_hungry(ui, face, HUNGRY_K, pose);
        let (up, turn) = notchi_core::scenes::dangling(t);
        let shown = (t / 0.14).clamp(0.0, 0.95);
        crate::props::draw_box(ui, Point::new(face.x + 42.0, face.y - 2.0 + up), 0.86, turn, shown);
        if t < 6.0 {
            ui.request_live();
        }
        label_y = zone.bottom() - 26.0;
    } else {
        let icon = Rect::new(
            zone.center().x - EMPTY_ICON / 2.0,
            zone.center().y - EMPTY_ICON,
            EMPTY_ICON,
            EMPTY_ICON,
        );
        ui.c.icon(Icon::Tray, icon, color);
    }
    if let Some(label) = drop_label(v) {
        let text = Rect::new(zone.x, label_y, zone.w, 16.0);
        ui.c.text(&label, text, &TextStyle::new(DROP_SIZE).color(color).center());
    }
}

/// Lo que mide el notch mientras se arrastra un archivo por la pantalla.
pub const CARRY: (f32, f32, f32) = (236.0, 98.0, 24.0);

/// El sitio donde soltarlo, antes de llegar: ella lo sigue con la boca abierta.
/// Con el archivo encima se enciende.
pub fn draw_carry(ui: &mut Ui, st: &AppState, body: Rect) {
    let over = st.drop_zone.is_some();
    let lit = ui.ease(wid("shelf.carry"), 0.0, if over { 1.0 } else { 0.0 }, 0.14);
    let zone = Rect::new(body.x + 10.0, body.y + 9.0, body.w - 20.0, body.h - 19.0);
    ui.c.fill_rrect(zone, DROP_RADIUS, ACCENT.with_alpha(0.12 + 0.16 * lit));
    ui.c.stroke_rrect(zone, DROP_RADIUS, ACCENT.mul_alpha(0.75 + 0.25 * lit), 1.5 + lit);
    let face = Point::new(zone.center().x, zone.y + 32.0);
    if notchi_core::acting::Play::Catch.comes(&st.settings) {
        let t = (ui.now - st.carry_since) as f32;
        let pose = notchi_core::scenes::begging(t, st.mascot_look, ui.input.calm);
        ui.c.clip(body);
        draw_hungry(ui, face, 1.4, pose);
        ui.c.unclip();
        // Mientras dure el arrastre: sigue al puntero.
        ui.request_live();
    } else {
        ui.c.icon(Icon::Tray, Rect::from_center(face, EMPTY_ICON, EMPTY_ICON), ACCENT);
    }
    let label = st.drop_zone.and_then(drop_label);
    let label = label.unwrap_or_else(|| t!("Suéltelo aquí", "Drop it here").to_string());
    let text = Rect::new(zone.x, zone.bottom() - 22.0, zone.w, 16.0);
    ui.c.text(&label, text, &TextStyle::new(DROP_SIZE).color(ACCENT).center());
}

/// Dónde está su cara en la zona de soltar, y lo grande que es.
fn mouth_of(zone: Rect) -> Point {
    Point::new(zone.center().x, zone.y + 36.0)
}
const HUNGRY_K: f32 = 1.2;

fn draw_hungry(ui: &mut Ui, face: Point, k: f32, pose: notchi_core::mascot::Pose) {
    crate::props::placed(ui, face, 0.0, k, |ui| {
        let room = Rect::from_center(Point::new(0.0, 0.0), 80.0, 40.0);
        crate::mascot::draw_mascot(ui, room, pose);
    });
}

/// La caja cae en su boca y ella salta. Al final se funde todo.
fn draw_gulp(ui: &mut Ui, zone: Rect, t: f32) {
    let out = ((notchi_core::scenes::GULP_S as f32 - t) / 0.18).clamp(0.0, 1.0);
    let face = mouth_of(zone);
    let (pose, fall) = notchi_core::scenes::gulped(t);
    crate::props::faded(ui, out, |ui| {
        ui.c.fill_rrect(zone, DROP_RADIUS, ACCENT.with_alpha(0.10));
        ui.c.stroke_rrect(zone, DROP_RADIUS, ACCENT.mul_alpha(0.8), 1.5);
        draw_hungry(ui, face, HUNGRY_K, pose);
        let from = zone.y - 4.0;
        let at = Point::new(face.x, from + (face.y + 5.0 - from) * fall);
        let shown = 1.0 - ((t - 0.18) / 0.08).clamp(0.0, 1.0);
        crate::props::draw_box(ui, at, 0.9 * (1.0 - 0.4 * fall), 0.0, shown);
    });
}

/// Cuántas tarjetas hay elegidas: "1 elegido", "3 elegidos".
fn selected_label(n: usize) -> String {
    if notchi_core::i18n::plural(n) {
        format!("{n} {SELECTED}")
    } else {
        format!("{n} {SELECTED_ONE}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_selected_is_singular() {
        assert_eq!(selected_label(1), "1 elegido");
        assert_eq!(selected_label(3), "3 elegidos");
    }

    #[test]
    fn a_finished_zip_is_told_once_from_when_it_is_seen() {
        let mut s = ShelfUi::default();
        assert!(s.zip_started() && !s.zip_started(), "de uno en uno");
        s.zip_done(Some(ZipEnd::Ready));
        assert_eq!(s.zip_news(100.0), Some(ZipEnd::Ready), "aunque la página se abra mucho después");
        assert_eq!(s.zip_news(103.9), Some(ZipEnd::Ready));
        assert_eq!((s.zip_news(104.1), s.zip_news(104.2)), (None, None));
        assert!(s.zip_started());
    }

    #[test]
    fn clear_progress_runs_for_220_ms() {
        assert_eq!(clear_progress(10.0, 10.0), Some(0.0));
        assert_eq!(clear_progress(10.0, 10.11), Some(0.5));
        assert_eq!(clear_progress(10.0, 10.22), None);
        assert_eq!(clear_progress(10.0, 11.0), None);
    }
}
