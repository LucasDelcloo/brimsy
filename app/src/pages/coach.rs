//! La tira de la visita guiada bajo las páginas y los paneles de verdad: la
//! mascota, con qué se hace (los dedos, el ratón o las teclas, moviéndose), lo
//! que se pide ahora, un botón para saltarlo y una cruz para acabar. Lo que hay
//! encima se usa como siempre; aquí solo se cuenta.

use super::stage::{device_w, draw_device, Device, Way};
use super::tour::{guide, progress_line, quit, trigger_name};
use super::PageKind;
use crate::commands::{Command, TourCmd};
use crate::gfx::{TextStyle, Weight};
use crate::state::AppState;
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::panels::PullPick;
use notchi_core::step_aside::Trigger;
use notchi_core::tour::Task;
use notchi_core::{t, tf};

/// Lo que alarga el notch.
pub const H: f32 = 62.0;
/// El centro de la mascota y su tamaño, y dónde empieza lo demás.
const FACE: Point = Point::new(42.0, 27.0);
const FACE_GROW: f32 = 0.84;
const TEXT_X: f32 = 78.0;
/// Sin nada con qué hacerlo, el texto deja sitio a lo que hace la mascota.
const ALONE: f32 = 12.0;
/// Entre lo que se usa y el texto.
const DEVICE_GAP: f32 = 12.0;
/// El texto y los botones van centrados aquí; debajo queda la línea.
const MID: f32 = 27.0;
/// El título, y dos líneas como mucho.
const TITLE_H: f32 = 17.0;
const SUB_H: f32 = 32.0;
const GAP: f32 = 8.0;
/// La cruz, desde el borde derecho.
pub const QUIT_X: f32 = 30.0;
const BUTTON_H: f32 = 22.0;
/// Lo que se tarda de una frase a otra (s), y lo que suben (dp).
const TURN_S: f64 = 0.3;
const RISE: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Seguir, hecho o no: nadie tiene que probarlo.
    Next,
    /// Que lo haga la mascota, o seguir.
    ShowMe,
    Done,
    /// Que la fila se quede, o no; y que la tecla de Windows abra su Inicio.
    Keep,
    Key,
}

/// Lo que dice la tira.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub title: &'static str,
    pub sub: String,
    /// Con qué se hace.
    pub device: Option<Device>,
    pub button: Option<Button>,
    /// Las páginas vistas, de cuántas.
    pub count: Option<(u32, u32)>,
}

impl Line {
    fn new(title: &'static str, sub: impl Into<String>, button: Button) -> Self {
        Self {
            title,
            sub: sub.into(),
            device: None,
            button: Some(button),
            count: None,
        }
    }

    fn with(mut self, d: Device) -> Self {
        self.device = Some(d);
        self
    }

    /// Lo que se lee de una página.
    pub fn about(p: PageKind, count: (u32, u32)) -> Self {
        Self {
            count: Some(count),
            ..Self::new(p.title(), about(p), Button::Next)
        }
    }
}

/// Lo que la tira enseñaba: al irse aún se ve, y al cambiar se funden.
#[derive(Debug, Default)]
pub struct Shown {
    line: Option<Line>,
    old: Option<Line>,
    /// Desde cuándo se pide lo de ahora: el reloj de lo que se enseña.
    pub since: f64,
}

/// Para qué es una página, en una frase.
pub fn about(p: PageKind) -> &'static str {
    match p {
        PageKind::Music => t!(
            "Pause, salte y siga la letra desde aquí.",
            "Pause, skip and follow the lyrics from here."
        ),
        PageKind::Pomodoro => t!(
            "Concentración, temporizador y cronómetro, con aviso al acabar.",
            "Focus, timer and stopwatch. It tells you when time is up."
        ),
        PageKind::Water => t!(
            "Apunte lo que bebe y, si quiere, se lo recuerdo.",
            "Keep track of what you drink, with reminders if you like."
        ),
        PageKind::Shelf => t!(
            "Sus descargas pueden llegar aquí solas. O arrastre un archivo.",
            "Your downloads can land here by themselves. Or drag a file in."
        ),
        PageKind::Todo => t!(
            "Sus tareas, con fecha y aviso si quiere.",
            "Your tasks, with a date and a reminder if you like."
        ),
        PageKind::Devices => t!(
            "La batería de sus auriculares, ratón y mandos.",
            "The battery of your headphones, mouse and controllers."
        ),
        PageKind::Clipboard => t!(
            "Lo que ha copiado, para pegarlo otra vez.",
            "What you copied, ready to paste again."
        ),
        PageKind::Agents => t!(
            "Lo que hacen sus ayudantes de IA, y lo que gastan.",
            "What your AI helpers are doing, and what they use."
        ),
    }
}

/// Con qué se puede hacer en este PC.
#[derive(Clone, Copy, Debug)]
pub struct Ways {
    pub touchpad: bool,
    /// Deslizar hacia abajo abre un panel.
    pub pull: bool,
    /// El panel enseña la flecha que vuelve.
    pub arrow: bool,
    /// Con la fila, la tecla de Windows abre su Inicio.
    pub win_key: bool,
    /// La fila ya está puesta.
    pub row: bool,
}

impl Ways {
    pub fn of(st: &AppState) -> Self {
        let (s, touchpad) = (&st.settings, st.touchpad.present);
        Self {
            touchpad,
            pull: touchpad && s.pull_down != PullPick::Off,
            arrow: s.back_arrow.shows(touchpad),
            win_key: s.taskbar_win_key,
            row: s.taskbar_row,
        }
    }
}

/// Lo que se pide. `None` si el paso tiene página propia.
pub fn ask(task: Task, page: PageKind, w: Ways, aside: Option<Trigger>) -> Option<Line> {
    let next = |title, sub: &str| Line::new(title, sub, Button::Next);
    let mouse = Device::Mouse { visit: false };
    let visit = Device::Mouse { visit: true };
    let turn = t!("Pase de página", "Turn the page");
    let sideways = t!("Deslice dos dedos a un lado.", "Swipe sideways with two fingers.");
    let taskbar = t!("Su barra de tareas", "Your taskbar, up here");
    let beside = t!("El panel siguiente", "On to the next panel");
    let back = t!("Y de vuelta", "And back again");
    let keep = t!("¿Se queda la fila?", "Keep this row?");
    Some(match task {
        Task::Turn if w.touchpad => next(turn, sideways).with(Device::Pad(Way::Side)),
        Task::Turn => next(turn, t!("Pulse la flecha, o gire la rueda.", "Click the arrow, or scroll.")).with(mouse),
        Task::Look => Line::about(page, (0, 0)),
        Task::Jump => next(
            t!("Directo a una página", "Straight to a page"),
            t!(
                "Señale los puntos: se abren en iconos. Pulse el que brilla.",
                "Point at the dots: they open into icons. Click the lit one."
            ),
        )
        .with(visit),
        Task::Snap => Line::new(
            t!("Haga un recorte", "Take a snip"),
            t!("O mire cómo lo hago yo.", "Or watch me do it."),
            Button::ShowMe,
        )
        .with(Device::Chord),
        Task::Found => Line::new(
            t!("¡Aquí está! Púlselo", "Here it is! Click it"),
            t!("Un clic y ya está copiado.", "One click and it's copied."),
            Button::Next,
        )
        .with(mouse),
        Task::Tools => Line::new(
            t!("Y ahora, esto de arriba", "Now look up here"),
            t!("Copie su texto, ábralo o quítelo.", "Copy its text, open it or remove it."),
            Button::Next,
        )
        .with(mouse),
        Task::Several => next(
            t!("¿Varios a la vez?", "Several at once?"),
            t!("Mantenga Ctrl y pulse otro.", "Hold Ctrl and click another."),
        )
        .with(Device::CtrlClick),
        Task::Open if w.pull => {
            next(taskbar, t!("Deslice dos dedos hacia abajo.", "Swipe down with two fingers.")).with(Device::Pad(Way::Down))
        }
        Task::Open => next(taskbar, t!("Pulse el icono que brilla.", "Click the lit icon.")).with(mouse),
        Task::Beside if w.touchpad => next(beside, sideways).with(Device::Pad(Way::Side)),
        Task::Beside => next(beside, t!("Pulse la flecha del lado.", "Click the arrow at the side.")).with(mouse),
        Task::Close if w.touchpad => {
            next(back, t!("Deslice dos dedos hacia arriba.", "Swipe up with two fingers.")).with(Device::Pad(Way::Up))
        }
        Task::Close if w.arrow => next(back, t!("Pulse la flecha de abajo.", "Click the arrow below.")).with(mouse),
        Task::Close => next(back, t!("Pulse su icono otra vez.", "Click its icon again.")).with(mouse),
        Task::Keep if w.row => Line::new(
            t!("¿Y la tecla de Windows?", "The Windows key too?"),
            t!("Puede abrir el Inicio del notch.", "It can open Start in the notch."),
            Button::Key,
        ),
        Task::Keep if w.win_key => Line::new(
            keep,
            t!("La tecla de Windows abrirá su Inicio.", "The Windows key will open its Start."),
            Button::Keep,
        ),
        Task::Keep => Line::new(
            keep,
            t!("Enseguida le enseño dónde se cambia.", "I'll show you where to change it later."),
            Button::Keep,
        ),
        Task::Aside => {
            let key = aside.and_then(trigger_name).unwrap_or_default();
            let line = Line::new(
                t!("¿Tapo algo?", "Am I in the way?"),
                tf!("Mantenga {} y suelte: vuelvo solo.", "Hold {} and let go: I come right back.", key),
                Button::Next,
            );
            match aside {
                Some(Trigger::Back) => line.with(Device::Side(0)),
                Some(Trigger::Forward) => line.with(Device::Side(1)),
                _ => line.with(Device::Key(key)),
            }
        }
        Task::Settings => next(
            t!("Ahora, los ajustes", "Now the settings"),
            t!("Señale los puntos y pulse el engranaje.", "Point at the dots and click the gear."),
        )
        .with(visit),
        Task::Done => Line::new(
            t!("¡Eso es todo!", "That's it!"),
            t!(
                "Esta visita está en Configuración\u{a0}> Acerca de.",
                "This tour is in Settings\u{a0}> About."
            ),
            Button::Done,
        ),
        Task::Choose => return None,
    })
}

/// En la página de Tareas hay una por marcar.
pub fn tick() -> Line {
    Line::new(
        PageKind::Todo.title(),
        t!("Pulse el círculo que brilla: ¡hecha!", "Click the lit circle: done!"),
        Button::Next,
    )
    .with(Device::Mouse { visit: false })
}

pub fn nice() -> Line {
    Line {
        title: t!("¡Bien!", "Nice!"),
        sub: String::new(),
        device: Some(Device::Tick),
        button: None,
        count: None,
    }
}

fn title_style() -> TextStyle {
    TextStyle::new(13.0).weight(Weight::Semibold)
}

fn sub_style() -> TextStyle {
    TextStyle::new(11.5).wrap().top()
}

fn quiet_style() -> TextStyle {
    TextStyle::new(11.5).weight(Weight::Semibold).center()
}

fn count_text((n, all): (u32, u32)) -> String {
    tf!("{} de {}", "{} of {}", n, all)
}

/// Lo que ocupa cada botón, de derecha a izquierda, con su texto.
fn buttons(ui: &mut Ui, b: Button) -> Vec<(&'static str, f32)> {
    let quiet = |ui: &mut Ui, s: &'static str| (s, ui.c.measure(s, &quiet_style(), 200.0).0.ceil() + 12.0);
    match b {
        Button::Next => vec![quiet(ui, t!("Siguiente", "Next"))],
        Button::ShowMe => vec![quiet(ui, t!("Siguiente", "Next")), quiet(ui, t!("Enséñeme", "Show me"))],
        Button::Done => vec![quiet(ui, t!("Hecho", "Done"))],
        Button::Keep | Button::Key => {
            let keep = if b == Button::Key {
                t!("Sí", "Yes")
            } else {
                t!("Dejarla", "Keep")
            };
            vec![quiet(ui, t!("Ahora no", "Not now")), (keep, ui.pill_width(keep, false, true))]
        }
    }
}

/// El sitio del texto en una tira de `w` de ancho.
fn text_w(ui: &mut Ui, w: f32, line: &Line) -> f32 {
    let taken: f32 = line.button.map_or(0.0, |b| {
        let each = buttons(ui, b).into_iter().map(|b| b.1 + 2.0);
        if b == Button::ShowMe {
            each.fold(0.0, f32::max)
        } else {
            each.sum()
        }
    });
    let count = line.count.map_or(0.0, |c| ui.c.measure(&count_text(c), &count_style(), 100.0).0);
    w - text_x(ui, line) - QUIT_X - 12.0 - taken.max(count) - GAP
}

fn text_x(ui: &mut Ui, line: &Line) -> f32 {
    TEXT_X + line.device.as_ref().map_or(ALONE, |d| device_w(ui, d) + DEVICE_GAP)
}

fn count_style() -> TextStyle {
    TextStyle::new(10.5).color(palette::TEXT_FAINT).tabular().center()
}

/// Pone lo que toca decir. Antes que nada: su reloj lleva también lo que se
/// enseña sobre la página.
pub fn tell(st: &mut AppState, now: f64) {
    let line = st.ui.tour.line(st);
    let s = &mut st.ui.tour.shown;
    if line.is_none() || s.line == line {
        return;
    }
    // La frase nueva entra desde abajo; un número que cambia, no.
    let words = |l: &Option<Line>| l.as_ref().map(|l| (l.title, l.sub.clone()));
    if words(&s.line) != words(&line) {
        s.old = s.line.take();
        s.since = now;
    }
    s.line = line;
}

/// Dibuja la tira en `r`, con lo último que se puso.
pub fn draw(ui: &mut Ui, st: &mut AppState, r: Rect) {
    let Some(line) = st.ui.tour.shown.line.clone() else { return };
    let k = if ui.input.calm {
        1.0
    } else {
        ((ui.now - st.ui.tour.shown.since) / TURN_S).clamp(0.0, 1.0) as f32
    };
    // Primero se va la de antes: juntas no se leería ninguna.
    let gone = (k / 0.4).min(1.0);
    let left = (1.0 - ((k - 0.4) / 0.6).max(0.0)).powi(3);
    if st.ui.tour.strip.moves {
        ui.request_anim();
    }
    if k < 1.0 {
        ui.request_anim();
    } else {
        st.ui.tour.shown.old = None;
    }
    guide(ui, st, Point::new(r.x + FACE.x, r.y + FACE.y), FACE_GROW, r);
    let old = st.ui.tour.shown.old.clone();
    let t = ui.now - st.ui.tour.shown.since;
    for (line, alpha, dy) in old
        .iter()
        .map(|l| (l, 1.0 - gone, -RISE * gone * gone))
        .chain([(&line, 1.0 - left, RISE * left)])
    {
        let outer = ui.c.alpha();
        ui.c.set_alpha(outer * alpha);
        if let Some(d) = &line.device {
            // Con la foto en marcha ya no hay nada que pulsar.
            let t = if st.ui.tour.photo.is_some() { 0.0 } else { t.max(0.0) };
            draw_device(ui, d, Point::new(r.x + TEXT_X, r.y + MID + dy), t);
        }
        let (x, w) = (r.x + text_x(ui, line), text_w(ui, r.w, line));
        let snap = ui.c.set_text_snap(k >= 1.0);
        let (sub_h, sub) = if line.sub.is_empty() {
            (0.0, None)
        } else {
            let h = ui.c.measure(&line.sub, &sub_style(), w).1;
            (h.min(SUB_H), Some(&line.sub))
        };
        let top = r.y + MID - (TITLE_H + sub_h) / 2.0 + dy;
        ui.c.text(line.title, Rect::new(x, top, w, TITLE_H), &title_style());
        if let Some(sub) = sub {
            let at = Rect::new(x, top + TITLE_H, w, SUB_H);
            ui.c.text(sub, at, &sub_style().color(palette::TEXT_DIM));
        }
        ui.c.set_text_snap(snap);
        ui.c.set_alpha(outer);
    }
    if quit(ui, Point::new(r.right() - QUIT_X, r.y + MID)) {
        st.cmd(Command::Tour(TourCmd::End));
    }
    if let Some(b) = line.button {
        draw_buttons(ui, st, r, b, line.count);
    }
    progress_line(ui, st, Point::new(r.center().x, r.bottom() - 7.0));
}

fn draw_buttons(ui: &mut Ui, st: &mut AppState, r: Rect, b: Button, count: Option<(u32, u32)>) {
    let mut right = r.right() - QUIT_X - 12.0;
    let y = r.y + MID - if count.is_some() { 7.0 } else { 0.0 };
    let all = buttons(ui, b);
    if let Some(c) = count {
        let at = Rect::new(right - all[0].1 - 10.0, y + 9.0, all[0].1 + 20.0, 14.0);
        ui.c.text(&count_text(c), at, &count_style());
    }
    // Junto a las teclas no caben dos: van una sobre otra, y Siguiente abajo.
    let stacked = b == Button::ShowMe;
    let widest = all.iter().fold(0.0, |w: f32, b| w.max(b.1));
    for (i, (label, w)) in all.into_iter().enumerate() {
        let at = if stacked {
            let dy = if i == 0 { BUTTON_H / 2.0 } else { -BUTTON_H / 2.0 };
            Rect::new(right - (widest + w) / 2.0, y + dy - BUTTON_H / 2.0, w, BUTTON_H)
        } else {
            Rect::new(right - w, y - BUTTON_H / 2.0, w, BUTTON_H)
        };
        if !stacked {
            right = at.x - 2.0;
        }
        let (id, cmd) = match (b, i) {
            (Button::Next, _) | (Button::ShowMe, 0) => ("coach.go", TourCmd::Turn(true)),
            (Button::ShowMe, _) => ("coach.show", TourCmd::Snap),
            (Button::Done, _) => ("coach.go", TourCmd::End),
            (Button::Keep | Button::Key, 0) => ("coach.drop", TourCmd::Keep(false)),
            (Button::Keep | Button::Key, _) => ("coach.keep", TourCmd::Keep(true)),
        };
        let asks = matches!(b, Button::Keep | Button::Key);
        let clicked = if asks && i == 1 {
            ui.pill(wid(id), at, label, None, PillStyle::Primary(palette::BLUE)).clicked
        } else {
            let rest = if asks { palette::TEXT_DIM } else { palette::BLUE };
            ui.tile(wid(id), at, BUTTON_H / 2.0, Color::white(0.0), |ui, lit| {
                ui.c.text(label, at, &quiet_style().color(Color::lerp(rest, palette::TEXT, lit)));
            })
            .clicked
        };
        // Con la foto en marcha, sigue sola al acabar.
        if clicked && st.ui.tour.photo.is_none() {
            // Con páginas por ver, Siguiente es la página siguiente.
            let page = st.ui.tour.next_unseen(st.page, &st.settings.pages).filter(|_| b == Button::Next);
            st.cmd(page.map_or(Command::Tour(cmd), Command::SetPage));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tour::tests::with_ui;
    use notchi_core::i18n::{scoped, Lang};
    use notchi_core::settings::NotchWidth;

    const TASKS: [Task; 15] = [
        Task::Turn,
        Task::Look,
        Task::Jump,
        Task::Snap,
        Task::Found,
        Task::Tools,
        Task::Several,
        Task::Open,
        Task::Beside,
        Task::Close,
        Task::Keep,
        Task::Aside,
        Task::Choose,
        Task::Settings,
        Task::Done,
    ];

    fn ways() -> impl Iterator<Item = Ways> {
        (0..32).map(|b| Ways {
            touchpad: b & 1 > 0,
            pull: b & 1 > 0 && b & 2 > 0,
            arrow: b & 4 > 0,
            win_key: b & 8 > 0,
            row: b & 16 > 0,
        })
    }

    #[test]
    fn every_sentence_fits_beside_its_buttons() {
        with_ui(|ui| {
            for l in Lang::ALL {
                let _l = scoped(l);
                let mut lines = vec![nice()];
                for w in ways() {
                    for task in TASKS {
                        lines.extend(ask(task, PageKind::Music, w, Some(Trigger::Shift)));
                    }
                }
                for k in Trigger::ALL.into_iter().filter(|k| trigger_name(*k).is_some()) {
                    lines.extend(ask(Task::Aside, PageKind::Music, ways().next().unwrap(), Some(k)));
                }
                for p in PageKind::ALL {
                    lines.push(Line::about(p, (8, 8)));
                }
                lines.push(Line {
                    count: Some((8, 8)),
                    ..tick()
                });
                lines.dedup();
                let mut long = Vec::new();
                for w in [NotchWidth::Normal, NotchWidth::Wide, NotchWidth::ExtraWide].map(|w| w.dp()) {
                    for line in &lines {
                        let room = text_w(ui, w, line);
                        let title = ui.c.measure(line.title, &title_style(), 1000.0).0;
                        let sub = ui.c.measure(&line.sub, &sub_style(), room).1;
                        if title > room || sub > SUB_H {
                            long.push(format!("{w} ({room:.0}, {title:.0}, {sub:.0}): {} / {}", line.title, line.sub));
                        }
                    }
                }
                long.dedup();
                assert!(long.is_empty(), "{l:?}: {long:#?}");
            }
        });
    }

    #[test]
    fn only_a_choice_has_its_own_page() {
        for w in ways() {
            for task in TASKS {
                assert_eq!(ask(task, PageKind::Music, w, None).is_none(), task == Task::Choose);
            }
        }
    }
}
