//! La visita guiada (`notchi_core::tour`): el saludo en un aviso y, con el
//! notch abierto, una página por cada cosa que se elige, con la mascota de
//! guía. Las flechas y los botones se quedan quietos; lo que se desliza es el
//! paso. Lo que se practica va sobre las páginas de verdad, con la tira de
//! `coach`.

use super::coach::{self, Line, Ways, QUIT_X};
use super::header::{arrow, arrow_rects, LOW_S};
use super::stage::{Device, StageUi, Way};
use super::{PageKind, PAGE_H, PAGE_W};
use crate::commands::{Command, TourCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::draw_look;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use notchi_core::acting::Play;
use notchi_core::agent::Act;
use notchi_core::agent_hooks::{Helper, Links};
use notchi_core::fade::Glide;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{hops, Pose, Wear, MORPH_S};
use notchi_core::settings::{MascotKind, PageToggles, Settings};
use notchi_core::snapshot::Scene;
use notchi_core::step_aside::Trigger;
use notchi_core::tour::{faces, Chosen, Step, Task, Tour, View, Won, FACES};
use notchi_core::tour_show as show;
use notchi_core::visit::{Moment, Visit};
use notchi_core::wave::Wave;
use notchi_core::{t, tf};

/// El aviso del saludo: sus dos botones dicen lo que hacen, y ocupan más que
/// un No y un Sí.
pub const HELLO_W: f32 = 416.0;
/// El centro de la cara y dónde empieza el texto: en el saludo, como en los
/// avisos con mascota.
const HELLO_FACE: Point = Point::new(42.0, 31.0);
const HELLO_X: f32 = 80.0;
const HELLO_RIGHT: f32 = 14.0;
/// Lo que ocupa la cara a su tamaño, y lo que crece la del guía.
const ROOM: (f32, f32) = (60.0, 30.0);
const GUIDE: Point = Point::new(65.0, 56.0);
const GUIDE_GROW: f32 = 1.12;
/// La columna del texto (dp desde la página de 420).
const TEXT_X: f32 = 122.0;
const TEXT_W: f32 = 270.0;
const TITLE_Y: f32 = 13.0;
const SAY_Y: f32 = 34.0;
/// Dos líneas: más taparían lo que se elige debajo.
const SAY_H: f32 = 34.0;
/// Lo que se elige en cada paso.
const PICK_Y: f32 = 73.0;
const PILL_H: f32 = 22.0;
const PILL_GAP: f32 = 8.0;
/// Los botones de abajo, y la línea de lo que falta: lo mismo que en la tira.
const FOOT_Y: f32 = 107.0;
const LINE_Y: f32 = 133.0;
const LINE: (f32, f32) = (72.0, 3.0);
/// La cruz que acaba la visita.
const QUIT: f32 = 20.0;
/// Lo que se ve el "¡Bien!" (s), y lo que se deja para leer la última
/// página antes de seguir solo.
const NICE_S: f64 = 1.1;
const READ_S: f64 = 3.5;
const TILE: (f32, f32) = (48.0, 32.0);
const TILE_GAP: f32 = 7.0;
/// Los ayudantes, en dos columnas; cada fila de más alarga la página.
const HELPER_ROW: f32 = 26.0;
const HELPER_GAP: f32 = 14.0;
const SWITCH: (f32, f32) = (30.0, 18.0);
const FPS: f64 = 60.0;
/// Lo que descansa la mascota antes de repetir lo de cada página, y con qué
/// calma se espera.
const REST_S: f64 = 1.6;
const REST_FPS: f64 = 10.0;

/// Si la visita está en marcha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Over,
    On,
    /// Se pidió otra cosa (una página con su tecla, soltar un archivo): deja
    /// sitio hasta que el notch se cierre.
    Aside,
    /// Sigue en la ventana de ajustes, con su guía.
    InSettings,
}

/// Dónde está la tira (y, ancho): sigue a lo que tiene encima, que cambia de
/// tamaño de un panel a otro.
#[derive(Debug, Default)]
pub struct Strip {
    glides: [Glide; 2],
    to: (f32, f32),
    /// Aún se mueve.
    pub moves: bool,
}

impl Strip {
    pub fn start_over(&mut self) {
        *self = Self::default();
    }

    /// Hacia `to`; sin él (ya se va), hacia donde iba.
    pub fn toward(&mut self, to: Option<(f32, f32)>, secs: f64, now: f64) -> (f32, f32) {
        self.to = to.unwrap_or(self.to);
        let (y, a) = self.glides[0].toward(self.to.0, secs, now);
        let (w, b) = self.glides[1].toward(self.to.1, secs, now);
        self.moves = a || b;
        (y, w)
    }
}

/// Lo que se ve tras conseguir algo, antes de pedir lo siguiente. Lo que se
/// haga mientras tanto ya cuenta.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Nice,
    /// La última página, con cuántas eran.
    Page(PageKind, u32),
}

/// Lo que hace la mascota que guía.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bit {
    Moment(Moment),
    Play(Play),
}

impl Bit {
    fn secs(self) -> f64 {
        match self {
            Bit::Moment(m) => m.secs(),
            Bit::Play(p) => p.secs(),
        }
    }

    /// Lo que va con cada página.
    fn of(page: PageKind) -> Self {
        match page {
            PageKind::Music => Bit::Moment(Moment::Music),
            PageKind::Pomodoro => Bit::Moment(Moment::Work(Act::Think)),
            PageKind::Water => Bit::Moment(Moment::Sip),
            PageKind::Shelf => Bit::Play(Play::Catch),
            PageKind::Todo => Bit::Moment(Moment::Proud),
            PageKind::Devices => Bit::Play(Play::Listen),
            PageKind::Clipboard => Bit::Moment(Moment::Work(Act::Read)),
            PageKind::Agents => Bit::Moment(Moment::Work(Act::Run)),
        }
    }
}

/// El recorte que la mascota fotografía sobre la página: el de ejemplo, o uno
/// que se acaba de hacer. Sin nombre, aún se está guardando.
#[derive(Clone, Debug, Default)]
pub struct Photo {
    pub at: f64,
    pub name: String,
    pub size: (u32, u32),
    pub hash: u64,
    /// Cuándo llegó su miniatura.
    pub ready: Option<f64>,
    /// Ya está en su tarjeta.
    pub landed: bool,
}

impl Photo {
    pub fn path(&self) -> String {
        crate::services::clip_images::path_of(&self.name).to_string_lossy().into_owned()
    }

    pub fn scene(&self, now: f64, alone: bool) -> Scene {
        notchi_core::snapshot::scene((now - self.at).max(0.0), self.ready.map(|r| (r - self.at).max(0.0)), alone)
    }
}

#[derive(Debug, Default)]
pub struct TourUi {
    /// Se queda al acabar: el último paso aún se ve mientras sale.
    tour: Option<Tour>,
    pub phase: Phase,
    /// Los ayudantes de este PC, y cuáles se ven encendidos.
    found: Links,
    on: Links,
    /// Solo pruebas: los que se fingen, en vez de los de este PC.
    pub made_up: Option<Links>,
    faces: [MascotKind; FACES],
    /// El último que se encendió, si hay que aprobarlo también allí.
    approve: Option<Helper>,
    /// Lo que hace el guía y desde cuándo.
    act: Option<(Bit, f64)>,
    /// Desde cuándo se está quitando los auriculares.
    unplugged: Option<f64>,
    /// El recorte que se está fotografiando, y si ya se fue a su página.
    pub photo: Option<Photo>,
    pub at_images: bool,
    /// Lo que se enseña sobre la página.
    pub stage: StageUi,
    /// Cuándo salió el saludo.
    pub greeted: f64,
    arrows: [Wave; 2],
    hold: Option<(Hold, f64)>,
    /// Lo que dice la tira, y su altura, que sigue a la de lo de encima.
    pub shown: coach::Shown,
    pub strip: Strip,
    /// Hasta dónde llega la línea de lo andado.
    done: Glide,
}

impl TourUi {
    pub fn start(&mut self, tour: Tour, found: Links, s: &Settings, now: f64) {
        *self = Self {
            tour: Some(tour),
            phase: Phase::On,
            found,
            on: s.agent_links,
            made_up: self.made_up,
            faces: faces(s.mascot_kind),
            greeted: self.greeted,
            ..Self::default()
        };
        self.arrive(now);
    }

    /// El paso en el que va, si no ha acabado.
    pub fn step(&self) -> Option<Step> {
        self.tour.filter(|_| self.phase != Phase::Over).map(|t| t.step())
    }

    fn going(&self) -> Option<&Tour> {
        self.tour.as_ref().filter(|_| self.phase == Phase::On)
    }

    /// Lo que se elige en una página propia, si toca.
    pub fn choice(&self) -> Option<Step> {
        self.going().map(|t| t.step()).filter(|s| s.is_choice() && self.hold.is_none())
    }

    /// Toca la tira: algo que se practica, o lo que se acaba de conseguir.
    pub fn coaching(&self) -> bool {
        self.going().is_some_and(|t| self.hold.is_some() || !t.step().is_choice())
    }

    /// Lo que se pide ahora mismo; nada mientras se celebra lo de antes.
    pub fn asked(&self) -> Option<Task> {
        self.going()
            .filter(|_| self.hold.is_none())
            .map(|t| t.task())
            .filter(|t| *t != Task::Choose)
    }

    /// Las páginas llevan los datos de ejemplo.
    pub fn staged(&self) -> bool {
        self.going().is_some_and(|t| t.step().is_staged())
    }

    /// Lo que la página se deja llevar por los dedos del ejemplo.
    pub fn nudge(&self) -> (f32, f32) {
        if self.coaching() {
            self.stage.nudge
        } else {
            (0.0, 0.0)
        }
    }

    /// La página que falta por ver, siguiendo el orden desde `page`: Siguiente
    /// las enseña todas, sin que haga falta deslizar.
    pub fn next_unseen(&self, page: PageKind, on: &PageToggles) -> Option<PageKind> {
        let t = self
            .going()
            .filter(|t| matches!(t.task(), Task::Turn | Task::Look) && self.hold.is_none())?;
        let mut p = page;
        for _ in PageKind::ALL {
            p = p.next_on(on);
            if !t.has_seen(p.index() as u8) {
                return Some(p);
            }
        }
        None
    }

    /// Algo que se hizo en el ejemplo: la mascota lo acompaña.
    pub fn react(&mut self, m: Moment, now: f64) {
        self.acts(Bit::Moment(m), now);
    }

    fn acts(&mut self, bit: Bit, now: f64) {
        let had = self.act.is_some_and(|(b, _)| b == Bit::Play(Play::Listen));
        if had && bit != Bit::Play(Play::Listen) {
            self.unplugged = Some(now);
        }
        self.act = Some((bit, now));
    }

    /// El recorte ya está en su sitio.
    pub fn snapped(&mut self, now: f64) -> bool {
        self.photo = None;
        let done = self.tour.as_mut().filter(|_| self.phase == Phase::On).is_some_and(|t| t.snapped());
        if done {
            self.react(Moment::Proud, now);
        }
        done
    }

    /// Lo que se eligió entre los recortes.
    pub fn chose(&mut self, c: Chosen, now: f64) -> Option<Won> {
        let won = self.tour.as_mut().filter(|_| self.phase == Phase::On)?.chose(c)?;
        self.cheer(won, PageKind::Clipboard, 0, now);
        Some(won)
    }

    /// La fila se ve de prueba.
    pub fn lends_row(&self) -> bool {
        self.phase != Phase::Over && self.tour.is_some_and(|t| t.lends_row())
    }

    /// Con el Estante abierto, Mayús elige varios archivos; aquí se está
    /// pidiendo que aparte el notch.
    pub fn teaches_aside(&self) -> bool {
        self.going().is_some_and(|t| t.step() == Step::Aside)
    }

    /// Seguir, hecho o sin hacer, o volver a la elección anterior; devuelve el
    /// que deja, si se movió. Con la última página a la vista, seguir es
    /// haberla leído.
    pub fn turn(&mut self, forward: bool, now: f64) -> Option<Step> {
        if self.phase != Phase::On {
            return None;
        }
        if self.hold.take().is_some() {
            self.arrive_at_choice(now);
            return None;
        }
        // La foto a medias era de lo que se deja.
        self.photo = None;
        let tour = self.tour.as_mut()?;
        if forward && tour.next_part() {
            self.arrive(now);
            return None;
        }
        let left = if forward { tour.go_on() } else { tour.back() }?;
        self.arrive(now);
        Some(left)
    }

    /// Lo que enseña el notch: puede que con eso ya esté hecho.
    pub fn see(&mut self, v: View, page: PageKind, now: f64) -> Option<Won> {
        let won = self.tour.as_mut().filter(|_| self.phase == Phase::On)?.see(v)?;
        self.cheer(won, page, v.pages.count_ones(), now);
        Some(won)
    }

    /// Se pulsó el icono de una página, en la cabecera.
    pub fn jumped(&mut self, now: f64) {
        if let Some(won) = self.tour.as_mut().filter(|_| self.phase == Phase::On).and_then(|t| t.jumped()) {
            self.cheer(won, PageKind::Music, 0, now);
        }
    }

    /// El notch se aparta o vuelve. Vuelve cerrado: no hay nada que celebrar.
    pub fn stepped_aside(&mut self, away: bool, now: f64) {
        if let Some(t) = self.tour.as_mut().filter(|_| self.phase == Phase::On) {
            if t.stepped_aside(away).is_some() {
                self.arrive(now);
            }
        }
    }

    pub fn cheer(&mut self, won: Won, page: PageKind, pages: u32, now: f64) {
        let bit = match won {
            Won::Page => Bit::of(page),
            Won::LastPage => {
                self.hold = Some((Hold::Page(page, pages), now + READ_S));
                Bit::of(page)
            }
            Won::Task => {
                self.hold = Some((Hold::Nice, now + NICE_S));
                Bit::Moment(Moment::Proud)
            }
        };
        self.acts(bit, now);
    }

    /// Cuándo pasa a lo siguiente, si está esperando.
    pub fn due(&self) -> Option<f64> {
        self.hold.map(|(_, until)| until)
    }

    /// Ya se vio lo conseguido: a lo siguiente. Dice si cambió.
    pub fn settle(&mut self, now: f64) -> bool {
        if self.hold.is_none_or(|(_, until)| now < until) {
            return false;
        }
        self.hold = None;
        self.arrive_at_choice(now);
        true
    }

    /// Entra su página: la mascota mira qué hay.
    fn arrive_at_choice(&mut self, now: f64) {
        if self.choice().is_some() {
            self.arrive(now);
        }
    }

    /// Lo que dice la tira ahora. `None`: lo de antes.
    pub fn line(&self, st: &AppState) -> Option<Line> {
        match self.hold {
            Some((Hold::Nice, _)) => return Some(coach::nice()),
            Some((Hold::Page(p, n), _)) => {
                return Some(Line::about(p, (n, n)));
            }
            None => {}
        }
        let t = self.going()?;
        let mut line = coach::ask(t.task(), st.page, Ways::of(st), aside_trigger(&st.settings))?;
        if t.task() == Task::Look {
            if st.page == PageKind::Todo && st.demo.as_ref().is_some_and(|d| d.tick_at().is_some()) {
                line = coach::tick();
            }
            line.count = Some(t.count(super::bits(&st.settings.pages)));
        }
        if self.photo.is_some() {
            line.button = None;
        }
        Some(line)
    }

    fn arrive(&mut self, now: f64) {
        let moment = match self.tour.map(|t| t.step()) {
            Some(Step::Helpers) => Moment::Work(Act::Web),
            Some(Step::Done) => Moment::Proud,
            Some(Step::Face) => Moment::Petted,
            _ => Moment::Curious,
        };
        self.acts(Bit::Moment(moment), now);
    }

    /// Le gusta que la elijan.
    pub fn picked(&mut self, now: f64) {
        self.acts(Bit::Moment(Moment::Petted), now);
    }

    /// Se pulsó el interruptor de un ayudante.
    pub fn show_link(&mut self, h: Helper, on: bool) {
        self.link_is(h, on);
        if on && approval(h).is_some() {
            self.approve = Some(h);
        }
    }

    /// Cómo quedó de verdad, según su archivo. No pide aprobarlo: puede que
    /// ya lo estuviera de antes.
    pub fn link_is(&mut self, h: Helper, on: bool) {
        *self.on.at(h) = on;
        if !on && self.approve == Some(h) {
            self.approve = None;
        }
    }

    fn helpers(&self) -> Vec<Helper> {
        Helper::ALL.into_iter().filter(|h| self.found.get(*h)).collect()
    }

    /// Lo que se alarga la página en un paso.
    pub fn extra(&self, step: Step) -> f32 {
        match step {
            Step::Helpers => helpers_extra(self.helpers().len()),
            _ => 0.0,
        }
    }

    /// Lo que se alarga ahora.
    pub fn extra_now(&self) -> f32 {
        self.choice().map_or(0.0, |s| self.extra(s))
    }
}

fn helpers_extra(n: usize) -> f32 {
    n.div_ceil(2).saturating_sub(1) as f32 * HELPER_ROW
}

/// Estos no lanzan un hook nuevo hasta que se aprueba allí.
fn approval(h: Helper) -> Option<&'static str> {
    match h {
        Helper::Codex => Some(t!(
            "Apruébelo una vez en Codex, con /hooks",
            "Approve it once in Codex, with /hooks"
        )),
        Helper::Hermes => Some(t!(
            "Abra Hermes una vez en un terminal y acéptelo",
            "Open Hermes once in a terminal and accept it"
        )),
        _ => None,
    }
}

/// Lo que se mantiene pulsado para apartar el notch.
pub fn aside_trigger(s: &Settings) -> Option<Trigger> {
    [s.aside.first, s.aside.second].into_iter().find(|k| *k != Trigger::Off)
}

pub fn trigger_name(k: Trigger) -> Option<&'static str> {
    match k {
        Trigger::Off => None,
        Trigger::Shift => Some(t!("Mayús", "Shift")),
        Trigger::Ctrl => Some("Ctrl"),
        Trigger::Alt => Some("Alt"),
        Trigger::Back => Some(t!("Ratón: atrás", "Mouse back")),
        Trigger::Forward => Some(t!("Ratón: adelante", "Mouse forward")),
    }
}

/// El título de una elección y lo que dice la mascota.
fn words(step: Step, approve: Option<Helper>) -> (&'static str, &'static str) {
    match step {
        Step::Face => (
            t!("Elija su mascota", "Choose your mascot"),
            t!(
                "Le enseña qué pasa en su PC. En Configuración hay más, con colores y nombre.",
                "It shows you what your PC is up to. Settings has more of them, with colors and a name."
            ),
        ),
        Step::Helpers => (
            t!("Sus ayudantes de IA", "Your AI helpers"),
            match approve.and_then(approval) {
                Some(how) => how,
                None => t!(
                    "Encienda los que quiera: el notch le avisa cuando acaban o le necesitan.",
                    "Switch on the ones you want: the notch tells you when they are done or need you."
                ),
            },
        ),
        _ => (
            t!("¿Iniciar con Windows?", "Start with Windows?"),
            t!(
                "Así el notch ya está ahí al iniciar sesión. Se cambia en Configuración.",
                "Then the notch is there as soon as you sign in. You can change it in Settings."
            ),
        ),
    }
}

/// El saludo: título y lo que propone.
fn greeting(s: &Settings) -> (String, &'static str) {
    let title = if s.mascot {
        let name = s.mascot_name.trim();
        let name = if name.is_empty() {
            crate::settings_window::kind_name(s.mascot_kind)
        } else {
            name
        };
        tf!("Hola, soy {}", "Hi, I'm {}", name)
    } else {
        t!("Esto es Brimsy", "This is Brimsy").to_string()
    };
    (title, t!("¿Damos una vuelta?", "A quick look around?"))
}

fn show_me() -> &'static str {
    t!("Enséñemelo", "Show me around")
}

fn skip() -> &'static str {
    t!("Saltar", "Skip")
}

fn title_style() -> TextStyle {
    TextStyle::new(14.5).weight(Weight::Semibold)
}

fn say_style() -> TextStyle {
    TextStyle::new(12.0).color(palette::TEXT_DIM).wrap().top()
}

/// El saludo, sobre un cuerpo de `HELLO_W`×60.
pub fn draw_hello(ui: &mut Ui, st: &mut AppState, body: Rect) {
    // En cualquier otro sitio del aviso también se empieza: quien pulsa el
    // notch quiere saber qué es.
    let anywhere = crate::activities::whole_click(ui, body);
    let face = Point::new(body.x + HELLO_FACE.x, body.y + HELLO_FACE.y);
    if st.settings.mascot {
        let t = (ui.now - st.ui.tour.greeted) as f32;
        let (bob, stretch) = if ui.input.calm { (0.0, 0.0) } else { hops(t, 0.45, 4.0, 2) };
        if !ui.input.calm && t < 1.4 {
            ui.request_live_fps(FPS);
        }
        let pose = Pose {
            bob,
            stretch,
            ..Pose::happy()
        };
        let s = &st.settings;
        draw_look(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose, s.mascot_kind, s.mascot_tint);
    } else {
        ui.c.icon(Icon::Sparkle, Rect::from_center(face, 22.0, 22.0), palette::TEXT);
    }
    let cy = body.y + 30.0;
    let mut right = body.right() - HELLO_RIGHT;
    let mut pill = |ui: &mut Ui, id: &str, label: &str, style: PillStyle| {
        let w = ui.pill_width(label, false, true);
        right -= w;
        let r = Rect::new(right, cy - PILL_H / 2.0, w, PILL_H);
        right -= PILL_GAP;
        ui.pill(wid(id), r, label, None, style).clicked
    };
    let yes = pill(ui, "tour.yes", show_me(), PillStyle::Primary(palette::BLUE));
    let no = pill(ui, "tour.no", skip(), PillStyle::Neutral);
    let (title, sub) = greeting(&st.settings);
    let line = |y: f32, h: f32| Rect::new(body.x + HELLO_X, body.y + y, (right - body.x - HELLO_X).max(0.0), h);
    ui.c.text(&title, line(14.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.c.text(sub, line(32.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    if no {
        st.cmd(Command::Tour(TourCmd::End));
    } else if yes || anywhere {
        st.cmd(Command::Tour(TourCmd::Begin));
    }
}

/// Un paso entero, con lo que se queda quieto encima.
pub fn draw_open(ui: &mut Ui, st: &mut AppState, body: Rect, step: Step) {
    draw_step(ui, st, body, step);
    draw_frame(ui, st, body);
}

/// La página de 420, centrada en un notch más ancho.
fn page(body: Rect) -> Rect {
    Rect::new(body.center().x - PAGE_W / 2.0, body.y, PAGE_W, body.h)
}

/// Lo que se desliza: el guía, lo que dice y lo que se elige.
pub fn draw_step(ui: &mut Ui, st: &mut AppState, body: Rect, step: Step) {
    let body = page(body);
    guide(ui, st, Point::new(body.x + GUIDE.x, body.y + GUIDE.y), GUIDE_GROW, body);
    let (title, say) = words(step, st.ui.tour.approve);
    let x = body.x + TEXT_X;
    ui.c.text(title, Rect::new(x, body.y + TITLE_Y, TEXT_W, 20.0), &title_style());
    ui.c.text(say, Rect::new(x, body.y + SAY_Y, TEXT_W, SAY_H), &say_style());
    let at = Point::new(x, body.y + PICK_Y);
    match step {
        Step::Face => pick_face(ui, st, at),
        Step::Helpers => pick_helpers(ui, st, at),
        Step::Startup => {
            let yes = pick(ui, at, "tour.startup", t!("Sí", "Yes"), PillStyle::Primary(palette::BLUE));
            let at = Point::new(yes.1 + PILL_GAP, at.y);
            let no = pick(ui, at, "tour.startup_no", t!("Ahora no", "Not now"), PillStyle::Neutral);
            if yes.0 || no.0 {
                st.cmd(Command::Tour(TourCmd::Startup(yes.0)));
            }
        }
        _ => {}
    }
}

/// Un botón en `at`: si se pulsó, y dónde acaba.
fn pick(ui: &mut Ui, at: Point, id: &str, label: &str, style: PillStyle) -> (bool, f32) {
    let w = ui.pill_width(label, false, true);
    let r = Rect::new(at.x, at.y + 4.0, w, PILL_H);
    (ui.pill(wid(id), r, label, None, style).clicked, r.right())
}

/// La mascota, que hace lo suyo al llegar y luego se queda quieta.
/// `body`: donde está, que recorta lo que le cae encima.
pub(super) fn guide(ui: &mut Ui, st: &AppState, c: Point, grow: f32, body: Rect) {
    let s = &st.settings;
    if !s.mascot {
        return ui
            .c
            .icon(Icon::Sparkle, Rect::from_center(c, 30.0 * grow, 30.0 * grow), palette::TEXT);
    }
    let (bit, t0) = st.ui.tour.act.unwrap_or((Bit::Moment(Moment::Curious), f64::NEG_INFINITY));
    let listens = bit == Bit::Play(Play::Listen);
    let mut rest = match bit {
        Bit::Moment(Moment::Proud | Moment::Petted) => Pose::happy(),
        _ => Pose::awake(),
    };
    // En Dispositivos se los queda puestos mientras se lee la página.
    if listens {
        rest.wear = Some((Wear::Headphones, 1.0));
    }
    let first = t0;
    // Leyendo una página, repite lo suyo de vez en cuando.
    let again = st.ui.tour.coaching() && st.ui.tour.asked() == Some(Task::Look) && t0.is_finite();
    let t0 = if again && !ui.input.calm {
        show::again(t0, bit.secs() + REST_S, ui.now)
    } else {
        t0
    };
    let end = t0 + bit.secs();
    let mut thing = None;
    let mut pose = if ui.input.calm || ui.now >= end + MORPH_S {
        if again && !ui.input.calm {
            ui.request_live_fps(REST_FPS);
        }
        rest
    } else {
        ui.request_live_fps(FPS);
        let at = ui.now.min(end);
        let pose = match bit {
            // Mira hacia lo que cuenta, a su derecha.
            Bit::Moment(m) => Visit::new(m, t0, true).pose(at, (0.8, 0.2)),
            Bit::Play(p) => {
                thing = p.thing(at - t0).map(|x| (p, x));
                p.pose(at - t0)
            }
        };
        pose.toward(rest, ((ui.now - end) / MORPH_S) as f32)
    };
    if listens && t0 > first {
        pose.wear = rest.wear;
    }
    // Al pasar de página se los quita, no desaparecen.
    if let Some(off) = st.ui.tour.unplugged.filter(|_| pose.wear.is_none() && !ui.input.calm) {
        let on = 1.0 - ((ui.now - off) / MORPH_S) as f32;
        if on > 0.0 {
            ui.request_live_fps(FPS);
            pose.wear = Some((Wear::Headphones, on.min(1.0)));
        }
    }
    follow_along(ui, st, &mut pose);
    let outer = ui.c.save_transform();
    ui.c.scale_about(c, grow);
    draw_look(ui, Rect::from_center(c, ROOM.0, ROOM.1), pose, s.mascot_kind, s.mascot_tint);
    if let Some((play, thing)) = thing {
        // A esa escala, lo mismo que se ve de `body`.
        let at = |y: f32| c.y + (y - c.y) / grow;
        let room = Rect::new(c.x - ROOM.0, at(body.y), 2.0 * ROOM.0, body.h / grow);
        ui.c.clip(room);
        crate::acting::draw_parcel(ui, room, c, &pose, play, thing);
        ui.c.unclip();
    }
    ui.c.restore_transform(outer);
}

/// Sigue lo que se enseña a su lado: los dedos con los ojos, la tecla
/// agachándose; y se va mientras hace la foto sobre la página.
fn follow_along(ui: &Ui, st: &AppState, pose: &mut Pose) {
    let t = &st.ui.tour;
    if !t.coaching() || ui.input.calm {
        return;
    }
    if let Some(photo) = &t.photo {
        pose.hidden = 1.0 - photo.scene(ui.now, false).pose.hidden;
        return;
    }
    let Some(task) = t.asked() else { return };
    let since = (ui.now - t.shown.since).max(0.0);
    match coach::ask(task, st.page, Ways::of(st), aside_trigger(&st.settings)).and_then(|l| l.device) {
        Some(Device::Pad(way)) => {
            let s = show::swipe(since);
            let k = s.alpha;
            let (x, y) = match way {
                Way::Side => (1.0 - 1.3 * s.at, 0.1),
                Way::Down => (0.8, -0.8 + 1.6 * s.at),
                Way::Up => (0.8, 0.8 - 1.6 * s.at),
            };
            pose.look += (x - pose.look) * k;
            pose.look_y += (y - pose.look_y) * k;
        }
        Some(Device::Mouse { visit }) => {
            // Arriba, a lo que señala el puntero, y un guiño con el clic.
            let (k, down) = if visit {
                let v = show::visit(since);
                (v.alpha, v.down)
            } else {
                let c = show::click(since);
                (c.alpha, c.down)
            };
            pose.look += (0.9 - pose.look) * k;
            pose.look_y += (-0.7 - pose.look_y) * k;
            pose.wink = pose.wink.max(down);
        }
        Some(Device::Key(_) | Device::Side(_)) => pose.hidden = pose.hidden.max(show::hold(since).1),
        Some(Device::Chord) => {
            let (_, k) = show::marquee(since);
            pose.look += (0.9 - pose.look) * k;
            pose.look_y += (-0.7 - pose.look_y) * k;
        }
        _ => {}
    }
}

fn pick_face(ui: &mut Ui, st: &mut AppState, at: Point) {
    let (now, tint) = (st.settings.mascot_kind, st.settings.mascot_tint);
    for (i, kind) in st.ui.tour.faces.into_iter().enumerate() {
        let r = Rect::new(at.x + i as f32 * (TILE.0 + TILE_GAP), at.y, TILE.0, TILE.1);
        let chosen = ui.ease(wid_n("tour.face.on", i as u64), 0.0, if kind == now { 1.0 } else { 0.0 }, 0.16);
        let tile = ui.tile(wid_n("tour.face", i as u64), r, 10.0, palette::SURFACE, |ui, hover| {
            let pose = Pose::awake().toward(Pose::happy(), hover.max(chosen));
            let outer = ui.c.save_transform();
            ui.c.scale_about(r.center(), 0.78);
            draw_look(ui, Rect::from_center(r.center(), ROOM.0, ROOM.1), pose, kind, tint);
            ui.c.restore_transform(outer);
        });
        if chosen > 0.0 {
            ui.c.stroke_rrect(r, 10.0, palette::BLUE.mul_alpha(chosen), 1.5);
        }
        if tile.clicked && kind != now {
            st.cmd(Command::Tour(TourCmd::Face(kind)));
        }
    }
}

fn pick_helpers(ui: &mut Ui, st: &mut AppState, at: Point) {
    let w = (TEXT_W - HELPER_GAP) / 2.0;
    let name = TextStyle::new(12.0).weight(Weight::Medium);
    for (i, h) in st.ui.tour.helpers().into_iter().enumerate() {
        let x = at.x + (i % 2) as f32 * (w + HELPER_GAP);
        let y = at.y + (i / 2) as f32 * HELPER_ROW;
        let on = st.ui.tour.on.get(h);
        ui.c.text(h.name(), Rect::new(x, y, w - SWITCH.0 - 6.0, HELPER_ROW), &name);
        let r = Rect::new(x + w - SWITCH.0, y + (HELPER_ROW - SWITCH.1) / 2.0, SWITCH.0, SWITCH.1);
        if ui.switch(wid_n("tour.helper", h as u64), r, on, palette::BLUE) {
            st.cmd(Command::Tour(TourCmd::Link(h, !on)));
        }
    }
}

/// La cruz que acaba la visita, en `c`.
pub(super) fn quit(ui: &mut Ui, c: Point) -> bool {
    let (id, r) = (wid("tour.quit"), Rect::from_center(c, QUIT, QUIT));
    let clicked = ui.icon_button(id, r, Icon::Close, palette::TEXT_FAINT, 8.0).clicked;
    crate::tips::tip(ui, id, r, || t!("Acabar la visita", "Stop the tour").into());
    clicked
}

/// Lo andado, como una raya corta centrada en `c`.
pub(super) fn progress_line(ui: &mut Ui, st: &mut AppState, c: Point) {
    let Some(tour) = st.ui.tour.tour else { return };
    let r = Rect::from_center(c, LINE.0, LINE.1);
    ui.c.fill_rrect(r, LINE.1 / 2.0, Color::white(0.14));
    // Nunca menos que un punto.
    let to = tour.progress(super::bits(&st.settings.pages));
    let secs = if ui.input.calm { 0.0 } else { LOW_S };
    let (k, moving) = st.ui.tour.done.toward(to, secs, ui.now);
    if moving {
        ui.request_anim();
    }
    ui.c.fill_rrect(
        Rect::new(r.x, r.y, LINE.1 + (LINE.0 - LINE.1) * k, LINE.1),
        LINE.1 / 2.0,
        palette::BLUE,
    );
}

/// Lo que se queda quieto: flechas, lo andado, Siguiente y la cruz.
pub fn draw_frame(ui: &mut Ui, st: &mut AppState, whole: Rect) {
    let Some(tour) = st.ui.tour.tour else { return };
    let extra = st.ui.tour.extra(tour.step());
    let [left, right] = arrow_rects(Rect::new(whole.x, whole.y, whole.w, PAGE_H));
    let waves = &mut st.ui.tour.arrows;
    let mut turn = None;
    if tour.before().is_some() && arrow(ui, "tour.prev", left, left.center(), Icon::ChevronLeft, &mut waves[0]) {
        turn = Some(false);
    }
    if arrow(ui, "tour.next", right, right.center(), Icon::ChevronRight, &mut waves[1]) {
        turn = Some(true);
    }
    // Siguen al borde de abajo, como los puntos de las páginas.
    let low = ui.ease(wid("tour.low"), 0.0, extra, LOW_S);
    let whole = whole.offset(0.0, low);
    progress_line(ui, st, Point::new(whole.center().x, whole.y + LINE_Y));
    let y = whole.y + FOOT_Y;
    if quit(ui, Point::new(whole.right() - QUIT_X, y + PILL_H / 2.0)) {
        st.cmd(Command::Tour(TourCmd::End));
    }
    // En la pregunta, seguir es contestarla.
    if tour.step() != Step::Startup {
        let label = t!("Siguiente", "Next");
        let w = ui.pill_width(label, false, true);
        let r = Rect::new(whole.right() - QUIT_X - QUIT / 2.0 - PILL_GAP - w, y, w, PILL_H);
        if ui.pill(wid("tour.go"), r, label, None, PillStyle::Primary(palette::BLUE)).clicked {
            turn = Some(true);
        }
    }
    if let Some(forward) = turn {
        st.cmd(Command::Tour(TourCmd::Turn(forward)));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::Input;
    use notchi_core::i18n::{scoped, Lang};
    use notchi_core::tour::Has;
    use windows::Win32::Foundation::{HWND, RECT};

    /// Mide con las letras de verdad, sin ventana.
    pub(crate) fn with_ui(f: impl FnOnce(&mut Ui)) {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(600, 240).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let (mut input, mut hits) = (Input::default(), Vec::new());
        f(&mut Ui::new(&mut canvas, &mut input, &mut hits, 1.0));
    }

    fn in_every_language(ui: &mut Ui, f: impl Fn(&mut Ui, Lang)) {
        for l in Lang::ALL {
            let _l = scoped(l);
            f(ui, l);
        }
    }

    #[test]
    fn every_sentence_fits_in_its_two_lines() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let mut long = Vec::new();
                let mut check = |step: Step, approve: Option<Helper>| {
                    let (title, say) = words(step, approve);
                    let (w, _) = ui.c.measure(title, &title_style(), 1000.0);
                    let (_, h) = ui.c.measure(say, &say_style(), TEXT_W);
                    if w > TEXT_W || h > SAY_H {
                        long.push(format!("{title}: {say}"));
                    }
                };
                for step in Step::ALL.into_iter().filter(|s| s.is_choice()) {
                    check(step, None);
                }
                for h in Helper::ALL {
                    check(Step::Helpers, Some(h));
                }
                assert!(long.is_empty(), "{l:?}: {long:#?}");
            });
        });
    }

    #[test]
    fn the_buttons_leave_room_for_each_other_and_the_line() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let room = PAGE_W / 2.0 - LINE.0 / 2.0 - QUIT_X - QUIT / 2.0 - PILL_GAP;
                let w = ui.pill_width(t!("Siguiente", "Next"), false, true);
                assert!(w <= room, "{l:?}: {w} > {room}");
                let two = ui.pill_width(t!("Sí", "Yes"), false, true) + ui.pill_width(t!("Ahora no", "Not now"), false, true);
                assert!(two + PILL_GAP <= TEXT_W, "{l:?}: {two}");
            });
            let room = (TEXT_W - HELPER_GAP) / 2.0 - SWITCH.0 - 6.0;
            for h in Helper::ALL {
                let w = ui.c.measure(h.name(), &TextStyle::new(12.0).weight(Weight::Medium), 1000.0).0;
                assert!(w <= room, "{}: {w} > {room}", h.name());
            }
        });
    }

    #[test]
    fn the_greeting_fits_beside_its_buttons() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let buttons = ui.pill_width(show_me(), false, true) + ui.pill_width(skip(), false, true);
                let room = HELLO_W - HELLO_X - HELLO_RIGHT - buttons - 2.0 * PILL_GAP;
                for (mascot, mascot_kind) in MascotKind::ALL.map(|k| (true, k)).into_iter().chain([(false, MascotKind::Bolitas)]) {
                    let s = Settings {
                        mascot,
                        mascot_kind,
                        ..Settings::default()
                    };
                    let (title, sub) = greeting(&s);
                    let w = ui.c.measure(&title, &TextStyle::new(13.0).weight(Weight::Semibold), 1000.0).0;
                    assert!(w <= room, "{l:?} {title}: {w} > {room}");
                    let w = ui.c.measure(sub, &TextStyle::new(11.5), 1000.0).0;
                    assert!(w <= room, "{l:?} {sub}: {w} > {room}");
                }
            });
        });
    }

    #[test]
    fn only_a_long_list_of_helpers_makes_the_page_taller() {
        assert_eq!([0, 1, 2].map(helpers_extra), [0.0; 3]);
        assert_eq!(helpers_extra(3), HELPER_ROW);
        assert_eq!(helpers_extra(Helper::ALL.len()), 4.0 * HELPER_ROW);
        // La última fila acaba antes de los botones.
        assert!(PICK_Y + HELPER_ROW <= FOOT_Y);
    }

    #[test]
    fn it_leaves_when_told_and_stays_put_meanwhile() {
        let mut t = TourUi::default();
        assert_eq!(t.step(), None);
        let has = notchi_core::tour::Has::default();
        t.start(Tour::begin(has), Links::default(), &Settings::default(), 0.0);
        assert_eq!(t.step(), Some(Step::Row));
        t.phase = Phase::Aside;
        assert_eq!(t.turn(true, 1.0), None, "apartada no se mueve");
        assert_eq!(t.step(), Some(Step::Row));
        t.phase = Phase::On;
        assert_eq!(t.turn(true, 1.0), Some(Step::Row));
        t.phase = Phase::Over;
        assert_eq!(t.step(), None);
        assert_eq!(t.extra_now(), 0.0);
    }

    fn at(step: Step, has: Has) -> TourUi {
        let mut t = TourUi::default();
        t.start(Tour::begin_at(has, step), Links::default(), &Settings::default(), 0.0);
        t
    }

    const ALL: Has = Has {
        pages: true,
        snip: true,
        aside: true,
        mascot: true,
        helpers: true,
        startup: true,
    };

    #[test]
    fn what_was_done_is_said_before_the_next_thing() {
        let mut t = at(Step::Startup, ALL);
        assert_eq!((t.choice(), t.coaching()), (Some(Step::Startup), false));
        t.turn(true, 1.0);
        assert_eq!((t.choice(), t.coaching()), (None, true), "el engranaje, en la tira");

        let mut t = at(Step::Jump, ALL);
        t.jumped(1.0);
        assert_eq!(t.step(), Some(Step::Snip), "ya cuenta");
        assert!(t.asked().is_none() && t.due().is_some());
        // Aún se lee.
        assert!(!t.settle(1.5));
        assert!(t.settle(3.0) && t.due().is_none());
        assert_eq!(t.asked(), Some(Task::Snap));

        // Antes de una elección, la tira se queda lo que dura.
        let has = Has { aside: false, ..ALL };
        let mut t = at(Step::Row, has);
        t.cheer(Won::Task, PageKind::Music, 0, 1.0);
        t.tour.as_mut().unwrap().go_on();
        assert_eq!((t.step(), t.choice(), t.coaching()), (Some(Step::Face), None, true));
        t.settle(3.0);
        assert_eq!((t.choice(), t.coaching()), (Some(Step::Face), false));
    }

    #[test]
    fn next_after_the_last_page_does_not_skip_what_follows() {
        let mut t = at(Step::Pages, ALL);
        let v = |page| View {
            page,
            pages: 0b11,
            panel: None,
            row: false,
            key: false,
        };
        for p in [0, 1, 0] {
            t.see(v(p), PageKind::Music, 1.0);
        }
        assert_eq!(t.step(), Some(Step::Jump));
        // Solo era haberla leído.
        assert_eq!(t.turn(true, 1.2), None);
        assert_eq!((t.step(), t.due()), (Some(Step::Jump), None));
        assert_eq!(t.turn(true, 1.3), Some(Step::Jump));
    }

    #[test]
    fn next_goes_round_the_pages_still_to_see() {
        let on = Settings::default().pages;
        let all = super::super::enabled_pages(&on);
        let mut t = at(Step::Pages, ALL);
        let bits = super::super::bits(&on);
        let v = |p: PageKind| View {
            page: p.index() as u8,
            pages: bits,
            panel: None,
            row: false,
            key: false,
        };
        assert_eq!(
            t.next_unseen(all[0], &on),
            Some(all[1]),
            "desde el principio, sin pasar ninguna a mano"
        );
        t.see(v(all[0]), all[0], 1.0);
        t.see(v(all[1]), all[1], 1.0);
        assert_eq!(t.next_unseen(all[1], &on), Some(all[2]));
        assert_eq!(t.next_unseen(all[0], &on), Some(all[2]), "salta las vistas");
        for p in &all[2..] {
            t.see(v(*p), *p, 1.0);
        }
        // La primera, al dar la vuelta.
        assert_eq!(t.next_unseen(*all.last().unwrap(), &on), Some(all[0]));
        t.see(v(all[0]), all[0], 1.0);
        assert_eq!(t.next_unseen(all[0], &on), None);
    }

    #[test]
    fn the_row_on_trial_is_only_drawn() {
        use notchi_core::settings::needs;
        use notchi_core::taskbar_row::effects;
        let off = Settings {
            taskbar_row: false,
            ..Settings::default()
        };
        let mut st = AppState::new(off, notchi_core::store::Store::default());
        let before = (
            serde_json::to_string(&st.settings).unwrap(),
            effects(&st.settings),
            needs(&st.settings),
        );
        assert!(!st.row_shown());
        for end in [Phase::Over, Phase::On] {
            st.ui.tour = at(Step::Row, ALL);
            assert!(st.row_shown());
            let now = (
                serde_json::to_string(&st.settings).unwrap(),
                effects(&st.settings),
                needs(&st.settings),
            );
            assert!(now == before, "ni un ajuste, ni un servicio, ni la tecla");
            // Acabar la visita, o saltar el paso.
            st.ui.tour.phase = end;
            st.ui.tour.turn(true, 1.0);
            assert!(!st.row_shown());
        }
        st.ui.tour = at(Step::Row, ALL);
        st.ui.tour.phase = Phase::Aside;
        assert!(st.row_shown(), "sigue en su paso");
        // Al arrancar otra vez no hay visita en marcha.
        assert!(!AppState::new(st.settings.clone(), notchi_core::store::Store::default()).row_shown());
    }

    #[test]
    fn a_helper_that_needs_approval_says_so_until_it_is_off() {
        let mut t = TourUi::default();
        t.show_link(Helper::Claude, true);
        assert_eq!(t.approve, None);
        t.link_is(Helper::Codex, true);
        assert_eq!(t.approve, None, "ya lo estaba");
        t.show_link(Helper::Codex, true);
        assert_eq!(t.approve, Some(Helper::Codex));
        t.show_link(Helper::Codex, false);
        assert_eq!(t.approve, None);
    }
}
