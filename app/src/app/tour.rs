//! La visita guiada en marcha: cuándo se ofrece sola, qué cuenta como hecho,
//! qué hace cada botón y cuándo deja sitio a otra cosa. Los pasos, en
//! `notchi_core::tour`; el dibujo, en `pages::tour` y `pages::coach`.

use super::*;
use crate::commands::TourCmd;
use crate::demo::{self, Demo};
use crate::pages::tour::{Phase, Photo};
use notchi_core::agent_hooks::Links;
use notchi_core::panels::Kind;
use notchi_core::tour::{Has, Step, Task, Tour, View, Won};
use std::sync::OnceLock;

static SINK: OnceLock<EventSink> = OnceLock::new();

/// Lo que tarda la tira en seguir a un panel de otro alto (s).
const COACH_GLIDE_S: f64 = 0.24;
/// Los datos de ejemplo dejan paso a los de verdad: la página se apaga y vuelve.
const DIP_OUT_S: f64 = 0.15;
const DIP_IN_S: f64 = 0.22;
/// Cada cuánto cambia la penumbra mientras cambia.
const DIM_MS: u32 = 15;

/// Por dónde llega lo que se pide en Ajustes (una vez, al arrancar).
pub fn init(sink: EventSink) {
    let _ = SINK.set(sink);
}

/// "Ver la visita", desde Acerca de.
pub fn ask() {
    if let Some(sink) = SINK.get() {
        sink.send(AppEvent::TakeTour);
    }
}

impl App {
    /// El planificador o un archivo que se arrastra van antes que la visita.
    fn tour_free(&self) -> bool {
        self.expanded && !self.planner_open && self.st.drop_zone.is_none()
    }

    /// La elección que toca enseñar en lugar de la página. Un panel va antes.
    pub(super) fn tour_step(&self) -> Option<Step> {
        self.st.ui.tour.choice().filter(|_| self.tour_free() && self.st.panel.is_none())
    }

    /// Lo que la tira alarga el notch en `m`.
    pub(super) fn coach_h(&self, m: &Mode) -> f32 {
        let over = matches!(m, Mode::Open(_) | Mode::Lyrics | Mode::Panel(_));
        if over && self.tour_free() && self.st.ui.tour.coaching() {
            pages::coach::H
        } else {
            0.0
        }
    }

    /// `g` con la tira debajo, sin salirse de la pantalla.
    pub(super) fn with_coach(&self, g: Geom, m: &Mode) -> Geom {
        let h = self.coach_h(m);
        if h == 0.0 {
            return g;
        }
        let most = self.st.planner_size.1.max(pages::PAGE_H + h);
        Geom::new(g.w, (g.h + h).min(most), g.r)
    }

    /// Dónde va la tira en este frame, cuánto se ve y si se usa (`true`) o ya
    /// se va, tapada por el borde que sube.
    pub(super) fn coach_look(&mut self, lay: Rect, content: f32, now: f64) -> Option<(Rect, f32, bool)> {
        let live = self.coach_shown > 0.0;
        self.coach_leaves &= !live && !self.island.settled();
        let faded = if self.input.calm {
            0.0
        } else {
            outgoing_left(now - self.coach_since)
        };
        let alpha = match &self.outgoing {
            _ if live && self.coach_steady => 1.0,
            _ if live => content * (1.0 - faded),
            _ if !self.coach_leaves => return None,
            // El notch se cierra: se va con lo de encima.
            Some((_, t0, _, from)) => from * outgoing_left(now - t0),
            // La página sigue igual: la tapa el borde que sube. Una elección,
            // en cambio, puede ocupar su sitio.
            None if self.expanded && self.tour_step().is_none() => 1.0,
            None => faded,
        };
        // Sigue a lo de encima cuando cambia de tamaño.
        let secs = if self.input.calm { 0.0 } else { COACH_GLIDE_S };
        let (y, w) = self.st.ui.tour.strip.toward(live.then(|| (lay.bottom(), lay.w)), secs, now);
        Some((Rect::new(lay.center().x - w / 2.0, y, w, pages::coach::H), alpha, live))
    }

    /// Tras cada frame: lo que se acaba de hacer en el notch, y si ya toca lo
    /// siguiente.
    pub(super) fn look_at_tour(&mut self) {
        let now = clock::mono();
        if self.st.ui.tour.phase == Phase::On && self.tour_free() {
            let v = View {
                page: self.st.page.index() as u8,
                pages: pages::bits(&self.st.settings.pages),
                panel: self.st.panel,
                row: self.st.settings.taskbar_row,
                key: self.st.settings.taskbar_win_key || services::rusty_dock::standing().opens_start,
            };
            if let Some(won) = self.st.ui.tour.see(v, self.st.page, now) {
                self.tour_won(won);
            }
        }
        self.settle_tour();
        self.take_row_back();
        self.set_the_stage();
        self.look_at_photo();
        self.look_at_chosen();
        self.sync_dim();
    }

    /// Pone los datos de ejemplo mientras se practica, y los quita cuando no
    /// se ven o, a la vista, con la página apagada un momento.
    fn set_the_stage(&mut self) {
        let st = &mut self.st;
        if st.ui.tour.staged() {
            if st.demo.is_none() {
                self.refresh_time();
                let st = &mut self.st;
                st.demo = Some(Box::new(Demo::new(&st.settings, st.now, st.wall, st.local)));
            }
            self.dip = None;
            self.st.page_dip = 1.0;
            return;
        }
        if st.demo.is_none() || self.dip.is_some() {
            return;
        }
        let seen = matches!(self.mode, Mode::Open(_) | Mode::Lyrics | Mode::Panel(_));
        if seen && !self.input.calm {
            self.dip = Some(clock::mono());
            self.request_frame();
        } else if self.outgoing.is_none() && self.slide.is_none() {
            demo::drop_from(st);
        }
    }

    /// Al empezar un frame: lo que se ve de la página a medio cambio.
    pub(super) fn step_dip(&mut self, now: f64) {
        let Some(t0) = self.dip else { return };
        let t = now - t0;
        self.st.page_dip = if t < DIP_OUT_S {
            1.0 - (t / DIP_OUT_S) as f32
        } else {
            demo::drop_from(&mut self.st);
            ((t - DIP_OUT_S) / DIP_IN_S).min(1.0) as f32
        };
        if t >= DIP_OUT_S + DIP_IN_S {
            self.dip = None;
        }
    }

    /// Toca un recorte: su página, con las imágenes a la vista; y la foto que
    /// se esté haciendo, a su tarjeta.
    fn look_at_photo(&mut self) {
        if self.st.ui.tour.asked() != Some(Task::Snap) || !self.tour_free() {
            return;
        }
        if !std::mem::replace(&mut self.st.ui.tour.at_images, true) {
            self.show_demo_images();
        }
        let now = clock::mono();
        let alone = self.input.calm || !self.st.settings.mascot;
        let (wall, tour) = (self.st.wall, &mut self.st.ui.tour);
        let Some(p) = &mut tour.photo else { return };
        let s = p.scene(now, alone);
        if !p.landed && s.photo.is_some_and(|k| k > 0.999) {
            p.landed = true;
            if let Some(d) = &mut self.st.demo {
                d.add_snip(p.size.0, p.size.1, p.hash, &p.name, wall);
            }
        }
        if p.landed && !s.moving && self.st.ui.tour.snapped(now) {
            // Quien recorta tiene el puntero lejos: le queda un rato para verlo.
            self.snip_until = now + SNIP_STAYS_S;
            unsafe {
                SetTimer(self.hwnd, TIMER_AUTO_CLOSE, (SNIP_STAYS_S * 1000.0) as u32 + 50, None);
            }
            self.tour_won(Won::Page);
        }
    }

    /// Lo que se elige entre los recortes, y lo que se hace con ello.
    fn look_at_chosen(&mut self) {
        if !self.tour_free() || self.st.page != PageKind::Clipboard {
            return;
        }
        let Some(c) = self.st.demo.as_mut().map(|d| d.take_chosen()) else {
            return;
        };
        if let Some(won) = self.st.ui.tour.chose(c, clock::mono()) {
            self.tour_won(won);
        }
    }

    fn show_demo_images(&mut self) {
        if self.st.page != PageKind::Clipboard {
            self.set_page(PageKind::Clipboard);
        }
        if let Some(d) = &mut self.st.demo {
            d.show_images();
        }
        self.request_frame();
    }

    /// Un recorte de verdad mientras se pide: el notch se abre y la mascota le
    /// hace la foto allí. `false` si no es el momento.
    pub(super) fn tour_takes_snip(&mut self, clip: Option<u64>) -> bool {
        if self.st.ui.tour.asked() != Some(Task::Snap) {
            return false;
        }
        if self.st.ui.tour.photo.is_none() {
            pinfo!("tour: a snip");
            self.start_photo(Photo::default());
            if let Some(id) = clip {
                self.photo_is(id);
            }
        }
        true
    }

    fn start_photo(&mut self, p: Photo) {
        self.st.ui.tour.photo = Some(p);
        self.open_for_photo();
        self.st.ui.tour.at_images = true;
        self.show_demo_images();
        if !self.expanded {
            // Lo que recorta aún tapa la pantalla: se abre cuando se quite.
            unsafe {
                SetTimer(self.hwnd, TIMER_SNIP, SNIP_MS, None);
            }
        }
    }

    /// Abre el notch para la foto, o lo deja abierto si ya se iba a cerrar.
    pub(super) fn open_for_photo(&mut self) {
        if self.expanded {
            self.hover.open_now();
            self.sync_hover_timer();
            self.photo_from_the_start();
        } else {
            self.expand();
        }
    }

    /// La foto empieza cuando se puede ver: con el notch cerrado se gastaría.
    pub(super) fn photo_from_the_start(&mut self) {
        if let Some(p) = self.st.ui.tour.photo.as_mut().filter(|p| !p.landed) {
            p.at = clock::mono();
        }
    }

    /// Mientras se hace la foto, y un rato después, el notch no se cierra
    /// porque el puntero esté en otra parte.
    pub(super) fn photo_keeps_open(&self) -> bool {
        let t = &self.st.ui.tour;
        match t.asked() {
            Some(Task::Snap) => t.photo.is_some(),
            Some(Task::Found) => clock::mono() < self.snip_until,
            _ => false,
        }
    }

    /// La imagen que la foto esperaba ya está guardada: falta su miniatura.
    pub(super) fn photo_is(&mut self, id: u64) {
        let Some(c) = self.st.clips.image(id) else { return };
        let (name, size, hash) = (c.name.clone(), (c.w, c.h), c.hash);
        let Some(p) = self.st.ui.tour.photo.as_mut().filter(|p| p.name.is_empty()) else {
            return;
        };
        (p.name, p.size, p.hash) = (name.clone(), size, hash);
        self.clip_cmd(ClipCmd::WantThumbs(vec![name]));
        self.request_frame();
    }

    /// No se pudo guardar: sale la de ejemplo, y la mascota no se queda
    /// apuntando.
    pub(super) fn photo_is_lost(&mut self) {
        if let Some(p) = self.st.ui.tour.photo.as_mut().filter(|p| p.name.is_empty()) {
            *p = Photo { at: p.at, ..demo::photo() };
            self.request_frame();
        }
    }

    /// La pantalla se queda en penumbra mientras se mira el notch; no si hay
    /// que ver lo que se recorta.
    pub(super) fn sync_dim(&mut self) {
        let t = &self.st.ui.tour;
        let on = t.phase == Phase::On
            && self.tour_free()
            && !self.fullscreen
            && t.asked() != Some(Task::Snap)
            && (!self.simulate || self.dim_in_test);
        let screen = on.then_some(self.monitor.rect);
        let more = self.dim.toward(screen, self.hwnd, self.input.calm);
        unsafe {
            if more {
                SetTimer(self.hwnd, TIMER_DIM, DIM_MS, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_DIM);
            }
        }
    }

    fn tour_won(&mut self, won: Won) {
        pdebug!("tour: {won:?}, now {:?}", self.st.ui.tour.step());
        self.time_tour();
        self.request_frame();
    }

    /// Un solo aviso para pasar a lo siguiente, si algo espera.
    pub(super) fn time_tour(&mut self) {
        if let Some(due) = self.st.ui.tour.due() {
            let ms = ((due - clock::mono()) * 1000.0).max(1.0) as u32 + 10;
            unsafe {
                SetTimer(self.hwnd, TIMER_TOUR, ms, None);
            }
        }
    }

    pub(super) fn settle_tour(&mut self) {
        if self.st.ui.tour.settle(clock::mono()) {
            self.request_frame();
        }
    }

    /// La fila de prueba se fue sin quedarse: su panel, también. Aquí acaba
    /// todo lo que la visita abrió, se deje como se deje.
    fn take_row_back(&mut self) {
        let lent = self.st.ui.tour.lends_row();
        if std::mem::replace(&mut self.row_lent, lent) && !lent && !self.st.settings.taskbar_row {
            self.close_panel();
            self.left = None;
            self.request_frame();
        }
    }

    /// El saludo de una instalación nueva, cuando el notch esté libre. Solo
    /// gasta una de sus veces si llega a verse.
    pub(super) fn offer_tour(&mut self) {
        if !self.tour_due || self.held(Caller::Pc) || self.peek.is_some() || self.hud.is_some() {
            return;
        }
        self.tour_due = false;
        self.st.settings.tour_offers = self.st.settings.tour_offers.saturating_sub(1);
        self.save_settings();
        self.greet();
    }

    fn greet(&mut self) {
        pinfo!("peek: {}", system_log_name(&PeekKind::Tour));
        self.st.ui.tour.greeted = clock::mono();
        self.show_peek(PeekKind::Tour, false);
    }

    /// Algo lo tapó antes de que se contestara: vuelve a salir, y era la misma vez.
    pub(super) fn requeue_tour(&mut self) {
        self.tour_due = true;
        self.st.settings.tour_offers = (self.st.settings.tour_offers + 1).min(notchi_core::tour::OFFERS);
        self.save_settings();
    }

    /// Empieza, desde el saludo o desde Ajustes.
    pub(super) fn take_tour(&mut self) {
        let made_up = self.st.ui.tour.made_up.filter(|_| self.simulate);
        let found = made_up.unwrap_or_else(crate::agent_link::found);
        let has = self.tour_has(found);
        self.open_tour(Tour::begin(has), found);
    }

    fn tour_has(&self, found: Links) -> Has {
        Has {
            pages: pages::bits(&self.st.settings.pages).count_ones() > 1,
            snip: self.st.settings.pages.clipboard && self.st.settings.clip_images,
            aside: pages::tour::aside_trigger(&self.st.settings).is_some(),
            mascot: self.st.settings.mascot,
            helpers: found.any(),
            // En una prueba la clave de este PC no quita el paso.
            startup: self.simulate || self.st.autostart == Some(false),
        }
    }

    /// Solo pruebas: en el paso `n` (1, el saludo), con estos ayudantes y con
    /// las partes de antes de `part` ya hechas.
    pub(super) fn sim_tour(&mut self, n: usize, helpers: Links, part: usize) {
        self.st.ui.tour.made_up = Some(helpers);
        match Step::ALL.get(n.saturating_sub(1)).copied().unwrap_or(Step::Done) {
            Step::Hello if self.expanded => pwarn!("sim: the greeting needs a closed notch"),
            Step::Hello => {
                self.dismiss_peek();
                self.greet();
            }
            step => {
                let mut tour = Tour::begin_at(self.tour_has(helpers), step);
                let on = self.st.page.index() as u8;
                let v = View {
                    page: on,
                    pages: pages::bits(&self.st.settings.pages),
                    panel: None,
                    row: self.st.settings.taskbar_row,
                    key: self.st.settings.taskbar_win_key,
                };
                let panel = |k| View { panel: Some(k), ..v };
                // La fila: abrir, el de al lado, cerrar y decidir. Las páginas:
                // la primera vez, y las demás.
                let done = match (tour.step(), part) {
                    (Step::Pages, 2..) => vec![View { page: on ^ 1, ..v }, v],
                    (Step::Row, 2) => vec![panel(Kind::More)],
                    (Step::Row, 3) => vec![panel(Kind::Start), panel(Kind::More)],
                    (Step::Row, 4..) => vec![panel(Kind::Start), panel(Kind::More), v],
                    _ => Vec::new(),
                };
                let opens = tour.step() == Step::Row && (2..4).contains(&part);
                for v in done {
                    tour.see(v);
                }
                let found = tour.step() == Step::Snip && part >= 2;
                if found {
                    tour.snapped();
                }
                self.open_tour(tour, helpers);
                if found {
                    self.st.ui.tour.at_images = true;
                    self.show_demo_images();
                    if let Some(d) = self.st.demo.as_mut().filter(|_| part >= 3) {
                        d.choose_first();
                        self.look_at_chosen();
                    }
                    if part >= 4 {
                        self.turn_tour(true);
                    }
                }
                if opens && self.expanded {
                    self.open_panel(Kind::More);
                }
            }
        }
    }

    fn open_tour(&mut self, tour: Tour, found: Links) {
        pinfo!("tour: started");
        self.no_more_offers();
        self.close_planner(true);
        self.close_panel();
        if self.text_focus {
            self.blur_text();
        }
        self.look_at_touchpad();
        demo::drop_from(&mut self.st);
        self.st.ui.tour.start(tour, found, &self.st.settings, clock::mono());
        self.set_the_stage();
        self.expand();
        // Abrir pudo pedir una página (un recorte a la vista): aquí no.
        self.st.ui.tour.phase = Phase::On;
        self.request_frame();
    }

    fn no_more_offers(&mut self) {
        self.tour_due = false;
        if self.st.settings.tour_offers != 0 {
            self.st.settings.tour_offers = 0;
            self.save_settings();
        }
    }

    /// Se pidió una página que una elección taparía: espera a que el notch se
    /// cierre. Lo que se practica va sobre las páginas y no estorba.
    pub(super) fn tour_gives_way(&mut self) {
        let t = &mut self.st.ui.tour;
        if t.choice().is_some() {
            t.phase = Phase::Aside;
        }
    }

    /// Cerrado el notch, la próxima vez sigue donde estaba; la despedida no se
    /// repite.
    pub(super) fn tour_comes_back(&mut self) {
        let t = &mut self.st.ui.tour;
        match t.phase {
            Phase::Aside => t.phase = Phase::On,
            Phase::On if t.step() == Some(Step::Done) => t.phase = Phase::Over,
            _ => {}
        }
    }

    /// Se abrió la ventana de ajustes: si era lo que se pedía, sigue su guía.
    pub(super) fn tour_in_settings(&mut self) {
        let t = &mut self.st.ui.tour;
        if t.phase != Phase::On || t.step() != Some(Step::Settings) {
            return;
        }
        if let Some(w) = &mut self.settings_win {
            pinfo!("tour: on in the settings window");
            t.phase = Phase::InSettings;
            w.start_guide();
        }
    }

    /// La guía de los ajustes acabó. La despedida, solo si el notch sigue
    /// abierto: nunca sale sobre lo que se esté haciendo.
    pub(super) fn guide_done(&mut self) {
        let t = &mut self.st.ui.tour;
        if t.phase != Phase::InSettings {
            return;
        }
        t.phase = Phase::On;
        t.turn(true, clock::mono());
        if !self.expanded {
            t.phase = Phase::Over;
        }
        self.request_frame();
    }

    pub(super) fn turn_tour(&mut self, forward: bool) {
        if let Some(left) = self.st.ui.tour.turn(forward, clock::mono()) {
            if forward {
                self.tour_passed(left);
            }
        }
        self.request_frame();
    }

    /// Dejar atrás una pregunta es contestarla: no se hace otra vez.
    fn tour_passed(&mut self, step: Step) {
        let s = &mut self.st.settings;
        let asked = match step {
            Step::Startup => &mut s.autostart_asked,
            Step::Helpers => &mut s.links_asked,
            _ => return,
        };
        if !std::mem::replace(asked, true) {
            self.save_settings();
        }
    }

    /// Escape vale mientras se ve: abierto, o con el puntero en el saludo (si
    /// no, el Escape de otro programa lo quitaría sin que nadie lo mirara).
    pub(super) fn tour_takes_escape(&self) -> bool {
        // Escribiendo, Escape es del campo.
        let coached = self.coach_h(&self.mode) > 0.0 && !self.text_focus;
        self.tour_step().is_some() || coached || (self.peek == Some(PeekKind::Tour) && self.hovering)
    }

    /// La cruz, Hecho o Escape. Lo que quedara por preguntar se pregunta en el
    /// próximo arranque, como siempre.
    pub(super) fn end_tour(&mut self) {
        self.no_more_offers();
        if self.peek == Some(PeekKind::Tour) {
            pinfo!("tour: skipped");
            return self.end_peek();
        }
        let Some(step) = self.st.ui.tour.step() else { return };
        pinfo!("tour: ended at {step:?}");
        // Con el "¡Bien!" aún a la vista, la pregunta no llegó a salir.
        if self.st.ui.tour.choice().is_some() {
            self.tour_passed(step);
        }
        self.st.ui.tour.phase = Phase::Over;
        self.st.ui.tour.photo = None;
        // Abierto desde Ajustes, sin nadie encima: se cierra solo.
        self.let_go();
    }

    pub(super) fn tour_cmd(&mut self, c: TourCmd) {
        match c {
            TourCmd::Begin => self.take_tour(),
            TourCmd::End => self.end_tour(),
            TourCmd::Turn(forward) => self.turn_tour(forward),
            TourCmd::Jumped => {
                self.st.ui.tour.jumped(clock::mono());
                self.tour_won(Won::Task);
            }
            TourCmd::Snap => {
                if self.st.ui.tour.photo.is_none() {
                    self.start_photo(demo::photo());
                    self.request_frame();
                }
            }
            TourCmd::Keep(on) => {
                // Con la fila ya puesta, lo que se pregunta es la tecla.
                let key = self.st.settings.taskbar_row;
                pinfo!(
                    "tour: {} {}",
                    if key { "the Windows key" } else { "the row" },
                    if on { "yes" } else { "no" }
                );
                if on {
                    let mut s = self.st.settings.clone();
                    *(if key { &mut s.taskbar_win_key } else { &mut s.taskbar_row }) = true;
                    self.apply_settings(s);
                }
                self.turn_tour(true);
                if on {
                    self.st.ui.tour.cheer(Won::Task, self.st.page, 0, clock::mono());
                    self.tour_won(Won::Task);
                }
            }
            TourCmd::Face(kind) => {
                let mut s = self.st.settings.clone();
                s.mascot_kind = kind;
                self.apply_settings(s);
                self.st.ui.tour.picked(clock::mono());
            }
            TourCmd::Link(h, on) => {
                self.st.ui.tour.show_link(h, on);
                // En una prueba no se conecta nada de verdad.
                if !self.simulate {
                    crate::agent_link::report(self.sink.clone(), Some((h, on)));
                }
            }
            TourCmd::Startup(on) => {
                pinfo!("autostart: answered {}", if on { "yes" } else { "no" });
                self.st.settings.autostart = on;
                self.st.settings.autostart_asked = true;
                self.save_settings();
                // Decir que no solo toca la clave si se había dicho que sí.
                if !self.simulate && self.st.autostart != Some(on) {
                    // Ya: si cambia de idea antes de que se lea la clave, cuenta
                    // lo último que dijo.
                    self.st.autostart = Some(on);
                    autostart::report(self.sink.clone(), Some(on));
                }
                self.refresh_settings_window();
                self.turn_tour(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::NotchWidth;
    use notchi_core::store::Store;

    #[test]
    fn the_greeting_is_a_quiet_reminder() {
        let k = PeekKind::Tour;
        assert!(is_reminder(&k), "un aviso del sistema no lo quita");
        assert_eq!(peek_secs(&k, notchi_core::panels::NoteTime::Long), 20.0);
        assert!(peek_chime(&k).is_none());
        assert_eq!(peek_page(&k), None);
        assert_eq!(caller_of(&k), Some(Caller::Pc));
        assert!(system_peek_allowed(&k, &Settings::default()));
    }

    #[test]
    fn steps_glide_like_pages_and_the_page_comes_in_at_the_end() {
        let pages = Settings::default().pages;
        let go = |a: Mode, b: Mode| slide_forward(&a, &b, &pages);
        assert_eq!(go(Mode::Tour(Step::Face), Mode::Tour(Step::Helpers)), Some(true));
        assert_eq!(go(Mode::Tour(Step::Startup), Mode::Tour(Step::Helpers)), Some(false));
        assert_eq!(go(Mode::Tour(Step::Startup), Mode::Open(PageKind::Music)), Some(true));
        assert_eq!(go(Mode::Open(PageKind::Music), Mode::Tour(Step::Face)), Some(true));
        assert_eq!(go(Mode::Closed, Mode::Tour(Step::Face)), None, "al abrirse, el fundido");
        assert_eq!(go(Mode::Tour(Step::Face), Mode::Planner), None);
        assert_eq!(wheel_page(&Mode::Tour(Step::Face)), None, "la rueda no cambia la página de debajo");
    }

    #[test]
    fn it_is_as_wide_as_the_pages_and_holds_every_helper() {
        for w in [NotchWidth::Normal, NotchWidth::Wide, NotchWidth::ExtraWide] {
            let mut st = AppState::new(
                Settings {
                    notch_width: w,
                    ..Settings::default()
                },
                Store::default(),
            );
            let mut all = Links::default();
            for h in Helper::ALL {
                *all.at(h) = true;
            }
            let s = st.settings.clone();
            st.ui.tour.start(Tour::begin(Has::default()), all, &s, 0.0);
            assert_eq!(
                geom_for_mode(&Mode::Tour(Step::Face), &st, false),
                Geom::new(w.dp(), pages::PAGE_H, 32.0)
            );
            let tall = geom_for_mode(&Mode::Tour(Step::Helpers), &st, false).h;
            assert_eq!(tall, pages::PAGE_H + st.ui.tour.extra(Step::Helpers));
        }
    }
}
