//! Lo que las páginas y el menú piden a la app; `app.rs` los ejecuta tras cada frame.

use crate::pages::PageKind;
use notchi_core::datetime::Date;
use notchi_core::pomodoro::Phase;
use notchi_core::todo::{ListColor, Repeat};

/// Órdenes al reproductor activo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
    /// Saltar a esta posición, en segundos.
    Seek(f64),
    /// Que el notch enseñe el reproductor siguiente; a ellos no se les dice nada.
    NextPlayer,
}

/// Órdenes de la visita guiada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TourCmd {
    Begin,
    /// Saltar o Hecho.
    End,
    /// Al paso siguiente, hecho o no, o a la elección anterior.
    Turn(bool),
    /// Se pulsó el icono de una página.
    Jumped,
    /// Que la mascota haga el recorte.
    Snap,
    /// Si la fila de la barra de tareas se queda.
    Keep(bool),
    Face(notchi_core::settings::MascotKind),
    /// Conectar o desconectar un ayudante de IA.
    Link(notchi_core::agent_hooks::Helper, bool),
    /// Si arranca con Windows.
    Startup(bool),
}

/// Órdenes al Pomodoro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PomodoroCmd {
    /// Arrancar o pausar.
    Toggle,
    /// Volver al principio de la fase actual, parado.
    Reset,
    /// Cambiar a esta fase, parada.
    SetPhase(Phase),
    /// Dejar el descanso y ponerse a trabajar.
    SkipBreak,
}

/// Órdenes al temporizador suelto y al cronómetro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClockCmd {
    /// Arrancar o pausar.
    ToggleTimer,
    ResetTimer,
    /// Estos minutos más, cuando ya ha sonado.
    Snooze(u32),
    /// Cuánto dura, en minutos.
    SetMinutes(u32),
    /// La rueda sobre su número, en muescas.
    Turn(f32),
    ToggleWatch,
    ResetWatch,
}

/// Órdenes sobre las tareas (`data.json`, `store.todo`).
#[derive(Clone, Debug, PartialEq)]
pub enum TodoCmd {
    /// Una tarea nueva con este título, en este día o en "No date".
    Add {
        title: String,
        date: Option<Date>,
    },
    /// Marcar como hecha (una repetida: lo de hoy, y pasa a su siguiente fecha).
    Check(u64),
    /// Reabrir; en una repetida, quitar la marca de ese día (D68).
    Uncheck(u64, Date),
    SetTitle(u64, String),
    SetDate(u64, Option<Date>),
    /// Minutos desde medianoche, o sin hora.
    SetTime(u64, Option<u16>),
    SetNote(u64, String),
    SetRepeat(u64, Repeat),
    /// "Snooze" del aviso "Time's up": avisa otra vez en 10 min.
    Snooze(u64),
    SetList(u64, u32),
    Delete(u64),
    /// Una lista nueva con este nombre para esta tarea; abre su editor de lista.
    AddList {
        for_task: u64,
        name: String,
    },
    RenameList(u32, String),
    RecolorList(u32, ListColor),
    DeleteList(u32),
}

/// Órdenes sobre el Shelf (`data.json`, `store.shelf`).
#[derive(Clone, Debug, PartialEq)]
pub enum ShelfCmd {
    /// Quitar estas tarjetas (nunca toca el disco).
    Remove(Vec<u64>),
    /// Vaciar el Shelf.
    Clear,
    /// Abrir el archivo o la carpeta con su programa.
    Open(u64),
    /// Pedir las miniaturas de estas rutas que aún no se pidieron.
    WantThumbs(Vec<String>),
    /// Sacar estas tarjetas arrastrando (un arrastre OLE modal, D85).
    DragOut(Vec<u64>),
    /// Enseñarlas en el Explorador, marcadas en su carpeta.
    ShowInFolder(Vec<u64>),
    /// Copiar sus rutas, una por línea.
    CopyPaths(Vec<u64>),
    /// Hacer un zip con ellas, junto a la primera.
    Zip(Vec<u64>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    SaveSettings,
    Tour(TourCmd),
    /// Conectar o desconectar un ayudante de IA.
    SetAgentLink(notchi_core::agent_hooks::Helper, bool),
    /// Lo que llevan gastado los ayudantes de IA.
    WantUsage,
    /// Los ajustes, por la página Agentes.
    OpenAgentSettings,
    /// Ir a la ventana del ayudante que dio el aviso que se ve.
    OpenAgent,
    /// Ir a la ventana de un ayudante, o de una de sus sesiones.
    GoToAgent(notchi_core::agent::Who, Option<u64>),
    /// La respuesta a "¿Iniciar Notchi con Windows?" (D148).
    AnswerAutostart(bool),
    /// La respuesta a "¿Conectar sus ayudantes de IA?".
    AnswerLinks(bool),
    /// Quitar el aviso que se ve.
    DismissPeek,
    Snip(SnipCmd),
    /// La página Portapapeles (D142).
    Clip(ClipCmd),
    /// Pedir una ronda de lecturas de batería de los dispositivos.
    RefreshDevices,
    /// Conectar (o soltar) el sonido de un dispositivo Bluetooth.
    LinkDevice(String, bool),
    /// A la búsqueda de dispositivos de su página.
    Nearby(notchi_core::nearby::Do),
    /// Al reproductor activo.
    Media(MediaCmd),
    /// Traer al frente la ventana de lo que suena (D159).
    ShowMediaWindow,
    /// Volumen maestro, 0..=1.
    SetVolume(f32),
    /// Silenciar (true) o quitar el silencio del volumen maestro.
    SetMute(bool),
    /// Alterna `settings.lyrics_mode` y lo guarda.
    ToggleLyricsMode,
    #[allow(dead_code)] // usado por To-do, Agua y Shelf
    SaveStore,
    SetAutostart(bool),
    SetPage(PageKind),
    Pomodoro(PomodoroCmd),
    Clock(ClockCmd),
    /// Apunta un trago de `settings.water.sip_ml` ahora.
    Drink,
    /// Enciende o apaga los recordatorios de agua y guarda los ajustes.
    SetWaterReminders(bool),
    /// "No molestar".
    SetDnd(bool),
    /// Callar el micrófono, o que vuelva a oír.
    PressMic,
    /// Un panel del dock de Rusty Files (o el de Windows).
    OpenPanel(crate::services::rusty_dock::Panel),
    /// Los iconos ocultos donde los tenga la barra de tareas, si nadie los cuenta.
    HiddenIcons,
    /// Un programa del panel de Inicio.
    Launch(String),
    /// Copiar el resultado de la cuenta escrita en el buscador de Inicio.
    CopyAnswer(String),
    ShutNotch,
    /// Los ajustes, en las novedades.
    OpenNews,
    /// Bajar e instalar la versión que ha salido.
    InstallUpdate,
    /// Lo que se pide en el panel abierto.
    Panel(notchi_core::panels::Do),
    /// Una página de la configuración de Windows.
    OpenUri(crate::shell::Uri),
    /// El panel de al lado (hacia delante o hacia atrás), y volver a la página.
    PanelStep(bool),
    ClosePanel,
    /// El menú de un icono de la fila.
    OpenMenu(notchi_core::panels::Place),
    /// Que el PC no se duerma solo, o que vuelva a poder.
    KeepAwake(bool),
    /// Parar la carga en el 80 % o no: Windows pide permiso.
    ChargeLimit(bool),
    /// Bloquear, suspender, reiniciar o apagar.
    Pc(crate::pc::Act),
    /// El icono de un programa, por su ruta o su identificador, y los píxeles
    /// de lado a los que se dibuja.
    AppIcon(String, u32),
    /// La app que mandó un aviso; el aviso se quita, como en Windows.
    OpenNote {
        id: u32,
        app: String,
    },
    /// Abre el planificador en este día.
    PlanDay(notchi_core::datetime::Date),
    /// Abre el panel del calendario en este día.
    OpenCalendar(notchi_core::datetime::Date),
    Todo(TodoCmd),
    Shelf(ShelfCmd),
    /// Abre el planificador, con esta tarea en el editor si se da.
    OpenPlanner(Option<u64>),
    /// Abre la ventana de ajustes (el engranaje de la cabecera; D106).
    OpenSettings,
    /// Cierra el planificador y vuelve a la página To-do.
    ClosePlanner,
    Quit,
}

/// Lo que piden los botones del aviso de un recorte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnipCmd {
    Edit,
    Save,
    Shelve,
    /// Copiar el texto que se lee en él.
    Read,
}

/// Lo que pide la página Portapapeles (D142).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipCmd {
    /// Volver a copiar una entrada.
    Copy(u64),
    /// Fijarla o soltarla.
    Pin(u64, bool),
    Remove(u64),
    /// Quitar las no fijadas.
    Clear,
    /// Las imágenes: volver a copiarlas (varias, como archivos), fijar,
    /// quitar, vaciar, pedir miniaturas y sacarlas arrastrando.
    CopyImages(Vec<u64>),
    /// Abrirla con su programa.
    OpenImage(u64),
    /// Copiar el texto que se lee en ella.
    ReadImage(u64),
    PinImage(u64, bool),
    RemoveImages(Vec<u64>),
    ClearImages,
    WantThumbs(Vec<String>),
    DragImages(Vec<u64>),
}
