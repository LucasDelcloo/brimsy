//! La visita guiada para quien acaba de llegar: qué pasos tiene, por cuál va,
//! qué hay que hacer para acabar cada uno y cuántas veces se ofrece sola. Se
//! aprende haciéndolo: las páginas y los paneles son los de verdad, y aquí
//! solo se mira lo que pasa. Lo que se ve está en `app/src/pages/tour.rs`.

use crate::panels::Kind;
use crate::settings::MascotKind;

/// Las veces que se ofrece sola, una por arranque. Sin contestar tras la
/// última, ya no vuelve: queda en Ajustes.
pub const OFFERS: u32 = 2;

/// Las mascotas que se enseñan para elegir; el resto, en Ajustes.
pub const FACES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// El saludo, en un aviso pequeño: aún no hay nada abierto.
    Hello,
    /// Pasar por todas las páginas, y para qué es cada una.
    Pages,
    /// Ir derecho a una con su icono.
    Jump,
    /// Hacer un recorte de pantalla, o verlo hacer, y dónde queda.
    Snip,
    /// La fila de la barra de tareas y sus paneles, prestada para probarla.
    Row,
    /// Apartar el notch con su tecla.
    Aside,
    /// Elegir la mascota.
    Face,
    /// Los ayudantes de IA que hay en este PC.
    Helpers,
    /// Iniciar con Windows, la pregunta de siempre (D148).
    Startup,
    /// Abrir los ajustes, que siguen con su propia guía.
    Settings,
    Done,
}

impl Step {
    pub const ALL: [Step; 11] = [
        Step::Hello,
        Step::Pages,
        Step::Jump,
        Step::Snip,
        Step::Row,
        Step::Aside,
        Step::Face,
        Step::Helpers,
        Step::Startup,
        Step::Settings,
        Step::Done,
    ];

    /// Los que tienen página propia, porque se elige algo; en los demás se ve
    /// el notch de verdad.
    pub fn is_choice(self) -> bool {
        matches!(self, Step::Face | Step::Helpers | Step::Startup)
    }

    /// Las páginas llevan datos de ejemplo: vacías no enseñan nada, y las cosas
    /// de quien mira no son para practicar.
    pub fn is_staged(self) -> bool {
        matches!(
            self,
            Step::Pages | Step::Jump | Step::Snip | Step::Row | Step::Aside | Step::Settings
        )
    }
}

/// Lo que se pide ahora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Pasar de página por primera vez.
    Turn,
    /// Seguir hasta haberlas visto todas.
    Look,
    Jump,
    /// Recortar un trozo de pantalla.
    Snap,
    /// Ya está en su página: pulsarlo.
    Found,
    /// Lo que se puede hacer con él.
    Tools,
    /// Elegir otro más, con Ctrl.
    Several,
    /// Abrir un panel de la fila.
    Open,
    /// Pasar al de al lado.
    Beside,
    /// Volver a la página.
    Close,
    /// ¿Se queda la fila? Y si ya está, ¿abre su Inicio la tecla de Windows?
    Keep,
    Aside,
    /// Lo que se elige en una página propia.
    Choose,
    Settings,
    Done,
}

/// Lo que hay para enseñar: un paso sin nada que hacer no sale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    /// Hay más de una página.
    pub pages: bool,
    /// Los recortes se guardan en su página.
    pub snip: bool,
    /// Hay una tecla o un botón que aparta el notch.
    pub aside: bool,
    pub mascot: bool,
    pub helpers: bool,
    /// Aún no arranca con Windows.
    pub startup: bool,
}

/// Lo que enseña el notch abierto, un frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// La página, y las encendidas (un bit por cada una).
    pub page: u8,
    pub pages: u16,
    pub panel: Option<Kind>,
    /// La fila está puesta en los ajustes, no de prueba.
    pub row: bool,
    /// La tecla de Windows ya abre un Inicio: el del notch o el de Rusty Files.
    pub key: bool,
}

/// Lo elegido entre las imágenes del portapapeles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub count: usize,
    /// Las que hay.
    pub all: usize,
    /// Se pulsó uno de los botones de la elegida.
    pub used: bool,
}

/// Lo que se acaba de conseguir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Won {
    /// Una página más; aún quedan.
    Page,
    /// La última: falta leer para qué es.
    LastPage,
    Task,
}

/// Una visita con el notch abierto. Los pasos se deciden al empezar: que se
/// añada o se quite uno a medias movería lo que falta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tour {
    has: Has,
    at: Step,
    task: Task,
    /// Las páginas a las que se ha llegado, y en la que se estaba.
    seen: u16,
    page: Option<u8>,
    /// El último panel que se vio abierto.
    panel: Option<Kind>,
    /// El notch está apartado, en su paso.
    away: bool,
}

impl Tour {
    /// Tras el saludo, en el primer paso.
    pub fn begin(has: Has) -> Self {
        Self::begin_at(has, Step::Hello)
    }

    /// En `step` o, si no lo hay, en el siguiente que haya.
    pub fn begin_at(has: Has, step: Step) -> Self {
        let mut t = Self {
            has,
            at: Step::Done,
            task: Task::Done,
            seen: 0,
            page: None,
            panel: None,
            away: false,
        };
        let first = t.steps().find(|s| *s >= step).unwrap_or(Step::Done);
        t.go(first);
        t
    }

    pub fn step(&self) -> Step {
        self.at
    }

    pub fn task(&self) -> Task {
        self.task
    }

    /// Los pasos con el notch abierto.
    pub fn steps(&self) -> impl DoubleEndedIterator<Item = Step> {
        let has = self.has;
        Step::ALL.into_iter().filter(move |s| match s {
            Step::Hello => false,
            Step::Pages | Step::Jump => has.pages,
            Step::Snip => has.snip,
            Step::Aside => has.aside,
            Step::Face => has.mascot,
            Step::Helpers => has.helpers,
            Step::Startup => has.startup,
            Step::Row | Step::Settings | Step::Done => true,
        })
    }

    /// Si la fila se enseña sin estar puesta. Sale solo de aquí: en cuanto la
    /// visita deja su paso ya no está, y nadie la guarda.
    pub fn lends_row(&self) -> bool {
        self.at == Step::Row
    }

    fn go(&mut self, to: Step) {
        self.at = to;
        self.task = match to {
            Step::Hello | Step::Pages => Task::Turn,
            Step::Jump => Task::Jump,
            Step::Snip => Task::Snap,
            Step::Row => Task::Open,
            Step::Aside => Task::Aside,
            Step::Face | Step::Helpers | Step::Startup => Task::Choose,
            Step::Settings => Task::Settings,
            Step::Done => Task::Done,
        };
        (self.seen, self.page, self.panel, self.away) = (0, None, None, false);
    }

    /// Al siguiente, hecho o saltado. Devuelve el que deja, si se movió: acabar
    /// es cosa de un botón.
    pub fn go_on(&mut self) -> Option<Step> {
        let to = self.steps().find(|s| *s > self.at)?;
        let left = self.at;
        self.go(to);
        Some(left)
    }

    /// A la elección anterior. A un paso que se practica no se vuelve: ya se
    /// hizo, y traería la fila otra vez.
    pub fn back(&mut self) -> Option<Step> {
        let to = self.before()?;
        let left = self.at;
        self.go(to);
        Some(left)
    }

    /// La elección a la que se puede volver.
    pub fn before(&self) -> Option<Step> {
        let near = self.steps().rev().find(|s| *s < self.at)?;
        near.is_choice().then_some(near)
    }

    /// Mira lo que enseña el notch: vale cualquier manera de hacerlo.
    pub fn see(&mut self, v: View) -> Option<Won> {
        match self.task {
            Task::Turn | Task::Look => self.see_page(v),
            Task::Open => {
                self.panel = v.panel;
                v.panel?;
                self.task = Task::Beside;
                Some(Won::Task)
            }
            Task::Beside => {
                let was = std::mem::replace(&mut self.panel, v.panel);
                match v.panel {
                    // Se cerró: sin panel no hay otro al lado.
                    None => {
                        self.task = Task::Open;
                        None
                    }
                    now if now != was => {
                        self.task = Task::Close;
                        Some(Won::Task)
                    }
                    _ => None,
                }
            }
            Task::Close if v.panel.is_none() => {
                if v.row && v.key {
                    self.go_on();
                } else {
                    self.task = Task::Keep;
                }
                Some(Won::Task)
            }
            // Las puso en los ajustes mientras tanto: ya está contestado.
            Task::Keep if v.row && v.key => {
                self.go_on();
                Some(Won::Task)
            }
            _ => None,
        }
    }

    /// La página en la que empieza cuenta cuando se vuelve a ella: así de
    /// todas se dice para qué son.
    fn see_page(&mut self, v: View) -> Option<Won> {
        let was = self.page.replace(v.page)?;
        if was == v.page {
            return None;
        }
        self.seen |= 1 << v.page;
        self.task = Task::Look;
        if self.seen & v.pages != v.pages {
            return Some(Won::Page);
        }
        self.go_on();
        Some(Won::LastPage)
    }

    /// Se pulsó el icono de una página.
    pub fn jumped(&mut self) -> Option<Won> {
        (self.task == Task::Jump).then(|| {
            self.go_on();
            Won::Task
        })
    }

    /// Llegó un recorte, hecho por el usuario o por la mascota.
    pub fn snapped(&mut self) -> bool {
        let now = self.task == Task::Snap;
        if now {
            self.task = Task::Found;
        }
        now
    }

    /// Lo que se elige entre los recortes: uno, qué hacer con él, y varios.
    pub fn chose(&mut self, c: Chosen) -> Option<Won> {
        match self.task {
            Task::Found if c.count > 0 => {
                self.task = Task::Tools;
                Some(Won::Page)
            }
            Task::Tools | Task::Several if c.count > 1 => {
                self.go_on();
                Some(Won::Task)
            }
            Task::Tools if c.used => {
                // Con una sola imagen no hay otra que añadir.
                if c.all > 1 {
                    self.task = Task::Several;
                } else {
                    self.go_on();
                }
                Some(Won::Task)
            }
            _ => None,
        }
    }

    /// Lo siguiente dentro del mismo paso, si lo de ahora solo era para verlo.
    pub fn next_part(&mut self) -> bool {
        let looked = self.task == Task::Tools;
        if looked {
            self.task = Task::Several;
        }
        looked
    }

    /// El notch se aparta o vuelve. Vale haber vuelto.
    pub fn stepped_aside(&mut self, away: bool) -> Option<Won> {
        if self.task != Task::Aside {
            return None;
        }
        if std::mem::replace(&mut self.away, away) && !away {
            self.go_on();
            return Some(Won::Task);
        }
        None
    }

    /// Si ya se ha llegado a la página `page`.
    pub fn has_seen(&self, page: u8) -> bool {
        self.seen & (1 << page) != 0
    }

    /// Cuántas páginas lleva, de cuántas.
    pub fn count(&self, pages: u16) -> (u32, u32) {
        ((self.seen & pages).count_ones(), pages.count_ones())
    }

    /// Lo andado, de 0 a 1, con lo que se lleve de este paso.
    pub fn progress(&self, pages: u16) -> f32 {
        let n = self.steps().count().max(2) as f32 - 1.0;
        let i = self.steps().position(|s| s == self.at).unwrap_or(0) as f32;
        let part = match self.task {
            Task::Look => {
                let (seen, all) = self.count(pages);
                seen as f32 / all.max(1) as f32
            }
            Task::Beside => 0.25,
            Task::Found => 0.4,
            Task::Tools => 0.6,
            Task::Several => 0.8,
            Task::Close => 0.5,
            Task::Keep => 0.75,
            _ => 0.0,
        };
        ((i + part) / n).min(1.0)
    }
}

/// Las veces que se ofrecerá sola en una instalación. Solo si es nueva de
/// verdad: sin ajustes ni datos de Brimsy, ni de Notchi.
pub fn offers(settings: bool, data: bool, notchi: bool) -> u32 {
    if settings || data || notchi {
        0
    } else {
        OFFERS
    }
}

/// Las que se enseñan para elegir, con la de ahora entre ellas.
pub fn faces(now: MascotKind) -> [MascotKind; FACES] {
    let mut all: [MascotKind; FACES] = std::array::from_fn(|i| MascotKind::ALL[i]);
    if !all.contains(&now) {
        all[FACES - 1] = now;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Has = Has {
        pages: true,
        snip: true,
        aside: true,
        mascot: true,
        helpers: true,
        startup: true,
    };

    /// Tres páginas encendidas: la 0, la 1 y la 4.
    const V: View = View {
        page: 0,
        pages: 0b1_0011,
        panel: None,
        row: false,
        key: false,
    };

    fn page(page: u8) -> View {
        View { page, ..V }
    }

    fn panel(k: Kind) -> View {
        View { panel: Some(k), ..V }
    }

    #[test]
    fn skipping_goes_through_every_step_and_stops_at_the_end() {
        let mut t = Tour::begin(ALL);
        let mut seen = vec![t.step()];
        while t.go_on().is_some() {
            seen.push(t.step());
        }
        assert_eq!(seen, Step::ALL[1..]);
        assert_eq!(t.go_on(), None, "acabar es un botón, no un gesto de más");
        assert_eq!((t.step(), t.task()), (Step::Done, Task::Done));
    }

    #[test]
    fn it_goes_back_only_between_choices() {
        let mut t = Tour::begin_at(ALL, Step::Startup);
        assert_eq!(t.back(), Some(Step::Startup));
        assert_eq!(t.back(), Some(Step::Helpers));
        assert_eq!(t.step(), Step::Face);
        assert_eq!(t.back(), None, "antes solo hay lo que se practica");
        assert_eq!(Tour::begin_at(ALL, Step::Done).back(), None);
    }

    #[test]
    fn a_step_with_nothing_to_do_is_left_out() {
        let t = Tour::begin(Has::default());
        assert_eq!(t.steps().collect::<Vec<_>>(), [Step::Row, Step::Settings, Step::Done]);
        assert_eq!(t.step(), Step::Row);
        let no_key = Has { aside: false, ..ALL };
        assert_eq!(Tour::begin_at(no_key, Step::Aside).step(), Step::Face);
        assert_eq!(Tour::begin_at(ALL, Step::Hello).step(), Step::Pages, "el saludo no va dentro");
    }

    #[test]
    fn every_page_is_seen_and_told_once() {
        let mut t = Tour::begin(ALL);
        assert_eq!(t.see(page(1)), None, "donde estaba");
        assert_eq!(t.see(page(1)), None, "quieto no cuenta");
        assert_eq!(t.task(), Task::Turn);
        assert_eq!(t.see(page(4)), Some(Won::Page));
        assert_eq!((t.task(), t.count(V.pages)), (Task::Look, (1, 3)));
        assert_eq!(t.see(page(0)), Some(Won::Page));
        assert_eq!(t.see(page(4)), Some(Won::Page), "volver atrás no suma");
        assert_eq!(t.count(V.pages), (2, 3));
        assert_eq!(t.see(page(1)), Some(Won::LastPage));
        assert_eq!(t.step(), Step::Jump);
    }

    #[test]
    fn a_page_turned_off_halfway_is_not_waited_for() {
        let mut t = Tour::begin(ALL);
        t.see(page(0));
        t.see(page(1));
        let less = View { pages: 0b0011, ..page(0) };
        assert_eq!(t.see(less), Some(Won::LastPage));
    }

    #[test]
    fn only_an_icon_is_a_jump() {
        let mut t = Tour::begin_at(ALL, Step::Jump);
        assert_eq!(t.see(page(0)), None);
        assert_eq!(t.see(page(4)), None);
        assert_eq!(t.jumped(), Some(Won::Task));
        assert_eq!(t.step(), Step::Snip);
        assert_eq!(t.jumped(), None);
    }

    #[test]
    fn a_snip_counts_once_and_waits_to_be_seen() {
        let mut t = Tour::begin_at(ALL, Step::Jump);
        assert!(!t.snapped(), "en otro paso, nada");
        t.go_on();
        assert!(t.snapped());
        assert_eq!((t.step(), t.task()), (Step::Snip, Task::Found), "falta pulsarlo");
        assert!(!t.snapped(), "otro más no cambia nada");
        t.go_on();
        assert_eq!(t.step(), Step::Row);
        let none = Has { snip: false, ..ALL };
        assert_eq!(Tour::begin_at(none, Step::Snip).step(), Step::Row);
    }

    #[test]
    fn a_snip_is_picked_used_and_joined_by_another() {
        let some = |count| Chosen {
            count,
            all: 5,
            used: false,
        };
        let found = || {
            let mut t = Tour::begin_at(ALL, Step::Snip);
            assert_eq!(t.chose(some(2)), None, "sin recorte aún, nada");
            t.snapped();
            t
        };
        let mut t = found();
        assert_eq!(t.chose(some(0)), None);
        assert!(!t.next_part(), "hay que pulsarlo, o saltarlo");
        assert_eq!(t.chose(some(1)), Some(Won::Page));
        assert_eq!(t.task(), Task::Tools);
        assert_eq!(t.chose(some(1)), None, "se queda para verlo");
        assert!(t.next_part());
        assert_eq!(t.chose(some(1)), None, "sin Ctrl solo hay una");
        assert_eq!(t.chose(some(2)), Some(Won::Task));
        assert_eq!(t.step(), Step::Row);

        // Usar un botón también vale, aunque sea quitarlo.
        let used = |all| Chosen { count: 0, all, used: true };
        for (all, next) in [(4, Task::Several), (1, Task::Open)] {
            let mut t = found();
            t.chose(some(1));
            assert_eq!(t.chose(used(all)), Some(Won::Task));
            assert_eq!(t.task(), next);
        }
    }

    #[test]
    fn only_what_is_practised_is_staged() {
        for s in Step::ALL {
            assert!(!(s.is_staged() && s.is_choice()), "{s:?}");
        }
        assert!(!Step::Done.is_staged(), "al acabar, lo suyo");
    }

    #[test]
    fn the_row_is_opened_crossed_and_closed_and_then_it_asks() {
        let mut t = Tour::begin_at(ALL, Step::Row);
        assert_eq!(t.see(V), None);
        assert_eq!(t.see(panel(Kind::More)), Some(Won::Task));
        assert_eq!(t.see(panel(Kind::More)), None);
        assert_eq!(t.task(), Task::Beside);
        assert_eq!(t.see(panel(Kind::Network)), Some(Won::Task));
        assert_eq!(t.task(), Task::Close);
        assert_eq!(t.see(panel(Kind::Volume)), None, "seguir mirando no estorba");
        assert_eq!(t.see(V), Some(Won::Task));
        assert_eq!(t.task(), Task::Keep);
        assert!(t.lends_row(), "se ve mientras se decide");
        t.go_on();
        assert_eq!(t.step(), Step::Aside);
        assert!(!t.lends_row());
    }

    #[test]
    fn closing_the_panel_too_soon_asks_to_open_it_again() {
        let mut t = Tour::begin_at(ALL, Step::Row);
        t.see(panel(Kind::More));
        assert_eq!(t.see(V), None);
        assert_eq!(t.task(), Task::Open);
    }

    #[test]
    fn with_the_row_already_there_nothing_is_asked() {
        let on = |v: View| View { row: true, key: true, ..v };
        let mut t = Tour::begin_at(ALL, Step::Row);
        t.see(on(panel(Kind::More)));
        t.see(on(panel(Kind::Network)));
        assert_eq!(t.see(on(V)), Some(Won::Task));
        assert_eq!(t.step(), Step::Aside);
        // Puesta en los ajustes con la pregunta a la vista.
        let mut t = Tour::begin_at(ALL, Step::Row);
        t.see(panel(Kind::More));
        t.see(panel(Kind::Network));
        t.see(V);
        assert_eq!(t.see(on(V)), Some(Won::Task));
        assert_eq!(t.step(), Step::Aside);
    }

    #[test]
    fn the_row_is_never_left_on() {
        // Se deje como se deje, en cualquier momento de su paso.
        for stop in 0..4 {
            let mut t = Tour::begin_at(ALL, Step::Row);
            for v in [panel(Kind::More), panel(Kind::Network), V].into_iter().take(stop) {
                t.see(v);
            }
            assert!(t.lends_row());
            t.go_on();
            assert!(!t.lends_row(), "tras {stop}");
        }
        // Y fuera de su paso no sale nunca.
        for s in Step::ALL {
            assert_eq!(Tour::begin_at(ALL, s).lends_row(), s == Step::Row, "{s:?}");
        }
    }

    #[test]
    fn stepping_aside_counts_once_it_is_back() {
        let mut t = Tour::begin_at(ALL, Step::Aside);
        assert_eq!(t.stepped_aside(false), None);
        assert_eq!(t.stepped_aside(true), None);
        assert_eq!(t.stepped_aside(false), Some(Won::Task));
        assert_eq!(t.step(), Step::Face);
        assert_eq!(t.stepped_aside(true), None, "en otro paso, nada");
    }

    #[test]
    fn the_line_only_goes_forward() {
        let mut t = Tour::begin(ALL);
        let mut last = t.progress(V.pages);
        assert_eq!(last, 0.0);
        let mut grows = |t: &Tour| {
            let now = t.progress(V.pages);
            assert!(now > last, "{:?}: {now} tras {last}", t.task());
            last = now;
        };
        t.see(page(0));
        for p in [1, 4, 0] {
            t.see(page(p));
            grows(&t);
        }
        t.jumped();
        grows(&t);
        t.snapped();
        grows(&t);
        t.chose(Chosen {
            count: 1,
            all: 2,
            used: false,
        });
        grows(&t);
        t.next_part();
        grows(&t);
        t.go_on();
        grows(&t);
        for v in [panel(Kind::More), panel(Kind::Network), V] {
            t.see(v);
            grows(&t);
        }
        while t.go_on().is_some() {
            grows(&t);
        }
        assert_eq!(last, 1.0);
    }

    #[test]
    fn only_a_new_install_is_offered_it() {
        assert_eq!(offers(false, false, false), OFFERS);
        for (settings, data, notchi) in [(true, false, false), (false, true, false), (false, false, true)] {
            assert_eq!(offers(settings, data, notchi), 0);
        }
    }

    #[test]
    fn settings_from_before_never_offer_it() {
        let read = |json: &str| {
            serde_json::from_str::<crate::settings::Settings>(json)
                .unwrap()
                .sanitized()
                .tour_offers
        };
        assert_eq!(read("{}"), 0);
        assert_eq!(read(r#"{"autostart_asked":true}"#), 0);
        assert_eq!(read(r#"{"tour_offers":"x"}"#), 0);
        assert_eq!(read(r#"{"tour_offers":1}"#), 1);
        assert_eq!(read(r#"{"tour_offers":99}"#), OFFERS);
    }

    #[test]
    fn the_mascot_of_now_is_always_among_the_ones_to_pick() {
        for k in MascotKind::ALL {
            let f = faces(k);
            assert!(f.contains(&k));
            for (i, a) in f.iter().enumerate() {
                assert!(!f[..i].contains(a), "{a:?} sale dos veces");
            }
        }
    }
}
