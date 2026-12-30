//! La fila de la barra de tareas a lo ancho de la pantalla, en su
//! ventana, por debajo del notch. Siempre a la vista reserva su sitio, como una
//! barra de tareas; si se esconde, queda una raya que baja al llevar el puntero
//! al borde. Lo que abre lo abre el notch.
//!
//! Por software y solo cuando algo suyo cambia: quieta no gasta nada.

use crate::gfx::Gfx;
use crate::pages::taskbar;
use crate::state::AppState;
use crate::ui::{CursorKind, Hit, Input, MouseButton, Ui};
use crate::window::{self, MonitorInfo};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::look::Look;
use notchi_core::settings::TopBar as Mode;
use notchi_core::wave::Wave;
use windows::core::Result;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lo que mide la barra (dp): como el notch cerrado, que cuelga de ella.
const H: f32 = 30.0;
/// Bajo ella, el hueco transparente donde salen los rótulos.
const TIPS_H: f32 = 32.0;
/// Escondida, la raya que queda.
const LINE: f32 = 2.0;
/// La raya no llega a la esquina derecha: ahí se cierran las ventanas
/// maximizadas.
const CORNER: f32 = 150.0;
/// Lo que ocupa la fila a la izquierda y a la derecha de la barra.
const SIDES: (f32, f32) = (225.0, 330.0);
const IN_S: f64 = 0.22;
const OUT_S: f64 = 0.18;
/// Lo que el puntero espera en el borde para que baje, y lo que tarda en irse.
const DWELL_MS: u32 = 120;
const LEAVE_MS: u32 = 450;

const TIMER_FRAME: usize = 1;
const TIMER_SHOW: usize = 2;
const TIMER_HIDE: usize = 3;
const FRAME_MS: u32 = 10;
const WM_MOUSELEAVE: u32 = 0x02A3;

pub struct TopBar {
    hwnd: HWND,
    gfx: Gfx,
    mode: Mode,
    monitor: MonitorInfo,
    scale: f32,
    top: i32,
    input: Input,
    hits: Vec<Hit>,
    wave: Wave,
    /// Cuánto se ve (0 a 1), y desde cuándo va hacia `out`.
    from: f32,
    since: f64,
    out: bool,
    tracking: bool,
    /// Lo último que enseñó: con lo mismo no se repinta.
    shows: String,
    fullscreen: bool,
    reserved: bool,
    simulate: bool,
}

/// Lo que cambia el dibujo de la barra sin que nadie la toque.
fn what_it_shows(st: &AppState) -> String {
    let s = &st.settings;
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {} {} {:?} {:?} {:?} {:?}",
        (st.local.day, st.local.hour, st.local.minute),
        st.volume,
        st.power,
        st.online,
        st.wifi_name,
        st.panel,
        st.notes_waiting(),
        s.dnd,
        (s.taskbar_search, s.time_format, st.battery_style()),
        st.dock_row.as_ref().map(|r| &r.buttons),
        crate::pages::panels::in_use(st),
        st.mic_dot(),
    )
}

/// Cuánto se ve a los `t` segundos de empezar a salir (`out`) o a irse, desde
/// `from`: rápido al principio y suave al llegar.
fn shown_at(from: f32, out: bool, t: f64) -> f32 {
    let k = (t / if out { IN_S } else { OUT_S }).clamp(0.0, 1.0) as f32;
    let eased = 1.0 - (1.0 - k).powi(3);
    from + (if out { 1.0 } else { 0.0 } - from) * eased
}

impl TopBar {
    pub fn open(mode: Mode, monitor: MonitorInfo, dpi: f32, simulate: bool) -> Result<Self> {
        let hwnd = window::create_bar_window()?;
        let out = mode == Mode::Always;
        Ok(Self {
            hwnd,
            gfx: Gfx::software(dpi, hwnd)?,
            mode,
            monitor,
            scale: dpi / 96.0,
            top: 0,
            input: Input::default(),
            hits: Vec::new(),
            wave: Wave::default(),
            from: if out { 1.0 } else { 0.0 },
            since: 0.0,
            out,
            tracking: false,
            shows: String::new(),
            fullscreen: false,
            reserved: false,
            simulate,
        })
    }

    /// La coloca, con el aspecto del notch, y la pinta si algo cambió.
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        st: &AppState,
        mode: Mode,
        monitor: MonitorInfo,
        dpi: f32,
        look: Look,
        accent: Option<Color>,
        font: Option<&str>,
        fullscreen: bool,
    ) {
        let moved = (monitor.rect, monitor.dpi) != (self.monitor.rect, self.monitor.dpi) || dpi != self.scale * 96.0;
        let first = self.shows.is_empty();
        if mode != self.mode {
            self.mode = mode;
            self.go(mode == Mode::Always);
        }
        self.monitor = monitor;
        self.scale = dpi / 96.0;
        self.gfx.set_dpi(dpi);
        self.gfx.set_look(look);
        self.gfx.set_accent(accent);
        self.gfx.set_font(font);
        if first || moved || (mode == Mode::Always) != self.reserved {
            self.reserve(mode == Mode::Always);
        }
        let top = monitor.top();
        let shows = format!("{} {look:?} {accent:?} {font:?}", what_it_shows(st));
        if first || moved || top != self.top || shows != self.shows {
            self.top = top;
            self.shows = shows;
            self.soon();
        }
        if first || fullscreen != self.fullscreen {
            self.fullscreen = fullscreen;
            unsafe {
                let _ = ShowWindow(self.hwnd, if fullscreen { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }

    /// Se ve, y un notch de `half` dp a cada lado de `center` (px) no la tapa.
    pub fn clear_of(&self, center: i32, half: f32) -> bool {
        let r = self.monitor.rect;
        let dp = |px: i32| px as f32 / self.scale;
        self.out && !self.fullscreen && dp(center - r.left) - half >= SIDES.0 && dp(r.right - center) - half >= SIDES.1
    }

    /// Por debajo del notch, y los dos por encima de lo demás.
    pub fn stay_under(&self, notch: HWND) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, notch, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn data(&self) -> APPBARDATA {
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: WM_APP + 40,
            uEdge: ABE_TOP,
            ..Default::default()
        }
    }

    /// Las ventanas maximizadas empiezan debajo de la barra, o recuperan ese
    /// sitio. Una prueba no mueve las ventanas de nadie.
    fn reserve(&mut self, on: bool) {
        if self.simulate {
            self.reserved = on;
            return;
        }
        let mut d = self.data();
        unsafe {
            if self.reserved {
                SHAppBarMessage(ABM_REMOVE, &mut d);
                window::set_reserved_top(0);
            }
            self.reserved = on;
            if !on || SHAppBarMessage(ABM_NEW, &mut d) == 0 {
                return;
            }
            let h = (H * self.scale).round() as i32;
            d.rc = self.monitor.rect;
            d.rc.bottom = d.rc.top + h;
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.bottom = d.rc.top + h;
            // Antes que el sitio: los avisos de Windows llegan mientras se pide.
            window::set_reserved_top(h);
            SHAppBarMessage(ABM_SETPOS, &mut d);
        }
    }

    /// Explorer empezó de nuevo y ya no sabe de la barra: se le pide otra vez
    /// su sitio.
    pub fn explorer_back(&mut self) {
        if self.reserved {
            self.reserve(true);
        }
    }

    /// Un frame dentro de un momento, uno por muchos que se pidan.
    fn soon(&self) {
        unsafe {
            SetTimer(self.hwnd, TIMER_FRAME, FRAME_MS, None);
        }
    }

    fn shown(&self, now: f64) -> f32 {
        if self.input.calm {
            return if self.out { 1.0 } else { 0.0 };
        }
        shown_at(self.from, self.out, now - self.since)
    }

    /// Baja o se recoge desde donde esté.
    fn go(&mut self, out: bool) {
        if out != self.out {
            let now = crate::clock::mono();
            (self.from, self.since, self.out) = (self.shown(now), now, out);
            self.soon();
            // Se irá sola aunque el puntero no llegue a entrar.
            if out && self.mode == Mode::AutoHide {
                unsafe { SetTimer(self.hwnd, TIMER_HIDE, LEAVE_MS, None) };
            }
        }
    }

    fn pointer_on_it(&self) -> bool {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let r = self.monitor.rect;
        let h = (H * self.scale) as i32;
        (r.left..r.right).contains(&p.x) && (self.top..self.top + h).contains(&p.y)
    }

    fn paint(&mut self, st: &mut AppState, calm: bool) {
        let now = crate::clock::mono();
        self.input.calm = calm;
        let shown = self.shown(now);
        let (w, h) = (
            self.monitor.rect.right - self.monitor.rect.left,
            ((H + TIPS_H) * self.scale).ceil() as i32,
        );
        if let Err(e) = self.gfx.set_surface(w, h) {
            return crate::pwarn!("top bar: no surface ({e})");
        }
        let width = w as f32 / self.scale;
        let full = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        self.hits.clear();
        let mut again = self.from != shown && (shown - if self.out { 1.0 } else { 0.0 }).abs() > 0.001;
        match self.gfx.begin(full) {
            Ok(mut c) => {
                if shown <= 0.0 {
                    c.fill_rect(Rect::new(0.0, 0.0, width - CORNER, LINE), palette::ISLAND);
                } else {
                    let r = Rect::new(0.0, (shown - 1.0) * (H - LINE), width, H);
                    c.fill_rect(r, palette::ISLAND);
                    let edge = Rect::new(0.0, r.bottom() - 1.0, width, 1.0);
                    let border = c.look().border;
                    c.fill_rect(edge, border);
                    let mut ui = Ui::new(&mut c, &mut self.input, &mut self.hits, now);
                    taskbar::draw(&mut ui, st, r, r.center().y, &mut self.wave);
                    crate::tips::draw(&mut ui, Rect::new(0.0, 0.0, width, H + TIPS_H));
                    again |= ui.anim_requested() || ui.repaint_requested() || ui.live_fps().is_some();
                }
            }
            Err(e) => crate::pwarn!("top bar: begin failed ({e})"),
        }
        let done = self.gfx.end().and_then(|()| self.gfx.present(self.monitor.rect.left, self.top));
        if let Err(e) = done {
            crate::pwarn!("top bar: frame failed ({e})");
        }
        self.input.end_frame();
        if again {
            self.soon();
        }
    }

    fn at(&self, lp: LPARAM) -> Point {
        let px = |v: isize| (v & 0xffff) as u16 as i16 as f32 / self.scale;
        Point::new(px(lp.0), px(lp.0 >> 16))
    }

    fn hit(&self, p: Point) -> Option<u64> {
        self.hits.iter().rev().find(|h| h.rect.contains(p)).map(|h| h.id)
    }

    /// Un mensaje de su ventana. Los clics quedan en las órdenes de `st`.
    pub fn handle(&mut self, st: &mut AppState, calm: bool, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let done = Some(LRESULT(0));
        match msg {
            WM_TIMER => {
                unsafe {
                    let _ = KillTimer(self.hwnd, wp.0);
                }
                match wp.0 {
                    TIMER_FRAME => self.paint(st, calm),
                    TIMER_SHOW if self.pointer_on_it() => self.go(true),
                    // Con el puntero encima, o un panel suyo abierto, espera.
                    TIMER_HIDE if self.mode == Mode::AutoHide => {
                        if self.pointer_on_it() || st.panel.is_some() {
                            unsafe { SetTimer(self.hwnd, TIMER_HIDE, LEAVE_MS, None) };
                        } else {
                            self.go(false);
                        }
                    }
                    _ => {}
                }
                done
            }
            WM_MOUSEMOVE => {
                if !self.tracking {
                    self.tracking = true;
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut t);
                    }
                    if !self.out {
                        unsafe { SetTimer(self.hwnd, TIMER_SHOW, DWELL_MS, None) };
                    }
                }
                self.input.mouse = Some(self.at(lp));
                if self.out {
                    self.soon();
                }
                done
            }
            WM_MOUSELEAVE => {
                self.tracking = false;
                self.input.mouse = None;
                self.input.down = false;
                self.input.pressed_id = None;
                if self.mode == Mode::AutoHide {
                    unsafe { SetTimer(self.hwnd, TIMER_HIDE, LEAVE_MS, None) };
                }
                self.soon();
                done
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let p = self.at(lp);
                self.input.mouse = Some(p);
                self.input.down = true;
                self.input.just_pressed = true;
                self.input.pressed_id = self.hit(p);
                self.go(true);
                self.soon();
                done
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let id = self.hit(self.at(lp));
                if msg == WM_RBUTTONUP {
                    self.input.clicked = id.map(|id| (id, MouseButton::Right));
                } else if id.is_some() && id == self.input.pressed_id {
                    self.input.clicked = id.map(|id| (id, MouseButton::Left));
                }
                self.input.down = false;
                self.input.pressed_id = None;
                // Ya, y no al próximo frame: la app atiende lo que se pidió.
                self.paint(st, calm);
                done
            }
            WM_MOUSEWHEEL => {
                self.input.wheel += ((wp.0 >> 16) & 0xffff) as u16 as i16 as f32 / WHEEL_DELTA as f32;
                self.paint(st, calm);
                done
            }
            WM_SETCURSOR => {
                let over = self.input.mouse.and_then(|p| self.hits.iter().rev().find(|h| h.rect.contains(p)));
                let id = match over.map(|h| h.cursor) {
                    Some(CursorKind::Hand) => IDC_HAND,
                    Some(CursorKind::Text) => IDC_IBEAM,
                    _ => IDC_ARROW,
                };
                unsafe {
                    if let Ok(c) = LoadCursorW(None, id) {
                        SetCursor(c);
                    }
                }
                Some(LRESULT(1))
            }
            WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
            _ => None,
        }
    }
}

impl Drop for TopBar {
    fn drop(&mut self) {
        if self.reserved {
            self.reserve(false);
        }
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_turn_back_halfway() {
        assert_eq!(shown_at(0.0, true, 0.0), 0.0);
        assert_eq!(shown_at(0.0, true, 1.0), 1.0);
        let half = shown_at(0.0, true, 0.08);
        assert!((0.3..0.9).contains(&half), "{half}");
        assert_eq!(shown_at(half, false, 0.0), half, "se va desde donde estaba");
        assert_eq!(shown_at(half, false, 1.0), 0.0);
    }
}
