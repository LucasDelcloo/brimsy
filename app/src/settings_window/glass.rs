//! HyperGlass detrás de la Configuración, cuando Rusty Files lo lleva en sus
//! ventanas. Lo pinta su propia biblioteca (`rf-glass`), en una capa por
//! encima de lo que esta ventana dibuja con GDI. Por eso, con cristal, el
//! contenido va en otra capa, delante de la suya. Debajo queda el color liso
//! de la ventana: si el cristal falta o falla, se ve ese, nunca un agujero.

use crate::gfx::{Gfx, MadeDevice, TopLayer};
use notchi_core::rusty_skin::HyperGlass;
use rf_glass::GlassState;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SetForegroundWindow};

/// Lo más que la ventana espera tapada a que el cristal esté pintado; lo
/// mismo que Rusty Files.
const HIDDEN: Duration = Duration::from_millis(300);
/// Lo más que se espera a la tarjeta gráfica.
const PATIENCE: Duration = Duration::from_secs(4);

pub struct Glass {
    hwnd: HWND,
    /// La tarjeta gráfica la abre un hilo: cargar su controlador tarda.
    device: Option<Receiver<windows::core::Result<MadeDevice>>>,
    layer: Option<TopLayer>,
    /// Abierta pero tapada: si no, se vería lisa un momento.
    cloaked: bool,
    since: Instant,
}

/// Qué falta para que el cristal se vea.
pub enum Step {
    Wait,
    /// La capa del contenido acaba de llegar: hay que pintarla.
    Paint,
    Done,
    Failed(String),
}

impl Glass {
    pub fn start(hwnd: HWND, dark: bool, look: HyperGlass) -> Result<Self, String> {
        let id = hwnd.0 as isize;
        set_look(look);
        let cloaked = !unsafe { IsWindowVisible(hwnd) }.as_bool();
        if cloaked {
            rf_glass::set_opening(id, true);
            cloak(hwnd, true);
        }
        // Desde aquí, soltar `glass` lo deja todo como estaba.
        let mut glass = Self {
            hwnd,
            device: None,
            layer: None,
            cloaked,
            since: Instant::now(),
        };
        if !rf_glass::attach(id, dark) {
            return Err(match rf_glass::state(id) {
                GlassState::Failed(why) => why,
                other => format!("{other:?}"),
            });
        }
        glass.device = Some(crate::gfx::device_on_thread().map_err(|e| e.to_string())?);
        Ok(glass)
    }

    pub fn follow(&self, dark: bool, look: HyperGlass) {
        set_look(look);
        rf_glass::set_dark(self.hwnd.0 as isize, dark);
    }

    /// La ventana acaba de mostrarse.
    pub fn shown(&self) {
        rf_glass::shown(self.hwnd.0 as isize);
    }

    pub fn step(&mut self) -> Step {
        let running = match rf_glass::state(self.hwnd.0 as isize) {
            GlassState::Running => true,
            GlassState::Starting => false,
            GlassState::Failed(why) => return Step::Failed(why),
            GlassState::Off => return Step::Failed("off".into()),
        };
        if let Some(rx) = &self.device {
            let made = match rx.try_recv() {
                Ok(made) => made.and_then(|d| unsafe { TopLayer::new(self.hwnd, d) }),
                Err(TryRecvError::Empty) if self.since.elapsed() < PATIENCE => return self.wait(),
                Err(_) => return Step::Failed("no graphics device".into()),
            };
            match made {
                Ok(layer) => {
                    crate::pdebug!("settings: glass layer after {} ms", self.since.elapsed().as_millis());
                    self.layer = Some(layer);
                }
                Err(e) => return Step::Failed(e.to_string()),
            }
            self.device = None;
            return Step::Paint;
        }
        if !self.layer.as_ref().is_some_and(TopLayer::painted) {
            return self.wait();
        }
        if running {
            if self.cloaked {
                crate::pdebug!("settings: glass after {} ms", self.since.elapsed().as_millis());
            }
            self.reveal();
        } else {
            self.wait();
        }
        // Ya a la vista, el cristal sale solo cuando pueda: detrás de otra
        // ventana no pinta, y entonces no hay a qué esperar.
        if self.cloaked {
            Step::Wait
        } else {
            Step::Done
        }
    }

    fn wait(&mut self) -> Step {
        if self.since.elapsed() >= HIDDEN {
            self.reveal();
        }
        Step::Wait
    }

    /// Enseña el último frame de `gfx`. `false`: aún no hay capa.
    pub fn show(&mut self, gfx: &Gfx) -> windows::core::Result<bool> {
        match &mut self.layer {
            Some(layer) => unsafe { layer.show(gfx) }.map(|()| true),
            None => Ok(false),
        }
    }

    fn reveal(&mut self) {
        if std::mem::take(&mut self.cloaked) {
            rf_glass::set_opening(self.hwnd.0 as isize, false);
            cloak(self.hwnd, false);
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        rf_glass::detach(self.hwnd.0 as isize);
        self.reveal();
    }
}

fn set_look(look: HyperGlass) {
    let d = rf_glass::LookParams::DEFAULT;
    let or = |v: Option<u8>, d: f32| v.map_or(d, f32::from);
    rf_glass::set_look(rf_glass::LookParams {
        frost: or(look.frost, d.frost),
        tint: or(look.tint, d.tint),
        refraction: or(look.refraction, d.refraction),
        saturation: or(look.saturation, d.saturation),
    });
}

fn cloak(hwnd: HWND, on: bool) {
    let on = BOOL::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &on as *const BOOL as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}
