//! La cabecera común de las páginas (sección 5.6 del diseño): barra de
//! estado arriba (batería, fecha y hora; sitio para el ecualizador a la
//! derecha), puntos de página abajo que al pasar el ratón se convierten en
//! una barra de iconos, y flechas laterales para cambiar de página.

use crate::commands::{Command, TourCmd};
use crate::gfx::TextStyle;
use crate::icons::Icon;
use crate::pages::PageKind;
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, Ui};
use crate::winfmt;
use notchi_core::fade::Glide;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::settings::BatteryStyle;
use notchi_core::spring::Spring;
use notchi_core::wave::Wave;

/// Fila superior: centro vertical.
const TOP_Y: f32 = 18.0;
/// Fila de puntos: centro vertical y centro horizontal (en dp desde el cuerpo).
pub const DOTS_Y: f32 = 133.0;
const DOTS_X: f32 = 210.0;
/// Lo que tardan los puntos en bajar con el borde.
pub(super) const LOW_S: f64 = 0.24;
/// Punto inactivo, activo y hueco entre puntos.
const DOT: f32 = 3.6;
const DOT_ACTIVE: f32 = 15.0;
pub const DOT_GAP: f32 = 4.5;
const DOT_H: f32 = 3.6;
/// Barra de iconos (al pasar sobre los puntos): botón y hueco.
pub const ICON_BTN: f32 = 22.0;
pub const ICON_GAP: f32 = 8.0;
const ICON_SIZE: f32 = 14.0;
/// La onda de la barra: cuánto crece, sube y se aparta un icono, y hasta dónde
/// llega. Las zonas que se pulsan no se mueven.
const WAVE_GROW: f32 = 0.26;
const WAVE_RISE: f32 = 2.0;
const WAVE_PUSH: f32 = 3.0;
const WAVE_REACH: f32 = 32.0;
/// Flechas laterales: pegadas a los bordes y a media altura, en el margen que
/// ninguna página usa. Lo que se pulsa es más alto que el dibujo.
const ARROW: (f32, f32) = (20.0, 44.0);
const ARROW_X: f32 = 12.0;
const ARROW_DISC: f32 = 15.0;
const ARROW_ICON: f32 = 12.0;
/// La de volver de un panel: lo que se pulsa y su altura desde abajo.
const BACK: (f32, f32) = (64.0, 20.0);
const BACK_Y: f32 = 12.0;
/// Lo que tardan las de los lados en bajar o subir al cambiar de panel (s).
const ARROW_GLIDE_S: f64 = 0.24;
/// Lo que tarda la fila de prueba en bajar en lugar de la barra de estado (s).
const LEND_S: f64 = 0.3;
/// Hasta dónde sienten el puntero.
const ARROW_REACH: f32 = 30.0;
/// Lo que la barra de estado deja libre a cada lado.
const STATUS_MARGIN: f32 = 41.0;
/// La luna de "No molestar".
pub const MOON: f32 = 18.0;
/// Zona en la que pasar el ratón despliega la barra de iconos.
/// Media anchura y media altura de la zona que despliega la barra de iconos.
const DOTS_HOVER_HALF: (f32, f32) = (90.0, 12.0);
/// Donde empieza: lo que se pulsa de una página acaba antes.
#[cfg(test)]
pub const DOTS_TOP: f32 = DOTS_Y - DOTS_HOVER_HALF.1;
/// Ancho de página para el que están pensadas las posiciones fijas.
const BASE_W: f32 = 420.0;
/// Centro de la batería en la página de 420, y lo que hay hasta la fecha.
const BATTERY_X: f32 = 146.0;
const DATE_GAP: f32 = 17.0;
/// Lo que ocupan la fecha y la hora, en 12 h.
const DATE_TIME_W: f32 = 120.0;
/// En modo Letras, el borde izquierdo de la batería: la columna de texto de
/// Música, a la derecha de la carátula (D118).
const LYRICS_LEFT_X: f32 = 100.0;
/// La mitad de la batería del PC, si es el anillo o no hay.
const RING_HALF: f32 = crate::battery::RING_D / 2.0;

/// El icono de un dispositivo junto a su batería, y el hueco entre los dos.
const DEVICE_ICON: f32 = 10.0;
const DEVICE_ICON_GAP: f32 = 2.0;
/// En la barra caben dos dispositivos; el resto va como "+N" (spec de
/// dispositivos, 6.1).
pub const BAR_DEVICES: usize = 2;
/// Ancho del "+N".
const MORE_W: f32 = 18.0;
/// Lo alto de cada dispositivo.
const DEVICE_H: f32 = crate::battery::RING_D;

/// Lo que ocupa cada dispositivo en la barra y el hueco entre ellos (y hasta
/// la batería del PC). El anillo lleva el icono dentro; las demás, a su lado.
#[derive(Clone, Copy)]
pub struct DeviceSize {
    pub w: f32,
    pub gap: f32,
}

pub fn device_size(style: BatteryStyle) -> DeviceSize {
    match style {
        BatteryStyle::Ring | BatteryStyle::Rusty => DeviceSize {
            w: crate::battery::RING_D,
            gap: 4.0,
        },
        s => DeviceSize {
            w: DEVICE_ICON + DEVICE_ICON_GAP + crate::battery::width(s),
            gap: 5.0,
        },
    }
}

/// Dónde acaban (a la derecha) los dispositivos: junto a la batería del PC, o
/// en su sitio si no tiene. `pc` es la mitad de lo que mide la del PC.
pub fn devices_right(pc: Option<f32>, size: DeviceSize) -> f32 {
    match pc {
        Some(half) => BATTERY_X - half - size.gap,
        None => BATTERY_X + RING_HALF,
    }
}

/// Dónde va cada dispositivo (de izquierda a derecha) y el "+N" con su
/// número.
pub struct DeviceBar {
    pub items: Vec<Rect>,
    pub more: Option<(Rect, usize)>,
}

/// Los `count` dispositivos y el "+N" de `overflow` más, entre `min_x` y
/// `right` (dp desde el cuerpo): los que no caben se suman al "+N".
pub fn device_rects((min_x, right): (f32, f32), cy: f32, size: DeviceSize, count: usize, overflow: usize) -> DeviceBar {
    let DeviceSize { w, gap } = size;
    let width = |n: usize, more: usize| {
        let items = n as f32 * w + n.saturating_sub(1) as f32 * gap;
        items + if more > 0 { MORE_W + gap } else { 0.0 }
    };
    let (mut n, mut more) = (count, overflow);
    while n > 0 && right - width(n, more) < min_x {
        n -= 1;
        more += 1;
    }
    let mut x = right - width(n, 0);
    let items = (0..n)
        .map(|_| {
            let r = Rect::new(x, cy - DEVICE_H / 2.0, w, DEVICE_H);
            x += w + gap;
            r
        })
        .collect::<Vec<_>>();
    let left = items.first().map_or(right + gap, |r| r.x);
    let more = (more > 0).then(|| (Rect::new(left - gap - MORE_W, cy - 10.0, MORE_W, 20.0), more));
    DeviceBar { items, more }
}

/// Un dispositivo en `r`: el anillo con su icono dentro, o su icono y la
/// batería como la quiera el usuario; atenuado si duerme.
fn draw_bar_device(ui: &mut Ui, d: &notchi_core::devices::Device, style: BatteryStyle, r: Rect, threshold: u8) {
    if matches!(style, BatteryStyle::Ring | BatteryStyle::Rusty) {
        return draw_device_ring(ui, d, r.center(), threshold);
    }
    let cy = r.center().y;
    let alpha = ui.c.alpha();
    ui.c.set_alpha(if d.asleep { alpha * 0.45 } else { alpha });
    let icon = Rect::new(r.x, cy - DEVICE_ICON / 2.0, DEVICE_ICON, DEVICE_ICON);
    ui.c.icon(crate::activities::device_icon(d.kind), icon, palette::TEXT_DIM);
    crate::battery::draw_plain(ui, d, style, Point::new(r.right() - crate::battery::width(style) / 2.0, cy));
    ui.c.set_alpha(alpha);
}

/// El anillo de un dispositivo: como el del PC (rojo con poca batería, rayo
/// cargando), con el icono de su tipo dentro; atenuado si duerme.
pub fn draw_device_ring(ui: &mut Ui, d: &notchi_core::devices::Device, c: Point, threshold: u8) {
    let alpha = if d.asleep { 0.45 } else { 1.0 };
    let r = crate::battery::RING_D / 2.0;
    let charging = d.battery.and_then(|b| b.charging) == Some(true);
    let (pct, fill) = match d.battery {
        Some(b) if b.percent <= threshold && !charging => (b.percent, palette::RED),
        Some(b) => (b.percent, palette::GREEN),
        None => (0, Color::white(0.6)),
    };
    let fill = fill.with_alpha(alpha);
    ui.c.ring(c, r, 2.0, pct as f32 / 100.0, fill.with_alpha(0.28 * alpha), fill);
    let icon = if charging {
        Icon::Bolt
    } else {
        crate::activities::device_icon(d.kind)
    };
    ui.c.icon(icon, Rect::from_center(c, 8.0, 8.0), Color::white(0.95 * alpha));
}

/// Estado animado de la cabecera, dentro de `PageUiState`.
#[derive(Clone, Debug)]
pub struct HeaderUi {
    /// Ancho de cada punto: uno por página de `PageKind::ALL` (con 5 fijos,
    /// la sexta, Apps, se salía y la app caía al abrirse, D127).
    dots: [Spring; PageKind::ALL.len()],
    /// 0 = puntos, 1 = barra de iconos.
    reveal: Spring,
    /// Los iconos cerca del puntero salen un poco, como una onda.
    wave: Wave,
    /// Lo mismo en cada flecha, según lo lejos que está el puntero.
    arrows: [Wave; 2],
    /// Las de los paneles: a los lados y la de volver.
    panel_arrows: [Wave; 3],
    panel_arrows_y: Glide,
    /// Y en la fila de la barra de tareas.
    row: Wave,
    /// Dónde quedó la fila, y el botón de la red (la visita los señala).
    pub row_at: Option<(Rect, Rect)>,
    /// La visita enseña los iconos, aunque el puntero no esté: en este frame.
    pub unfold: bool,
    /// Cuánto se ve la que presta la visita guiada.
    lent: Glide,
    /// El último número que llevó la campana.
    pub badge: Option<String>,
    /// Cuánto se aparta la barra de estado para la miniatura de un vídeo.
    shift: Spring,
    /// El notch se acaba de abrir: la barra de estado ya está en su sitio.
    /// Entre páginas, en cambio, se aparta deslizándose.
    pub just_opened: bool,
    last_t: f64,
}

impl Default for HeaderUi {
    fn default() -> Self {
        Self {
            dots: [Spring::smooth(DOT); PageKind::ALL.len()],
            reveal: Spring::smooth(0.0),
            wave: Wave::default(),
            arrows: [Wave::default(); 2],
            panel_arrows: [Wave::default(); 3],
            panel_arrows_y: Glide::default(),
            row: Wave::default(),
            row_at: None,
            unfold: false,
            lent: Glide::default(),
            badge: None,
            shift: Spring::smooth(0.0),
            just_opened: true,
            last_t: 0.0,
        }
    }
}

impl HeaderUi {
    /// Cuánto se han abierto los puntos en iconos, de 0 a 1.
    pub fn unfolded(&self) -> f32 {
        self.reveal.value.clamp(0.0, 1.0)
    }

    /// Aparta la barra de estado hacia `to`. En el modo Letras (`None`) su
    /// sitio es otro y el muelle no se usa: se deja ya en su destino, o a
    /// medio camino pediría frames mientras las Letras sigan abiertas. Al
    /// salir de ellas la barra aparece ya en su sitio, como al abrir.
    fn step_shift(&mut self, to: Option<f32>, dt: f32) {
        let Some(to) = to else {
            self.shift.snap(self.shift.target);
            self.just_opened = true;
            return;
        };
        if std::mem::take(&mut self.just_opened) {
            self.shift.snap(to);
        }
        self.shift.set_target(to);
        self.shift.step(dt);
    }
}

/// Lo que ocupan los puntos de `pages` páginas, con un poco de aire.
pub fn dots_rect(body: Rect, pages: usize) -> Rect {
    let n = pages.max(1) as f32;
    let w = DOT_ACTIVE + (n - 1.0) * (DOT + DOT_GAP) + 16.0;
    Rect::from_center(Point::new(body.x + dots_x(body.w), body.y + DOTS_Y), w, 12.0)
}

/// El engranaje, entre los iconos de `icon_bar_rects`.
pub fn gear_index(pages: usize) -> usize {
    pages
}

/// El centro de las flechas de un panel: las de los lados y la de volver.
pub fn panel_arrow_spots(body: Rect) -> [Point; 3] {
    let y = body.center().y;
    [
        Point::new(body.x + ARROW_X, y),
        Point::new(body.right() - ARROW_X, y),
        Point::new(body.center().x, body.bottom() - BACK_Y),
    ]
}

/// Lo que se pulsa de cada flecha (izquierda, derecha).
pub fn arrow_rects(body: Rect) -> [Rect; 2] {
    let y = body.center().y;
    [body.x + ARROW_X, body.right() - ARROW_X].map(|x| Rect::from_center(Point::new(x, y), ARROW.0, ARROW.1))
}

/// Centro x de la fila de puntos para un cuerpo de ancho `body_w`.
pub fn dots_x(body_w: f32) -> f32 {
    DOTS_X + center_shift(body_w)
}

/// Cuánto se desplaza la barra de estado: nada en la página de 420; en el
/// modo Letras, a la columna de texto de la izquierda, alineada con el título
/// (centrada sobre la columna caía encima de la carátula; D118).
pub fn status_shift(body_w: f32, pc: Option<f32>, lyrics: bool) -> f32 {
    if lyrics {
        LYRICS_LEFT_X + pc.unwrap_or(RING_HALF) - BATTERY_X
    } else {
        center_shift(body_w)
    }
}

/// Dónde empieza lo que haya más a la izquierda en la barra de estado de la
/// página de 420: el "+N" o el primer dispositivo, la batería del PC
/// o la fecha.
fn status_left(pc: Option<f32>, devices: Option<&DeviceBar>) -> f32 {
    let pc = pc.map_or(date_x(None), |half| BATTERY_X - half);
    devices.map_or(pc, |b| b.more.map(|m| m.0.x).or(b.items.first().map(|r| r.x)).unwrap_or(pc))
}

/// Dónde empieza la fecha: tras la batería del PC.
fn date_x(pc: Option<f32>) -> f32 {
    BATTERY_X + DATE_GAP + pc.unwrap_or(RING_HALF) - RING_HALF
}

/// Cuánto se desplaza la barra de estado con un vídeo en la página Música:
/// lo justo para que nada pise la miniatura, alineada con el título (D158).
fn video_shift(left: f32) -> f32 {
    (notchi_core::music_layout::VIDEO_TEXT_X - left).max(0.0)
}

/// Cuánto se desplaza lo que va centrado (barra de estado, puntos) en un
/// cuerpo más ancho que la página de 420 (el modo Letras).
fn center_shift(body_w: f32) -> f32 {
    (body_w - BASE_W) / 2.0
}

/// Dónde empieza cada punto (x) para que la fila, con esos anchos, quede centrada en `cx`.
pub fn dot_lefts(cx: f32, widths: &[f32]) -> Vec<f32> {
    let total: f32 = widths.iter().sum::<f32>() + DOT_GAP * widths.len().saturating_sub(1) as f32;
    let mut x = cx - total / 2.0;
    widths
        .iter()
        .map(|w| {
            let left = x;
            x += w + DOT_GAP;
            left
        })
        .collect()
}

/// La zona que despliega la barra de iconos y la mantiene abierta: la de
/// siempre (±90 dp alrededor de los puntos) o, si la barra de `pages`
/// páginas y el engranaje es más ancha, toda la barra con su fondo. Si no,
/// ir al engranaje o al primer icono la cerraba.
fn dots_hover_zone(body: Rect, pages: usize) -> Rect {
    let (hw, hh) = DOTS_HOVER_HALF;
    let r = icon_bar_rects(0.0, 0.0, pages);
    let bar_half = r[r.len() - 1].right() + 6.0;
    let hw = hw.max(bar_half);
    Rect::new(body.x + dots_x(body.w) - hw, body.y + DOTS_Y - hh, hw * 2.0, hh * 2.0)
}

/// Los botones de la barra de iconos (uno por página encendida y el
/// engranaje), centrados en `cx`.
pub fn icon_bar_rects(cx: f32, cy: f32, pages: usize) -> Vec<Rect> {
    let n = pages + 1;
    let total = n as f32 * ICON_BTN + (n as f32 - 1.0) * ICON_GAP;
    (0..n)
        .map(|i| {
            Rect::new(
                cx - total / 2.0 + i as f32 * (ICON_BTN + ICON_GAP),
                cy - ICON_BTN / 2.0,
                ICON_BTN,
                ICON_BTN,
            )
        })
        .collect()
}

pub fn page_icon(p: PageKind) -> Icon {
    match p {
        PageKind::Music => Icon::Music,
        PageKind::Pomodoro => Icon::Timer,
        PageKind::Water => Icon::Drop,
        PageKind::Shelf => Icon::Tray,
        PageKind::Todo => Icon::ListChecks,
        PageKind::Devices => Icon::Devices,
        PageKind::Clipboard => Icon::Clipboard,
        PageKind::Agents => Icon::Sparkle,
    }
}

/// Dibuja la cabecera, los puntos (o la barra de iconos) y las flechas, y
/// pide el cambio de página que el usuario haya pulsado.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, lyrics: bool) {
    st.ui.header.row_at = None;
    crate::demo::stage(st, |st| draw_header(ui, st, body, lyrics));
}

fn draw_header(ui: &mut Ui, st: &mut AppState, body: Rect, lyrics: bool) {
    let page = st.page;
    // Solo las páginas encendidas en los ajustes (D105).
    let pages = crate::pages::enabled_pages(&st.settings.pages);
    let toggles = st.settings.pages;
    // --- barra de estado
    let cy = body.y + TOP_Y;
    // En el modo Letras no hay sitio a la izquierda (la carátula).
    // De prueba, la barra de estado sube y la fila baja en su lugar; puesta, ya
    // está.
    let k = if st.settings.taskbar_row || st.row_in_bar {
        1.0
    } else {
        let secs = if ui.input.calm { 0.0 } else { LEND_S };
        let (k, moving) = st.ui.header.lent.toward(st.row_shown() as u8 as f32, secs, ui.now);
        if moving {
            ui.request_anim();
        }
        k
    };
    let row = k >= 0.5 && !lyrics;
    let lift = if lyrics {
        0.0
    } else {
        -2.0 * TOP_Y * (1.0 - (2.0 * k - 1.0).abs())
    };
    let pc = pc_battery(st);
    let video = page == PageKind::Music && st.media.as_ref().is_some_and(|m| m.is_video());
    let bar = if lyrics || row { None } else { device_bar(st, video) };
    let now = ui.now;
    let h = &mut st.ui.header;
    let dt = if h.last_t == 0.0 {
        1.0 / 60.0
    } else {
        (now - h.last_t).clamp(0.0, 0.05) as f32
    };
    h.last_t = now;
    let shift = if lyrics {
        h.step_shift(None, dt);
        status_shift(body.w, pc, true)
    } else {
        let to = if video && !row {
            video_shift(status_left(pc, bar.as_ref()))
        } else {
            0.0
        };
        let h = &mut st.ui.header;
        h.step_shift(Some(to), dt);
        h.shift.value + status_shift(body.w, pc, false)
    };
    let still = ui.c.save_transform();
    ui.c.translate(0.0, lift);
    if row {
        if !st.row_apart {
            taskbar_row(ui, st, body, cy);
        }
    } else {
        let end = if lyrics {
            notchi_core::music_layout::LYRICS_SPLIT_X
        } else {
            body.w
        };
        status_bar(ui, st, Rect::new(body.x, body.y, end, body.h), cy, shift, pc, bar);
    }
    ui.c.restore_transform(still);

    // --- flechas laterales
    // Dan la vuelta, como el deslizamiento: tras la última va la primera.
    let calm = ui.input.calm;
    if pages.len() > 1 {
        // Donde siempre, también en una página que se alarga.
        let [left, right] = arrow_rects(Rect::new(body.x, body.y, body.w, body.h - super::extra(page, st)));
        let waves = &mut st.ui.header.arrows;
        if arrow(ui, "hdr.prev", left, left.center(), Icon::ChevronLeft, &mut waves[0]) {
            st.cmd(Command::SetPage(page.prev_on(&toggles)));
        } else if arrow(ui, "hdr.next", right, right.center(), Icon::ChevronRight, &mut waves[1]) {
            st.cmd(Command::SetPage(page.next_on(&toggles)));
        }
    }

    // --- puntos y barra de iconos
    // En una página más alta de lo normal, siguen al borde de abajo.
    let low = ui.ease(wid("hdr.low"), 0.0, super::extra(page, st), LOW_S);
    let body = body.offset(0.0, low);
    let h = &mut st.ui.header;
    let hover_zone = dots_hover_zone(body, pages.len());
    let hovered = ui.hovered(hover_zone);
    let shown = std::mem::take(&mut h.unfold);
    h.reveal.set_target(if hovered || shown { 1.0 } else { 0.0 });
    h.reveal.step(dt);
    for (i, s) in h.dots.iter_mut().enumerate() {
        s.set_target(if i == page.index() { DOT_ACTIVE } else { DOT });
        s.step(dt);
    }
    // Desde el centro de la barra, que en las Letras está en otro sitio.
    let cx = body.x + dots_x(body.w);
    let to = ui.input.mouse.filter(|_| hovered && !calm).map(|m| m.x - cx);
    let waving = h.wave.step(to, now, calm);
    let wave = h.wave;
    let k = h.reveal.value.clamp(0.0, 1.0);
    let widths: Vec<f32> = pages.iter().map(|p| h.dots[p.index()].value.max(DOT)).collect();
    let moving = waving || !h.reveal.is_settled_eps(0.002) || !h.shift.is_settled() || h.dots.iter().any(|s| !s.is_settled());
    if moving {
        ui.request_anim();
    }
    let dots_y = body.y + DOTS_Y;
    // Puntos (se desvanecen cuando aparece la barra de iconos).
    if k < 0.999 {
        let lefts = dot_lefts(cx, &widths);
        for (i, w) in widths.iter().enumerate() {
            let active = pages[i] == page;
            let c = if active { Color::white(1.0) } else { Color::white(0.45) };
            ui.c.fill_rrect(
                Rect::new(lefts[i], dots_y - DOT_H / 2.0, *w, DOT_H),
                DOT_H / 2.0,
                c.mul_alpha(1.0 - k),
            );
        }
        // Un botón invisible sobre los puntos para que el cursor cambie y se pueda saltar de página al clicar uno.
        let _ = ui.button(wid("hdr.dots"), hover_zone);
    }
    // Barra de iconos.
    if k > 0.001 {
        let rects = icon_bar_rects(cx, dots_y, pages.len());
        ui.c.with_alpha(k, |c| {
            c.fill_rrect(
                Rect::new(
                    rects[0].x - 6.0,
                    dots_y - ICON_BTN / 2.0 - 2.0,
                    rects[rects.len() - 1].right() - rects[0].x + 12.0,
                    ICON_BTN + 4.0,
                ),
                (ICON_BTN + 4.0) / 2.0,
                Color::white(0.08),
            )
        });
        let outer = ui.c.save_transform();
        let lift = |ui: &mut Ui, r: Rect| {
            let x = r.center().x - cx;
            let near = wave.near(x, WAVE_REACH);
            ui.c.translate(WAVE_PUSH * wave.push(x, WAVE_REACH), -WAVE_RISE * near);
            ui.c.scale_about(r.center(), 1.0 + WAVE_GROW * near);
            near
        };
        let mut go: Option<PageKind> = None;
        for (i, p) in pages.iter().enumerate() {
            let near = lift(ui, rects[i]);
            let rest = if *p == page { palette::TEXT } else { palette::TEXT_FAINT };
            let color = Color::lerp(rest, palette::TEXT, near);
            let mut clicked = false;
            let resp = ui.icon_button(
                wid_n("hdr.icon", p.index() as u64),
                rects[i],
                page_icon(*p),
                color.mul_alpha(k),
                ICON_SIZE,
            );
            ui.c.restore_transform(outer);
            if resp.clicked && *p != page {
                clicked = true;
            }
            if clicked {
                go = Some(*p);
            }
        }
        // El engranaje: abre la ventana de ajustes (D106).
        let gear = rects[rects.len() - 1];
        let near = lift(ui, gear);
        let color = Color::lerp(palette::TEXT_FAINT, palette::TEXT, near).mul_alpha(k);
        let resp = ui.icon_button(wid("hdr.gear"), gear, Icon::Gear, color, ICON_SIZE);
        ui.c.restore_transform(outer);
        if resp.clicked {
            st.cmd(Command::OpenSettings);
        }
        if let Some(p) = go {
            st.cmd(Command::SetPage(p));
            st.cmd(Command::Tour(TourCmd::Jumped));
        }
    }
}

/// La barra de estado de siempre: batería, dispositivos, fecha, hora y la
/// luna, sin pasar del ancho de `body`.
fn status_bar(ui: &mut Ui, st: &mut AppState, body: Rect, cy: f32, shift: f32, pc: Option<f32>, bar: Option<DeviceBar>) {
    crate::battery::draw(ui, &st.power, st.battery_style(), Point::new(body.x + shift + BATTERY_X, cy));
    if let Some(bar) = bar {
        draw_devices(ui, st, &bar, Point::new(body.x + shift, body.y));
    }
    let date = winfmt::date_short(&st.local);
    let time = winfmt::time_short(&st.local, st.settings.time_format);
    let mut date_st = TextStyle::footnote().color(palette::TEXT_DIM);
    let time_st = TextStyle::footnote().weight(crate::gfx::Weight::Semibold).tabular();
    let dw = ui.c.measure(&date, &date_st, 200.0).0;
    let tw = ui.c.measure(&time, &time_st, 80.0).0;
    let x0 = body.x + shift + date_x(pc);
    // La fecha y la hora abren el calendario, como la hora de la fila: sin ella
    // no habría por dónde llegar.
    let zone = Rect::new(x0 - 4.0, cy - 12.0, dw + 6.0 + tw + 8.0, 24.0);
    let over = ui.interact(wid("hdr.clock"), zone, CursorKind::Hand);
    let near = ui.ease(wid("hdr.clock.near"), 0.0, over.hovered as u8 as f32, 0.12);
    date_st = date_st.color(Color::lerp(palette::TEXT_DIM, palette::TEXT, near));
    if over.clicked {
        st.cmd(Command::OpenPanel(crate::services::rusty_dock::Panel::Calendar));
    }
    ui.c.text(&date, Rect::new(x0, cy - 10.0, dw + 2.0, 20.0), &date_st);
    ui.c.text(&time, Rect::new(x0 + dw + 6.0, cy - 10.0, 80.0, 20.0), &time_st);
    // "No molestar": la luna tras la hora, y un clic lo quita.
    let moon_x = x0 + dw + 6.0 + tw + 5.0;
    if st.settings.dnd && moon_x + MOON < body.right() {
        let r = Rect::new(moon_x, cy - MOON / 2.0, MOON, MOON);
        if ui.icon_button(wid("hdr.dnd"), r, Icon::MoonFill, palette::TEXT_DIM, 12.0).clicked {
            st.cmd(Command::SetDnd(false));
        }
    }
}

/// Solo lo de arriba: sobre un panel, o aparte mientras se cambia. Sin la fila
/// (el calendario se abre también desde la fecha), la barra de estado.
pub fn draw_row(ui: &mut Ui, st: &mut AppState, body: Rect) {
    crate::demo::stage(st, |st| {
        let cy = body.y + TOP_Y;
        if st.row_shown() {
            return taskbar_row(ui, st, body, cy);
        }
        let pc = pc_battery(st);
        let bar = device_bar(st, false);
        status_bar(ui, st, body, cy, status_shift(body.w, pc, false), pc, bar);
    });
}

/// La fila de la barra de tareas en su lugar; los dispositivos
/// y la luna, junto al chevrón si caben.
fn taskbar_row(ui: &mut Ui, st: &mut AppState, body: Rect, cy: f32) {
    if st.row_in_bar {
        return;
    }
    let mut wave = st.ui.header.row;
    let l = crate::pages::taskbar::draw(ui, st, body, cy, &mut wave);
    st.ui.header.row = wave;
    // Lo que la visita pide pulsar: la red, que todos conocen y se abre en el
    // notch. Un dock puede no llevarla.
    let network = l.buttons.iter().find(|b| b.0 == notchi_core::taskbar_row::Button::Network);
    let shown = network.or(l.buttons.first()).map_or(l.clock, |b| b.1);
    let all = Rect::new(l.start.x, cy - 13.0, l.bell.right() - l.start.x, 26.0);
    st.ui.header.row_at = Some((all, shown));
    let mut right = l.chevron.x;
    if st.settings.dnd {
        let r = Rect::new(right - MOON, cy - MOON / 2.0, MOON, MOON);
        if ui.icon_button(wid("hdr.dnd"), r, Icon::MoonFill, palette::TEXT_DIM, 12.0).clicked {
            st.cmd(Command::SetDnd(false));
        }
        right = r.x;
    }
    // Con el buscador no queda sitio para ellos.
    if l.search.is_none() {
        let s = &st.settings.devices;
        if s.enabled && s.in_bar {
            let (shown, rest) = st.devices.bar(&s.hidden, BAR_DEVICES);
            if !shown.is_empty() {
                let size = device_size(st.battery_style());
                let room = (l.start.right() + 8.0 - body.x, right - body.x - 4.0);
                let bar = device_rects(room, TOP_Y, size, shown.len(), rest);
                draw_devices(ui, st, &bar, Point::new(body.x, body.y));
            }
        }
    }
}

/// Las flechas de un panel: a los lados, el de al lado, y abajo en medio, la que
/// vuelve a la página.
pub fn panel_arrows(ui: &mut Ui, st: &mut AppState, body: Rect, kind: notchi_core::panels::Kind) {
    let mut ask = None;
    if kind.in_the_row() && st.row_shown() {
        // Cada panel tiene su altura: la flecha se desliza a la mitad del nuevo,
        // y se pulsa en todo el borde. Así se pasa de uno a otro sin perseguirla.
        let secs = if ui.input.calm { 0.0 } else { ARROW_GLIDE_S };
        let (y, moving) = st.ui.header.panel_arrows_y.toward(body.center().y, secs, ui.now);
        if moving {
            ui.request_anim();
        }
        let (top, h) = (body.y + 2.0 * TOP_Y, (body.h - 4.0 * TOP_Y).max(ARROW.1));
        for (i, x) in [body.x + ARROW_X, body.right() - ARROW_X].into_iter().enumerate() {
            let zone = Rect::new(x - ARROW.0 / 2.0, top, ARROW.0, h);
            let (id, icon) = [("pnl.prev", Icon::ChevronLeft), ("pnl.next", Icon::ChevronRight)][i];
            if arrow(ui, id, zone, Point::new(x, y), icon, &mut st.ui.header.panel_arrows[i]) {
                ask = Some(Command::PanelStep(i == 1));
            }
        }
    }
    if st.settings.back_arrow.shows(st.touchpad.present) {
        let c = Point::new(body.center().x, body.bottom() - BACK_Y);
        let zone = Rect::from_center(c, BACK.0, BACK.1);
        if arrow(ui, "pnl.back", zone, c, Icon::ChevronUp, &mut st.ui.header.panel_arrows[2]) {
            ask = Some(Command::ClosePanel);
        }
        crate::tips::tip(ui, wid("pnl.back"), zone, || notchi_core::t!("Volver", "Back").into());
    }
    if let Some(c) = ask {
        st.cmd(c);
    }
}

/// Una flecha en `c`, que se pulsa en todo `r`: apagada en reposo; al
/// acercarse el puntero crece y se aclara, como los iconos de la barra.
pub(super) fn arrow(ui: &mut Ui, id: &str, r: Rect, c: Point, icon: Icon, wave: &mut Wave) -> bool {
    let calm = ui.input.calm;
    // La distancia al dibujo, no al centro: en lo alto de la zona ya está encima.
    let away = |m: Point| {
        let at = r.center();
        let dy = ((m.y - at.y).abs() - r.h / 2.0).max(0.0);
        ((m.x - at.x).abs() - r.w / 2.0).max(0.0).hypot(dy)
    };
    let to = ui.input.mouse.map(away).filter(|d| *d < 2.0 * ARROW_REACH);
    if wave.step(to, ui.now, calm) {
        ui.request_anim();
    }
    let near = wave.near(0.0, ARROW_REACH);
    let resp = ui.button(wid(id), r);
    let outer = ui.c.save_transform();
    if !calm {
        ui.c.scale_about(c, (1.0 + WAVE_GROW * near) * if resp.pressed { 0.92 } else { 1.0 });
    }
    ui.c.fill_circle(c, ARROW_DISC / 2.0, Color::white(0.16 * near));
    let color = Color::lerp(palette::TEXT_FAINT, palette::TEXT, near);
    ui.c.icon(icon, Rect::from_center(c, ARROW_ICON, ARROW_ICON), color);
    ui.c.restore_transform(outer);
    resp.clicked
}

/// El rectángulo que cubre `a` y `b`.
fn hull(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

/// La mitad de lo que mide la batería del PC en la barra de estado, si la lleva.
fn pc_battery(st: &AppState) -> Option<f32> {
    let there = st.power.has_battery && st.power.percent.is_some();
    there.then(|| crate::battery::width(st.battery_style()) / 2.0)
}

/// Hasta dónde llegan los dispositivos por la izquierda. Con un vídeo toda la
/// barra se aparta de la miniatura: con más, la hora no cabría.
fn devices_min_x(pc: Option<f32>, video: bool) -> f32 {
    let end = BASE_W - STATUS_MARGIN + 3.0;
    let room = date_x(pc) + DATE_TIME_W + notchi_core::music_layout::VIDEO_TEXT_X - end;
    if video {
        room.max(STATUS_MARGIN)
    } else {
        STATUS_MARGIN
    }
}

/// Los dispositivos que tocan en la barra de estado, si hay.
fn device_bar(st: &AppState, video: bool) -> Option<DeviceBar> {
    let s = &st.settings.devices;
    if !(s.enabled && s.in_bar) {
        return None;
    }
    let (shown, rest) = st.devices.bar(&s.hidden, BAR_DEVICES);
    let (pc, size) = (pc_battery(st), device_size(st.battery_style()));
    let room = (devices_min_x(pc, video), devices_right(pc, size));
    (!shown.is_empty()).then(|| device_rects(room, TOP_Y, size, shown.len(), rest))
}

/// Los dispositivos (spec de dispositivos, 6.1) de `bar`, con
/// su origen en `at`; un clic abre la página Dispositivos si está encendida.
fn draw_devices(ui: &mut Ui, st: &mut AppState, bar: &DeviceBar, at: Point) {
    let s = &st.settings.devices;
    let (shown, _) = st.devices.bar(&s.hidden, BAR_DEVICES);
    let (threshold, style) = (s.low_threshold, st.battery_style());
    let mut area: Option<Rect> = None;
    for (d, r) in shown.iter().zip(&bar.items) {
        let r = Rect::new(at.x + r.x, at.y + r.y, r.w, r.h);
        draw_bar_device(ui, d, style, r, threshold);
        area = Some(area.map_or(r, |a| hull(a, r)));
    }
    if let Some((r, n)) = bar.more {
        let r = Rect::new(at.x + r.x, at.y + r.y, r.w, r.h);
        let st_more = TextStyle::footnote().color(palette::TEXT_DIM).right().tabular();
        ui.c.text(&format!("+{n}"), r, &st_more);
        area = Some(area.map_or(r, |a| hull(a, r)));
    }
    if let Some(a) = area {
        if st.settings.pages.devices && ui.button(wid("hdr.devices"), a).clicked {
            st.cmd(Command::SetPage(PageKind::Devices));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyrics_stop_a_moving_status_bar() {
        let mut h = HeaderUi::default();
        h.step_shift(Some(0.0), 0.016);
        h.step_shift(Some(80.0), 0.016);
        assert!(!h.shift.is_settled(), "a medio camino");
        h.step_shift(None, 0.016);
        assert!(h.shift.is_settled(), "si no, pide frames sin parar");
        assert_eq!(h.shift.value, 80.0);
        // Las Letras y la página que entra se dibujan en el mismo frame: `dt` es 0.
        h.step_shift(Some(0.0), 0.0);
        assert_eq!(h.shift.value, 0.0, "la página que entra ya la trae en su sitio");
    }

    /// La mitad de la batería más ancha, el bloque.
    const WIDEST: f32 = 14.0;

    #[test]
    fn devices_stay_inside_the_margin() {
        use notchi_core::settings::BatteryStyle::*;
        // En cualquier estilo caben dos.
        for style in [Ring, Block, Symbol, Level] {
            let size = device_size(style);
            let pc = Some(crate::battery::width(style) / 2.0);
            let bar = device_rects((STATUS_MARGIN, devices_right(pc, size)), TOP_Y, size, 2, 0);
            assert_eq!((bar.items.len(), bar.more), (2, None), "{style:?}");
        }
        let size = device_size(Ring);
        assert!([Ring, Block, Symbol, Level]
            .iter()
            .all(|s| crate::battery::width(*s) <= 2.0 * WIDEST));
        let min = STATUS_MARGIN;
        for right in [Some(RING_HALF), Some(WIDEST), None].map(|pc| devices_right(pc, size)) {
            let bar = device_rects((min, right), TOP_Y, size, 2, 3);
            assert_eq!(bar.items.len(), 2);
            assert_eq!(bar.more.map(|m| m.1), Some(3));
            let left = bar.more.map(|m| m.0.x).unwrap_or(bar.items[0].x);
            assert!(left >= min, "{left} se sale ({min})");
            // Con muchos, el "+N" se queda los que no caben.
            let many = device_rects((min, right), TOP_Y, size, 9, 0);
            let left = many.more.map(|m| m.0.x).unwrap_or(many.items[0].x);
            assert!(left >= min, "{left}");
            assert_eq!(many.items.len() + many.more.map(|m| m.1).unwrap_or(0), 9);
        }
    }

    #[test]
    fn devices_sit_left_of_the_pc_battery() {
        let size = device_size(BatteryStyle::Ring);
        let at = |pc, n| device_rects((STATUS_MARGIN, devices_right(pc, size)), TOP_Y, size, n, 0);
        let bar = at(Some(RING_HALF), 2);
        let last = bar.items.last().unwrap();
        assert_eq!(last.right(), BATTERY_X - RING_HALF - size.gap);
        assert!(bar.more.is_none());
        // Sin batería en el PC, el último ocupa su sitio.
        let bar = at(None, 1);
        assert_eq!(bar.items[0].center().x, BATTERY_X);
    }

    #[test]
    fn the_status_bar_clears_the_video_thumbnail() {
        use notchi_core::music_layout::{video_layout, VIDEO_TEXT_X};
        let art = video_layout(Rect::new(0.0, 0.0, 420.0, 140.0)).art;
        let (ring, wide) = (Some(RING_HALF), Some(WIDEST));
        let at = |pc, style, n, rest| {
            let size = device_size(style);
            let room = (devices_min_x(pc, true), devices_right(pc, size));
            device_rects(room, TOP_Y, size, n, rest)
        };
        let more = |pc| at(pc, BatteryStyle::Ring, 2, 3);
        let rings = at(None, BatteryStyle::Ring, 1, 0);
        let blocks = |rest| at(wide, BatteryStyle::Block, 2, rest);
        for (pc, left) in [
            (ring, status_left(ring, None)),
            (ring, status_left(ring, Some(&more(ring)))),
            (wide, status_left(wide, Some(&more(wide)))),
            (wide, status_left(wide, Some(&blocks(0)))),
            (wide, status_left(wide, Some(&blocks(3)))),
            (None, status_left(None, Some(&rings))),
        ] {
            // Lo de más a la izquierda queda alineado con el título.
            let shift = video_shift(left);
            assert_eq!(left + shift, VIDEO_TEXT_X, "{left}");
            assert!(left + shift >= art.right() + 8.0);
            // Con todo puesto, la fecha y la hora (unos 120 dp en 12 h)
            // caben.
            assert!(date_x(pc) + shift + DATE_TIME_W <= BASE_W - STATUS_MARGIN + 3.0, "{shift}");
        }
        // Sin anillos la fecha ya queda a la derecha: no se mueve.
        assert_eq!(video_shift(status_left(None, None)), 0.0);
    }

    #[test]
    fn arrows_and_dots_follow_the_body_width() {
        // Página de 420: como siempre.
        let at = |w| arrow_rects(Rect::new(0.0, 0.0, w, 140.0));
        let [l, r] = at(420.0);
        assert_eq!((l.center().x, r.center().x), (12.0, 408.0));
        assert_eq!((l.center().y, r.center().y), (70.0, 70.0), "a media altura");
        // En el margen: ni la carátula ni las filas de Dispositivos.
        assert!(l.right() <= 22.0 && r.x >= 398.0, "{l:?} {r:?}");
        // Ni crecido se sale del notch.
        assert!(ARROW_X - ARROW_DISC / 2.0 * (1.0 + WAVE_GROW) >= 2.0);
        assert_eq!(dots_x(420.0), 210.0);
        // Modo Letras de 520: la flecha al borde derecho, los puntos centrados.
        assert_eq!(at(520.0)[1].center().x, 508.0);
        assert_eq!(dots_x(520.0), 260.0);
    }

    #[test]
    fn status_bar_moves_over_the_left_column_in_lyrics_mode() {
        use notchi_core::geom::Rect;
        use notchi_core::music_layout::{layout, LYRICS_SPLIT_X};
        assert_eq!(status_shift(420.0, None, false), 0.0);
        assert_eq!(status_shift(500.0, None, false), 40.0, "centrada en un notch más ancho");
        // A 520 la barra de estado (batería, fecha, hora) va a la columna de
        // texto: ni encima de la carátula ni pasado el separador.
        for half in [RING_HALF, WIDEST] {
            let s = status_shift(520.0, Some(half), true);
            let l = layout(Rect::new(0.0, 0.0, 520.0, 140.0), true);
            let battery_left = BATTERY_X + s - half;
            assert!(
                battery_left >= l.art.right() + 8.0,
                "{battery_left} pisa la carátula ({})",
                l.art.right()
            );
            assert_eq!(battery_left, l.title.x, "alineada con el título");
            // La fecha y la hora ocupan unos 100 dp ("30/10/2026 16:05" a 12 dp).
            let text_end = date_x(Some(half)) + s + 100.0;
            assert!(text_end < LYRICS_SPLIT_X - 8.0, "{text_end}");
        }
    }

    #[test]
    fn music_controls_stay_clear_of_the_page_dots() {
        use notchi_core::geom::Rect;
        use notchi_core::music_layout::{layout, video_layout};
        // La barra de iconos se pinta y se registra después de la página:
        // un botón de Música dentro de su zona quedaba tapado al pasar el
        // ratón y su franja de abajo se la llevaban los puntos.
        for (w, lyrics) in [(420.0, false), (520.0, true)] {
            let body = Rect::new(0.0, 0.0, w, 140.0);
            let l = layout(body, lyrics);
            let zone = dots_hover_zone(body, PageKind::ALL.len());
            for r in [l.prev, l.play, l.next, l.lyrics_btn, l.volume_btn] {
                let apart = r.right() <= zone.x || r.x >= zone.right() || r.bottom() <= zone.y;
                assert!(apart, "{r:?} pisa la zona de los puntos {zone:?} (letras: {lyrics})");
            }
        }
        let body = Rect::new(0.0, 0.0, 420.0, 140.0);
        let (v, zone) = (video_layout(body), dots_hover_zone(body, PageKind::ALL.len()));
        for r in [v.open_btn, v.lyrics_btn, v.prev, v.back, v.play, v.forward, v.next, v.volume_btn] {
            let apart = r.right() <= zone.x || r.x >= zone.right() || r.bottom() <= zone.y;
            assert!(apart, "{r:?} pisa la zona de los puntos {zone:?} (vídeo)");
        }
    }

    #[test]
    fn dots_are_centred_on_the_page_centre() {
        // Cuatro puntos inactivos (3,6) y uno activo (15) con hueco de 4,5: 47,4 de ancho, centrado en x=210.
        let widths = [15.0, 3.6, 3.6, 3.6, 3.6];
        let xs = dot_lefts(210.0, &widths);
        assert!((xs[0] - (210.0 - 47.4 / 2.0)).abs() < 1e-3, "{xs:?}");
        assert!((xs[4] + 3.6 - (210.0 + 47.4 / 2.0)).abs() < 1e-3, "{xs:?}");
        assert!((xs[1] - (xs[0] + 15.0 + DOT_GAP)).abs() < 1e-3);
    }

    #[test]
    fn every_page_has_its_dot() {
        let h = HeaderUi::default();
        assert_eq!(h.dots.len(), PageKind::ALL.len());
        for p in PageKind::ALL {
            assert!(p.index() < h.dots.len(), "{p:?}");
        }
    }

    #[test]
    fn icon_bar_has_a_button_per_page_and_a_gear() {
        let r = icon_bar_rects(210.0, 133.0, PageKind::ALL.len());
        assert_eq!(r.len(), PageKind::ALL.len() + 1);
        assert_eq!(icon_bar_rects(210.0, 133.0, 3).len(), 4, "tres páginas encendidas y el engranaje");
        let first = r[0];
        let last = r[r.len() - 1];
        assert!((first.x + (last.right() - first.x) / 2.0 - 210.0).abs() < 1e-3, "centred on 210");
        assert!(r.iter().all(|b| b.w == ICON_BTN && b.h == ICON_BTN));
        assert!((r[1].x - (r[0].right() + ICON_GAP)).abs() < 1e-3);
    }

    #[test]
    fn the_whole_icon_bar_keeps_it_open() {
        // Con seis páginas y el engranaje la barra medía más que la zona
        // fija de ±90 dp: al ir al engranaje o al primer icono se cerraba.
        let body = Rect::new(0.0, 0.0, 420.0, 140.0);
        for pages in 1..=PageKind::ALL.len() {
            let zone = dots_hover_zone(body, pages);
            let r = icon_bar_rects(dots_x(body.w), DOTS_Y, pages);
            for b in [r[0], r[r.len() - 1]] {
                assert!(
                    b.x >= zone.x && b.right() <= zone.right(),
                    "{pages} páginas: {b:?} fuera de {zone:?}"
                );
                assert!(
                    b.y >= zone.y && b.bottom() <= zone.bottom(),
                    "{pages} páginas: {b:?} fuera de {zone:?}"
                );
            }
        }
        let few = dots_hover_zone(body, 1);
        assert!(
            (few.w - DOTS_HOVER_HALF.0 * 2.0).abs() < 1e-3,
            "con pocas páginas sigue la zona de siempre"
        );
    }

    #[test]
    fn every_page_has_an_icon() {
        let icons: Vec<Icon> = PageKind::ALL.iter().map(|p| page_icon(*p)).collect();
        for (i, a) in icons.iter().enumerate() {
            assert!(!icons[..i].contains(a), "icon {a:?} used twice");
        }
    }
}
