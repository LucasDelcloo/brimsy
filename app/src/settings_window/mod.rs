//! La ventana de ajustes (spec de ajustes, 5; D106): una ventana normal de
//! Windows con aire de iOS, dibujada con el mismo `Ui` que el notch pero por
//! software, a un DIB que se copia en `WM_PAINT`. Una sola; cerrada no deja
//! nada (su `Gfx` y su ventana se sueltan con ella). Sigue el modo claro u
//! oscuro de Windows. Sobre el cristal de Rusty Files (`glass`), el DIB va a
//! una capa de DirectComposition y la barra de título es suya (`frame`). No guarda nada por su cuenta: cada cambio sale de
//! `paint` como unos ajustes nuevos que la app aplica (`App::apply_settings`).

mod controls;
pub mod frame;
mod glass;
pub mod guide;
mod search;
mod sections;
mod sidebar;

use crate::gfx::{Gfx, TextStyle, Weight};
use crate::icons::Icon;
use crate::scroll_bar::ScrollBar;
use crate::ui::{CursorKind, Hit, Input, MouseButton, Ui};
use crate::window::{displays, Display, MonitorInfo, SETTINGS_CLASS};
pub use sections::kind_name;

use controls::{Ctl, CtlKey};
use notchi_core::geom::{Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::rusty_skin::{Material, Skin};
use notchi_core::scroll_bar::Extent;
use notchi_core::settings::Settings;
use notchi_core::settings_layout::clamp_scroll;
use notchi_core::settings_page::{reading, stack, Glide};
use notchi_core::settings_theme::{colors, SettingsColors};
use notchi_core::t;
use sidebar::Land;
use windows::core::{w, Result};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromWindow, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// En cuánto entra el fondo sobre el material, desde la barra de título (dp).
const WASH_IN: f32 = 72.0;
/// Tamaño inicial y mínimo de la ventana (dp).
const SIZE: (f32, f32) = (880.0, 600.0);
/// Si las secciones no caben en la columna izquierda, se desplaza.
const MIN: (f32, f32) = (700.0, 480.0);
/// Columna izquierda.
const SIDEBAR_W: f32 = notchi_core::settings_layout::SIDEBAR_W;
/// La esquina de la página sobre el cristal (dp).
const PANEL_R: f32 = 8.0;
/// Lo que baja el panel por cada paso de la rueda (dp).
const WHEEL_STEP: f32 = 48.0;
/// Lo ancho que es donde se coge la barra de desplazamiento, en el margen.
const BAR_W: f32 = 16.0;
/// Temporizador de las animaciones (interruptores, cambio de sección).
const TIMER_ANIM: usize = 1;
/// El de esperar al cristal de Rusty Files, mientras arranca.
const TIMER_GLASS: usize = 2;
/// El que acaba el elogio de la guía, una vez.
const TIMER_GUIDE: usize = 3;
const GLASS_MS: u32 = 15;
/// `DWMWA_USE_IMMERSIVE_DARK_MODE`: barra de título oscura.
const DWMWA_DARK: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
/// `DWMWA_BORDER_COLOR` y `DWMWA_CAPTION_COLOR` (Windows 11; en Windows 10 no
/// hacen nada): el borde y la barra de título son los de la ventana, aunque
/// Windows ponga ahí su color de énfasis.
const DWMWA_BORDER: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(34);
const DWMWA_CAPTION: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(35);
const DWMWA_TITLE_TEXT: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(36);
/// `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 22H2; antes no existe y la ventana
/// se queda opaca).
const DWMWA_MATERIAL: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
/// `DWMWA_COLOR_NONE`: la barra de título deja ver el material. Con el color
/// de serie saldría el énfasis de Windows, si está puesto en las barras.
const COLOR_NONE: u32 = 0xFFFF_FFFE;
/// No lo exporta windows-rs 0.58.
const WM_MOUSELEAVE: u32 = 0x02A3;

const TITLE: Text = Text::new("Configuración", "Settings");

/// Las secciones de la columna izquierda (spec de ajustes, 5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Display,
    Appearance,
    /// El tamaño y lo que enseña el notch cerrado.
    Shape,
    /// La fila de arriba como barra de tareas.
    Taskbar,
    Clock,
    Hiding,
    Pages,
    /// No molestar: lo primero de los avisos.
    Notices,
    /// Los avisos de los programas y los recortes.
    AppNotices,
    /// Los del PC y sus dispositivos.
    PcNotices,
    NoticeSound,
    /// Volumen, brillo y teclas.
    Huds,
    Breaks,
    Agents,
    /// Lo que enseña la página Agentes.
    AgentPage,
    /// De qué avisan los ayudantes, y la mascota que los imita.
    AgentNotices,
    /// La batería de los dispositivos (spec de dispositivos, 6.3).
    Devices,
    Mascot,
    Music,
    Pomodoro,
    Water,
    Shelf,
    Clipboard,
    Todo,
    /// Los calendarios del usuario y el aviso antes de una cita.
    Calendar,
    About,
    /// Lo nuevo de esta versión.
    News,
    Shortcuts,
}

impl Section {
    #[allow(dead_code)]
    pub const ALL: [Section; 29] = [
        Section::General,
        Section::Hiding,
        Section::Shortcuts,
        Section::Display,
        Section::Appearance,
        Section::Shape,
        Section::Taskbar,
        Section::Clock,
        Section::Pages,
        Section::Notices,
        Section::AppNotices,
        Section::PcNotices,
        Section::NoticeSound,
        Section::Huds,
        Section::Breaks,
        Section::Agents,
        Section::AgentPage,
        Section::AgentNotices,
        Section::Devices,
        Section::Mascot,
        Section::Music,
        Section::Pomodoro,
        Section::Water,
        Section::Shelf,
        Section::Todo,
        Section::Calendar,
        Section::Clipboard,
        Section::About,
        Section::News,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::General => t!("General", "General"),
            Section::Shortcuts => t!("Atajos de teclado", "Shortcuts"),
            Section::Display => t!("Pantalla", "Display"),
            Section::Appearance => t!("Apariencia", "Appearance"),
            Section::Shape => t!("Tamaño y contenido", "Size and content"),
            Section::Taskbar => t!("Barra de tareas", "Taskbar"),
            Section::Clock => t!("Fecha y hora", "Date and time"),
            Section::Hiding => t!("Ocultar el notch", "Hide the notch"),
            Section::Pages => t!("Páginas", "Pages"),
            Section::Notices => t!("Avisos y HUD", "Notifications and HUD"),
            Section::AppNotices => t!("Programas y recortes", "Apps and snips"),
            Section::PcNotices => t!("PC y dispositivos", "PC and devices"),
            Section::NoticeSound => t!("Sonido", "Sound"),
            Section::Huds => t!("Volumen y teclas", "Volume and keys"),
            Section::Breaks => t!("Pausas", "Breaks"),
            Section::Agents => t!("Ayudantes de IA", "AI helpers"),
            Section::AgentPage => t!("Agentes", "Agents"),
            Section::AgentNotices => t!("Avisos y mascota", "Notices and mascot"),
            Section::Devices => t!("Dispositivos", "Devices"),
            Section::Mascot => t!("Mascota", "Mascot"),
            Section::Music => t!("Música y vídeo", "Music & video"),
            Section::Pomodoro => "Pomodoro",
            Section::Water => t!("Agua", "Water"),
            Section::Shelf => t!("Estante", "Shelf"),
            Section::Clipboard => t!("Portapapeles", "Clipboard"),
            Section::Todo => t!("Tareas", "Tasks"),
            Section::Calendar => t!("Calendario", "Calendar"),
            Section::About => t!("Acerca de", "About"),
            Section::News => t!("Novedades", "What's new"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Gear,
            Section::Shortcuts => Icon::Keyboard,
            Section::Display => Icon::Monitor,
            Section::Appearance => Icon::Palette,
            Section::Shape => Icon::Expand,
            Section::Taskbar => Icon::Windows,
            Section::Clock => Icon::Clock,
            Section::Hiding => Icon::Collapse,
            Section::Pages => Icon::Copy,
            Section::Notices => Icon::Bell,
            Section::AppNotices => Icon::Scissors,
            Section::PcNotices => Icon::Laptop,
            Section::NoticeSound => Icon::Volume,
            Section::Huds => Icon::Sun,
            Section::Breaks => Icon::Coffee,
            Section::Agents => Icon::Sparkle,
            Section::AgentPage => Icon::Activity,
            Section::AgentNotices => Icon::Lyrics,
            Section::Devices => Icon::Devices,
            Section::Mascot => Icon::Face,
            Section::Music => Icon::Music,
            Section::Pomodoro => Icon::Timer,
            Section::Water => Icon::Drop,
            Section::Shelf => Icon::Tray,
            Section::Clipboard => Icon::Clipboard,
            Section::Todo => Icon::ListChecks,
            Section::Calendar => Icon::Calendar,
            Section::About => Icon::Info,
            Section::News => Icon::File,
        }
    }
}

/// Los colores de la ventana, con los de Rusty Files si se sigue su skin
/// (D157). `Ctl` los quiere `'static`: cada juego se guarda una vez (unos
/// doscientos bytes) y se reutiliza; solo crece si el usuario va cambiando de
/// tema.
fn colors_with(dark: bool, skin: Option<&Skin>, behind: Material) -> &'static SettingsColors {
    let base = colors(dark);
    let Some(skin) = skin.filter(|s| s.dark == dark) else { return base };
    let want = notchi_core::rusty_skin::settings_colors(base, skin, behind);
    static KEPT: std::sync::Mutex<Vec<&'static SettingsColors>> = std::sync::Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = kept.iter().find(|c| ***c == want) {
        return c;
    }
    let c: &'static SettingsColors = Box::leak(Box::new(want));
    kept.push(c);
    c
}

/// Si la ventana va en oscuro: como Rusty Files si se sigue su skin.
fn wants_dark(simulate: bool, skin: Option<&Skin>) -> bool {
    skin.map_or_else(|| windows_dark(simulate), |s| s.dark)
}

/// Si la ventana va en oscuro: el tema de Rusty Files si fija uno (oscuro y
/// negro, oscuro; D149) y si no, el modo de Windows para las apps
/// (`AppsUseLightTheme` = 0). Con `STABAR_SIMULATE=1`,
/// `STABAR_THEME=light|dark` lo fuerza (pruebas).
pub fn windows_dark(simulate: bool) -> bool {
    if simulate {
        match std::env::var("STABAR_THEME").as_deref() {
            Ok("dark") => return true,
            Ok("light") => return false,
            _ => {}
        }
    }
    if !simulate {
        if let Some(dark) = crate::addon::rusty_files_setting("theme").and_then(|t| notchi_core::addon::theme_is_dark(&t)) {
            return dark;
        }
    }
    let mut value = 1u32;
    let mut size = 4u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    ok.is_ok() && value == 0
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    gfx: Gfx,
    input: Input,
    /// La primera mitad de un emoji, hasta que llega la otra.
    high_surrogate: Option<u16>,
    /// El cursor del campo enfocado, para la ventana del IME.
    ime_caret: Option<Rect>,
    hits: Vec<Hit>,
    section: Section,
    sidebar: sidebar::Sidebar,
    dark: bool,
    /// La skin de Rusty Files, si el notch la sigue (D157).
    skin: Option<Skin>,
    /// El material que hay detrás: el de Rusty Files, si se puede.
    behind: Material,
    /// El cristal de Rusty Files, si es ese.
    glass: Option<glass::Glass>,
    /// El cristal falló: en su lugar va el acrílico, hasta que se elija otro
    /// material o se vuelva a abrir la ventana.
    no_glass: bool,
    /// La escala del monitor; el texto de Rusty Files la multiplica.
    dpi: f32,
    simulate: bool,
    tracking: bool,
    ctl: Ctl,
    /// Las teclas del atajo recién elegido siguen pulsadas.
    settling: bool,
    /// Los ajustes provisionales del último pintado (D133).
    preview: Option<Settings>,
    /// Cuánto se ha desplazado la página (dp): todas las secciones del grupo
    /// de `section`, una debajo de otra.
    scroll: f32,
    /// El alto de la página en el último frame: la rueda se acota con él
    /// antes de dibujar (D117).
    content_h: f32,
    bar: ScrollBar,
    /// Por dónde iba la lista de Páginas al abrir una de las suyas.
    list_scroll: f32,
    /// Hacia dónde se desliza: la sección, y cuánto más abajo de su título.
    going: Option<(Section, f32, Glide)>,
    /// El primer control de `section`, por su orden en la página.
    first: usize,
    /// El botón de restablecer la sección, y lo que hace falta para deshacer.
    reset: sections::reset::Reset,
    /// Los monitores conectados (se releen con `WM_DISPLAYCHANGE`).
    displays: Vec<Display>,
    /// Los dispositivos con batería que ve la app (`set_devices`).
    devices: Vec<notchi_core::devices::Device>,
    search: search::Search,
    /// El foco del teclado acaba de moverse: el panel se desplaza hasta él.
    focus_moved: bool,
    /// Se está usando el teclado: con el foco en la lista de secciones, la
    /// elegida lleva el anillo. Un clic lo quita.
    keyboard: bool,
    /// La guía, mientras se ve.
    guide: Option<guide::Coach>,
}

impl SettingsWindow {
    /// Crea la ventana centrada en el monitor del notch y la trae al frente.
    pub fn open(monitor: &MonitorInfo, simulate: bool, skin: Option<Skin>) -> Result<Self> {
        let text = skin.as_ref().map_or(1.0, |s| s.text);
        let s = monitor.dpi as f32 / 96.0 * text;
        let r = monitor.work;
        let w = ((SIZE.0 * s) as i32).min(r.right - r.left);
        let h = ((SIZE.1 * s) as i32).min(r.bottom - r.top);
        let x = r.left + ((r.right - r.left) - w) / 2;
        let y = r.top + ((r.bottom - r.top) - h) / 2;
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                SETTINGS_CLASS,
                w!("Brimsy"),
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                w,
                h,
                None,
                None,
                GetModuleHandleW(None)?,
                None,
            )?
        };
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let mut gfx = Gfx::software(dpi as f32 * text, hwnd)?;
        gfx.set_font(skin.as_ref().and_then(|s| s.font.as_deref()));
        let mut win = Self {
            hwnd,
            gfx,
            input: Input::default(),
            high_surrogate: None,
            ime_caret: None,
            hits: Vec::new(),
            section: Section::General,
            sidebar: Default::default(),
            dark: wants_dark(simulate, skin.as_ref()),
            skin,
            behind: Material::Solid,
            glass: None,
            no_glass: false,
            dpi: dpi as f32,
            simulate,
            tracking: false,
            ctl: Ctl::default(),
            settling: false,
            preview: None,
            scroll: 0.0,
            list_scroll: 0.0,
            content_h: 0.0,
            bar: Default::default(),
            going: None,
            first: 0,
            reset: Default::default(),
            displays: displays(),
            devices: Vec::new(),
            search: Default::default(),
            focus_moved: false,
            keyboard: false,
            guide: None,
        };
        win.apply_title_bar();
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        if let Some(g) = &win.glass {
            g.shown();
        }
        Ok(win)
    }

    pub fn bring_to_front(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Pone detrás el material de Rusty Files, o lo quita.
    fn apply_material(&mut self) {
        let want = self.skin.as_ref().map(|s| s.material).unwrap_or_default();
        if want != Material::Glass {
            self.no_glass = false;
        } else if self.apply_glass() {
            return;
        }
        if self.glass.take().is_some() {
            frame::set_own(self.hwnd, false);
        }
        self.apply_backdrop(want);
    }

    /// Pone el cristal de Rusty Files, o le pasa los valores de ahora.
    fn apply_glass(&mut self) -> bool {
        let Some(skin) = self.skin.as_ref().filter(|_| !self.no_glass) else {
            return false;
        };
        if let Some(g) = &self.glass {
            g.follow(self.dark, skin.hyper);
            return true;
        }
        match glass::Glass::start(self.hwnd, self.dark, skin.hyper) {
            Ok(g) => {
                self.apply_backdrop(Material::Solid);
                self.behind = Material::Glass;
                self.glass = Some(g);
                frame::set_own(self.hwnd, true);
                unsafe {
                    SetTimer(self.hwnd, TIMER_GLASS, GLASS_MS, None);
                }
                true
            }
            Err(why) => {
                crate::pwarn!("settings: no glass, acrylic instead ({why})");
                self.no_glass = true;
                false
            }
        }
    }

    /// Un paso de la espera al cristal; si falló, el acrílico.
    fn glass_step(&mut self) {
        let Some(g) = &mut self.glass else { return };
        match g.step() {
            glass::Step::Wait => return,
            glass::Step::Paint => return self.invalidate(),
            glass::Step::Done => {}
            glass::Step::Failed(why) => self.glass_failed(&why),
        }
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_GLASS);
        }
    }

    fn glass_failed(&mut self, why: &str) {
        crate::pwarn!("settings: the glass stopped, acrylic instead ({why})");
        self.no_glass = true;
        self.apply_title_bar();
        self.invalidate();
    }

    /// Pone detrás un material de los de Windows.
    fn apply_backdrop(&mut self, want: Material) {
        let kind: i32 = match want {
            Material::Solid => 1,
            Material::Mica => 2,
            // El que lleva Rusty Files cuando su cristal no arranca.
            Material::Acrylic | Material::Glass => 3,
            Material::MicaAlt => 4,
        };
        if kind == 1 && self.behind == Material::Solid {
            return;
        }
        let set = unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_MATERIAL,
                &kind as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            )
        };
        let mut see = kind != 1 && set.is_ok();
        // Todo el cliente es marco: su alfa cuenta y el material se ve.
        let m = if see { -1 } else { 0 };
        let margins = MARGINS {
            cxLeftWidth: m,
            cxRightWidth: m,
            cyTopHeight: m,
            cyBottomHeight: m,
        };
        if unsafe { DwmExtendFrameIntoClientArea(self.hwnd, &margins) }.is_err() {
            see = false;
        }
        self.behind = match want {
            _ if !see => Material::Solid,
            Material::Glass => Material::Acrylic,
            _ => want,
        };
    }

    fn apply_title_bar(&mut self) {
        self.apply_material();
        let on = BOOL::from(self.dark);
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_DARK,
                &on as *const BOOL as *const _,
                std::mem::size_of::<BOOL>() as u32,
            );
            let c = self.colors();
            for (what, color) in [
                (DWMWA_BORDER, c.frame),
                (DWMWA_CAPTION, c.window),
                (
                    DWMWA_TITLE_TEXT,
                    notchi_core::geom::Color::lerp(c.window, c.text.with_alpha(1.0), c.text.a),
                ),
            ] {
                let value = if self.behind != Material::Solid && what == DWMWA_CAPTION {
                    COLOR_NONE
                } else {
                    colorref(color)
                };
                let _ = DwmSetWindowAttribute(self.hwnd, what, &value as *const u32 as *const _, std::mem::size_of::<u32>() as u32);
            }
        }
    }

    fn colors(&self) -> &'static SettingsColors {
        colors_with(self.dark, self.skin.as_ref(), self.behind)
    }

    /// La skin de Rusty Files que sigue el notch (D157): la Configuración toma
    /// sus colores, su letra y el tamaño de su texto.
    pub fn set_skin(&mut self, skin: Option<Skin>) {
        if skin != self.skin {
            self.gfx.set_font(skin.as_ref().and_then(|s| s.font.as_deref()));
            self.skin = skin;
            self.dark = wants_dark(self.simulate, self.skin.as_ref());
            let before = self.scale();
            self.scale_text();
            self.grow(self.scale() / before);
            self.apply_title_bar();
            self.invalidate();
        }
    }

    /// La ventana crece con su texto, sin salirse de la pantalla: si no, con
    /// la letra más grande las explicaciones se cortarían.
    fn grow(&self, by: f32) {
        let mut r = RECT::default();
        let mut m = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let whole = IsZoomed(self.hwnd).as_bool() || IsIconic(self.hwnd).as_bool();
            let at = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            if by == 1.0 || whole || GetWindowRect(self.hwnd, &mut r).is_err() || !GetMonitorInfoW(at, &mut m).as_bool() {
                return;
            }
            let work = m.rcWork;
            let w = (((r.right - r.left) as f32 * by) as i32).min(work.right - work.left);
            let h = (((r.bottom - r.top) as f32 * by) as i32).min(work.bottom - work.top);
            let x = r.left.min(work.right - w).max(work.left);
            let y = r.top.min(work.bottom - h).max(work.top);
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn scale_text(&mut self) {
        self.gfx.set_dpi(self.dpi * self.skin.as_ref().map_or(1.0, |s| s.text));
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn scale(&self) -> f32 {
        self.gfx.scale()
    }

    /// El punto de un mensaje, en dp y desde debajo de la barra propia.
    fn dip(&self, lp: LPARAM) -> Point {
        let x = (lp.0 & 0xffff) as u16 as i16 as f32;
        let y = ((lp.0 >> 16) & 0xffff) as u16 as i16 as f32 - frame::height(self.hwnd) as f32;
        let s = self.scale();
        Point::new(x / s, y / s)
    }

    fn hit_at(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(p)).copied()
    }

    /// Lo que atiende la propia ventana; `Some(true)` en `.1` = el usuario
    /// pidió cerrarla. La pintura la pide la app (`paint`), que tiene los
    /// ajustes.
    pub fn handle(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> (Option<LRESULT>, bool) {
        if self.recording() && self.record_key(msg, wp.0 as u8, lp.0 & (1 << 30) != 0) {
            return (Some(LRESULT(0)), false);
        }
        match msg {
            WM_KILLFOCUS => {
                self.stop_recording();
                (None, false)
            }
            WM_MOUSEMOVE => {
                if !self.tracking {
                    self.tracking = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                let before = self.input.mouse.and_then(|p| self.hit_at(p)).map(|h| h.id);
                let p = self.dip(lp);
                self.input.mouse = Some(p);
                // O9: solo si cambia el control bajo el puntero o se arrastra.
                if move_needs_paint(before, self.hit_at(p).map(|h| h.id), self.input.down) {
                    self.invalidate();
                }
                (Some(LRESULT(0)), false)
            }
            WM_MOUSELEAVE => {
                self.tracking = false;
                if !self.input.down {
                    self.input.mouse = None;
                }
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // Con el ratón, el anillo del teclado sobra.
                self.ctl.focus = None;
                self.keyboard = false;
                let p = self.dip(lp);
                // Un clic fuera de la casilla que escucha la deja como estaba.
                let on = self.ctl.record.as_ref().map(|r| r.field);
                if on.is_some() && self.hit_at(p).map(|h| h.id) != on {
                    self.stop_recording();
                }
                // Un clic fuera del campo enfocado lo suelta.
                if self.input.focused.is_some() && self.hit_at(p).map(|h| h.id) != self.input.focused {
                    self.input.focused = None;
                    self.input.edit = None;
                }
                self.input.mouse = Some(p);
                self.input.down = true;
                self.input.just_pressed = true;
                self.input.press_pos = Some(p);
                self.input.pressed_id = self.hit_at(p).map(|h| h.id);
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            WM_LBUTTONUP => {
                let p = self.dip(lp);
                self.input.mouse = Some(p);
                if let Some(id) = self.input.pressed_id.take() {
                    if self.hit_at(p).map(|h| h.id) == Some(id) {
                        self.input.clicked = Some((id, MouseButton::Left));
                    }
                    self.input.released = Some((id, p));
                }
                self.input.down = false;
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) & 0xffff) as u16 as i16 as f32 / 120.0;
                self.input.wheel += delta;
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            WM_SETCURSOR => {
                let over = self.input.mouse.and_then(|p| self.hit_at(p)).map(|h| h.cursor);
                let shape = match over {
                    Some(CursorKind::Hand) => IDC_HAND,
                    Some(CursorKind::Text) => IDC_IBEAM,
                    Some(CursorKind::Arrow) | None => IDC_ARROW,
                };
                if (lp.0 & 0xffff) as u32 == HTCLIENT {
                    unsafe {
                        if let Ok(c) = LoadCursorW(None, shape) {
                            SetCursor(c);
                        }
                    }
                    return (Some(LRESULT(1)), false);
                }
                (None, false)
            }
            WM_KEYDOWN => self.key(wp.0 as u16),
            // Un campo de texto enfocado (los nombres del Pomodoro, D126).
            WM_CHAR if self.input.edit.is_some() => {
                if let Some(c) = crate::typing::typed(&mut self.high_surrogate, wp.0 as u32) {
                    self.input.keys.push(crate::ui::KeyInput::Char(c));
                    self.invalidate();
                }
                (Some(LRESULT(0)), false)
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION => {
                if let (true, Some(caret)) = (self.input.edit.is_some(), self.ime_caret) {
                    crate::typing::place_ime(self.hwnd, caret, self.scale(), frame::height(self.hwnd));
                }
                (None, false)
            }
            WM_CLOSE => (Some(LRESULT(0)), true),
            WM_TIMER if wp.0 == TIMER_ANIM || wp.0 == TIMER_GUIDE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, wp.0);
                }
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            WM_TIMER if wp.0 == TIMER_GLASS => {
                self.glass_step();
                (Some(LRESULT(0)), false)
            }
            WM_SIZE => {
                self.invalidate();
                (None, false)
            }
            WM_GETMINMAXINFO => {
                // SAFETY: con WM_GETMINMAXINFO, lParam apunta a un MINMAXINFO válido.
                if let Some(mmi) = unsafe { (lp.0 as *mut MINMAXINFO).as_mut() } {
                    let s = self.scale();
                    mmi.ptMinTrackSize = POINT {
                        x: (MIN.0 * s) as i32,
                        y: (MIN.1 * s) as i32,
                    };
                }
                (Some(LRESULT(0)), false)
            }
            WM_DPICHANGED => {
                self.dpi = (wp.0 & 0xffff) as f32;
                self.scale_text();
                // SAFETY: con WM_DPICHANGED, lParam apunta al rectángulo sugerido.
                if let Some(r) = unsafe { (lp.0 as *const RECT).as_ref() } {
                    unsafe {
                        let _ = SetWindowPos(
                            self.hwnd,
                            None,
                            r.left,
                            r.top,
                            r.right - r.left,
                            r.bottom - r.top,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                self.invalidate();
                (Some(LRESULT(0)), false)
            }
            // Otra ventana se llevó el ratón con el botón abajo: sin esto, un
            // deslizador o un contador seguirían "pulsados" para siempre.
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                if msg == WM_CANCELMODE || HWND(lp.0 as _) != self.hwnd {
                    cancel_press(&mut self.input);
                    self.invalidate();
                }
                (None, false)
            }
            WM_DISPLAYCHANGE => {
                self.displays = displays();
                self.invalidate();
                (None, false)
            }
            WM_SETTINGCHANGE => {
                let dark = wants_dark(self.simulate, self.skin.as_ref());
                if dark != self.dark {
                    self.dark = dark;
                    self.apply_title_bar();
                    self.invalidate();
                }
                (None, false)
            }
            _ => (None, false),
        }
    }

    /// Si las teclas son para un atajo: los de la app esperan.
    pub fn recording(&self) -> bool {
        self.ctl.record.is_some() || self.settling
    }

    pub fn set_taken(&mut self, taken: &[notchi_core::shortcuts::Action]) {
        if self.ctl.taken != taken {
            self.ctl.taken = taken.to_vec();
        }
    }

    fn stop_recording(&mut self) {
        self.settling = false;
        if self.ctl.record.take().is_some() {
            self.invalidate();
        }
    }

    /// Una tecla mientras se elige un atajo; devuelve si era suya. `repeat`:
    /// ya estaba pulsada. Escape lo deja como estaba y Retroceso lo quita.
    fn record_key(&mut self, msg: u32, vk: u8, repeat: bool) -> bool {
        use notchi_core::shortcuts::Chord;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
        if !down && !matches!(msg, WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR) {
            return false;
        }
        let held = crate::services::hotkeys::held();
        let Some(rec) = self.ctl.record.as_mut() else {
            // Aún se sueltan las del que se acaba de elegir.
            self.settling = held != 0 || (down && repeat);
            return down || !matches!(msg, WM_KEYUP | WM_SYSKEYUP);
        };
        rec.held = held;
        if down && !repeat {
            match VIRTUAL_KEY(vk as u16) {
                VK_ESCAPE => self.ctl.record = None,
                VK_BACK if held == 0 => rec.done = Some(None),
                VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN | VK_CAPITAL => {}
                _ => {
                    let keys = Chord { mods: held, vk };
                    rec.wrong = sections::shortcuts::why_not(keys);
                    if rec.wrong.is_none() {
                        rec.done = Some(Some(keys));
                        self.settling = true;
                    }
                }
            }
        }
        self.invalidate();
        true
    }

    /// Ctrl+F busca; con resultados a la vista, las flechas, Enter y Escape
    /// son suyos, salvo que el teclado esté en otra parte.
    fn search_key(&mut self, k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        if k == VIRTUAL_KEY(0x46) && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
            self.ctl.close_menu();
            self.ctl.focus = None;
            self.search.focus(&mut self.input);
            return true;
        }
        let elsewhere = self.ctl.menu_open() || self.ctl.focus.is_some() || self.input.edit.is_some();
        if !self.search.active() || (elsewhere && !self.search.focused(&self.input)) {
            return false;
        }
        match k {
            VK_UP | VK_DOWN => self.search.step(k == VK_DOWN),
            VK_RETURN => self.search.open(),
            VK_ESCAPE => self.search.clear(),
            _ => return false,
        }
        true
    }

    /// Una tecla (D107): Tab y Mayús+Tab mueven el foco; Espacio o Enter
    /// activan; izquierda y derecha mueven el control; arriba y abajo, sin
    /// control con el foco, cambian de sección, e izquierda y derecha recogen
    /// y despliegan su grupo. Escape cierra la lista
    /// desplegada; si no hay, acaba la guía, y si tampoco, cierra la ventana.
    fn key(&mut self, vk: u16) -> (Option<LRESULT>, bool) {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let done = (Some(LRESULT(0)), false);
        let k = VIRTUAL_KEY(vk);
        if self.search_key(k) {
            self.invalidate();
            return done;
        }
        // Con un campo de texto enfocado, las teclas son suyas; Escape, Enter
        // y Tab lo sueltan (D126).
        if self.input.edit.is_some() {
            let new = [sections::own_tools::new_field(), sections::calendar::new_field()];
            let adds = k == VK_RETURN && self.input.focused.is_some_and(|f| new.contains(&f));
            if !adds && matches!(k, VK_ESCAPE | VK_RETURN | VK_TAB) {
                self.input.focused = None;
                self.input.edit = None;
                self.invalidate();
                if k != VK_TAB {
                    return done;
                }
            } else {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let key = if ctrl && k == VIRTUAL_KEY(0x56) {
                    crate::services::clipboard::read_text(self.hwnd).map(crate::ui::KeyInput::Paste)
                } else {
                    crate::ui::map_key(k, ctrl, shift)
                };
                if let Some(key) = key {
                    self.input.keys.push(key);
                }
                self.invalidate();
                return done;
            }
        }
        if k == VK_ESCAPE {
            if self.ctl.reorder.lifted().is_some() {
                self.ctl.reorder.cancel();
                cancel_press(&mut self.input);
                self.invalidate();
                return done;
            }
            if self.ctl.menu_open() {
                self.ctl.close_menu();
                self.invalidate();
                return done;
            }
            if self.stop_guide() {
                return done;
            }
            return (Some(LRESULT(0)), true);
        }
        // Con una lista desplegada, las teclas son suyas.
        if self.ctl.menu_open() && k != VK_TAB {
            use notchi_core::settings_layout::ListMove;
            match k {
                VK_UP | VK_LEFT => self.ctl.menu_move(ListMove::Up),
                VK_DOWN | VK_RIGHT => self.ctl.menu_move(ListMove::Down),
                VK_HOME => self.ctl.menu_move(ListMove::First),
                VK_END => self.ctl.menu_move(ListMove::Last),
                VK_SPACE | VK_RETURN => self.ctl.menu_pick(),
                _ => return (None, false),
            }
            self.invalidate();
            return done;
        }
        match k {
            VK_TAB => {
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                if !shift && self.ctl.focus.is_none() && self.first < self.ctl.count {
                    // Se entra por la sección que se ve, no por lo alto.
                    self.ctl.focus = Some(self.first);
                } else {
                    self.ctl.move_focus(shift);
                }
                self.focus_moved = true;
            }
            VK_SPACE | VK_RETURN => self.ctl.key = Some(CtlKey::Activate),
            // En una de las páginas, la flecha izquierda vuelve a la lista.
            VK_LEFT if self.ctl.focus.is_none() && sidebar::back_of(self.section).is_some() => {
                self.ctl.left = Some((self.section, false));
                self.go_to(Section::Pages, Land::Back);
            }
            VK_LEFT | VK_RIGHT if self.ctl.focus.is_none() => self.sidebar.unfold(self.section, k == VK_RIGHT),
            VK_LEFT => self.ctl.key = Some(CtlKey::Prev),
            VK_RIGHT => self.ctl.key = Some(CtlKey::Next),
            VK_UP | VK_DOWN if self.ctl.focus.is_none() => {
                let to = self.sidebar.step(self.section, k == VK_DOWN);
                self.go_to(to, Land::Back);
            }
            _ => return (None, false),
        }
        self.keyboard = true;
        self.invalidate();
        done
    }

    /// La página va a `to`: en la misma, desde donde esté; en otra, desde lo
    /// alto, salvo al volver a la lista.
    fn go_to(&mut self, to: Section, land: Land) {
        let mut below = match land {
            Land::Back => Some(0.0),
            Land::Below(below) => Some(below),
        };
        if sidebar::page_of(to) != sidebar::page_of(self.section) {
            (self.scroll, below) = sidebar::turn(self.section, to, land, self.scroll, &mut self.list_scroll);
            self.content_h = 0.0;
            self.going = None;
        }
        self.section = to;
        self.ctl.close_menu();
        // Si ya se deslizaba, sigue con la velocidad que lleva.
        let glide = self.going.map_or(Glide::new(crate::clock::mono()), |(_, _, g)| g);
        self.going = below.map(|below| (to, below, glide));
    }

    /// Lleva a lo de la página Agentes.
    pub fn show_agent_page(&mut self) {
        self.go_to(Section::AgentPage, Land::Below(0.0));
        self.invalidate();
    }

    /// Lleva a las novedades de la versión.
    pub fn show_news(&mut self) {
        self.go_to(Section::News, Land::Below(0.0));
        self.invalidate();
    }

    /// Los ajustes provisionales del último pintado: un deslizador del
    /// cristal arrastrándose (D133). None al soltarlo.
    pub fn take_preview(&mut self) -> Option<Settings> {
        self.preview.take()
    }

    /// Pinta la ventana (en `WM_PAINT`) con los ajustes de ahora; devuelve
    /// los ajustes nuevos si el usuario cambió algo.
    /// La lista de dispositivos de la sección Dispositivos; antes de `paint`.
    pub fn set_devices(&mut self, devices: Vec<notchi_core::devices::Device>) {
        self.devices = devices;
    }

    pub fn paint(&mut self, settings: &Settings, now: f64) -> Option<Settings> {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let (pw, ph) = (rc.right - rc.left, rc.bottom - rc.top);
        let mut go = None;
        let mut out = None;
        let mut anim = false;
        let mut again = false;
        let bar = frame::height(self.hwnd);
        if has_room(pw, ph - bar) && self.gfx.set_surface(pw, ph).is_ok() {
            let s = self.scale();
            let bar = bar as f32 / s;
            let size = (pw as f32 / s, ph as f32 / s - bar);
            let full = RECT {
                left: 0,
                top: 0,
                right: pw,
                bottom: ph,
            };
            let c = self.colors();
            self.hits.clear();
            self.guide.take_if(|g| g.gone(now));
            if let Ok(mut canvas) = self.gfx.begin(full) {
                let mut ui = Ui::new(&mut canvas, &mut self.input, &mut self.hits, now);
                self.ctl.begin(c, now, size);
                if bar > 0.0 {
                    ui.c.fill_rect(Rect::new(0.0, 0.0, size.0, bar), c.wash);
                    frame::draw(&mut ui, c, self.hwnd, size.0, bar);
                    // Lo demás no sabe de la barra: cuenta desde debajo.
                    ui.c.translate(0.0, bar);
                }
                draw_window(&mut ui, c, size, bar > 0.0);
                // Lo que se ve de la página por encima de la guía.
                let room = self.guide.as_mut().map_or(0.0, |g| g.begin(&mut ui, size));
                let view = size.1 - room;
                let ring = self.keyboard && self.ctl.focus.is_none();
                go = self.sidebar.draw(&mut ui, c, size.1, self.section, ring).map(|s| (s, Land::Back));
                let page = search::Page {
                    size,
                    view,
                    settings,
                    displays: &self.displays,
                    devices: &self.devices,
                };
                let mut found = false;
                if let Some(to) = self.search.draw(&mut ui, c, &page) {
                    found = true;
                    go = Some((to.section, Land::Below(to.scroll)));
                    // El buscador mide las páginas con todo plegado.
                    self.ctl.fold_all();
                    for fold in to.fold {
                        self.ctl.unfold(fold);
                    }
                }
                let panel = Rect::new(SIDEBAR_W, 0.0, size.0 - SIDEBAR_W, size.1);
                // Acotada antes de dibujar: si no, una sección que cabe entera
                // (o el final de una que no) se veía saltar un frame y volver.
                let wheel = ui.wheel_in(panel);
                let mut scrolled = wheel != 0.0;
                if scrolled {
                    self.scroll = clamp_scroll(self.scroll - wheel * WHEEL_STEP, self.content_h, view);
                    self.going = None;
                }
                // Lo que tapa la guía no se enciende bajo el puntero.
                let mouse = ui.input.mouse;
                if self.guide.as_ref().is_some_and(|g| g.covers(&ui, size)) {
                    ui.input.mouse = None;
                }
                let end = self.guide.as_ref().map_or(size.1, |g| g.page_end(size, now));
                ui.c.clip(Rect::new(panel.x, panel.y, panel.w, end));
                let shown = sidebar::page_of(self.section);
                // En píxeles enteros: a medias, el texto tiembla al deslizarse.
                let scroll = (self.scroll * s).round() / s;
                let mut heights = Vec::with_capacity(shown.len());
                let mut new = None;
                for section in shown {
                    if *section == self.section {
                        self.first = self.ctl.drawn();
                    }
                    let local = scroll - heights.iter().sum::<f32>();
                    let (changed, h) = sections::draw(
                        &mut ui,
                        &mut self.ctl,
                        panel,
                        local,
                        *section,
                        settings,
                        &self.displays,
                        &self.devices,
                    );
                    let reset = self.reset.draw(&mut ui, &mut self.ctl, panel, local, *section, settings);
                    new = new.or(reset).or(changed);
                    heights.push(h);
                }
                let (tops, content_h) = stack(&heights);
                let top_of = |s: Section| shown.iter().position(|x| *x == s).map(|i| tops[i]);
                let track = Rect::new(panel.right() - BAR_W, 6.0, BAR_W, view - 12.0);
                let of = Extent { content: content_h, view };
                let held = self.bar.draw(&mut ui, crate::ui::wid("set.bar"), track, of, self.scroll, c.text);
                if let Some(to) = held.filter(|to| (to - self.scroll).abs() > 0.01) {
                    self.scroll = to;
                    self.going = None;
                    scrolled = true;
                    ui.request_repaint();
                }
                ui.c.unclip();
                ui.input.mouse = mouse;
                // Camino de otra página, la marca espera a que se dibuje esa.
                if go.is_none() {
                    self.search.draw_lit(&mut ui, c, |s| top_of(s).map(|top| scroll - top));
                }
                let in_page = self.ctl.drawn();
                if let Some(g) = &mut self.guide {
                    let seen = guide::Seen {
                        size,
                        settings,
                        section: self.section,
                        searching: self.search.active(),
                        results: self.search.any(),
                        found,
                    };
                    // Lo que acaba de pulsar el usuario va antes.
                    match g.draw(&mut ui, &mut self.ctl, &seen).filter(|_| go.is_none()) {
                        Some(guide::Go::Row(s, y)) => go = top_of(s).map(|top| (s, Land::Below(y + scroll - top))),
                        Some(guide::Go::Section(to)) => {
                            self.sidebar.reveal(to, now);
                            go = Some((to, Land::Below(0.0)));
                        }
                        None => {}
                    }
                }
                self.ctl.finish(&mut ui);
                if let Some(to) = self.ctl.go.take() {
                    // Con el teclado, en una página recién abierta se empieza
                    // por «‹ Páginas».
                    if sidebar::back_of(to).is_some() && self.ctl.focus.is_some() {
                        self.ctl.focus = Some(0);
                    }
                    self.sidebar.reveal(to, now);
                    go = Some((to, Land::Back));
                }
                // Desde Novedades, a la fila misma, que se queda marcada.
                if let Some(to) = self.ctl.find.take() {
                    self.sidebar.reveal(to.section, now);
                    go = Some((to.section, Land::Below(0.0)));
                    if let Some(row) = self.search.locate(&mut ui, c, &page, to) {
                        go = Some((row.section, Land::Below(row.scroll)));
                        self.ctl.fold_all();
                        for fold in row.fold {
                            self.ctl.unfold(fold);
                        }
                    }
                }
                // Un deslizador del cristal que se arrastra: la app lo enseña ya (D133).
                self.preview = self.ctl.preview.take();
                // Si el foco del teclado, o la fila a la que se viene, cayó fuera
                // de la vista, el panel baja o sube hasta allí.
                let mut before = self.scroll;
                let moved = std::mem::take(&mut self.focus_moved);
                // Los botones de la guía están siempre a la vista.
                let page = self.ctl.focus.is_some_and(|i| i < in_page);
                let focused = self.ctl.focus_rect.filter(|_| moved && page);
                if let Some(f) = self.ctl.landed.take().or(focused) {
                    self.going = None;
                    scrolled = true;
                    if f.y < 12.0 {
                        self.scroll += f.y - 24.0;
                    } else if f.bottom() > view - 12.0 {
                        self.scroll += f.bottom() - view + 24.0;
                    }
                }
                if let Some((to, below, glide)) = &mut self.going {
                    let to = clamp_scroll(top_of(*to).unwrap_or(0.0) + *below, content_h, view);
                    let next = if sidebar::animations() {
                        glide.step(self.scroll, to, now)
                    } else {
                        None
                    };
                    self.scroll = next.unwrap_or(to);
                    // El paso siguiente, con el temporizador; al llegar, ya.
                    match next {
                        Some(at) => before = at,
                        None => self.going = None,
                    }
                }
                self.content_h = content_h;
                let clamped = clamp_scroll(self.scroll, content_h, view);
                again = clamped != before || ui.repaint_requested();
                self.scroll = clamped;
                // Al desplazarla a mano, la lista señala lo que se está leyendo.
                let at = shown[reading(&tops, content_h, clamped, view)];
                if scrolled && at != self.section {
                    self.section = at;
                    self.sidebar.keep_in_view();
                    again = true;
                }
                out = new;
                anim = ui.anim_requested() || self.going.is_some();
                let _ = self.gfx.end();
            }
        }
        let base = self.colors().window;
        let mut lost = None;
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if let Some(g) = &mut self.glass {
                let shown = g.show(&self.gfx);
                let brush = CreateSolidBrush(COLORREF(colorref(base)));
                FillRect(hdc, &rc, brush);
                let _ = DeleteObject(brush);
                match shown {
                    Ok(true) => {}
                    Ok(false) => self.gfx.blend_to(hdc),
                    Err(e) => lost = Some(e.to_string()),
                }
            } else {
                self.gfx.blit_to(hdc, ps.rcPaint);
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
        match lost {
            Some(why) => self.glass_failed(&why),
            None => self.glass_step(),
        }
        // Lo que copió o cortó un campo de texto, al portapapeles.
        if let Some(t) = self.input.copy_out.take() {
            crate::services::clipboard::set_text(self.hwnd, &t);
        }
        self.ime_caret = self.input.caret_rect.take();
        self.input.end_frame();
        if let Some((to, land)) = go {
            self.go_to(to, land);
            again = true;
        }
        if again {
            self.invalidate();
        }
        if anim {
            unsafe {
                // Con 16, Windows da uno de cada dos y se nota al deslizarse.
                let sliding = self.going.is_some() || self.guide.as_ref().is_some_and(|g| g.moving(now));
                SetTimer(self.hwnd, TIMER_ANIM, if sliding { 10 } else { 16 }, None);
            }
        }
        // Minimizada no se dibuja y no avanza: sigue al restaurarla.
        if let Some(secs) = self.guide.as_ref().and_then(|g| g.wait(now)).filter(|s| *s > 0.0) {
            unsafe {
                SetTimer(self.hwnd, TIMER_GUIDE, (secs * 1000.0) as u32 + 1, None);
            }
        }
        out
    }
}

/// Otra ventana se llevó el ratón con el botón abajo (Alt+Tab, Win, UAC):
/// no llegará el `WM_LBUTTONUP`, así que se suelta aquí.
/// Un movimiento del ratón repinta solo si cambia el control bajo el
/// puntero (su resalte) o hay un botón pulsado (arrastre del deslizador, de
/// la barra). Pintar la ventana entera por software cuesta milisegundos, y
/// un ratón manda cientos de movimientos por segundo (O9).
fn move_needs_paint(before: Option<crate::ui::WidgetId>, after: Option<crate::ui::WidgetId>, down: bool) -> bool {
    down || before != after
}

/// El color como lo quiere GDI, sin alfa.
fn colorref(c: notchi_core::geom::Color) -> u32 {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u32);
    r | g << 8 | b << 16
}

/// Si hay dónde dibujar. Minimizada, la ventana mide 0 × 0 y aún recibe
/// `WM_PAINT`: los controles no caben en un ancho negativo (la lista
/// desplegable acababa en un `clamp` con el mínimo mayor que el máximo, y
/// el panic cerraba Notchi). Al restaurarla, `WM_SIZE` la repinta.
fn has_room(w: i32, h: i32) -> bool {
    w > 0 && h > 0
}

fn cancel_press(input: &mut Input) {
    input.down = false;
    input.pressed_id = None;
    input.press_pos = None;
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        self.stop_guide();
        self.glass = None;
        sections::calendar::forget();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
        frame::forget();
    }
}

/// El fondo y el título de la columna izquierda. `own_bar`: la barra de título
/// es de la ventana y ya lleva el mismo fondo.
fn draw_window(ui: &mut Ui, c: &SettingsColors, size: (f32, f32), own_bar: bool) {
    // Como la Configuración de Rusty Files (D145): un solo fondo, el título
    // arriba y la lista con iconos monocromos; la elegida, resaltada y con
    // la raya de énfasis a la izquierda.
    // Sobre el material, la barra de título no lleva este fondo: entra poco a
    // poco, línea a línea, para que no se vea dónde empieza.
    let px = 1.0 / ui.c.scale();
    let lines = if c.wash.a < 1.0 && !own_bar { (WASH_IN / px) as usize } else { 0 };
    for i in 0..lines {
        let t = (i as f32 + 0.5) / lines as f32;
        let part = c.wash.mul_alpha(t * t * (3.0 - 2.0 * t));
        ui.c.fill_rect(Rect::new(0.0, i as f32 * px, size.0, px), part);
    }
    let top = lines as f32 * px;
    ui.c.fill_rect(Rect::new(0.0, top, size.0, size.1 - top), c.wash);
    if c.panel.a > 0.0 {
        // Se sale por la derecha y por abajo: solo se redondea la esquina que da
        // a la lista y a la barra, como en Rusty Files.
        let more = PANEL_R * 2.0;
        let r = Rect::new(SIDEBAR_W, 0.0, size.0 - SIDEBAR_W + more, size.1 + more);
        ui.c.fill_rrect(r, PANEL_R, c.panel);
    }
    let title = TextStyle::new(20.0).weight(Weight::Semibold).color(c.text);
    ui.c.text(&TITLE, Rect::new(22.0, 16.0, SIDEBAR_W - 34.0, 32.0), &title);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_repaints_only_when_what_is_under_the_pointer_changes() {
        // O9: antes cada WM_MOUSEMOVE repintaba la ventana entera.
        let (a, b) = (crate::ui::wid("a"), crate::ui::wid("b"));
        assert!(!move_needs_paint(Some(a), Some(a), false), "dentro del mismo control");
        assert!(!move_needs_paint(None, None, false), "por el fondo");
        assert!(move_needs_paint(Some(a), Some(b), false));
        assert!(move_needs_paint(None, Some(a), false));
        assert!(move_needs_paint(Some(a), None, false));
        assert!(move_needs_paint(Some(a), Some(a), true), "arrastrando (el deslizador)");
    }

    #[test]
    fn a_minimized_window_is_not_drawn() {
        assert!(!has_room(0, 0), "minimizada");
        assert!(!has_room(0, 480) && !has_room(700, 0));
        assert!(has_room(MIN.0 as i32, MIN.1 as i32));
    }

    #[test]
    fn losing_the_capture_lets_go() {
        let mut input = Input {
            down: true,
            pressed_id: Some(7),
            ..Input::default()
        };
        cancel_press(&mut input);
        assert!(!input.down);
        assert_eq!(input.pressed_id, None);
    }

    #[test]
    fn devices_section_after_ai_helpers() {
        let i = Section::ALL.iter().position(|s| *s == Section::AgentNotices).unwrap();
        assert_eq!(Section::ALL[i + 1], Section::Devices);
        assert_eq!(Section::Devices.title(), "Dispositivos");
    }

    #[test]
    fn sections_in_english_have_their_own_titles() {
        let _en = notchi_core::i18n::scoped(notchi_core::i18n::Lang::En);
        let t: Vec<&str> = Section::ALL.iter().map(|s| s.title()).collect();
        assert_eq!(
            t,
            [
                "General",
                "Hide the notch",
                "Shortcuts",
                "Display",
                "Appearance",
                "Size and content",
                "Taskbar",
                "Date and time",
                "Pages",
                "Notifications and HUD",
                "Apps and snips",
                "PC and devices",
                "Sound",
                "Volume and keys",
                "Breaks",
                "AI helpers",
                "Agents",
                "Notices and mascot",
                "Devices",
                "Mascot",
                "Music & video",
                "Pomodoro",
                "Water",
                "Shelf",
                "Tasks",
                "Calendar",
                "Clipboard",
                "About",
                "What's new"
            ]
        );
    }

    #[test]
    fn sections_have_a_title_and_an_icon() {
        assert_eq!(Section::Display.title(), "Pantalla");
        assert_eq!(Section::Todo.title(), "Tareas");
        assert_eq!(Section::About.title(), "Acerca de");
        assert!(
            Section::ALL.iter().all(|s| s.title() != "Aplicaciones"),
            "sin el cajón de aplicaciones (D146)"
        );
        for (i, a) in Section::ALL.iter().enumerate() {
            assert!(!a.title().is_empty());
            for b in &Section::ALL[i + 1..] {
                assert_ne!(a.title(), b.title());
                assert_ne!(a.icon(), b.icon(), "{a:?} y {b:?}");
            }
        }
    }
}
