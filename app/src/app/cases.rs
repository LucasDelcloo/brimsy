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
use notchi_core::i18n::{self, Lang};
use notchi_core::settings::{MascotMood, Settings, Style};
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
        all.push(HudKind::CapsLock(on));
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
                let answers = crate::acting::of_hud(&k, st.pomodoro.phase).is_some_and(|p| p.comes(&st.settings));
                let words = matches!(k, HudKind::CapsLock(_) | HudKind::Did(_));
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
            }
        }
    }
    wrong.done();
}
