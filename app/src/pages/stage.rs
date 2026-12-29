//! Lo que la visita guiada enseña sobre las páginas: lo demás a oscuras, un aro
//! en lo que hay que pulsar, y los dedos, el puntero o las teclas haciéndolo
//! antes que nadie. Nada de esto se pulsa: debajo está el notch de verdad.

use super::clipboard::tools_rect;
use super::coach::Ways;
use super::header::{arrow_rects, dots_rect, gear_index, icon_bar_rects, panel_arrow_spots, DOTS_Y};
use super::tour::Photo;
use super::{PageKind, PAGE_H, PAGE_W};
use crate::clock;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::Ui;
use notchi_core::fade::{Fade, Glide};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::shelf_layout::card_rect;
use notchi_core::svgpath::Seg;
use notchi_core::t;
use notchi_core::tour::Task;
use notchi_core::tour_show::{self as show, PARTY_S};

/// Lo oscuro que se queda lo que no toca.
const DARK: f32 = 0.68;
/// Bajo los dedos se sigue viendo la página, que se mueve con ellos.
const DIM: f32 = 0.5;
const DARK_S: f64 = 0.28;
/// Lo que tarda la luz en llegar a su sitio, y en cerrarse si no lo hay.
const SPOT_S: f64 = 0.5;
const CLOSE_S: f64 = 0.2;
/// Lo que recorren los dedos (dp), y lo que se llevan la página.
const REACH: (f32, f32) = (118.0, 52.0);
const NUDGE: (f32, f32) = (22.0, 7.0);
/// Lo que ocupa el puntero desde la punta.
const POINTER_H: f32 = 26.0;
/// Lo que la luz se queda en la fila entera antes de ir al icono (s).
const ROW_S: f64 = 1.1;
const FINGER: f32 = 10.0;
const PAPERS: usize = 64;
/// Sin animaciones, el momento que se enseña: a mitad del gesto, o pulsando.
const STILL: (f64, f64, f64, f64) = (0.85, 1.26, 2.36, 1.2);

/// Papel y luz son blancos con cualquier estilo; un blanco puro sería en el
/// claro el color de la tinta (`Look::paint`).
const PAPER: Color = Color::hex(0xFFFFFC);

/// Hacia dónde van los dedos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Side,
    Down,
    Up,
}

/// Lo que se ve junto a la mascota: con qué se hace.
#[derive(Clone, Debug, PartialEq)]
pub enum Device {
    Pad(Way),
    /// El ratón: un clic, o el que va antes a los puntos.
    Mouse {
        visit: bool,
    },
    /// Uno de sus botones del lado.
    Side(usize),
    Key(&'static str),
    /// Ctrl, sin soltarla, y un clic.
    CtrlClick,
    /// La tecla de Windows y las demás, a la vez.
    Chord,
    /// Hecho.
    Tick,
}

/// Lo que la visita enseña sobre la página, de un frame a otro.
#[derive(Debug, Default)]
pub struct StageUi {
    dark: Glide,
    spot: Option<[Fade; 5]>,
    /// Lo que se deja llevar la página: lo pone este frame y se ve en el
    /// siguiente.
    pub nudge: (f32, f32),
    last: f64,
}

/// Lo que se pide a la página en este momento.
#[derive(Default)]
struct Cue {
    dark: f32,
    /// Lo que se queda a la luz, y su radio.
    spot: Option<(Rect, f32)>,
    act: Act,
}

#[derive(Default)]
enum Act {
    #[default]
    None,
    Fingers(Way),
    /// El puntero, que va y pulsa ahí.
    Click(Point),
    /// A los puntos y, abiertos, a un icono.
    Visit(Point, Point),
    /// La tecla que aparta el notch, en pequeño.
    Aside,
    Snip,
    Party,
}

/// Un cuerpo de 420 centrado en `lay`, como el de las páginas.
fn page_of(lay: Rect) -> Rect {
    Rect::new(lay.center().x - PAGE_W / 2.0, lay.y, PAGE_W, PAGE_H)
}

/// La página a la que se va con su icono: la del portapapeles, que es la que
/// sigue, si no es en la que se está.
fn goal(st: &AppState) -> usize {
    let pages = super::enabled_pages(&st.settings.pages);
    let clip = pages.iter().position(|p| *p == PageKind::Clipboard && *p != st.page);
    clip.or_else(|| pages.iter().position(|p| *p != st.page)).unwrap_or(0)
}

/// `since`: lo que hace que se pide.
fn cue(st: &AppState, lay: Rect, task: Task, since: f64) -> Cue {
    let w = Ways::of(st);
    let round = |c: Point, side: f32| Some((Rect::from_center(c, side, side), side / 2.0));
    let fingers = |way| Cue {
        dark: DIM,
        spot: None,
        act: Act::Fingers(way),
    };
    let click = |c: Point| Cue {
        dark: DARK,
        spot: round(c, 30.0),
        act: Act::Click(c),
    };
    let row = st.ui.header.row_at.map(|(all, _)| (all.inset(-5.0, -3.0), all.h / 2.0 + 3.0));
    // Los puntos y, cuando se abren, el icono que se pulsa.
    let icon = |i: usize| {
        let pages = super::enabled_pages(&st.settings.pages).len();
        let dots = dots_rect(lay, pages);
        let at = icon_bar_rects(dots.center().x, dots.center().y, pages)[i].center();
        Cue {
            dark: DARK,
            spot: if st.ui.header.unfolded() > 0.6 {
                round(at, 27.0)
            } else {
                Some((dots, dots.h / 2.0))
            },
            act: Act::Visit(dots.center(), at),
        }
    };
    match task {
        Task::Turn if w.touchpad => fingers(Way::Side),
        Task::Turn => click(arrow_rects(Rect::new(lay.x, lay.y, lay.w, PAGE_H))[1].center()),
        Task::Jump => icon(goal(st)),
        Task::Settings => icon(gear_index(super::enabled_pages(&st.settings.pages).len())),
        Task::Snap if st.ui.tour.photo.is_some() => Cue {
            dark: DARK,
            ..Cue::default()
        },
        Task::Snap => Cue {
            dark: DARK,
            spot: None,
            act: Act::Snip,
        },
        // Con otra página delante no hay nada que señalar.
        Task::Found | Task::Tools | Task::Several if st.page != PageKind::Clipboard || st.panel.is_some() => Cue::default(),
        Task::Tools if st.demo.as_ref().is_some_and(|d| d.chosen().count > 0) => {
            let bar = tools_rect(page_of(lay)).inset(-3.0, -2.0);
            Cue {
                dark: DIM,
                spot: Some((bar, bar.h / 2.0)),
                act: Act::None,
            }
        }
        Task::Found | Task::Tools | Task::Several => match st.demo.as_ref().and_then(|d| d.free_card(page_of(lay))) {
            Some(card) => Cue {
                dark: DIM,
                spot: Some((card.inset(-2.0, -2.0), 12.0)),
                act: Act::Click(card.center()),
            },
            None => Cue::default(),
        },
        Task::Look => match st.demo.as_ref().and_then(|d| d.tick_at()) {
            Some(at) if st.page == PageKind::Todo && st.panel.is_none() => Cue {
                dark: DIM,
                spot: round(at, 24.0),
                act: Act::Click(at),
            },
            _ => Cue::default(),
        },
        Task::Open => match st.ui.header.row_at {
            Some((_, one)) if !w.pull => Cue {
                // Primero la fila, y luego lo que se pulsa.
                spot: if since < ROW_S { row } else { round(one.center(), 28.0) },
                ..click(one.center())
            },
            _ => Cue {
                dark: DARK,
                spot: row,
                act: if w.pull { Act::Fingers(Way::Down) } else { Act::None },
            },
        },
        Task::Beside if w.touchpad => fingers(Way::Side),
        Task::Beside => click(panel_arrow_spots(lay)[1]),
        Task::Close if w.touchpad => fingers(Way::Up),
        Task::Close if w.arrow => click(panel_arrow_spots(lay)[2]),
        Task::Close | Task::Keep => Cue {
            dark: DARK,
            spot: row,
            act: Act::None,
        },
        Task::Aside => Cue {
            dark: 0.8,
            spot: None,
            act: Act::Aside,
        },
        Task::Done => Cue {
            dark: 0.35,
            spot: None,
            act: Act::Party,
        },
        Task::Choose => Cue::default(),
    }
}

/// Dibuja sobre `lay` lo que toca. `live`: la visita sigue ahí; si no, se
/// apaga.
pub fn draw(ui: &mut Ui, st: &mut AppState, lay: Rect, live: bool) {
    let (now, calm) = (ui.now, ui.input.calm);
    let task = st.ui.tour.asked().filter(|_| live);
    let t = (now - st.ui.tour.shown.since).max(0.0);
    let c = task.map_or(Cue::default(), |k| cue(st, lay, k, if calm { ROW_S } else { t }));
    let (dark, fading) = st.ui.tour.stage.dark.toward(c.dark, if calm { 0.0 } else { DARK_S }, now);
    let spot = place_spot(&mut st.ui.tour.stage, lay, c.spot, now, calm);
    if st.demo.is_some() && live && st.panel.is_none() {
        // Que nadie los tome por suyos.
        let r = Rect::new(lay.x + 20.0, lay.y + DOTS_Y - 8.0, 90.0, 16.0);
        ui.c.text(t!("Ejemplo", "Example"), r, &TextStyle::new(10.0).color(palette::TEXT_FAINT));
    }
    if dark > 0.004 {
        let hole = spot
            .map(|(r, radius)| (cut(r, lay), radius))
            .filter(|(r, _)| r.w > 1.0 && r.h > 1.0);
        ui.c.unthemed(|c| c.path(&shade(lay, hole), Some(Color::black(dark)), None));
    }
    if let (Some((r, radius)), Some(_)) = (spot, c.spot) {
        // Mientras se pregunta si la fila se queda, sin latir.
        draw_ring(ui, r, radius, if calm || task == Some(Task::Keep) { 1.1 } else { t });
    }
    let acts = !matches!(c.act, Act::None);
    let mut nudge = (0.0, 0.0);
    // El puntero, sobre los puntos, asoma en la tira de debajo.
    let under = if matches!(c.act, Act::Visit(..)) { POINTER_H } else { 0.0 };
    ui.c.clip(Rect::new(lay.x, lay.y, lay.w, lay.h + under));
    match c.act {
        Act::None => {}
        Act::Fingers(way) => {
            let s = show::swipe(if calm { STILL.0 } else { t });
            let from = match way {
                // Desde la fila hacia abajo: es lo que baja.
                Way::Down => Point::new(lay.center().x, lay.y + 48.0),
                Way::Up => Point::new(lay.center().x, lay.center().y + REACH.1 / 2.0),
                Way::Side => Point::new(lay.center().x + REACH.0 / 2.0, lay.center().y),
            };
            draw_fingers(ui, from, way, s, 1.0);
            if !calm {
                nudge = match way {
                    Way::Side => (-NUDGE.0 * s.pull, 0.0),
                    Way::Down => (0.0, NUDGE.1 * s.pull),
                    Way::Up => (0.0, -NUDGE.1 * s.pull),
                };
            }
        }
        Act::Click(at) => {
            let k = show::click(if calm { STILL.1 } else { t });
            let from = Point::new(lay.center().x, lay.center().y + 14.0);
            let p = between(from, at, k.at, 10.0);
            // Con el puntero de verdad encima, el de ejemplo solo estorba.
            if !near(ui, at) {
                draw_pointer(ui, p, k.alpha, k.down, k.wave);
            }
        }
        Act::Visit(dots, icon) => {
            let v = show::visit(if calm { STILL.2 } else { t });
            if !near(ui, dots) {
                st.ui.header.unfold = v.open;
                let from = Point::new(lay.center().x + 70.0, lay.y + 62.0);
                let p = between(between(from, dots, v.to_dots, 12.0), icon, v.to_icon, 0.0);
                draw_pointer(ui, p, v.alpha, v.down, v.wave);
            }
        }
        Act::Aside => draw_little_screen(ui, lay.center(), show::hold(if calm { STILL.3 } else { t }).1),
        Act::Snip => draw_marquee(ui, page_of(lay), if calm { 2.6 } else { t }),
        Act::Party if !calm => draw_party(ui, Point::new(lay.center().x, lay.bottom()), lay.w / 2.0 - 16.0, t),
        Act::Party => {}
    }
    ui.c.unclip();
    if live {
        draw_photo(ui, st, lay);
    }
    let s = &mut st.ui.tour.stage;
    let settling = follow(s, nudge, now);
    let shining = s.spot.as_ref().is_some_and(|f| f.iter().any(|f| !f.done(now)));
    // Solo si hay algo que se mueva: en otra página puede no haber nada que
    // señalar.
    let moves = task.is_some_and(|k| match k {
        Task::Look => acts,
        Task::Keep => false,
        Task::Done => t < PARTY_S,
        _ => acts || c.spot.is_some(),
    });
    if fading || settling || shining || !calm && moves {
        ui.request_anim();
    }
}

/// La página va con los dedos; sin ellos vuelve a su sitio sin saltos.
fn follow(s: &mut StageUi, to: (f32, f32), now: f64) -> bool {
    let dt = (now - std::mem::replace(&mut s.last, now)).clamp(0.0, 0.05) as f32;
    let k = 1.0 - (-28.0 * dt).exp();
    let step = |v: f32, to: f32| if (to - v).abs() < 0.2 { to } else { v + (to - v) * k };
    s.nudge = (step(s.nudge.0, to.0), step(s.nudge.1, to.1));
    s.nudge != to
}

/// Lleva la luz a `to`: la primera vez se cierra desde la página entera, y sin
/// sitio se apaga donde está.
fn place_spot(s: &mut StageUi, lay: Rect, to: Option<(Rect, f32)>, now: f64, calm: bool) -> Option<(Rect, f32)> {
    let Some((r, radius)) = to else {
        let f = s.spot.as_mut()?;
        let c = Point::new(f[0].at(now) + f[2].at(now) / 2.0, f[1].at(now) + f[3].at(now) / 2.0);
        // Hacia su centro, una sola vez.
        if f[4].at(now) > 0.0 && f[4].done(now) {
            for (f, to) in f.iter_mut().zip([c.x, c.y, 0.0, 0.0, 0.0]) {
                f.aim(to, if calm { 0.0 } else { CLOSE_S }, now);
            }
        }
        if f.iter().all(|f| f.done(now)) {
            s.spot = None;
        }
        return read(s.spot.as_ref()?, now);
    };
    let f = s.spot.get_or_insert_with(|| [lay.x, lay.y, lay.w, lay.h, 32.0].map(Fade::still));
    for (f, to) in f.iter_mut().zip([r.x, r.y, r.w, r.h, radius]) {
        f.aim(to, if calm { 0.0 } else { SPOT_S }, now);
    }
    read(f, now)
}

fn read(f: &[Fade; 5], now: f64) -> Option<(Rect, f32)> {
    let r = Rect::new(f[0].at(now), f[1].at(now), f[2].at(now), f[3].at(now));
    Some((r, f[4].at(now).min(r.w / 2.0).min(r.h / 2.0).max(0.0)))
}

/// Lo de `r` que cae dentro de `lay`.
fn cut(r: Rect, lay: Rect) -> Rect {
    let (x, y) = (r.x.max(lay.x), r.y.max(lay.y));
    Rect::new(x, y, r.right().min(lay.right()) - x, r.bottom().min(lay.bottom()) - y)
}

/// `lay` entero menos el hueco, que va en sentido contrario.
fn shade(lay: Rect, hole: Option<(Rect, f32)>) -> Vec<Seg> {
    use Seg::*;
    let mut out = vec![
        MoveTo(lay.x, lay.y),
        LineTo(lay.right(), lay.y),
        LineTo(lay.right(), lay.bottom()),
        LineTo(lay.x, lay.bottom()),
        Close,
    ];
    if let Some((r, k)) = hole {
        let k = k.min(r.w / 2.0).min(r.h / 2.0).max(0.01);
        let turn = |x: f32, y: f32| ArcTo(k, k, 0.0, false, false, x, y);
        out.extend([
            MoveTo(r.x + k, r.y),
            turn(r.x, r.y + k),
            LineTo(r.x, r.bottom() - k),
            turn(r.x + k, r.bottom()),
            LineTo(r.right() - k, r.bottom()),
            turn(r.right(), r.bottom() - k),
            LineTo(r.right(), r.y + k),
            turn(r.right() - k, r.y),
            Close,
        ]);
    }
    out
}

fn near(ui: &Ui, at: Point) -> bool {
    ui.input.mouse.is_some_and(|m| (m.x - at.x).hypot(m.y - at.y) < 60.0)
}

fn between(a: Point, b: Point, k: f32, lift: f32) -> Point {
    let (x, y) = show::arc((a.x, a.y), (b.x, b.y), k, lift);
    Point::new(x, y)
}

fn draw_ring(ui: &mut Ui, r: Rect, radius: f32, t: f64) {
    let (k, left) = show::beat(t);
    let out = 9.0 * k;
    ui.c.stroke_rrect(r.inset(-out, -out), radius + out, palette::BLUE.with_alpha(0.7 * left), 2.0);
    ui.c.stroke_rrect(r, radius, palette::BLUE.with_alpha(0.28), 5.0);
    ui.c.stroke_rrect(r, radius, palette::BLUE, 1.8);
}

/// Dos dedos desde `from`, con la estela de lo andado.
fn draw_fingers(ui: &mut Ui, from: Point, way: Way, s: show::Swipe, grow: f32) {
    if s.alpha <= 0.0 {
        return;
    }
    let (dx, dy) = match way {
        Way::Side => (-REACH.0 * s.at, 0.0),
        Way::Down => (0.0, REACH.1 * s.at),
        Way::Up => (0.0, -REACH.1 * s.at),
    };
    let r = FINGER * grow * (1.12 - 0.12 * s.down);
    // Juntos, uno al lado del otro según hacia dónde van.
    let apart = 14.0 * grow;
    for side in [-1.0, 1.0] {
        let a = match way {
            Way::Side => Point::new(from.x, from.y + side * apart),
            _ => Point::new(from.x + side * apart, from.y),
        };
        let b = Point::new(a.x + dx, a.y + dy);
        let trail = Rect::new(a.x.min(b.x) - r, a.y.min(b.y) - r, dx.abs() + 2.0 * r, dy.abs() + 2.0 * r);
        ui.c.unthemed(|c| {
            c.fill_rrect(trail, r, palette::BLUE.with_alpha(0.30 * s.alpha * s.down));
            c.fill_circle(b, r + 5.0 * s.down, palette::BLUE.with_alpha(0.35 * s.alpha * s.down));
            c.fill_circle(b, r, PAPER.with_alpha(0.95 * s.alpha));
        });
    }
}

/// El puntero de ejemplo, con la punta en `p`.
fn draw_pointer(ui: &mut Ui, p: Point, alpha: f32, down: f32, wave: Option<f32>) {
    use Seg::*;
    if let Some(k) = wave {
        let c = palette::BLUE.with_alpha(0.8 * (1.0 - k) * alpha);
        ui.c.stroke_circle(p, 5.0 + 17.0 * k, c, 2.2);
    }
    if alpha <= 0.0 {
        return;
    }
    let s = 1.15 * (1.0 - 0.16 * down);
    let at = |x: f32, y: f32| (p.x + x * s, p.y + y * s);
    let mut path = Vec::new();
    for (i, (x, y)) in [
        (0.0, 0.0),
        (0.0, 15.6),
        (3.7, 12.3),
        (6.3, 18.2),
        (9.0, 17.0),
        (6.5, 11.3),
        (11.3, 11.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = at(x, y);
        path.push(if i == 0 { MoveTo(x, y) } else { LineTo(x, y) });
    }
    path.push(Close);
    let (paper, ink) = (PAPER.with_alpha(alpha), Color::hex(0x101014).with_alpha(alpha));
    ui.c.unthemed(|c| c.path(&path, Some(paper), Some((ink, 1.3))));
}

/// Una pantalla en pequeño: el notch se va mientras la tecla está hundida.
fn draw_little_screen(ui: &mut Ui, c: Point, away: f32) {
    let r = Rect::from_center(c, 136.0, 80.0);
    ui.c.unthemed(|c| {
        c.fill_rrect(r, 9.0, Color::hex(0x1B3A66));
        // Una ventana detrás, con lo que el notch tapaba.
        let win = Rect::new(r.x + 16.0, r.y + 5.0, r.w - 32.0, 60.0);
        c.fill_rrect(win, 5.0, Color::hex(0xE9EDF4));
        for (i, w) in [64.0, 84.0, 74.0, 50.0].into_iter().enumerate() {
            let line = Rect::new(win.x + 10.0, win.y + 22.0 + 9.0 * i as f32, w, 3.4);
            c.fill_rrect(line, 1.7, Color::hex(0xB4BDCB));
        }
        for (x, color) in [(0.0, 0xFF5F57), (26.0, 0x0A84FF), (52.0, 0x34C759)] {
            // Las pestañas que quedan debajo del notch.
            let tab = Rect::new(r.center().x - 37.0 + x, win.y + 4.0, 22.0, 7.0);
            c.fill_rrect(tab, 3.0, Color::hex(color));
        }
        c.clip(r);
        let notch = Rect::new(r.center().x - 42.0, r.y - 12.0 - 30.0 * away, 84.0, 32.0);
        c.fill_rrect(notch, 10.0, Color::black(1.0));
        c.unclip();
        c.stroke_rrect(r, 9.0, Color::hex(0x8E97A6), 2.0);
    });
}

/// Un trozo de pantalla que se elige arrastrando, tras pulsar las teclas.
fn draw_marquee(ui: &mut Ui, page: Rect, t: f64) {
    let t = t.rem_euclid(show::SNIP_S);
    let (k, alpha) = show::marquee(t);
    if alpha <= 0.0 {
        return;
    }
    let a = Point::new(page.x + 128.0, page.y + 40.0);
    let b = Point::new(a.x + 4.0 + 160.0 * k, a.y + 4.0 + 72.0 * k);
    let r = Rect::new(a.x, a.y, b.x - a.x, b.y - a.y);
    ui.c.fill_rrect(r, 2.0, Color::white(0.10 * alpha));
    ui.c.stroke_rrect(r, 2.0, Color::white(0.95 * alpha), 1.4);
    for (x, y) in [(r.x, r.y), (r.right(), r.y), (r.x, r.bottom()), (r.right(), r.bottom())] {
        ui.c.fill_circle(Point::new(x, y), 2.6, palette::BLUE.with_alpha(alpha));
    }
    // La cruz del puntero, en la esquina que se arrastra.
    let ink = Color::white(alpha);
    ui.c.line(Point::new(b.x - 7.0, b.y), Point::new(b.x + 7.0, b.y), ink, 1.4);
    ui.c.line(Point::new(b.x, b.y - 7.0), Point::new(b.x, b.y + 7.0), ink, 1.4);
}

fn draw_party(ui: &mut Ui, from: Point, spread: f32, t: f64) {
    const COLORS: [Color; 6] = [
        palette::BLUE,
        palette::GREEN,
        palette::ORANGE,
        Color::hex(0xFF375F),
        Color::hex(0xBF5AF2),
        Color::hex(0xFFD60A),
    ];
    for p in (0..PAPERS).filter_map(|i| show::paper(i, t, spread)) {
        let c = Point::new(from.x + p.x, from.y + p.y);
        // Girado: un cuadrado visto más o menos de canto.
        let (s, k) = (p.turn * std::f32::consts::TAU).sin_cos();
        let at = |x: f32, y: f32| (c.x + x * k - y * s, c.y + x * s + y * k);
        let (w, h) = (3.4, 2.2 * p.flat);
        let corners = [at(-w, -h), at(w, -h), at(w, h), at(-w, h)];
        let mut path: Vec<Seg> = corners.into_iter().map(|(x, y)| Seg::LineTo(x, y)).collect();
        path[0] = Seg::MoveTo(corners[0].0, corners[0].1);
        path.push(Seg::Close);
        ui.c.path(&path, Some(COLORS[p.kind % COLORS.len()].with_alpha(p.alpha)), None);
    }
}

/// La mascota sale de la tira con su cámara y la foto vuela a la primera
/// tarjeta.
fn draw_photo(ui: &mut Ui, st: &mut AppState, lay: Rect) {
    let Some(photo) = st.ui.tour.photo.clone() else { return };
    let pic = st.shelf_thumbs.get(&photo.path()).cloned().flatten();
    let now = clock::mono();
    if pic.is_some() && photo.ready.is_none() {
        if let Some(p) = &mut st.ui.tour.photo {
            p.ready = Some(now);
        }
    }
    let n = st.demo.as_ref().map_or(1, |d| d.chosen().all) + usize::from(!photo.landed);
    let card = card_rect(page_of(lay), 0, n, 0.0);
    let to = Rect::new(
        card.x + super::clipboard::PIC_IN,
        card.y + super::clipboard::PIC_IN,
        card.w - 2.0 * super::clipboard::PIC_IN,
        super::clipboard::PIC_H,
    );
    if crate::snip_peek::draw_act(
        ui,
        lay,
        &photo_scene(st, &photo, now, ui.input.calm),
        pic.as_ref(),
        to,
        !photo.landed,
    ) {
        ui.request_anim();
    }
}

fn photo_scene(st: &AppState, p: &Photo, now: f64, calm: bool) -> notchi_core::snapshot::Scene {
    let alone = calm || !st.settings.mascot;
    notchi_core::snapshot::scene((now - p.at).max(0.0), p.ready.map(|r| (r - p.at).max(0.0)), alone)
}

// -------------------------------------------------- junto a la mascota

const PAD: (f32, f32) = (54.0, 36.0);
const MOUSE: (f32, f32) = (24.0, 36.0);
const KEY_H: f32 = 26.0;
const KEY_GAP: f32 = 4.0;

const CTRL: &str = "Ctrl";
const CTRL_GAP: f32 = 9.0;

fn key_style() -> TextStyle {
    TextStyle::new(11.0).weight(Weight::Semibold).center()
}

fn key_w(ui: &mut Ui, label: &str) -> f32 {
    (ui.c.measure(label, &key_style(), 160.0).0 + 16.0).ceil().max(KEY_H)
}

fn chord() -> [&'static str; 3] {
    ["", t!("Mayús", "Shift"), "S"]
}

/// Lo que ocupa.
pub fn device_w(ui: &mut Ui, d: &Device) -> f32 {
    match d {
        Device::Pad(_) => PAD.0,
        Device::Mouse { .. } | Device::Side(_) => MOUSE.0,
        Device::Key(label) => key_w(ui, label),
        Device::CtrlClick => key_w(ui, CTRL) + CTRL_GAP + MOUSE.0,
        Device::Chord => chord().map(|k| key_w(ui, k)).iter().sum::<f32>() + 2.0 * KEY_GAP,
        Device::Tick => KEY_H,
    }
}

/// Lo dibuja con su borde izquierdo en `at`, a los `t` segundos de pedirlo.
pub fn draw_device(ui: &mut Ui, d: &Device, at: Point, t: f64) {
    let calm = ui.input.calm;
    let pick = |still: f64| if calm { still } else { t };
    match d {
        Device::Pad(way) => {
            let r = Rect::new(at.x, at.y - PAD.1 / 2.0, PAD.0, PAD.1);
            ui.c.fill_rrect(r, 8.0, Color::white(0.10));
            ui.c.stroke_rrect(r, 8.0, Color::white(0.42), 1.4);
            let s = show::swipe(pick(STILL.0));
            let (cx, cy) = (r.center().x, r.center().y);
            let (dx, dy) = match way {
                Way::Side => (13.0 - 26.0 * s.at, 0.0),
                Way::Down => (0.0, -8.0 + 16.0 * s.at),
                Way::Up => (0.0, 8.0 - 16.0 * s.at),
            };
            for side in [-1.0, 1.0] {
                let (ox, oy) = if *way == Way::Side { (0.0, 5.5 * side) } else { (5.5 * side, 0.0) };
                let c = Point::new(cx + dx + ox, cy + dy + oy);
                ui.c.fill_circle(c, 6.4, palette::BLUE.with_alpha(0.4 * s.alpha * s.down));
                ui.c.fill_circle(c, 4.0, palette::TEXT.mul_alpha(s.alpha));
            }
        }
        Device::Mouse { visit } => {
            let (down, wave) = if *visit {
                let v = show::visit(pick(STILL.2));
                (v.down, v.wave)
            } else {
                let c = show::click(pick(STILL.1));
                (c.down, c.wave)
            };
            draw_mouse(ui, at, Some(0), down, wave);
        }
        Device::Side(i) => {
            let down = show::hold(pick(STILL.3)).0;
            draw_mouse(ui, at, Some(1 + i), down, None);
        }
        Device::Key(label) => {
            let w = key_w(ui, label);
            draw_key(
                ui,
                Rect::new(at.x, at.y - KEY_H / 2.0, w, KEY_H),
                label,
                show::hold(pick(STILL.3)).0,
            );
        }
        Device::CtrlClick => {
            let c = show::click(pick(STILL.1));
            let w = key_w(ui, CTRL);
            draw_key(ui, Rect::new(at.x, at.y - KEY_H / 2.0, w, KEY_H), CTRL, c.alpha);
            draw_mouse(ui, Point::new(at.x + w + CTRL_GAP, at.y), Some(0), c.down, c.wave);
        }
        Device::Chord => {
            let mut x = at.x;
            for (i, label) in chord().into_iter().enumerate() {
                let w = key_w(ui, label);
                let down = show::chord(pick(STILL.3).rem_euclid(show::SNIP_S), i);
                draw_key(ui, Rect::new(x, at.y - KEY_H / 2.0, w, KEY_H), label, down);
                x += w + KEY_GAP;
            }
        }
        Device::Tick => {
            let k = if calm { 1.0 } else { (t / 0.28).clamp(0.0, 1.0) as f32 };
            let k = 1.0 - (1.0 - k).powi(3);
            let c = Point::new(at.x + KEY_H / 2.0, at.y);
            ui.c.fill_circle(c, KEY_H / 2.0 * (0.6 + 0.4 * k), palette::GREEN.with_alpha(k));
            let side = 15.0 * (0.6 + 0.4 * k);
            ui.c.icon(Icon::Check, Rect::from_center(c, side, side), PAPER.with_alpha(k));
        }
    }
}

/// Una tecla, hundida `down`: baja sobre su canto y se enciende.
fn draw_key(ui: &mut Ui, r: Rect, label: &str, down: f32) {
    const EDGE: f32 = 3.0;
    let rest = Color::hex(0x48484C);
    ui.c.fill_rrect(r.offset(0.0, EDGE), 6.5, Color::hex(0x222226));
    let r = r.offset(0.0, EDGE * down);
    ui.c.unthemed(|c| {
        c.fill_rrect(r, 6.5, Color::lerp(rest, palette::BLUE, down));
        c.stroke_rrect(r.inset(0.5, 0.5), 6.0, PAPER.with_alpha(0.22 + 0.3 * down), 1.0);
    });
    if label.is_empty() {
        return ui.c.icon(Icon::Windows, Rect::from_center(r.center(), 12.0, 12.0), PAPER);
    }
    ui.c.unthemed(|c| c.text(label, r, &key_style().color(PAPER)));
}

/// Un ratón: `lit` es el botón que se pulsa (0, el izquierdo; 1 y 2, los del
/// lado).
fn draw_mouse(ui: &mut Ui, at: Point, lit: Option<usize>, down: f32, wave: Option<f32>) {
    let r = Rect::new(at.x, at.y - MOUSE.1 / 2.0, MOUSE.0, MOUSE.1);
    let radius = MOUSE.0 / 2.0;
    ui.c.fill_rrect(r, radius, Color::white(0.10));
    if lit == Some(0) && down > 0.0 {
        // Medio lomo: hasta el centro y hasta la raya.
        ui.c.clip(Rect::new(r.x, r.y, radius, 15.0));
        ui.c.fill_rrect(r, radius, palette::BLUE.with_alpha(down));
        ui.c.unclip();
    }
    ui.c.stroke_rrect(r, radius, Color::white(0.42), 1.4);
    let line = Color::white(0.30);
    ui.c.line(
        Point::new(r.x + 1.0, r.y + 15.0),
        Point::new(r.right() - 1.0, r.y + 15.0),
        line,
        1.2,
    );
    ui.c.line(Point::new(r.center().x, r.y + 1.0), Point::new(r.center().x, r.y + 15.0), line, 1.2);
    ui.c.fill_rrect(Rect::from_center(Point::new(r.center().x, r.y + 9.0), 3.4, 7.0), 1.7, palette::TEXT);
    for i in 0..2 {
        let on = if lit == Some(1 + i) { down } else { 0.0 };
        let b = Rect::new(r.x - 2.0 - on, r.y + 17.0 + 7.5 * (1 - i) as f32, 4.0 + on, 6.0);
        ui.c.fill_rrect(b, 2.0, Color::lerp(Color::hex(0x8E8E93), palette::BLUE, on));
    }
    if let Some(k) = wave {
        let c = Point::new(r.x + 5.0, r.y + 4.0);
        ui.c.stroke_circle(c, 4.0 + 8.0 * k, palette::BLUE.with_alpha(0.8 * (1.0 - k)), 1.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::Settings;
    use notchi_core::store::Store;

    fn state(touchpad: bool) -> AppState {
        let mut st = AppState::new(Settings::default(), Store::default());
        st.touchpad.present = touchpad;
        let at = Rect::new(20.0, 5.0, 380.0, 26.0);
        st.ui.header.row_at = Some((at, Rect::new(300.0, 7.0, 22.0, 22.0)));
        st
    }

    /// Lo que se pide pulsar está siempre a la luz, y dentro de la página.
    #[test]
    fn what_is_clicked_is_in_the_light() {
        let lay = Rect::new(0.0, 0.0, 420.0, 140.0);
        for touchpad in [false, true] {
            let st = state(touchpad);
            for task in [
                Task::Turn,
                Task::Jump,
                Task::Open,
                Task::Beside,
                Task::Close,
                Task::Settings,
                Task::Keep,
            ] {
                let c = cue(&st, lay, task, ROW_S);
                assert!(c.dark > 0.3, "{task:?} no destaca nada");
                match (c.act, c.spot) {
                    (Act::Click(p), Some((r, _))) => assert!(r.contains(p) && lay.contains(p), "{task:?}: {p:?}"),
                    (Act::Visit(dots, icon), Some((r, _))) => {
                        assert!(r.contains(dots) && lay.contains(icon), "{task:?}");
                    }
                    (Act::Fingers(_), _) => assert!(touchpad, "{task:?}: dedos sin touchpad"),
                    (Act::None, Some(_)) => {}
                    _ => panic!("{task:?} no enseña dónde"),
                }
            }
        }
    }

    /// El recorte, sus botones y otro más; y en Tareas, la que falta por marcar.
    #[test]
    fn a_snip_and_a_task_are_shown_where_they_are() {
        let lay = Rect::new(0.0, 0.0, 420.0, 140.0);
        let mut st = state(false);
        let mut demo = crate::demo::Demo::new(&st.settings, st.now, st.wall, st.local);
        demo.show_images();
        st.demo = Some(Box::new(demo));
        assert!(cue(&st, lay, Task::Found, 0.0).spot.is_none(), "en otra página, nada");
        st.page = PageKind::Clipboard;
        let at = |st: &AppState, task| cue(st, lay, task, 0.0).spot.expect("sin luz").0;
        let first = at(&st, Task::Found);
        assert_eq!(at(&st, Task::Tools), first, "sin elegir no hay botones");
        st.demo.as_mut().unwrap().choose_first();
        let (bar, other) = (at(&st, Task::Tools), at(&st, Task::Several));
        assert!(bar.center().y < first.y && bar.w > 60.0, "{bar:?}");
        assert!(other.x > first.right() - 6.0, "la de al lado: {other:?}");
        st.page = PageKind::Todo;
        assert!(cue(&st, lay, Task::Look, 0.0).spot.is_none(), "aún no se ha dibujado");
    }

    #[test]
    fn the_light_closes_on_its_place_and_goes_out_there() {
        let lay = Rect::new(0.0, 0.0, 420.0, 140.0);
        let mut s = StageUi::default();
        let to = Rect::new(390.0, 60.0, 30.0, 30.0);
        let first = place_spot(&mut s, lay, Some((to, 15.0)), 1.0, false).unwrap().0;
        assert!((first.w, first.h) == (lay.w, lay.h), "empieza en la página entera");
        assert_eq!(place_spot(&mut s, lay, Some((to, 15.0)), 1.0 + SPOT_S, false), Some((to, 15.0)));
        place_spot(&mut s, lay, None, 3.0, false);
        let late = place_spot(&mut s, lay, None, 3.0 + CLOSE_S / 2.0, false).unwrap().0;
        assert!(late.w < 15.0 && to.contains(late.center()), "{late:?}");
        assert!(place_spot(&mut s, lay, None, 4.0, false).is_none());
    }

    #[test]
    fn the_page_goes_back_to_its_place() {
        let mut s = StageUi::default();
        for i in 0..30 {
            follow(&mut s, (-20.0, 0.0), 1.0 + i as f64 / 60.0);
        }
        assert_eq!(s.nudge, (-20.0, 0.0));
        let mut was = -20.0;
        for i in 0..60 {
            follow(&mut s, (0.0, 0.0), 1.5 + i as f64 / 60.0);
            assert!(s.nudge.0 >= was && s.nudge.0 - was < 12.0);
            was = s.nudge.0;
        }
        assert_eq!(s.nudge, (0.0, 0.0));
    }
}
