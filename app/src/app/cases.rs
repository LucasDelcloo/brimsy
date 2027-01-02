//! El notch cerrado en todos sus estados a la vez, dibujado sin ventana. Cada
//! cosa por separado ya tiene sus tests; lo que se escapaba eran las mezclas:
//! escondido y con música, claro y con la taza, en francés y con un atajo.
//!
//! `tools/sheet.ps1` saca de aquí la hoja de imágenes que se mira antes de
//! cada versión.

use super::*;
use crate::gfx::Gfx;
use crate::pages::PageKind;
use crate::state::Did;
use notchi_core::agent::{Act, Notice, NoticeKind, Who};
use notchi_core::battery_life::{Capacity, Past};
use notchi_core::i18n::{self, Lang};
use notchi_core::panels::{Kind, Power, PowerMode};
use notchi_core::settings::{MascotMood, Settings, Style};
use notchi_core::stopclock::Choice;
use notchi_core::store::Store;
use notchi_core::visit::Moment;

/// Lo que mide el lienzo de un caso (dp): sobra a los lados y por debajo, para
/// ver lo que se sale.
const CANVAS: (f32, f32) = (700.0, 110.0);

/// Cómo es el notch cerrado.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Normal,
    Minimal,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plays {
    Nothing,
    Song,
    /// Sin artista ni carátula.
    Bare,
    Paused,
    Video,
}

/// Quién está en el notch.
#[derive(Clone, Copy, Debug, PartialEq)]
enum There {
    Nobody,
    /// La mascota viene por algo suyo.
    Visit(Moment),
    /// La de un ayudante de IA, sola.
    Helper,
    /// Una por ayudante.
    Crowd(u64),
    /// La que sale cuando no se usa el PC.
    Resting,
}

const SHAPES: [Shape; 3] = [Shape::Normal, Shape::Minimal, Shape::Hidden];
const PLAYS: [Plays; 5] = [Plays::Nothing, Plays::Song, Plays::Bare, Plays::Paused, Plays::Video];
const THERE: [There; 8] = [
    There::Nobody,
    There::Visit(Moment::Sip),
    There::Visit(Moment::Break),
    There::Helper,
    There::Crowd(1),
    There::Crowd(3),
    There::Crowd(5),
    There::Resting,
];
/// Los tres que cambian de tinta; el cristal usa la del ahumado.
const STYLES: [Style; 3] = [Style::Classic, Style::Smoke, Style::Light];

fn state(style: Style) -> AppState {
    let mut s = Settings {
        style,
        mascot: true,
        mascot_mood: MascotMood::Playful,
        ..Settings::default()
    };
    s.lift_on_hover = false;
    AppState::new(s, Store::default())
}

fn plays(st: &mut AppState, what: Plays) {
    let json = match what {
        Plays::Nothing => r#"{"media":null}"#,
        Plays::Song => r#"{"media":{"title":"Paper Lanterns","artist":"The Example Band","duration":214,"playing":true,"art":"square"}}"#,
        Plays::Bare => r#"{"media":{"title":"Paper Lanterns","duration":214,"playing":true}}"#,
        Plays::Paused => r#"{"media":{"title":"Paper Lanterns","artist":"The Example Band","duration":214,"art":"square"}}"#,
        Plays::Video => r#"{"media":{"title":"A film","duration":900,"playing":true,"video":true,"art":"wide"}}"#,
    };
    match crate::sim::parse(json) {
        Some(AppEvent::Media(m)) => st.media = m,
        other => panic!("{other:?}"),
    }
}

/// Pone a `who`, ya llegado.
fn comes(st: &mut AppState, who: There) {
    let since = clock::mono() - 1.2;
    match who {
        There::Nobody => {}
        There::Visit(m) => st.visits.act_out(m, since),
        There::Helper => {
            st.visits.who = Some(Who::of("codex").into());
            st.visits.act_out(Moment::Work(Act::Write), since);
        }
        There::Crowd(n) => {
            let doing: Vec<_> = (1..=n).map(|i| (i, Some(Who::of("claude").into()), Act::Write)).collect();
            st.crowd.follow(&doing, true, false, since);
        }
        There::Resting => st.mascot = Some(notchi_core::mascot::Mascot::new(since, 7, 60.0)),
    }
}

fn case(shape: Shape, style: Style, what: Plays, who: There) -> AppState {
    let mut st = state(style);
    st.settings.minimal = shape != Shape::Normal;
    st.settings.closed_hidden = shape == Shape::Hidden;
    plays(&mut st, what);
    comes(&mut st, who);
    st
}

/// Lo que se ve de un caso.
struct Shot {
    geom: Geom,
    /// Lo que se distingue del fondo del notch, dentro de él.
    seen: Vec<bool>,
    /// Lo dibujado fuera de él: el contorno lo cortaría.
    cut: usize,
    size: (usize, usize),
}

impl Shot {
    fn count(&self) -> usize {
        self.seen.iter().filter(|s| **s).count()
    }

    /// Lo que se distingue aquí y no en `other`, del mismo tamaño.
    fn beyond(&self, other: &Shot) -> usize {
        self.seen.iter().zip(&other.seen).filter(|(a, b)| **a && !**b).count()
    }

    /// Lo que queda libre hasta el lado más cercano.
    fn margin(&self) -> f32 {
        let w = self.size.0;
        let xs = || self.seen.iter().enumerate().filter(|(_, s)| **s).map(|(i, _)| (i % w) as f32);
        let (first, last) = (xs().fold(f32::MAX, f32::min), xs().fold(0.0, f32::max) + 1.0);
        let (from, to) = ((CANVAS.0 - self.geom.w) / 2.0, (CANVAS.0 + self.geom.w) / 2.0);
        (first - from).min(to - last)
    }

    /// Lo que se distingue a la derecha de `x`, desde el centro.
    fn right_of(&self, x: f32) -> usize {
        let from = (CANVAS.0 / 2.0 + x) as usize;
        let rows = self.seen.chunks(self.size.0);
        rows.map(|r| r[from..].iter().filter(|s| **s).count()).sum()
    }
}

struct Lab {
    gfx: Gfx,
}

impl Lab {
    fn new() -> Self {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(CANVAS.0 as i32, CANVAS.1 as i32).unwrap();
        Lab { gfx }
    }

    /// Dibuja `m` como lo haría la app, con el tamaño que pide.
    fn shoot(&mut self, st: &mut AppState, m: &Mode) -> Shot {
        self.gfx.set_look(*notchi_core::look::look_for(st.settings.style));
        let mut geom = geom_for_mode(m, st, false);
        // Un texto que mide más ensancha el notch en el frame siguiente.
        for _ in 0..3 {
            self.frame(st, m, geom);
            let next = geom_for_mode(m, st, false);
            if next == geom {
                break;
            }
            geom = next;
        }
        self.once(st, m, geom)
    }

    /// Un frame de `m` con el tamaño `geom`, y lo que se ve en él.
    fn once(&mut self, st: &mut AppState, m: &Mode, geom: Geom) -> Shot {
        self.frame(st, m, geom);
        let ground = notchi_core::look::look_for(st.settings.style).ground;
        let (w, h, px) = self.gfx.pixels();
        let (x0, x1) = ((CANVAS.0 - geom.w) / 2.0, (CANVAS.0 + geom.w) / 2.0);
        let ground = [ground.b, ground.g, ground.r].map(|v| v * 255.0);
        let mut shot = Shot {
            geom,
            seen: vec![false; w * h],
            cut: 0,
            size: (w, h),
        };
        for (i, p) in px.chunks_exact(4).enumerate() {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            // Sobre el fondo del notch: el color viene ya multiplicado.
            let a = p[3] as f32 / 255.0;
            let far = (0..3).map(|c| (p[c] as f32 - ground[c] * a).abs()).fold(0.0, f32::max);
            if x > x0 && x < x1 && y < geom.h {
                shot.seen[i] = far > 45.0;
            } else if p[3] > 40 && (x < x0 - 1.0 || x > x1 + 1.0 || y > geom.h + 1.0) {
                shot.cut += 1;
            }
        }
        shot
    }

    fn frame(&mut self, st: &mut AppState, m: &Mode, g: Geom) {
        let body = Rect::new((CANVAS.0 - g.w) / 2.0, 0.0, g.w, g.h);
        let all = RECT {
            left: 0,
            top: 0,
            right: CANVAS.0 as i32,
            bottom: CANVAS.1 as i32,
        };
        let mut c = self.gfx.begin(all).unwrap();
        draw_content(&mut c, &mut Input::default(), &mut Vec::new(), st, m, body, clock::mono());
        drop(c);
        self.gfx.end().unwrap();
    }
}

fn closed(st: &AppState) -> Mode {
    target_mode_for(false, false, PageKind::Music, false, st.media.is_some(), None, None, rests(st))
}

/// La página `p` con cosas en ella: las de la visita guiada.
fn page(p: PageKind, style: Style) -> AppState {
    let mut st = state(style);
    (st.now, st.wall, st.local) = (clock::mono(), clock::wall(), clock::local_now());
    st.page = p;
    st.demo = Some(Box::new(crate::demo::Demo::new(&st.settings, st.now, st.wall, st.local)));
    st
}

/// Las páginas con cosas, y las otras dos caras del Pomodoro.
fn pages() -> impl Iterator<Item = (String, AppState)> {
    let clocks = [Choice::Timer, Choice::Stopwatch].map(|c| {
        let mut st = page(PageKind::Pomodoro, Style::Classic);
        st.demo = None;
        st.clocks.chosen = c;
        (format!("{c:?}"), st)
    });
    let all = PageKind::ALL.into_iter().map(|p| (format!("{p:?}"), page(p, Style::Classic)));
    all.chain(clocks)
}

/// Lo que pide un frame, y lo que se puede pulsar en él.
struct Look {
    moves: bool,
    hits: Vec<Hit>,
    body: Rect,
}

impl Lab {
    /// Un frame de la página abierta de `st`, `after` segundos después.
    fn open(&mut self, st: &mut AppState, input: &mut Input, after: f64) -> Look {
        let m = Mode::Open(st.page);
        let now = st.now + after;
        let g = geom_for_mode(&m, st, false);
        let body = Rect::new(0.0, 0.0, g.w, g.h);
        let all = RECT {
            right: CANVAS.0 as i32,
            bottom: CANVAS.1 as i32,
            ..Default::default()
        };
        let mut hits = Vec::new();
        let mut c = self.gfx.begin(all).unwrap();
        let asked = crate::demo::stage(st, |st| draw_content(&mut c, input, &mut hits, st, &m, body, now));
        drop(c);
        self.gfx.end().unwrap();
        input.fades.end_frame();
        Look {
            moves: asked.1,
            hits,
            body,
        }
    }
}

/// Junta lo que falla, para verlo todo de una vez.
#[derive(Default)]
struct Wrong(Vec<String>);

impl Wrong {
    fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.0.push(what());
        }
    }

    fn done(self) {
        assert!(self.0.is_empty(), "{} mal:\n{}", self.0.len(), self.0.join("\n"));
    }
}

#[test]
fn whoever_is_there_can_be_seen_whatever_else_is_on() {
    let _en = i18n::scoped(Lang::En);
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for style in STYLES {
        for shape in SHAPES {
            for what in PLAYS {
                for who in THERE {
                    let name = || format!("{style:?} {shape:?} {what:?} {who:?}");
                    let mut st = case(shape, style, what, who);
                    let m = closed(&st);
                    let shot = lab.shoot(&mut st, &m);
                    wrong.check(shot.cut == 0, || format!("{}: se corta ({} px)", name(), shot.cut));
                    if who == There::Nobody {
                        let (h, some) = match shape {
                            Shape::Hidden => (0.0, false),
                            Shape::Minimal => (6.0, false),
                            Shape::Normal => (30.0, true),
                        };
                        wrong.check(shot.geom.h == h, || format!("{}: mide {}", name(), shot.geom.h));
                        wrong.check((shot.count() > 0) == some, || format!("{}: se ven {} px", name(), shot.count()));
                        continue;
                    }
                    // Lo mismo sin nadie: lo que hay de más es quien vino.
                    st.visits.clear();
                    st.crowd.clear();
                    st.mascot = None;
                    let empty = lab.once(&mut st, &m, shot.geom);
                    let more = shot.beyond(&empty);
                    wrong.check(shot.geom.h == 30.0, || format!("{}: mide {}", name(), shot.geom.h));
                    wrong.check(more > 80, || format!("{}: no se ve ({more} px)", name()));
                }
            }
        }
    }
    wrong.done();
}

/// Lo que un botón puede meterse en la zona de los puntos (dp): las filas del
/// Estante, de las tareas y del portapapeles acaban ahí. Con más, al ir a
/// pulsarlo sale la barra de iconos encima.
const OVER_DOTS: f32 = 5.0;

#[test]
fn no_page_puts_a_button_on_the_bar_of_icons() {
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for lang in Lang::ALL {
        let _l = i18n::scoped(lang);
        for (p, mut st) in pages() {
            let mut input = Input::default();
            lab.open(&mut st, &mut input, 0.0);
            let look = lab.open(&mut st, &mut input, 3.0);
            wrong.check(look.hits.len() > 2, || format!("{lang:?} {p}: sin nada que pulsar"));
            let bar = crate::pages::header::dots_hover_zone(look.body, PageKind::ALL.len());
            // Los puntos mismos son un botón.
            for h in look.hits.iter().filter(|h| h.id != crate::ui::wid("hdr.dots")) {
                let r = h.rect;
                let on = r.x < bar.right() && r.right() > bar.x && r.bottom() > bar.y + OVER_DOTS;
                wrong.check(!on, || format!("{lang:?} {p}: {r:?} llega a {bar:?}"));
            }
        }
    }
    wrong.done();
}

#[test]
fn an_open_page_comes_to_rest() {
    let _en = i18n::scoped(Lang::En);
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for calm in [false, true] {
        for (p, mut st) in pages() {
            let mut input = Input { calm, ..Input::default() };
            for i in 0..30 {
                lab.open(&mut st, &mut input, i as f64 * 0.2);
            }
            let look = lab.open(&mut st, &mut input, 8.0);
            wrong.check(!look.moves, || format!("{p}, calm {calm}: a los 8 s sigue pidiendo frames"));
        }
    }
    wrong.done();
}

#[test]
fn without_animations_things_are_in_their_place_at_once() {
    let _en = i18n::scoped(Lang::En);
    let mut lab = Lab::new();
    let mut moves = |p, calm, change: fn(&mut AppState)| {
        let (mut st, mut input) = (page(p, Style::Classic), Input::default());
        st.demo = None;
        for text in ["Paper boats", "Tea at four"] {
            st.clips.add(text, st.wall as i64);
        }
        input.calm = calm;
        // Los muelles avanzan como mucho 0,05 s por frame.
        for i in 0..40 {
            lab.open(&mut st, &mut input, i as f64 * 0.05);
        }
        assert!(!lab.open(&mut st, &mut input, 5.0).moves, "{p:?} sigue en marcha");
        change(&mut st);
        lab.open(&mut st, &mut input, 5.1).moves
    };
    let mut wrong = Wrong::default();
    let changes: [(&str, PageKind, fn(&mut AppState)); 2] = [
        ("el buscador", PageKind::Clipboard, |st| st.ui.clipboard.open_find()),
        ("el resalte de los relojes", PageKind::Pomodoro, |st| {
            st.clocks.chosen = Choice::Stopwatch
        }),
    ];
    for (name, p, change) in changes {
        wrong.check(moves(p, false, change), || format!("{name} no se desliza"));
        wrong.check(!moves(p, true, change), || format!("{name} se desliza sin animaciones"));
    }
    wrong.done();
}

/// La página que se va se pinta con otra entrada, vacía: las imágenes copiadas
/// no pueden volver a sus textos mientras salen.
#[test]
fn the_page_that_leaves_keeps_what_it_showed() {
    let _en = i18n::scoped(Lang::En);
    let mut lab = Lab::new();
    let (mut st, mut input) = (page(PageKind::Clipboard, Style::Classic), Input::default());
    st.settings.clip_images = true;
    st.ui.clipboard.images = true;
    for i in 0..40 {
        lab.open(&mut st, &mut input, i as f64 * 0.05);
    }
    assert!(!lab.open(&mut st, &mut Input::default(), 5.0).moves);
}

#[test]
fn what_the_mascot_brings_shows_on_a_light_notch_too() {
    let _en = i18n::scoped(Lang::En);
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for m in Moment::ALL {
        // A la derecha de la cara, donde va lo que trae.
        let mut beside = |style| {
            let mut st = case(Shape::Normal, style, Plays::Nothing, There::Visit(m));
            lab.shoot(&mut st, &Mode::Rest).right_of(24.0)
        };
        let (dark, light) = (beside(Style::Classic), beside(Style::Light));
        wrong.check(dark < 15 || light * 2 >= dark, || {
            format!("{m:?}: {dark} px en oscuro y {light} en claro")
        });
    }
    wrong.done();
}

fn huds() -> Vec<HudKind> {
    use notchi_core::microphone::State;
    use notchi_core::stopclock::Choice;
    let mut all = vec![
        HudKind::Volume { level: 40, muted: false },
        HudKind::Volume { level: 40, muted: true },
        HudKind::Brightness(100),
        HudKind::Language {
            short: "SPA".into(),
            layout: "Spanish".into(),
        },
        HudKind::Did(Did::Drank(1250, 2000)),
        HudKind::Did(Did::Mic(State::Missing)),
    ];
    for on in [true, false] {
        all.extend([HudKind::CapsLock(on), HudKind::NumLock(on), HudKind::Airplane(on)]);
        all.extend([Did::Dnd(on), Did::Timer(on), Did::Aside(on), Did::Clock(Choice::Stopwatch, on)].map(HudKind::Did));
        all.push(HudKind::Did(Did::Mic(if on { State::Live } else { State::Muted })));
    }
    all
}

#[test]
fn every_quick_notice_fits_and_keeps_its_mascot_in_every_language() {
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for lang in Lang::ALL {
        let _l = i18n::scoped(lang);
        for style in STYLES {
            for k in huds() {
                let m = Mode::Hud(k.clone());
                let mut st = state(style);
                let shot = lab.shoot(&mut st, &m);
                let name = || format!("{lang:?} {style:?} {k:?}");
                wrong.check(shot.cut == 0, || format!("{}: se corta ({} px)", name(), shot.cut));
                wrong.check(shot.count() > 60, || format!("{}: se ven {} px", name(), shot.count()));
                let free = shot.margin();
                wrong.check(free >= 5.0, || format!("{}: a {free} px del borde", name()));
                let answers = crate::acting::of_hud(&k, st.pomodoro.phase).is_some_and(|p| p.comes(&st.settings));
                let words = k.in_words();
                if answers && words {
                    st.settings.mascot = false;
                    let alone = lab.once(&mut st, &m, shot.geom);
                    let more = shot.beyond(&alone);
                    wrong.check(more > 80, || format!("{}: sin mascota ({more} px)", name()));
                }
            }
        }
    }
    wrong.done();
}

fn peeks() -> Vec<PeekKind> {
    use notchi_core::devices::DeviceKind;
    let told = |kind| {
        PeekKind::Agent(Notice {
            who: "Claude Code".into(),
            folder: "a-rather-long-project-folder".into(),
            kind,
            from: Who::of("claude"),
            window: 0,
            session: 1,
            detail: "All the tests pass and the new page is ready to look at".into(),
        })
    };
    let mut all = vec![
        PeekKind::Water,
        PeekKind::Move,
        PeekKind::PhaseOver,
        PeekKind::TimerOver,
        PeekKind::Tour,
        PeekKind::AskAutostart,
        PeekKind::AskLinks,
        PeekKind::Updated,
        PeekKind::Download {
            name: "A quarterly report with a very long name.pdf".into(),
            more: 2,
            kept: true,
        },
        PeekKind::Charger {
            charging: true,
            percent: Some(80),
        },
        PeekKind::Gear {
            name: "Headphones with a long name of its own".into(),
            kind: DeviceKind::Headset,
            battery: Some(70),
            bluetooth: true,
        },
        PeekKind::LowBattery {
            name: "Mouse".into(),
            kind: DeviceKind::Mouse,
            percent: 9,
        },
        told(NoticeKind::Done(Some(3700))),
        told(NoticeKind::Fail),
        told(NoticeKind::Wait),
        told(NoticeKind::NotFound),
    ];
    for online in [true, false] {
        all.push(PeekKind::Network {
            online,
            name: Some("Home".into()),
        });
    }
    for done in [true, false] {
        all.push(PeekKind::TaskTold {
            title: "Send the notes of the long Thursday meeting".into(),
            done,
        });
    }
    all
}

#[test]
fn no_notice_is_cut_off_in_any_language() {
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for lang in Lang::ALL {
        let _l = i18n::scoped(lang);
        for style in [Style::Classic, Style::Light] {
            for k in peeks() {
                let shot = lab.shoot(&mut state(style), &Mode::Peek(k.clone()));
                let name = || format!("{lang:?} {style:?} {k:?}");
                wrong.check(shot.cut == 0, || format!("{}: se corta ({} px)", name(), shot.cut));
                wrong.check(shot.count() > 200, || format!("{}: se ven {} px", name(), shot.count()));
                let free = shot.margin();
                wrong.check(free >= 5.0, || format!("{}: a {free} px del borde", name()));
            }
        }
    }
    wrong.done();
}

/// Lo que se puede haber acabado: cada fase, con la siguiente ya en marcha o
/// esperando, y el temporizador.
fn rang(style: Style) -> Vec<(String, AppState, Mode)> {
    use notchi_core::pomodoro::Phase;
    let mut all = Vec::new();
    for next in [Phase::Focus, Phase::ShortBreak, Phase::LongBreak] {
        for runs in [false, true] {
            let mut st = state(style);
            st.pomodoro.set_phase(next);
            if runs {
                st.pomodoro.start(st.wall);
            }
            all.push((
                format!("{next:?}{}", if runs { ", runs" } else { "" }),
                st,
                Mode::Peek(PeekKind::PhaseOver),
            ));
        }
    }
    all.push(("Timer".into(), state(style), Mode::Peek(PeekKind::TimerOver)));
    all
}

#[test]
fn what_a_timer_says_fits_in_every_language_with_and_without_the_mascot() {
    let (mut lab, mut wrong) = (Lab::new(), Wrong::default());
    for lang in Lang::ALL {
        let _l = i18n::scoped(lang);
        for (what, mut st, m) in rang(Style::Classic) {
            for mascot in [true, false] {
                st.settings.mascot = mascot;
                let shot = lab.shoot(&mut st, &m);
                let name = || format!("{lang:?} {what}, mascota {mascot}");
                wrong.check(shot.cut == 0, || format!("{}: se corta ({} px)", name(), shot.cut));
                wrong.check(shot.margin() >= 5.0, || format!("{}: a {} px del borde", name(), shot.margin()));
            }
        }
    }
    wrong.done();
}

/// Un caso de la hoja: con qué título, cómo está todo y qué se enseña.
type Cell = (String, Lang, AppState, Mode);

/// La hoja `name`: `cols` casos por fila, cada uno en su celda de `cell` dp.
fn sheet(name: &str, cols: usize, cell: (f32, f32), cells: Vec<Cell>) {
    const SCALE: f32 = 1.5;
    const LABEL: f32 = 18.0;
    let rows = cells.len().div_ceil(cols);
    let size = (cols as f32 * cell.0 * SCALE, rows as f32 * (cell.1 + LABEL) * SCALE);
    let mut gfx = Gfx::software(96.0 * SCALE, HWND::default()).unwrap();
    gfx.set_surface(size.0 as i32, size.1 as i32).unwrap();
    let all = RECT {
        left: 0,
        top: 0,
        right: size.0 as i32,
        bottom: size.1 as i32,
    };
    let mut cells = cells;
    for (_, _, st, m) in &mut cells {
        st.local = clock::local_now();
        (st.local.hour, st.local.minute) = (10, 24);
        // Lo que hace la mascota al contestar, a medias.
        if let Mode::Hud(k) = m {
            st.scene = crate::acting::of_hud(k, st.pomodoro.phase).map(|p| (p, clock::mono() - 1.2));
        }
    }
    // Dos veces: la primera mide los textos que ensanchan el notch.
    for _ in 0..2 {
        let mut c = gfx.begin(all).unwrap();
        for (i, (label, lang, st, m)) in cells.iter_mut().enumerate() {
            let _l = i18n::scoped(*lang);
            let at = Rect::new(
                (i % cols) as f32 * cell.0,
                (i / cols) as f32 * (cell.1 + LABEL),
                cell.0,
                cell.1 + LABEL,
            );
            c.swap_look(notchi_core::look::CLASSIC);
            c.fill_rrect(at, 0.0, Color::hex(0x20252C));
            let text = crate::gfx::TextStyle::new(10.5).color(Color::white(0.8));
            c.text(label, Rect::new(at.x + 8.0, at.y, at.w - 16.0, LABEL), &text);
            let desk = Rect::new(at.x + 2.0, at.y + LABEL, at.w - 4.0, cell.1 - 4.0);
            c.fill_rrect(desk, 0.0, Color::hex(0x7F93A8));
            c.swap_look(*notchi_core::look::look_for(st.settings.style));
            let g = geom_for_mode(m, st, false);
            let body = Rect::new((desk.center().x - g.w / 2.0).round(), desk.y, g.w, g.h);
            c.clip(body);
            // El fondo, con las esquinas de arriba fuera.
            c.fill_rrect(Rect::new(body.x, body.y - 40.0, body.w, body.h + 40.0), g.r, Color::black(1.0));
            let now = clock::mono();
            crate::demo::stage(st, |st| {
                draw_content(&mut c, &mut Input::default(), &mut Vec::new(), st, m, body, now)
            });
            c.unclip();
        }
        drop(c);
        gfx.end().unwrap();
    }
    let (w, h, px) = gfx.pixels();
    let dir = std::path::PathBuf::from(std::env::var("BRIMSY_SHEET").expect("la carpeta, en BRIMSY_SHEET"));
    let _com = crate::services::imaging::ComInit::new(windows::Win32::System::Com::COINIT_MULTITHREADED);
    unsafe { crate::services::clip_images::encode(&dir.join(name), w as u32, h as u32, &px) }.unwrap();
}

/// Lo mismo en todos los idiomas, y con el notch claro.
fn langs(label: String, m: Mode) -> impl Iterator<Item = Cell> {
    let dark = Lang::ALL.map(|l| (format!("{l:?} · {label}"), l, state(Style::Classic), m.clone()));
    let light = (format!("Light · {label}"), Lang::En, state(Style::Light), m.clone());
    dark.into_iter().chain([light])
}

/// Un portátil de dos años y medio.
fn worn_battery() -> Power {
    let first = notchi_core::datetime::Date::parse("2024-05-20").unwrap().days();
    let left = [100, 99, 98, 98, 96, 95, 95, 93, 91, 90, 90, 88, 87, 85, 84, 82];
    Power {
        mode: Some(PowerMode::Balanced),
        brightness: Some(70),
        limit: Some(true),
        saver: Some(30),
        capacity: Some(Capacity {
            design: 50000,
            full: 41000,
        }),
        past: Some(Past {
            points: left.iter().enumerate().map(|(i, p)| (first + i as i64 * 63, *p)).collect(),
            full_s: Some(6 * 3600),
            new_s: Some(7 * 3600 + 1200),
        }),
        ..Default::default()
    }
}

/// No comprueba nada: escribe las imágenes que `tools/sheet.ps1` enseña.
#[test]
#[ignore = "writes the pictures of tools/sheet.ps1"]
fn write_the_sheet() {
    let en = Lang::En;
    for style in STYLES {
        let mut cells = Vec::new();
        for who in THERE {
            let normal = PLAYS.map(|p| (Shape::Normal, p));
            for (shape, what) in normal
                .into_iter()
                .chain([(Shape::Hidden, Plays::Nothing), (Shape::Hidden, Plays::Song)])
            {
                let st = case(shape, style, what, who);
                let m = closed(&st);
                cells.push((format!("{shape:?} · {what:?} · {who:?}"), en, st, m));
            }
        }
        sheet(&format!("closed-{style:?}.png").to_lowercase(), 7, (380.0, 44.0), cells);
    }
    let brings = |m| {
        STYLES.map(|s| {
            (
                format!("{m:?} · {s:?}"),
                en,
                case(Shape::Normal, s, Plays::Nothing, There::Visit(m)),
                Mode::Rest,
            )
        })
    };
    sheet("visits.png", 6, (230.0, 44.0), Moment::ALL.into_iter().flat_map(brings).collect());

    let kind = |d: String| d.split([' ', '{']).next().unwrap_or_default().to_string();
    let quick = huds().into_iter().flat_map(|k| langs(format!("{k:?}"), Mode::Hud(k)));
    sheet("quick.png", 7, (350.0, 52.0), quick.collect());
    let told = peeks().into_iter().flat_map(|k| langs(kind(format!("{k:?}")), Mode::Peek(k)));
    sheet("notices.png", 7, (430.0, 76.0), told.collect());
    let over = Lang::ALL.into_iter().flat_map(|l| {
        let _l = i18n::scoped(l);
        rang(Style::Classic)
            .into_iter()
            .map(move |(what, st, m)| (format!("{l:?} · {what}"), l, st, m))
    });
    sheet("timers.png", 7, (430.0, 76.0), over.collect());

    // Con cosas dentro; sin nada, lo que dice cada una al estrenarla.
    let pages = |full: bool| {
        PageKind::ALL.into_iter().flat_map(move |p| {
            langs(format!("{p:?}"), Mode::Open(p)).map(move |(label, lang, mut st, m)| {
                if full {
                    let _l = i18n::scoped(lang);
                    st = page(p, st.settings.style);
                }
                st.page = p;
                (label, lang, st, m)
            })
        })
    };
    sheet("pages.png", 7, (460.0, 160.0), pages(true).collect());
    sheet("empty.png", 7, (460.0, 160.0), pages(false).collect());
}

/// Aparte: con todo en una sola función no cabría en la pila de la prueba.
#[test]
#[ignore = "writes the pictures of tools/sheet.ps1"]
fn write_the_sheet_of_panels() {
    let battery = [("controls", false), ("health", true)].into_iter().flat_map(|(name, open)| {
        langs(format!("Battery, {name}"), Mode::Panel(Kind::Battery)).map(move |(label, lang, mut st, m)| {
            st.panels.power = Some(worn_battery());
            (st.power.has_battery, st.power.percent) = (true, Some(64));
            st.ui.panels.health.open = open;
            (label, lang, st, m)
        })
    });
    sheet("panels.png", 7, (460.0, 330.0), battery.collect());
}
