//! Mensajes de los hilos de servicio al hilo de UI.
//!
//! Los servicios tienen un [`EventSink`]. `send` encola en un canal mpsc y
//! envía `WM_APP_EVENT` a la ventana del notch; el hilo de UI drena el canal.

use crate::gfx::Image;
use crate::state::{MediaSession, PowerState};
use notchi_core::lrc::Lyrics;
use notchi_core::timeline::Timeline;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_EVENT: u32 = WM_APP + 1;
pub const WM_APP_FRAME: u32 = WM_APP + 2;
pub const WM_APP_TRAY: u32 = WM_APP + 3;
pub const WM_APP_APPBAR: u32 = WM_APP + 4;
/// El dispositivo D3D11 que se creaba en otro hilo está listo (O30).
pub const WM_APP_GPU_READY: u32 = WM_APP + 5;
/// Una segunda instancia manda una orden a la ventana auxiliar (`wParam`:
/// `notchi_core::addon::Remote`, `lParam`: su versión; D141). Devuelve 1 si
/// esta instancia va a salir.
pub const WM_APP_REMOTE: u32 = WM_APP + 6;

/// Un HWND que puede cruzar hilos (solo para PostMessage).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendHwnd(pub isize);
unsafe impl Send for SendHwnd {}
unsafe impl Sync for SendHwnd {}

impl SendHwnd {
    pub fn new(h: HWND) -> Self {
        Self(h.0 as isize)
    }
    pub fn hwnd(self) -> HWND {
        HWND(self.0 as *mut core::ffi::c_void)
    }
}

#[derive(Clone)]
pub struct EventSink {
    tx: Sender<AppEvent>,
    hwnd: SendHwnd,
}

impl EventSink {
    pub fn new(tx: Sender<AppEvent>, hwnd: SendHwnd) -> Self {
        Self { tx, hwnd }
    }

    pub fn send(&self, ev: AppEvent) {
        if self.tx.send(ev).is_ok() {
            unsafe {
                let _ = PostMessageW(self.hwnd.hwnd(), WM_APP_EVENT, WPARAM(0), LPARAM(0));
            }
        }
    }

    #[allow(dead_code)] // usado por planes posteriores
    pub fn hwnd(&self) -> SendHwnd {
        self.hwnd
    }
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    Power(PowerState),
    /// Rusty Files escribió otro aspecto (`look.json`).
    RustyLook,
    /// El dock de Rusty Files escribió su `dock.json`.
    RustyRow,
    /// Una lectura del panel abierto, tras hacer `done` de lo que se pidió.
    Panel {
        news: notchi_core::panels::News,
        done: u32,
    },
    /// El icono de un programa (`None`: no tiene), para dibujarse a `px`
    /// píxeles de lado; 0, a cualquiera.
    AppIcon {
        key: String,
        px: u32,
        image: Option<crate::gfx::Image>,
    },
    /// La búsqueda de dispositivos `gen` cuenta algo.
    Nearby {
        gen: u32,
        news: notchi_core::nearby::News,
    },
    /// Una prueba abre este panel.
    SimPanel(notchi_core::panels::Kind),
    /// Una prueba dice si hay panel táctil.
    SimTouchpad(bool),
    /// Start with Windows está activado (true) o no, leído de la clave Run.
    Autostart(bool),
    /// La sesión multimedia cambió (None: nada suena). Cada informe trae los
    /// metadatos completos; la carátula llega aparte.
    Media(Option<MediaSession>),
    /// Los reproductores que hay y cuál se enseña.
    MediaPlayers(notchi_core::players::Players),
    /// Solo cambió la posición o el estado de reproducción.
    MediaTimeline {
        track_key: String,
        timeline: Timeline,
    },
    /// La carátula de `track_key` (None si no la hay o no se pudo decodificar).
    MediaArt {
        track_key: String,
        art: Option<Image>,
    },
    /// Resultado de la búsqueda de letra de `track_key`.
    Lyrics {
        track_key: String,
        result: LyricsResult,
    },
    /// Volumen maestro (0..=1) y silencio. `user` es false en el primer
    /// informe de un dispositivo (al arrancar o al cambiar el de por defecto):
    /// ese no saca el HUD (D92).
    Volume {
        level: f32,
        muted: bool,
        user: bool,
    },
    /// Descargas que acaban de terminar (sus rutas).
    Downloaded(Vec<String>),
    /// Lo que el trabajador del Shelf sabe de estas rutas (D84).
    ShelfStat(Vec<(String, notchi_core::shelf::PathInfo)>),
    /// La miniatura de una ruta del Shelf (None si no hay).
    ShelfThumb {
        path: String,
        image: Option<Image>,
    },
    /// El zip que se pidió en el Estante: su ruta, o que no pudo ser.
    Zipped(Option<String>),
    /// Se copió una imagen y ya está guardada como PNG con ese nombre.
    ClipImage {
        w: u32,
        h: u32,
        hash: u64,
        name: String,
    },
    /// Se copió una imagen que no se pudo guardar.
    ClipImageLost,
    /// Lo que se leyó en esa imagen copiada.
    ImageRead {
        id: u64,
        got: crate::services::ocr::Got,
    },
    /// Un recorte guardado en Capturas (su ruta), y si era para el Estante.
    SnipKept {
        path: Option<String>,
        shelf: bool,
    },
    /// Una lectura de batería de un dispositivo, nueva o cambiada (spec de
    /// dispositivos, 5.1).
    Device(notchi_core::devices::DeviceReading),
    /// Esa fuente ya no ve el dispositivo.
    DeviceGone {
        id: notchi_core::devices::DeviceId,
        source: notchi_core::devices::Source,
    },
    /// Un aparato Bluetooth se conectó o se desconectó;
    /// `audio` si es de sonido.
    Bluetooth {
        id: notchi_core::devices::DeviceId,
        kind: notchi_core::devices::DeviceKind,
        name: String,
        connected: bool,
        battery: Option<u8>,
        audio: bool,
    },
    /// Hay Internet (`online`) y, si es por Wi-Fi, el nombre de la red.
    Network {
        online: bool,
        wifi: Option<String>,
    },
    /// Quién usa ahora el micrófono y la cámara.
    InUse(notchi_core::panels::InUse),
    /// Cómo está el micrófono; `asked` si contesta a quien lo acaba de callar
    /// (o lo contrario).
    /// `news`: lo cambió otro, con una tecla del teclado o desde un programa.
    Microphone {
        news: bool,
        state: notchi_core::microphone::State,
        asked: bool,
    },
    /// Acabó el cambio del límite de carga; `ok` también si no se dio permiso.
    ChargeLimit {
        ok: bool,
    },
    /// El brillo de la pantalla (0..=100).
    Brightness(u8),
    /// Los ajustes en un archivo: cómo va, o lo que trae el elegido.
    SettingsFile(crate::services::settings_file::News),
    /// Se pulsó o se soltó una tecla que aparta el notch.
    /// Los avisos que guarda Windows cambiaron.
    Notes(notchi_core::panels::Notes),
    /// Acaba de llegar uno; la lista entera viene después.
    NewNote(notchi_core::panels::Note),
    /// Un toque de la tecla de Windows que es del notch.
    WinKey,
    AsideKey(bool),
    /// Y el botón lateral del ratón, pulsado sobre el notch.
    AsideButton(bool),
    /// El que lo fija apartado, pulsado.
    AsideLock,
    /// Se empieza a arrastrar algo desde un gestor de archivos, o se acaba.
    FileDrag(bool),
    /// Bloq Mayús tras una pulsación.
    CapsLock(bool),
    /// Bloq Num, igual.
    NumLock(bool),
    /// El modo avión de Windows; el primero, cómo está al arrancar.
    Airplane(bool),
    /// La distribución de teclado: nombre corto ("SPA") y el suyo ("Spanish").
    Language {
        short: String,
        layout: String,
    },
    /// Qué ayudantes de IA están conectados, y qué impidió cambiar el primero.
    AgentLinks {
        on: Vec<(notchi_core::agent_hooks::Helper, bool)>,
        problem: Option<notchi_core::agent::NoticeKind>,
    },
    /// Lo que llevan gastado los ayudantes de IA.
    AgentUsage(Vec<(notchi_core::agent_hooks::Helper, notchi_core::usage::Usage)>),
    /// Lo llena que quedó la conversación de uno al contestar, y sus límites.
    AgentTurn(notchi_core::agent_hooks::Helper, notchi_core::usage::Usage),
    /// Los ayudantes de IA que tienen su app abierta.
    AgentApps(Vec<notchi_core::agent_hooks::Helper>),
    /// Cómo se llaman algunas de sus sesiones.
    SessionNames(Vec<(notchi_core::agent::Who, u64, String)>),
    /// Una ventana a pantalla completa cubre el monitor del notch (o dejó de).
    Fullscreen(bool),
    /// Otra ventana pasó a primer plano en un monitor sin pantalla completa.
    Foreground,
    /// Con el notch siguiendo a la ventana activa: puede estar en otra pantalla.
    WorkMoved,
    /// Solo pruebas: la pantalla principal partida en dos, con estos ppp a la
    /// derecha (0, entera), y en cuál está el usuario (1 o 2; sin decir, donde
    /// esté de verdad).
    SimScreens {
        dpi: u32,
        on: Option<usize>,
    },
    /// El PC volvió de suspensión.
    Resumed,
    /// Cuántos segundos faltan para preguntar por una versión nueva.
    UpdateDue(u64),
    /// Es la primera vez que corre esta versión.
    Updated,
    /// La actualización que se pidió va por otro paso.
    UpdateStep,
    /// Lo que dijo GitHub (`None`: no se pudo saber), la última versión de la
    /// que ya se avisó y si la pregunta la pidió el usuario.
    Update {
        found: Option<notchi_core::update::Version>,
        told: String,
        manual: bool,
    },
    /// Solo pruebas: ha salido una versión, y cuánto se lleva bajado.
    SimUpdate(notchi_core::update::Version, Option<u8>),
    /// Los calendarios apuntados cambiaron, o cómo les va.
    Calendars,
    /// Las citas que vienen, para el aviso de antes.
    Upcoming(Vec<notchi_core::appointments::Upcoming>),
    /// Solo pruebas: el aviso de una cita.
    SimAppointment(notchi_core::ical::Occurrence),
    /// Solo pruebas: el aviso de moverse.
    SimMove,
    /// Una descarga que llegó al Estante, o que no cupo (solo su aviso).
    SimDownload {
        name: String,
        kept: bool,
    },
    /// El aviso de beber agua.
    SimWater,
    /// (Simulado) El aviso de una tarea (su id).
    SimTask(u64),
    /// Lo mismo al acabarse una fase del Pomodoro, o el temporizador.
    SimRang(notchi_core::stopclock::Choice),
    /// (Simulado) Archivos sobre el notch, o recién soltados.
    SimDrop(bool),
    /// Solo pruebas: un recorte de pantalla, de este archivo.
    SimSnip(std::path::PathBuf),
    /// Solo en pruebas (`STABAR_SIMULATE`): la pregunta de arranque con
    /// Windows de un complemento (D148), sin mirar la clave Run.
    SimAskAutostart,
    /// La visita guiada, pedida en Ajustes.
    TakeTour,
    /// La guía de la ventana de ajustes acabó, o se dejó.
    GuideDone,
    /// Solo pruebas: esa guía, en este paso (del 1 al 4).
    SimGuide(usize),
    /// Escape, mientras se ve la visita (el notch no tiene el teclado).
    Escape,
    /// Solo pruebas: que también oscurezcan la pantalla.
    SimDim(bool),
    /// Solo pruebas: la visita en este paso (1, el saludo), con estos
    /// ayudantes de IA fingidos y por esta parte del paso (1, el principio).
    SimTour(usize, notchi_core::agent_hooks::Links, usize),
    /// Los que Notchi tenía conectados, están en este PC y aquí no lo están.
    NotchiLinks(notchi_core::agent_hooks::Links),
    /// Solo pruebas: una visita de la mascota.
    SimVisit(notchi_core::visit::Moment),
    /// La copia de la pantalla del cristal tiene píxeles nuevos (o se paró)
    /// (D113).
    Backdrop,
    /// Solo pruebas (D90): un trozo de ajustes que se mezcla sobre los de
    /// ahora y pasa por `App::apply_settings`, como lo que cambia la ventana.
    SimSettings(serde_json::Value),
}

/// Lo que el servicio de letras encontró.
#[derive(Clone, Debug)]
pub enum LyricsResult {
    Found { lyrics: Lyrics, source: String },
    Instrumental,
    NotFound,
    Error(String),
}
