//! El notch que sigue al usuario de una pantalla a otra. Cuándo toca lo decide
//! `notchi_core::follow`, y quién avisa está en `services::follow`; aquí, si el
//! notch puede irse, y la mudanza: sube del todo en una pantalla y baja en la
//! otra. Su ventana nunca cruza a la vista.

use super::{geom_for_mode, raw_input_sink, App};
use crate::clock;
use crate::island::Geom;
use crate::services::{self, follow::WorkWatch};
use crate::state::Mode;
use crate::window::{self, MonitorInfo};
use notchi_core::follow::{follows, Follow, Follows, Free, Screen, Step, DWELL_S};
use notchi_core::geom::Rect;
use notchi_core::settings::Settings;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

/// La mudanza pendiente: mirar si ya toca.
pub(super) const TIMER_FOLLOW: usize = 32;
/// Vuelve a escuchar al ratón tras la siesta.
pub(super) const TIMER_FOLLOW_NAP: usize = 33;
/// Lo que queda de notch (dp) cuando ya se da por ido: el muelle tarda en los
/// últimos píxeles, que no se ven.
const GONE: f32 = 1.5;
/// Lo más que espera, ya en la otra pantalla, a tener la copia que necesita el
/// cristal: sin ella bajaría ahumado y cambiaría a la vista.
const GLASS_WAIT_S: f64 = 0.25;

#[derive(Clone, Copy)]
enum Glide {
    /// Sube, para irse a esa pantalla.
    Leaving(Screen),
    /// Ya está en ella, aún sin verse; hasta cuándo espera al cristal.
    Arriving(f64),
}

#[derive(Default)]
pub(super) struct Following {
    /// El identificador del monitor donde está el notch.
    pub here: String,
    /// A quién sigue ahora: a nadie con una sola pantalla.
    who: Option<Follows>,
    wish: Follow,
    pub watch: Option<WorkWatch>,
    glide: Option<Glide>,
    /// El último frame ya no enseñaba nada: la ventana puede cambiar de sitio.
    blank: bool,
    /// El contenido se mueve con el borde de abajo, hasta que se asienta.
    sliding: bool,
    /// Se mudó escondido: lo enseña el próximo frame, ya en su sitio.
    pub unseen: bool,
    /// Solo pruebas: dónde se supone que está el usuario.
    pub pretend: Option<Screen>,
    /// En la siesta tras un movimiento del ratón.
    nap: bool,
    /// El reposo quiere enterarse del ratón y del teclado.
    pub resting: bool,
    /// Lo apuntado en Raw Input: ratón y teclado.
    raw: (bool, bool),
}

impl Following {
    pub fn on(here: String) -> Self {
        Self { here, ..Self::default() }
    }

    /// Escondido por una pantalla completa: al volver está donde esté.
    pub fn stop_glide(&mut self) {
        self.glide = None;
        self.sliding = false;
    }
}

/// El monitor que le toca al notch ahora mismo, sin mudanza, y su
/// identificador. A quien sigue al usuario, el suyo mientras esté conectado.
pub(super) fn home(s: &Settings, here: &str, pretend: Option<Screen>) -> (MonitorInfo, String) {
    match follows(s) {
        Some(who) => window::keep_monitor(here, pretend.or_else(|| services::follow::screen_of_user(who))),
        None => window::pick_monitor(&s.monitor),
    }
}

impl App {
    /// Escucha a quien haya que seguir, o a nadie. Tras cambiar los ajustes o
    /// las pantallas.
    pub(super) fn sync_follow(&mut self) {
        let who = follows(&self.st.settings).filter(|_| window::displays().len() > 1);
        self.follow.wish.forget();
        if who != self.follow.who {
            pinfo!("follow: {who:?}");
            self.follow.who = who;
            self.follow.nap = false;
            // A medio irse, vuelve a bajar donde está.
            self.follow.glide = None;
            for t in [TIMER_FOLLOW, TIMER_FOLLOW_NAP] {
                unsafe {
                    let _ = KillTimer(self.hwnd, t);
                }
            }
            self.follow.watch = None;
            if who == Some(Follows::Work) {
                match WorkWatch::start(self.helper, self.sink.clone()) {
                    Ok(w) => self.follow.watch = Some(w),
                    Err(e) => pwarn!("follow: the active window can't be watched ({e})"),
                }
            }
            self.listen_input();
        }
        self.follow_look();
    }

    /// Apunta en Raw Input lo que haga falta ahora: el ratón para seguirlo, y
    /// los dos en reposo. Windows solo admite una ventana por aparato, así que
    /// lo comparten. Devuelve si lo consiguió.
    pub(super) fn listen_input(&mut self) -> bool {
        let f = &mut self.follow;
        let want = (f.resting || f.who == Some(Follows::Mouse) && !f.nap, f.resting);
        let mut ok = true;
        for (usage, want, now) in [(2, want.0, &mut f.raw.0), (6, want.1, &mut f.raw.1)] {
            if want != *now {
                match raw_input_sink(self.helper, usage, want) {
                    true => *now = want,
                    false => ok = false,
                }
            }
        }
        ok
    }

    pub(super) fn stop_rest_input(&mut self) {
        self.follow.resting = false;
        self.listen_input();
    }

    /// El ratón se movió. Con esto basta un rato: el temporizador vuelve a
    /// escuchar, y mira dónde acabó.
    pub(super) fn follow_mouse(&mut self) {
        if self.follow.who != Some(Follows::Mouse) || self.follow.nap {
            return;
        }
        self.follow_look();
        self.follow.nap = true;
        self.listen_input();
        unsafe {
            SetTimer(self.hwnd, TIMER_FOLLOW_NAP, services::follow::NAP_MS, None);
        }
    }

    pub(super) fn follow_nap_over(&mut self) {
        self.follow.nap = false;
        self.listen_input();
        self.follow_look();
    }

    /// La ventana activa puede haber cambiado de pantalla. Una recién abierta
    /// aún se coloca: se mira otra vez.
    pub(super) fn follow_soon(&mut self) {
        if self.follow.who.is_some() {
            self.follow_look();
            self.arm_follow(DWELL_S);
        }
    }

    fn arm_follow(&self, seconds: f64) {
        unsafe {
            SetTimer(self.hwnd, TIMER_FOLLOW, (seconds * 1000.0).ceil().max(1.0) as u32, None);
        }
    }

    /// Dónde está el usuario ahora; en otra pantalla, empieza la cuenta.
    fn follow_look(&mut self) {
        let Some(who) = self.follow.who else { return };
        let on = self.follow.pretend.or_else(|| services::follow::screen_of_user(who));
        if on.is_some_and(|on| self.follow.wish.see(on, self.monitor.screen(), clock::mono())) {
            self.arm_follow(DWELL_S);
        }
    }

    /// Lo que se está haciendo con el notch, o lo que enseña: no se va.
    fn notch_taken(&self) -> bool {
        self.expanded
            || self.planner_open
            || self.text_focus
            || self.hovering
            || self.input.down
            || self.peek.is_some()
            || self.hud.is_some()
            || self.st.drop_zone.is_some()
            || self.aside.away()
            || self.locked
    }

    fn free_to_go(&self) -> Free {
        if self.notch_taken() || !self.island.settled() || self.outgoing.is_some() {
            return Free::Busy;
        }
        // Un arrastre (también hacia el notch), un menú o un recorte.
        let held = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
        if held || self.others_menu() || services::fullscreen::snipping() {
            return Free::NotYet;
        }
        Free::Yes
    }

    /// Se muda, si ya toca y aún hace falta.
    pub(super) fn follow_step(&mut self) {
        if self.follow.glide.is_some() {
            return;
        }
        self.follow_look();
        let mut wish = std::mem::take(&mut self.follow.wish);
        let step = wish.step(clock::mono(), || self.free_to_go());
        self.follow.wish = wish;
        match step {
            Step::Stay => {}
            Step::Wait(s) => self.arm_follow(s),
            Step::Go(to) => self.follow_go(to),
        }
    }

    /// Tras cada frame: lo que esperaba a que el notch acabara.
    pub(super) fn follow_after_frame(&mut self) {
        if self.follow.wish.parked() && !self.notch_taken() && self.island.settled() {
            self.follow_step();
        }
    }

    fn follow_go(&mut self, to: Screen) {
        let Some((m, _)) = window::monitor_on(to) else { return };
        // Bajo un juego o un vídeo no se vería: mejor donde está. Al acabar
        // avisan el shell, el ratón o la ventana que quede delante.
        if services::fullscreen::covers(m.handle) {
            return;
        }
        if self.fullscreen {
            // Escondido no hay nada que subir.
            return self.go_to(to);
        }
        self.follow.glide = Some(Glide::Leaving(to));
        self.follow.sliding = true;
        self.follow.blank = false;
        self.request_frame();
    }

    pub(super) fn gliding(&self) -> bool {
        self.follow.glide.is_some()
    }

    /// Durante la mudanza no queda nada a la vista.
    pub(super) fn glide_geom(&self, g: Geom) -> Geom {
        if self.gliding() {
            Geom::new(g.w, 0.0, 0.0)
        } else {
            g
        }
    }

    /// Dónde va el contenido del notch cerrado: al mudarse sube y baja entero,
    /// pegado al borde de abajo.
    pub(super) fn closed_lay(&self, mode: &Mode, body: Rect) -> Rect {
        if !self.follow.sliding || !matches!(mode, Mode::Closed | Mode::Rest) {
            return body;
        }
        let h = geom_for_mode(mode, &self.st, false).h;
        Rect::new(body.x, body.bottom() - h, body.w, h)
    }

    /// Un paso de la mudanza, antes de colocar la ventana de este frame.
    pub(super) fn glide_step(&mut self) {
        let Some(glide) = self.follow.glide else {
            self.follow.sliding &= !self.island.settled();
            return;
        };
        if self.notch_taken() || self.fullscreen {
            // Se abrió, o salió un aviso: sigue desde donde está.
            self.follow.glide = None;
            return self.follow_look();
        }
        match glide {
            Glide::Leaving(to) if self.follow.blank => self.go_to(to),
            Glide::Leaving(_) => {
                if self.island.current().h < GONE {
                    self.snap_away();
                    self.follow.blank = true;
                }
            }
            Glide::Arriving(until) => {
                let glass = self.glass_running() && !self.st.settings.hidden() && !self.gfx.glass_has_copy();
                if !glass || clock::mono() >= until {
                    self.follow.glide = None;
                    // Aquí puede haber otra ventana "siempre encima".
                    self.raise();
                    self.follow_look();
                }
            }
        }
    }

    fn snap_away(&mut self) {
        let mode = self.mode.clone();
        let g = self.geom_for(&mode);
        self.island.snap(g);
    }

    /// Ya no se ve: su ventana pasa a `to`, con la escala de esa pantalla.
    fn go_to(&mut self, to: Screen) {
        self.follow.glide = None;
        self.follow.blank = false;
        let Some((m, id)) = window::monitor_on(to) else { return };
        self.follow.here = id;
        self.put_on(m);
        let covered = self.fullscreen_watch.as_ref().and_then(|w| w.recheck_at(m.handle));
        if let Some(on) = covered.filter(|on| *on != self.fullscreen) {
            self.follow.unseen = !on;
            self.set_fullscreen(on);
            self.follow.unseen = false;
        }
        if !self.fullscreen {
            self.follow.glide = Some(Glide::Arriving(clock::mono() + GLASS_WAIT_S));
            self.follow.sliding = true;
            self.snap_away();
        }
        self.request_frame();
    }

    /// Pasa a ese monitor y a su escala; el próximo frame lo dibuja allí.
    pub(super) fn put_on(&mut self, m: MonitorInfo) {
        if m != self.monitor {
            pinfo!("monitor: {:?} dpi {}", m.rect, m.dpi);
            self.monitor = m;
            self.gfx.drop_frozen_glass();
            self.set_dpi(m.dpi);
        }
        self.glass.moved_to(m.handle);
        if let Some(w) = &self.fullscreen_watch {
            w.set_monitor(m.handle);
        }
        // La frecuencia también puede haber cambiado (60 <-> 144 Hz).
        self.clock.set_monitor(m.handle);
    }
}
