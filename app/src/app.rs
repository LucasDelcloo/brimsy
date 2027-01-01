//! La app: posee la ventana del notch, el estado, el renderer y los
//! servicios; enruta mensajes de ventana, eventos de servicio y comandos de
//! las páginas.

mod follow;

use crate::activities;
use crate::clock;
use crate::commands::{ClipCmd, ClockCmd, Command, MediaCmd, PomodoroCmd, ShelfCmd, SnipCmd, TodoCmd};
use crate::events::{
    AppEvent, EventSink, SendHwnd, WM_APP_APPBAR, WM_APP_EVENT, WM_APP_FRAME, WM_APP_GPU_READY, WM_APP_REMOTE, WM_APP_TRAY,
};
use crate::gfx::{px_rect, px_union, scale_about, union_rect, Canvas, Gfx, HitMask, Renderer};
use crate::image_text::Reading;
use crate::island::{shoulder_for, Geom, Island, HIT_MARGIN, MAX_SHOULDER};
use crate::pages::{self, PageKind};
use crate::saver::Saver;
use crate::services;
use crate::services::clip_images;
use crate::services::shelf_worker;
use crate::state::{self, AppState, Did, HudKind, LyricsStatus, Mode, PeekKind};
use crate::tray::{self, Tray};
use crate::ui::{map_key, CursorKind, Hit, Input, KeyInput, MouseButton, Ui};
use crate::window::{self, FrameClock, FrameTick, MonitorInfo};
use crate::{autostart, dragdrop, paths, shell, sim};

pub mod tour;

use notchi_core::activity::{arrive, HudTag, Incoming, Showing, Verdict};
use notchi_core::agent::Who;
use notchi_core::agent_hooks::Helper;
use notchi_core::alerts::{next_alert, Alert, TaskAlerts};
use notchi_core::chime::Chime;
use notchi_core::datetime::Date;
use notchi_core::datetime::LocalDateTime;
use notchi_core::equalizer;
use notchi_core::frametime::ambient_divisor;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::glass_prefs::GlassPrefs;
use notchi_core::hover::{HoverEvent, HoverFsm};
use notchi_core::hush::Caller;
use notchi_core::mascot::{can_rest, rest_wait, Mascot, RestBlockers, SLEEP_AFTER_S};
use notchi_core::microphone::{Dot, State};
use notchi_core::pageslide::{is_forward, PageSlide};
use notchi_core::pull::Pull;
use notchi_core::seats::Guise;
use notchi_core::settings::{needs, next_monitor, MonitorChoice, RightClick, Settings};
use notchi_core::shelf::PathInfo;
use notchi_core::shortcuts::Action;
use notchi_core::stopclock::{earliest, Choice, Seen};
use notchi_core::store::{load_json, save_json_atomic, LoadOutcome, Store};
use notchi_core::swipe::Swipe;
use notchi_core::sysnews::{quiet, still_to_tell, ChargerWatch, NetNews, NetWatch, BRIGHTNESS_QUIET_S, RESUME_QUIET_S};
use notchi_core::timeline::Timeline;
use notchi_core::visit::{BatteryWatch, Moment};
use notchi_core::water::{self, ReminderQueue, WaterEntry};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Receiver};
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE};
use windows::Win32::UI::WindowsAndMessaging::*;

/// No lo exporta el módulo WindowsAndMessaging de windows-rs 0.58.
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CAPTURECHANGED_: u32 = 0x0215;

/// Temporizador del autómata de hover (abrir / cerrar).
const TIMER_HOVER: usize = 1;
/// El siguiente cambio visible (plan posterior: HUD, cuenta atrás).
const TIMER_WAKE: usize = 3;
/// Guardado con debounce.
const TIMER_SAVE: usize = 4;
/// El minuto cambia (reloj).
const TIMER_MINUTE: usize = 6;
/// Reintento del icono de bandeja.
pub const TIMER_TRAY: usize = 8;
/// Soltar el dispositivo GPU tras un rato cerrado y quieto.
const TIMER_GPU_IDLE: usize = 9;
/// `WM_WTSSESSION_CHANGE` y sus avisos de bloqueo (wtsapi32).
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;
/// Cuánto reposo (cerrado, sin animar) antes de soltar el dispositivo GPU.
const GPU_IDLE_MS: u32 = 30_000;
/// El Pomodoro: el final de la fase o, con su página a la vista, el próximo
/// segundo. Solo existe mientras la cuenta corre.
const TIMER_POMODORO: usize = 10;
/// Cerrar el notch que abrió el final de una fase (D47).
const TIMER_AUTO_CLOSE: usize = 11;
/// Cuánto se queda abierto el notch al terminar una fase.
/// Caducidad del aviso que se ve (D52).
const TIMER_PEEK: usize = 12;
/// Las comprobaciones de los archivos sacados del Shelf (1, 5, 20 y 60 s
/// tras el arrastre, `RECHECK_S`; D85).
const TIMER_SHELF_RECHECK: usize = 13;
/// El HUD a la vista caduca (D92).
const TIMER_HUD: usize = 14;
/// Entrar en reposo cuando toque (`schedule_rest`, D101).
const TIMER_REST: usize = 16;
/// El siguiente cambio de la mascota (`Mascot::next_change`, D101).
const TIMER_MASCOT: usize = 17;
/// El final de una visita de la mascota.
const TIMER_VISIT: usize = 22;
/// Lo que se ve de un ayudante de IA cambia sin que avise.
const TIMER_AGENT: usize = 24;
/// Se acabó lo que se seguía enseñando la canción tras una pausa.
const TIMER_SONG_HOLD: usize = 36;
/// Tope de los frames de la mascota: se dibuja por software (O47).
const MASCOT_FPS: f64 = 30.0;
/// Con el notch apartado, o la tecla que lo aparta pulsada: dónde está el puntero.
const TIMER_ASIDE: usize = 27;
/// La próxima pregunta por una versión nueva, solo con su ajuste encendido.
const TIMER_UPDATE: usize = 28;
/// Otra foto para el cristal, si el notch sale en las capturas.
const TIMER_GLASS_AGAIN: usize = 31;
const GLASS_AGAIN_MS: u32 = 400;
/// Ni nada más arrancar, ni con el notch ocupado.
const UPDATE_FIRST_S: u64 = 30;
const UPDATE_BUSY_S: u64 = 10 * 60;
const ASIDE_MS: u32 = 30;
/// Mientras un recorte de pantalla tapa el notch abierto: si ya acabó.
const TIMER_SNIP: usize = 29;
/// Mira si sigue abierto el menú de un programa de fondo.
const TIMER_TRAY_MENU: usize = 41;
const TRAY_MENU_MS: u32 = 100;
/// La visita guiada pasa a lo siguiente, tras el "¡Bien!".
const TIMER_TOUR: usize = 34;
/// La penumbra de la visita, que se pone o se quita.
const TIMER_DIM: usize = 35;
const SNIP_MS: u32 = 200;
/// Lo que se queda abierto el notch con el recorte de la visita ya en su sitio.
const SNIP_STAYS_S: f64 = 12.0;
/// Lo que tarda el puntero, como mucho, en notar que el notch encogió (s).
const SHRANK_S: f64 = 1.0;
/// El sitio del notch cerrado, para el dock: bajo él abre sus paneles.
const CLOSED_SPOT: (f32, f32) = (150.0, 30.0);
/// Lo que queda del notch apartado.
const ASIDE_GEOM: (f32, f32, f32) = (120.0, 3.0, 1.5);
/// Hasta dónde llega "junto al notch", a los lados y por debajo (dp): lo que
/// miden las pestañas de un navegador y poco más.
const ASIDE_NEAR: (f32, f32) = (70.0, 24.0);
/// Volver a mirar la pantalla completa (`fullscreen_recheck_ms`, D93).
const TIMER_FULLSCREEN_RECHECK: usize = 18;
/// Guardado de `settings.json` con debounce (O10).
const TIMER_SAVE_SETTINGS: usize = 19;
/// Arranca los servicios poco después del primer frame (O41).
const TIMER_SERVICES: usize = 20;
/// Vence la espera de un cambio de lado del cristal (D133): un frame.
const TIMER_GLASS_FLIP: usize = 21;
const SERVICES_DELAY_MS: u32 = 300;
/// `data.json` a partir del cual el log sugiere sacar el historial aparte (O42).
const BIG_STORE: usize = 256 * 1024;
/// Al salir o al cerrar sesión, lo más que se espera a que acaben los guardados.
const SAVE_FLUSH: std::time::Duration = std::time::Duration::from_secs(3);
/// Confirmar una pérdida de Internet (`NetWatch::due`, D95).
const TIMER_NET: usize = 15;
/// Un archivo en el aire: lo que se espera antes de salir, y cada cuánto se
/// mira si ya se soltó.
const TIMER_CARRY: usize = 42;
const CARRY_WAIT_MS: u32 = 150;
/// Lo que dura un HUD; otro del mismo tipo lo reinicia (D92).
const HUD_S: f64 = 1.5;
/// Cuánto dura un aviso (el de agua o "Time's up") si nadie lo toca.
const PEEK_S: f64 = 20.0;
/// Lo que dura un aviso del sistema (spec de avisos y HUDs, 5.1; D91).
const SYSTEM_PEEK_S: f64 = 2.5;
/// Y el de un ayudante de IA o de otro programa: dos líneas que quizá haya que buscar con la vista.
const UPDATE_PEEK_S: f64 = 6.0;
/// Lo que espera el aviso de un programa a que el notch pueda enseñarlo.
const LATE_NOTE_S: f64 = 600.0;
/// Los que se recuerdan hasta que Windows los pone en su lista.
const EARLY_NOTES: usize = 16;
/// Lo que queda como mínimo al quitar el puntero de encima del aviso.
const PEEK_LEAVE_S: f64 = 3.0;
/// Con el PC dormido más que esto, la mascota vuelve bostezando.
const LONG_SLEEP_S: f64 = 30.0 * 60.0;

/// Los muelles de crecimiento sobrepasan un 3 %; la superficie deja un 5 %.
const OVERSHOOT: f32 = 1.05;
/// Cadencia de la máscara de clics mientras el notch se mueve (es invisible,
/// así que puede ir uno o dos frames por detrás del contorno).
const MASK_INTERVAL: f64 = 1.0 / 30.0;
/// Cuánto tarda en desaparecer el contenido saliente (segundos).
const OUTGOING_FADE: f64 = 0.14;
/// El puntero vuelve al notch tan poco después de salir (mientras aún se
/// encoge) que se reabre al instante.
const REOPEN_S: f64 = 0.3;
/// Pegado al borde de la pantalla, el puntero viene a abrir el notch y no a
/// acariciar a la mascota: no se la espera.
const EDGE_DP: f32 = 4.0;
/// Crecimiento del notch cerrado (ancho, alto, radio) mientras el puntero está encima.
pub const HOVER_LIFT: (f32, f32, f32) = (12.0, 4.0, 2.0);
/// El contenido entrante empieza a esta escala y estos dp más arriba, y se
/// asienta desde el borde mientras aparece.
const CONTENT_SCALE_FROM: f32 = 0.94;
const CONTENT_DROP: f32 = 6.0;
/// Escala mínima a la que encoge el contenido saliente al estrecharse el contorno.
const GHOST_MIN_SCALE: f32 = 0.6;

/// Cuánto del contenido saliente queda a los `age` segundos de su fundido
/// (un smoothstep: aguanta, luego se va).
fn outgoing_left(age: f64) -> f32 {
    let t = ((age / OUTGOING_FADE) as f32).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Mensajes enviados mientras la app estaba prestada (un bucle de
    /// mensajes anidado corrió dentro de un handler). Se reenvían al soltarla.
    static MISSED: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
    /// Se perdió un WM_APP_FRAME: volver a armar el reloj de frames.
    static FRAME_MISSED: Cell<bool> = const { Cell::new(false) };
}

/// Trabajo modal que debe correr sin la App prestada (bombea mensajes).
pub enum Deferred {
    Menu(POINT),
    /// Sacar estas tarjetas del Shelf con `DoDragDrop` (D85).
    DragOut(Vec<u64>),
    /// Y estas imágenes del portapapeles, siempre como copia.
    DragClips(Vec<u64>),
}

pub fn main_entry() -> i32 {
    match run() {
        Ok(code) => code,
        Err(e) => {
            perror!("fatal: {e}");
            3
        }
    }
}

fn run() -> Result<i32> {
    window::register_classes(island_wndproc, helper_wndproc, settings_wndproc, bar_wndproc)?;
    let hwnd = window::create_island_window()?;
    let helper = window::create_helper_window()?;
    // Bloquear y desbloquear la sesión llega a la auxiliar (el cristal, D116).
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(
            helper,
            windows::Win32::System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION,
        );
    }
    pinfo!("windows created");

    let (raw_settings, s_out): (Settings, _) = load_json(&paths::settings_path());
    if let Some(m) = s_out.message() {
        pwarn!("settings: {m}");
    }
    let mut settings = raw_settings.clone().sanitized();
    // El idioma, antes de pintar nada ni crear el menú (D147).
    crate::language::apply(settings.language_chosen, settings.language);
    // Un archivo de una versión más nueva se lee pero nunca se reescribe:
    // perdería los campos que esta versión no conoce.
    let settings_writable = s_out.writable() && !raw_settings.from_a_newer_version();
    if raw_settings.from_a_newer_version() {
        pwarn!(
            "settings.json is from a newer version (v{}); using it read-only",
            raw_settings.settings_version
        );
    }
    // Escribir el archivo nuevo, y los valores saneados, para que la
    // migración ocurra una vez y se quede.
    services::update::FIRST_RUN.store(s_out == LoadOutcome::Missing, std::sync::atomic::Ordering::Relaxed);
    if s_out == LoadOutcome::Missing {
        // Solo a quien llega de verdad se le ofrece la visita guiada.
        let data = paths::store_path().exists() || paths::clipboard_path().exists();
        let notchi = paths::notchi_settings_path().is_some_and(|p| p.exists());
        settings.tour_offers = notchi_core::tour::offers(false, data, notchi);
    }
    if s_out == LoadOutcome::Missing || (settings != raw_settings && settings_writable) {
        if let Err(e) = save_json_atomic(&paths::settings_path(), &settings) {
            pwarn!("saving settings failed: {e}");
        }
    }
    let (raw_store, d_out): (Store, _) = load_json(&paths::store_path());
    if let Some(m) = d_out.message() {
        pwarn!("data: {m}");
    }
    // Igual que los ajustes: uno más nuevo se usa sin reescribirlo.
    let store_writable = d_out.writable() && !raw_store.from_a_newer_version();
    if raw_store.from_a_newer_version() {
        pwarn!("data.json is from a newer version (v{}); using it read-only", raw_store.version);
    }
    let store = raw_store.migrated();

    let (tx, rx) = mpsc::channel();
    let sink = EventSink::new(tx, SendHwnd::new(hwnd));
    let app = App::new(hwnd, helper, sink, rx, settings, store, settings_writable, store_writable)?;
    APP.with(|c| *c.borrow_mut() = Some(app));
    with_app(|app| app.start());
    // Después de poner la app: el destino de arrastre le pregunta con `with_app`.
    if let Err(e) = dragdrop::register(hwnd) {
        pwarn!("drop target failed ({e}); the Shelf only takes items from the page");
    }
    pinfo!("started; entering message loop");

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let code = APP.with(|c| c.borrow_mut().take().map(|mut a| a.shutdown()).unwrap_or(0));
    Ok(code)
}

/// Ejecuta `f` con la app si no está ya prestada (a prueba de reentradas).
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    let (r, hwnd) = APP.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(app) => {
                let r = f(app);
                if FRAME_MISSED.with(|m| m.replace(false)) {
                    app.clock.frame_handled();
                    app.request_frame();
                }
                (Some(r), Some(app.hwnd))
            }
            None => (None, None),
        },
        Err(_) => (None, None),
    });
    if let Some(hwnd) = hwnd {
        let missed = MISSED.with(|m| std::mem::take(&mut *m.borrow_mut()));
        for (msg, wp, lp) in missed {
            unsafe {
                let _ = PostMessageW(hwnd, msg, wp, lp);
            }
        }
    }
    r
}

/// Lee `clipboard.json` (D142). Uno dañado o que no se lee da un historial
/// vacío; el archivo se reescribe al salir.
fn load_clips() -> notchi_core::cliphist::ClipHistory {
    let (mut h, out): (notchi_core::cliphist::ClipHistory, _) = load_json(&paths::clipboard_path());
    if let Some(m) = out.message() {
        pwarn!("clipboard: {m}");
    }
    h.sanitize();
    h
}

/// Recuerda un mensaje que no pudo atenderse porque la app estaba prestada.
fn note_missed(msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match msg {
        WM_APP_FRAME => {
            FRAME_MISSED.with(|f| f.set(true));
            true
        }
        WM_APP_EVENT | WM_MOUSELEAVE | WM_TIMER | WM_LBUTTONUP | WM_APP_TRAY | WM_APP_APPBAR | WM_APP_GPU_READY => {
            MISSED.with(|m| {
                let mut v = m.borrow_mut();
                if v.len() < 64 && !(msg != WM_TIMER && v.iter().any(|x| x.0 == msg && x.1 == wp)) {
                    v.push((msg, wp, lp));
                }
            });
            true
        }
        _ => false,
    }
}

unsafe extern "system" fn island_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_island(msg, wp, lp, &mut deferred));
    for d in deferred {
        run_deferred(d);
    }
    match res {
        Some(Some(r)) => r,
        Some(None) => DefWindowProcW(hwnd, msg, wp, lp),
        None if note_missed(msg, wp, lp) => LRESULT(0),
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn helper_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_helper(msg, wp, lp, &mut deferred));
    for d in deferred {
        run_deferred(d);
    }
    match res {
        Some(Some(r)) => r,
        Some(None) => DefWindowProcW(hwnd, msg, wp, lp),
        None if matches!(msg, WM_APP_TRAY | WM_APP_APPBAR) => {
            let _ = note_missed(msg, wp, lp);
            LRESULT(0)
        }
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// La ventana de ajustes: sus mensajes van a `App::handle_settings` (D106).
unsafe extern "system" fn settings_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(r) = crate::settings_window::frame::handle(hwnd, msg, wp, lp) {
        return r;
    }
    match with_app(|app| app.handle_settings(msg, wp, lp)) {
        Some(Some(r)) => r,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// La barra a lo ancho de la pantalla.
unsafe extern "system" fn bar_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match with_app(|app| app.handle_bar(msg, wp, lp)) {
        Some(Some(r)) => r,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn run_deferred(d: Deferred) {
    match d {
        Deferred::DragOut(ids) => {
            let Some(paths) = with_app(|app| app.begin_drag_out(&ids)).flatten() else {
                return;
            };
            let outcome = dragdrop::drag_out(&paths, false).unwrap_or_else(|e| {
                pwarn!("shelf: drag out failed: {e}");
                dragdrop::DragOutcome::default()
            });
            with_app(|app| app.end_drag_out(&ids, &outcome));
        }
        Deferred::DragClips(ids) => {
            let Some(paths) = with_app(|app| app.begin_drag_clips(&ids)).flatten() else {
                return;
            };
            if let Err(e) = dragdrop::drag_out(&paths, true) {
                pwarn!("clipboard: drag out failed: {e}");
            }
            with_app(|app| app.request_frame());
        }
        Deferred::Menu(pt) => {
            let Some((helper, items)) =
                with_app(|app| (app.helper, tray::menu_items(&app.st.settings, app.st.autostart, app.aside.locked())))
            else {
                return;
            };
            let cmd = tray::show_menu(helper, pt, &items);
            with_app(|app| {
                if let Some(cmd) = cmd {
                    app.on_menu(cmd);
                }
                app.request_frame();
            });
        }
    }
}

/// La ventana del notch: posición y tamaño en píxeles de pantalla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Surface {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

pub struct App {
    hwnd: HWND,
    helper: HWND,
    gfx: Gfx,
    pub st: AppState,
    island: Island,
    mode: Mode,
    input: Input,
    hits: Vec<Hit>,
    /// El puntero está sobre la parte de la ventana que coge el ratón.
    hovering: bool,
    hover: HoverFsm,
    expanded: bool,
    /// El planificador está abierto (`Mode::Planner`).
    planner_open: bool,
    /// La ventana tiene el tamaño del planificador: desde que se abre hasta
    /// que el contorno se asienta tras cerrarlo (D62).
    big_surface: bool,
    text_focus: bool,
    /// Se pidió actualizar desde el aviso del notch.
    update_from_notch: bool,
    /// El cursor del campo enfocado en el último frame (dp), para el IME.
    ime_caret: Option<Rect>,
    prev_foreground: HWND,
    monitor: MonitorInfo,
    /// Lo que hace falta para seguir al usuario a otra pantalla.
    follow: follow::Following,
    clock: FrameClock,
    /// El último frame tuvo movimiento real (contorno, animación, comandos).
    last_motion: bool,
    /// `TIMER_GPU_IDLE` está armado.
    gpu_idle_armed: bool,
    /// Último volumen anotado en el log.
    volume_logged: f32,
    /// El aviso que se ve con el notch cerrado, y hasta cuándo (`clock::mono`).
    peek: Option<PeekKind>,
    peek_until: f64,
    /// Los recordatorios de agua que esperan al cierre del notch (D52).
    water_queue: ReminderQueue,
    /// Los avisos "Time's up" que esperan su turno (D75).
    task_alerts: TaskAlerts,
    /// El último recordatorio de agua (para no repetirlo, D46).
    /// Desde cuándo está el usuario, para no recordar beber nada más encender.
    presence: water::Presence,
    sink: EventSink,
    /// Hilos de servicio (medios, volumen, letras); se sueltan en `shutdown`.
    services: Option<services::Services>,
    rx: Receiver<AppEvent>,
    /// Tiempo de animación del último frame (el vblank en que se mostró).
    last_frame_t: f64,
    surface: Surface,
    /// Centro de la superficie en dp (de donde cuelga el notch).
    cx: f32,
    /// Píxeles del lienzo dibujados el frame anterior (el siguiente los limpia).
    prev_canvas_px: Option<RECT>,
    /// Renderer GPU: la última máscara de clics enviada a la ventana, y cuándo.
    mask: Option<(HitMask, f64)>,
    shown: bool,
    exit_code: i32,
    /// Ajustes tal como se escribieron por última vez (para detectar cambios).
    saved_settings: Settings,
    /// False si el archivo existía pero no pudo leerse: no sobrescribirlo nunca.
    settings_writable: bool,
    store_writable: bool,
    /// Huella de lo último que se escribió en `data.json`: un guardado con
    /// los mismos bytes no toca el disco (O16).
    saved_store_hash: Option<u64>,
    /// Escribe `data.json` y `settings.json` en un hilo corto (O15).
    saver: Saver,
    /// Si la ventana auxiliar escucha `WM_CLIPBOARDUPDATE` (D142).
    clip_listening: bool,
    /// La vigilancia de Descargas, si está encendida.
    downloads: Option<services::downloads::Watch>,
    /// Ya se anotó que `data.json` es grande (O42).
    big_store_logged: bool,
    /// Cuándo vence el `TIMER_POMODORO` armado (reloj de pared), para no
    /// rearmarlo en cada frame (O32).
    pomodoro_due: Option<f64>,
    /// La pulsación actual empezó como doble clic (su clic se ignora).
    dbl_press: bool,
    /// Dónde fue el último clic: un doble clic cuenta si el segundo cae en lo
    /// mismo, no en lo que apareció debajo al abrirse el notch.
    last_click: Option<crate::ui::WidgetId>,
    /// La imagen que se acaba de copiar desde la página: cuando Windows la
    /// anuncia no sube arriba, o las tarjetas cambiarían de sitio bajo el
    /// puntero mientras se eligen.
    own_copy: Option<u64>,
    /// Las veces que cambió el portapapeles, y cuántas iban al pedir el texto
    /// de una imagen.
    copies: u64,
    read_after: u64,
    /// Una pulsación fuera de un campo quitó el cursor: el teclado vuelve a
    /// la otra ventana al terminar el clic, no al pulsar (D79).
    blur_on_release: bool,
    /// El aviso se sostiene porque el puntero quieto sigue encima (D78).
    peek_held: bool,
    /// Dónde estaba el puntero cuando terminó el último aviso: un
    /// `WM_MOUSEMOVE` en ese mismo punto no es un movimiento (D78).
    peek_end_at: Option<Point>,
    /// La sesión de la mascota que se está pulsando: al soltar, a su ventana.
    jump: Option<(Who, u64)>,
    /// La página Shelf se veía en el frame anterior (al pasar a verse se
    /// comprueban sus rutas, D84).
    shelf_visible: bool,
    /// Trabajo modal que pidió un comando del frame; sale con `WM_APP_FRAME`.
    pending_deferred: Vec<Deferred>,
    /// Tarjetas sacadas que se vigilan: si su archivo deja de estar en su
    /// ruta (el destino lo movió), salen del Shelf (D85). Solo en memoria.
    moved_watch: Vec<u64>,
    /// Cuándo terminó el último arrastre hacia fuera (`clock::mono`).
    drag_out_at: f64,
    /// Surrogate alto pendiente de WM_CHAR.
    high_surrogate: Option<u16>,
    /// Muescas de rueda acumuladas para cambiar de página.
    wheel_acc: f32,
    wheel_t: f64,
    page_switch_t: f64,
    /// Los dos dedos en el panel táctil: a los lados, y arriba o abajo.
    swipe: Swipe,
    pull: Pull,
    /// Cuándo encogió el notch abierto, y dónde estaba el puntero por última
    /// vez: si queda debajo, se le espera.
    shrank_at: f64,
    last_mouse: Point,
    /// Contenido del modo anterior, desapareciendo mientras el contorno cambia:
    /// (modo, instante de inicio, su geometría, la opacidad desde la que se funde).
    outgoing: Option<(Mode, f64, Geom, f32)>,
    /// El cambio de página en marcha: el modo que se va y su geometría.
    slide: Option<(Mode, Geom, PageSlide)>,
    /// Cuándo cerró el notch por última vez el puntero al salir.
    left_at: f64,
    /// Lo que enseñaba entonces (un panel, o la página), hasta que se abra de
    /// otra forma.
    left: Option<Option<notchi_core::panels::Kind>>,
    tray: Option<Tray>,
    tray_retries: u32,
    taskbar_created_msg: u32,
    /// Una ventana a pantalla completa cubre el monitor del notch (D93).
    fullscreen: bool,
    /// La sesión está bloqueada (pantalla de bloqueo): el cristal se para (D116).
    locked: bool,
    /// El HUD a la vista con el notch cerrado (D92).
    hud: Option<HudKind>,
    /// La ventana de ajustes, mientras está abierta (D106).
    settings_win: Option<crate::settings_window::SettingsWindow>,
    /// La fila a lo ancho de la pantalla.
    bar: Option<crate::top_bar::TopBar>,
    /// Los avisos de Windows que ya estaban; None hasta la primera lectura.
    note_ids: Option<std::collections::HashSet<u32>>,
    /// El último que llegó sin poder salir, y cuándo: ya no hay otro en la
    /// esquina que lo diga.
    late_note: Option<(notchi_core::panels::Note, f64)>,
    /// La descarga que llegó con el notch ocupado, y cuándo.
    late_download: Option<(PeekKind, f64)>,
    /// Quien avisa de que se arrastra un archivo.
    file_drags: Option<services::file_drag::FileDragWatch>,
    /// Lo de la red que no pudo salir, y cuándo.
    late_net: Option<(NetNews, f64)>,
    /// La última imagen que entró en el historial, y cuándo.
    last_image: Option<(u64, f64)>,
    /// Los que ya se dijeron y aún no están en la lista de Windows.
    early_notes: Vec<u32>,
    /// El último de cada ayudante que no salió porque lo contó su mascota: el
    /// aviso y su app.
    hushed: Vec<(Who, u32, String)>,
    /// Los ajustes del cristal que se arrastran en Ajustes, sin guardar
    /// todavía: el notch se dibuja con ellos (D133).
    glass_preview: Option<GlassPrefs>,
    /// Lo mismo, con un estilo sin cristal.
    solid_preview: Option<notchi_core::style_presets::SolidPrefs>,
    /// Por qué no se ve el cristal, como lo sabe la ventana de ajustes.
    glass_off_told: Option<notchi_core::glass::GlassOff>,
    /// Vista previa del deslizador de posición horizontal en Ajustes.
    offset_preview: Option<f32>,
    /// Modo de colocación por arrastre activo desde Ajustes.
    repositioning: bool,
    /// Arrastrando el notch con el botón izquierdo en modo colocación.
    drag_offset: bool,
    /// El último cristal dibujado era claro: tinta oscura, también mientras
    /// está congelado (D133).
    glass_dark_ink: bool,
    /// La skin de Rusty Files que se sigue (D157); None sin ella: suelto, con
    /// el interruptor apagado o en simulación.
    skin: Option<notchi_core::rusty_skin::Skin>,
    /// Vigila la pantalla completa y el primer plano (D93, D94); None si
    /// `hide_fullscreen` está apagado o no arrancó.
    fullscreen_watch: Option<services::fullscreen::FullscreenWatcher>,
    /// El notch, apartado mientras se mantiene una tecla, y el sitio que ocupaba.
    aside: notchi_core::step_aside::Aside,
    aside_spot: Rect,
    side_button: Option<services::side_button::SideButton>,
    /// Una fase del Pomodoro terminó a pantalla completa: suena y se abre al
    /// salir (D93).
    pomodoro_pending: bool,
    /// Lo mismo con el temporizador suelto.
    timer_pending: bool,
    /// Lo que espera ya sonó: vuelve a salir callado.
    clock_told: bool,
    /// Los atajos de teclado puestos.
    hotkeys: services::hotkeys::Hotkeys,
    /// Cuántas veces se volvió a mirar la pantalla completa desde que se
    /// escondió el notch (D93).
    fullscreen_rechecks: u32,
    /// El cargador, para avisar solo cuando cambia (D89).
    charger: ChargerWatch,
    /// Internet, con su espera de 3 s (D89, D95).
    net: NetWatch,
    /// La última Wi-Fi conocida, para "Back online" (D95).
    last_wifi: Option<String>,
    /// Ya hay un hilo atento al `dock.json` de Rusty Files.
    row_watched: bool,
    /// El dock al que se espera, para saber cuándo se va.
    dock_awaited: Option<u32>,
    /// El hilo del panel abierto.
    panel_service: Option<services::panels::PanelService>,
    /// Arranca la primera vez que hace falta; en una prueba, nunca.
    microphone: Option<services::microphone::Microphone>,
    /// Se le ha pedido que avise de los cambios.
    mic_heard: bool,
    /// Windows avisa de los cambios del micrófono.
    mic_ear: bool,
    /// Hasta cuándo se queda abierto tras el recorte de la visita.
    snip_until: f64,
    /// El puntero está sobre algo que se pulsa (el punto del micrófono, un
    /// ayudante al lado de la canción): ahí no se abre.
    on_button: bool,
    /// Arranca con el primer icono que se pide.
    app_icons: Option<services::app_icons::AppIcons>,
    /// Los ayudantes han dejado sitio a la canción (`helpers_make_room`).
    helpers_aside: bool,
    /// Lo último que se le dijo al dock de sus islas, y a cuál.
    sides_told: Option<(u32, String)>,
    /// El dock al que se le dijo que la tecla de Windows es de aquí.
    start_told: Option<u32>,
    /// Hasta cuándo no se pone delante: un programa de fondo abre su menú.
    menu_until: f64,
    /// El menú que abrió con el botón derecho, mientras se ve.
    tray_menu: Option<services::tray_menu::Watch>,
    /// Entre los dos contenidos que se funden, la fila se queda quieta.
    row_stays: bool,
    /// El último brillo conocido (el primero se guarda sin HUD, D97).
    brightness: Option<u8>,
    /// Bloq Mayús y la distribución de teclado conocidos (D98).
    caps: Option<bool>,
    num: Option<bool>,
    airplane: Option<bool>,
    lang: Option<(String, String)>,
    /// Cuándo cambió el cargador por última vez (la calma del brillo, D89).
    charger_changed_at: Option<f64>,
    /// Cuándo volvió el PC de suspensión por última vez (D89).
    resumed_at: Option<f64>,
    /// Ya se sabe qué usa la cámara y el micrófono.
    in_use_known: bool,
    /// Cuándo se durmió el PC (hora de pared), y si al desbloquearlo toca
    /// desperezarse.
    slept_at: Option<f64>,
    long_sleep: bool,
    /// Los aparatos que ya se sabe que están.
    gear: notchi_core::devices::news::GearWatch,
    /// Hasta cuándo lo que sale al leer las baterías ya estaba.
    gear_quiet_until: f64,
    /// Las citas de los próximos dos días, si hay que avisar de ellas.
    upcoming: Vec<notchi_core::appointments::Upcoming>,
    /// La que se veía cuando algo la tapó: vuelve a salir, sin sonar.
    appointment_again: Option<notchi_core::appointments::Upcoming>,
    /// `STABAR_SIMULATE=1` al arrancar: se aceptan eventos de prueba (D90).
    simulate: bool,
    /// El cristal del Esmerilado y el Líquido: la copia de la pantalla y la
    /// exclusión de las capturas (D113).
    glass: crate::glass::Glass,
    /// Segundos sin entrada para el reposo y de reposo para dormirse (90 y
    /// 60; con `simulate`, `STABAR_REST_S` y `STABAR_SLEEP_S`; D101).
    rest_after: f64,
    /// `STABAR_REST_S` manda sobre el ajuste de la mascota (solo pruebas).
    rest_env: bool,
    sleep_after: f64,
    /// Si la mascota ya se preocupó por la batería del PC.
    battery_watch: BatteryWatch,
    /// Los ayudantes de IA de Notchi que aquí aún no están conectados.
    notchi_links: notchi_core::agent_hooks::Links,
    /// Falta ofrecer la visita guiada en este arranque: espera a que el notch
    /// esté libre.
    tour_due: bool,
    /// La fila de la barra de tareas se ve de prueba, por la visita guiada.
    row_lent: bool,
    /// Desde cuándo la página cambia los datos de ejemplo por los de verdad.
    dip: Option<f64>,
    /// La pantalla en penumbra tras el notch; en una prueba, solo si se pide.
    dim: crate::dim::Dim,
    dim_in_test: bool,
    /// Lo que la tira de la visita alarga el notch; si se queda quieta mientras
    /// cambia lo de encima; si ya se va; y desde cuándo está o no está.
    coach_shown: f32,
    coach_steady: bool,
    coach_leaves: bool,
    coach_since: f64,
    /// Ya se anotó `rest: asleep` en este reposo.
    asleep_logged: bool,
}

impl App {
    #[allow(clippy::too_many_arguments)]
    fn new(
        hwnd: HWND,
        helper: HWND,
        sink: EventSink,
        rx: Receiver<AppEvent>,
        settings: Settings,
        store: Store,
        settings_writable: bool,
        store_writable: bool,
    ) -> Result<Self> {
        let (monitor, here) = follow::home(&settings, "", None);
        // El tamaño del notch de los ajustes multiplica la escala del monitor.
        let gfx = Gfx::new(monitor.dpi as f32 * settings.scale, hwnd)?;
        let rest_after = settings.mascot_after_s as f64;
        let mut st = AppState::new(settings, store);
        if st.settings.keep_clipboard {
            st.clips = load_clips();
            // Sin su PNG (la caché se puede vaciar) una imagen no es nada.
            st.clips.images.retain(|c| clip_images::path_of(&c.name).is_file());
        }
        clip_images::keep_only(st.clips.images.iter().map(|c| c.name.clone()).collect());
        st.now = clock::mono();
        st.local = clock::local_now();
        let mode = Mode::Closed;
        let clock = FrameClock::start(SendHwnd::new(hwnd), monitor.handle);
        let saved_settings = st.settings.clone();
        let island = Island::new(geom_for_mode(&mode, &st, false));
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        Ok(Self {
            hwnd,
            helper,
            gfx,
            st,
            island,
            mode,
            input: Input::default(),
            hits: Vec::new(),
            hovering: false,
            hover: HoverFsm::new(),
            expanded: false,
            planner_open: false,
            big_surface: false,
            text_focus: false,
            update_from_notch: false,
            ime_caret: None,
            prev_foreground: HWND::default(),
            monitor,
            follow: follow::Following::on(here),
            clock,
            last_motion: false,
            gpu_idle_armed: false,
            volume_logged: -1.0,
            peek: None,
            peek_until: 0.0,
            water_queue: ReminderQueue::default(),
            task_alerts: TaskAlerts::default(),
            presence: water::Presence::new(clock::signed_in()),
            sink,
            services: None,
            rx,
            last_frame_t: 0.0,
            surface: Surface::default(),
            cx: 0.0,
            prev_canvas_px: None,
            mask: None,
            shown: false,
            exit_code: 0,
            saved_settings,
            settings_writable,
            store_writable,
            saved_store_hash: None,
            saver: Saver::default(),
            clip_listening: false,
            downloads: None,
            big_store_logged: false,
            pomodoro_due: None,
            dbl_press: false,
            last_click: None,
            own_copy: None,
            copies: 0,
            read_after: 0,
            blur_on_release: false,
            peek_held: false,
            peek_end_at: None,
            jump: None,
            shelf_visible: false,
            pending_deferred: Vec::new(),
            moved_watch: Vec::new(),
            drag_out_at: 0.0,
            high_surrogate: None,
            wheel_acc: 0.0,
            wheel_t: 0.0,
            page_switch_t: 0.0,
            swipe: Swipe::default(),
            pull: Pull::default(),
            shrank_at: f64::NEG_INFINITY,
            last_mouse: Point::new(0.0, 0.0),
            outgoing: None,
            slide: None,
            left_at: f64::NEG_INFINITY,
            left: None,
            tray: None,
            tray_retries: 0,
            taskbar_created_msg,
            fullscreen: false,
            locked: false,
            hud: None,
            settings_win: None,
            bar: None,
            note_ids: None,
            late_note: None,
            late_download: None,
            file_drags: None,
            late_net: None,
            last_image: None,
            early_notes: Vec::new(),
            hushed: Vec::new(),
            glass_preview: None,
            solid_preview: None,
            glass_off_told: None,
            offset_preview: None,
            repositioning: false,
            drag_offset: false,
            glass_dark_ink: false,
            skin: None,
            fullscreen_watch: None,
            aside: Default::default(),
            aside_spot: Rect::new(0.0, 0.0, 0.0, 0.0),
            side_button: None,
            pomodoro_pending: false,
            timer_pending: false,
            clock_told: false,
            hotkeys: services::hotkeys::Hotkeys::new(helper),
            fullscreen_rechecks: 0,
            charger: ChargerWatch::default(),
            net: NetWatch::default(),
            last_wifi: None,
            row_watched: false,
            dock_awaited: None,
            panel_service: None,
            microphone: None,
            mic_heard: false,
            mic_ear: false,
            snip_until: 0.0,
            on_button: false,
            app_icons: None,
            helpers_aside: false,
            sides_told: None,
            start_told: None,
            menu_until: 0.0,
            tray_menu: None,
            row_stays: false,
            brightness: None,
            caps: None,
            num: None,
            airplane: None,
            lang: None,
            charger_changed_at: None,
            resumed_at: None,
            in_use_known: false,
            slept_at: None,
            long_sleep: false,
            upcoming: Vec::new(),
            appointment_again: None,
            gear: Default::default(),
            gear_quiet_until: clock::mono() + GEAR_SETTLE_S,
            simulate: std::env::var("STABAR_SIMULATE").is_ok_and(|v| v == "1"),
            glass: crate::glass::Glass::new(glass_capture_test(
                std::env::var("STABAR_SIMULATE").ok().as_deref(),
                std::env::var("STABAR_GLASS_CAPTURE").ok().as_deref(),
            )),
            rest_after,
            rest_env: false,
            sleep_after: SLEEP_AFTER_S,
            battery_watch: BatteryWatch::default(),
            notchi_links: Default::default(),
            tour_due: false,
            row_lent: false,
            dip: None,
            dim: Default::default(),
            dim_in_test: false,
            coach_shown: 0.0,
            coach_steady: false,
            coach_leaves: false,
            coach_since: 0.0,
            asleep_logged: false,
        })
    }

    fn start(&mut self) {
        self.layout_surface();
        self.sync_follow();
        self.refresh_skin();
        // Suelto y sin Rusty Files no hay carpeta que vigilar; si llega después,
        // se mira cada vez que se abre el notch.
        let there = |f: &std::path::PathBuf| f.parent().is_some_and(|d| d.is_dir());
        if let Some(file) = crate::addon::look_path().filter(|f| self.sees_rusty_files() && there(f)) {
            services::look_watch::start(file, self.sink.clone());
        }
        self.watch_row();
        self.refresh_motion();
        self.look_at_touchpad();
        self.st.power = services::power::query();
        // El primer valor se guarda sin avisar (D89).
        self.charger.update(self.st.power.has_battery, self.st.power.ac_online);
        services::power::register(self.helper);
        if self.simulate {
            pinfo!("sim: test events accepted (STABAR_SIMULATE)");
            let secs = |var: &str| std::env::var(var).ok().and_then(|v| v.parse::<f64>().ok()).filter(|s| *s > 0.0);
            self.rest_env = secs("STABAR_REST_S").is_some();
            self.rest_after = secs("STABAR_REST_S").unwrap_or(self.st.settings.mascot_after_s as f64);
            self.sleep_after = secs("STABAR_SLEEP_S").unwrap_or(SLEEP_AFTER_S);
        }
        if self.st.settings.hide_in_capture {
            window::hide_in_capture(self.hwnd, true);
        }
        if self.st.settings.hide_fullscreen {
            match services::fullscreen::FullscreenWatcher::start(self.helper, self.sink.clone()) {
                Ok(w) => self.fullscreen_watch = Some(w),
                Err(e) => pwarn!("fullscreen: service not started ({e})"),
            }
        }
        // Los servicios, cuando el primer frame ya salió (O41): crearlos
        // (COM, WinRT, sus hilos) no compite con él.
        unsafe {
            SetTimer(self.hwnd, TIMER_SERVICES, SERVICES_DELAY_MS, None);
        }
        self.set_pace();
        self.try_add_tray();
        // `notchi.exe --settings` sin otra instancia: arranca y abre Ajustes
        // (con otra, la orden va a esa; D141).
        self.sync_clip_listener();
        self.sync_downloads();
        self.sync_file_drag();
        self.hotkeys.set(&self.st.settings.shortcuts, false);
        if std::env::args().skip(1).any(|a| a == "--settings") {
            self.open_settings();
        }
        // La clave Run solo se lee (por si la cambiaron fuera); si no está y
        // el usuario no ha contestado, se le pregunta en el notch.
        autostart::report(self.sink.clone(), None);
        services::update::init(self.sink.clone());
        services::settings_file::init(self.sink.clone());
        tour::init(self.sink.clone());
        crate::settings_window::guide::init(self.sink.clone());
        if !self.simulate {
            services::update::tell_if_updated();
        }
        self.schedule_update();
        crate::agent_link::report(self.sink.clone(), None);
        self.schedule_minute_timer();
        // "Empezar al iniciar Notchi" (D126): Notchi arranca con Windows, y
        // entonces se entiende que el usuario se acaba de sentar.
        if launch_starts_pomodoro(&self.st.settings) {
            self.st.pomodoro.start(clock::wall());
            pinfo!("pomodoro: started at launch");
        }
        // Primero las tareas: si vencen a la vez, el agua espera (D75).
        self.check_tasks();
        self.check_water();
        self.schedule_rest();
        self.request_frame();
    }

    /// Añade el icono de bandeja; Explorer puede estar ocupado al iniciar
    /// sesión, así que reintenta unas cuantas veces.
    fn try_add_tray(&mut self) {
        if self.tray.is_some() {
            return;
        }
        match Tray::add(self.helper) {
            Ok(t) => {
                self.tray = Some(t);
                self.tray_retries = 0;
            }
            Err(e) => {
                self.tray_retries += 1;
                if self.tray_retries <= 15 {
                    pwarn!("tray icon failed ({e}); retry {} in 2 s", self.tray_retries);
                    unsafe {
                        SetTimer(self.hwnd, TIMER_TRAY, 2000, None);
                    }
                } else {
                    pwarn!("tray icon failed ({e}); giving up");
                }
            }
        }
    }

    fn on_menu(&mut self, cmd: tray::MenuCmd) {
        match cmd {
            tray::MenuCmd::Autostart(on) => {
                self.st.settings.autostart = on;
                self.st.cmd(Command::SetAutostart(on));
                self.st.cmd(Command::SaveSettings);
            }
            tray::MenuCmd::Mascot(on) => {
                pinfo!("tray: mascot {}", if on { "on" } else { "off" });
                self.st.settings.mascot = on;
                self.st.cmd(Command::SaveSettings);
                self.check_rest();
                self.request_frame();
            }
            tray::MenuCmd::Dnd(on) => self.set_dnd(on),
            tray::MenuCmd::Minimal(on) => self.set_minimal(on, "tray"),
            tray::MenuCmd::Aside => self.toggle_aside_lock(),
            tray::MenuCmd::Settings => self.open_settings(),
            tray::MenuCmd::Exit => self.st.cmd(Command::Quit),
        }
        self.refresh_settings_window();
    }

    /// Enciende o apaga el modo minimalista (desde la bandeja o con el clic
    /// derecho, `from`). Al encenderlo con el notch abierto, se cierra para
    /// que se vea la raya.
    fn set_minimal(&mut self, on: bool, from: &str) {
        pinfo!("{from}: minimal {}", if on { "on" } else { "off" });
        self.st.settings.minimal = on;
        self.st.cmd(Command::SaveSettings);
        if on && self.expanded {
            self.collapse();
        }
        self.check_rest();
        self.request_frame();
        self.refresh_settings_window();
    }

    /// El clic derecho sobre el notch, según `settings.right_click` (D135).
    /// Con una sola pantalla, "Otra pantalla" no hace nada.
    fn on_right_click(&mut self) {
        match self.st.settings.right_click {
            RightClick::Minimal => self.set_minimal(!self.st.settings.minimal, "click"),
            RightClick::NextMonitor => {
                let list: Vec<(String, String, bool)> = window::displays().into_iter().map(|d| (d.id, d.name, d.primary)).collect();
                // Siguiendo al usuario, desde donde esté; y allí se queda.
                let now = match notchi_core::follow::follows(&self.st.settings) {
                    Some(_) => MonitorChoice::Device {
                        id: self.follow.here.clone(),
                        name: String::new(),
                    },
                    None => self.st.settings.monitor.clone(),
                };
                match next_monitor(&now, &list) {
                    Some(m) => {
                        pinfo!("click: next monitor");
                        let mut s = self.st.settings.clone();
                        s.monitor = m;
                        self.apply_settings(s);
                    }
                    None => pinfo!("click: next monitor, but only one"),
                }
            }
        }
    }

    /// Al irse, Windows vuelve a enseñar sus avisos y su barra de volumen.
    fn leave_windows_alone(&mut self) {
        if !self.simulate {
            services::panels::quiet::give_back_now(false);
            services::windows_hud::set(false);
        }
    }

    /// Lo que Windows deja de enseñar por su cuenta: sus avisos y su barra de
    /// volumen.
    fn sync_windows(&mut self, before: Option<&Settings>) {
        if self.simulate {
            return;
        }
        self.sync_windows_hud();
        let calm = self.st.settings.calms_windows();
        // Al arrancar, también apagado: puede quedar algo por devolver.
        if before.is_none_or(|b| b.calms_windows() != calm) {
            services::panels::quiet::hold(calm);
            // El panel abierto lo dice ya, sin esperar a volver a leerlo.
            if self.st.panels.quiet.is_some() {
                self.st.panels.expect(&notchi_core::panels::Do::Quiet(calm), clock::mono());
            }
        }
    }

    fn sync_windows_hud(&mut self) {
        let s = &self.st.settings;
        services::windows_hud::set(!self.simulate && s.hide_windows_hud && (s.huds.volume || s.huds.brightness));
    }

    fn shutdown(&mut self) -> i32 {
        self.leave_windows_alone();
        dragdrop::revoke(self.hwnd);
        self.follow.watch = None;
        // Devuelve el sitio que reservaba.
        self.bar = None;
        self.glass.stop(self.hwnd, &mut self.gfx);
        // Antes de destruir la auxiliar: quita su registro AppBar y los ganchos.
        if let Some(w) = self.fullscreen_watch.take() {
            w.stop();
        }
        // Primero lo que no se puede perder (O27); parar los servicios espera.
        self.save_now();
        self.save_settings_now();
        self.save_clips();
        if !self.st.settings.keep_clipboard {
            clip_images::wipe();
        }
        self.saver.flush(SAVE_FLUSH);
        if self.clip_listening {
            services::clipboard::listen(self.helper, false);
        }
        self.services = None;
        if let Some(t) = self.tray.take() {
            t.remove();
        }
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyWindow(self.helper);
        }
        self.exit_code
    }

    /// Salir del bucle de mensajes. Nunca llamar a DestroyWindow con la app
    /// prestada: WM_DESTROY reentraría y se perdería.
    fn quit(&mut self, code: i32) {
        self.exit_code = code;
        self.clock.set_active(false);
        unsafe { PostQuitMessage(code) };
    }

    pub fn request_frame(&mut self) {
        // Sin esperar al siguiente de los ambientales, que puede tardar un
        // segundo: lo que se pide así contesta al usuario.
        self.clock.set_divisor(1);
        self.clock.set_active(true);
    }

    /// Cambia el renderer a `dpi` y dimensiona la ventana para esa escala.
    fn set_dpi(&mut self, dpi: u32) {
        // El tamaño del notch de los ajustes multiplica la escala del monitor,
        // y el del texto de Rusty Files también: crece todo, y nada se corta.
        let text = self.skin.as_ref().map_or(1.0, |s| s.text);
        self.gfx.set_dpi(dpi as f32 * (self.st.settings.scale * text).clamp(0.8, 1.6));
        services::media::set_art_scale(self.gfx.scale());
        self.layout_surface();
    }

    fn effective_offset(&self) -> f32 {
        self.offset_preview.unwrap_or(self.st.settings.notch_offset)
    }

    fn anchor_x_dp(&self) -> f32 {
        let s = self.gfx.scale();
        let mon_w_dp = (self.monitor.rect.right - self.monitor.rect.left) as f32 / s;
        let closed = geom_for_mode(&Mode::Closed, &self.st, false);
        notchi_core::placement::anchor_x(self.effective_offset(), mon_w_dp, closed.w, shoulder_for(closed.r))
    }

    /// Centro horizontal local (dp) para un cuerpo `g`, incluyendo el
    /// desplazamiento hacia dentro junto a un borde del monitor.
    fn shifted_cx(&self, g: Geom) -> f32 {
        let s = self.gfx.scale();
        let mon_w_dp = (self.monitor.rect.right - self.monitor.rect.left) as f32 / s;
        let anchor = self.anchor_x_dp();
        let clamped = notchi_core::placement::clamped_center_x(anchor, mon_w_dp, g.w, shoulder_for(g.r));
        self.cx + (clamped - anchor)
    }

    fn sync_island_shift(&mut self) {
        let s = self.gfx.scale();
        let mon_w_dp = (self.monitor.rect.right - self.monitor.rect.left) as f32 / s;
        let anchor = self.anchor_x_dp();
        let tgt = self.island.target();
        let clamped = notchi_core::placement::clamped_center_x(anchor, mon_w_dp, tgt.w, shoulder_for(tgt.r));
        let desired_shift = clamped - anchor;
        if self.repositioning || self.offset_preview.is_some() {
            self.island.snap_shift(desired_shift);
        } else if (desired_shift - self.island.shift_target()).abs() > 0.05 {
            self.island.set_shift(desired_shift);
        }
    }

    fn set_repositioning(&mut self, on: bool) {
        if self.repositioning == on {
            return;
        }
        self.repositioning = on;
        if on {
            if self.aside.away() {
                self.set_aside(false);
            }
            self.collapse();
            self.sync_island_shift();
        } else if self.drag_offset {
            self.drag_offset = false;
            unsafe {
                let _ = ReleaseCapture();
            }
            self.save_settings();
        }
        self.request_frame();
    }

    /// Dimensiona y coloca la ventana para el notch más grande que puede
    /// mostrar: el modo Letras, o el planificador mientras está abierto o
    /// encogiendo (`big_surface`, D62), más el rebote del muelle. El notch se
    /// dibuja centrado en ella y siempre en el mismo sitio de la pantalla. Se
    /// llama al principio de cada frame: si el tamaño no cambia, no hace nada.
    fn layout_surface(&mut self) {
        let s = self.gfx.scale();
        let mon_w = self.monitor.rect.right - self.monitor.rect.left;
        let avail_h = (self.monitor.work.bottom - self.monitor.top()) as f32 / s;
        self.st.planner_size = planner_size(mon_w as f32 / s, avail_h);
        let widest = pages::LYRICS_W.max(self.st.settings.notch_width.dp());
        let (bw, bh) = if self.big_surface {
            let (pw, ph) = self.st.planner_size;
            (widest.max(pw), pages::PAGE_H.max(ph))
        } else {
            (widest, pages::PAGE_H)
        };
        let (w, h) = surface_size(&self.island, bw, bh, s, mon_w);
        let (sx, cx) = notchi_core::placement::surface_and_cx(self.anchor_x_dp(), w, self.monitor.rect.left, mon_w, s);
        let surface = Surface {
            x: sx,
            y: self.monitor.top(),
            w,
            h,
        };
        let cx_changed = (cx - self.cx).abs() > 0.01;
        if surface != self.surface || cx_changed {
            let resized = (surface.w, surface.h) != (self.surface.w, self.surface.h);
            self.surface = surface;
            self.cx = cx;
            self.prev_canvas_px = None;
            self.mask = None;
            if resized {
                if let Err(e) = self.gfx.set_surface(w, h) {
                    pwarn!("window surface {w}x{h} failed: {e}");
                }
            }
            // Otra pantalla u otra escala: sus paneles van bajo el nuevo sitio.
            self.tell_sides();
            self.sync_win_key();
        }
    }

    /// Escribe los ajustes solo si cambiaron y el archivo se puede sobrescribir.
    /// Guarda `settings.json` dentro de medio segundo, una vez por ráfaga de
    /// cambios (un contador mantenido, el interruptor que empieza una
    /// animación): nunca dentro del frame (O10, A18). Al salir y al cerrar
    /// sesión se guarda al momento con `save_settings_now`.
    fn save_settings(&mut self) {
        unsafe {
            SetTimer(self.hwnd, TIMER_SAVE_SETTINGS, 500, None);
        }
    }

    fn save_settings_now(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_SAVE_SETTINGS);
        }
        let path = paths::settings_path();
        if self.st.settings == self.saved_settings && !self.saver.failed(&path) {
            return;
        }
        if !self.settings_writable {
            pwarn!("settings.json couldn't be read at start; not overwriting it");
            return;
        }
        // Con sangría: es el que se toca a mano. Lo escribe `saver` (O15).
        match serde_json::to_vec_pretty(&self.st.settings) {
            Ok(bytes) => {
                self.saver.save(path, bytes);
                self.saved_settings = self.st.settings.clone();
            }
            Err(e) => pwarn!("saving settings failed: {e}"),
        }
    }

    /// Algo de `store` cambió: las vistas de las tareas se rehacen (O25) y
    /// se guarda dentro de medio segundo.
    fn store_changed(&mut self) {
        self.st.store_rev += 1;
        unsafe {
            SetTimer(self.hwnd, TIMER_SAVE, 500, None);
        }
    }

    fn save_now(&mut self) {
        if !self.store_writable {
            pwarn!("data.json is read-only this session (unreadable or from a newer version); not overwriting it");
            return;
        }
        // Compacto (O17) y solo si cambió algo desde el último guardado (O16).
        let bytes = match serde_json::to_vec(&self.st.store) {
            Ok(b) => b,
            Err(e) => {
                pwarn!("saving data failed: {e}");
                return;
            }
        };
        let hash = fnv64(&bytes);
        let path = paths::store_path();
        if self.saved_store_hash == Some(hash) && !self.saver.failed(&path) {
            return;
        }
        if bytes.len() > BIG_STORE && !self.big_store_logged {
            // Cuando pase de aquí, compensa sacar el historial a su archivo (O42, A11).
            self.big_store_logged = true;
            pinfo!(
                "data.json is {} KB; the task history could move to its own file",
                bytes.len() / 1024
            );
        }
        // El disco, en el hilo de `saver` (O15).
        self.saver.save(path, bytes);
        self.saved_store_hash = Some(hash);
    }

    fn release_mouse(&mut self) {
        self.input.down = false;
        self.input.pressed_id = None;
        unsafe {
            let _ = ReleaseCapture();
        }
    }

    // ------------------------------------------------------------ mensajes

    fn handle_island(&mut self, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        match msg {
            WM_APP_FRAME => {
                // Limpiar `pending` después del frame, para que un frame lento
                // no deje la cola siempre ocupada (eso mataría WM_TIMER).
                let tick = self.clock.tick();
                self.frame(Some(tick));
                self.clock.frame_handled();
                // Lo modal que pidió un comando del frame (sacar del Shelf).
                deferred.append(&mut self.pending_deferred);
                Some(LRESULT(0))
            }
            WM_APP_EVENT => {
                while let Ok(ev) = self.rx.try_recv() {
                    self.on_event(ev);
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_TIMER => {
                self.on_timer(wp.0);
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                if self.drag_offset {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        let s = self.gfx.scale();
                        let mon_w_dp = (self.monitor.rect.right - self.monitor.rect.left) as f32 / s;
                        let x_dp = (pt.x - self.monitor.rect.left) as f32 / s;
                        let closed = geom_for_mode(&Mode::Closed, &self.st, false);
                        let off = notchi_core::placement::offset_from_x(x_dp, mon_w_dp, closed.w, shoulder_for(closed.r), true);
                        if (off - self.st.settings.notch_offset).abs() > 1e-4 {
                            self.st.settings.notch_offset = off;
                            self.layout_surface();
                            self.sync_bar();
                            self.refresh_settings_window();
                            self.request_frame();
                        }
                    }
                    return Some(LRESULT(0));
                }
                if self.repositioning {
                    return Some(LRESULT(0));
                }
                let p = self.mouse_dip(lp);
                if self.over_stale_mask(p) {
                    self.last_mouse = p;
                    // El puntero está sobre una parte de la máscara que el
                    // contorno ya dejó: no está sobre el notch.
                    if self.hovering {
                        self.pointer_left();
                    }
                    return Some(LRESULT(0));
                }
                if self.aside.locked() && !self.expanded {
                    // Llegó antes de que tocara mirar: se aparta sin llegar a abrirse.
                    self.aside_step();
                    if self.aside.away() {
                        return Some(LRESULT(0));
                    }
                }
                self.input.mouse = Some(p);
                self.last_mouse = p;
                if !self.hovering && !is_real_move(p, self.peek_end_at) {
                    // El reenvío de Windows tras terminar un aviso, sin que el
                    // puntero se mueva: no cuenta como entrar (D78).
                    self.input.mouse = None;
                    return Some(LRESULT(0));
                }
                self.peek_end_at = None;
                if !self.hovering
                    && !counts_as_entering(
                        self.expanded,
                        self.peek.is_some(),
                        clock::mono() - self.left_at,
                        self.target_hover_rect().contains(p),
                    )
                {
                    // Sobre lo que queda de un aviso que se encoge (D78).
                    self.input.mouse = None;
                    return Some(LRESULT(0));
                }
                if !self.hovering {
                    self.hovering = true;
                    self.track_leave();
                    self.want_side_button(true);
                    let now = clock::mono();
                    if !self.expanded && self.peek.is_none() && self.on_mascot(p) {
                        // Sobre la mascota: se deja acariciar un momento, y al
                        // irse se abre el notch.
                        self.st.visits.hurry(now);
                        self.st.crowd.hurry(now);
                        self.arm_visit();
                        self.on_button = self.holds(p);
                    } else if !self.expanded && self.peek.is_some() {
                        // Sobre el aviso: no abre la página y no caduca mientras se lee.
                        self.peek_held = false;
                        unsafe {
                            let _ = KillTimer(self.hwnd, TIMER_PEEK);
                        }
                    } else if !self.expanded && now - self.left_at < REOPEN_S {
                        // De vuelta al notch mientras aún se cierra.
                        self.come_back();
                    } else if self.over_mic(p) {
                        // No se abre: taparía lo que se va a pulsar.
                        self.on_button = true;
                    } else {
                        self.hover.pointer_inside(now);
                        self.sync_hover_timer();
                    }
                } else if p.y < EDGE_DP && !self.expanded && self.peek.is_none() && self.mascot_out() {
                    // De la mascota al borde: se abre sin esperar a que se vaya.
                    self.hover.pointer_inside(clock::mono());
                    self.sync_hover_timer();
                } else if self.holds(p) != self.on_button {
                    self.on_button = !self.on_button;
                    if self.on_button {
                        self.hover.pointer_outside(clock::mono());
                    } else if !self.expanded && self.peek.is_none() && !self.on_mascot(p) {
                        // De ahí al resto del notch: como si acabara de entrar.
                        self.hover.pointer_inside(clock::mono());
                    }
                    self.sync_hover_timer();
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                // Arrastrando algo (una barra) se sale sin haberse ido: se mira
                // al soltar.
                if !self.input.down && !self.held_by_snip() {
                    self.pointer_left();
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if self.repositioning {
                    self.drag_offset = true;
                    unsafe { SetCapture(self.hwnd) };
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                let p = self.mouse_dip(lp);
                self.dbl_press = msg == WM_LBUTTONDBLCLK;
                self.input.mouse = Some(p);
                self.input.down = true;
                self.input.just_pressed = true;
                self.input.press_pos = Some(p);
                (self.input.ctrl, self.input.shift) = press_mods(wp.0);
                let hit = self.hit_at(p);
                self.input.pressed_id = hit.map(|h| h.id);
                unsafe { SetCapture(self.hwnd) };
                if !self.expanded && self.peek.is_some() && self.input.pressed_id.is_some() {
                    // Un botón del aviso (Drink): lo atiende la interfaz al soltar.
                } else if let Some(work) = self.worker_at(p) {
                    // Trabaja para una sesión: al soltar se va a su ventana, y
                    // mientras tanto el notch no se abre. La segunda pulsación
                    // de un doble clic no vuelve a ir.
                    self.hover.force_close();
                    self.sync_hover_timer();
                    self.jump = (!self.dbl_press).then_some(work);
                } else if !self.expanded && self.peek.is_none() && self.pettable_at(p) {
                    // Una caricia. El saludo, si aún duraba, acaba en ella.
                    if self.st.mascot.take().is_some() {
                        unsafe {
                            let _ = KillTimer(self.hwnd, TIMER_MASCOT);
                        }
                    }
                    self.hover.force_close();
                    self.sync_hover_timer();
                    if self.st.visits.showing().is_none() && !self.st.crowd.is_empty() {
                        let x = self.mascot_x(p).unwrap_or(p.x - self.cx);
                        self.st.crowd.pet(x, clock::mono(), self.st.settings.antics());
                    } else {
                        if self.st.visits.showing().is_none() {
                            self.visits_by(None);
                        }
                        self.st.visits.pet(clock::mono(), self.st.settings.antics());
                    }
                    self.arm_visit();
                } else if self.over_mic(p) {
                    // Lo atiende la interfaz al soltar, y el notch no se abre.
                } else if !self.expanded && !self.dbl_press {
                    // Un clic sobre el notch cerrado lo abre sin esperar al
                    // retardo; sobre un aviso, en su página (Agua, To-do). La
                    // segunda pulsación de un doble clic no: si tocaba abrirlo,
                    // ya lo abrió la primera; si no, la primera fue un botón
                    // del aviso, como Drink (D78).
                    if self.peek.is_some() {
                        // Se pulsa el aviso, no lo que se dejó abierto antes.
                        self.left = None;
                    }
                    if let Some(page) = self
                        .peek
                        .as_ref()
                        .and_then(peek_page)
                        .filter(|p| pages::page_on(*p, &self.st.settings.pages))
                    {
                        self.set_page(page);
                    }
                    let over = match self.peek {
                        Some(PeekKind::PhaseOver) => Some(Choice::Focus),
                        Some(PeekKind::TimerOver) => Some(Choice::Timer),
                        _ => None,
                    };
                    self.hover.pointer_inside(clock::mono());
                    self.come_back();
                    // La página enseña la cuenta de la que hablaba el aviso.
                    if let Some(what) = over.filter(|_| self.expanded) {
                        self.st.clocks.chosen = what;
                    }
                } else if press_releases_focus(self.text_focus, hit.map(|h| h.cursor)) {
                    // Fuera de un campo: el campo pierde el cursor ya, y el
                    // teclado vuelve a la otra ventana al terminar el clic; si
                    // el clic abre el planificador, se queda (D79). Sobre otro
                    // campo, el foco pasa a él sin devolver el teclado a nadie.
                    self.input.focused = None;
                    self.input.edit = None;
                    self.blur_on_release = true;
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                if self.drag_offset {
                    self.drag_offset = false;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.save_settings();
                    self.refresh_settings_window();
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                if self.repositioning {
                    return Some(LRESULT(0));
                }
                let p = self.mouse_dip(lp);
                self.input.mouse = Some(p);
                let hit = self.hit_at(p).map(|h| h.id);
                let on = hit.filter(|h| self.input.pressed_id == Some(*h));
                if let Some(h) = on {
                    if press_clicks(self.dbl_press, h) {
                        self.input.clicked = Some((h, MouseButton::Left));
                    }
                    if self.dbl_press && self.last_click == on {
                        self.input.doubled = on;
                    }
                }
                self.last_click = on;
                let jump = self.jump.take();
                if self.input.down {
                    self.input.released = self.input.pressed_id.map(|id| (id, p));
                }
                self.dbl_press = false;
                self.release_mouse();
                if let Some((who, session)) = jump.filter(|_| !self.expanded && self.hovering_inside(p)) {
                    self.go_to_session(who, Some(session));
                }
                if !self.hovering_inside(p) {
                    self.input.mouse = None;
                    if self.hovering {
                        self.pointer_left();
                    }
                } else if self.hovering {
                    // El aviso de que se fue pudo gastarse durante el arrastre.
                    self.track_leave();
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_CAPTURECHANGED_ => {
                if lp.0 != self.hwnd.0 as isize {
                    if self.drag_offset {
                        self.drag_offset = false;
                        self.save_settings();
                        self.request_frame();
                    }
                    if self.input.down || self.input.pressed_id.is_some() {
                        self.input.down = false;
                        self.input.pressed_id = None;
                        self.jump = None;
                        if self.hovering {
                            // Si ya estaba fuera, Windows lo dice enseguida.
                            self.track_leave();
                        }
                        self.request_frame();
                    }
                }
                Some(LRESULT(0))
            }
            WM_SYSCOMMAND if (wp.0 & 0xFFF0) == SC_CLOSE as usize => {
                // Alt+F4 escribiendo en un campo solo cierra el notch, no la app.
                self.blur_text();
                self.collapse();
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                // El menú sale solo desde el icono de la bandeja (D115): el clic
                // derecho sobre el notch alterna el modo minimalista (D117) o
                // lo lleva a la pantalla siguiente (D135), según el ajuste,
                // salvo escribiendo o con el planificador abierto.
                // En un icono de la fila con menú, abre el suyo.
                let id = self.hit_at(self.mouse_dip(lp)).map(|h| h.id);
                let menu = |id: &u64| pages::taskbar::has_menu(*id) || pages::panels::more::is_tray(*id, &self.st.panels);
                if let Some(id) = id.filter(|id| self.expanded && menu(id)) {
                    self.input.clicked = Some((id, MouseButton::Right));
                    self.request_frame();
                } else if right_click_acts(self.text_focus, self.planner_open) {
                    self.on_right_click();
                }
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) & 0xffff) as u16 as i16 as f32 / WHEEL_DELTA as f32;
                let now = clock::mono();
                self.pull.feel(delta, self.st.touchpad, now);
                if !self.expanded && self.peek.is_some() {
                    // Hacia abajo sobre un aviso: se va y el notch se abre como
                    // siempre. Lo que quede del gesto no cambia de página.
                    if self.pull.opens(delta, self.st.touchpad, now) {
                        self.dismiss_peek();
                        self.come_back();
                        self.page_switch_t = now;
                    }
                    return Some(LRESULT(0));
                }
                if self.swipe.step_vertical(delta, now) {
                    self.input.wheel += delta;
                    self.request_frame();
                }
                Some(LRESULT(0))
            }
            // Dos dedos a los lados (o la rueda que se inclina): la página
            // siguiente o la anterior, una por gesto.
            WM_MOUSEHWHEEL => {
                let delta = ((wp.0 >> 16) & 0xffff) as u16 as i16 as f32 / WHEEL_DELTA as f32;
                let now = clock::mono();
                if let Mode::Panel(_) = self.mode {
                    if let Some(forward) = self.swipe.step(delta, now) {
                        self.page_switch_t = now;
                        self.step_panel(forward);
                    }
                } else if self.tour_step().is_some() {
                    if let Some(forward) = self.swipe.step(delta, now) {
                        self.page_switch_t = now;
                        self.turn_tour(forward);
                    }
                } else if let (Some(p), Some(forward)) = (wheel_page(&self.mode), self.swipe.step(delta, now)) {
                    let toggles = self.st.settings.pages;
                    self.set_page(if forward { p.next_on(&toggles) } else { p.prev_on(&toggles) });
                    // Lo que el gesto se tuerza hacia arriba o abajo no pasa otra.
                    self.page_switch_t = now;
                    self.request_frame();
                }
                Some(LRESULT(0))
            }
            WM_SETCURSOR => {
                let id = if self.repositioning {
                    IDC_SIZEWE
                } else {
                    let kind = self
                        .input
                        .mouse
                        .and_then(|p| self.hit_at(p))
                        .map(|h| h.cursor)
                        .unwrap_or(CursorKind::Arrow);
                    match kind {
                        CursorKind::Arrow => IDC_ARROW,
                        CursorKind::Hand => IDC_HAND,
                        CursorKind::Text => IDC_IBEAM,
                    }
                };
                unsafe {
                    if let Ok(c) = LoadCursorW(None, id) {
                        SetCursor(c);
                    }
                }
                Some(LRESULT(1))
            }
            WM_MOUSEACTIVATE => Some(LRESULT(if self.text_focus {
                MA_ACTIVATE as isize
            } else {
                MA_NOACTIVATE as isize
            })),
            WM_CHAR => {
                if self.text_focus {
                    if let Some(c) = crate::typing::typed(&mut self.high_surrogate, wp.0 as u32) {
                        self.input.keys.push(KeyInput::Char(c));
                        self.request_frame();
                    }
                }
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                let vk = VIRTUAL_KEY(wp.0 as u16);
                // Escape sin campo enfocado cierra el menú o el editor de lista
                // que se vea y, si no hay, el planificador (D63, D72).
                if self.planner_open && vk == VK_ESCAPE && self.input.focused.is_none() {
                    let p = &mut self.st.ui.planner;
                    if p.menu.take().is_none() && p.list_edit.take().is_none() {
                        self.close_planner(true);
                    }
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                if self.text_focus {
                    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                    let k = if wants_paste(vk, ctrl, self.input.focused.is_some()) {
                        // Ctrl+V en un campo: el texto del portapapeles, en el hilo de UI (D55, D71).
                        services::clipboard::read_text(self.hwnd).map(KeyInput::Paste)
                    } else {
                        map_key(vk, ctrl, shift)
                    };
                    if let Some(k) = k {
                        self.input.keys.push(k);
                    }
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                // Sin foco de texto, las flechas que lleguen cambian de página.
                if self.expanded {
                    match vk {
                        VK_LEFT | VK_RIGHT if self.tour_step().is_some() => self.turn_tour(vk == VK_RIGHT),
                        VK_LEFT => self.set_page(self.st.page.prev_on(&self.st.settings.pages)),
                        VK_RIGHT => self.set_page(self.st.page.next_on(&self.st.settings.pages)),
                        _ => return None,
                    }
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                None
            }
            WM_ACTIVATE => {
                if (wp.0 & 0xffff) as u32 == WA_INACTIVE && self.text_focus {
                    self.text_focus = false;
                    self.input.focused = None;
                    self.input.edit = None;
                    self.set_noactivate(true);
                    // Inicio se abrió para escribir: otra ventana delante lo cierra.
                    if self.st.panel == Some(notchi_core::panels::Kind::Start) {
                        self.collapse();
                    }
                    // El teclado lo tenía abierto aunque el puntero ya no esté.
                    self.let_go();
                    self.request_frame();
                }
                // Un clic fuera del notch (otra ventana se activa) cierra el
                // planificador; el foco ya lo tiene quien lo cogió (D63).
                if (wp.0 & 0xffff) as u32 == WA_INACTIVE && self.planner_open {
                    self.close_planner(false);
                }
                None
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION => {
                // La ventana de composición del IME, junto al cursor (D56);
                // el resto lo hace DefWindowProc, que manda el resultado como WM_CHAR.
                if let (true, Some(caret)) = (self.text_focus, self.ime_caret) {
                    crate::typing::place_ime(self.hwnd, caret, self.gfx.scale(), 0);
                }
                None
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                self.refresh_monitor();
                self.refresh_skin();
                self.refresh_motion();
                if msg == WM_DISPLAYCHANGE {
                    self.glass.screens_changed();
                    self.request_frame();
                }
                Some(LRESULT(0))
            }
            WM_APP_GPU_READY => {
                // El frame siguiente recoge el dispositivo (O30).
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.quit(0);
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_helper(&mut self, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        if msg == self.taskbar_created_msg && msg != 0 {
            // Explorer reiniciado: el icono hay que volver a ponerlo, y el
            // registro AppBar de la pantalla completa también.
            self.sync_windows(None);
            if let Some(w) = &self.fullscreen_watch {
                w.on_taskbar_created();
            }
            if let Some(t) = self.tray.take() {
                t.remove();
            }
            self.tray_retries = 0;
            self.try_add_tray();
            if let Some(b) = &mut self.bar {
                b.explorer_back();
            }
            return Some(LRESULT(0));
        }
        if self.follow.watch.as_ref().is_some_and(|w| w.is_monitor_change(msg, wp)) {
            self.follow_soon();
            return Some(LRESULT(0));
        }
        match msg {
            WM_APP_TRAY => {
                let ev = (lp.0 & 0xffff) as u32;
                match ev {
                    WM_LBUTTONUP => {
                        if self.expanded {
                            self.collapse();
                        } else {
                            self.expand();
                        }
                        self.request_frame();
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        let mut pt = POINT::default();
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                        }
                        deferred.push(Deferred::Menu(pt));
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_WTSSESSION_CHANGE => {
                // Bloquear la sesión para la copia de la pantalla (Windows la
                // niega y se reintentaría toda la noche); desbloquear la vuelve
                // a encender con el siguiente frame (D116).
                match wp.0 {
                    WTS_SESSION_LOCK => {
                        self.locked = true;
                        // Lo que se suelte con la sesión bloqueada no se sabrá.
                        (self.aside.key, self.aside.button) = (false, false);
                        self.aside_step();
                        self.glass.stop(self.hwnd, &mut self.gfx);
                    }
                    WTS_SESSION_UNLOCK => {
                        self.locked = false;
                        self.stretch_awake();
                        self.check_appointments();
                        self.request_frame();
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_POWERBROADCAST => {
                if wp.0 == PBT_APMSUSPEND as usize {
                    self.slept_at = Some(clock::wall());
                }
                if wp.0 == PBT_APMRESUMEAUTOMATIC as usize {
                    self.on_event(AppEvent::Resumed);
                }
                services::power::setting_changed(wp, lp);
                let p = services::power::query();
                self.on_event(AppEvent::Power(p));
                self.request_frame();
                Some(LRESULT(1))
            }
            WM_COPYDATA if crate::agent_link::is_ours(lp) => {
                if let Some(s) = crate::agent_link::received(lp) {
                    self.on_agent(&s);
                }
                Some(LRESULT(1))
            }
            WM_COPYDATA if self.simulate => {
                // SAFETY: WM_COPYDATA trae un COPYDATASTRUCT válido mientras
                // dura el mensaje; el texto se copia antes de volver.
                let cds = unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }?;
                if cds.dwData != sim::COPYDATA_TAG || cds.lpData.is_null() {
                    return None;
                }
                let bytes = unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) };
                match std::str::from_utf8(bytes).ok().and_then(sim::parse) {
                    Some(ev) => {
                        pinfo!("sim: {}", sim::kind(&ev));
                        if let (AppEvent::Media(_) | AppEvent::MediaPlayers(_), Some(s)) = (&ev, self.services.as_mut()) {
                            if s.simulate_media() {
                                self.st.players = Default::default();
                            }
                        }
                        self.on_event(ev);
                        self.request_frame();
                    }
                    None => pwarn!("sim: unknown event"),
                }
                Some(LRESULT(1))
            }
            WM_HOTKEY => {
                if let Some(a) = Action::ALL.get(wp.0) {
                    self.on_shortcut(*a);
                }
                Some(LRESULT(0))
            }
            WM_CLIPBOARDUPDATE => {
                self.on_clipboard_update();
                Some(LRESULT(0))
            }
            WM_APP_REMOTE => {
                // Una segunda instancia (el botón Abrir de Rusty Files, el
                // exe lanzado otra vez o `--quit`; D141).
                let Some(remote) = notchi_core::addon::Remote::from_code(wp.0) else {
                    return Some(LRESULT(0));
                };
                let reply = notchi_core::addon::reply(remote, lp.0 as u32, crate::addon::my_version());
                pinfo!("remote: {remote:?} -> {reply:?}");
                match reply {
                    notchi_core::addon::Reply::OpenSettings => {
                        // Abrir desde Rusty Files: si allí cambió el idioma,
                        // se ve ya (D149).
                        self.reapply_language();
                        self.open_settings();
                        Some(LRESULT(0))
                    }
                    notchi_core::addon::Reply::Quit => {
                        self.quit(0);
                        Some(LRESULT(1))
                    }
                }
            }
            WM_APP_GPU_READY => {
                // El frame siguiente recoge el dispositivo (O30).
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_APP_APPBAR => {
                // `on_appbar_message` también manda el evento por el canal.
                let news = self
                    .fullscreen_watch
                    .as_ref()
                    .and_then(|w| w.on_appbar_message(wp, lp, self.monitor.handle));
                if news.is_none() && self.fullscreen {
                    self.look_again_soon();
                }
                // Pudo quedar libre la pantalla a la que no se podía ir.
                self.follow_soon();
                Some(LRESULT(0))
            }
            WM_INPUT => {
                // Raw Input solo está apuntado en reposo, o para seguir al
                // ratón: el primer ratón o tecla despierta a la mascota. Los
                // datos no se leen (D101).
                if self.follow.resting && self.st.mascot.is_some() {
                    self.leave_rest(RestExit::Input);
                }
                self.follow_mouse();
                None
            }
            WM_QUERYENDSESSION => Some(LRESULT(1)),
            WM_ENDSESSION => {
                self.leave_windows_alone();
                self.save_now();
                self.save_settings_now();
                self.save_clips();
                self.saver.flush(SAVE_FLUSH);
                Some(LRESULT(0))
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                self.refresh_monitor();
                self.refresh_skin();
                self.refresh_motion();
                self.look_at_touchpad();
                None
            }
            WM_TIMECHANGE => {
                self.on_time_change();
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    /// La hora o la zona horaria del sistema cambió: lo que depende de la hora
    /// se recalcula ya, no al minuto siguiente (D80).
    fn on_time_change(&mut self) {
        pinfo!("clock: system time changed");
        self.schedule_minute_timer();
        self.pomodoro_tick();
        self.schedule_pomodoro();
        self.check_appointments();
        services::calendars::look_again();
        self.check_tasks();
        self.check_water();
        self.request_frame();
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_SHELF_RECHECK => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SHELF_RECHECK);
                }
                self.refresh_shelf();
                if let Some(s) = next_recheck(clock::mono() - self.drag_out_at) {
                    unsafe {
                        SetTimer(self.hwnd, TIMER_SHELF_RECHECK, (s * 1000.0).ceil() as u32, None);
                    }
                }
            }
            TIMER_HOVER => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_HOVER);
                }
                // Se iba a cerrar justo al empezar el recorte: espera a que acabe.
                if self.expanded && self.held_by_snip() {
                    return;
                }
                match self.hover.tick(clock::mono()) {
                    Some(HoverEvent::Open) => self.come_back(),
                    Some(HoverEvent::Close) if self.free_to_collapse() => {
                        let was = self.expanded.then_some(self.st.panel);
                        self.collapse();
                        self.left_at = clock::mono();
                        self.left = was;
                    }
                    Some(HoverEvent::Close) | None => {}
                }
                self.sync_hover_timer();
            }
            TIMER_WAKE => unsafe {
                let _ = KillTimer(self.hwnd, TIMER_WAKE);
            },
            TIMER_SAVE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SAVE);
                }
                self.save_now();
            }
            TIMER_SAVE_SETTINGS => self.save_settings_now(),
            TIMER_GLASS_AGAIN => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_GLASS_AGAIN);
                }
                // Con un recorte en marcha no: el notch faltaría en él.
                let newer = self.glass.on_backdrop(self.hwnd, &mut self.gfx);
                if newer || (!services::fullscreen::snipping() && self.glass.look_again()) {
                    self.request_frame();
                }
            }
            TIMER_UPDATE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_UPDATE);
                }
                if !self.update_wanted() {
                } else if self.held(Caller::Pc) || self.peek.is_some() || self.hud.is_some() {
                    self.arm_update(UPDATE_BUSY_S);
                } else {
                    services::update::check(false);
                }
            }
            TIMER_SERVICES => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SERVICES);
                }
                services::keys::set_aside_keys(self.st.settings.aside.keys());
                self.sync_mic();
                self.sync_windows(None);
                if self.services.is_none() {
                    let notice = self.st.settings.appointment_notice > 0;
                    services::calendars::init(self.sink.clone(), self.simulate, notice);
                    self.services = Some(services::Services::start(&self.sink, &needs(&self.st.settings)));
                }
            }
            TIMER_MINUTE => {
                self.schedule_minute_timer();
                // Red de seguridad del reposo: hubo entrada que Raw Input no
                // trajo (una ventana elevada delante, UIPI; D101).
                let now = clock::mono();
                if let Some(m) = self.st.mascot.as_ref() {
                    if !m.greeting() && missed_input(idle_seconds(), now - m.entered()) {
                        self.leave_rest(RestExit::Input);
                    }
                }
                // También la red del Pomodoro: tras dormir el PC, su
                // temporizador puede haberse perdido. Antes que el agua: si
                // vencen a la vez, el aviso espera a que se cierre el notch.
                // Un ayudante del que no se supo más.
                self.play_along();
                self.pomodoro_tick();
                self.check_appointments();
                self.check_tasks();
                self.check_water();
                self.check_moves();
                self.offer_tour();
                if services::windows_hud::missing() {
                    self.sync_windows_hud();
                }
            }
            TIMER_POMODORO => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_POMODORO);
                }
                self.pomodoro_due = None;
                self.pomodoro_tick();
                self.schedule_pomodoro();
            }
            TIMER_GLASS_FLIP => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_GLASS_FLIP);
                }
                self.request_frame();
            }
            TIMER_ASIDE => {
                // Pudo soltarse sin que llegara el aviso (una ventana de
                // administrador). Al pulsarla no se mira: el gancho avisa antes
                // de que Windows la dé por pulsada.
                let down = |vk: i32| unsafe { GetAsyncKeyState(vk) } < 0;
                self.aside.key &= self.st.settings.aside.keys().any(down) && !win_held();
                self.aside_step();
            }
            TIMER_DIM => self.sync_dim(),
            TIMER_TOUR => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_TOUR);
                }
                self.settle_tour();
                self.time_tour();
            }
            TIMER_SNIP if !services::fullscreen::snipping() => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SNIP);
                }
                if self.st.ui.tour.photo.is_some() && !self.expanded {
                    self.open_for_photo();
                }
                // Lo que se dejó pendiente al taparlo el recorte.
                if self.hovering && self.cursor_on_target() {
                    self.track_leave();
                } else if self.hovering {
                    self.pointer_left();
                } else {
                    self.sync_hover_timer();
                }
            }
            TIMER_AUTO_CLOSE if services::fullscreen::snipping() => {}
            // Apartado no se ve: el aviso espera a que vuelva.
            TIMER_PEEK if self.aside.away() => {}
            TIMER_PEEK => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_PEEK);
                }
                // Lo que se contestó a una tarea se va aunque el puntero siga
                // donde estaba el botón.
                let told = matches!(self.peek, Some(PeekKind::TaskTold { .. }));
                let on_peek = self.peek.is_some() && !told && self.cursor_on_target();
                match peek_expiry(self.peek.is_some(), self.expanded, on_peek, self.peek_held) {
                    // Uno reenviado cuando ya no hay aviso (el notch se abrió).
                    PeekExpiry::Ignore => {}
                    // Bajo el puntero quieto no caduca: se vuelve a mirar en
                    // PEEK_LEAVE_S; cuando el puntero se va, quedan otros
                    // PEEK_LEAVE_S (D78). Sin TrackMouseEvent: con un puntero
                    // que nunca entró, Windows da la salida al momento.
                    PeekExpiry::Hold | PeekExpiry::Grace => {
                        self.peek_held = on_peek;
                        unsafe {
                            SetTimer(self.hwnd, TIMER_PEEK, (PEEK_LEAVE_S * 1000.0) as u32, None);
                        }
                    }
                    // Al caducar uno, sale el siguiente que espere (D75).
                    PeekExpiry::End => self.end_peek(),
                }
            }
            TIMER_REST => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_REST);
                }
                if self.st.mascot.is_none() && can_rest(&self.rest_blockers()) && idle_seconds() + 0.05 >= self.rest_after {
                    self.enter_rest();
                } else {
                    self.schedule_rest();
                }
            }
            TIMER_MASCOT => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_MASCOT);
                }
                if self.st.mascot.as_ref().is_some_and(|m| m.greeting_done(clock::mono())) {
                    // Terminó el saludo: vuelve el cerrado (con fundido), o se
                    // queda un momento mirando el puntero.
                    self.st.mascot = None;
                    self.offer_visit(Moment::Curious);
                    self.schedule_rest();
                } else {
                    self.arm_mascot();
                }
            }
            follow::TIMER_FOLLOW => {
                unsafe {
                    let _ = KillTimer(self.hwnd, follow::TIMER_FOLLOW);
                }
                self.follow_step();
            }
            follow::TIMER_FOLLOW_NAP => {
                unsafe {
                    let _ = KillTimer(self.hwnd, follow::TIMER_FOLLOW_NAP);
                }
                self.follow_nap_over();
            }
            TIMER_VISIT => self.arm_visit(),
            TIMER_SONG_HOLD => {
                // Windows puede dar la hora un poco antes: aún se enseñaría, y
                // nadie más avisaría.
                let left = self.st.closed_play_until - clock::mono();
                if left > 0.0 && !self.st.media.as_ref().is_some_and(|m| m.is_playing()) {
                    unsafe {
                        SetTimer(self.hwnd, TIMER_SONG_HOLD, (left * 1000.0).ceil() as u32 + 1, None);
                    }
                    return;
                }
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SONG_HOLD);
                }
                // La canción ya no se enseña: vuelve la hora (o la mascota).
                self.helpers_make_room();
                self.check_rest();
                self.request_frame();
            }
            TIMER_AGENT => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_AGENT);
                }
                self.play_along();
            }
            TIMER_FULLSCREEN_RECHECK => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_FULLSCREEN_RECHECK);
                }
                self.look_at_fullscreen();
                if self.fullscreen {
                    self.fullscreen_rechecks += 1;
                    self.arm_fullscreen_recheck();
                }
            }
            TIMER_NET => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_NET);
                }
                let news = self.net.tick(clock::mono());
                self.net_news(news);
            }
            TIMER_HUD => {
                // Caduca el HUD y sale el recordatorio que esperaba (D92).
                self.dismiss_hud();
                self.show_next_alert();
                self.schedule_rest();
                self.waiting_visit();
            }
            TIMER_TRAY_MENU => self.look_at_tray_menu(),
            TIMER_CARRY => self.look_at_carry(),
            TIMER_AUTO_CLOSE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_AUTO_CLOSE);
                }
                if self.expanded && !self.hovering && self.free_to_collapse() {
                    self.collapse();
                }
            }
            TIMER_TRAY => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_TRAY);
                }
                self.try_add_tray();
            }
            TIMER_GPU_IDLE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_GPU_IDLE);
                }
                self.gpu_idle_armed = false;
                // El frame que sigue redibuja el notch en software; el GPU
                // vuelve con la próxima animación (`frame`) o apertura.
                if gpu_idle_due(&self.mode, !self.last_motion, self.glass_live()) {
                    self.gfx.release_gpu_for_idle();
                    // Las miniaturas del Shelf se vuelven a pedir al abrirlo; el
                    // trabajador suelta también las suyas (D84, D86).
                    self.st.shelf_thumbs.clear();
                    shelf_worker::forget();
                }
            }
            _ => {}
        }
        // Guardar no cambia nada que se vea: sin frame (O32). Mirar el puntero
        // tampoco: si se aparta, vuelve o se muda, lo pide quien lo hace.
        if !matches!(
            id,
            TIMER_SAVE
                | TIMER_SAVE_SETTINGS
                | TIMER_WAKE
                | TIMER_SERVICES
                | TIMER_ASIDE
                | TIMER_CARRY
                | TIMER_DIM
                | follow::TIMER_FOLLOW
                | follow::TIMER_FOLLOW_NAP
        ) {
            self.request_frame();
        }
    }

    fn on_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::Power(p) => {
                self.st.power = p;
                if let Some(charging) = self.charger.update(p.has_battery, p.ac_online) {
                    self.charger_changed_at = Some(clock::mono());
                    self.offer_system(PeekKind::Charger {
                        charging,
                        percent: p.percent,
                    });
                }
                let percent = p.percent.filter(|_| p.has_battery);
                if let Some(m) = self.battery_watch.update(percent, p.ac_online) {
                    self.offer_visit(m);
                }
            }
            AppEvent::RustyRow => {
                self.st.dock_row = services::rusty_dock::read();
                // Al irse el dock no cambia su archivo: hay que esperarlo a él.
                let dock = self.st.dock_row.as_ref().and_then(|r| r.pid);
                if dock != self.dock_awaited {
                    self.dock_awaited = dock;
                    if let Some(pid) = dock {
                        services::rusty_dock::tell_when_gone(pid, self.sink.clone());
                    }
                }
                self.tell_sides();
                self.sync_win_key();
                self.request_frame();
            }
            AppEvent::Panel { news, done } => {
                if self.simulate || self.panel_service.as_ref().is_some_and(|s| s.is_current(done)) {
                    if let notchi_core::panels::News::Notes { notes, .. } = &news {
                        self.st.count_notes(notes);
                    }
                    if let notchi_core::panels::News::More { tray: Some(now), .. } = &news {
                        self.st.keep_tray_icons(now);
                    }
                    self.st.panels.take(news);
                    self.mic_in_panel();
                    self.request_frame();
                }
            }
            AppEvent::AppIcon { key, px, image } => {
                self.st.app_icons.entry(px).or_default().insert(key, image);
                self.request_frame();
            }
            AppEvent::SimTouchpad(on) => {
                self.st.touchpad.present = on;
                self.request_frame();
            }
            AppEvent::SimPanel(kind) => {
                self.expand();
                self.toggle_panel(kind);
            }
            AppEvent::RustyLook => {
                self.refresh_skin();
                self.reapply_language();
            }
            AppEvent::Autostart(on) => {
                // La primera lectura decide si se pregunta (D148).
                let first = self.st.autostart.is_none();
                self.st.autostart = Some(on);
                // Los ajustes siguen a la clave: si no, cambiar otra cosa en la
                // ventana parecería pedir un cambio de arranque.
                if self.st.settings.autostart != on {
                    self.st.settings.autostart = on;
                    self.save_settings();
                }
                if first && self.st.settings.tour_offers > 0 {
                    // La visita lo pregunta todo: nada más por hoy.
                    self.tour_due = true;
                    self.offer_tour();
                } else if first && notchi_core::addon::should_ask_autostart(self.st.settings.autostart_asked, on) {
                    pinfo!("autostart: asking");
                    self.offer_system(PeekKind::AskAutostart);
                } else if first {
                    self.ask_links();
                }
                self.refresh_settings_window();
            }
            AppEvent::NotchiLinks(links) => {
                self.notchi_links = links;
                self.ask_links();
            }
            AppEvent::AgentTurn(who, usage) => self.check_full(who, &usage),
            AppEvent::AgentUsage(found) => {
                for (who, usage) in &found {
                    self.check_full(*who, usage);
                }
                if self.st.usage != found {
                    self.st.usage = found;
                    self.request_frame();
                }
            }
            AppEvent::AgentApps(open) => {
                if self.st.doors.apps != open {
                    self.st.doors.apps = open;
                    self.request_frame();
                }
            }
            AppEvent::SessionNames(found) => {
                let mut news = false;
                for (who, session, title) in found {
                    news |= self.st.seats.entitle(who, session, &title);
                }
                if news {
                    self.request_frame();
                }
            }
            AppEvent::AgentLinks { on, problem } => {
                let mut links = self.st.settings.agent_links;
                for &(h, linked) in &on {
                    *links.at(h) = linked;
                }
                if self.st.settings.agent_links != links {
                    self.st.settings.agent_links = links;
                    self.save_settings();
                }
                if !self.simulate {
                    for &(h, linked) in &on {
                        self.st.ui.tour.link_is(h, linked);
                    }
                }
                if let (Some(kind), Some((h, _))) = (problem, on.first()) {
                    self.offer_system(PeekKind::Agent(notchi_core::agent::Notice {
                        who: h.name().into(),
                        folder: String::new(),
                        kind,
                        from: (*h).into(),
                        window: 0,
                        session: 0,
                        detail: String::new(),
                    }));
                }
                self.refresh_settings_window();
            }
            AppEvent::Media(session) => {
                let was_playing = self.st.media.as_ref().is_some_and(|m| m.is_playing());
                let changed = state::apply_media(&mut self.st, session);
                self.note_song_play(was_playing);
                self.helpers_make_room();
                self.check_rest();
                // El GPU no se despierta aquí: el ecualizador se dibuja igual en
                // software y abrir el notch ya lo despierta (D25).
                if changed {
                    self.request_lyrics();
                    if self.st.media.as_ref().is_some_and(|m| m.is_playing()) {
                        self.offer_visit(Moment::Music);
                    }
                }
            }
            AppEvent::MediaPlayers(p) => self.st.players = p,
            AppEvent::MediaTimeline { track_key, timeline } => {
                let mut duration_arrived = false;
                let was_playing = self.st.media.as_ref().is_some_and(|m| m.is_playing());
                if let Some(m) = self.st.media.as_mut().filter(|m| m.track_key == track_key) {
                    duration_arrived = !m.timeline.has_duration() && timeline.has_duration();
                    m.timeline = timeline;
                }
                self.note_song_play(was_playing);
                self.helpers_make_room();
                // Los navegadores a veces dan la duración un momento después:
                // con ella LRCLIB encuentra la letra exacta (y sincronizada).
                let synced = self.st.lyrics.lyrics.as_ref().is_some_and(|l| l.synced);
                if duration_arrived && !(self.st.lyrics.status == LyricsStatus::Found && synced) {
                    self.request_lyrics();
                }
                self.check_rest();
            }
            AppEvent::MediaArt { track_key, art } => state::apply_art(&mut self.st, &track_key, art),
            AppEvent::Lyrics { track_key, result } => state::apply_lyrics(&mut self.st, &track_key, result),
            AppEvent::Downloaded(paths) => self.add_downloads(paths),
            AppEvent::Zipped(path) => self.zipped(path),
            AppEvent::SettingsFile(news) => self.settings_file(news),
            AppEvent::ShelfStat(found) => self.apply_shelf_stat(found),
            AppEvent::ShelfThumb { path, image } => {
                // Solo si aún se espera (un reposo del GPU pudo vaciarlas).
                if let Some(slot) = self.st.shelf_thumbs.get_mut(&path) {
                    *slot = image;
                }
                // La foto del recorte ya puede salir.
                self.request_frame();
            }
            AppEvent::ClipImage { w, h, hash, name } => self.add_clip_image(w, h, hash, &name),
            AppEvent::ClipImageLost => {
                self.photo_is_lost();
                if self.peek == Some(PeekKind::Snip) && self.st.snip.clip.is_none() {
                    self.end_peek();
                }
            }
            AppEvent::ImageRead { id, got } => self.image_read(id, got),
            AppEvent::SnipKept { path, shelf } => self.snip_kept(path, shelf),
            AppEvent::Volume { level, muted, user } => {
                // Al log solo los saltos de 5 % (o de silencio) desde lo último anotado.
                let v = &mut self.st.volume;
                let known = v.known;
                let before = ((v.level * 100.0).round() as u8, v.muted);
                if !v.known || (self.volume_logged - level).abs() >= 0.05 || v.muted != muted {
                    pinfo!("volume: {:.2}{}", level, if muted { " (muted)" } else { "" });
                    self.volume_logged = level;
                }
                *v = state::VolumeState { level, muted, known: true };
                // El primer valor y el de un dispositivo nuevo no sacan el HUD.
                if user && known {
                    let level = (level * 100.0).round() as u8;
                    let hud = HudKind::Volume { level, muted };
                    if hud_allowed(&hud, &self.st.settings) {
                        self.crosses(&hud, notchi_core::acting::sound_play(before, (level, muted)));
                    }
                    self.offer_hud(hud);
                }
            }
            // Sus fuentes llegan en las tareas siguientes del plan A.
            AppEvent::CapsLock(on) => {
                if changed_after_first(&mut self.caps, on) {
                    self.offer_hud(HudKind::CapsLock(on));
                }
            }
            AppEvent::NumLock(on) => {
                if changed_after_first(&mut self.num, on) {
                    self.offer_hud(HudKind::NumLock(on));
                }
            }
            AppEvent::Airplane(on) => {
                if changed_after_first(&mut self.airplane, on) {
                    self.offer_hud(HudKind::Airplane(on));
                }
            }
            AppEvent::Language { short, layout } => {
                if changed_after_first(&mut self.lang, (short.clone(), layout.clone())) {
                    self.offer_hud(HudKind::Language { short, layout });
                }
            }
            AppEvent::Brightness(n) => {
                let before = self.brightness.replace(n);
                let calm = !brightness_news(clock::mono(), self.charger_changed_at, self.resumed_at);
                if let Some(b) = before.filter(|b| *b != n && !calm) {
                    // Sin el aviso no hay dónde verla.
                    if hud_allowed(&HudKind::Brightness(n), &self.st.settings) {
                        self.crosses(&HudKind::Brightness(n), notchi_core::acting::light_play(b, n));
                    }
                    self.offer_hud(HudKind::Brightness(n));
                }
            }
            AppEvent::Notes(notes) => {
                self.st.count_notes(&notes);
                self.new_notes(&notes);
                self.request_frame();
            }
            AppEvent::NewNote(n) => {
                self.new_note(n);
                self.request_frame();
            }
            // Un dock que no presta la tecla ya ha abierto su Inicio: dos serían demasiados.
            AppEvent::WinKey if self.sees_rusty_files() && services::rusty_dock::opens_start() => {
                pinfo!("taskbar row: the Windows key is Rusty Files'");
            }
            AppEvent::WinKey => self.toggle_start(),
            AppEvent::AsideKey(down) => {
                // Con la de Windows es un atajo (Win+Mayús+S), no apartarlo.
                self.aside.key = down && !win_held();
                self.aside_step();
            }
            AppEvent::AsideButton(down) => {
                self.aside.button = down;
                self.aside_step();
            }
            AppEvent::AsideLock => self.toggle_aside_lock(),
            AppEvent::FileDrag(on) => self.file_drag(on),
            AppEvent::Fullscreen(on) => {
                if on != self.fullscreen {
                    self.set_fullscreen(on);
                } else if on {
                    self.look_again_soon();
                }
            }
            AppEvent::Foreground => {
                // Lo abrió la barra y el puntero no llegó a entrar: se va al
                // pasar a otra ventana.
                if self.bar.is_some() && self.st.panel.is_some() && !self.hovering && !self.others_menu() {
                    self.collapse();
                }
                if !self.fullscreen {
                    self.raise();
                    // Otra ventana detrás del cristal, cuando acabe de salir.
                    unsafe {
                        SetTimer(self.hwnd, TIMER_GLASS_AGAIN, GLASS_AGAIN_MS, None);
                    }
                }
            }
            AppEvent::WorkMoved => self.follow_soon(),
            AppEvent::SimScreens { dpi, on } => {
                window::split_primary(dpi);
                self.follow.pretend = on.and_then(|n| window::displays().get(n - 1).map(|d| d.screen()));
                self.refresh_monitor();
            }
            AppEvent::Backdrop => {
                // Una copia nueva de la pantalla (o la copia se paró): el
                // frame que sigue al evento la pinta.
                self.glass.on_backdrop(self.hwnd, &mut self.gfx);
            }
            AppEvent::SimSettings(v) => {
                // Lo que trae se mezcla sobre los ajustes de ahora (D90).
                let mut base = serde_json::to_value(&self.st.settings).unwrap_or_default();
                merge_json(&mut base, v);
                match serde_json::from_value::<Settings>(base) {
                    Ok(s) => self.apply_settings(s),
                    Err(e) => pwarn!("sim: bad settings ({e})"),
                }
            }
            AppEvent::SimMove => self.offer_move(),
            AppEvent::Calendars => self.refresh_settings_window(),
            AppEvent::Upcoming(list) => {
                // Uno que se cruzó con el apagado ya no cuenta.
                if self.st.settings.appointment_notice > 0 {
                    self.upcoming = list;
                    self.check_appointments();
                }
            }
            AppEvent::SimAppointment(a) => {
                if !self.must_wait(Caller::Reminders) {
                    self.show_peek(PeekKind::Appointment(a), false);
                }
            }
            AppEvent::SimDownload { name, kept } => self.tell_download(PeekKind::Download { name, more: 0, kept }),
            AppEvent::SimWater => {
                if arrive(self.covered(), self.showing(), Incoming::System) == Verdict::Show {
                    self.dismiss_peek();
                    self.show_peek(PeekKind::Water, false);
                }
            }
            AppEvent::SimDrop(over) => {
                self.st.drop_zone = over.then_some(notchi_core::shelf::DropVerdict::Keep(2));
                self.st.drop_since = clock::mono();
                self.st.gulp_at = (!over).then(clock::mono);
                self.request_frame();
            }
            AppEvent::SimTask(id) => {
                if arrive(self.covered(), self.showing(), Incoming::System) == Verdict::Show {
                    self.dismiss_peek();
                    self.show_peek(PeekKind::Task(id), false);
                }
            }
            AppEvent::SimRang(what) => {
                let (wall, p) = (clock::wall(), &mut self.st.pomodoro);
                if what == Choice::Timer {
                    let t = &mut self.st.clocks.timer;
                    t.reset();
                    t.toggle(wall - t.minutes() as f64 * 60.0);
                } else {
                    p.reset();
                    p.start(wall - p.phase_duration(p.phase));
                }
                self.pomodoro_tick();
            }
            AppEvent::SimSnip(path) => {
                self.offer_snip(None);
                clip_images::grab_file(path, self.sink.clone());
            }
            AppEvent::SimAskAutostart => self.offer_system(PeekKind::AskAutostart),
            AppEvent::TakeTour => self.take_tour(),
            AppEvent::SimGuide(n) => {
                self.open_settings();
                if let Some(w) = &mut self.settings_win {
                    w.guide_at(n);
                }
            }
            AppEvent::Escape => {
                if self.tour_takes_escape() {
                    self.end_tour();
                }
            }
            AppEvent::GuideDone => self.guide_done(),
            AppEvent::SimDim(on) => {
                self.dim_in_test = on;
                self.sync_dim();
            }
            AppEvent::SimTour(n, helpers, part) => self.sim_tour(n, helpers, part),
            AppEvent::SimVisit(m) => self.offer_visit(m),
            AppEvent::UpdateDue(s) => {
                if self.update_wanted() {
                    self.arm_update(s.max(UPDATE_FIRST_S));
                }
            }
            AppEvent::Update { found, told, manual } => {
                if self.update_wanted() {
                    self.arm_update(notchi_core::update::EVERY_S as u64);
                    let current = env!("CARGO_PKG_VERSION");
                    if let Some(v) = found.filter(|v| !manual && notchi_core::update::should_tell(*v, current, &told)) {
                        self.offer_system(PeekKind::Update(v));
                        // Si no se pudo enseñar, se vuelve a intentar la próxima vez.
                        if self.peek == Some(PeekKind::Update(v)) {
                            services::update::remember_told(v);
                        }
                    }
                }
                self.refresh_settings_window();
            }
            AppEvent::SimUpdate(v, got) => {
                services::update::pretend(v);
                services::updater::pretend(got);
                self.offer_system(PeekKind::Update(v));
                self.refresh_settings_window();
                self.request_frame();
            }
            AppEvent::UpdateStep => {
                use services::update::{status, Status};
                // Pedida desde el notch, el fallo se dice en el notch.
                if services::updater::step() == services::updater::Step::Failed && self.update_from_notch {
                    self.update_from_notch = false;
                    if let Status::Newer(v) = status() {
                        self.offer_system(PeekKind::Update(v));
                    }
                }
                self.refresh_settings_window();
                self.request_frame();
            }
            AppEvent::Updated => {
                self.offer_system(PeekKind::Updated);
                // Con el notch ocupado, en el próximo arranque.
                if self.peek == Some(PeekKind::Updated) {
                    services::update::remember_ran();
                }
            }
            AppEvent::Resumed => {
                // El temporizador no cuenta lo dormido.
                self.schedule_update();
                self.resumed_at = Some(clock::mono());
                self.st.store.drain.pause();
                if self.slept_at.take().is_some_and(|at| clock::wall() - at > LONG_SLEEP_S) {
                    self.long_sleep = true;
                    self.stretch_awake();
                }
                // Al despertar, una ronda de batería (spec de dispositivos, 5.3).
                if let Some(s) = &self.services {
                    s.refresh_devices();
                }
                services::calendars::nudge();
                services::calendars::look_again();
                self.check_appointments();
                self.net.resumed(clock::mono(), RESUME_QUIET_S);
                self.net_news(None);
            }
            AppEvent::Bluetooth {
                id,
                kind,
                name,
                connected,
                battery,
                audio,
            } => {
                let now = clock::mono();
                if !connected {
                    self.gear.left(&id, now);
                } else {
                    let calm = quiet(now, self.resumed_at, RESUME_QUIET_S);
                    if self.gear.came(&id, now, calm, audio) {
                        self.tell_gear(&id, name, kind, battery);
                    }
                }
            }
            // Con la función apagada no se apunta nada (un hilo que tarda en
            // parar aún puede mandar).
            AppEvent::Device(_) | AppEvent::DeviceGone { .. } if !self.st.settings.devices.enabled => {}
            AppEvent::Device(r) => {
                let now = clock::mono();
                let id = r.id.clone();
                // Los de Bluetooth lo dicen ellos al conectarse, y enchufar un
                // cable no es noticia.
                use notchi_core::devices::Source;
                let asleep = r.asleep;
                let new = (!matches!(r.source, Source::Bluetooth | Source::Present)).then(|| (r.name.clone(), r.kind, r.battery));
                if self.st.devices.upsert(r, now) {
                    if let Some((name, kind, battery)) = new {
                        // Dormido está: despertarse no es conectarse.
                        let calm = asleep || now < self.gear_quiet_until || quiet(now, self.resumed_at, GEAR_RESUME_S);
                        if self.gear.came(&id, now, calm, false) {
                            self.tell_gear(&id, name, kind, battery.map(|b| b.percent));
                        }
                    }
                    self.check_low_battery(&id, now);
                    let learned = self.st.devices.get(&id).is_some_and(|d| self.st.store.drain.see(&d, now));
                    if learned {
                        self.store_changed();
                    }
                    // El panel de la batería puede estar a la vista.
                    self.request_frame();
                }
            }
            AppEvent::DeviceGone { id, source } => {
                self.st.devices.gone(&id, source);
                if self.st.devices.get(&id).is_none() {
                    self.gear.left(&id, clock::mono());
                    self.st.store.drain.gone(&id);
                }
                self.request_frame();
            }
            AppEvent::InUse(who) => {
                let before = std::mem::replace(&mut self.st.in_use, who);
                // Lo que ya estaba en uso al arrancar no es noticia.
                if self.in_use_known {
                    let now = &self.st.in_use;
                    if before.camera.is_empty() && !now.camera.is_empty() {
                        self.offer_visit(Moment::OnCamera);
                    } else if before.microphone.is_empty() && !now.microphone.is_empty() {
                        self.offer_visit(Moment::OnMic);
                    }
                }
                self.in_use_known = true;
                self.sync_mic();
                self.check_rest();
                self.request_frame();
            }
            AppEvent::Microphone { state, asked, news } => {
                // Uno que se cruzó con el fin de la llamada ya no cuenta.
                if self.simulate || self.mic_heard {
                    self.mic_is(state);
                }
                if news {
                    pinfo!("microphone: {state:?}, from outside");
                }
                // El panel de sonido ya lo enseña.
                let news = news && self.st.settings.huds.microphone && state.muted().is_some();
                if asked || news && self.st.panel != Some(notchi_core::panels::Kind::Volume) {
                    self.offer_hud(HudKind::Did(Did::Mic(state)));
                }
            }
            AppEvent::ChargeLimit { ok } => {
                use crate::state::LimitAsk;
                self.st.limit_ask = if ok { LimitAsk::No } else { LimitAsk::Failed };
                self.st.power = services::power::query();
                if let Some(p) = &mut self.st.panels.power {
                    p.limit = services::power::limit();
                }
                self.request_frame();
            }
            AppEvent::Network { online, wifi } => {
                if online && self.st.online.is_some_and(|(was, _)| !was) {
                    services::calendars::nudge();
                }
                self.st.online = Some((online, wifi.is_some()));
                self.st.wifi_name = wifi.clone();
                if online {
                    self.last_wifi = wifi;
                }
                let now = clock::mono();
                let calm = self.resumed_at.map_or(0.0, |t| (t + RESUME_QUIET_S - now).max(0.0));
                let news = self.net.update(online, now, calm);
                self.net_news(news);
            }
        }
    }

    /// Pide la letra de la canción actual. Sin servicio de letras (no
    /// arrancó) contesta "no hay letra" en vez de quedarse cargando.
    fn request_lyrics(&mut self) {
        // Sin la página Música no hay letras que pedir (D105). Y solo con el
        // modo Letras, que es donde se ven: activarlo la pide (O3, D121).
        if !self.st.settings.pages.music || !self.st.settings.lyrics_mode {
            return;
        }
        let Some(m) = self.st.media.as_ref().filter(|m| !m.title.trim().is_empty()) else {
            return;
        };
        let duration = m.timeline.has_duration().then_some(m.timeline.duration_s);
        if m.untitled || !notchi_core::lyrics_lookup::worth_lookup(&m.title, &m.artist, duration) {
            self.st.lyrics.track_key = m.track_key.clone();
            self.st.lyrics.status = LyricsStatus::NotFound;
            return;
        }
        let taken = self.services.as_ref().is_some_and(|s| s.request_lyrics(m));
        self.st.lyrics.track_key = m.track_key.clone();
        if self.st.lyrics.status != LyricsStatus::Found || !taken {
            self.st.lyrics.status = if taken { LyricsStatus::Loading } else { LyricsStatus::NotFound };
        }
    }

    // ------------------------------------------------------------ hover

    /// Con la fila de la barra de tareas puesta, sigue lo que cuenta el dock de
    /// Rusty Files (una vez: el hilo dura lo que el proceso).
    fn watch_row(&mut self) {
        let follows = notchi_core::taskbar_row::effects(&self.st.settings).follows_dock;
        if self.row_watched || !follows || !self.sees_rusty_files() {
            return;
        }
        if let Some(file) = crate::addon::dock_row_path() {
            self.row_watched = true;
            services::look_watch::start_row(file, self.sink.clone());
            services::rusty_dock::ask();
        }
    }

    /// Con la fila puesta, el dock de Rusty Files quita las islas a las que
    /// sustituye. Se le dice otra vez si cambia la pantalla o si es otro dock (se
    /// reinició); si este programa termina, vuelven solas.
    fn tell_sides(&mut self) {
        let row = self.st.dock_row.as_ref();
        let away = notchi_core::taskbar_row::effects(&self.st.settings).hides_dock;
        let want = row.and_then(|r| r.pid).filter(|_| away).map(|dock| {
            let half = (CLOSED_SPOT.0 / 2.0 * self.gfx.scale()).round() as i32;
            let mid = self.monitor.rect.left + (self.anchor_x_dp() * self.gfx.scale()).round() as i32;
            let top = self.monitor.top();
            let bottom = top + (CLOSED_SPOT.1 * self.gfx.scale()).round() as i32;
            let place = (mid - half, top, mid + half, bottom);
            (dock, notchi_core::taskbar_row::sides_away(std::process::id(), place))
        });
        if want == self.sides_told {
            return;
        }
        if let Some(r) = row {
            let line = want.as_ref().map_or(notchi_core::taskbar_row::SIDES_BACK, |w| &w.1);
            services::rusty_dock::tell_in_turn(r.pipe.clone(), line.to_string());
        }
        self.sides_told = want;
    }

    /// Con la fila puesta, la tecla de Windows abre el Inicio de aquí, y el dock
    /// deja de abrir el suyo; en pantalla completa el notch no se abre, y la
    /// tecla vuelve a quien la tenía.
    fn sync_win_key(&mut self) {
        let on = notchi_core::taskbar_row::effects(&self.st.settings).win_key && !self.fullscreen;
        services::keys::take_win_key(on);
        let row = self.st.dock_row.as_ref().filter(|r| r.lends_start);
        let want = row.and_then(|r| r.pid).filter(|_| on);
        if want == self.start_told {
            return;
        }
        if let Some(r) = row {
            let line = notchi_core::taskbar_row::start_away(want.map(|_| std::process::id()));
            services::rusty_dock::tell_in_turn(r.pipe.clone(), line);
        }
        self.start_told = want;
    }

    /// Pone, quita o pone al día la barra a lo ancho de la pantalla.
    fn sync_bar(&mut self) {
        use notchi_core::settings::TopBar as Bar;
        let mode = notchi_core::taskbar_row::effects(&self.st.settings).bar;
        if mode == Bar::Off {
            self.bar = None;
            self.st.row_in_bar = false;
            return;
        }
        let dpi = self.gfx.scale() * 96.0;
        if self.bar.is_none() {
            match crate::top_bar::TopBar::open(mode, self.monitor, dpi, self.simulate) {
                Ok(b) => {
                    b.stay_under(self.hwnd);
                    self.bar = Some(b);
                }
                Err(e) => return pwarn!("top bar: no window ({e})"),
            }
        }
        let look = match &self.skin {
            Some(skin) => skin.look(false),
            None => self.own_look(),
        };
        let accent = self.skin.as_ref().map(|s| Color::hex(s.notch_accent));
        let font = self.skin.as_ref().and_then(|s| s.font.as_deref());
        let center = self.monitor.rect.left + (self.anchor_x_dp() * self.gfx.scale()).round() as i32;
        if let Some(b) = &mut self.bar {
            b.sync(&self.st, mode, self.monitor, dpi, look, accent, font, self.fullscreen);
            let half = self.st.settings.notch_width.dp() / 2.0;
            self.st.row_in_bar = b.clear_of(center, half);
        }
    }

    fn handle_bar(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let r = self.bar.as_mut()?.handle(&mut self.st, self.input.calm, msg, wp, lp);
        if self.st.cmds.is_empty() {
            return r;
        }
        // Lo que se abre se abre en el notch; pulsar otra vez lo cierra.
        let opens = |c: &Command| match c {
            Command::OpenPanel(p) => p.own(),
            Command::OpenMenu(p) => Some(notchi_core::panels::Kind::Menu(*p)),
            _ => None,
        };
        if let Some(kind) = self.st.cmds.iter().find_map(opens) {
            self.st.cmds.retain(|c| opens(c).is_none());
            self.toggle_from_afar(kind);
        }
        self.run_commands();
        self.request_frame();
        r
    }

    /// El Inicio del notch, con el cursor ya en su buscador.
    fn toggle_start(&mut self) {
        self.toggle_from_afar(notchi_core::panels::Kind::Start);
    }

    /// Abre el notch en `kind`, o lo cierra si ya lo enseña: lo pidió una tecla
    /// o la barra, no el puntero sobre él.
    fn toggle_from_afar(&mut self, kind: notchi_core::panels::Kind) {
        if self.expanded && self.st.panel == Some(kind) {
            return self.collapse();
        }
        self.expand();
        if self.expanded && self.st.panel != Some(kind) {
            self.toggle_panel(kind);
        }
    }

    /// Abre el panel `kind` en lugar de la página, o vuelve a ella si ya estaba.
    fn toggle_panel(&mut self, kind: notchi_core::panels::Kind) {
        if self.st.panel == Some(kind) {
            return self.close_panel();
        }
        self.open_panel(kind);
        if kind == notchi_core::panels::Kind::Start {
            self.input
                .focus_field(pages::panels::start::field(), "", pages::panels::start::MAX_CHARS);
            if !self.simulate {
                self.focus_text();
            }
        }
    }

    /// El panel de al lado, con dos dedos o con una flecha. De paso por Inicio
    /// no se quita el teclado a la ventana en la que se escribe.
    fn step_panel(&mut self, forward: bool) {
        // Sin la fila solo está el calendario, que abre la fecha.
        if !self.st.row_shown() {
            return;
        }
        let there = |k| pages::taskbar::shows(&self.st, k);
        if let Some(next) = self.st.panel.and_then(|k| k.beside(forward, there)) {
            self.open_panel(next);
        }
    }

    /// Lo que abre deslizar hacia abajo en una página, si algo.
    fn pulled_panel(&self) -> Option<notchi_core::panels::Kind> {
        let s = &self.st.settings;
        let there = |k| pages::taskbar::shows(&self.st, k);
        s.pull_down.kind(there).filter(|_| self.st.row_shown())
    }

    fn look_at_touchpad(&mut self) {
        if !self.simulate {
            self.st.touchpad = services::touchpad::look();
        }
    }

    fn open_panel(&mut self, kind: notchi_core::panels::Kind) {
        self.look_at_touchpad();
        if self.planner_open {
            self.close_planner(true);
        }
        // El campo de la contraseña se va con su panel.
        self.blur_text();
        if self.st.limit_ask == crate::state::LimitAsk::Failed {
            self.st.limit_ask = Default::default();
        }
        self.st.ui.panels = pages::panels::PanelsUi::open_at(Date::of(&clock::local_now()));
        self.start_panel(kind);
    }

    fn start_panel(&mut self, kind: notchi_core::panels::Kind) {
        self.st.panel = Some(kind);
        // Como el planificador: la ventana crece antes que el contorno (D62).
        self.big_surface = true;
        // Una prueba con su propio calendario enseña ese.
        let own = kind == notchi_core::panels::Kind::Calendar && services::calendars::pretends();
        if !self.simulate || own {
            if kind == notchi_core::panels::Kind::Notifications && self.st.panels.notes.is_none() {
                // Lo que ya leyó la campana; la lectura del panel lo pone al día.
                self.st.panels.notes = services::panels::notes::at_once();
            }
            self.panel_service = services::panels::PanelService::start(kind, self.sink.clone());
        }
        self.sync_mic();
        self.request_frame();
    }

    fn close_panel(&mut self) {
        if self.st.panel.take().is_some() {
            self.panel_service = None;
            self.sync_mic();
            self.st.ui.panels.forget_secret();
            self.st.ui.clipboard.start_over();
            self.blur_text();
            self.request_frame();
        }
    }

    /// Lo que espera y lo deprisa que va el notch al abrirse y cerrarse.
    fn set_pace(&mut self) {
        let (open, close) = (self.st.settings.hover, self.st.settings.hover_close);
        self.hover.set_open_delay(open.open_delay_s());
        self.hover.set_close_delay(close.close_delay_s());
        self.island.set_speed(open.speed(), close.speed());
    }

    /// Arma el temporizador para el siguiente plazo del autómata de hover.
    fn sync_hover_timer(&mut self) {
        match self.hover.next_deadline() {
            Some(t) => {
                let ms = (((t - clock::mono()) * 1000.0).ceil() as u32).clamp(1, 10_000);
                unsafe {
                    SetTimer(self.hwnd, TIMER_HOVER, ms, None);
                }
            }
            None => unsafe {
                let _ = KillTimer(self.hwnd, TIMER_HOVER);
            },
        }
    }

    /// Si lo que se puso entre el puntero y el notch es un recorte de
    /// pantalla: se queda como está, que es lo que se quiere capturar.
    fn held_by_snip(&self) -> bool {
        let held = !self.st.settings.hide_in_capture && services::fullscreen::snipping();
        if held {
            unsafe {
                SetTimer(self.hwnd, TIMER_SNIP, SNIP_MS, None);
            }
        }
        held
    }

    /// El puntero ha dejado la parte de la ventana que coge el ratón.
    fn pointer_left(&mut self) {
        self.hovering = false;
        self.on_button = false;
        let below = self.left_below();
        self.input.mouse = None;
        self.want_side_button(false);
        if self.peek.is_some() {
            // El aviso vuelve a caducar, con unos segundos al menos.
            let left = (self.peek_until - clock::mono()).max(PEEK_LEAVE_S);
            unsafe {
                SetTimer(self.hwnd, TIMER_PEEK, (left * 1000.0) as u32, None);
            }
        }
        if self.free_to_collapse() {
            let now = clock::mono();
            match below {
                true => self.hover.left_behind(now, self.st.settings.way_up.seconds()),
                false => self.hover.pointer_outside(now),
            }
            self.sync_hover_timer();
        }
        // Se fue al llegar el puntero: si el ayudante sigue, vuelve.
        self.play_along();
        self.request_frame();
    }

    /// Si el puntero no se fue: el notch abierto acaba de encoger (de un panel
    /// a la página) y lo dejó debajo.
    fn left_below(&self) -> bool {
        let g = self.island.target();
        let (dx, y) = (self.last_mouse.x - self.cx, self.last_mouse.y);
        self.expanded && clock::mono() - self.shrank_at < SHRANK_S && y > g.h && dx.abs() < g.w / 2.0
    }

    /// Lo abre el puntero: si se fue hace poco, con lo que enseñaba entonces.
    fn come_back(&mut self) {
        let kept = clock::mono() - self.left_at < self.st.settings.keep_place.seconds();
        let Some(panel) = self.left.take().filter(|_| kept) else {
            return self.expand();
        };
        self.unfold();
        // El campo de Inicio no toma el teclado: el puntero solo pasa por ahí.
        if let Some(kind) = panel.filter(|_| self.expanded) {
            self.st.ui.panels.again();
            self.start_panel(kind);
        }
    }

    /// Abre el notch desde el principio de la página.
    fn expand(&mut self) {
        self.left = None;
        self.st.ui.devices.back();
        self.st.ui.agents.back();
        self.st.ui.shelf.selection.exit();
        self.st.ui.clipboard.selection.exit();
        self.unfold();
    }

    fn unfold(&mut self) {
        // Escondido por una pantalla completa no se abre (D93): ni la bandeja
        // ni un hover que estaba en marcha. Pero quien lo pide puede haber
        // salido ya de ella.
        self.look_at_fullscreen();
        if self.fullscreen || self.aside.away() {
            return;
        }
        self.leave_rest(RestExit::Open);
        self.glass.look_again();
        self.st.visits.clear();
        self.st.crowd.clear();
        // De un recorte se va a las imágenes copiadas, donde ya está.
        if self.peek == Some(PeekKind::Snip) && self.st.settings.pages.clipboard {
            self.set_page(PageKind::Clipboard);
            self.st.ui.clipboard.images = true;
        }
        // Abrir el notch descarta el aviso o el HUD que se veía (cuenta como
        // mostrado).
        self.dismiss_peek();
        self.dismiss_hud();
        self.st.ui.clipboard.start_over();
        if !self.simulate {
            self.st.power.limited = services::power::limit() == Some(true);
        }
        if !self.expanded {
            self.expanded = true;
            self.on_button = false;
            self.photo_from_the_start();
            if self.st.page == PageKind::Pomodoro {
                self.st.open_clocks();
            }
        }
        // Rusty Files pudo cambiar de tema o de énfasis con el notch cerrado (D157).
        self.refresh_skin();
        // Abierto por el puntero que vuelve, por un clic o desde la bandeja: el
        // autómata tiene que saberlo, o la próxima salida no lo cerraría.
        self.hover.open_now();
        self.sync_hover_timer();
        self.gfx.wake();
        self.request_frame();
        // Lecturas de batería de hace más de un minuto: una ronda (spec de
        // dispositivos, 5.3).
        let now = clock::mono();
        if self.st.settings.devices.enabled && notchi_core::devices::schedule::stale(self.st.devices_round_s, now) {
            self.st.devices_round_s = Some(now);
            self.st.cmd(Command::RefreshDevices);
        }
    }

    fn collapse(&mut self) {
        if self.expanded {
            self.expanded = false;
            if self.planner_open {
                self.planner_open = false;
                pinfo!("planner: closed");
            }
            self.close_panel();
            if self.text_focus {
                self.blur_text();
            }
        }
        self.tour_comes_back();
        self.hover.force_close();
        self.sync_hover_timer();
        // Lo que esperaba a que se cerrara el notch sale ahora (D53, D75).
        self.show_next_alert();
        self.schedule_rest();
        self.waiting_visit();
        self.request_frame();
    }

    /// Nada retiene el notch abierto: ni un campo de texto, ni una pulsación,
    /// ni el planificador (que no se cierra al apartar el ratón), ni un
    /// arrastre de archivos encima (D83).
    fn free_to_collapse(&self) -> bool {
        !self.text_focus
            && self.input.pressed_id.is_none()
            && !self.planner_open
            && self.st.drop_zone.is_none()
            && !self.photo_keeps_open()
            && !self.tray_menu.as_ref().is_some_and(|m| m.holds())
    }

    /// Un programa de fondo está abriendo su menú o lo tiene abierto.
    fn others_menu(&self) -> bool {
        clock::mono() < self.menu_until || self.tray_menu.is_some()
    }

    /// Al cerrarse el menú, el notch vuelve a cerrarse como siempre.
    fn look_at_tray_menu(&mut self) {
        let now = clock::mono();
        if self
            .tray_menu
            .as_mut()
            .is_some_and(|m| m.look(now) != services::tray_menu::Now::Over)
        {
            return;
        }
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_TRAY_MENU);
        }
        let had = self.tray_menu.take().is_some();
        // Lo que cambió detrás mientras tanto, cuando el menú acabe de irse.
        self.glass.hold(false);
        unsafe {
            SetTimer(self.hwnd, TIMER_GLASS_AGAIN, GLASS_AGAIN_MS, None);
        }
        if had && self.expanded && !self.hovering && self.free_to_collapse() {
            self.hover.pointer_outside(now);
            self.sync_hover_timer();
        }
    }

    // ------------------------------------------------------------ shelf

    /// Entra un arrastre de archivos (lo llama el destino de arrastre): abre
    /// el notch en la página Shelf con la zona de soltar y dice si lo acepta.
    /// Con el planificador abierto, o si es un arrastre del propio Shelf, ni
    /// abre ni acepta; si no cabe, abre para decirlo y no acepta (D83).
    pub(crate) fn drag_enter(&mut self, paths: &[String]) -> bool {
        let v = self.st.store.shelf.verdict(paths);
        let (open, accept) = accepts_drop(self.st.settings.pages.shelf, self.planner_open, dragdrop::is_dragging_out(), v);
        if !open {
            return false;
        }
        self.st.drop_zone = Some(v);
        self.st.drop_since = clock::mono();
        // El sitio donde soltarlo ya está a la vista; la página se abre después.
        if accept && self.st.carry && !self.expanded {
            self.request_frame();
            return true;
        }
        self.set_page(PageKind::Shelf);
        // Abrirse así cuenta como abrirlo con el ratón (avisos, hover).
        self.expand();
        accept
    }

    /// Se arrastra algo desde un gestor de archivos: si sigue en el aire un
    /// momento después, el notch sale a enseñar dónde soltarlo.
    fn file_drag(&mut self, on: bool) {
        if !on {
            return self.carry_over();
        }
        let s = &self.st.settings;
        if s.shelf_hint && s.pages.shelf && !self.locked && !self.aside.locked() {
            unsafe {
                SetTimer(self.hwnd, TIMER_CARRY, CARRY_WAIT_MS, None);
            }
        }
    }

    /// `TIMER_CARRY`: lo enseña, y luego mira si ya se soltó, por si Windows no
    /// lo dice.
    fn look_at_carry(&mut self) {
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
        if !self.simulate && !down(VK_LBUTTON) && !down(VK_RBUTTON) {
            return self.carry_over();
        }
        if self.st.carry {
            return;
        }
        self.look_at_fullscreen();
        if self.fullscreen || self.expanded || self.aside.away() {
            return;
        }
        pinfo!("shelf: a file is being dragged");
        self.st.carry = true;
        self.st.carry_since = clock::mono();
        self.leave_rest(RestExit::Open);
        self.request_frame();
    }

    /// Se acabó el arrastre: el notch vuelve, y sale lo que esperaba.
    fn carry_over(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_CARRY);
        }
        if !std::mem::take(&mut self.st.carry) {
            return;
        }
        if !self.expanded {
            self.st.drop_zone = None;
            self.show_next_alert();
            self.schedule_rest();
            self.waiting_visit();
        }
        self.request_frame();
    }

    /// El arrastre se fue sin soltar.
    pub(crate) fn drag_leave(&mut self) {
        if self.st.drop_zone.take().is_some() {
            self.let_go();
        }
    }

    /// Se soltaron archivos que caben: al Shelf, con el primero a la
    /// izquierda, y el contorno "traga" (D81, D83).
    pub(crate) fn drop_in(&mut self, paths: Vec<String>) -> usize {
        self.st.drop_zone = None;
        if std::mem::take(&mut self.st.carry) && !self.expanded {
            self.set_page(PageKind::Shelf);
            self.expand();
        }
        let n = self.st.store.shelf.add(&paths, clock::local_now());
        pinfo!("shelf: added {n}");
        // En la visita también se ve entre lo de ejemplo.
        if let Some(d) = &mut self.st.demo {
            d.add_files(&paths, clock::local_now());
        }
        self.refresh_shelf();
        self.store_changed();
        let hungry = n > 0 && !self.input.calm && notchi_core::acting::catches(&self.st.settings);
        self.st.gulp_at = hungry.then(clock::mono);
        self.island.gulp();
        if !self.cursor_on_target() {
            self.let_go();
        }
        self.request_frame();
        n
    }

    /// Empieza a sacar tarjetas: suelta el ratón (OLE lo captura), deja
    /// fuera las que faltan y da el puntero por salido, para que el notch
    /// se cierre y no tape el destino. None si no queda nada que sacar.
    pub(crate) fn begin_drag_out(&mut self, ids: &[u64]) -> Option<Vec<String>> {
        // Con el botón ya suelto, `DoDragDrop` soltaría en el acto donde esté
        // el puntero.
        if !self.input.down {
            return None;
        }
        self.release_mouse();
        let shelf = &self.st.store.shelf;
        let items: Vec<&notchi_core::shelf::ShelfItem> = ids.iter().filter_map(|id| shelf.get(*id)).collect();
        let info = &self.st.shelf_info;
        // Ni lo que falta ni lo que está en un recurso de red caído: leer su
        // ruta congelaría el notch lo que tarde la red en rendirse (D85).
        let paths = notchi_core::shelf::drag_payload(&items, |p| drag_skips(info.get(p), shelf_worker::is_blocked(p)));
        self.dragging_out(paths)
    }

    /// Lo mismo con las imágenes del portapapeles.
    fn begin_drag_clips(&mut self, ids: &[u64]) -> Option<Vec<String>> {
        if !self.input.down {
            return None;
        }
        self.release_mouse();
        let names = self.clip_names(ids);
        self.dragging_out(
            names
                .iter()
                .map(|n| clip_images::path_of(n).to_string_lossy().into_owned())
                .collect(),
        )
    }

    /// Aparta el notch del arrastre. None si no hay nada que sacar.
    fn dragging_out(&mut self, paths: Vec<String>) -> Option<Vec<String>> {
        if paths.is_empty() {
            return None;
        }
        self.hovering = false;
        self.input.mouse = None;
        self.let_go();
        Some(paths)
    }

    /// Terminó un arrastre hacia fuera. Si se soltó en un destino, se vigilan
    /// las tarjetas que salieron de verdad (no con Escape ni las que el Shell
    /// no pudo leer) y se comprueban sus rutas ahora y a 1, 5, 20 y 60 s
    /// (D85).
    pub(crate) fn end_drag_out(&mut self, ids: &[u64], outcome: &dragdrop::DragOutcome) {
        let items: Vec<(u64, &str)> = ids
            .iter()
            .filter_map(|id| self.st.store.shelf.get(*id))
            .map(|i| (i.id, i.path.as_str()))
            .collect();
        for id in watched_after_drag(outcome.dropped, &outcome.parsed, &items) {
            if !self.moved_watch.contains(&id) {
                self.moved_watch.push(id);
            }
        }
        if outcome.dropped {
            pinfo!("shelf: dragged out {}", outcome.parsed.len());
        } else {
            pinfo!("shelf: drag out cancelled");
        }
        self.drag_out_at = clock::mono();
        self.refresh_shelf();
        if let Some(s) = next_recheck(0.0) {
            unsafe {
                SetTimer(self.hwnd, TIMER_SHELF_RECHECK, (s * 1000.0) as u32, None);
            }
        }
        self.request_frame();
    }

    /// Pide al trabajador que compruebe todas las rutas del Shelf: al pasar
    /// a verse la página, tras meter y tras sacar (D84).
    fn refresh_shelf(&mut self) {
        let paths: Vec<String> = self.st.store.shelf.items.iter().map(|i| i.path.clone()).collect();
        shelf_worker::request_stat(paths, self.sink.clone());
    }

    /// Lo que contestó el trabajador: tamaños, si faltan y qué es carpeta
    /// (al meter, todo entra como archivo, D81).
    fn apply_shelf_stat(&mut self, found: Vec<(String, PathInfo)>) {
        let mut fixed = false;
        let mut missing = Vec::new();
        for (path, info) in found {
            if info == PathInfo::Missing {
                missing.extend(self.st.store.shelf.items.iter().filter(|i| i.path == path).map(|i| i.id));
            }
            if info != PathInfo::Missing {
                let ids: Vec<u64> = self.st.store.shelf.items.iter().filter(|i| i.path == path).map(|i| i.id).collect();
                for id in ids {
                    fixed |= self.st.store.shelf.set_folder(id, info == PathInfo::Folder);
                }
            }
            self.st.shelf_info.insert(path, info);
        }
        // Lo sacado que ya no está en su ruta lo movió el destino (D85).
        let moved = self.st.store.shelf.remove_moved(&mut self.moved_watch, &missing);
        if moved > 0 {
            pinfo!("shelf: moved away {moved}");
        }
        if fixed || moved > 0 {
            self.store_changed();
        }
        self.request_frame();
    }

    /// Sin puntero encima, el notch se cierra como cuando se aparta el
    /// ratón (durante un arrastre OLE no llega `WM_MOUSELEAVE`).
    fn let_go(&mut self) {
        if !self.hovering && self.free_to_collapse() {
            self.hover.pointer_outside(clock::mono());
            self.sync_hover_timer();
        }
        self.request_frame();
    }

    /// Abre el planificador (con `task` en el editor si se da): el notch crece
    /// y toma el teclado, como al pulsar un campo de texto (D62, D63).
    fn open_planner(&mut self, task: Option<u64>) {
        if !self.expanded {
            self.expand();
        }
        self.close_panel();
        let today = Date::of(&clock::local_now());
        self.st.ui.planner = pages::planner::PlannerUi::open_at(today, task.and_then(|id| self.st.store.todo.task(id)));
        if !self.planner_open {
            self.planner_open = true;
            // La ventana crece en el próximo frame, antes de que el muelle empiece.
            self.big_surface = true;
            pinfo!("planner: open");
        }
        // Abierto con un atajo mientras se escribía en la página: ese campo ya
        // no se ve, y Escape tiene que ser del planificador.
        self.input.focused = None;
        self.input.edit = None;
        self.focus_text();
        self.request_frame();
    }

    /// Cierra el planificador y vuelve a la página To-do; con `restore_focus`
    /// devuelve el teclado a la ventana anterior (si otra lo cogió, no). La
    /// ventana encoge cuando el contorno se asienta.
    fn close_planner(&mut self, restore_focus: bool) {
        if !self.planner_open {
            return;
        }
        self.planner_open = false;
        pinfo!("planner: closed");
        if restore_focus {
            self.blur_text();
        } else {
            self.input.focused = None;
            self.input.edit = None;
        }
        // Con el puntero fuera, el hover decide como siempre.
        if !self.hovering {
            self.pointer_left();
        }
        self.request_frame();
    }

    // ------------------------------------------------------------ foco de texto

    fn set_noactivate(&self, on: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let flag = WS_EX_NOACTIVATE.0 as isize;
            let new = if on { ex | flag } else { ex & !flag };
            if new != ex {
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new);
            }
        }
    }

    fn focus_text(&mut self) {
        if self.text_focus {
            return;
        }
        self.text_focus = true;
        unsafe {
            self.prev_foreground = GetForegroundWindow();
            self.set_noactivate(false);
            let _ = SetForegroundWindow(self.hwnd);
            if GetForegroundWindow() != self.hwnd && !self.simulate {
                // Windows solo deja pasar delante a quien tuvo la última
                // entrada, y la tecla de Windows la vio otro: una entrada vacía
                // propia, que no mueve ni pulsa nada, da el turno.
                let nothing = INPUT {
                    r#type: INPUT_MOUSE,
                    ..Default::default()
                };
                SendInput(&[nothing], std::mem::size_of::<INPUT>() as i32);
                if !SetForegroundWindow(self.hwnd).as_bool() {
                    pwarn!("focus: Windows kept the keyboard for the other window");
                }
            }
            let _ = SetFocus(self.hwnd);
        }
    }

    fn blur_text(&mut self) {
        self.input.focused = None;
        self.input.edit = None;
        // Con el planificador abierto, soltar un campo no devuelve el teclado (D63).
        if !self.text_focus || self.planner_open {
            return;
        }
        self.text_focus = false;
        self.set_noactivate(true);
        unsafe {
            if !self.prev_foreground.is_invalid() && IsWindow(self.prev_foreground).as_bool() && GetForegroundWindow() == self.hwnd {
                let _ = SetForegroundWindow(self.prev_foreground);
            }
        }
        if !self.hovering {
            self.pointer_left();
        }
    }

    // ------------------------------------------------------------ monitor y ratón

    fn refresh_monitor(&mut self) {
        let (m, here) = follow::home(&self.st.settings, &self.follow.here, self.follow.pretend);
        self.follow.here = here;
        self.put_on(m);
        self.sync_follow();
        self.request_frame();
    }

    fn mouse_dip(&self, lp: LPARAM) -> Point {
        let x = (lp.0 & 0xffff) as u16 as i16 as f32;
        let y = ((lp.0 >> 16) & 0xffff) as u16 as i16 as f32;
        let s = self.gfx.scale();
        Point::new(x / s, y / s)
    }

    fn hit_at(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(p)).copied()
    }

    /// Si `p` está sobre el punto del micrófono del notch cerrado.
    fn over_mic(&self, p: Point) -> bool {
        !self.expanded && self.peek.is_none() && self.hit_at(p).is_some_and(|h| h.id == activities::mic_id())
    }

    /// Si `p` está sobre algo del notch cerrado que se pulsa y que abrirlo
    /// taparía: el punto del micrófono, o un ayudante al lado de la canción.
    fn holds(&self, p: Point) -> bool {
        self.over_mic(p) || (!self.expanded && self.mode == Mode::Closed && self.peek.is_none() && self.on_mascot(p))
    }

    /// Si `p` está sobre una parte de la ventana que coge el ratón: todo el
    /// lienzo abierto (margen tolerante), solo el notch cerrado.
    fn hovering_inside(&self, p: Point) -> bool {
        if self.expanded {
            return self.island.canvas_rect_at(self.cx).contains(p);
        }
        taking_rect(self.island.body_rect_at(self.cx)).contains(p)
    }

    /// Dónde coge el ratón la ventana ahora.
    fn hit_mask(&self) -> HitMask {
        hit_mask_for(&self.island, self.cx, self.expanded)
    }

    /// Si `p`, donde la ventana cogió el ratón, está fuera del notch. Renderer
    /// GPU: la máscara invisible va hasta [`MASK_INTERVAL`] por detrás de un
    /// contorno en movimiento, y un puntero sobre la parte que el notch ya
    /// dejó no cuenta como hover.
    fn over_stale_mask(&self, p: Point) -> bool {
        if self.input.down || !self.gfx.needs_hit_mask() || self.island.settled() {
            return false;
        }
        let r = if self.expanded {
            self.island.canvas_rect_at(self.cx)
        } else {
            self.island
                .hover_rect_at(self.cx)
                .inset(-shoulder_for(self.island.current().r) - 2.0, 0.0)
        };
        !Rect::new(r.x, r.y, r.w, r.h + 2.0).contains(p)
    }

    fn target_mode(&self) -> Mode {
        if self.aside.away() {
            return Mode::Closed;
        }
        self.wanted_mode()
    }

    fn note_shrink(&mut self, to: Geom) {
        if self.expanded && to.h < self.island.target().h {
            self.shrank_at = clock::mono();
        }
    }

    /// Lo que se vería sin apartarlo.
    fn wanted_mode(&self) -> Mode {
        if self.st.carry && !self.expanded {
            return Mode::Carry;
        }
        if let Some(kind) = self.st.panel.filter(|_| self.expanded && !self.planner_open) {
            return Mode::Panel(kind);
        }
        if let Some(step) = self.tour_step() {
            return Mode::Tour(step);
        }
        target_mode_for(
            self.expanded,
            self.planner_open,
            self.st.page,
            // Con la letra desplegada no hay fila que enseñar.
            self.st.settings.lyrics_mode && !self.st.ui.tour.staged(),
            self.st.media.is_some(),
            self.peek.as_ref(),
            self.hud.as_ref(),
            rests(&self.st),
        )
    }

    /// Geometría del notch para `m`. Cerrado, se eleva un poco bajo el
    /// puntero: respuesta inmediata mientras corre el retardo de apertura.
    fn geom_for(&self, m: &Mode) -> Geom {
        if self.aside.away() {
            return aside_geom(self.st.settings.hidden() && !self.st.ui.tour.teaches_aside());
        }
        self.glide_geom(self.with_coach(geom_for_mode(m, &self.st, self.hovering && !self.expanded), m))
    }

    /// Lo que se ve, sin la tira de la visita.
    fn page_geom(&self) -> Geom {
        let g = self.island.target();
        Geom::new(g.w, g.h - self.coach_shown, g.r)
    }

    // ------------------------------------------------------------ frame

    fn refresh_time(&mut self) {
        self.st.now = clock::mono();
        self.st.local = clock::local_now();
        self.st.wall = clock::wall();
    }

    fn taller_page(&self) -> bool {
        // La tira que se acaba de ir aún está en el contorno hasta el frame
        // siguiente.
        let tour = &self.st.ui.tour;
        self.coach_shown > 0.0 || self.expanded && (pages::extra(self.st.page, &self.st) > 0.0 || tour.extra_now() > 0.0 || tour.coaching())
    }

    /// Dibuja y muestra un frame. `tick` es el vblank que lo disparó.
    fn frame(&mut self, tick: Option<FrameTick>) {
        let rendered_at = clock::mono();
        self.refresh_time();
        let shelf_visible = self.expanded && !self.planner_open && self.st.page == PageKind::Shelf;
        if shelf_visible && !self.shelf_visible {
            // Ya se ve en su página.
            self.late_download = None;
            self.refresh_shelf();
        }
        self.shelf_visible = shelf_visible;
        // Una página que pide más alto necesita la ventana grande.
        let taller = self.taller_page();
        self.big_surface |= taller;
        // La ventana crece o encoge justo antes de un frame entero, nunca
        // entre dos (D62), y así cambia de pantalla.
        self.glide_step();
        self.layout_surface();
        // El frame se marca con el vblank tras el que se mostrará, así cada
        // paso de animación es un número entero de periodos de refresco.
        let period = tick.map_or_else(|| self.clock.period(), |t| t.period);
        let anim_t = tick.map_or(rendered_at, |t| t.vblank + t.period).max(self.last_frame_t);
        let resumed = tick.is_some_and(|t| t.resumed) || self.last_frame_t == 0.0;
        // Al salir del reposo, un movimiento avanza un refresco, no todo el
        // tiempo que el reloj estuvo parado.
        let mut dt = if resumed { period } else { anim_t - self.last_frame_t };
        self.last_frame_t = anim_t;
        self.st.now = self.st.now.max(anim_t);
        let now = self.st.now;

        if self.st.carry {
            self.st.mascot_look = self.pointer_look();
        } else if self.st.visits.showing().is_some() {
            self.st.mascot_look = self.pointer_look();
            self.st.visits.look = self.st.mascot_look;
        }
        self.step_dip(now);
        let target = self.target_mode();
        let mut retarget = false;
        let coached = self.coach_shown > 0.0;
        if target != self.mode {
            let new_content = activities::content_key(&target) != activities::content_key(&self.mode);
            // Un cambio que se da la vuelta a medio fundido (el puntero volvió
            // mientras el notch cerraba): el contenido que vuelve es el que aún
            // se está yendo, y reaparece desde donde está, no desde cero.
            let back = self
                .outgoing
                .as_ref()
                .filter(|o| new_content && activities::content_key(&o.0) == activities::content_key(&target))
                .map(|(_, t0, _, from)| from * outgoing_left(now - t0));
            // De una página a otra se deslizan, si la vieja ya se veía entera;
            // a medio abrir, el fundido de siempre.
            let forward = slide_forward(&self.mode, &target, &self.st.settings.pages).filter(|_| self.island.content_alpha() > 0.99);
            if let Some(forward) = forward {
                let s = PageSlide::start(forward, now, self.slide.as_ref().map(|(_, _, s)| s));
                self.slide = Some((self.mode.clone(), self.page_geom(), s));
            } else if new_content {
                self.slide = None;
                self.st.ui.header.just_opened = wheel_page(&self.mode).is_none();
                self.outgoing = Some((self.mode.clone(), now, self.page_geom(), self.island.content_alpha()));
                self.row_stays = has_row(&self.mode) && has_row(&target);
            }
            let g = self.geom_for(&target);
            self.note_shrink(g);
            self.island.set_target(g, now, new_content && forward.is_none());
            if let Some(a) = back {
                self.island.resume_content(a);
            }
            self.mode = target;
            retarget = true;
            // Sin movimiento, el viejo no se queda encogiendo dentro del
            // contorno nuevo: solo aparece el que llega.
            if self.island.calm() {
                self.outgoing = None;
                self.slide = None;
            }
        } else {
            // El tamaño puede cambiar dentro de un modo (la elevación del hover).
            let g = self.geom_for(&self.mode);
            if g != self.island.target() || self.coach_h(&self.mode) != self.coach_shown {
                self.note_shrink(g);
                self.island.set_target(g, now, false);
                retarget = true;
            }
        }
        // Un movimiento que empieza en este frame avanza un refresco, aunque el
        // frame anterior fuera uno ambiental más lento.
        if retarget {
            dt = dt.min(period);
            self.coach_shown = self.coach_h(&self.mode);
            self.coach_steady = coached;
            if coached != (self.coach_shown > 0.0) {
                (self.coach_leaves, self.coach_since) = (coached, now);
                // La que llega sale en su sitio, no se desliza hasta él.
                if !coached {
                    self.st.ui.tour.strip.start_over();
                }
            }
        }
        self.sync_island_shift();
        let dt = dt.clamp(0.0, 0.05) as f32;
        self.island.step(dt, now);

        let scale = self.gfx.scale();
        let (sw, sh) = (self.surface.w, self.surface.h);
        let geom = self.island.current();
        let shoulder = shoulder_for(geom.r);
        // Acotar también el centro animado en vivo para que ni el rebote del
        // muelle recorte las orejas o esquinas contra el borde del monitor.
        let mon_w_dp = (self.monitor.rect.right - self.monitor.rect.left) as f32 / scale;
        let anchor = self.anchor_x_dp();
        let live_x = anchor + self.island.shift();
        let live_clamped = notchi_core::placement::clamped_center_x(live_x, mon_w_dp, geom.w, shoulder);
        let draw_cx = self.cx + (live_clamped - live_x);
        let body = self.island.body_rect_at(draw_cx);
        let canvas_r = self.island.canvas_rect_at(draw_cx);
        let content_alpha = self.island.content_alpha();
        // Limpiar lo que el notch cubría el frame anterior y este.
        let canvas_px = px_rect(canvas_r, scale, 1, sw, sh);
        let full = RECT {
            left: 0,
            top: 0,
            right: sw,
            bottom: sh,
        };
        let dirty = px_union(self.prev_canvas_px.unwrap_or(full), canvas_px);
        self.prev_canvas_px = Some(canvas_px);
        // Los botones de este frame; si no llega a empezar, siguen los del
        // último que se vio (D80).
        let mut hits = std::mem::take(&mut self.hits);

        // El contenido se enmascara a la silueta solo mientras el contorno o el
        // contenido se mueven. En reposo todo cabe dentro del cuerpo, y
        // ahorrarse la capa mantiene baratos los frames ambientales.
        if self.slide.as_ref().is_some_and(|(_, _, s)| s.done(now)) {
            self.slide = None;
        }
        let morphing = !self.island.settled() || self.outgoing.is_some() || self.slide.is_some();
        let mode = self.mode.clone();
        // Las páginas se disponen a su tamaño final, centradas en el contorno en
        // movimiento, así la cabecera y el cuerpo no se deslizan con los bordes:
        // el contorno los va descubriendo.
        let lay = match mode {
            Mode::Open(_) | Mode::Lyrics | Mode::Planner | Mode::Panel(_) | Mode::Tour(_) => {
                let tgt = self.page_geom();
                Rect::new(body.center().x - tgt.w / 2.0, body.y, tgt.w, tgt.h)
            }
            _ => self.closed_lay(&mode, body),
        };
        let wheel_in = self.input.wheel;
        let mut wheel_left = 0.0;
        // Cristal (D113): la copia de la pantalla en marcha solo con el
        // Esmerilado o el Líquido, el notch a la vista y la GPU de verdad
        // dibujando (ni software ni WARP); el cristal se dibuja antes de
        // empezar el frame. Sin él, el ahumado. Se dibuja con los ajustes del
        // cristal, o con los que se arrastran en Ajustes (D133). Con la skin
        // de Rusty Files, su estilo y su cristal (D157).
        let style = self.style();
        let tuning = notchi_core::glass::tuning_for(style);
        let prefs = self.glass_prefs();
        let glass_live = self.glass_live();
        if glass_live {
            // Si la GPU se soltó en reposo (otro estilo, o escondido), vuelve:
            // sin ella no hay cristal.
            self.gfx.wake();
        } else if self.glass_running() {
            // Reposo largo (O23): el último cristal se guarda en memoria antes
            // de parar la copia; se sigue viendo, también por software.
            self.gfx.freeze_glass(canvas_px);
        }
        let copy_on = glass_live && self.gfx.renderer() == Renderer::Gpu { warp: false } && !self.gfx.software_gpu();
        let window_px = RECT {
            left: self.surface.x,
            top: self.surface.y,
            right: self.surface.x + sw,
            bottom: self.surface.y + sh,
        };
        self.glass.set_still(!self.st.settings.hide_in_capture);
        self.glass
            .sync(copy_on, self.hwnd, &self.sink, self.monitor.handle, window_px, &mut self.gfx);
        self.glass.set_pace(&prefs, self.expanded, !self.island.settled());
        let off = self.glass_off();
        if off != self.glass_off_told {
            self.glass_off_told = off;
            self.refresh_settings_window();
        }
        let mut glass_fading = false;
        let mut glass_flip_due = None;
        let glass_ready = match tuning.filter(|_| copy_on) {
            Some(t) => match self
                .glass
                .frame(body, geom.r, shoulder, scale, &prefs, t, self.expanded, now, dt, &mut self.gfx)
            {
                Some(g) => {
                    glass_fading = g.fading;
                    glass_flip_due = g.flip_due;
                    self.glass_dark_ink = g.dark_ink;
                    self.gfx.prepare_glass(&g.params, canvas_px)
                }
                None => false,
            },
            None => false,
        };
        // El estilo elegido pinta el fondo, la tinta y el borde (D112). El
        // cristal claro (y el congelado mientras era claro) pinta con la tinta
        // oscura (D133); sin cristal, el ahumado con la blanca.
        let frozen_shown = !glass_ready && self.gfx.has_frozen_glass(canvas_px);
        let dark_ink = ink_is_dark(self.glass_dark_ink, glass_ready, frozen_shown);
        self.gfx.set_look(match &self.skin {
            Some(skin) => skin.look(dark_ink),
            None if dark_ink => notchi_core::look::GLASS_LIGHT,
            None => self.own_look(),
        });
        // Un cambio de lado que espera: un frame cuando venza, no un ritmo.
        if let Some(due) = glass_flip_due {
            let ms = ((due - now) * 1000.0).ceil().max(1.0) as u32;
            unsafe {
                SetTimer(self.hwnd, TIMER_GLASS_FLIP, ms, None);
            }
        }
        self.st.row_apart = self.row_stays && self.st.row_shown() && content_alpha < 1.0;
        let coach = self.coach_look(lay, content_alpha, now);
        let mut drawn = false;
        let (repaint, anim, focus, ui_live, live_fps) = match self.gfx.begin(dirty) {
            Ok(mut canvas) => {
                hits.clear();
                if self.expanded && !canvas.on_gpu() {
                    // Margen de clics casi invisible: un borde tolerante para el
                    // panel abierto. (El renderer GPU lo lleva en su máscara.)
                    canvas.fill_rect(canvas_r, Color::black(1.0 / 255.0));
                }
                // Con el cristal listo, su textura; si no (otro estilo, o el
                // cristal sin copia ni sombreador), el cuerpo con el `Look` del
                // estilo: el Esmerilado y el Líquido se ven entonces como el
                // Ahumado, nunca en blanco (D113).
                // Escondido no queda nada, ni el borde. Sin la GPU, la franja del
                // puntero es parte de este dibujo: tan tenue que no se ve.
                let gone = body.h < 0.5;
                if gone && !canvas.on_gpu() {
                    canvas.fill_rect(taking_rect(body), Color::black(1.0 / 255.0));
                }
                let glassy = if gone {
                    true
                } else if glass_ready {
                    canvas.glass(canvas_r)
                } else {
                    canvas.frozen_glass(canvas_px)
                };
                if !glassy {
                    let border = Some(if self.repositioning { palette::BLUE } else { canvas.look().border });
                    canvas.notch(body, geom.r, shoulder, palette::ISLAND, border);
                } else if self.repositioning {
                    canvas.stroke_rrect(body.inset(0.75, 0.75), geom.r, palette::BLUE, 1.5);
                }

                // El contenido escala sobre el centro superior, de donde cuelga el notch.
                let pivot = Point::new(body.center().x, body.y);
                if morphing {
                    canvas.clip(body);
                    canvas.push_shape_mask(body, geom.r, shoulder);
                }

                // Contenido saliente: dispuesto a su tamaño (viejo), centrado,
                // encogiendo con el contorno en vez de recortarse, y fundiéndose
                // con un smoothstep. Una sola capa, así encoge como una imagen.
                if let Some((m, t0, g, from)) = self.outgoing.clone() {
                    if now - t0 >= OUTGOING_FADE {
                        self.outgoing = None;
                    } else {
                        let old_body = Rect::new(body.center().x - g.w / 2.0, body.y, g.w, g.h);
                        let alpha = from * outgoing_left(now - t0);
                        let shrink = (geom.w / g.w.max(1.0)).clamp(GHOST_MIN_SCALE, 1.0);
                        let xf = scale_about(pivot, shrink);
                        let st = &mut self.st;
                        canvas.layered(old_body, alpha, xf, |c| {
                            let mut ghost_input = Input::default();
                            let mut ghost_hits = Vec::new();
                            let mut ghost = Ui::new(c, &mut ghost_input, &mut ghost_hits, now);
                            draw_mode(&mut ghost, st, &m, old_body);
                        });
                    }
                }

                // El contenido entrante se asienta desde el borde mientras aparece,
                // como una capa, para que su texto no se re-hinte cada frame.
                let out = if let Some((old, g, s)) = self.slide.clone() {
                    let old_body = Rect::new(body.center().x - g.w / 2.0, body.y, g.w, g.h);
                    let page_w = lay.w.max(g.w);
                    let moved = |at: f32| windows::Foundation::Numerics::Matrix3x2::translation(at * page_w, 0.0);
                    let (input, st) = (&mut self.input, &mut self.st);
                    canvas.layered(old_body, 1.0, moved(s.outgoing(now)), |c| {
                        let mut ghost_input = Input::default();
                        let mut ghost_hits = Vec::new();
                        let mut ghost = Ui::new(c, &mut ghost_input, &mut ghost_hits, now);
                        match (&old, &mode) {
                            (Mode::Open(p), Mode::Open(_)) => pages::draw(*p, &mut ghost, st, old_body),
                            (Mode::Panel(k), Mode::Panel(_)) => pages::panels::draw(&mut ghost, st, old_body, *k),
                            (Mode::Tour(s), Mode::Tour(_)) => pages::tour::draw_step(&mut ghost, st, old_body, *s),
                            _ => draw_mode(&mut ghost, st, &old, old_body),
                        }
                    });
                    let to = moved(s.incoming(now));
                    if let (Mode::Open(_), Mode::Open(p)) = (&old, &mode) {
                        // La cabecera es la misma en las dos: se queda quieta
                        // encima y solo se mueven las páginas.
                        let page = canvas.layered(lay, 1.0, to, |c| {
                            draw_with(c, input, &mut hits, now, |ui| pages::draw(*p, ui, st, lay))
                        });
                        let header = draw_with(&mut canvas, input, &mut hits, now, |ui| pages::header::draw(ui, st, lay, false));
                        both(page, header)
                    } else if let (Mode::Panel(_), Mode::Panel(k)) = (&old, &mode) {
                        let panel = canvas.layered(lay, 1.0, to, |c| {
                            draw_with(c, input, &mut hits, now, |ui| pages::panels::draw(ui, st, lay, *k))
                        });
                        let row = draw_with(&mut canvas, input, &mut hits, now, |ui| {
                            pages::header::draw_row(ui, st, lay);
                            pages::header::panel_arrows(ui, st, lay, *k);
                        });
                        both(panel, row)
                    } else if let (Mode::Tour(_), Mode::Tour(s)) = (&old, &mode) {
                        let step = canvas.layered(lay, 1.0, to, |c| {
                            draw_with(c, input, &mut hits, now, |ui| pages::tour::draw_step(ui, st, lay, *s))
                        });
                        let frame = draw_with(&mut canvas, input, &mut hits, now, |ui| pages::tour::draw_frame(ui, st, lay));
                        both(step, frame)
                    } else {
                        // Con la letra desplegada la cabecera va en otro sitio.
                        canvas.layered(lay, 1.0, to, |c| draw_content(c, input, &mut hits, st, &mode, lay, now))
                    }
                } else if content_alpha < 1.0 {
                    let grow = scale_about(pivot, CONTENT_SCALE_FROM + (1.0 - CONTENT_SCALE_FROM) * content_alpha);
                    let xf = grow * windows::Foundation::Numerics::Matrix3x2::translation(0.0, -CONTENT_DROP * (1.0 - content_alpha));
                    let (input, st) = (&mut self.input, &mut self.st);
                    let content = canvas.layered(union_rect(lay, body), content_alpha, xf, |c| {
                        draw_content(c, input, &mut hits, st, &mode, lay, now)
                    });
                    if st.row_apart {
                        let row = draw_with(&mut canvas, input, &mut hits, now, |ui| pages::header::draw_row(ui, st, lay));
                        both(content, row)
                    } else {
                        content
                    }
                } else {
                    draw_content(&mut canvas, &mut self.input, &mut hits, &mut self.st, &mode, lay, now)
                };
                let out = match coach {
                    Some((r, alpha, true)) => {
                        let (input, st) = (&mut self.input, &mut self.st);
                        pages::coach::tell(st, now);
                        let mut strip = |c: &mut Canvas| {
                            draw_with(c, input, &mut hits, now, |ui| {
                                pages::stage::draw(ui, st, lay, true);
                                pages::coach::draw(ui, st, r);
                            })
                        };
                        let still = windows::Foundation::Numerics::Matrix3x2::identity();
                        both(
                            out,
                            if alpha < 1.0 {
                                canvas.layered(union_rect(lay, r), alpha, still, strip)
                            } else {
                                strip(&mut canvas)
                            },
                        )
                    }
                    Some((r, alpha, false)) => {
                        let st = &mut self.st;
                        let still = windows::Foundation::Numerics::Matrix3x2::identity();
                        canvas.layered(union_rect(lay, r), alpha, still, |c| {
                            let mut ghost_input = Input::default();
                            let mut ghost_hits = Vec::new();
                            let mut ghost = Ui::new(c, &mut ghost_input, &mut ghost_hits, now);
                            pages::stage::draw(&mut ghost, st, lay, false);
                            pages::coach::draw(&mut ghost, st, r);
                        });
                        out
                    }
                    None => out,
                };
                wheel_left = self.input.wheel;
                if morphing {
                    canvas.pop_shape_mask();
                    canvas.unclip();
                }
                drawn = true;
                out
            }
            Err(e) => {
                pwarn!("begin frame failed: {e}");
                (false, false, None, false, None)
            }
        };
        if drawn {
            if let Err(e) = self.gfx.end() {
                pwarn!("EndDraw failed: {e}");
            }
        } else {
            // Lo que se vio no es este lienzo: el próximo frame limpia toda la
            // superficie (D80).
            self.prev_canvas_px = None;
        }
        self.hits = hits;
        // Lo que copió o cortó un campo, al portapapeles (D55); el cursor,
        // para la ventana de composición del IME (D56).
        if let Some(t) = self.input.copy_out.take() {
            services::clipboard::set_text(self.hwnd, &t);
        }
        self.ime_caret = self.input.caret_rect.take();

        // La rueda que nadie consumió cambia de página: una por muesca entera,
        // con un pequeño enfriamiento para que los touchpads no se disparen.
        // Con la letra desplegada también: es la página Música (D117).
        // Con dos dedos, hacia abajo abre un panel y hacia arriba lo cierra;
        // así ya no cambian de página.
        let page = wheel_page(&self.mode);
        let in_panel = matches!(self.mode, Mode::Panel(_));
        let pulls = self.pulled_panel().filter(|_| page.is_some() && self.pull.is_fingers());
        if in_panel || pulls.is_some() {
            let taken = drawn && wheel_in != 0.0 && wheel_left == 0.0;
            match (self.pull.step(wheel_left, taken, self.st.touchpad, now), pulls) {
                (Some(true), Some(kind)) => {
                    self.toggle_panel(kind);
                    if self.st.settings.pull_down == notchi_core::panels::PullPick::Bluetooth {
                        self.st.ui.panels.show_devices();
                    }
                }
                (Some(false), None) => self.close_panel(),
                _ => {}
            }
        } else if let Some(page) = Some(page).filter(|p| (p.is_some() || self.tour_step().is_some()) && !self.pull.is_spent()) {
            if wheel_left != 0.0 {
                if now - self.wheel_t > 0.25 || wheel_left.signum() != self.wheel_acc.signum() {
                    self.wheel_acc = 0.0;
                }
                self.wheel_t = now;
                self.wheel_acc += wheel_left;
                if self.wheel_acc.abs() >= 1.0 && now - self.page_switch_t > 0.3 {
                    let toggles = self.st.settings.pages;
                    let forward = self.wheel_acc < 0.0;
                    self.st.cmds.push(match page {
                        Some(p) if forward => Command::SetPage(p.next_on(&toggles)),
                        Some(p) => Command::SetPage(p.prev_on(&toggles)),
                        None => Command::Tour(crate::commands::TourCmd::Turn(forward)),
                    });
                    self.wheel_acc = 0.0;
                    self.page_switch_t = now;
                }
            }
        }
        self.input.end_frame();

        // Presentar, solo lo que se dibujó: un frame que no pudo empezar no se
        // presenta ni cambia la máscara (D80). Un cambio de renderer deja el
        // contenido del otro en el bitmap de la ventana: enviar la máscara
        // entera y redibujar todo.
        let mut renderer_changed = false;
        if drawn {
            renderer_changed = self.gfx.take_renderer_changed();
            let (x, y) = (self.surface.x, self.surface.y);
            if let Err(e) = self.gfx.present(x, y) {
                pwarn!("present failed: {e}");
            }
            renderer_changed |= self.gfx.take_renderer_changed();
            if renderer_changed {
                self.mask = None;
                self.prev_canvas_px = None;
            }
            if self.gfx.needs_hit_mask() {
                if self.gfx.gpu_picture_up() {
                    self.update_hit_mask(now);
                } else {
                    // El cambio sigue a medias: hace falta otro frame.
                    renderer_changed = true;
                }
            }
        }
        if drawn && !self.shown && !self.fullscreen {
            self.shown = true;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            self.gfx.set_shown(true);
        }

        match focus {
            Some(true) => self.focus_text(),
            Some(false) => self.blur_text(),
            None => {}
        }
        // Un comando puede cambiar lo que el siguiente frame muestra (otra
        // página): ese frame tiene que llegar aunque nada más se mueva.
        let had_cmds = !self.st.cmds.is_empty();
        self.run_commands();
        self.look_at_tour();
        if self.blur_on_release && !self.input.down {
            self.blur_on_release = false;
            // Lo que se pulsó pudo poner el cursor en otro campo.
            if !self.planner_open && self.input.focused.is_none() {
                self.blur_text();
            }
        }
        self.schedule_pomodoro();
        services::keys::want_escape(self.tour_takes_escape());
        self.sync_bar();

        // Decidir si el reloj de frames sigue. El movimiento real va a la
        // frecuencia completa; el ambiental (ecualizador) cada n refrescos.
        // Movimiento de verdad: ni el redibujado por cambiar de renderer ni
        // los frames ambientales (`ui_live`, el ecualizador) cuentan.
        let motion = !self.island.settled()
            || anim
            || repaint
            || had_cmds
            || self.outgoing.is_some()
            || self.slide.is_some()
            || glass_fading
            || self.dip.is_some()
            || self.gliding();
        let moving = motion || renderer_changed;
        // Ambiental: la barra de progreso abierta a ~30 fps, el ecualizador
        // cerrado a ~8 fps (D39).
        let hz = self.clock.nominal_hz();
        let mascot = self.mode == Mode::Rest;
        let ambient_fps = live_fps.unwrap_or_else(|| ambient_fps(self.expanded, mascot, hz));
        self.clock.set_divisor(if moving { 1 } else { ambient_divisor(hz, ambient_fps) });
        self.last_motion = motion;
        self.clock.set_active(clock_active(moving, ui_live, self.fullscreen));
        // Algo se mueve: el siguiente frame vuelve al GPU si estaba soltado.
        // Quieto y cerrado: el GPU se suelta pasado `GPU_IDLE_MS`; los frames
        // sueltos (cambio de minuto) o ambientales no tocan el plazo.
        if motion {
            // La GPU vuelve con lo que el usuario abre o señala; un HUD, un
            // aviso o la mascota del notch cerrado se animan con el renderer
            // que ya esté activo (O11): recrearla cuesta 60-120 ms y ~30 MB.
            if gpu_wanted_for_motion(self.expanded, self.hovering, self.planner_open) {
                self.gfx.wake();
            }
            if self.gpu_idle_armed {
                self.gpu_idle_armed = false;
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_GPU_IDLE);
                }
            }
        } else if !self.gpu_idle_armed && gpu_idle_due(&self.mode, true, self.glass_live()) && self.gfx.gpu_active() {
            self.gpu_idle_armed = true;
            unsafe {
                SetTimer(self.hwnd, TIMER_GPU_IDLE, GPU_IDLE_MS, None);
            }
        }
        // Cerrado el planificador y asentado el contorno, la ventana vuelve a
        // su tamaño de siempre en el frame siguiente (D62).
        if self.big_surface
            && !keep_big_surface(
                self.planner_open || self.st.panel.is_some() || self.taller_page(),
                self.island.settled(),
            )
        {
            self.big_surface = false;
            self.st.panels.forget_texts();
            self.request_frame();
        }
        self.follow_after_frame();
    }

    /// Renderer GPU: mantener la máscara de clics invisible sobre el notch.
    /// Mientras el contorno se mueve lo sigue a [`MASK_INTERVAL`]; en reposo
    /// coincide exactamente.
    fn update_hit_mask(&mut self, now: f64) {
        let mask = self.hit_mask();
        let due = match &self.mask {
            None => true,
            Some((m, at)) => *m != mask && (self.island.settled() || now - at >= MASK_INTERVAL),
        };
        if !due {
            return;
        }
        let prev = self.mask.map(|(m, _)| m);
        match self.gfx.push_hit_mask(self.surface.x, self.surface.y, &mask, prev.as_ref()) {
            Ok(()) => self.mask = Some((mask, now)),
            Err(e) => {
                pwarn!("hit mask update failed: {e}");
                self.mask = None;
            }
        }
    }

    /// Apunta un trago ahora, poda lo viejo y guarda (con debounce).
    /// Apunta un trago; devuelve lo que hace la mascota.
    fn drink(&mut self) -> Moment {
        let now = clock::local_now();
        let ml = self.st.settings.water.sip_ml;
        let before = water::today_ml(&self.st.store.water, &now);
        let log = &mut self.st.store.water;
        log.push(WaterEntry { at: now, ml });
        water::prune(log, &now);
        pinfo!(
            "water: +{ml} ml ({} of {} today)",
            water::today_ml(&self.st.store.water, &now),
            self.st.settings.water.goal_ml
        );
        self.store_changed();
        self.water_queue.clear();
        if self.peek == Some(PeekKind::Water) {
            self.end_peek();
        }
        let reached = (before..before + ml).contains(&(self.st.settings.water.goal_ml.saturating_sub(1)));
        // Si se ve la página, los litros ruedan.
        self.st.ui.water.drank = self.expanded && self.st.page == PageKind::Water;
        if reached {
            Moment::Proud
        } else {
            Moment::Sip
        }
    }

    /// El trago de un atajo: la mascota lo bebe en el HUD, con lo de hoy al
    /// lado. Con el notch abierto sale al cerrarlo, como con el botón.
    fn show_sip(&mut self, m: Moment) {
        if self.covered() {
            return self.offer_visit(m);
        }
        let s = &self.st.settings;
        let comes = s.mascot && !s.hushes(Caller::Mascot) && m.wanted(s.antics());
        self.st.sip = comes.then(|| notchi_core::visit::Visit::new(m, clock::mono(), true));
        let today = water::today_ml(&self.st.store.water, &clock::local_now());
        self.offer_hud(HudKind::Did(Did::Drank(today, self.st.settings.water.goal_ml)));
    }

    /// Las tareas a las que toca avisar ("Time's up", D70, D75): se apunta
    /// el aviso en la tarea (un reinicio no lo repite) y sale, o espera su
    /// turno si el notch está abierto o ya se ve otro aviso.
    fn check_tasks(&mut self) {
        // Sin la página To-do o sin sus avisos no hay "Time's up" (D105).
        if !(self.st.settings.pages.todo && self.st.settings.todo.alerts) {
            return;
        }
        let now = clock::local_now();
        let due = self.st.store.todo.due_alerts(&now);
        if due.is_empty() {
            return;
        }
        for (id, at) in due {
            self.st.store.todo.mark_alerted(id, at);
            pinfo!("todo: alert #{id}");
            self.offer_task(id);
        }
        self.store_changed();
    }

    /// Muestra el aviso de `id` ya, o lo pone en la cola.
    fn offer_task(&mut self, id: u64) {
        if self.must_wait(Caller::Reminders) {
            self.task_alerts.push(id, true);
        } else {
            self.show_peek(PeekKind::Task(id), true);
        }
    }

    /// El aviso de la próxima cita, si le toca y el notch está libre; si no, se
    /// vuelve a mirar cuando lo esté: no hay cola, vale mientras no haya
    /// empezado hace rato. Con el PC bloqueado también espera, que al despertar
    /// nadie lo vería. El log no dice de qué cita es.
    fn check_appointments(&mut self) -> bool {
        let lead = self.st.settings.appointment_notice;
        if lead == 0 || self.locked || self.must_wait(Caller::Reminders) {
            return false;
        }
        let now = clock::unix_now().div_euclid(60);
        let told = &mut self.st.store.appointments_told;
        let Some(u) = notchi_core::appointments::due(&self.upcoming, told, now, lead).cloned() else {
            return false;
        };
        told.add(&u, now);
        self.store_changed();
        pinfo!("appointments: notice");
        let sound = self.appointment_again.take().as_ref() != Some(&u);
        self.show_peek(PeekKind::Appointment(u.what), sound);
        true
    }

    /// Con el notch cerrado y libre, el siguiente aviso que espera: primero la
    /// cita que está al caer, luego las tareas cuyo aviso siga valiendo
    /// (abiertas y con el mismo momento; D76), después el agua si aún hace falta
    /// (D75).
    fn show_next_alert(&mut self) {
        // Lo que tapó otro aviso; con su opción apagada, ya no sale. Antes que los
        // recordatorios, que "No molestar" puede callar sin callarlo a él.
        if !self.must_wait(Caller::Clock) && self.release_pomodoro() && self.peek.is_some() {
            return;
        }
        if self.must_wait(Caller::Reminders) {
            return self.show_late();
        }
        if self.check_appointments() {
            return;
        }
        let now = clock::local_now();
        let wanted = water::reminder_still_wanted(&now, &self.st.store.water, self.st.store.water_reminded, &self.st.settings.water);
        let todo = &self.st.store.todo;
        let still_open = |id| todo.alert_pending(id);
        match next_alert(&mut self.task_alerts, &mut self.water_queue, still_open, wanted) {
            Some(Alert::Task { id, sound }) => self.show_peek(PeekKind::Task(id), sound),
            Some(Alert::Water { sound }) => {
                // Cuenta desde que se ve, no desde que venció.
                self.st.store.water_reminded = Some(now);
                self.store_changed();
                self.show_peek(PeekKind::Water, sound);
            }
            None => self.show_late(),
        }
    }

    /// Lo que un ayudante o un programa dijo sin poder salir, si aún vale.
    fn show_late(&mut self) {
        if !self.must_wait(Caller::Helpers) {
            if let Some(n) = self.st.agents.take_late(clock::mono()) {
                return self.show_agent(n);
            }
        }
        if !self.must_wait(Caller::Programs) {
            if let Some(n) = self.take_late_note() {
                pinfo!("peek: notification, late");
                return self.show_peek(PeekKind::Note(n), true);
            }
        }
        if !self.must_wait(Caller::Pc) {
            let net = self.late_net.take().filter(|(_, at)| clock::mono() - at < LATE_NOTE_S);
            let known = |n: &NetNews| *n == NetNews::Lost && self.airplane == Some(true);
            let kind = net.filter(|(n, _)| !known(n)).map(|(n, _)| net_peek(n, self.last_wifi.clone()));
            if let Some(k) = kind.filter(|k| system_peek_allowed(k, &self.st.settings)) {
                pinfo!("peek: {}, late", system_log_name(&k));
                return self.show_peek(k, false);
            }
            let fresh = |(_, at): &(PeekKind, f64)| clock::mono() - at < LATE_NOTE_S;
            let late = self.late_download.take().filter(fresh);
            if let Some((k, _)) = late.filter(|(k, _)| system_peek_allowed(k, &self.st.settings)) {
                pinfo!("peek: download, late");
                return self.show_peek(k, false);
            }
        }
        self.offer_tour();
    }

    /// Aplica una orden sobre las tareas y guarda con el debounce de 500 ms
    /// (spec 6.2). El log dice qué se hizo y con qué id, nunca el título ni
    /// la nota (D60); las ediciones, que llegan con cada tecla, no se anotan.
    fn todo_cmd(&mut self, c: TodoCmd) {
        let now = clock::local_now();
        // Done o Snooze sobre una tarea cuyo aviso se ve: se va y sale el siguiente.
        let mut peek_done = None;
        // El día de la que se acaba de hacer.
        let mut checked = None;
        let todo = &mut self.st.store.todo;
        let (changed, note) = match c {
            TodoCmd::Add { title, date } => match todo.add(&title, date, now) {
                Some(id) => (true, Some(("added", id))),
                None => {
                    if todo.open_count() >= notchi_core::todo::MAX_OPEN {
                        pwarn!("todo: {} open tasks; not adding", notchi_core::todo::MAX_OPEN);
                    }
                    (false, None)
                }
            },
            TodoCmd::Check(id) => {
                peek_done = Some(id);
                checked = todo.task(id).map(|t| t.date);
                (todo.check(id, now), Some(("done", id)))
            }
            TodoCmd::Snooze(id) => {
                peek_done = Some(id);
                let minutes = self.st.settings.todo.snooze_min as i64;
                (todo.snooze_for(id, &now, minutes), Some(("snoozed", id)))
            }
            TodoCmd::SetTitle(id, s) => (todo.set_title(id, &s), None),
            // Un día, una hora o una repetición que dejan el aviso en el
            // pasado no avisan (D70); tampoco reabrir una tarea cuya hora ya
            // pasó (D77).
            TodoCmd::Uncheck(id, day) => (todo.uncheck(id, day) && settle(todo, id, &now), Some(("reopened", id))),
            TodoCmd::SetDate(id, d) => (todo.set_date(id, d) && settle(todo, id, &now), None),
            TodoCmd::SetTime(id, t) => (todo.set_time(id, t) && settle(todo, id, &now), None),
            TodoCmd::SetRepeat(id, r) => (todo.set_repeat(id, r, Date::of(&now)) && settle(todo, id, &now), None),
            TodoCmd::SetNote(id, s) => (todo.set_note(id, &s), None),
            TodoCmd::SetList(id, list) => (todo.set_list(id, list), None),
            TodoCmd::Delete(id) => (todo.delete(id), Some(("deleted", id))),
            TodoCmd::AddList { for_task, name } => {
                let color = todo.next_free_color();
                match todo.add_list(&name, color) {
                    Some(list) => {
                        todo.set_list(for_task, list);
                        pinfo!("todo: list added #{list}");
                        // Abre su editor de lista con el nombre a la vista.
                        let p = &mut self.st.ui.planner;
                        p.list_edit = Some(list);
                        p.list_name_buf = name;
                        p.menu = None;
                        (true, None)
                    }
                    None => (false, None),
                }
            }
            TodoCmd::RenameList(list, name) => (todo.rename_list(list, &name), None),
            TodoCmd::RecolorList(list, color) => (todo.recolor_list(list, color), None),
            TodoCmd::DeleteList(list) => {
                let ok = todo.delete_list(list);
                if ok {
                    pinfo!("todo: list deleted #{list}");
                }
                (ok, None)
            }
        };
        if !changed {
            return;
        }
        if let Some((what, id)) = note {
            pinfo!("todo: {what} #{id}");
        }
        self.store_changed();
        if let Some(id) = peek_done.filter(|id| self.peek == Some(PeekKind::Task(*id))) {
            self.task_alerts.remove(id);
            self.task_told(id, checked.is_some());
        }
        if checked.is_some_and(|due| self.st.store.todo.day_is_done(due, Date::of(&now))) {
            self.offer_visit(Moment::AllDone);
        }
    }

    /// Lo que se contestó al aviso de una tarea: la mascota lo celebra, o
    /// bosteza, y se va; sin ella, se va ya.
    fn task_told(&mut self, id: u64, done: bool) {
        let title = self.st.store.todo.task(id).map(|t| t.title.clone()).unwrap_or_default();
        let told = PeekKind::TaskTold { title, done };
        let play = crate::acting::of_peek(&told, &self.st.power);
        if self.input.calm || !play.is_some_and(|p| p.comes(&self.st.settings)) {
            return self.end_peek();
        }
        self.dismiss_peek();
        self.show_peek(told, false);
    }

    /// Si toca recordar beber (D46): con el notch cerrado sale el aviso; abierto,
    /// queda pendiente hasta que se cierre.
    /// Aplica una orden de la página Shelf sobre `store.shelf` y guarda con
    /// el debounce de siempre. El log lleva cuentas, nunca rutas ni textos.
    fn shelf_cmd(&mut self, c: ShelfCmd) {
        let shelf = &mut self.st.store.shelf;
        // Solo lo que está en el disco: una app de Inicio no tiene ruta.
        let on_disk = |ids: &[u64]| -> Vec<String> {
            let paths = ids.iter().filter_map(|id| shelf.get(*id)).map(|i| i.path.clone());
            paths.filter(|p| !notchi_core::shell_app::is_shell_app(p)).collect()
        };
        let changed = match c {
            ShelfCmd::Remove(ids) => {
                let n = shelf.remove(&ids);
                if n > 0 {
                    pinfo!("shelf: removed {n}");
                }
                n > 0
            }
            ShelfCmd::Open(id) => {
                if let Some(item) = shelf.get(id) {
                    shell::open(&item.path);
                }
                false
            }
            ShelfCmd::WantThumbs(paths) => {
                let px = (notchi_core::shelf_layout::THUMB * self.gfx.scale()).ceil() as u32;
                for p in paths {
                    if !self.st.shelf_thumbs.contains_key(&p) {
                        self.st.shelf_thumbs.insert(p.clone(), None);
                        shelf_worker::request_thumb(p, px, self.sink.clone());
                    }
                }
                false
            }
            ShelfCmd::DragOut(ids) => {
                // Uno solo: un segundo empezaría con el botón ya suelto y
                // soltaría otra vez en el destino.
                if !self.pending_deferred.iter().any(|d| matches!(d, Deferred::DragOut(_))) {
                    self.pending_deferred.push(Deferred::DragOut(ids));
                }
                false
            }
            ShelfCmd::ShowInFolder(ids) if self.simulate => {
                pinfo!("shelf: {} shown in their folder (simulated)", on_disk(&ids).len());
                false
            }
            ShelfCmd::ShowInFolder(ids) => {
                shell::show_in_folder(on_disk(&ids));
                false
            }
            ShelfCmd::CopyPaths(ids) => {
                let paths = on_disk(&ids);
                if !paths.is_empty() && self.copy_text(&paths.join("\r\n")) {
                    pinfo!("shelf: copied {} paths", paths.len());
                    self.st.ui.shelf.copied(clock::mono());
                    self.request_frame();
                }
                false
            }
            // De uno en uno: el botón espera al que está en marcha.
            ShelfCmd::Zip(ids) => {
                let paths = on_disk(&ids);
                if !paths.is_empty() && self.st.ui.shelf.zip_started() {
                    services::shelf_zip::start(paths, notchi_core::t!("Comprimido", "Archive"), self.sink.clone());
                    self.request_frame();
                }
                false
            }
            ShelfCmd::Clear => {
                let n = shelf.clear();
                if n > 0 {
                    pinfo!("shelf: cleared");
                }
                n > 0
            }
        };
        if changed {
            self.store_changed();
        }
    }

    fn check_water(&mut self) {
        let now = clock::local_now();
        let since = self.presence.tick(&now);
        // Sin la página Agua no hay recordatorios (D105).
        if !self.st.settings.pages.water {
            return;
        }
        let store = &self.st.store;
        if !water::reminder_due(&now, &store.water, store.water_reminded, since, &self.st.settings.water) {
            return;
        }
        self.st.store.water_reminded = Some(now);
        self.store_changed();
        pinfo!("water: reminder");
        // Con el notch abierto o con otro aviso a la vista, espera (D75).
        if let Some(sound) = self.water_queue.due(self.must_wait(Caller::Reminders)) {
            self.show_peek(PeekKind::Water, sound);
        }
    }

    /// Si lleva demasiado sentado, se lo dice; en mitad de una concentración
    /// del Pomodoro, no: espera a que acabe.
    fn check_moves(&mut self) {
        let due = self.st.moves.tick(clock::mono(), idle_seconds(), &self.st.settings.moves);
        let p = &self.st.pomodoro;
        let focusing = p.is_running() && p.phase == notchi_core::pomodoro::Phase::Focus;
        if due && !focusing {
            self.offer_move();
        }
    }

    /// Sale si el notch está libre; si no, se vuelve a mirar al minuto. No
    /// suena: es una sugerencia.
    fn offer_move(&mut self) {
        if !self.must_wait(Caller::Reminders) {
            pinfo!("moves: time to move");
            self.st.moves.show(clock::mono());
            self.show_peek(PeekKind::Move, false);
        }
    }

    /// Lo que se ve ahora con el notch cerrado (spec de avisos y HUDs, 6.1).
    fn showing(&self) -> Showing {
        match (&self.peek, &self.hud) {
            (Some(k), _) if is_reminder(k) => Showing::Reminder,
            (Some(_), _) => Showing::System,
            (None, Some(h)) => Showing::Hud(hud_tag(h)),
            (None, None) => Showing::Nothing,
        }
    }

    /// Un HUD: sale ya (sustituye a un aviso del sistema o a otro HUD), se
    /// reinicia si es del mismo tipo, o se pierde (D88, D92).
    /// La mascota se asoma si el brillo o el volumen cruzan el límite; una que ya
    /// está fuera no vuelve a empezar.
    fn crosses(&mut self, k: &HudKind, play: Option<notchi_core::acting::Play>) {
        let play = play.filter(|p| p.comes(&self.st.settings));
        let same = play.is_some() && self.st.scene.map(|s| s.0) == play && crate::acting::left(k, self.st.scene) > 0.0;
        if play.is_some() && !same {
            self.st.scene = crate::acting::starting(play, self.input.calm);
        }
    }

    fn offer_hud(&mut self, k: HudKind) {
        if !hud_allowed(&k, &self.st.settings) {
            return;
        }
        // Contesta a una tecla del usuario: "No molestar" no lo calla.
        match arrive(self.covered(), self.showing(), Incoming::Hud(hud_tag(&k))) {
            Verdict::Show | Verdict::Restart => {
                if self.hud.as_ref() != Some(&k) {
                    pinfo!("hud: {}", hud_log(&k));
                }
                self.dismiss_peek();
                // El trago de la mascota se ve entero.
                if !matches!(k, HudKind::Brightness(_) | HudKind::Volume { .. }) {
                    let play = crate::acting::of_hud(&k, self.st.pomodoro.phase);
                    self.st.scene = crate::acting::starting(play, self.input.calm);
                }
                let secs = match (&k, &self.st.sip) {
                    (HudKind::Did(Did::Drank(..)), Some(v)) => (v.until() - clock::mono() + 0.3).max(HUD_S),
                    // Sus otras escenas, también.
                    _ => crate::acting::hud_secs(&k, self.st.scene, &self.st.settings, HUD_S),
                };
                if self.hud.is_none() {
                    // Lo que medía el texto del anterior no es lo que mide este.
                    self.st.hud_text_w = 0.0;
                }
                self.hud = Some(k);
                unsafe {
                    SetTimer(self.hwnd, TIMER_HUD, (secs * 1000.0) as u32, None);
                }
                self.request_frame();
            }
            Verdict::Wait | Verdict::Drop => {}
        }
    }

    /// Lo que dijo `NetWatch`: el aviso si hay noticia, y el temporizador
    /// hasta la próxima comprobación de una pérdida (D95).
    fn net_news(&mut self, news: Option<NetNews>) {
        unsafe {
            match self.net.due() {
                Some(t) => {
                    let ms = ((t - clock::mono()).max(0.0) * 1000.0).ceil() as u32;
                    SetTimer(self.hwnd, TIMER_NET, ms.max(1), None);
                }
                None => {
                    let _ = KillTimer(self.hwnd, TIMER_NET);
                }
            }
        }
        // Con el modo avión se sabe por qué: ya lo ha dicho él.
        let expected = |n: &NetNews| *n == NetNews::Lost && self.airplane == Some(true);
        if let Some(n) = news.filter(|n| !expected(n)) {
            self.tell_net(n);
        }
    }

    /// Con el notch ocupado espera, si al quedar libre sigue siendo verdad.
    fn tell_net(&mut self, n: NetNews) {
        let waited = self.late_net.take().map(|(w, _)| w);
        let Some(n) = still_to_tell(waited, n) else { return };
        let kind = net_peek(n, self.last_wifi.clone());
        let wanted = system_peek_allowed(&kind, &self.st.settings) && !self.st.settings.hushes(Caller::Pc);
        if !self.shows_system(kind) && wanted {
            pinfo!("network: {n:?} waits for the notch");
            self.late_net = Some((n, clock::mono()));
        }
    }

    fn dismiss_hud(&mut self) {
        if self.hud.take().is_some() {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_HUD);
            }
            self.request_frame();
        }
    }

    /// El cristal tiene que estar en marcha: estilo de cristal y el notch a
    /// la vista (D113).
    fn glass_wanted(&self) -> bool {
        notchi_core::glass::glass_wanted(self.style(), !self.fullscreen && !self.locked)
    }

    /// El cristal puede dibujar de verdad: lo quiere el estilo, no se rindió
    /// (Escritorio remoto, pantalla girada…) y el sombreador corre aquí. Solo
    /// entonces se queda la GPU en reposo y se copia la pantalla (D116).
    fn glass_running(&self) -> bool {
        self.glass_wanted() && self.glass.can_run() && self.gfx.glass_available()
    }

    /// Por qué el cristal elegido no se ve, si es que no puede. Con la skin de
    /// Rusty Files no se cuenta: el estilo no se elige aquí.
    fn glass_off(&self) -> Option<notchi_core::glass::GlassOff> {
        if self.skin.is_some() || !self.style().is_glass() {
            return None;
        }
        let hardware = self.gfx.glass_hardware();
        self.glass
            .off()
            .or_else(|| (!hardware).then_some(notchi_core::glass::GlassOff::NoGraphics))
    }

    /// El cristal en marcha de verdad: corriendo y fuera del reposo largo.
    /// Con la mascota dormida se queda congelado, sin copia de la pantalla y
    /// sin retener la GPU (O23), salvo que el usuario apague Congelar (D134).
    fn glass_live(&self) -> bool {
        // Escondido no hay cristal que ver: tampoco se copia la pantalla.
        let gone = self.st.settings.hidden() && self.mode == Mode::Closed && self.island.settled();
        !gone && self.glass_running() && !glass_frozen(&self.glass_prefs(), self.st.mascot.as_ref(), clock::mono())
    }

    /// Los ajustes del cristal elegido, o los que se arrastran en Ajustes
    /// (vista en directo, D133). Sin cristal, los del Líquido (no se usan).
    fn glass_prefs(&self) -> GlassPrefs {
        // Con la skin de Rusty Files, el cristal de su fondo (D157).
        if let Some(skin) = &self.skin {
            return skin.glass;
        }
        let style = self.st.settings.style;
        self.glass_preview
            .or_else(|| self.st.settings.glass_prefs(style).copied())
            .unwrap_or_else(|| GlassPrefs::defaults(style))
    }

    /// Cómo pinta el estilo elegido, con lo que se arrastra en Ajustes. El
    /// cristal, mientras no corre, como el Ahumado de serie.
    fn own_look(&self) -> notchi_core::look::Look {
        let style = self.style();
        match self.solid_preview.as_ref().or_else(|| self.st.settings.solid_prefs(style)) {
            Some(p) => p.look(style),
            None => *notchi_core::look::look_for(style),
        }
    }

    /// El estilo que se pinta: el de Rusty Files si se sigue su skin (D157);
    /// si no, el elegido.
    fn style(&self) -> notchi_core::settings::Style {
        self.skin.as_ref().map_or(self.st.settings.style, |s| s.style)
    }

    /// Los efectos de animación de Windows: al arrancar y cuando avisa de un
    /// cambio. Apagados, el notch cambia de tamaño sin moverse.
    fn refresh_motion(&mut self) {
        let calm = !window::animations_on(self.simulate);
        if calm != self.island.calm() {
            pinfo!("motion: Windows animation effects {}", if calm { "off" } else { "on" });
            self.island.set_calm(calm);
            self.input.calm = calm;
            self.outgoing = None;
            self.request_frame();
        }
    }

    /// En una prueba, el Rusty Files de este PC no cuenta: solo un aspecto que se le dé.
    fn sees_rusty_files(&self) -> bool {
        !self.simulate
            || ["RUSTYFILES_LOOK", "RUSTYFILES_CONFIG_DIR"]
                .iter()
                .any(|v| std::env::var_os(v).is_some())
    }

    /// Lee otra vez la skin de Rusty Files (D157): al arrancar, al abrir el
    /// notch, cuando Windows avisa de un cambio, cuando
    /// Rusty Files escribe su `look.json` y al tocar el interruptor. En una
    /// prueba, solo si se le da ese archivo.
    fn refresh_skin(&mut self) {
        let sees = self.sees_rusty_files();
        self.st.rusty_battery = if sees { crate::addon::rusty_battery() } else { None };
        let on = sees && crate::addon::follows_rusty_files(&self.st.settings);
        let skin = on.then(crate::addon::rusty_skin);
        if skin == self.skin {
            return;
        }
        match &skin {
            Some(s) => pinfo!(
                "skin: Rusty Files, {} {:?} with accent #{:06X}, font {:?}, text {:.2}, {} colours",
                if s.dark { "dark" } else { "light" },
                s.style,
                s.notch_accent,
                s.font,
                s.text,
                if s.colors.is_some() { "its" } else { "own" }
            ),
            None => pinfo!("skin: Brimsy's own"),
        }
        let old_style = self.style();
        self.skin = skin.clone();
        self.gfx.set_accent(skin.as_ref().map(|s| Color::hex(s.notch_accent)));
        self.gfx.set_font(skin.as_ref().and_then(|s| s.font.as_deref()));
        self.set_dpi(self.monitor.dpi);
        // Pasar a un cristal saca el notch de las capturas, como al elegirlo
        // a mano (D118): si no, el cristal se vería a sí mismo.
        if self.style() != old_style && self.style().is_glass() && !self.st.settings.hide_in_capture {
            pinfo!("skin: glass backdrop, hiding the notch from captures");
            self.st.settings.hide_in_capture = true;
            window::hide_in_capture(self.hwnd, true);
            self.st.cmd(Command::SaveSettings);
        }
        if !self.glass_wanted() {
            self.glass.stop(self.hwnd, &mut self.gfx);
        }
        self.request_frame();
        if let Some(w) = &mut self.settings_win {
            w.set_skin(skin);
        }
    }

    /// Notch abierto o en pantalla completa: los recordatorios esperan y lo
    /// demás se pierde (D88).
    fn covered(&self) -> bool {
        blocked_by(self.expanded, self.fullscreen) || self.aside.away() || self.st.carry
    }

    /// Lo mismo, y también cuando "No molestar" calla a `who`.
    fn held(&self, who: Caller) -> bool {
        self.covered() || self.st.settings.hushes(who)
    }

    /// "No molestar" desde la bandeja, la cabecera o un atajo: cerrado, el
    /// notch dice cómo queda.
    fn set_dnd(&mut self, on: bool) {
        let mut s = self.st.settings.clone();
        s.dnd = on;
        // Al quitarlo sale lo que esperaba: antes, la respuesta.
        if !on {
            self.offer_hud(HudKind::Did(Did::Dnd(on)));
        }
        self.apply_settings(s);
        if on {
            self.offer_hud(HudKind::Did(Did::Dnd(on)));
        }
    }

    /// "No molestar" calla a otros que antes: el que se veía y ya no puede
    /// vuelve a su cola, y sale lo que esperaba y ahora sí puede.
    fn dnd_changed(&mut self) {
        let s = &self.st.settings;
        let hushed = self.peek.as_ref().and_then(caller_of).is_some_and(|c| s.hushes(c));
        if s.hushes(Caller::Mascot) || s.hushes(Caller::Helpers) {
            // La de un ayudante que sí puede vuelve sola.
            self.st.visits.clear();
            self.st.crowd.clear();
        }
        if hushed {
            self.requeue_peek();
            self.dismiss_peek();
        }
        self.release_pomodoro();
        self.show_next_alert();
        self.waiting_visit();
    }

    /// El recordatorio que se ve volverá a salir (sin sonar otra vez).
    fn requeue_peek(&mut self) {
        match &self.peek {
            Some(PeekKind::Water) => self.water_queue.hidden_by_auto_open(),
            Some(PeekKind::Task(id)) => self.task_alerts.requeue_front(*id),
            Some(PeekKind::PhaseOver) => (self.pomodoro_pending, self.clock_told) = (true, true),
            Some(PeekKind::TimerOver) => (self.timer_pending, self.clock_told) = (true, true),
            Some(PeekKind::Appointment(a)) => {
                if let Some(u) = self.upcoming.iter().find(|u| u.what == *a) {
                    self.st.store.appointments_told.forget(u);
                    self.appointment_again = Some(u.clone());
                }
            }
            Some(PeekKind::Tour) => self.requeue_tour(),
            _ => {}
        }
    }

    /// El fin de fase, o el del temporizador suelto, que esperaba a que se
    /// pudiera avisar. Devuelve si avisa ahora.
    fn release_pomodoro(&mut self) -> bool {
        if self.fullscreen || self.st.settings.hushes(Caller::Clock) {
            return false;
        }
        // Si entretanto se volvió a poner en marcha, ya no hay nada que decir.
        let timer = std::mem::take(&mut self.timer_pending) && self.st.clocks.timer.rang();
        let phase = std::mem::take(&mut self.pomodoro_pending);
        let sound = !std::mem::take(&mut self.clock_told);
        // Un solo aviso: el Pomodoro sigue contándolo en su sitio.
        if timer {
            self.timer_alert(sound);
        } else if phase {
            self.pomodoro_alert(sound);
        }
        timer || phase
    }

    /// Un atajo de teclado. Los que abren algo no hacen nada con el notch
    /// escondido (a pantalla completa) o apartado.
    fn on_shortcut(&mut self, a: Action) {
        pinfo!("hotkeys: {a:?}");
        self.look_at_fullscreen();
        let away = self.fullscreen || self.aside.away();
        let pages = self.st.settings.pages;
        match a {
            Action::Dnd => self.set_dnd(!self.st.settings.dnd),
            Action::Timer if pages.pomodoro => {
                let (wall, clocks) = (clock::wall(), &mut self.st.clocks);
                let did = match clocks.chosen {
                    Choice::Focus => {
                        self.st.pomodoro.toggle(wall);
                        Did::Timer(self.st.pomodoro.is_running())
                    }
                    c @ Choice::Timer => {
                        clocks.timer.toggle(wall);
                        Did::Clock(c, clocks.timer.is_running())
                    }
                    c @ Choice::Stopwatch => {
                        clocks.watch.toggle(wall);
                        Did::Clock(c, clocks.watch.is_running())
                    }
                };
                self.schedule_pomodoro();
                // La tecla ya contesta a lo que preguntaba el aviso.
                if matches!(self.peek, Some(PeekKind::PhaseOver | PeekKind::TimerOver)) {
                    self.dismiss_peek();
                }
                self.offer_hud(HudKind::Did(did));
            }
            Action::Drink if pages.water => {
                let m = self.drink();
                self.show_sip(m);
            }
            Action::Aside => self.toggle_aside_lock(),
            Action::Mic => self.press_mic(),
            Action::Minimal => self.set_minimal(!self.st.settings.minimal, "hotkey"),
            Action::Settings => self.open_settings(),
            Action::Close => self.collapse(),
            Action::Open if !away => match self.expanded {
                true => self.collapse(),
                false => self.expand(),
            },
            Action::Page(i) if !away => {
                if let Some(p) = PageKind::ALL.get(i as usize).filter(|p| p.enabled(&pages)) {
                    self.toggle_page(*p);
                }
            }
            Action::Planner if !away && pages.todo => match self.planner_open {
                true => self.collapse(),
                false => self.open_planner(None),
            },
            Action::NewTask if !away && pages.todo => {
                if self.expanded && self.text_focus && self.st.page == PageKind::Todo && !self.planner_open {
                    self.collapse();
                } else {
                    self.close_planner(true);
                    self.set_page(PageKind::Todo);
                    self.expand();
                    let text = self.st.ui.todo.add_buf.clone();
                    self.input
                        .focus_field(crate::ui::wid("todo.add"), &text, notchi_core::todo::MAX_TITLE);
                    self.focus_text();
                }
            }
            _ => {}
        }
        self.request_frame();
    }

    /// El micrófono importa: un programa lo usa y se ve, o está abierto el
    /// panel de sonido. Si no, solo se escucha por si lo calla la tecla del
    /// teclado, que saca su HUD.
    fn sync_mic(&mut self) {
        let s = &self.st.settings;
        let shown = self.st.mic_dot().is_some() && (s.in_use_dot || s.taskbar_row);
        let want = shown || self.st.panel == Some(notchi_core::panels::Kind::Volume);
        let ear = want || s.huds.microphone;
        if self.simulate || (want, ear) == (self.mic_heard, self.mic_ear) {
            return;
        }
        // Volver a pedirlo lo lee otra vez: hace falta si ahora se enseña.
        let ask = ear != self.mic_ear || want && !self.mic_heard;
        (self.mic_heard, self.mic_ear) = (want, ear);
        if !want {
            self.st.mic = Default::default();
        }
        if let Some(m) = self.microphone().filter(|_| ask) {
            m.listen(ear);
        }
    }

    /// Su hilo, que arranca la primera vez.
    fn microphone(&mut self) -> Option<&services::microphone::Microphone> {
        if self.microphone.is_none() {
            self.microphone = services::microphone::Microphone::start(self.sink.clone());
        }
        self.microphone.as_ref()
    }

    /// Calla el micrófono, o deja de hacerlo. Contesta un HUD, cuando Windows
    /// lo ha hecho de verdad.
    fn press_mic(&mut self) {
        if self.simulate {
            // El de este PC no se toca.
            let state = State::of(self.st.mic.pressed().as_slice());
            self.on_event(AppEvent::Microphone {
                news: false,
                state,
                asked: true,
            });
        } else if let Some(m) = self.microphone() {
            m.press();
        }
    }

    /// Lo mismo desde el panel de sonido, que ya lo enseña.
    fn set_mic(&mut self, muted: bool) {
        self.mic_is(State::of(&[muted]));
        if !self.simulate {
            if let Some(m) = self.microphone() {
                m.set(muted);
            }
        }
    }

    fn mic_is(&mut self, state: State) {
        if self.st.mic != state {
            pinfo!("microphone: {state:?}");
        }
        self.st.mic = state;
        self.mic_in_panel();
        self.check_rest();
        self.request_frame();
    }

    /// El panel de sonido lee cada poco; esto llega en el momento, y manda.
    fn mic_in_panel(&mut self) {
        let mic = self.st.panels.sound.as_mut().and_then(|s| s.mic.as_mut());
        if let (Some(m), Some(muted)) = (mic, self.st.mic.muted()) {
            m.muted = muted;
        }
    }

    /// Abre el notch en `p`; si ya está en ella, lo cierra.
    fn toggle_page(&mut self, p: PageKind) {
        if self.expanded && self.st.page == p && !self.planner_open && self.st.panel.is_none() && self.tour_step().is_none() {
            return self.collapse();
        }
        self.close_planner(true);
        self.set_page(p);
        self.expand();
        // Pedida con una tecla, como la tarea nueva: lo que se escriba ya busca.
        if self.expanded && p == PageKind::Clipboard && pages::clipboard::can_find(&self.st) {
            self.input.edit = None;
            self.input.focused = Some(pages::clipboard::keys());
            self.focus_text();
        }
    }

    /// Fija el notch apartado, o lo suelta. No se guarda: al volver a arrancar
    /// está en su sitio.
    fn toggle_aside_lock(&mut self) {
        if self.fullscreen {
            return;
        }
        let (at, _) = self.around();
        let change = self.aside.toggle_lock(at);
        let on = self.aside.locked();
        pinfo!("aside: lock {}", if on { "on" } else { "off" });
        if let Some(away) = change {
            self.set_aside(away);
        }
        self.offer_hud(HudKind::Did(Did::Aside(on)));
        self.aside_step();
    }

    /// Dónde está el puntero respecto al notch, y lo que lo separa de su borde
    /// (dp); sin saber dónde está, muchísimo. El sitio se calcula una vez, y
    /// apartado ninguna: esto se repite mientras esté fijado.
    fn around(&self) -> (notchi_core::step_aside::Around, f32) {
        use notchi_core::step_aside::{Around, BACK_MARGIN};
        let dragging = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        // En el Shelf abierto, Ctrl y Mayús eligen varios archivos.
        let choosing = self.expanded && self.st.page == PageKind::Shelf && !self.st.ui.tour.teaches_aside();
        let away = self.aside.away();
        let r = if away { self.aside_spot } else { self.target_hover_rect() };
        let p = self.cursor_dip();
        let gap = p.map_or(f32::MAX, |p| {
            let dx = (r.x - p.x).max(p.x - r.right()).max(0.0);
            let dy = (r.y - p.y).max(p.y - r.bottom()).max(0.0);
            dx.hypot(dy)
        });
        let near = Rect::new(r.x - ASIDE_NEAR.0, r.y, r.w + 2.0 * ASIDE_NEAR.0, r.h + ASIDE_NEAR.1);
        let back = if away { BACK_MARGIN } else { 0.0 };
        let at = Around {
            near: p.is_some_and(|p| near.contains(p)) && !choosing,
            // En la visita se suelta para que vuelva, y el puntero sigue ahí.
            over: away && !self.st.ui.tour.teaches_aside() && p.is_some_and(|p| r.contains(p)),
            busy: self.text_focus || self.planner_open || self.fullscreen || dragging,
            close: gap <= self.st.settings.aside.reach.dp() + back,
            open: self.expanded,
        };
        (at, gap)
    }

    /// Mira la tecla, el botón y el puntero, y aparta el notch o lo devuelve.
    /// Con todo suelto y el notch en su sitio, no queda ningún temporizador.
    fn aside_step(&mut self) {
        let (at, gap) = self.around();
        if let Some(away) = self.aside.step(at) {
            self.set_aside(away);
        }
        if self.aside.away() {
            // Apartado no hay notch donde pulsar: lo suelta el mismo botón, en
            // el mismo sitio.
            self.want_side_button(self.aside.locked() && at.over);
        }
        let held = self.aside.key || self.aside.button || !self.aside.locked();
        let ms = match (held, self.aside.away()) {
            (true, _) => ASIDE_MS,
            // Para volver no hay prisa.
            (false, true) => 2 * ASIDE_MS,
            (false, false) => notchi_core::step_aside::look_again_ms(gap - self.st.settings.aside.reach.dp()),
        };
        unsafe {
            if self.aside.watching() {
                SetTimer(self.hwnd, TIMER_ASIDE, ms, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_ASIDE);
            }
        }
    }

    /// Aparta el notch: se cierra, se queda en una raya y los clics pasan a lo
    /// que hay debajo. Al volver sale lo que esperaba.
    fn set_aside(&mut self, away: bool) {
        pinfo!("aside: {}", if away { "away" } else { "back" });
        let shown = !away && self.st.ui.tour.teaches_aside();
        self.st.ui.tour.stepped_aside(away, clock::mono());
        window::set_click_through(self.hwnd, away);
        if away {
            self.collapse();
            let g = geom_for_mode(&self.wanted_mode(), &self.st, false);
            let cx = self.shifted_cx(g);
            self.aside_spot = Rect::new(cx - g.w / 2.0, 0.0, g.w, g.h.max(HIDDEN_HIT)).inset(-shoulder_for(g.r) - 2.0, 0.0);
            self.hovering = false;
            self.input.mouse = None;
            self.want_side_button(false);
        } else {
            // El botón vuelve a ser de los demás hasta que el puntero entre.
            self.want_side_button(false);
            if self.peek.is_some() {
                self.peek_until = self.peek_until.max(clock::mono() + PEEK_LEAVE_S);
                let left = self.peek_until - clock::mono();
                unsafe {
                    SetTimer(self.hwnd, TIMER_PEEK, (left * 1000.0) as u32, None);
                }
            }
            // Ya estaba cerrado: saca lo que esperaba.
            self.collapse();
            // Enseñado, la visita sigue sin tener que ir a buscarla.
            if shown {
                self.expand();
            }
        }
        self.request_frame();
    }

    /// Con el puntero encima (`over`), el botón lateral elegido es del notch.
    fn want_side_button(&mut self, over: bool) {
        let aside = self.st.settings.aside;
        let lock = aside.lock_button();
        // Apartado, de los demás se encarga lo que hay debajo.
        let hold = if self.aside.away() { 0 } else { aside.buttons() };
        if lock == 0 && aside.buttons() == 0 {
            self.side_button = None;
            return;
        }
        if over && self.side_button.is_none() {
            match services::side_button::SideButton::start(self.sink.clone()) {
                Ok(b) => self.side_button = Some(b),
                Err(e) => pwarn!("side button: {e}"),
            }
        }
        if let Some(b) = &self.side_button {
            match over {
                true => b.want(hold, lock),
                false => b.want(0, 0),
            }
        }
    }

    /// Entra o sale de la pantalla completa (spec 6.2, D93). Al entrar se
    /// cierra todo lo abierto, el recordatorio a la vista vuelve a su cola y
    /// las ventanas se esconden; al salir se muestran sin activarse, se
    /// ponen encima, y salen el Pomodoro aplazado y lo que esperaba.
    fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = on;
        services::windows_hud::set_active(!on);
        self.sync_win_key();
        self.sync_dim();
        if on {
            if self.planner_open {
                self.close_planner(false);
            }
            if self.text_focus {
                self.blur_text();
            }
            self.let_go();
            if self.expanded {
                self.collapse();
            }
            self.requeue_peek();
            self.dismiss_peek();
            self.dismiss_hud();
            // Un hover en marcha no abrirá nada escondido, y al volver el
            // puntero empieza de cero.
            self.hover.force_close();
            self.sync_hover_timer();
            self.hovering = false;
            self.input.mouse = None;
            // Sin animar escondido: al volver ya está cerrado.
            self.follow.stop_glide();
            let g = self.geom_for(&Mode::Closed);
            self.island.snap(g);
            self.mode = Mode::Closed;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.gfx.set_shown(false);
            self.shown = false;
            // Escondido, el cristal no gasta: sin copia de la pantalla (D113).
            self.glass.stop(self.hwnd, &mut self.gfx);
            self.leave_rest(RestExit::Fullscreen);
            pinfo!("fullscreen: notch hidden");
            self.fullscreen_rechecks = 0;
            self.arm_fullscreen_recheck();
        } else {
            // Recién mudado aún está en la otra: lo enseña el frame que lo lleva.
            if !self.follow.unseen {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                self.gfx.set_shown(true);
                self.shown = true;
                self.raise();
            }
            pinfo!("fullscreen: notch shown");
            self.release_pomodoro();
            self.show_next_alert();
            self.schedule_rest();
        }
        self.request_frame();
    }

    /// Escucha el portapapeles solo con la página Portapapeles encendida
    /// (D142): Windows avisa cuando alguien copia, sin hilo ni sondeo.
    fn sync_clip_listener(&mut self) {
        let want = needs(&self.st.settings).clipboard;
        if want != self.clip_listening && services::clipboard::listen(self.helper, want) {
            self.clip_listening = want;
            pinfo!("clipboard: listener {}", if want { "on" } else { "off" });
        }
    }

    /// Vigila Descargas solo si sus archivos van al Estante.
    fn sync_downloads(&mut self) {
        let want = shelf_takes_downloads(&self.st.settings);
        if want == self.downloads.is_some() {
            return;
        }
        self.downloads = match crate::paths::downloads_dir() {
            Some(dir) if want => services::downloads::start(dir, self.sink.clone()),
            _ => None,
        };
        pinfo!("downloads: {}", if self.downloads.is_some() { "watched" } else { "not watched" });
    }

    fn sync_file_drag(&mut self) {
        let want = self.st.settings.shelf_hint && self.st.settings.pages.shelf && !self.simulate;
        if want == self.file_drags.is_some() {
            return;
        }
        self.file_drags = if want {
            match services::file_drag::FileDragWatch::start(self.sink.clone()) {
                Ok(w) => Some(w),
                Err(e) => {
                    pwarn!("shelf: dragging is not noticed ({e})");
                    None
                }
            }
        } else {
            self.carry_over();
            None
        };
    }

    /// Terminaron estas descargas: al Estante las que quepan, y se dice.
    fn add_downloads(&mut self, mut paths: Vec<String>) {
        use notchi_core::shelf::{path_name, DropVerdict};
        // Pudo apagarse con el aviso en camino.
        let Some(first) = paths.first().filter(|_| shelf_takes_downloads(&self.st.settings)) else {
            return;
        };
        let name = path_name(first);
        let kept = match self.st.store.shelf.verdict(&paths) {
            DropVerdict::Room(n) => {
                paths.truncate(n);
                true
            }
            DropVerdict::Keep(_) => true,
            DropVerdict::Full | DropVerdict::Nothing => false,
        };
        if kept {
            let n = self.st.store.shelf.add_downloads(&paths, clock::local_now());
            pinfo!("shelf: added {n} downloaded");
            self.refresh_shelf();
            self.store_changed();
            if self.shelf_visible {
                self.island.gulp();
            }
        }
        // Los que caben: de los demás no se dice que estén.
        let more = paths.len().saturating_sub(1);
        self.tell_download(PeekKind::Download { name, more, kept });
        self.request_frame();
    }

    fn tell_download(&mut self, news: PeekKind) {
        // Con el notch ocupado espera; con el Estante a la vista ya se ha visto.
        if !self.shows_system(news.clone()) && !self.shelf_visible && !self.st.settings.hushes(Caller::Pc) {
            let before = self.late_download.take().map(|(k, _)| k);
            self.late_download = Some((with_before(news, before), clock::mono()));
        }
    }

    /// Acabó el zip que se pidió: al Estante si cabe, y se dice.
    fn zipped(&mut self, path: Option<String>) {
        use pages::shelf::ZipEnd;
        let mut end = ZipEnd::Failed;
        let mut name = String::new();
        if let Some(path) = path {
            name = notchi_core::shelf::path_name(&path);
            let paths = [path];
            end = match self.st.store.shelf.verdict(&paths) {
                notchi_core::shelf::DropVerdict::Keep(_) => ZipEnd::Ready,
                // Sigue en su carpeta.
                _ => ZipEnd::Full,
            };
            if end == ZipEnd::Ready {
                self.st.store.shelf.add(&paths, clock::local_now());
                self.refresh_shelf();
                self.store_changed();
                if self.shelf_visible {
                    self.island.gulp();
                }
            }
        }
        self.offer_system(PeekKind::Zip { name, end });
        // Con el notch abierto no hay aviso: lo dice la página.
        let told = matches!(self.peek, Some(PeekKind::Zip { .. }));
        self.st.ui.shelf.zip_done((!told).then_some(end));
        self.request_frame();
    }

    /// Alguien copió algo: al historial, salvo lo privado (D142). El log no
    /// dice el texto.
    fn on_clipboard_update(&mut self) {
        self.copies += 1;
        if !self.clip_listening {
            return;
        }
        match services::clipboard::read_for_history(self.helper) {
            services::clipboard::HistoryRead::Text(t) => {
                if self.st.clips.add(&t, clock::wall() as i64).is_some() {
                    pdebug!("clipboard: added");
                    if self.expanded && self.st.page == PageKind::Clipboard {
                        self.request_frame();
                    }
                }
            }
            services::clipboard::HistoryRead::Image if self.st.settings.clip_images => {
                let snip = services::clipboard::owner().is_some_and(services::fullscreen::is_new_snip);
                pdebug!("clipboard: an image{}", if snip { " (a snip)" } else { "" });
                // El aviso sale ya: mientras la imagen se guarda, la mascota apunta.
                if snip {
                    self.offer_snip(None);
                }
                clip_images::grab(self.sink.clone())
            }
            services::clipboard::HistoryRead::Image => {}
            services::clipboard::HistoryRead::Private => pdebug!("clipboard: skipped (private)"),
            services::clipboard::HistoryRead::Nothing => {}
        }
    }

    /// El trabajador guardó una imagen copiada. Las que salen de la lista por
    /// llenarse, y una que ya estaba, se van con su archivo.
    fn add_clip_image(&mut self, w: u32, h: u32, hash: u64, name: &str) {
        if !(self.clip_listening || self.simulate) || !self.st.settings.clip_images {
            return clip_images::delete(vec![name.to_string()]);
        }
        let own = self.own_copy.take();
        let clips = &mut self.st.clips;
        // Copiada desde la página: ya está, y se queda en su sitio.
        if own.and_then(|id| clips.image(id)).is_some_and(|c| c.hash == hash) {
            return clip_images::delete(vec![name.to_string()]);
        }
        let mut gone: Vec<String> = clips.images.iter().map(|c| c.name.clone()).chain([name.to_string()]).collect();
        let id = clips.add_image(w, h, hash, name, clock::wall() as i64);
        self.last_image = Some((id, clock::mono()));
        gone.retain(|n| !clips.images.iter().any(|c| c.name == *n));
        clip_images::delete(gone);
        pdebug!("clipboard: image added");
        if self.peek == Some(PeekKind::Snip) && self.st.snip.clip.is_none() {
            self.picture_of_snip(id);
        }
        self.photo_is(id);
        if self.expanded && self.st.page == PageKind::Clipboard {
            self.request_frame();
        }
    }

    /// Un recorte de pantalla: sale su aviso, y la mascota le hace la foto.
    /// También con "No molestar", como lo demás que contesta a quien lo usa.
    fn offer_snip(&mut self, clip: Option<u64>) -> bool {
        // Hay programas que copian el mismo recorte dos veces seguidas.
        const SAME_S: f64 = 2.0;
        if self.tour_takes_snip(clip) {
            return true;
        }
        if self.peek == Some(PeekKind::Snip) && clock::mono() - self.st.snip.at < SAME_S {
            return true;
        }
        let s = &self.st.settings;
        let on = system_peek_allowed(&PeekKind::Snip, s);
        if !on || arrive(self.covered(), self.showing(), Incoming::System) != Verdict::Show {
            return false;
        }
        pinfo!("peek: {}", system_log_name(&PeekKind::Snip));
        self.dismiss_peek();
        self.st.snip = crate::snip_peek::Snip::new(clock::mono());
        self.show_peek(PeekKind::Snip, false);
        if let Some(id) = clip {
            self.picture_of_snip(id);
        }
        true
    }

    /// La imagen del recorte ya está guardada: falta su miniatura.
    fn picture_of_snip(&mut self, id: u64) {
        self.st.snip.clip = Some(id);
        self.clip_cmd(ClipCmd::WantThumbs(self.clip_names(&[id])));
        self.request_frame();
    }

    /// Los botones del aviso de un recorte.
    fn snip_cmd(&mut self, c: SnipCmd) {
        use crate::snip_peek::Kept;
        let Some(name) = self.st.snip.clip.and_then(|id| self.clip_names(&[id]).pop()) else {
            return;
        };
        match c {
            SnipCmd::Edit if self.simulate => pinfo!("snip: edit"),
            SnipCmd::Edit => {
                services::note_open::edit_image(clip_images::path_of(&name));
                self.end_peek();
            }
            SnipCmd::Save | SnipCmd::Shelve => {
                let shelf = c == SnipCmd::Shelve;
                let kept = if shelf {
                    &mut self.st.snip.shelved
                } else {
                    &mut self.st.snip.saved
                };
                *kept = Kept::Waiting;
                self.st.snip.read_last = false;
                clip_images::keep(name, shelf, self.sink.clone());
            }
            SnipCmd::Read => {
                if let Some(id) = self.st.snip.clip {
                    self.st.snip.read = Some(Reading::Busy);
                    self.st.snip.read_last = true;
                    self.read_after = self.copies;
                    clip_images::read_text(id, name, self.sink.clone());
                }
            }
        }
        self.request_frame();
    }

    /// Lo que se leyó en una imagen: al portapapeles, y a decirlo donde se
    /// pidió. El log solo dice cómo fue.
    fn image_read(&mut self, id: u64, got: services::ocr::Got) {
        use services::ocr::Got;
        // Tarda lo suyo: si ya nadie lo espera, o entretanto se copió otra
        // cosa, lo que hay en el portapapeles se queda.
        let snip = &self.st.snip;
        let waited = (snip.clip == Some(id) && snip.read == Some(Reading::Busy)) || self.st.ui.clipboard.is_reading(id);
        let wanted = waited && self.read_after == self.copies;
        if waited && !wanted && matches!(got, Got::Text(_)) {
            // Quien copió otra cosa ya no lo quiere: no es un fallo que contar.
            pinfo!("clipboard: the text of an image: something else was copied meanwhile");
            if self.st.snip.clip == Some(id) {
                self.st.snip.read = None;
            }
            self.st.ui.clipboard.read_dropped(id);
            self.request_frame();
            return;
        }
        let state = match got {
            Got::Text(text) if wanted && self.copy_text(&text) => Reading::Done,
            Got::Text(_) | Got::Failed => Reading::Failed,
            Got::Nothing => Reading::Nothing,
            Got::NoEngine => Reading::NoEngine,
        };
        pinfo!("clipboard: the text of an image: {state:?}");
        let snip = &mut self.st.snip;
        if snip.clip == Some(id) && snip.read == Some(Reading::Busy) {
            snip.read = Some(state);
        }
        self.st.ui.clipboard.read_done(id, state, clock::mono());
        self.request_frame();
    }

    /// Copia un texto; vuelve por WM_CLIPBOARDUPDATE y sube arriba en el
    /// historial. Una copia de prueba no toca el portapapeles del usuario: solo
    /// lo apunta.
    fn copy_text(&mut self, text: &str) -> bool {
        if self.simulate {
            return self.st.clips.add(text, clock::wall() as i64).is_some();
        }
        services::clipboard::set_text(self.hwnd, text)
    }

    /// Un recorte quedó en Capturas; al Estante va ese archivo, que se queda.
    fn snip_kept(&mut self, path: Option<String>, shelf: bool) {
        use crate::snip_peek::Kept;
        let mut done = if path.is_some() { Kept::Done } else { Kept::Failed };
        match path {
            Some(path) if shelf => {
                let paths = [path];
                self.st.store.shelf.add(&paths, clock::local_now());
                if !self.st.store.shelf.items.iter().any(|i| i.path == paths[0]) {
                    done = Kept::Failed;
                }
                self.refresh_shelf();
                self.store_changed();
                self.st.snip.shelved = done;
            }
            None if shelf => self.st.snip.shelved = done,
            _ => self.st.snip.saved = done,
        }
        self.request_frame();
    }

    /// Si el aviso del programa que recorta sobra: el recorte ya se vio en el
    /// notch, o sale ahora porque no se supo antes que lo era.
    fn snip_told(&mut self, n: &notchi_core::panels::Note) -> bool {
        /// Lo que tarda ese aviso en llegar, como mucho.
        const NOTE_AFTER_S: f64 = 15.0;
        if !services::fullscreen::is_snipper_app(&n.app_id) {
            return false;
        }
        let now = clock::mono();
        let soon = |at: f64| now - at < NOTE_AFTER_S;
        let shown = self.st.snip.at;
        if shown > 0.0 && soon(shown) {
            return true;
        }
        match self.last_image {
            Some((id, at)) if soon(at) => self.offer_snip(Some(id)),
            _ => false,
        }
    }

    fn clip_names(&self, ids: &[u64]) -> Vec<String> {
        ids.iter()
            .filter_map(|id| self.st.clips.image(*id))
            .map(|c| c.name.clone())
            .collect()
    }

    fn clip_cmd(&mut self, c: ClipCmd) {
        let clips = &mut self.st.clips;
        match c {
            ClipCmd::CopyImages(_) if self.simulate => pinfo!("clipboard: images copied (simulated)"),
            ClipCmd::CopyImages(ids) => {
                // La copia es del notch; vuelve por WM_CLIPBOARDUPDATE.
                clip_images::copy(self.clip_names(&ids), SendHwnd::new(self.hwnd));
                self.own_copy = match ids[..] {
                    [id] => Some(id),
                    _ => None,
                };
            }
            ClipCmd::OpenImage(id) => {
                if let Some(c) = clips.image(id) {
                    shell::open(&clip_images::path_of(&c.name).to_string_lossy());
                }
                return;
            }
            ClipCmd::ReadImage(id) => {
                if let Some(c) = clips.image(id) {
                    clip_images::read_text(id, c.name.clone(), self.sink.clone());
                    self.st.ui.clipboard.read_started(id);
                    self.read_after = self.copies;
                }
            }
            ClipCmd::PinImage(id, on) => {
                if !clips.set_image_pinned(id, on) {
                    pinfo!("clipboard: pin refused (full)");
                }
            }
            ClipCmd::RemoveImages(ids) => {
                clip_images::delete(self.clip_names(&ids));
                self.st.clips.remove_images(&ids);
            }
            ClipCmd::ClearImages => {
                clip_images::delete(clips.images.iter().filter(|c| !c.pinned).map(|c| c.name.clone()).collect());
                clips.clear_images();
                pinfo!("clipboard: images cleared");
            }
            ClipCmd::WantThumbs(names) => {
                let px = (pages::clipboard::PIC_MAX * self.gfx.scale()).ceil() as u32;
                for n in names {
                    let path = clip_images::path_of(&n).to_string_lossy().into_owned();
                    if let std::collections::hash_map::Entry::Vacant(e) = self.st.shelf_thumbs.entry(path) {
                        e.insert(None);
                        clip_images::request_thumb(n, px, self.sink.clone());
                    }
                }
                return;
            }
            ClipCmd::DragImages(ids) => {
                if !self.pending_deferred.iter().any(|d| matches!(d, Deferred::DragClips(_))) {
                    self.pending_deferred.push(Deferred::DragClips(ids));
                }
                return;
            }
            ClipCmd::Copy(id) => {
                if let Some(text) = clips.get(id).map(|c| c.text.clone()) {
                    self.copy_text(&text);
                    pinfo!("clipboard: copied again");
                }
            }
            ClipCmd::Pin(id, on) => {
                if !clips.set_pinned(id, on) {
                    pinfo!("clipboard: pin refused (full)");
                }
            }
            ClipCmd::Remove(id) => clips.remove(id),
            ClipCmd::Clear => {
                clips.clear_unpinned();
                pinfo!("clipboard: cleared");
            }
        }
        self.request_frame();
    }

    /// Con "Guardar el historial", lo escribe en `clipboard.json` (al salir,
    /// al encenderlo y al cerrar la sesión de Windows; nunca por copia).
    fn save_clips(&mut self) {
        if !self.st.settings.keep_clipboard {
            return;
        }
        match serde_json::to_vec(&self.st.clips) {
            Ok(bytes) => self.saver.save(paths::clipboard_path(), bytes),
            Err(e) => pwarn!("clipboard: saving the history failed ({e})"),
        }
    }

    /// Un paso de los ajustes en un archivo. Cargar guarda antes una copia de
    /// los de ahora; sin ella no cambia nada.
    fn settings_file(&mut self, news: services::settings_file::News) {
        use services::settings_file::{keep, set_step, News, Step};
        match news {
            News::Step => {}
            // Los de una versión más nueva no se pisan: lo cargado se perdería al salir.
            News::Read(_) if !self.settings_writable => {
                pwarn!("settings file: this session does not write settings.json, so nothing is loaded");
                set_step(Step::NoCopy);
            }
            News::Read(incoming) => match serde_json::to_vec_pretty(&self.st.settings) {
                Ok(now) => keep(now, incoming),
                Err(e) => {
                    pwarn!("settings file: no copy of the present ones ({e})");
                    set_step(Step::NoCopy);
                }
            },
            News::Kept(incoming) => {
                self.apply_settings(incoming.onto(&self.st.settings));
                set_step(Step::Loaded);
            }
        }
        self.refresh_settings_window();
    }

    /// Abre la ventana de ajustes, o la trae al frente si ya está (D106).
    fn open_settings(&mut self) {
        self.show_settings();
        self.tour_in_settings();
        // Abiertos con un atajo, sin nadie en el notch: no se queda abierto (ni
        // la penumbra de la visita) encima de ellos.
        self.let_go();
    }

    fn show_settings(&mut self) {
        if let Some(w) = &self.settings_win {
            w.bring_to_front();
            return;
        }
        match crate::settings_window::SettingsWindow::open(&self.monitor, self.simulate, self.skin.clone()) {
            Ok(w) => {
                pinfo!("settings: open");
                self.settings_win = Some(w);
                services::settings_file::forget();
                // Por si se instaló otro ayudante de IA desde el arranque.
                crate::agent_link::report(self.sink.clone(), None);
            }
            Err(e) => pwarn!("settings: window not created ({e})"),
        }
    }

    /// Los mensajes de la ventana de ajustes. La pinta con los ajustes de
    /// ahora y aplica lo que cambie; al cerrarla la suelta entera.
    fn handle_settings(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let glass_off = self.glass_off();
        let win = self.settings_win.as_mut()?;
        if msg == WM_PAINT {
            let settings = shown_settings(&self.st.settings, self.st.autostart);
            win.set_devices(self.st.devices.all());
            win.set_taken(self.hotkeys.taken());
            win.set_glass_off(glass_off);
            let new = win.paint(&settings, clock::mono());
            // Un deslizador del cristal que se arrastra: el notch lo enseña
            // sin guardarlo; al soltarlo, `apply_settings` lo aplica (D133).
            let shown = win.take_preview();
            let preview = shown.as_ref().and_then(|s| s.glass_prefs(s.style).copied());
            let solid = shown.as_ref().and_then(|s| s.solid_prefs(s.style).copied());
            let offset = shown.as_ref().map(|s| s.notch_offset);
            let recording = win.recording();
            let repos = win.repositioning();
            if let Some(new) = new {
                self.apply_settings(new);
            }
            self.sync_hotkeys(recording);
            self.set_repositioning(repos);
            if preview != self.glass_preview || solid != self.solid_preview || offset != self.offset_preview {
                self.glass_preview = preview;
                self.solid_preview = solid;
                self.offset_preview = offset;
                self.layout_surface();
                self.request_frame();
            }
            return Some(LRESULT(0));
        }
        let (res, close) = win.handle(msg, wp, lp);
        let recording = win.recording() && !close;
        let repos = win.repositioning() && !close;
        self.sync_hotkeys(recording);
        self.set_repositioning(repos);
        if close {
            self.settings_win = None;
            pinfo!("settings: closed");
            if self.glass_preview.take().is_some() | self.solid_preview.take().is_some() | self.offset_preview.take().is_some() {
                self.layout_surface();
                self.request_frame();
            }
            return Some(LRESULT(0));
        }
        res
    }

    /// Aplica unos ajustes nuevos al momento (spec de ajustes, 5.4; D105):
    /// acota, compara con los de ahora, cambia lo que haga falta y guarda.
    /// Vuelve a decidir el idioma con los ajustes de ahora; si cambió (con
    /// "Sistema", porque cambió el de Rusty Files o el de Windows), rehace lo
    /// calculado y pide un frame (D147, D149).
    fn reapply_language(&mut self) {
        let before = notchi_core::i18n::lang();
        let now = crate::language::apply(self.st.settings.language_chosen, self.st.settings.language);
        if now != before {
            self.st.store_rev += 1;
            self.request_frame();
        }
    }

    /// Los atajos de los ajustes, o ninguno mientras se elige uno.
    fn sync_hotkeys(&mut self, recording: bool) {
        let before = self.hotkeys.taken().to_vec();
        self.hotkeys.set(&self.st.settings.shortcuts, recording);
        if before != self.hotkeys.taken() {
            self.refresh_settings_window();
        }
    }

    fn apply_settings(&mut self, new: Settings) {
        let new = new.sanitized();
        // Lo que se arrastraba ya es de verdad (o se soltó): sin vista previa.
        self.glass_preview = None;
        self.solid_preview = None;
        self.offset_preview = None;
        let old = std::mem::replace(&mut self.st.settings, new.clone());
        if old == new {
            return;
        }
        for field in changed_fields(&old, &new) {
            pinfo!("settings: {field} changed");
        }
        // Otro idioma: los textos ya calculados (las vistas de las tareas) se
        // rehacen; el resto se pinta con el nuevo en el frame siguiente (D147).
        if (old.language_chosen, old.language) != (new.language_chosen, new.language) {
            self.reapply_language();
        }
        if !new.mascot {
            self.st.visits.clear();
            self.st.crowd.clear();
        } else {
            // Viene a saludar: se ve lo que se acaba de elegir.
            let face = |s: &Settings, h| {
                let look = s.mascot_look(h);
                (look.kind, look.tint)
            };
            let own = |w: &Who| new.own_mascot(*w).is_some() && face(&old, Some(*w)) != face(&new, Some(*w));
            let tools = new.custom_helpers.iter().map(|c| c.who());
            let mut all = Helper::ALL.into_iter().map(Who::Built).chain(tools);
            let hello = (old.mascot_mood, face(&old, None)) != (new.mascot_mood, face(&new, None));
            if let Some(m) = new.antics().sample(&old.antics()).filter(|_| !hello) {
                // Hace lo que se acaba de encender.
                self.offer_visit(m);
            } else if hello {
                self.offer_visit(Moment::Petted);
            } else if let Some(w) = all.find(own) {
                self.offer_visit_of(Caller::Mascot, Some(w.into()), Moment::Petted);
            }
        }
        // La herramienta que se apagó o se quitó deja de verse.
        if old.custom_helpers != new.custom_helpers {
            for c in old.custom_helpers.iter().filter(|c| new.custom(c.who()).is_none_or(|n| !n.on)) {
                self.st.agents.forget(c.who());
                self.st.seats.forget(c.who());
            }
            self.play_along();
        }
        if (old.follow_rusty_skin, old.follow_rusty_alone) != (new.follow_rusty_skin, new.follow_rusty_alone) {
            self.refresh_skin();
        }
        if (old.agents.show, old.agents.several, old.agent_sessions.figures, old.mascot)
            != (new.agents.show, new.agents.several, new.agent_sessions.figures, new.mascot)
        {
            // De nuevo, según lo que se acaba de elegir.
            self.st.visits.release(clock::mono());
            self.play_along();
            self.arm_visit();
        }
        let e = settings_effects(&old, &new, self.st.page);
        if old.devices.enabled && !new.devices.enabled {
            self.st.forget_devices();
        }
        // Sin nadie que mire, lo que se sabía de quién está ya no vale.
        if !new.devices.enabled && (old.devices.enabled || old.notices.gear != new.notices.gear) {
            self.gear = Default::default();
        }
        if !old.devices.enabled && new.devices.enabled {
            self.gear_quiet_until = clock::mono() + GEAR_SETTLE_S;
        }
        // Lo que se ve y se acaba de apagar se quita.
        if self.hud.as_ref().is_some_and(|h| !hud_allowed(h, &new)) {
            self.dismiss_hud();
        }
        if self.peek.as_ref().is_some_and(|k| !system_peek_allowed(k, &new)) {
            self.dismiss_peek();
        }
        if let Some(p) = e.page_moves_to {
            self.set_page(p);
        }
        if e.pomodoro_stop {
            self.st.pomodoro = notchi_core::pomodoro::Pomodoro::new(new.pomodoro.clone());
            self.st.clocks = Default::default();
            self.timer_pending = false;
        } else {
            self.st.pomodoro.cfg = new.pomodoro.clone();
        }
        if !new.pages.water || !new.water.reminders {
            self.water_queue.clear();
        }
        if old.appointment_notice != new.appointment_notice {
            services::calendars::set_notice(new.appointment_notice > 0);
            if new.appointment_notice == 0 {
                self.upcoming.clear();
                self.appointment_again = None;
            }
        }
        if e.task_alerts_off {
            self.task_alerts = TaskAlerts::default();
        }
        // Sin el servicio de medios nadie dirá que la música paró: se olvida
        // la sesión (si no, "sonando" impediría el reposo para siempre).
        if e.media_off {
            state::apply_media(&mut self.st, None);
            self.st.players = Default::default();
        }
        // Sin canción, o con otros ayudantes, el sitio que dejan cambia.
        self.helpers_make_room();
        self.set_pace();
        self.watch_row();
        self.tell_sides();
        self.sync_win_key();
        if !self.st.row_shown() {
            // El calendario se abre también desde la fecha: ese se queda.
            let with_row = |k: Option<notchi_core::panels::Kind>| k.is_some_and(|k| k != notchi_core::panels::Kind::Calendar);
            if with_row(self.st.panel) {
                self.close_panel();
            }
            self.left = self.left.filter(|k| !with_row(*k));
        }
        if !self.rest_env {
            self.rest_after = new.mascot_after_s as f64;
        }
        services::keys::set_aside_keys(new.aside.keys());
        // Sin nada con que soltarlo, no se queda fijado.
        if self.aside.locked() && new.aside.lock_button() == 0 && new.shortcuts.get(Action::Aside).is_none() {
            self.toggle_aside_lock();
        }

        self.sync_windows(Some(&old));
        if let Some(s) = self.services.as_mut() {
            s.reconcile(&needs(&new), &self.sink);
        }
        self.sync_mic();
        self.sync_clip_listener();
        self.sync_downloads();
        self.sync_file_drag();
        if old.keep_clipboard != new.keep_clipboard {
            if new.keep_clipboard {
                self.save_clips();
            } else {
                match std::fs::remove_file(paths::clipboard_path()) {
                    Ok(()) => pinfo!("clipboard: saved history removed"),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => pwarn!("clipboard: removing the saved history failed ({e})"),
                }
            }
        }
        if new.lyrics_mode && (!old.lyrics_mode || !old.lyrics_online) {
            self.request_lyrics();
        }
        if old.hide_fullscreen != new.hide_fullscreen {
            if new.hide_fullscreen {
                match services::fullscreen::FullscreenWatcher::start(self.helper, self.sink.clone()) {
                    Ok(w) => self.fullscreen_watch = Some(w),
                    Err(e) => pwarn!("fullscreen: service not started ({e})"),
                }
            } else {
                if let Some(w) = self.fullscreen_watch.take() {
                    w.stop();
                }
                if self.fullscreen {
                    self.set_fullscreen(false);
                }
            }
        }
        if old.hide_in_capture != new.hide_in_capture {
            window::hide_in_capture(self.hwnd, new.hide_in_capture);
        }
        if old.style != new.style && !self.glass_wanted() {
            // Fuera del cristal se para al momento: sin copia de la pantalla y
            // el notch otra vez en las capturas. Al entrar, arranca en el
            // frame siguiente (D113).
            self.glass.stop(self.hwnd, &mut self.gfx);
        }
        // La barra a lo ancho también decide si se sigue al usuario.
        if e.monitor_changed || notchi_core::follow::follows(&old) != notchi_core::follow::follows(&new) {
            self.refresh_monitor();
        }
        if e.scale_changed {
            self.set_dpi(self.monitor.dpi);
        } else if (old.notch_offset - new.notch_offset).abs() > 1e-4 {
            self.layout_surface();
            self.sync_bar();
        }
        if old.alert_sound != new.alert_sound {
            // Se oye lo que se acaba de elegir.
            services::sound::play(Chime::FocusDone, new.alert_sound);
        }
        if old.autostart != new.autostart {
            self.st.cmd(Command::SetAutostart(new.autostart));
        }
        if old.update_check != new.update_check {
            self.schedule_update();
        }
        for h in notchi_core::agent_hooks::Helper::ALL {
            let on = new.agent_links.get(h);
            if old.agent_links.get(h) != on {
                self.st.cmd(Command::SetAgentLink(h, on));
            }
        }
        if old.dnd != new.dnd || (new.dnd && old.dnd_holds != new.dnd_holds) {
            self.dnd_changed();
        }
        self.check_rest();
        self.st.cmd(Command::SaveSettings);
        self.request_frame();
        self.refresh_settings_window();
    }

    /// Si hay que preguntar por versiones nuevas: con su ajuste, y nunca como
    /// complemento de Rusty Files, que lo actualiza él.
    fn update_wanted(&self) -> bool {
        self.st.settings.update_check && !crate::addon::layout().is_addon()
    }

    /// Un solo temporizador para la próxima pregunta, o ninguno. Cuándo toca
    /// se lee del disco en otro hilo y llega como `UpdateDue`.
    fn schedule_update(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_UPDATE);
        }
        // Una copia de prueba no pregunta a nadie.
        if self.update_wanted() && !self.simulate {
            services::update::plan();
        }
    }

    fn arm_update(&mut self, seconds: u64) {
        unsafe {
            SetTimer(self.hwnd, TIMER_UPDATE, (seconds * 1000) as u32, None);
        }
    }

    /// La ventana de ajustes, si está abierta, vuelve a pintarse con lo de
    /// ahora (un cambio desde la bandeja, la clave Run leída).
    fn refresh_settings_window(&self) {
        if let Some(w) = &self.settings_win {
            w.invalidate();
        }
    }

    /// Lo que impide entrar en reposo ahora (D101).
    fn rest_blockers(&self) -> RestBlockers {
        RestBlockers {
            mascot_on: self.st.settings.mascot,
            minimal: self.st.settings.minimal,
            // El micrófono tachado no se tapa con una siesta: en una llamada se
            // está un buen rato sin tocar nada.
            busy: self.expanded
                || self.peek.is_some()
                || self.hud.is_some()
                || self.st.drop_zone.is_some()
                || self.st.closed_mic_dot() == Some(Dot::Muted),
            music_playing: self.st.media.as_ref().is_some_and(|m| m.is_playing()),
            fullscreen: self.fullscreen,
            dnd: self.st.settings.hushes(Caller::Mascot),
        }
    }

    /// La canción del notch cerrado sigue "sonando" un rato después de una
    /// pausa o de un cambio de tema, para que el notch no parpadee. Arma el
    /// aviso para cuando se acabe.
    fn note_song_play(&mut self, was_playing: bool) {
        let playing = self.st.media.as_ref().is_some_and(|m| m.is_playing());
        if !playing && !was_playing {
            return;
        }
        let now = clock::mono();
        self.st.closed_play_until = now + activities::CLOSED_PLAY_HOLD_S;
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_SONG_HOLD);
            if !playing {
                SetTimer(
                    self.hwnd,
                    TIMER_SONG_HOLD,
                    (activities::CLOSED_PLAY_HOLD_S * 1000.0).ceil() as u32,
                    None,
                );
            }
        }
    }

    /// Empieza o se acaba la canción a la que los ayudantes dejan sitio: los
    /// que se quedaban se van, o vuelven.
    fn helpers_make_room(&mut self) {
        let aside = activities::helpers_aside(&self.st);
        if std::mem::replace(&mut self.helpers_aside, aside) != aside {
            self.st.visits.release(clock::mono());
            self.play_along();
            self.arm_visit();
        }
    }

    /// Pone `TIMER_REST` a lo que falta para los 90 s sin entrada, o lo
    /// quita si no se puede entrar en reposo. Un solo temporizador: mientras
    /// el usuario usa el PC despierta como mucho una vez cada 90 s (D101).
    fn schedule_rest(&mut self) {
        if self.st.mascot.is_some() {
            return;
        }
        unsafe {
            if can_rest(&self.rest_blockers()) {
                let wait = rest_wait(idle_seconds(), self.rest_after);
                SetTimer(self.hwnd, TIMER_REST, ((wait * 1000.0).ceil() as u32).max(50), None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_REST);
            }
        }
    }

    /// Entra en reposo: la mascota y Raw Input para enterarse del primer
    /// movimiento o tecla (D101).
    fn enter_rest(&mut self) {
        // Sin Raw Input no se sabría cuándo vuelve el usuario: sin reposo.
        self.follow.resting = true;
        if !self.listen_input() {
            self.stop_rest_input();
            return;
        }
        let now = clock::mono();
        let seed = (clock::wall() * 1000.0) as u64 as u32;
        let sleep_after = notchi_core::mascot::sleep_after_at(self.sleep_after, clock::local_now().hour);
        let late = notchi_core::mascot::late_at(clock::local_now().hour);
        self.st.mascot = Some(Mascot::new(now, seed, sleep_after).late(late));
        self.asleep_logged = false;
        pinfo!("rest: on");
        self.arm_mascot();
        self.request_frame();
    }

    /// Sale del reposo. Con `Input` saluda (la mascota se quita al acabar);
    /// con lo demás se quita ya, sin saludo (D101).
    fn leave_rest(&mut self, why: RestExit) {
        let Some(m) = self.st.mascot.as_mut() else { return };
        let now = clock::mono();
        if why == RestExit::Input && !m.greeting_done(now) {
            if !m.greeting() {
                m.greet(now);
                if self.st.settings.antics().does(notchi_core::antics::Bit::Stays) {
                    m.stay();
                }
                self.stop_rest_input();
                pinfo!("rest: off (input)");
            }
            self.arm_mascot();
        } else {
            if !m.greeting() {
                self.stop_rest_input();
                pinfo!("rest: off ({})", why.label());
            }
            self.st.mascot = None;
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_MASCOT);
            }
        }
        self.request_frame();
    }

    /// Sale del reposo si algo lo pide: música, el notch abierto, la
    /// pantalla completa o la bandeja (D101).
    fn check_rest(&mut self) {
        let s = &self.st.settings;
        let setting_off = !s.mascot || s.minimal || s.hushes(Caller::Mascot);
        let playing = self.st.media.as_ref().is_some_and(|m| m.is_playing());
        match rest_exit_for(playing, self.expanded, self.fullscreen, setting_off) {
            Some(why) => self.leave_rest(why),
            None => self.schedule_rest(),
        }
    }

    /// La mascota se ve en el notch cerrado: una visita, las de los ayudantes o
    /// el saludo.
    fn mascot_out(&self) -> bool {
        self.mode == Mode::Rest
            && (self.st.visits.showing().is_some() || !self.st.crowd.is_empty() || self.st.mascot.as_ref().is_some_and(|m| m.greeting()))
    }

    /// Si en `p` hay una mascota que se deja acariciar: una visita, o el
    /// saludo. Si no se deja, un clic abre el notch, como siempre. En el borde
    /// de la pantalla, tampoco.
    fn pettable_at(&self, p: Point) -> bool {
        p.y >= EDGE_DP && self.st.settings.antics().petted && self.mascot_x(p).is_some()
    }

    /// Dónde cae `p` desde el centro de las mascotas; `None` si ahí no hay. En
    /// reposo son todo el notch; con una canción, solo su parte de la derecha.
    fn mascot_x(&self, p: Point) -> Option<f32> {
        if self.mode == Mode::Closed && !self.aside.away() {
            return activities::closed_helper_x(&self.st, self.island.body_rect_at(self.cx), p.x);
        }
        self.mascot_out().then_some(p.x - self.cx)
    }

    /// Un clic en `p` es para la mascota: una caricia, o ir a la sesión para la
    /// que trabaja. El notch no se abre debajo mientras tanto.
    fn on_mascot(&self, p: Point) -> bool {
        self.pettable_at(p) || self.worker_at(p).is_some()
    }

    /// El notch está cerrado y sin nada que enseñar.
    fn free_for_visit(&self) -> bool {
        !self.covered() && self.peek.is_none() && self.hud.is_none() && self.st.drop_zone.is_none()
    }

    /// Tras dormir mucho rato, la mascota se despereza: cuando ya se la ve.
    fn stretch_awake(&mut self) {
        if !self.locked && std::mem::take(&mut self.long_sleep) {
            self.offer_visit(Moment::WakeUp);
        }
    }

    /// Pasó algo que puede traer a la mascota.
    fn offer_visit(&mut self, m: Moment) {
        self.offer_visit_of(Caller::Mascot, None, m);
    }

    /// Lo mismo, con la mascota de un ayudante si la trae él.
    fn offer_visit_of(&mut self, from: Caller, who: Option<Guise>, m: Moment) {
        if !self.st.settings.mascot || self.st.settings.hushes(from) {
            return;
        }
        let free = self.free_for_visit();
        self.visits_by(who);
        let (does, now) = (self.st.settings.antics(), clock::mono());
        if self.st.visits.admit(m, does, free, now) {
            pinfo!("mascot: {m:?}");
            self.act_out(who, m, now);
        }
    }

    /// La mascota de `who` hace `m`; si hay varias trabajando, entre ellas.
    fn act_out(&mut self, who: Option<Guise>, m: Moment, now: f64) {
        if self.st.crowd.is_empty() {
            self.st.visits.act_out(m, now);
        } else {
            self.st.crowd.react(who, m, now);
        }
        self.arm_visit();
    }

    /// El notch acaba de quedar libre: sale la visita que esperaba.
    fn waiting_visit(&mut self) {
        self.st.visits.here = self.st.mascot.is_some();
        let now = clock::mono();
        if self.free_for_visit() {
            if let Some((m, who)) = self.st.visits.take_waiting(now) {
                self.visits_by(who);
                self.act_out(who, m, now);
            }
        }
        self.play_along();
    }

    /// `TIMER_VISIT` al final de la visita; si ya terminó, vuelve el cerrado,
    /// y el puntero que esperaba encima lo abre.
    fn arm_visit(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_VISIT);
        }
        let now = clock::mono();
        if self.st.visits.tick(now) | self.st.crowd.tick(now) {
            if self.hovering && !self.expanded && self.peek.is_none() && self.st.crowd.is_empty() {
                self.hover.pointer_inside(now);
                self.sync_hover_timer();
            }
            self.schedule_rest();
            self.play_along();
        }
        let visit = self.st.visits.showing().filter(|v| !v.stays()).map(|v| v.until());
        if let Some(until) = visit.into_iter().chain(self.st.crowd.next_change()).min_by(f64::total_cmp) {
            unsafe {
                SetTimer(self.hwnd, TIMER_VISIT, (((until - now) * 1000.0).ceil() as u32).max(1), None);
            }
        }
        self.request_frame();
    }

    /// Hacia dónde queda el puntero desde la cara, de -1 a 1.
    fn pointer_look(&self) -> (f32, f32) {
        self.cursor_dip().map_or((0.0, 0.0), |p| {
            (((p.x - self.cx) / 160.0).clamp(-1.0, 1.0), ((p.y - 15.0) / 120.0).clamp(-1.0, 1.0))
        })
    }

    /// `TIMER_MASCOT` al siguiente cambio de la mascota; dormida y quieta, nada.
    fn arm_mascot(&mut self) {
        let now = clock::mono();
        let Some(m) = self.st.mascot.as_ref() else { return };
        if let Some(t) = m.next_change(now) {
            unsafe {
                SetTimer(self.hwnd, TIMER_MASCOT, (((t - now) * 1000.0).ceil() as u32).max(1), None);
            }
        }
        if m.asleep(now) && !self.asleep_logged {
            self.asleep_logged = true;
            pinfo!("rest: asleep");
        }
        self.request_frame();
    }

    /// Mira ahora si algo sigue a pantalla completa, y vuelve si ya no.
    fn look_at_fullscreen(&mut self) {
        let now = match (&self.fullscreen_watch, self.fullscreen) {
            (Some(w), true) => w.recheck(),
            _ => None,
        };
        if now == Some(false) {
            self.set_fullscreen(false);
        }
    }

    /// Llegó una señal y todo parece igual: Windows avisa una sola vez de que
    /// se salió, y si el navegador aún no había terminado, el notch se quedaba
    /// escondido hasta el siguiente cambio de ventana. Otra ronda de vistazos.
    fn look_again_soon(&mut self) {
        self.fullscreen_rechecks = 0;
        self.arm_fullscreen_recheck();
    }

    /// El siguiente vistazo a la pantalla completa, si quedan (D93).
    fn arm_fullscreen_recheck(&self) {
        if let Some(ms) = fullscreen_recheck_ms(self.fullscreen_rechecks) {
            unsafe {
                SetTimer(self.hwnd, TIMER_FULLSCREEN_RECHECK, ms, None);
            }
        }
    }

    /// Vuelve a poner el notch (y su ventana visual) encima de las demás
    /// "siempre encima", sin activarlo (spec 6.3, D94).
    fn raise(&self) {
        if self.others_menu() {
            return;
        }
        // O20: solo si algo tapa el notch; SetWindowPos con nada encima hace
        // que DWM recomponga sin motivo en cada cambio de primer plano.
        let Some(class) = services::fullscreen::window_above(self.hwnd) else {
            return;
        };
        // Por encima taparía la barra del recorte, que está justo ahí.
        if services::fullscreen::snipping() {
            return;
        }
        pinfo!("topmost: raised (above: {class})");
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            if let Some(v) = self.gfx.visual_hwnd() {
                let _ = SetWindowPos(v, HWND_TOPMOST, 0, 0, 0, 0, flags);
            }
            if let Some(b) = &self.bar {
                b.stay_under(self.hwnd);
            }
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        self.dim.stay_under(self.hwnd);
    }

    /// Un recordatorio que vence ahora espera su turno (D75, D88).
    fn must_wait(&self, who: Caller) -> bool {
        arrive(self.held(who), self.showing(), Incoming::Reminder) == Verdict::Wait
    }

    /// Un aviso del sistema: sale ya, sustituyendo a otro del sistema, o se
    /// pierde (D88, D91). No suena.
    /// El aviso de batería baja de un dispositivo que acaba de cambiar
    /// (spec de dispositivos, 6.4): no si está oculto.
    fn check_low_battery(&mut self, id: &notchi_core::devices::DeviceId, now: f64) {
        let s = &self.st.settings.devices;
        if s.hidden.contains(&id.0) {
            return;
        }
        let Some(d) = self.st.devices.get(id) else {
            return;
        };
        let threshold = s.low_threshold;
        let calm = quiet(now, self.resumed_at, RESUME_QUIET_S);
        if self.st.low_battery.observe(&d, threshold, calm) {
            if let Some(b) = d.battery {
                self.offer_system(PeekKind::LowBattery {
                    name: d.name.clone(),
                    kind: d.kind,
                    percent: b.percent,
                });
            }
        }
    }

    /// Avisa de un aparato que se acaba de conectar, si el usuario quiere los de
    /// su clase y no lo tiene escondido.
    fn tell_gear(
        &mut self,
        id: &notchi_core::devices::DeviceId,
        name: String,
        kind: notchi_core::devices::DeviceKind,
        battery: Option<u8>,
    ) {
        let s = &self.st.settings;
        let audio = kind == notchi_core::devices::DeviceKind::Headset;
        if !s.notices.gear.wants(audio) || s.devices.hidden.contains(&id.0) {
            return;
        }
        if kind == notchi_core::devices::DeviceKind::Gamepad && !self.gear.pad(clock::mono()) {
            return;
        }
        self.offer_system(PeekKind::Gear { name, kind, battery });
    }

    /// Un paso de un ayudante de IA. En el log, sin nombres de carpetas.
    fn on_agent(&mut self, s: &notchi_core::agent::Signal) {
        let now = clock::mono();
        let from = Who::of(&s.who);
        let tool = self.st.settings.custom(from);
        // Una herramienta apuntada y apagada no dice nada.
        if tool.is_some_and(|c| !c.on) {
            return;
        }
        // Ni un paso que llega después de su "acabé".
        if self.st.agents.stale(s) {
            return;
        }
        let name = tool.map(|c| c.shown_name().to_string());
        let notice = self.st.agents.on(s, now, &self.st.settings.agents);
        self.st.seats.on(s, now);
        self.name_sessions(now);
        // Con la página a la vista, el botón de ir a la sesión sale con ella y no
        // cuando la página vuelva a pedir sus cifras.
        if self.expanded && self.st.page == PageKind::Agents {
            self.look_at_doors();
        }
        self.play_along();
        if s.act == notchi_core::agent::Act::Done {
            self.look_how_full(from, s.session);
        }
        if let Some(mut n) = notice {
            // La apuntada se llama como la llamó el usuario.
            if let Some(name) = name {
                n.who = name;
            }
            pinfo!("agents: {:?}", n.kind);
            let proud = matches!(n.kind, notchi_core::agent::NoticeKind::Done(_));
            if self.must_wait(Caller::Helpers) {
                self.st.agents.later(n, s.session, now);
            } else {
                self.show_agent(n);
            }
            if proud && self.st.settings.agents.show != notchi_core::settings::AgentShow::Never {
                // Sale tras el aviso.
                let who = self.guise(s.session, &s.who);
                self.offer_visit_of(Caller::Helpers, who, Moment::Proud);
            }
        }
    }

    /// Si ahora se puede avisar de que algo está casi lleno. Tapado o en "No
    /// molestar" ni se mira: así se dice en cuanto se pueda, y no se da por dicho.
    fn may_tell_full(&self) -> bool {
        let s = &self.st.settings;
        s.agents.full && !s.hushes(Caller::Helpers) && !self.fullscreen && !self.aside.away() && !self.expanded
    }

    /// Acaba de contestar: lo llena que quedó, y cómo van sus límites. Es el
    /// único momento en que se mira con la página cerrada.
    fn look_how_full(&self, who: Who, session: u64) {
        let Who::Built(h) = who else { return };
        if self.simulate || !self.may_tell_full() || !services::agent_usage::READABLE.contains(&h) {
            return;
        }
        services::agent_turn::ask(h, session, self.reads_limits(), self.sink.clone());
    }

    /// Si se leen los límites de Claude Code, que tienen su permiso.
    fn reads_limits(&self) -> bool {
        self.st.settings.claude_limits && self.st.settings.agent_page.limits
    }

    /// Avisa, una vez, de la conversación o del límite que se está llenando. Solo
    /// de sesiones que se han visto trabajar: lo que haya de antes no es noticia.
    fn check_full(&mut self, h: Helper, usage: &notchi_core::usage::Usage) {
        use notchi_core::agent::{Filling, Notice, NoticeKind};
        if !self.may_tell_full() || !self.st.settings.agent_links.get(h) {
            return;
        }
        self.refresh_time();
        let (who, wall) = (Who::Built(h), clock::unix_now());
        let seen: Vec<(u64, String)> = self
            .st
            .seats
            .of(who, self.st.now)
            .iter()
            .map(|x| (x.session, x.folder.clone()))
            .collect();
        if seen.is_empty() {
            return;
        }
        let before = self.st.store.nearly.clone();
        let mut news = Vec::new();
        for (session, context, at) in &usage.sessions {
            let Some((_, folder)) = seen.iter().find(|(s, _)| s == session) else {
                continue;
            };
            if self.st.store.nearly.context(h, *session, *context, *at, wall) {
                let share = (context.share() * 100.0).round() as u8;
                news.push((NoticeKind::Full(Filling::Context(share)), folder.clone(), *session, *session));
            }
        }
        for l in &usage.limits {
            if self.st.store.nearly.limit(h, l, usage.limits_at, wall) {
                let (name, when) = (pages::agents::limit_name(l), pages::agents::resets_text(&self.st, l, wall));
                let text = notchi_core::tf!("{} · se renueva: {}", "{} · resets {}", name, when);
                // No es de ninguna sesión; para esperar su turno, uno por límite.
                let turn = notchi_core::agent::hash(&format!("{}/{}", h.id(), l.minutes));
                news.push((NoticeKind::Full(Filling::Limit), text, 0, turn));
            }
        }
        if self.st.store.nearly != before {
            self.store_changed();
        }
        for (kind, folder, session, turn) in news {
            pinfo!("agents: {kind:?}");
            let n = Notice {
                who: notchi_core::agent::display_name(h.id()),
                folder,
                kind,
                from: who,
                window: self.st.seats.window(session, who),
                session,
                detail: String::new(),
            };
            if self.must_wait(Caller::Helpers) {
                self.st.agents.later(n, turn, self.st.now);
            } else {
                self.show_agent(n);
            }
        }
    }

    /// Mira cómo se llaman las sesiones a las que la carpeta no distingue.
    fn name_sessions(&mut self, now: f64) {
        let mut wanted = self.st.seats.untitled(self.st.settings.agent_sessions.names, now);
        wanted.retain(|(w, _)| matches!(w, Who::Built(h) if services::agent_usage::READABLE.contains(h)));
        if !wanted.is_empty() {
            services::session_names::ask(wanted, self.sink.clone());
        }
    }

    /// Con qué cara sale una sesión del ayudante que se llama así, si no es la
    /// mascota de todo.
    fn guise(&self, session: u64, who: &str) -> Option<Guise> {
        self.st.guise(session, Who::of(who))
    }

    /// El que va por delante de los demás, si el usuario eligió uno.
    fn followed_first(&self) -> Option<Who> {
        self.st.followed_first()
    }

    /// La sesión para la que trabaja la mascota que está en `p`, si se sabe en
    /// qué ventana. También una que no se deja acariciar.
    fn worker_at(&self, p: Point) -> Option<(Who, u64)> {
        if self.expanded || self.peek.is_some() || p.y < EDGE_DP {
            return None;
        }
        let x = self.mascot_x(p)?;
        let now = clock::mono();
        let (session, who) = match self.st.visits.showing() {
            Some(v) => {
                let (session, who, _) = self.st.agents.leading(now, self.followed_first())?;
                // Si ya se sigue a otro, la que se ve no es la suya.
                let its_own = matches!(v.moment, Moment::Work(_)) && self.guise(session, who) == v.who;
                (session, its_own.then(|| Who::of(who))?)
            }
            None => {
                let session = self.st.crowd.worker(x, now)?;
                let (_, who, _) = self.st.agents.all(now).find(|(s, _, _)| *s == session)?;
                (session, Who::of(who))
            }
        };
        self.has_door(session, who).then_some((who, session))
    }

    /// Si se puede ir a esa sesión: a su conversación, o a su ventana.
    fn has_door(&self, session: u64, who: Who) -> bool {
        self.talk_of(session, who).is_some() || self.has_window(self.st.seats.window(session, who))
    }

    /// Lo que abre su conversación. Codex dice la misma en su app y en una
    /// terminal, y en esta se va a la ventana.
    fn talk_of(&self, session: u64, who: Who) -> Option<String> {
        let link = self.st.seats.link(session, who)?;
        let codex = who == Who::Built(Helper::Codex);
        let its_app = || crate::shell::is_app_window(self.st.seats.window(session, who), "OpenAI.Codex");
        (!codex || its_app()).then_some(link)
    }

    /// Si esa ventana sigue ahí. Las de una prueba no son de verdad.
    fn has_window(&self, window: i64) -> bool {
        window != 0 && (self.simulate || crate::shell::still_there(window))
    }

    /// De quién será la próxima visita, y si su mascota ya está a la vista.
    fn visits_by(&mut self, who: Option<Guise>) {
        self.st.visits.who = who;
        self.st.visits.here = self.st.mascot.is_some() && who.is_none();
    }

    /// La mascota hace lo mismo que el ayudante que se sigue, o una por cada
    /// uno, según los ajustes. También en minimalista: "Siempre" es siempre, y
    /// al acabar vuelve a la raya.
    fn play_along(&mut self) {
        use notchi_core::settings::{AgentShow, Several};
        let now = clock::mono();
        let first = self.followed_first();
        let s = &self.st.settings;
        let show = if s.mascot { s.agents.show } else { AgentShow::Never };
        let stays = show.stays() && !activities::helpers_aside(&self.st);
        let free = self.free_for_visit() && !s.hushes(Caller::Helpers);
        if let Some(at) = self.st.agents.next_change(now) {
            unsafe {
                SetTimer(self.hwnd, TIMER_AGENT, (((at - now) * 1000.0).ceil() as u32).max(1), None);
            }
        }
        if stays && s.agents.several == Several::Together {
            return self.play_along_all(free, now);
        }
        if self.st.crowd.release(now) {
            self.arm_visit();
        }
        // Las que salían todas se van antes.
        let free = free && self.st.crowd.is_empty();
        let leading = self.st.agents.leading(now, first).filter(|_| show != AgentShow::Never);
        let (who, act) = leading.map_or((None, None), |(session, who, act)| (self.guise(session, who), Some(act)));
        self.visits_by(who);
        let changed = match act {
            None => self.st.visits.release(now),
            Some(act) if stays => free && !self.hovering && self.st.visits.stay(act, now),
            Some(act) => self.st.visits.glance(act, free, now),
        };
        if changed {
            self.arm_visit();
        }
    }

    /// Una mascota por cada ayudante que trabaja, tras la visita que haya.
    fn play_along_all(&mut self, free: bool, now: f64) {
        let left = self.st.visits.release(now);
        let doing: Vec<notchi_core::crowd::Doing> = self
            .st
            .agents
            .all(now)
            .map(|(session, who, act)| (session, self.guise(session, who), act))
            .collect();
        let free = free && !self.hovering && self.st.visits.showing().is_none();
        let resting = self.st.mascot.is_some();
        if self.st.crowd.follow(&doing, free, resting, now) || left {
            self.arm_visit();
        }
    }

    fn show_agent(&mut self, n: notchi_core::agent::Notice) {
        self.dismiss_peek();
        let sound = self.st.settings.agents.sound;
        self.show_peek(PeekKind::Agent(n), sound);
    }

    fn offer_system(&mut self, kind: PeekKind) {
        self.shows_system(kind);
    }

    /// Lo mismo, y dice si ha salido.
    fn shows_system(&mut self, kind: PeekKind) -> bool {
        if !system_peek_allowed(&kind, &self.st.settings) {
            return false;
        }
        let hushed = caller_of(&kind).is_some_and(|c| self.st.settings.hushes(c));
        let shows = arrive(self.covered() || hushed, self.showing(), Incoming::System) == Verdict::Show;
        if shows {
            pinfo!("peek: {}", system_log_name(&kind));
            self.dismiss_peek();
            self.show_peek(kind, false);
        }
        shows
    }

    /// El más nuevo de los avisos que no estaban la última vez sale en el notch.
    fn new_notes(&mut self, notes: &notchi_core::panels::Notes) {
        let notchi_core::panels::Notes::List(all) = notes else { return };
        let seen = self.note_ids.replace(all.iter().map(|n| n.id).collect());
        // Los que ya estaban al arrancar no son noticia.
        let Some(seen) = seen else { return };
        let early = &mut self.early_notes;
        let new = all.iter().find(|n| !seen.contains(&n.id) && !early.contains(&n.id));
        early.retain(|id| !all.iter().any(|n| n.id == *id));
        if let Some(n) = new {
            self.tell_note(n);
        }
    }

    /// Uno recién llegado, antes de que Windows lo ponga en su lista.
    fn new_note(&mut self, n: notchi_core::panels::Note) {
        let known = self.note_ids.as_ref().is_some_and(|ids| ids.contains(&n.id));
        if known || self.early_notes.contains(&n.id) {
            return;
        }
        if self.early_notes.len() == EARLY_NOTES {
            self.early_notes.remove(0);
        }
        self.early_notes.push(n.id);
        self.tell_note(&n);
    }

    fn tell_note(&mut self, n: &notchi_core::panels::Note) {
        if !self.st.settings.windows_notes {
            return;
        }
        if self.snip_told(n) {
            return pinfo!("notes: the snip is already in the notch");
        }
        if let Some(who) = self.told_by_mascot(n) {
            pinfo!("notes: one left to its mascot");
            self.hushed.retain(|(w, _, _)| *w != who);
            self.hushed.push((who, n.id, n.app_id.clone()));
            return;
        }
        let from = note_caller(n);
        if arrive(self.held(from), self.showing(), Incoming::System) == Verdict::Show {
            let kind = PeekKind::Note(n.clone());
            pinfo!("peek: {}", system_log_name(&kind));
            self.dismiss_peek();
            self.show_peek(kind, true);
        } else if !self.st.settings.hushes(from) {
            self.late_note = Some((n.clone(), clock::mono()));
        }
    }

    /// El ayudante de la app que manda `n`, si su mascota ya cuenta lo mismo.
    fn told_by_mascot(&self, n: &notchi_core::panels::Note) -> Option<Who> {
        let s = &self.st.settings;
        let h = notchi_core::agent::helper_of_app(&n.app_id)?;
        let who = Who::Built(h);
        let its_own = s.agents.once && s.mascot && s.agent_links.get(h) && s.own_mascot(who).is_some();
        (its_own && self.st.agents.tells(who, clock::mono(), &s.agents)).then_some(who)
    }

    /// Un clic en el aviso de un ayudante: a su ventana. Lo que su app dejó en la
    /// lista de Windows ya está visto.
    fn go_to_agent(&mut self) {
        let Some(PeekKind::Agent(n)) = self.peek.clone() else { return };
        // Un límite no es de ninguna ventana: se ve entero en su página.
        let limit = n.kind == notchi_core::agent::NoticeKind::Full(notchi_core::agent::Filling::Limit);
        if limit && pages::page_on(PageKind::Agents, &self.st.settings.pages) {
            self.set_page(PageKind::Agents);
            return self.expand();
        }
        // Un ayudante de antes no la dice en cada aviso, pero pudo decirla.
        let known = if n.window != 0 {
            n.window
        } else {
            self.st.seats.window(n.session, n.from)
        };
        let shown = self.show_session(n.session, known, n.from);
        let at = self.hushed.iter().position(|(w, _, _)| *w == n.from);
        match at.map(|i| self.hushed.remove(i)) {
            Some((_, id, _)) if shown => services::note_open::seen(id),
            Some((_, id, app)) => services::note_open::open(id, app),
            None if !shown => pinfo!("agents: no window to go to"),
            None => {}
        }
        self.end_peek();
        self.collapse();
    }

    /// Abre la conversación de una sesión en su app; si no se puede, trae su
    /// ventana.
    fn show_session(&self, session: u64, window: i64, who: Who) -> bool {
        let Some(link) = self.talk_of(session, who) else {
            return self.show_agent_window(window, who);
        };
        if self.simulate {
            pinfo!("agents: a test, so its conversation is not opened");
            return true;
        }
        // Primero su ventana: a la app, desde dentro, Windows puede no dejarla
        // ponerse delante.
        if crate::shell::still_there(window) {
            self.show_agent_window(window, who);
        }
        crate::shell::open_link(link);
        true
    }

    /// Trae al frente la ventana de un ayudante o, si no se sabe cuál es, la de su
    /// app. En una prueba no se toca ninguna.
    fn show_agent_window(&self, window: i64, who: Who) -> bool {
        if self.simulate {
            pinfo!("agents: a test, so its window stays where it is (known: {})", window != 0);
            return window != 0;
        }
        let exe = match who {
            Who::Built(h) => Some(h.id()),
            Who::Own(_) => None,
        };
        crate::shell::show_agent_window(window, exe)
    }

    /// A la ventana de una sesión, sin aviso de por medio, y el notch se cierra. Si
    /// la acaban de cerrar, se queda como está.
    fn go_to_session(&mut self, who: Who, session: Option<u64>) {
        let window = session.map_or(0, |s| self.st.seats.window(s, who));
        if !self.show_session(session.unwrap_or(0), window, who) {
            pinfo!("agents: no window to go to");
            return self.look_at_doors();
        }
        self.collapse();
        // Como tras un aviso: el puntero que se quedó encima no lo abre.
        if self.hovering {
            self.pointer_left();
        }
        self.peek_end_at = self.cursor_dip();
    }

    /// Mira desde qué sesiones se puede ir a su ventana, para la página Agentes.
    /// Las apps abiertas, en otro hilo y menos veces.
    fn look_at_doors(&mut self) {
        let now = clock::mono();
        let there: Vec<_> = self.st.seats.live(now).filter(|x| self.has_door(x.session, x.who)).collect();
        let sessions = there.iter().map(|x| (x.who, x.session)).collect();
        if self.st.doors.sessions != sessions {
            self.st.doors.sessions = sessions;
            self.request_frame();
        }
        let soon = self.st.doors.looked.is_some_and(|t| now - t < crate::agent_doors::APPS_S);
        let links = self.st.settings.agent_links;
        let who: Vec<_> = Helper::ALL.into_iter().filter(|h| links.get(*h)).collect();
        if !soon && !self.simulate && !who.is_empty() {
            self.st.doors.looked = Some(now);
            crate::agent_doors::ask(who, self.sink.clone());
        }
    }

    /// El aviso de un programa que esperaba, si sigue siendo noticia y nadie lo
    /// ha quitado ni leído.
    fn take_late_note(&mut self) -> Option<notchi_core::panels::Note> {
        let (n, at) = self.late_note.take()?;
        let there = self.early_notes.contains(&n.id) || self.note_ids.as_ref().is_some_and(|ids| ids.contains(&n.id));
        let there = there && self.told_by_mascot(&n).is_none();
        (there && self.st.settings.windows_notes && clock::mono() - at < LATE_NOTE_S).then_some(n)
    }

    /// Pregunta una vez si conecta aquí los ayudantes que tenía Notchi, cuando
    /// ya no queda por contestar la del arranque con Windows.
    fn ask_links(&mut self) {
        let s = &self.st.settings;
        let waits = match self.st.autostart {
            Some(on) => notchi_core::addon::should_ask_autostart(s.autostart_asked, on),
            None => true,
        } || self.tour_due
            || self.peek == Some(PeekKind::Tour);
        if !waits && !s.links_asked && self.notchi_links.any() && self.peek != Some(PeekKind::AskLinks) {
            self.offer_system(PeekKind::AskLinks);
        }
    }

    /// Muestra un aviso con el notch cerrado, con su caducidad y, si `sound`,
    /// el sonido de aviso.
    fn show_peek(&mut self, kind: PeekKind, sound: bool) {
        let mut secs = peek_secs(&kind, self.st.settings.note_time);
        if kind == PeekKind::Snip {
            // El rato que se pidió es para verlo, no para la foto.
            secs += notchi_core::snapshot::SCENE_S;
        }
        let play = crate::acting::of_peek(&kind, &self.st.power);
        secs = crate::acting::peek_secs(play, &self.st.settings, self.input.calm, secs);
        self.st.scene = crate::acting::starting(play, self.input.calm);
        self.st.peek_fit = Some((kind.clone(), 0.0));
        self.peek = Some(kind);
        self.peek_held = false;
        self.peek_until = clock::mono() + secs;
        if let Some(chime) = self
            .peek
            .as_ref()
            .and_then(peek_chime)
            .filter(|_| sound && !self.st.settings.muted())
        {
            services::sound::play(chime, self.st.settings.alert_sound);
        }
        unsafe {
            SetTimer(self.hwnd, TIMER_PEEK, (secs * 1000.0) as u32, None);
        }
        self.request_frame();
    }

    /// Un aviso termina sin abrir el notch (caduca, Drink, Done, Snooze): el
    /// hover vuelve a empezar con el próximo movimiento del puntero, que puede
    /// haberse quedado fuera de lo que queda, y sale el siguiente aviso (D75,
    /// D78).
    fn end_peek(&mut self) {
        self.dismiss_peek();
        if self.hovering {
            self.pointer_left();
        }
        self.peek_end_at = self.cursor_dip();
        self.show_next_alert();
        self.schedule_rest();
        self.waiting_visit();
    }

    /// Donde cogerá el ratón el notch cuando termine de moverse: el cuerpo de
    /// su modo objetivo con las orejas (D78).
    fn target_hover_rect(&self) -> Rect {
        let g = self.geom_for(&self.target_mode());
        let cx = self.shifted_cx(g);
        Rect::new(cx - g.w / 2.0, 0.0, g.w, (g.h + 2.0).max(HIDDEN_HIT)).inset(-shoulder_for(g.r) - 2.0, 0.0)
    }

    /// Pide `WM_MOUSELEAVE` cuando el puntero deje la ventana.
    fn track_leave(&self) {
        unsafe {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
        }
    }

    /// Dónde está el puntero, en dp de la ventana.
    fn cursor_dip(&self) -> Option<Point> {
        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_err() || !ScreenToClient(self.hwnd, &mut pt).as_bool() {
                return None;
            }
        }
        let s = self.gfx.scale();
        Some(Point::new(pt.x as f32 / s, pt.y as f32 / s))
    }

    /// Si el puntero está sobre el cuerpo que el notch tiene en su modo
    /// objetivo, no sobre el contorno que aún se anima (D78).
    fn cursor_on_target(&self) -> bool {
        let g = self.geom_for(&self.target_mode());
        let cx = self.shifted_cx(g);
        self.cursor_dip()
            .is_some_and(|p| taking_rect(Rect::new(cx - g.w / 2.0, 0.0, g.w, g.h)).contains(p))
    }

    fn dismiss_peek(&mut self) {
        self.peek_held = false;
        if self.peek.take().is_some() {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_PEEK);
            }
            self.request_frame();
        }
    }

    /// Pone `TIMER_POMODORO` donde haga falta, o lo quita si ninguna cuenta
    /// corre: lo comparten el Pomodoro, el temporizador suelto y el cronómetro.
    fn schedule_pomodoro(&mut self) {
        let hidden = self.fullscreen || self.locked || self.aside.away();
        let no_time = self.st.settings.minimal || activities::closed_title_hidden(&self.st);
        let seen = clocks_seen(&self.mode, hidden, no_time);
        let now = clock::wall();
        let (p, clocks) = (&self.st.pomodoro, &self.st.clocks);
        let phase = p.next_wake(now, seen == Seen::Page && clocks.chosen == Choice::Focus);
        let wake = earliest(phase, clocks.next_wake(now, seen));
        // Se llama en cada frame: el temporizador solo se toca si cambia el
        // momento en que tiene que sonar (O32).
        let due = wake.map(|w| now + w);
        if same_due(due, self.pomodoro_due) {
            return;
        }
        self.pomodoro_due = due;
        unsafe {
            match pomodoro_timer_ms(wake) {
                Some(ms) => {
                    SetTimer(self.hwnd, TIMER_POMODORO, ms, None);
                }
                None => {
                    let _ = KillTimer(self.hwnd, TIMER_POMODORO);
                }
            }
        }
    }

    /// Cierra las fases vencidas; si alguna terminó, avisa (D47, D48), o lo
    /// deja para cuando acabe la pantalla completa (D93).
    fn pomodoro_tick(&mut self) {
        let rang = self.timer_tick();
        let Some(e) = self.st.pomodoro.tick(clock::wall()) else {
            return;
        };
        pinfo!(
            "pomodoro: {:?} ended, {:?} {}",
            e.ended,
            e.next,
            if e.auto_started { "started" } else { "waiting" }
        );
        match pomodoro_on_phase_end(self.fullscreen || self.st.settings.hushes(Caller::Clock)) {
            // Los dos a la vez: un solo aviso, el del temporizador.
            PomodoroAction::Alert if rang => {}
            PomodoroAction::Alert => self.pomodoro_alert(true),
            PomodoroAction::Defer => (self.pomodoro_pending, self.clock_told) = (true, false),
        }
        // Sale cuando se cierre el notch que abre el aviso.
        if e.ended == notchi_core::pomodoro::Phase::Focus {
            self.offer_visit(Moment::Break);
        } else if e.auto_started {
            self.offer_visit(Moment::Focus);
        }
    }

    /// El final del temporizador suelto, con las reglas del de una fase.
    /// Devuelve si ha avisado ahora.
    fn timer_tick(&mut self) -> bool {
        if !self.st.clocks.timer.tick(clock::wall()) {
            return false;
        }
        pinfo!("timer: ended");
        match pomodoro_on_phase_end(self.fullscreen || self.st.settings.hushes(Caller::Clock)) {
            PomodoroAction::Alert => {
                self.timer_alert(true);
                true
            }
            PomodoroAction::Defer => {
                (self.timer_pending, self.clock_told) = (true, false);
                false
            }
        }
    }

    fn timer_alert(&mut self, sound: bool) {
        self.clock_alert(sound.then_some(Chime::Task), PeekKind::TimerOver);
    }

    fn pomodoro_alert(&mut self, sound: bool) {
        // La fase ya es la siguiente.
        let chime = match self.st.pomodoro.phase {
            notchi_core::pomodoro::Phase::Focus => Chime::BreakDone,
            _ => Chime::FocusDone,
        };
        self.clock_alert(sound.then_some(chime), PeekKind::PhaseOver);
    }

    /// Suena (`chime`) y, con el notch cerrado, sale `kind`, con sus botones.
    fn clock_alert(&mut self, chime: Option<Chime>, kind: PeekKind) {
        let sounds = self.st.settings.pomodoro.sound && !self.st.settings.muted();
        if let Some(chime) = chime.filter(|_| sounds) {
            services::sound::play(chime, self.st.settings.alert_sound);
        }
        // Abierto, el usuario ya lo está mirando: solo suena.
        if !self.expanded && self.st.settings.pomodoro.open_on_end {
            // El que se veía vuelve a salir después, sin sonar (D53, D75).
            if self.peek.as_ref() != Some(&kind) {
                self.requeue_peek();
            }
            self.dismiss_peek();
            self.dismiss_hud();
            self.show_peek(kind, false);
        }
        self.request_frame();
    }

    fn schedule_minute_timer(&mut self) {
        let t = clock::local_now();
        let ms = (60 - t.second as u32).max(1) * 1000 + 20;
        unsafe {
            SetTimer(self.hwnd, TIMER_MINUTE, ms, None);
        }
    }

    // ------------------------------------------------------------ comandos

    fn set_page(&mut self, p: PageKind) {
        self.close_panel();
        self.tour_gives_way();
        // Se pide una página: ya no se vuelve a lo de antes.
        self.left = None;
        if p != self.st.page {
            self.st.page = p;
            match p {
                PageKind::Clipboard => self.st.ui.clipboard.start_over(),
                PageKind::Pomodoro => {
                    self.st.ui.clipboard.fold();
                    self.st.open_clocks();
                }
                // La que se va aún se ve mientras sale: su búsqueda se queda
                // hasta que se vuelva a ella.
                _ => self.st.ui.clipboard.fold(),
            }
            // Viaja con el siguiente guardado o al salir: cambiar de página
            // no reescribe data.json (O16).
            self.st.store.last_page = p.key().to_string();
            // Para tools/verify.py, que ya no lo puede leer de data.json.
            pdebug!("page: {}", p.key());
            if self.text_focus {
                self.blur_text();
            }
        }
    }

    fn run_commands(&mut self) {
        let cmds = std::mem::take(&mut self.st.cmds);
        for c in cmds {
            match c {
                Command::SaveSettings => self.save_settings(),
                Command::Clip(c) => self.clip_cmd(c),
                Command::SaveStore => self.store_changed(),
                Command::SetAutostart(on) => {
                    // Cambiarlo a mano también es contestar (D148).
                    if !self.st.settings.autostart_asked {
                        self.st.settings.autostart_asked = true;
                        self.save_settings();
                    }
                    if self.peek == Some(PeekKind::AskAutostart) {
                        self.end_peek();
                    }
                    autostart::report(self.sink.clone(), Some(on));
                }
                Command::SetAgentLink(h, on) => crate::agent_link::report(self.sink.clone(), Some((h, on))),
                Command::WantUsage => {
                    use services::agent_usage::{ask, READABLE};
                    self.look_at_doors();
                    let links = &self.st.settings.agent_links;
                    let who: Vec<_> = READABLE.into_iter().filter(|h| links.get(*h)).collect();
                    if !who.is_empty() {
                        let t = clock::local_now();
                        let today = t.minute_of_day() as i64 * 60 + t.second as i64;
                        ask(who, self.reads_limits(), clock::unix_now() - today, self.sink.clone());
                    }
                }
                Command::AnswerLinks(on) => {
                    pinfo!("agents: Notchi's helpers wanted here: {on}");
                    self.st.settings.links_asked = true;
                    let wanted = std::mem::take(&mut self.notchi_links);
                    for h in notchi_core::agent_hooks::Helper::ALL {
                        if on && wanted.get(h) {
                            *self.st.settings.agent_links.at(h) = true;
                            crate::agent_link::report(self.sink.clone(), Some((h, true)));
                        }
                    }
                    self.save_settings();
                    if self.peek == Some(PeekKind::AskLinks) {
                        self.end_peek();
                    }
                    self.refresh_settings_window();
                }
                Command::AnswerAutostart(on) => {
                    pinfo!("autostart: answered {}", if on { "yes" } else { "no" });
                    self.st.settings.autostart = on;
                    self.st.settings.autostart_asked = true;
                    self.save_settings();
                    if on {
                        autostart::report(self.sink.clone(), Some(true));
                    }
                    if self.peek == Some(PeekKind::AskAutostart) {
                        self.end_peek();
                    }
                    self.ask_links();
                    self.refresh_settings_window();
                }
                Command::Tour(c) => self.tour_cmd(c),
                Command::DismissPeek => self.end_peek(),
                Command::Snip(c) => self.snip_cmd(c),
                Command::SetPage(p) => self.set_page(p),
                Command::Drink => {
                    let m = self.drink();
                    self.offer_visit(m);
                }
                Command::SetDnd(on) => self.set_dnd(on),
                Command::LinkDevice(address, on) => {
                    let what = notchi_core::panels::Do::Link(address.clone(), on);
                    self.st.panels.expect(&what, clock::mono());
                    // En las simulaciones no hay nada que soltar.
                    if !self.simulate {
                        services::panels::bt::link_soon(address, on);
                    }
                }
                Command::RefreshDevices => {
                    if let Some(s) = &self.services {
                        s.refresh_devices();
                    }
                }
                Command::Todo(c) => self.todo_cmd(c),
                Command::Shelf(c) => self.shelf_cmd(c),
                Command::OpenPlanner(task) => self.open_planner(task),
                Command::OpenSettings => {
                    // Desde el engranaje: el notch se cierra y sale la ventana.
                    self.collapse();
                    self.open_settings();
                }
                Command::OpenAgentSettings => {
                    self.collapse();
                    self.open_settings();
                    if let Some(w) = &mut self.settings_win {
                        w.show_agent_page();
                    }
                }
                Command::OpenPanel(panel) => match panel.own() {
                    Some(kind) => self.toggle_panel(kind),
                    None => {
                        // Como el engranaje: el notch deja sitio a lo que se abre.
                        self.collapse();
                        services::rusty_dock::open(panel, self.st.dock_row.as_ref());
                    }
                },
                Command::HiddenIcons => {
                    self.collapse();
                    services::rusty_dock::open(services::rusty_dock::Panel::Tray, self.st.dock_row.as_ref());
                }
                Command::Launch(key) => {
                    // Antes de soltar el teclado: lo que se abre va delante.
                    services::rusty_dock::let_in_front();
                    crate::shell::open(&key);
                    self.collapse();
                }
                Command::CopyAnswer(text) => {
                    if self.copy_text(&text) {
                        self.st.ui.panels.answer_copied(clock::mono());
                        self.request_frame();
                    }
                }
                Command::ShutNotch => self.collapse(),
                Command::InstallUpdate => {
                    self.update_from_notch = true;
                    if !self.simulate {
                        services::update::install();
                    }
                }
                Command::OpenNews => {
                    self.end_peek();
                    self.open_settings();
                    if let Some(w) = &mut self.settings_win {
                        w.show_news();
                    }
                }
                Command::PanelStep(forward) => self.step_panel(forward),
                Command::ClosePanel => self.close_panel(),
                Command::OpenMenu(place) => self.toggle_panel(notchi_core::panels::Kind::Menu(place)),
                Command::KeepAwake(on) => {
                    self.st.awake = services::quick::keep_awake(on);
                    self.request_frame();
                }
                Command::ChargeLimit(on) => {
                    // Una prueba no pide permisos.
                    if !self.simulate {
                        self.st.limit_ask = crate::state::LimitAsk::Waiting;
                        unsafe {
                            // Sin una ventana delante, la del permiso saldría
                            // solo como un botón que parpadea en la barra.
                            let _ = SetForegroundWindow(self.hwnd);
                        }
                        services::charge::ask(on, self.hwnd, self.sink.clone());
                    }
                    self.request_frame();
                }
                Command::Pc(act) => {
                    self.collapse();
                    // Una prueba no apaga el PC de nadie.
                    if !self.simulate {
                        crate::pc::act(act);
                    }
                }
                Command::AppIcon(key, px) => {
                    if self.app_icons.is_none() {
                        self.app_icons = services::app_icons::AppIcons::start(self.sink.clone());
                    }
                    if let Some(i) = &self.app_icons {
                        i.ask(key, px);
                    }
                }
                Command::PressMic => self.press_mic(),
                Command::Panel(notchi_core::panels::Do::MicMute(on)) => self.set_mic(on),
                Command::Panel(what) => {
                    if let notchi_core::panels::Do::Tray(_, right) = what {
                        let now = clock::mono();
                        self.menu_until = now + 1.0;
                        self.tray_menu = Some(services::tray_menu::Watch::start(now, right));
                        self.glass.hold(true);
                        unsafe {
                            SetTimer(self.hwnd, TIMER_TRAY_MENU, TRAY_MENU_MS, None);
                        }
                    }
                    if let (notchi_core::panels::Do::Quiet(on), true) = (&what, self.st.settings.calms_windows()) {
                        // Es el notch quien calla: se quita aquí, o Windows y
                        // la luna dirían cosas distintas.
                        self.set_dnd(*on);
                        continue;
                    }
                    self.st.panels.expect(&what, clock::mono());
                    if let Some(notes) = self.st.panels.notes.take() {
                        self.st.count_notes(&notes);
                        self.st.panels.notes = Some(notes);
                    }
                    if let Some(s) = &mut self.panel_service {
                        s.ask(what);
                    }
                }
                Command::OpenUri(page) => {
                    self.collapse();
                    crate::shell::open_uri(page);
                }
                Command::OpenNote { id, app } => {
                    services::note_open::open(id, app);
                    if self.peek.is_some() {
                        self.end_peek();
                    }
                    self.collapse();
                }
                Command::OpenAgent => self.go_to_agent(),
                Command::GoToAgent(who, session) => self.go_to_session(who, session),
                Command::OpenCalendar(day) => {
                    self.dismiss_peek();
                    self.toggle_from_afar(notchi_core::panels::Kind::Calendar);
                    self.st.ui.panels = pages::panels::PanelsUi::open_at(day);
                }
                Command::PlanDay(day) => {
                    self.open_planner(None);
                    self.st.ui.planner.select(day);
                }
                Command::ClosePlanner => self.close_planner(true),
                Command::SetWaterReminders(on) => {
                    if !on {
                        self.water_queue.clear();
                        if self.peek == Some(PeekKind::Water) {
                            self.dismiss_peek();
                        }
                    }
                    self.st.settings.water.reminders = on;
                    self.save_settings();
                    pinfo!("water: reminders {}", if on { "on" } else { "off" });
                }
                Command::Pomodoro(c) => {
                    let wall = clock::wall();
                    let p = &mut self.st.pomodoro;
                    match c {
                        PomodoroCmd::Toggle => p.toggle(wall),
                        PomodoroCmd::Reset => p.reset(),
                        PomodoroCmd::SetPhase(phase) => p.set_phase(phase),
                        PomodoroCmd::SkipBreak => p.skip_break(wall),
                    }
                }
                Command::Clock(c) => {
                    let (wall, clocks) = (clock::wall(), &mut self.st.clocks);
                    match c {
                        ClockCmd::ToggleTimer => clocks.timer.toggle(wall),
                        ClockCmd::ResetTimer => clocks.timer.reset(),
                        ClockCmd::Snooze(minutes) => clocks.timer.snooze(wall, minutes),
                        ClockCmd::SetMinutes(m) => clocks.timer.set_minutes(m),
                        ClockCmd::Turn(notches) => clocks.timer.turn(notches),
                        ClockCmd::ToggleWatch => clocks.watch.toggle(wall),
                        ClockCmd::ResetWatch => clocks.watch.reset(),
                    }
                }
                Command::Media(cmd) => {
                    // Respuesta optimista: el botón cambia ya; el informe del
                    // reproductor lo confirma o lo corrige.
                    let now = self.st.now;
                    match (cmd, self.st.media.as_mut()) {
                        (MediaCmd::PlayPause, Some(m)) => {
                            let pos = m.timeline.position_at(now);
                            m.timeline = Timeline {
                                position_s: pos,
                                sampled_at: now,
                                playing: !m.timeline.playing,
                                ..m.timeline
                            };
                        }
                        // La barra se queda donde se soltó hasta que el reproductor confirme.
                        (MediaCmd::Seek(s), Some(m)) => {
                            m.timeline = Timeline {
                                position_s: s.max(0.0),
                                sampled_at: now,
                                ..m.timeline
                            };
                        }
                        _ => {}
                    }
                    if let Some(s) = &self.services {
                        s.media_cmd(cmd);
                    }
                }
                Command::ShowMediaWindow => {
                    if let Some(m) = &self.st.media {
                        let title = if m.untitled { "" } else { &m.title };
                        crate::shell::show_media_window(&m.app_id, title, !m.is_video());
                    }
                }
                Command::SetVolume(level) => {
                    let level = level.clamp(0.0, 1.0);
                    self.st.volume.level = level;
                    if let Some(s) = &self.services {
                        s.set_volume(level);
                    }
                }
                Command::SetMute(muted) => {
                    // Se ve al momento; el aviso de Windows lo confirma.
                    self.st.volume.muted = muted;
                    if let Some(s) = &self.services {
                        s.set_mute(muted);
                    }
                }
                Command::ToggleLyricsMode => {
                    self.st.settings.lyrics_mode = !self.st.settings.lyrics_mode;
                    self.save_settings();
                    // La letra se pide al poder verse (O3).
                    if self.st.settings.lyrics_mode {
                        self.request_lyrics();
                    }
                }
                Command::Quit => self.quit(0),
            }
        }
    }

    #[allow(dead_code)] // usado por planes posteriores
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

/// Si la tecla de Windows está pulsada.
fn win_held() -> bool {
    [VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Lo ancho que es el notch cerrado ahora, hasta lo que mide un aviso.
fn shut_w(st: &AppState) -> f32 {
    let shut = if rests(st) { Mode::Rest } else { Mode::Closed };
    geom_for_mode(&shut, st, false).w.min(crate::acting::PEEK_W)
}

/// Apartado queda una raya; con el cerrado escondido (`hidden`), ni eso.
fn aside_geom(hidden: bool) -> Geom {
    match hidden {
        true => Geom::new(ASIDE_GEOM.0, 0.0, 0.0),
        false => Geom::new(ASIDE_GEOM.0, ASIDE_GEOM.1, ASIDE_GEOM.2),
    }
}

/// Geometría de cada modo (sección 5.5 del diseño).
fn geom_for_mode(m: &Mode, st: &AppState, lifted: bool) -> Geom {
    let g = match m {
        Mode::Rest | Mode::Closed => {
            // En minimalista la mascota solo sale de visita, y necesita sitio.
            if st.settings.hidden() && matches!(m, Mode::Closed) {
                Geom::new(150.0, 0.0, 0.0)
            } else if st.settings.minimal && matches!(m, Mode::Closed) {
                Geom::new(150.0, 6.0, 3.0)
            } else if matches!(m, Mode::Closed) {
                // Un texto largo (la fecha completa, la hora en 12 h) ensancha
                // el cerrado (D126, D128); la mascota no.
                // Con ayudantes trabajando, su fila va a la derecha de la canción:
                // el notch crece lo que ocupan.
                Geom::new(activities::closed_base_w(st) + activities::closed_agents_w(st), 30.0, 14.0)
            } else {
                // Con una mascota por ayudante, lo que ocupen.
                let w = if st.visits.showing().is_some() { 150.0 } else { st.crowd.width() };
                Geom::new(w, 30.0, 14.0)
            }
        }
        Mode::Open(p) => Geom::new(
            st.settings.notch_width.dp(),
            (pages::PAGE_H + pages::extra(*p, st)).min(st.planner_size.1.max(pages::PAGE_H)),
            32.0,
        ),
        Mode::Lyrics => Geom::new(pages::LYRICS_W, pages::PAGE_H, 32.0),
        Mode::Tour(s) => Geom::new(
            st.settings.notch_width.dp(),
            (pages::PAGE_H + st.ui.tour.extra(*s)).min(st.planner_size.1.max(pages::PAGE_H)),
            32.0,
        ),
        Mode::Carry => Geom::new(pages::shelf::CARRY.0, pages::shelf::CARRY.1, pages::shelf::CARRY.2),
        Mode::Peek(PeekKind::Snip) => Geom::new(crate::snip_peek::W, 60.0, 19.0),
        Mode::Peek(k) => {
            let fit = st.peek_fit.as_ref().filter(|(of, w)| of == k && *w > 0.0);
            // Al asomar un aviso, el notch nunca encoge.
            let fit = fit.map(|(_, w)| w.max(shut_w(st)));
            Geom::new(fit.unwrap_or_else(|| crate::acting::peek_width(k, &st.settings)), 60.0, 19.0)
        }
        Mode::Hud(k) => Geom::new(
            crate::acting::hud_width(k, st.scene).max(crate::acting::said_width(k, st)),
            36.0,
            16.0,
        ),
        Mode::Planner => Geom::new(st.planner_size.0, st.planner_size.1, 32.0),
        Mode::Panel(k) => Geom::new(
            st.settings.notch_width.dp(),
            (pages::panels::height(*k, &st.panels, &st.ui.panels) + pages::panels::foot(st) + pages::panels::wireless::extra(*k, st))
                .min(st.planner_size.1),
            32.0,
        ),
    };
    if lifted && matches!(m, Mode::Rest | Mode::Closed) && !st.settings.minimal && st.settings.lift_on_hover {
        Geom::new(g.w + HOVER_LIFT.0, g.h + HOVER_LIFT.1, g.r + HOVER_LIFT.2)
    } else {
        g
    }
}

/// El contenido de un modo, abierto (una página) o cerrado.
fn draw_mode(ui: &mut Ui, st: &mut AppState, m: &Mode, body: Rect) {
    // En reposo, o al lado de la canción: ahí también sale con la suya.
    let on_show = *m == Mode::Rest || (*m == Mode::Closed && activities::closed_song_area(st));
    let who = st.visits.showing().and_then(|v| v.who).filter(|_| on_show);
    crate::mascot::choose(&st.settings.guise_look(who));
    match m {
        Mode::Open(page) => pages::draw_open(ui, st, body, *page),
        Mode::Lyrics => pages::draw_lyrics_mode(ui, st, body),
        Mode::Tour(step) => pages::tour::draw_open(ui, st, body, *step),
        Mode::Carry => pages::shelf::draw_carry(ui, st, body),
        Mode::Peek(PeekKind::Tour) => pages::tour::draw_hello(ui, st, body),
        Mode::Peek(PeekKind::Water) => activities::draw_water_peek(ui, st, body),
        Mode::Peek(PeekKind::Task(id)) => activities::draw_task_peek(ui, st, body, *id),
        Mode::Peek(k @ PeekKind::TaskTold { .. }) => activities::draw_task_told(ui, st, body, k),
        Mode::Peek(k @ (PeekKind::PhaseOver | PeekKind::TimerOver)) => crate::clock_peek::draw(ui, st, body, k),
        Mode::Peek(PeekKind::Move) => crate::move_peek::draw(ui, st, body),
        Mode::Peek(PeekKind::Snip) => crate::snip_peek::draw(ui, st, body),
        Mode::Peek(PeekKind::AskLinks) => activities::draw_links_peek(ui, st, body),
        Mode::Peek(PeekKind::AskAutostart) => activities::draw_autostart_peek(ui, st, body),
        Mode::Peek(k @ (PeekKind::Note(_) | PeekKind::Appointment(_) | PeekKind::Updated | PeekKind::Update(_))) => {
            activities::draw_click_peek(ui, st, body, k)
        }
        Mode::Peek(k) => {
            if let PeekKind::Agent(n) = k {
                if activities::whole_click(ui, body) {
                    use notchi_core::agent::NoticeKind::{NotFound, Unreadable};
                    st.cmd(match n.kind {
                        NotFound | Unreadable => Command::OpenAgentSettings,
                        _ => Command::OpenAgent,
                    });
                }
            }
            // Con varias sesiones, el nombre de la suya en vez de la carpeta.
            let named = match k {
                PeekKind::Agent(n) => {
                    let names = st.settings.agent_sessions.names;
                    let name = st.seats.name(n.session, n.from, &n.who, names, clock::mono());
                    name.map(|folder| PeekKind::Agent(notchi_core::agent::Notice { folder, ..n.clone() }))
                }
                _ => None,
            };
            let k = named.as_ref().unwrap_or(k);
            let told = matches!(k, PeekKind::Agent(n) if crate::agent_peek::draw(ui, st, body, n));
            activities::measure_told(ui, st, k);
            if !told && !crate::acting::draw_peek(ui, st, body, k) {
                activities::draw_system_peek(ui, st, body, k);
            }
        }
        Mode::Hud(k) => {
            // Un texto largo ensancha el HUD: el frame siguiente lo sigue.
            let w = crate::acting::keys_width(ui, st, k);
            if (w - st.hud_text_w).abs() > 0.5 {
                st.hud_text_w = w;
                ui.request_repaint();
            }
            activities::draw_hud(ui, st, body, k)
        }
        Mode::Rest => {
            if let Some(v) = st.visits.showing() {
                activities::draw_visit(ui, st, body, &v);
            } else if !st.crowd.is_empty() {
                crate::crowd::draw(ui, st, body);
            } else if let Some(m) = &st.mascot {
                let now = clock::mono();
                crate::mascot::draw_mascot(ui, body, m.pose(now));
                if m.animating(now) {
                    if m.asleep(now) {
                        ui.request_live_fps(notchi_core::mascot::BREATH_FPS);
                    } else {
                        ui.request_live();
                    }
                }
            }
            crate::work_line::draw(ui, st, body);
        }
        Mode::Planner => pages::planner::draw(ui, st, body),
        Mode::Panel(k) => {
            pages::panels::draw(ui, st, body, *k);
            if !st.row_apart {
                pages::header::draw_row(ui, st, body);
            }
            pages::header::panel_arrows(ui, st, body, *k);
        }
        _ => {
            // El notch cerrado mide lo que su texto si no cabe en el de
            // siempre (D126, D128): si cambió (otro día, otro formato), el
            // frame siguiente lo sigue. El layout está en la caché.
            let w = activities::closed_text_w(ui, st);
            if (w - st.closed_text_w).abs() > 0.5 {
                st.closed_text_w = w;
                ui.request_repaint();
            }
            activities::draw_closed(ui, st, body)
        }
    }
    crate::tips::draw(ui, body);
}

/// Lo que pidió el código de dibujo: (repaint, anim, focus, live, fps de lo ambiental).
type Asked = (bool, bool, Option<bool>, bool, Option<f64>);

/// Lo que pidieron dos partes del mismo frame.
fn both(a: Asked, b: Asked) -> Asked {
    let fps = match (a.4, b.4) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, y) => x.or(y),
    };
    (a.0 || b.0, a.1 || b.1, a.2.or(b.2), a.3 || b.3, fps)
}

/// El contenido actual del notch.
fn draw_content(c: &mut Canvas, input: &mut Input, hits: &mut Vec<Hit>, st: &mut AppState, mode: &Mode, lay: Rect, now: f64) -> Asked {
    draw_with(c, input, hits, now, |ui| draw_mode(ui, st, mode, lay))
}

/// Dibuja `f` con la entrada y los botones del frame.
fn draw_with(c: &mut Canvas, input: &mut Input, hits: &mut Vec<Hit>, now: f64, f: impl FnOnce(&mut Ui)) -> Asked {
    let mut ui = Ui::new(c, input, hits, now);
    f(&mut ui);
    (
        ui.repaint_requested(),
        ui.anim_requested(),
        ui.focus_request(),
        ui.live_requested(),
        ui.live_fps(),
    )
}

/// Tamaño de la ventana en píxeles para un cuerpo de hasta `body_w`×`body_h`
/// dp a `scale`, en un monitor de `mon_w` px de ancho: sitio para el rebote
/// del muelle y para las orejas y el margen de clics.
fn surface_size(island: &Island, body_w: f32, body_h: f32, scale: f32, mon_w: i32) -> (i32, i32) {
    let mut w = ((body_w * OVERSHOOT + 2.0 * island.side_room()) * scale).ceil() as i32;
    // Un margen par a ambos lados pone el centro en el centro del monitor.
    if (mon_w - w) % 2 != 0 {
        w += 1;
    }
    let h = ((body_h * OVERSHOOT + island.bottom_room()) * scale).ceil() as i32;
    (w, h)
}

/// El ancho mínimo del planificador: por debajo la columna derecha no cabe (D72).
const PLANNER_MIN_W: f32 = 600.0;

/// El tamaño del planificador (dp) en un área de trabajo de `avail_w`×`avail_h`
/// dp bajo el borde del notch: 760×460, o lo que quepa con las orejas, el
/// margen de clics y el rebote del muelle; como mínimo 600×360 (D64, D72).
fn planner_size(avail_w: f32, avail_h: f32) -> (f32, f32) {
    let w = pages::PLANNER_W.min(avail_w - 2.0 * (MAX_SHOULDER + HIT_MARGIN)).max(PLANNER_MIN_W);
    let h = pages::PLANNER_H.min((avail_h - HIT_MARGIN) / OVERSHOOT).max(360.0);
    (w, h)
}

/// La ventana sigue con el tamaño del planificador mientras está abierto o
/// el contorno aún se mueve al cerrarlo (D62).
fn keep_big_surface(planner_open: bool, settled: bool) -> bool {
    planner_open || !settled
}

/// Escondido, la franja del borde de arriba que aún nota el puntero: baja, para
/// no quitarle sitio a la ventana que haya debajo.
const HIDDEN_HIT: f32 = 3.0;

/// El cuerpo cerrado para el puntero: escondido, su franja.
fn taking_rect(body: Rect) -> Rect {
    Rect::new(body.x, body.y, body.w, body.h.max(HIDDEN_HIT))
}

/// Dónde coge el ratón la ventana del notch (dp, espacio de ventana).
/// Abierto: todo el lienzo, un margen tolerante alrededor del panel.
/// Cerrado: la propia silueta del notch, orejas incluidas.
fn hit_mask_for(island: &Island, cx: f32, expanded: bool) -> HitMask {
    if expanded {
        return HitMask {
            rect: Some(island.canvas_rect_at(cx)),
            notch: None,
        };
    }
    let body = island.body_rect_at(cx);
    let r = island.current().r;
    if body.h < HIDDEN_HIT {
        return HitMask {
            rect: Some(taking_rect(body)),
            notch: None,
        };
    }
    HitMask {
        rect: None,
        notch: Some((body, r, shoulder_for(r))),
    }
}

/// Milisegundos de `TIMER_POMODORO` para despertar dentro de `next_wake`
/// segundos: hacia arriba y 5 ms más, para llegar ya pasada la frontera.
/// Si dos vencimientos son el mismo (20 ms de margen) o los dos faltan.
fn same_due(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => (a - b).abs() < 0.02,
        _ => false,
    }
}

/// Dónde se ve una cuenta: en su página, o en el notch cerrado. `hidden`: el
/// notch entero no se ve (escondido, apartado o con la sesión bloqueada);
/// `no_time`: el cerrado va sin la hora (minimalista, o con los ayudantes al
/// lado de la canción). Un aviso, un HUD o la mascota ocupan el sitio de la
/// hora, y un panel, el planificador o la visita, el de la página.
fn clocks_seen(mode: &Mode, hidden: bool, no_time: bool) -> Seen {
    match mode {
        _ if hidden => Seen::Nowhere,
        Mode::Open(PageKind::Pomodoro) => Seen::Page,
        Mode::Closed if !no_time => Seen::Closed,
        _ => Seen::Nowhere,
    }
}

fn pomodoro_timer_ms(next_wake: Option<f64>) -> Option<u32> {
    next_wake.map(|s| ((s * 1000.0 - 1e-6).ceil().max(0.0) as u32).saturating_add(5))
}

/// Tras cambiar el día, la hora o la repetición de una tarea, un momento de
/// aviso que ya pasó se da por avisado (D70). Siempre verdadero: el cambio
/// ya se hizo.
fn settle(todo: &mut notchi_core::todo::Todo, id: u64, now: &LocalDateTime) -> bool {
    todo.settle_alert(id, now);
    true
}

/// La tecla `vk` para el campo enfocado, con Ctrl y Mayús. Ctrl+V no está:
/// la app lee el portapapeles aparte. Las letras llegan por `WM_CHAR`.
/// Ctrl+V solo lee el portapapeles con un campo de texto enfocado: con el
/// planificador abierto y sin campo, no (D55, D71).
fn wants_paste(vk: VIRTUAL_KEY, ctrl: bool, field_focused: bool) -> bool {
    ctrl && field_focused && vk == VIRTUAL_KEY(0x56)
}

/// Las tarjetas que quedan vigiladas tras un arrastre hacia fuera: solo si
/// se soltó en un destino, y solo las que salieron de verdad. Con Escape o
/// un fallo, ninguna, para que un USB que luego se desconecta deje su
/// tarjeta como "Missing" (6.6) en vez de quitarla (D85).
fn watched_after_drag(dropped: bool, parsed: &[String], items: &[(u64, &str)]) -> Vec<u64> {
    if !dropped {
        return Vec::new();
    }
    items
        .iter()
        .filter(|(_, p)| parsed.iter().any(|q| q == p))
        .map(|(id, _)| *id)
        .collect()
}

/// Si una tarjeta no sale al arrastrar: la que falta, o la que está en un
/// recurso de red en respiro (D85).
fn drag_skips(info: Option<&PathInfo>, blocked: bool) -> bool {
    blocked || info == Some(&PathInfo::Missing)
}

/// Segundos hasta la siguiente comprobación de lo sacado (`RECHECK_S`,
/// contados desde el final del arrastre), o None tras la de 60 s. Un
/// temporizador que llega un poco antes no repite la misma (D85).
fn next_recheck(elapsed: f64) -> Option<f64> {
    notchi_core::shelf::RECHECK_S
        .iter()
        .find(|&&t| t > elapsed + 0.05)
        .map(|t| t - elapsed)
}

/// Si un arrastre que entra abre el notch y si se acepta: nada con el
/// planificador abierto ni con un arrastre del propio Shelf; si no cabe,
/// abre para decirlo sin aceptar (D83).
fn accepts_drop(shelf_on: bool, planner_open: bool, dragging_out: bool, v: notchi_core::shelf::DropVerdict) -> (bool, bool) {
    use notchi_core::shelf::DropVerdict::*;
    // Con el Shelf apagado no hay dónde soltar (spec de ajustes, 5.4).
    if !shelf_on || planner_open || dragging_out {
        return (false, false);
    }
    match v {
        Keep(_) => (true, true),
        Room(_) | Full => (true, false),
        Nothing => (false, false),
    }
}

/// Ctrl y Mayús de una pulsación del ratón (los `MK_*` de `WM_LBUTTONDOWN`):
/// el Shelf los lee sin tomar el teclado (D82).
fn press_mods(wp: usize) -> (bool, bool) {
    use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT};
    (wp & MK_CONTROL.0 as usize != 0, wp & MK_SHIFT.0 as usize != 0)
}

/// Si soltar sobre el botón `id` cuenta como clic. La segunda pulsación de un
/// doble clic no vuelve a hacer clic, salvo en −10 y +10, que se pulsan
/// seguidos para ir más lejos (D162).
fn press_clicks(double: bool, id: crate::ui::WidgetId) -> bool {
    use crate::ui::wid;
    !double || id == wid("music.back") || id == wid("music.forward")
}

/// Si una pulsación suelta el teclado: con él tomado, todo lo que no sea un
/// campo de texto (sobre otro campo, el foco pasa a ese sin soltarlo).
fn press_releases_focus(text_focus: bool, pressed: Option<CursorKind>) -> bool {
    text_focus && pressed != Some(CursorKind::Text)
}

/// Qué hace un aviso cuando vence `TIMER_PEEK` (D78).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeekExpiry {
    /// No hay aviso que caducar (un `WM_TIMER` reenviado tras abrirse el notch).
    Ignore,
    /// Sigue bajo el puntero: se sostiene y se vuelve a mirar.
    Hold,
    /// Se sostenía y el puntero se fue: quedan `PEEK_LEAVE_S`.
    Grace,
    /// Caduca y sale el siguiente.
    End,
}

fn peek_expiry(peek: bool, expanded: bool, cursor_on_peek: bool, held: bool) -> PeekExpiry {
    match (peek && !expanded, cursor_on_peek, held) {
        (false, _, _) => PeekExpiry::Ignore,
        (true, true, _) => PeekExpiry::Hold,
        (true, false, true) => PeekExpiry::Grace,
        (true, false, false) => PeekExpiry::End,
    }
}

/// Si `p` es un movimiento del puntero y no el `WM_MOUSEMOVE` que Windows
/// reenvía en el mismo punto (`still_at`) cuando la ventana cambia bajo él
/// (D78).
fn is_real_move(p: Point, still_at: Option<Point>) -> bool {
    still_at.is_none_or(|q| (q.x - p.x).abs() >= 0.5 || (q.y - p.y).abs() >= 0.5)
}

/// Si un puntero que llega a la ventana cuenta como entrar en el notch. Con
/// el notch cerrado y sin aviso, solo sobre su forma final: lo que queda de un
/// aviso que se encoge no cuenta (si no, el notch se abriría bajo un puntero
/// quieto tras Drink). Volver en menos de `REOPEN_S` a un notch que se cierra
/// sí cuenta (D78).
fn counts_as_entering(expanded: bool, peek: bool, since_left: f64, in_target: bool) -> bool {
    expanded || peek || since_left < REOPEN_S || in_target
}

/// Guarda `v` y dice si es noticia: el primer valor de una fuente no lo es
/// (es el de arrancar); los siguientes, sí (D98). El hilo de teclas solo
/// manda pulsaciones de Bloq Mayús y cambios de distribución dentro de una
/// misma ventana (`LayoutWatch`).
fn changed_after_first<T>(slot: &mut Option<T>, v: T) -> bool {
    slot.replace(v).is_some()
}

/// Al empezar a leer baterías, lo que contesta en este rato ya estaba.
const GEAR_SETTLE_S: f64 = 20.0;
/// Lo mismo al volver de suspensión: a un receptor que calla se le pregunta
/// cada 20 s.
const GEAR_RESUME_S: f64 = 30.0;

/// Si un cambio de brillo saca el HUD: no en los `BRIGHTNESS_QUIET_S`
/// siguientes a un cambio de cargador o a volver de suspensión, cuando lo
/// cambia Windows y no el usuario (D97).
fn brightness_news(now: f64, charger_changed_at: Option<f64>, resumed_at: Option<f64>) -> bool {
    !quiet(now, charger_changed_at, BRIGHTNESS_QUIET_S) && !quiet(now, resumed_at, BRIGHTNESS_QUIET_S)
}

/// El aviso de una noticia de la red: sin nombre al perderse; al volver, la
/// Wi-Fi (o "Ethernet", que pone el dibujo) (D95).
fn net_peek(news: NetNews, wifi: Option<String>) -> PeekKind {
    match news {
        NetNews::Lost => PeekKind::Network { online: false, name: None },
        NetNews::Back => PeekKind::Network { online: true, name: wifi },
    }
}

/// Cuánto esperar al vistazo `n` (desde 0) a la pantalla completa tras
/// esconderse: a 1, 3 y 6 s, y después nada (D93).
fn fullscreen_recheck_ms(n: u32) -> Option<u32> {
    [1000, 2000, 3000].get(n as usize).copied()
}

/// Si el reloj de frames sigue: con movimiento, o con frames ambientales
/// (el ecualizador) salvo escondido por una pantalla completa (D93).
fn clock_active(moving: bool, ambient: bool, fullscreen: bool) -> bool {
    moving || (ambient && !fullscreen)
}

/// Abierto o a pantalla completa: los recordatorios esperan y lo demás se
/// pierde (D88, D93).
fn blocked_by(expanded: bool, fullscreen: bool) -> bool {
    expanded || fullscreen
}

/// Qué hacer cuando termina una fase del Pomodoro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PomodoroAction {
    /// Sonar y abrirse 3 s (D47).
    Alert,
    /// A pantalla completa o con "No molestar": ni suena ni se abre hasta
    /// que acabe (D93).
    Defer,
}

fn pomodoro_on_phase_end(quiet: bool) -> PomodoroAction {
    if quiet {
        PomodoroAction::Defer
    } else {
        PomodoroAction::Alert
    }
}

/// Cuánto dura un aviso: 20 s un recordatorio (D52), 2,5 s uno del sistema, y los
/// de programas y ayudantes lo que diga el usuario.
fn peek_secs(kind: &PeekKind, notes: notchi_core::panels::NoteTime) -> f64 {
    if matches!(
        kind,
        PeekKind::Agent(_) | PeekKind::Note(_) | PeekKind::Download { .. } | PeekKind::Zip { .. } | PeekKind::Snip
    ) {
        notes.seconds()
    } else if matches!(kind, PeekKind::TaskTold { .. }) {
        notchi_core::scenes::REPLY_S + 0.15
    } else if matches!(kind, PeekKind::Updated | PeekKind::Update(_)) {
        UPDATE_PEEK_S
    } else if is_reminder(kind) {
        PEEK_S
    } else {
        SYSTEM_PEEK_S
    }
}

/// Cómo se anota un aviso del sistema en el log: sin nombres de aparatos
/// ni de redes.
fn system_log_name(kind: &PeekKind) -> &'static str {
    match kind {
        PeekKind::Charger { charging: true, .. } => "charger on",
        PeekKind::Charger { charging: false, .. } => "charger off",
        PeekKind::Agent(_) => "agent",
        PeekKind::Download { .. } => "download",
        PeekKind::Zip { .. } => "zip",
        PeekKind::Snip => "snip",
        PeekKind::Gear { .. } => "device connected",
        PeekKind::LowBattery { .. } => "low battery",
        PeekKind::Network { online: false, .. } => "network lost",
        PeekKind::Network { online: true, .. } => "network back",
        PeekKind::Water => "water",
        PeekKind::Task(_) => "task",
        PeekKind::TaskTold { done: true, .. } => "task done",
        PeekKind::TaskTold { .. } => "task snoozed",
        PeekKind::Appointment(_) => "appointment",
        PeekKind::PhaseOver => "phase over",
        PeekKind::TimerOver => "timer over",
        PeekKind::Move => "move",
        PeekKind::AskAutostart => "autostart question",
        PeekKind::Tour => "tour greeting",
        PeekKind::AskLinks => "AI helpers question",
        PeekKind::Update(_) => "new version",
        PeekKind::Updated => "what's new",
        PeekKind::Note(_) => "notification",
    }
}

/// Si el aviso es un recordatorio (agua o "Time's up"), con botones y cola.
fn is_reminder(kind: &PeekKind) -> bool {
    matches!(
        kind,
        PeekKind::Water
            | PeekKind::Task(_)
            | PeekKind::PhaseOver
            | PeekKind::TimerOver
            | PeekKind::Appointment(_)
            | PeekKind::Move
            | PeekKind::AskAutostart
            | PeekKind::Tour
            | PeekKind::AskLinks
    )
}

/// Quién manda un aviso, para "No molestar". El recorte y el zip los pidió el
/// usuario: nadie.
fn caller_of(kind: &PeekKind) -> Option<Caller> {
    Some(match kind {
        PeekKind::Snip | PeekKind::Zip { .. } | PeekKind::TaskTold { .. } => return None,
        PeekKind::Water | PeekKind::Task(_) | PeekKind::Appointment(_) | PeekKind::Move => Caller::Reminders,
        PeekKind::PhaseOver | PeekKind::TimerOver => Caller::Clock,
        PeekKind::Agent(_) => Caller::Helpers,
        PeekKind::Note(n) => note_caller(n),
        PeekKind::Charger { .. }
        | PeekKind::Gear { .. }
        | PeekKind::Network { .. }
        | PeekKind::LowBattery { .. }
        | PeekKind::Download { .. }
        | PeekKind::AskAutostart
        | PeekKind::Tour
        | PeekKind::AskLinks
        | PeekKind::Update(_)
        | PeekKind::Updated => Caller::Pc,
    })
}

/// El aviso de Windows de un ayudante de IA cuenta como suyo.
fn note_caller(n: &notchi_core::panels::Note) -> Caller {
    match notchi_core::agent::helper_of_app(&n.app_id) {
        Some(_) => Caller::Helpers,
        None => Caller::Programs,
    }
}

/// Con qué suena un aviso, si suena.
fn peek_chime(kind: &PeekKind) -> Option<Chime> {
    match kind {
        PeekKind::Water => Some(Chime::Water),
        PeekKind::Task(_) | PeekKind::Appointment(_) => Some(Chime::Task),
        PeekKind::Note(_) => Some(Chime::Note),
        _ => None,
    }
}

/// La página que abre un clic en un aviso fuera de sus botones.
fn peek_page(kind: &PeekKind) -> Option<PageKind> {
    match kind {
        PeekKind::Water => Some(PageKind::Water),
        PeekKind::Task(_) => Some(PageKind::Todo),
        PeekKind::PhaseOver | PeekKind::TimerOver => Some(PageKind::Pomodoro),
        PeekKind::Download { .. } | PeekKind::Zip { .. } => Some(PageKind::Shelf),
        PeekKind::Snip => Some(PageKind::Clipboard),
        PeekKind::Gear { .. } => Some(PageKind::Devices),
        _ => None,
    }
}

/// Si en el notch cerrado manda quien ha venido y no el reloj. Con la canción
/// a la vista, los ayudantes van a su lado: no se les pone delante el modo de
/// reposo. La mascota que viene sola cuando uno se ausenta (`st.mascot`) sí
/// entra, y un vídeo no retiene a los ayudantes.
fn rests(st: &AppState) -> bool {
    let came = st.visits.showing().is_some() || !st.crowd.is_empty();
    st.mascot.is_some() || (came && !activities::closed_song_area(st))
}

/// Lo que el notch debe mostrar: abierto gana a un aviso; cerrado, el aviso
/// si hay uno.
#[allow(clippy::too_many_arguments)]
fn target_mode_for(
    expanded: bool,
    planner: bool,
    page: PageKind,
    lyrics_mode: bool,
    has_media: bool,
    peek: Option<&PeekKind>,
    hud: Option<&HudKind>,
    rest: bool,
) -> Mode {
    match (expanded, peek, hud) {
        (true, _, _) if planner => Mode::Planner,
        (true, _, _) => open_mode(page, lyrics_mode, has_media),
        (false, Some(k), _) => Mode::Peek(k.clone()),
        (false, None, Some(h)) => Mode::Hud(h.clone()),
        (false, None, None) if rest => Mode::Rest,
        (false, None, None) => Mode::Closed,
    }
}

/// Por qué se sale del reposo (D101).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestExit {
    /// El ratón o el teclado: la mascota saluda.
    Input,
    Open,
    Music,
    Setting,
    Fullscreen,
}

impl RestExit {
    fn label(self) -> &'static str {
        match self {
            RestExit::Input => "input",
            RestExit::Open => "open",
            RestExit::Music => "music",
            RestExit::Setting => "setting",
            RestExit::Fullscreen => "fullscreen",
        }
    }
}

/// Lo que obliga a salir del reposo, si algo lo hace (D101).
fn rest_exit_for(music_playing: bool, expanded: bool, fullscreen: bool, setting_off: bool) -> Option<RestExit> {
    if setting_off {
        Some(RestExit::Setting)
    } else if fullscreen {
        Some(RestExit::Fullscreen)
    } else if expanded {
        Some(RestExit::Open)
    } else if music_playing {
        Some(RestExit::Music)
    } else {
        None
    }
}

/// Segundos desde la última entrada de ratón o teclado (`GetLastInputInfo`).
fn idle_seconds() -> f64 {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0.0;
    }
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    now.wrapping_sub(info.dwTime) as f64 / 1000.0
}

/// Apunta (o quita) Raw Input del ratón (`usage` 2) o del teclado (6) en
/// `hwnd` con `RIDEV_INPUTSINK`, para saber de él sin estar delante. Devuelve
/// si lo consiguió.
fn raw_input_sink(hwnd: HWND, usage: u16, on: bool) -> bool {
    let (flags, target) = if on {
        (RIDEV_INPUTSINK, hwnd)
    } else {
        (RIDEV_REMOVE, HWND::default())
    };
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: flags,
        hwndTarget: target,
    };
    match unsafe { RegisterRawInputDevices(&[device], std::mem::size_of::<RAWINPUTDEVICE>() as u32) } {
        Ok(()) => true,
        Err(e) => {
            pwarn!("raw input: {} failed ({e})", if on { "register" } else { "remove" });
            false
        }
    }
}

/// El ritmo de los frames en vivo sin movimiento: 30 fps abierto (la barra
/// de progreso), [`MASCOT_FPS`] con la mascota (un parpadeo de 150 ms; son
/// ráfagas cortas) y el del ecualizador cerrado (D39, D101).
fn ambient_fps(expanded: bool, resting: bool, hz: f64) -> f64 {
    if expanded {
        30.0
    } else if resting {
        hz.min(MASCOT_FPS)
    } else {
        equalizer::FPS
    }
}

/// Si hubo entrada durante el reposo que Raw Input no trajo: la última es
/// de después de entrar (con medio segundo de margen) (D101).
fn missed_input(idle_s: f64, rested_for: f64) -> bool {
    idle_s + 0.5 < rested_for
}

/// De qué tipo es un HUD (para fundir dos del mismo tipo en uno).
fn hud_tag(k: &HudKind) -> HudTag {
    match k {
        HudKind::Volume { .. } => HudTag::Volume,
        HudKind::Brightness(_) => HudTag::Brightness,
        HudKind::CapsLock(_) => HudTag::CapsLock,
        HudKind::NumLock(_) => HudTag::NumLock,
        HudKind::Airplane(_) => HudTag::Airplane,
        HudKind::Language { .. } => HudTag::Language,
        HudKind::Did(_) => HudTag::Did,
    }
}

/// Si un HUD está encendido en los ajustes (D105).
fn hud_allowed(k: &HudKind, s: &Settings) -> bool {
    match k {
        HudKind::Volume { .. } => s.huds.volume,
        HudKind::Brightness(_) => s.huds.brightness,
        HudKind::CapsLock(_) => s.huds.caps_lock,
        HudKind::NumLock(_) => s.huds.num_lock,
        HudKind::Airplane(_) => s.huds.airplane,
        HudKind::Language { .. } => s.huds.language,
        HudKind::Did(_) => true,
    }
}

/// Si las descargas van solas al Estante: con su página encendida.
fn shelf_takes_downloads(s: &Settings) -> bool {
    s.pages.shelf && s.shelf_downloads
}

/// Una descarga nueva, contando también las que aún esperaban a decirse.
fn with_before(new: PeekKind, before: Option<PeekKind>) -> PeekKind {
    match (new, before) {
        (PeekKind::Download { name, more, kept }, Some(PeekKind::Download { more: old, kept: was, .. })) if kept == was => {
            PeekKind::Download {
                name,
                more: more + old + 1,
                kept,
            }
        }
        (new, _) => new,
    }
}

/// Si un aviso está encendido en los ajustes: los del sistema por su
/// interruptor; los recordatorios, por su página y su opción (D105).
fn system_peek_allowed(k: &PeekKind, s: &Settings) -> bool {
    match k {
        PeekKind::Charger { .. } => s.notices.charger,
        PeekKind::Gear { kind, .. } => s.notices.gear.wants(*kind == notchi_core::devices::DeviceKind::Headset),
        PeekKind::Agent(n) => n.kind.allowed(&s.agents),
        PeekKind::LowBattery { .. } => s.devices.enabled && s.devices.low_alert,
        PeekKind::Network { .. } => s.notices.network,
        PeekKind::Water => s.pages.water && s.water.reminders,
        PeekKind::Task(_) => s.pages.todo && s.todo.alerts,
        PeekKind::PhaseOver | PeekKind::TimerOver => s.pages.pomodoro && s.pomodoro.open_on_end,
        PeekKind::Appointment(_) => s.appointment_notice > 0,
        PeekKind::Move => s.moves.on,
        PeekKind::Download { .. } => shelf_takes_downloads(s),
        PeekKind::Zip { .. } | PeekKind::TaskTold { .. } => true,
        PeekKind::Snip => s.snip_notice && s.pages.clipboard && s.clip_images,
        PeekKind::AskAutostart | PeekKind::Tour | PeekKind::AskLinks => true,
        PeekKind::Update(_) => s.update_check,
        PeekKind::Updated => true,
        PeekKind::Note(_) => s.windows_notes,
    }
}

/// Los ajustes que enseña la ventana: los de la app, con "Start with
/// Windows" como está de verdad en la clave Run (`autostart`, si ya se leyó).
fn shown_settings(s: &Settings, autostart: Option<bool>) -> Settings {
    let mut shown = s.clone();
    if let Some(on) = autostart {
        shown.autostart = on;
    }
    shown
}

/// Lo que cambia al pasar de unos ajustes a otros (D105).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Effects {
    /// La página actual se apagó: el notch pasa a esta.
    page_moves_to: Option<PageKind>,
    monitor_changed: bool,
    scale_changed: bool,
    /// Se apagó el Pomodoro: la cuenta se para.
    pomodoro_stop: bool,
    /// To-do o sus avisos se apagaron: los "Time's up" en cola se van.
    task_alerts_off: bool,
    /// Los medios dejan de hacer falta: la sesión de música se olvida.
    media_off: bool,
}

fn settings_effects(old: &Settings, new: &Settings, page: PageKind) -> Effects {
    let next = pages::next_enabled_page(page, &new.pages);
    Effects {
        page_moves_to: (next != page).then_some(next),
        monitor_changed: old.monitor != new.monitor,
        scale_changed: old.scale != new.scale,
        pomodoro_stop: old.pages.pomodoro && !new.pages.pomodoro,
        task_alerts_off: (old.pages.todo && old.todo.alerts) && !(new.pages.todo && new.todo.alerts),
        media_off: needs(old).media && !needs(new).media,
    }
}

/// Los campos de primer nivel que cambiaron, para el log (sin valores).
fn changed_fields(old: &Settings, new: &Settings) -> Vec<String> {
    let (a, b) = (
        serde_json::to_value(old).unwrap_or_default(),
        serde_json::to_value(new).unwrap_or_default(),
    );
    match (a, b) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            b.iter().filter(|(k, v)| a.get(*k) != Some(v)).map(|(k, _)| k.clone()).collect()
        }
        _ => Vec::new(),
    }
}

/// Mezcla `patch` sobre `base`: los objetos se mezclan campo a campo, lo
/// demás se sustituye.
fn merge_json(base: &mut serde_json::Value, patch: serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                merge_json(b.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (b, p) => *b = p,
    }
}

/// Cómo se anota un HUD en el log (`hud: …`).
fn hud_log(k: &HudKind) -> String {
    match k {
        HudKind::Volume { muted: true, .. } => "volume mute".to_string(),
        HudKind::Volume { level, .. } => format!("volume {level}"),
        HudKind::Brightness(n) => format!("brightness {n}"),
        HudKind::CapsLock(on) => format!("caps {}", if *on { "on" } else { "off" }),
        HudKind::NumLock(on) => format!("num {}", if *on { "on" } else { "off" }),
        HudKind::Airplane(on) => format!("airplane {}", if *on { "on" } else { "off" }),
        HudKind::Language { short, .. } => format!("language {short}"),
        HudKind::Did(d) => format!("{d:?}"),
    }
}

/// El modo abierto para `page`: Letras (520 dp) solo en Música, con el
/// modo activado y una sesión de música; si no, la página a 420 dp.
/// Si un clic derecho sobre el notch hace lo suyo (minimalista u otra
/// pantalla): no mientras se escribe en un campo ni con el planificador
/// abierto, donde un clic de más cerraría lo que se está haciendo.
fn right_click_acts(text_focus: bool, planner_open: bool) -> bool {
    !text_focus && !planner_open
}

/// Los modos que pueden llevar la fila de la barra de tareas.
fn has_row(m: &Mode) -> bool {
    matches!(m, Mode::Open(_) | Mode::Panel(_))
}

/// La página desde la que la rueda cambia de página: una página abierta o,
/// con la letra desplegada, Música. Ninguna con el notch cerrado, un aviso,
/// un HUD o el planificador.
fn wheel_page(m: &Mode) -> Option<PageKind> {
    match m {
        Mode::Open(p) => Some(*p),
        Mode::Lyrics => Some(PageKind::Music),
        _ => None,
    }
}

/// Si de `from` a `to` se pasa de una página a otra, y si es avanzando en el
/// orden del usuario. Abrir la letra es seguir en Música: no se desliza.
fn slide_forward(from: &Mode, to: &Mode, toggles: &notchi_core::settings::PageToggles) -> Option<bool> {
    if let (Mode::Panel(a), Mode::Panel(b)) = (from, to) {
        return b.is_after(*a);
    }
    if let (Mode::Open(_) | Mode::Lyrics | Mode::Panel(_), Mode::Tour(_)) = (from, to) {
        return Some(true);
    }
    if let Mode::Tour(a) = from {
        // Al acabar entra la página, como una más.
        return match to {
            Mode::Tour(b) => Some(b > a),
            to => wheel_page(to).map(|_| true),
        };
    }
    let (a, b) = (wheel_page(from)?, wheel_page(to)?);
    if a == b {
        return None;
    }
    let pages = pages::enabled_pages(toggles);
    let at = |p: PageKind| pages.iter().position(|k| *k == p);
    // La que se acaba de apagar en Ajustes ya no está: entra la siguiente.
    Some(at(a).zip(at(b)).is_none_or(|(a, b)| is_forward(a, b, pages.len())))
}

/// Si un frame con movimiento despierta la GPU soltada (O11): solo abierto,
/// con el puntero encima (que la precalienta antes de abrir, D25) o con el
/// planificador; lo que anuncia el sistema en el notch cerrado, no.
fn gpu_wanted_for_motion(expanded: bool, hovering: bool, planner: bool) -> bool {
    expanded || hovering || planner
}

/// Huella FNV-1a de 64 bits: para saber si unos bytes ya se guardaron (O16).
fn fnv64(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

fn open_mode(page: PageKind, lyrics_mode: bool, has_media: bool) -> Mode {
    if page == PageKind::Music && lyrics_mode && has_media {
        Mode::Lyrics
    } else {
        Mode::Open(page)
    }
}

/// El dispositivo GPU puede soltarse: el notch está cerrado (o en reposo) y
/// nada anima (`parked`). Abierto, o animando, el GPU se queda; con el
/// cristal en marcha también, porque sin GPU no hay cristal (D113).
/// Si el Pomodoro arranca solo con la app: con su página encendida (D126).
fn launch_starts_pomodoro(s: &Settings) -> bool {
    s.pages.pomodoro && s.pomodoro.start_on_launch
}

/// El reposo largo: la mascota dormida. El cristal se congela y la GPU puede
/// soltarse (O23); respira sobre el cristal congelado.
fn deep_rest(m: Option<&Mascot>, now: f64) -> bool {
    m.is_some_and(|m| m.asleep(now))
}

/// La tinta oscura (D133): el último cristal era claro y lo que se ve es
/// cristal, vivo o el congelado (también al despertar, hasta que llega el
/// primer cristal vivo). Si no, el ahumado con la tinta blanca.
fn ink_is_dark(last_dark: bool, glass_ready: bool, frozen_shown: bool) -> bool {
    last_dark && (glass_ready || frozen_shown)
}

/// El cristal se congela: en el reposo largo, si el usuario lo deja (D134).
fn glass_frozen(prefs: &GlassPrefs, m: Option<&Mascot>, now: f64) -> bool {
    prefs.freeze_in_rest && deep_rest(m, now)
}

fn gpu_idle_due(mode: &Mode, parked: bool, glass: bool) -> bool {
    parked && !glass && matches!(mode, Mode::Closed | Mode::Rest)
}

/// Las capturas de prueba del cristal (D113): solo con `STABAR_SIMULATE=1`
/// y `STABAR_GLASS_CAPTURE=1` el notch vuelve a las capturas tras la
/// primera copia de la pantalla.
fn glass_capture_test(simulate: Option<&str>, capture: Option<&str>) -> bool {
    simulate == Some("1") && capture == Some("1")
}

#[cfg(test)]
mod cases;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::{HIT_MARGIN, MAX_SHOULDER};
    use crate::state::HudKind;
    use notchi_core::activity::HudTag;
    use notchi_core::sysnews::NetNews;

    const CX: f32 = 336.6;

    #[test]
    fn only_a_finished_drop_watches_what_went_out() {
        let items = [(1, r"C:\a.txt"), (2, r"E:\b.jpg"), (3, r"C:\c.txt")];
        let parsed = vec![r"C:\a.txt".to_string(), r"C:\c.txt".to_string()];
        // Soltado: solo lo que salió de verdad (E:\b.jpg no se pudo leer).
        assert_eq!(watched_after_drag(true, &parsed, &items), vec![1, 3]);
        // Cancelado con Escape o fallido: nada.
        assert!(watched_after_drag(false, &parsed, &items).is_empty());
        assert!(watched_after_drag(true, &[], &items).is_empty());
    }

    #[test]
    fn drag_skips_missing_and_dead_shares() {
        assert!(drag_skips(Some(&PathInfo::Missing), false));
        assert!(drag_skips(Some(&PathInfo::File(3)), true));
        assert!(drag_skips(None, true));
        assert!(!drag_skips(None, false));
        assert!(!drag_skips(Some(&PathInfo::Folder), false));
    }

    #[test]
    fn next_recheck_stops_after_a_minute() {
        assert_eq!(next_recheck(0.0), Some(1.0));
        assert_eq!(next_recheck(1.0), Some(4.0));
        assert_eq!(next_recheck(30.0), Some(30.0));
        assert_eq!(next_recheck(60.0), None);
        // Un temporizador que llega un poco antes no repite la misma comprobación.
        assert!(next_recheck(0.99).is_some_and(|s| s > 3.9));
    }

    #[test]
    fn accepts_drop_refuses_with_the_planner_open() {
        use notchi_core::shelf::DropVerdict::*;
        assert_eq!(accepts_drop(true, true, false, Keep(1)), (false, false));
        assert_eq!(accepts_drop(true, false, true, Keep(1)), (false, false));
        assert_eq!(accepts_drop(true, false, false, Full), (true, false));
        assert_eq!(accepts_drop(true, false, false, Room(2)), (true, false));
        assert_eq!(accepts_drop(true, false, false, Keep(3)), (true, true));
        assert_eq!(accepts_drop(true, false, false, Nothing), (false, false));
    }

    #[test]
    fn open_wins_over_peek() {
        let peek = PeekKind::Water;
        assert_eq!(
            target_mode_for(true, false, PageKind::Water, false, false, Some(&peek), None, false),
            Mode::Open(PageKind::Water)
        );
    }

    #[test]
    fn planner_wins_when_open() {
        let peek = PeekKind::Water;
        assert_eq!(
            target_mode_for(true, true, PageKind::Todo, false, false, None, None, false),
            Mode::Planner
        );
        assert_eq!(
            target_mode_for(true, true, PageKind::Todo, false, false, Some(&peek), None, false),
            Mode::Planner
        );
        assert_eq!(
            target_mode_for(true, false, PageKind::Todo, false, false, None, None, false),
            Mode::Open(PageKind::Todo)
        );
    }

    #[test]
    fn planner_size_fits_the_work_area() {
        let near = |(w, h): (f32, f32), (ew, eh): (f32, f32)| (w - ew).abs() < 0.1 && (h - eh).abs() < 0.1;
        assert_eq!(planner_size(1920.0, 1040.0), (760.0, 460.0));
        assert!(near(planner_size(910.0, 480.0), (760.0, 445.7)), "{:?}", planner_size(910.0, 480.0));
        assert!(near(planner_size(700.0, 400.0), (632.0, 369.5)), "{:?}", planner_size(700.0, 400.0));
        assert_eq!(planner_size(400.0, 200.0), (600.0, 360.0));
    }

    #[test]
    fn keep_big_surface_until_the_outline_settles() {
        assert!(keep_big_surface(true, true));
        assert!(keep_big_surface(true, false));
        assert!(keep_big_surface(false, false));
        assert!(!keep_big_surface(false, true));
    }

    #[test]
    fn peek_shows_while_closed() {
        let peek = PeekKind::Water;
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, Some(&peek), None, false),
            Mode::Peek(PeekKind::Water)
        );
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, None, false),
            Mode::Closed
        );
        let task = PeekKind::Task(3);
        assert_eq!(
            target_mode_for(false, false, PageKind::Todo, false, false, Some(&task), None, false),
            Mode::Peek(PeekKind::Task(3))
        );
    }

    #[test]
    fn a_stale_peek_timer_does_nothing() {
        // Un TIMER_PEEK reenviado tras abrirse el notch (o ya sin aviso) no
        // toca el puntero ni el notch (D78).
        assert_eq!(peek_expiry(false, false, true, true), PeekExpiry::Ignore);
        assert_eq!(peek_expiry(false, true, true, false), PeekExpiry::Ignore);
        assert_eq!(peek_expiry(false, false, false, false), PeekExpiry::Ignore);
    }

    #[test]
    fn a_peek_under_the_pointer_holds_and_one_away_ends() {
        assert_eq!(peek_expiry(true, false, true, false), PeekExpiry::Hold);
        assert_eq!(peek_expiry(true, false, true, true), PeekExpiry::Hold);
        assert_eq!(peek_expiry(true, false, false, false), PeekExpiry::End);
    }

    #[test]
    fn a_held_peek_gets_its_grace_when_the_pointer_leaves() {
        // Se sostenía y el puntero se fue: quedan PEEK_LEAVE_S antes de
        // caducar (D78).
        assert_eq!(peek_expiry(true, false, false, true), PeekExpiry::Grace);
    }

    #[test]
    fn a_mouse_move_resent_at_the_same_spot_is_not_a_move() {
        // Al terminar un aviso, Windows reenvía un WM_MOUSEMOVE donde ya
        // estaba el puntero: no es un movimiento y no abre el notch (D78).
        let at = Point::new(404.0, 25.0);
        assert!(!is_real_move(at, Some(at)));
        assert!(is_real_move(Point::new(396.0, 15.0), Some(at)));
        assert!(is_real_move(at, None));
    }

    #[test]
    fn a_pointer_over_what_a_closing_peek_leaves_does_not_enter() {
        // Cerrado, sin aviso y fuera de la forma final del notch: es lo que
        // queda de un aviso que se encoge (D78).
        assert!(!counts_as_entering(false, false, 10.0, false));
        assert!(counts_as_entering(false, false, 10.0, true));
        // Volver en menos de REOPEN_S a un notch que se cierra sí cuenta.
        assert!(counts_as_entering(false, false, 0.1, false));
        assert!(counts_as_entering(false, true, 10.0, false));
        assert!(counts_as_entering(true, false, 10.0, false));
    }

    #[test]
    fn peek_page_opens_the_right_page() {
        assert_eq!(peek_page(&PeekKind::Water), Some(PageKind::Water));
        assert_eq!(peek_page(&PeekKind::Task(3)), Some(PageKind::Todo));
        assert_eq!(peek_page(&PeekKind::PhaseOver), Some(PageKind::Pomodoro));
        assert_eq!(peek_page(&PeekKind::TimerOver), Some(PageKind::Pomodoro));
        let net = PeekKind::Network { online: true, name: None };
        assert_eq!(peek_page(&net), None);
        let charger = PeekKind::Charger {
            charging: true,
            percent: None,
        };
        assert_eq!(peek_page(&charger), None);
    }

    #[test]
    fn hud_shows_while_closed() {
        let hud = HudKind::Volume { level: 45, muted: false };
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, Some(&hud), false),
            Mode::Hud(hud.clone())
        );
        assert_eq!(
            target_mode_for(true, false, PageKind::Music, false, false, None, Some(&hud), false),
            Mode::Open(PageKind::Music)
        );
        assert_eq!(hud_tag(&hud), HudTag::Volume);
    }

    #[test]
    fn a_held_volume_key_is_one_hud() {
        // Cada evento de una tecla mantenida llega con el HUD a la vista.
        let showing = Showing::Hud(HudTag::Volume);
        for _ in 0..30 {
            assert_eq!(arrive(false, showing, Incoming::Hud(HudTag::Volume)), Verdict::Restart);
        }
    }

    #[test]
    fn a_hud_counts_as_closed_for_the_pointer() {
        // Con un HUD y sin aviso, el puntero entra en el notch como en el
        // cerrado: sobre la forma final sí, fuera de ella no (D92).
        assert!(counts_as_entering(false, false, 10.0, true));
        assert!(!counts_as_entering(false, false, 10.0, false));
    }

    #[test]
    fn fullscreen_blocks_like_an_open_notch() {
        assert!(blocked_by(true, false) && blocked_by(false, true) && !blocked_by(false, false));
        // A pantalla completa, un recordatorio espera y lo demás se pierde (D93).
        let blocked = blocked_by(false, true);
        assert_eq!(arrive(blocked, Showing::Nothing, Incoming::Reminder), Verdict::Wait);
        assert_eq!(arrive(blocked, Showing::Nothing, Incoming::System), Verdict::Drop);
        assert_eq!(arrive(blocked, Showing::Nothing, Incoming::Hud(HudTag::CapsLock)), Verdict::Drop);
    }

    #[test]
    fn do_not_disturb_knows_who_calls() {
        // Un recorte lo hace el usuario: nunca se calla.
        assert_eq!(caller_of(&PeekKind::Snip), None);
        assert_eq!(caller_of(&PeekKind::Task(1)), Some(Caller::Reminders));
        assert_eq!(caller_of(&PeekKind::PhaseOver), Some(Caller::Clock));
        assert_eq!(caller_of(&PeekKind::TimerOver), Some(Caller::Clock));
        assert_eq!(
            caller_of(&PeekKind::Charger {
                charging: true,
                percent: None
            }),
            Some(Caller::Pc)
        );
    }

    #[test]
    fn pomodoro_waits_out_the_fullscreen() {
        assert_eq!(pomodoro_on_phase_end(false), PomodoroAction::Alert);
        assert_eq!(pomodoro_on_phase_end(true), PomodoroAction::Defer);
    }

    #[test]
    fn network_news_becomes_the_right_peek() {
        assert_eq!(
            net_peek(NetNews::Lost, Some("TestNet".into())),
            PeekKind::Network { online: false, name: None }
        );
        assert_eq!(
            net_peek(NetNews::Back, Some("TestNet".into())),
            PeekKind::Network {
                online: true,
                name: Some("TestNet".into())
            }
        );
        assert_eq!(net_peek(NetNews::Back, None), PeekKind::Network { online: true, name: None });
    }

    #[test]
    fn gear_follows_its_setting_and_opens_devices() {
        use notchi_core::{devices::DeviceKind, settings::GearNews};
        let of = |kind| PeekKind::Gear {
            name: "X".into(),
            kind,
            battery: None,
        };
        let mut s = Settings::default();
        assert!(system_peek_allowed(&of(DeviceKind::Mouse), &s));
        s.notices.gear = GearNews::Audio;
        assert!(!system_peek_allowed(&of(DeviceKind::Mouse), &s));
        assert!(system_peek_allowed(&of(DeviceKind::Headset), &s));
        s.notices.gear = GearNews::Off;
        assert!(!system_peek_allowed(&of(DeviceKind::Headset), &s));
        assert_eq!(peek_page(&of(DeviceKind::Mouse)), Some(PageKind::Devices));
    }

    #[test]
    fn brightness_is_quiet_after_charger_or_resume() {
        assert!(!brightness_news(104.9, Some(100.0), None), "a 4,9 s del cargador");
        assert!(brightness_news(105.0, Some(100.0), None));
        assert!(!brightness_news(102.0, None, Some(100.0)), "a 2 s de volver de suspensión");
        assert!(brightness_news(50.0, None, None));
    }

    #[test]
    fn caps_and_language_become_huds() {
        // El primer valor de una fuente se guarda sin avisar; los demás sí.
        let mut caps = None;
        assert!(!changed_after_first(&mut caps, false));
        assert!(changed_after_first(&mut caps, true));
        assert!(changed_after_first(&mut caps, true), "Bloq Mayús pulsado avisa aunque ya estuviera");
        let mut lang = None;
        assert!(!changed_after_first(&mut lang, ("SPA".to_string(), "Spanish".to_string())));
        assert!(changed_after_first(&mut lang, ("ENG".to_string(), "US".to_string())));
    }

    #[test]
    fn fullscreen_is_looked_at_again_three_times() {
        // El estado del shell (`SHQueryUserNotificationState`) cambia sin
        // avisar: se vuelve a mirar a 1, 3 y 6 s de esconderse, y nada más.
        assert_eq!(fullscreen_recheck_ms(0), Some(1000));
        assert_eq!(fullscreen_recheck_ms(1), Some(2000));
        assert_eq!(fullscreen_recheck_ms(2), Some(3000));
        assert_eq!(fullscreen_recheck_ms(3), None);
    }

    #[test]
    fn nothing_ambient_draws_while_hidden_by_a_fullscreen() {
        // El ecualizador pide frames ambientales; escondido no se dibujan.
        assert!(clock_active(false, true, false));
        assert!(!clock_active(false, true, true));
        assert!(clock_active(true, false, true), "una animación de verdad termina");
        assert!(!clock_active(false, false, false));
    }

    #[test]
    fn rest_shows_only_when_closed_and_free() {
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, None, true),
            Mode::Rest
        );
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, None, false),
            Mode::Closed
        );
        assert_eq!(
            target_mode_for(true, false, PageKind::Music, false, false, None, None, true),
            Mode::Open(PageKind::Music)
        );
    }

    #[test]
    fn a_peek_in_rest_returns_to_rest() {
        let peek = PeekKind::Water;
        let hud = HudKind::CapsLock(true);
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, Some(&peek), None, true),
            Mode::Peek(peek.clone())
        );
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, Some(&hud), true),
            Mode::Hud(hud.clone())
        );
        assert_eq!(
            target_mode_for(false, false, PageKind::Music, false, false, None, None, true),
            Mode::Rest
        );
    }

    #[test]
    fn the_pomodoro_starts_at_launch_only_if_asked_and_its_page_is_on() {
        let mut s = Settings::default();
        assert!(!launch_starts_pomodoro(&s), "de serie, no");
        s.pomodoro.start_on_launch = true;
        assert!(launch_starts_pomodoro(&s));
        s.pages.pomodoro = false;
        assert!(!launch_starts_pomodoro(&s), "sin la página no hay Pomodoro");
    }

    #[test]
    fn the_mascot_blinks_at_thirty_fps() {
        // Un parpadeo de 150 ms a 8 fps (el ritmo del ecualizador) no se ve;
        // a 30 son 4-5 frames, y por software cuesta la mitad que a 60 (O47).
        assert_eq!(ambient_fps(false, true, 60.0), MASCOT_FPS);
        assert_eq!(ambient_fps(false, true, 144.0), MASCOT_FPS);
        assert_eq!(ambient_fps(false, true, 24.0), 24.0);
        assert_eq!(ambient_fps(false, false, 60.0), equalizer::FPS);
        assert_eq!(ambient_fps(true, false, 60.0), 30.0);
    }

    #[test]
    fn input_during_rest_is_noticed_even_without_raw_input() {
        // 30 s de reposo y la última entrada hace 5 s: hubo entrada que Raw
        // Input no trajo (una ventana elevada delante).
        assert!(missed_input(5.0, 30.0));
        assert!(!missed_input(30.5, 30.0), "sin entrada desde que empezó");
        assert!(!missed_input(29.5, 30.0), "medio segundo de margen");
    }

    #[test]
    fn music_ends_rest() {
        assert_eq!(rest_exit_for(true, false, false, false), Some(RestExit::Music));
        assert_eq!(rest_exit_for(false, true, false, false), Some(RestExit::Open));
        assert_eq!(rest_exit_for(false, false, true, false), Some(RestExit::Fullscreen));
        assert_eq!(rest_exit_for(false, false, false, true), Some(RestExit::Setting));
        assert_eq!(rest_exit_for(false, false, false, false), None);
    }

    #[test]
    fn system_peeks_last_two_and_a_half_seconds() {
        use notchi_core::panels::{Note, NoteTime};
        // Los de programas, lo que diga el usuario.
        for t in NoteTime::ALL {
            assert_eq!(peek_secs(&PeekKind::Note(Note::default()), t), t.seconds());
        }
        assert_eq!(peek_secs(&PeekKind::Updated, NoteTime::Brief), 6.0);
        let charger = PeekKind::Charger {
            charging: true,
            percent: Some(64),
        };
        assert_eq!(peek_secs(&charger, NoteTime::Long), 2.5);
        assert_eq!(peek_secs(&PeekKind::Water, NoteTime::Long), 20.0);
        assert_eq!(peek_secs(&PeekKind::Task(1), NoteTime::Long), 20.0);
        assert!(is_reminder(&PeekKind::Water) && is_reminder(&PeekKind::Task(1)));
        // La pregunta de arranque (D148) espera como un recordatorio y no
        // se apaga con ningún ajuste: solo se contesta.
        assert!(is_reminder(&PeekKind::AskAutostart));
        assert_eq!(peek_secs(&PeekKind::AskAutostart, NoteTime::Long), 20.0);
        assert!(system_peek_allowed(&PeekKind::AskAutostart, &Settings::default()));
        assert_eq!(peek_page(&PeekKind::AskAutostart), None);
        assert!(!is_reminder(&charger));
    }

    #[test]
    fn an_appointment_is_a_reminder_that_starts_off() {
        let k = PeekKind::Appointment(notchi_core::ical::Occurrence {
            day: Date::from_days(20_000),
            time: Some(900),
            title: "Dentist".into(),
            place: String::new(),
        });
        assert!(is_reminder(&k) && caller_of(&k) == Some(Caller::Reminders));
        assert!(!system_peek_allowed(&k, &Settings::default()));
        let on = Settings {
            appointment_notice: 10,
            ..Default::default()
        };
        assert!(system_peek_allowed(&k, &on));
        assert!(!format!("{k:?}").contains("Dentist"), "el nombre no llega al log");
    }

    #[test]
    fn the_pomodoro_timer_is_rearmed_only_when_its_due_time_moves() {
        assert!(same_due(None, None));
        assert!(same_due(Some(100.0), Some(100.01)));
        assert!(!same_due(Some(100.0), Some(101.0)));
        assert!(!same_due(Some(100.0), None));
    }

    #[test]
    fn a_count_wakes_the_notch_only_where_it_is_seen() {
        let music = PageKind::Music;
        let page = Mode::Open(PageKind::Pomodoro);
        assert_eq!(clocks_seen(&page, false, true), Seen::Page);
        assert_eq!(clocks_seen(&page, true, false), Seen::Nowhere, "tapado");
        assert_eq!(clocks_seen(&Mode::Closed, false, false), Seen::Closed);
        assert_eq!(clocks_seen(&Mode::Closed, true, false), Seen::Nowhere, "tapado");
        assert_eq!(clocks_seen(&Mode::Closed, false, true), Seen::Nowhere, "sin la hora");
        for mode in [
            Mode::Open(music),
            Mode::Rest,
            Mode::Planner,
            Mode::Panel(notchi_core::panels::Kind::Calendar),
            Mode::Peek(PeekKind::Water),
            Mode::Hud(HudKind::CapsLock(true)),
        ] {
            assert_eq!(clocks_seen(&mode, false, false), Seen::Nowhere, "{mode:?}");
        }
    }

    #[test]
    fn pomodoro_timer_ms_rounds_up_past_the_boundary() {
        assert_eq!(pomodoro_timer_ms(None), None);
        assert_eq!(pomodoro_timer_ms(Some(0.2)), Some(205));
        assert_eq!(pomodoro_timer_ms(Some(1500.0)), Some(1_500_005));
    }

    #[test]
    fn right_click_acts_unless_busy() {
        assert!(right_click_acts(false, false));
        assert!(!right_click_acts(true, false));
        assert!(!right_click_acts(false, true));
    }

    #[test]
    fn the_wheel_changes_page_from_the_lyrics_too() {
        assert_eq!(wheel_page(&Mode::Open(PageKind::Water)), Some(PageKind::Water));
        assert_eq!(wheel_page(&Mode::Lyrics), Some(PageKind::Music));
        assert_eq!(wheel_page(&Mode::Closed), None);
        assert_eq!(wheel_page(&Mode::Planner), None);
    }

    #[test]
    fn system_news_on_the_closed_notch_do_not_wake_the_gpu() {
        assert!(
            !gpu_wanted_for_motion(false, false, false),
            "un HUD o un aviso con el notch cerrado"
        );
        assert!(gpu_wanted_for_motion(false, true, false), "el puntero encima la precalienta");
        assert!(gpu_wanted_for_motion(true, false, false));
        assert!(gpu_wanted_for_motion(false, false, true));
    }

    #[test]
    fn identical_saves_share_their_fingerprint() {
        assert_eq!(fnv64(b"{\"version\":5}"), fnv64(b"{\"version\":5}"));
        assert_ne!(fnv64(b"{\"version\":5}"), fnv64(b"{\"version\":6}"));
    }

    #[test]
    fn lyrics_mode_widens_only_with_music() {
        assert_eq!(open_mode(PageKind::Music, true, true), Mode::Lyrics);
        assert_eq!(open_mode(PageKind::Music, true, false), Mode::Open(PageKind::Music));
        assert_eq!(open_mode(PageKind::Music, false, true), Mode::Open(PageKind::Music));
        assert_eq!(open_mode(PageKind::Water, true, true), Mode::Open(PageKind::Water));
    }

    #[test]
    fn glass_capture_tests_need_both_switches() {
        assert!(glass_capture_test(Some("1"), Some("1")));
        assert!(!glass_capture_test(None, Some("1")), "sin STABAR_SIMULATE no se lee");
        assert!(!glass_capture_test(Some("1"), None));
        assert!(!glass_capture_test(Some("1"), Some("0")));
    }

    #[test]
    fn waking_over_frozen_light_glass_keeps_dark_ink() {
        // Al despertar, hasta que llega el primer cristal vivo se sigue viendo
        // el congelado (claro): la tinta sigue oscura.
        assert!(ink_is_dark(true, false, true));
        // Sin cristal ni congelado a la vista: el ahumado, con tinta blanca.
        assert!(!ink_is_dark(true, false, false));
        assert!(ink_is_dark(true, true, false));
        assert!(!ink_is_dark(false, true, true));
    }

    #[test]
    fn glass_live_respects_freeze_pref() {
        use notchi_core::glass_prefs::GlassPrefs;
        let m = Mascot::new(0.0, 7, 60.0);
        let mut p = GlassPrefs::defaults(notchi_core::settings::Style::Liquid);
        assert!(glass_frozen(&p, Some(&m), 120.0), "dormida: congelado, como siempre");
        assert!(!glass_frozen(&p, Some(&m), 5.0), "despierta: vivo");
        p.freeze_in_rest = false;
        assert!(!glass_frozen(&p, Some(&m), 120.0), "sin congelar: vivo aunque duerma");
    }

    #[test]
    fn gpu_idle_timer_arms_only_when_closed_and_parked() {
        assert!(gpu_idle_due(&Mode::Closed, true, false));
        // Con la mascota dormida el cristal no retiene la GPU (O23).
        let m = Mascot::new(0.0, 7, 60.0);
        assert!(!deep_rest(Some(&m), 5.0), "despierta, parpadea");
        assert!(deep_rest(Some(&m), 120.0), "dormida y quieta");
        let mut greeting = m.clone();
        greeting.greet(120.0);
        assert!(!deep_rest(Some(&greeting), 120.1), "saludando vuelve el cristal vivo");
        assert!(!deep_rest(None, 120.0));
        assert!(gpu_idle_due(&Mode::Rest, true, false));
        assert!(!gpu_idle_due(&Mode::Open(PageKind::Music), true, false));
        assert!(!gpu_idle_due(&Mode::Closed, false, false));
        // Con el cristal en marcha la GPU se queda (D113).
        assert!(!gpu_idle_due(&Mode::Closed, true, true));
    }

    #[test]
    fn geometry_follows_the_spec() {
        let st = AppState::new(Settings::default(), Store::default());
        assert_eq!(geom_for_mode(&Mode::Closed, &st, false), Geom::new(150.0, 30.0, 14.0));
        assert_eq!((aside_geom(false).h, aside_geom(true).h), (3.0, 0.0));
        assert_eq!(geom_for_mode(&Mode::Planner, &st, false), Geom::new(760.0, 460.0, 32.0));
        assert_eq!(
            geom_for_mode(&Mode::Open(PageKind::Music), &st, false),
            Geom::new(420.0, 140.0, 32.0)
        );
        assert_eq!(geom_for_mode(&Mode::Lyrics, &st, false), Geom::new(520.0, 140.0, 32.0));
        assert_eq!(
            geom_for_mode(&Mode::Hud(HudKind::CapsLock(true)), &st, false),
            Geom::new(220.0, 36.0, 16.0)
        );
        let charger = PeekKind::Charger {
            charging: true,
            percent: None,
        };
        assert_eq!(geom_for_mode(&Mode::Peek(charger), &st, false), Geom::new(310.0, 60.0, 19.0));
        assert_eq!(geom_for_mode(&Mode::Closed, &st, true), Geom::new(162.0, 34.0, 16.0));
        let mut minimal = AppState::new(Settings::default(), Store::default());
        minimal.settings.minimal = true;
        assert_eq!(geom_for_mode(&Mode::Closed, &minimal, true), Geom::new(150.0, 6.0, 3.0));
        // Escondido, nada; con un aviso, su tamaño de siempre.
        minimal.settings.closed_hidden = true;
        assert_eq!(geom_for_mode(&Mode::Closed, &minimal, true), Geom::new(150.0, 0.0, 0.0));
        assert_eq!(geom_for_mode(&Mode::Peek(PeekKind::Water), &minimal, false).h, 60.0);
        minimal.settings.minimal = false;
        assert_eq!(geom_for_mode(&Mode::Closed, &minimal, false).h, 30.0);
    }

    #[test]
    fn a_hidden_notch_still_feels_the_pointer_at_the_edge() {
        let mut i = Island::new(Geom::new(150.0, 30.0, 14.0));
        i.snap(Geom::new(150.0, 0.0, 0.0));
        assert_eq!(i.current().h, 0.0);
        let m = hit_mask_for(&i, CX, false);
        assert!(m.contains(Point::new(CX, 0.0)) && m.contains(Point::new(CX + 70.0, 2.0)));
        assert!(!m.contains(Point::new(CX, 4.0)) && !m.contains(Point::new(CX + 90.0, 0.0)));
    }

    #[test]
    fn closed_mask_is_the_notch_and_open_mask_the_canvas() {
        let mut i = Island::new(Geom::new(150.0, 30.0, 14.0));
        i.snap(Geom::new(150.0, 30.0, 14.0));
        let body = i.body_rect_at(CX);
        assert_eq!(
            hit_mask_for(&i, CX, false),
            HitMask {
                rect: None,
                notch: Some((body, 14.0, 10.0))
            }
        );
        assert_eq!(
            hit_mask_for(&i, CX, true),
            HitMask {
                rect: Some(i.canvas_rect_at(CX)),
                notch: None
            }
        );
        let m = hit_mask_for(&i, CX, false);
        assert!(m.contains(Point::new(CX, 15.0)) && !m.contains(Point::new(CX, 31.0)));
        assert!(!m.contains(Point::new(CX - 75.0 - 11.0, 0.5)), "past the shoulder");
    }

    #[test]
    fn surface_is_centred_on_whole_pixels() {
        let i = Island::new(Geom::new(150.0, 30.0, 14.0));
        for s in [1.0, 1.25, 1.5, 2.0] {
            for mon_w in [1920, 1366, 2560, 3841] {
                for (bw, bh) in [(520.0, 140.0), (760.0, 460.0)] {
                    let (w, h) = surface_size(&i, bw, bh, s, mon_w);
                    assert_eq!((mon_w - w) % 2, 0, "{bw}x{bh} at scale {s} on {mon_w}");
                    assert!(w as f32 >= (bw * OVERSHOOT + 2.0 * (MAX_SHOULDER + HIT_MARGIN)) * s);
                    assert_eq!(h, ((bh * OVERSHOOT + HIT_MARGIN) * s).ceil() as i32);
                }
            }
        }
    }

    #[test]
    fn keys_map_to_edits() {
        use notchi_core::textedit::Motion;
        assert_eq!(map_key(VK_LEFT, false, true), Some(KeyInput::Move(Motion::Left, true)));
        assert_eq!(map_key(VK_HOME, false, false), Some(KeyInput::Move(Motion::Home, false)));
        assert_eq!(map_key(VIRTUAL_KEY(0x41), true, false), Some(KeyInput::SelectAll));
        assert_eq!(map_key(VIRTUAL_KEY(0x43), true, false), Some(KeyInput::Copy));
        assert_eq!(map_key(VIRTUAL_KEY(0x58), true, true), Some(KeyInput::Cut));
        assert_eq!(map_key(VIRTUAL_KEY(0x41), false, false), None);
        assert_eq!(map_key(VK_RETURN, false, false), Some(KeyInput::Enter));
    }

    #[test]
    fn paste_needs_a_focused_field() {
        assert!(wants_paste(VIRTUAL_KEY(0x56), true, true));
        assert!(!wants_paste(VIRTUAL_KEY(0x56), true, false));
        assert!(!wants_paste(VIRTUAL_KEY(0x56), false, true));
        assert!(!wants_paste(VIRTUAL_KEY(0x43), true, true));
    }

    #[test]
    fn press_mods_reads_ctrl_and_shift() {
        use windows::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_SHIFT};
        assert_eq!(press_mods((MK_LBUTTON.0 | MK_CONTROL.0) as usize), (true, false));
        assert_eq!(press_mods((MK_LBUTTON.0 | MK_SHIFT.0) as usize), (false, true));
        assert_eq!(press_mods(MK_LBUTTON.0 as usize), (false, false));
    }

    #[test]
    fn press_on_a_field_keeps_the_keyboard() {
        assert!(!press_releases_focus(true, Some(CursorKind::Text)));
        assert!(press_releases_focus(true, Some(CursorKind::Hand)));
        assert!(press_releases_focus(true, None));
        assert!(!press_releases_focus(false, Some(CursorKind::Hand)));
    }

    #[test]
    fn only_page_changes_slide() {
        let p = notchi_core::settings::PageToggles::default();
        let open = Mode::Open;
        assert_eq!(slide_forward(&open(PageKind::Music), &open(PageKind::Pomodoro), &p), Some(true));
        assert_eq!(slide_forward(&open(PageKind::Pomodoro), &Mode::Lyrics, &p), Some(false));
        assert_eq!(
            slide_forward(&open(PageKind::Clipboard), &open(PageKind::Music), &p),
            Some(true),
            "da la vuelta"
        );
        assert_eq!(slide_forward(&open(PageKind::Music), &Mode::Lyrics, &p), None, "la misma página");
        assert_eq!(slide_forward(&Mode::Closed, &open(PageKind::Music), &p), None);
        assert_eq!(slide_forward(&open(PageKind::Todo), &Mode::Planner, &p), None);
        // Dispositivos está apagada de serie: entra la que toque, avanzando.
        assert_eq!(slide_forward(&open(PageKind::Devices), &open(PageKind::Music), &p), Some(true));
    }

    #[test]
    fn outgoing_content_holds_then_leaves() {
        assert_eq!(outgoing_left(0.0), 1.0);
        assert!(outgoing_left(OUTGOING_FADE / 2.0) > 0.4 && outgoing_left(OUTGOING_FADE / 2.0) < 0.6);
        assert_eq!(outgoing_left(OUTGOING_FADE), 0.0);
    }

    #[test]
    fn apply_settings_dismisses_what_was_turned_off() {
        let mut s = Settings::default();
        assert!(hud_allowed(&HudKind::Volume { level: 5, muted: false }, &s));
        s.huds.volume = false;
        assert!(!hud_allowed(&HudKind::Volume { level: 5, muted: false }, &s));
        assert!(hud_allowed(&HudKind::CapsLock(true), &s));
        s.notices.charger = false;
        assert!(!system_peek_allowed(
            &PeekKind::Charger {
                charging: true,
                percent: None
            },
            &s
        ));
        assert!(
            system_peek_allowed(&PeekKind::Water, &s),
            "los recordatorios no son avisos del sistema"
        );
        let old = Settings::default();
        let mut new = Settings::default();
        new.pages.water = false;
        assert_eq!(settings_effects(&old, &new, PageKind::Water).page_moves_to, Some(PageKind::Shelf));
        assert_eq!(settings_effects(&old, &new, PageKind::Music).page_moves_to, None);
        new.scale = 1.4;
        new.monitor = notchi_core::settings::MonitorChoice::Named("x".into());
        let e = settings_effects(&old, &new, PageKind::Music);
        assert!(e.scale_changed && e.monitor_changed && !e.pomodoro_stop);
    }

    #[test]
    fn turned_off_reminders_go_away() {
        let mut s = Settings::default();
        s.water.reminders = true;
        assert!(system_peek_allowed(&PeekKind::Water, &s));
        assert!(system_peek_allowed(&PeekKind::Task(1), &s));
        s.pages.water = false;
        s.todo.alerts = false;
        assert!(!system_peek_allowed(&PeekKind::Water, &s));
        assert!(!system_peek_allowed(&PeekKind::Task(1), &s));
        let mut t = Settings::default();
        t.pages.todo = false;
        assert!(!system_peek_allowed(&PeekKind::Task(1), &t));
        let e = settings_effects(&Settings::default(), &t, PageKind::Music);
        assert!(e.task_alerts_off);
        assert!(!settings_effects(&Settings::default(), &Settings::default(), PageKind::Music).task_alerts_off);
    }

    #[test]
    fn quick_presses_on_the_skip_buttons_all_count() {
        use crate::ui::wid;
        assert!(press_clicks(false, wid("music.next")));
        assert!(!press_clicks(true, wid("music.next")), "un doble clic es uno");
        assert!(press_clicks(true, wid("music.back")) && press_clicks(true, wid("music.forward")));
    }

    #[test]
    fn music_off_forgets_the_session() {
        let old = Settings::default();
        let mut new = Settings::default();
        new.pages.music = false;
        new.equalizer = false;
        new.closed_cover = false;
        new.closed_music = false;
        assert!(settings_effects(&old, &new, PageKind::Pomodoro).media_off);
        new.closed_music = true;
        assert!(
            !settings_effects(&old, &new, PageKind::Pomodoro).media_off,
            "el título de la canción sigue necesitando los medios"
        );
        new.closed_music = false;
        new.equalizer = true;
        assert!(
            !settings_effects(&old, &new, PageKind::Pomodoro).media_off,
            "el ecualizador sigue necesitando los medios"
        );
    }

    #[test]
    fn downloads_need_the_switch_and_the_page() {
        let mut s = Settings::default();
        assert!(shelf_takes_downloads(&s), "de serie");
        s.shelf_downloads = false;
        assert!(!shelf_takes_downloads(&s));
        s.shelf_downloads = true;
        s.pages.shelf = false;
        assert!(!shelf_takes_downloads(&s));
        let done = PeekKind::Download {
            name: "report.pdf".into(),
            more: 0,
            kept: true,
        };
        assert!(!system_peek_allowed(&done, &s));
        assert_eq!(peek_page(&done), Some(PageKind::Shelf));
    }

    #[test]
    fn downloads_that_waited_are_told_together() {
        let d = |name: &str, more, kept| PeekKind::Download {
            name: name.into(),
            more,
            kept,
        };
        assert_eq!(with_before(d("b.zip", 0, true), None), d("b.zip", 0, true));
        assert_eq!(with_before(d("b.zip", 1, true), Some(d("a.zip", 0, true))), d("b.zip", 2, true));
        assert_eq!(
            with_before(d("b.zip", 0, false), Some(d("a.zip", 0, true))),
            d("b.zip", 0, false),
            "la que no cupo no se suma a las guardadas"
        );
    }

    #[test]
    fn shelf_off_takes_no_drops() {
        use notchi_core::shelf::DropVerdict::*;
        assert_eq!(accepts_drop(false, false, false, Keep(1)), (false, false));
        assert_eq!(accepts_drop(true, false, false, Keep(1)), (true, true));
    }

    #[test]
    fn the_window_shows_the_real_autostart() {
        let s = Settings::default();
        assert!(s.autostart);
        assert!(!shown_settings(&s, Some(false)).autostart, "Windows (o el antivirus) no lo dejó");
        assert!(shown_settings(&s, None).autostart, "hasta leer la clave, lo de los ajustes");
    }

    #[test]
    fn turning_pomodoro_off_stops_it() {
        let old = Settings::default();
        let mut new = Settings::default();
        new.pages.pomodoro = false;
        assert!(settings_effects(&old, &new, PageKind::Music).pomodoro_stop);
    }
}
