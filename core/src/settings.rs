//! Ajustes del usuario (sección 5.9 del diseño general y 5.5 del de ajustes):
//! un archivo JSON con valores por defecto para todo lo que falte, una
//! lectura tolerante (un valor imposible vuelve al de serie sin apartar el
//! archivo, D103) y un saneado que acota lo que esté fuera de rango, para que
//! un archivo editado a mano nunca rompa la app.

use crate::agent::{own_key, visible, Who};
use crate::agent_hooks::Helper;
use crate::glass_prefs::GlassPrefs;
use crate::panels::{BackArrow, KeepPlace, NoteTime, PullPick, RadioColors, WayUp};
use crate::seats::{figure, Guise, SessionNames};
use crate::style_presets::SolidPrefs;
use crate::todo::{lenient, lenient_list};
use serde::{Deserialize, Serialize};

pub const SETTINGS_VERSION: u32 = 6;

/// Los ajustes de un cristal, campo a campo: lo que no se lee toma el de
/// serie del Esmerilado (`LIQUID = false`) o del Líquido (D133).
fn or_glass<'de, D: serde::Deserializer<'de>, const LIQUID: bool>(d: D) -> Result<GlassPrefs, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let style = if LIQUID { Style::Liquid } else { Style::Frost };
    Ok(GlassPrefs::from_value(&v, style))
}

/// Lo de un estilo sin cristal: un campo que falta o no se entiende, el suyo de serie.
fn solid_or(v: serde_json::Value, style: Style) -> SolidPrefs {
    let d = SolidPrefs::defaults(style);
    let num = |key: &str, serie: f32| v.get(key).and_then(|n| n.as_f64()).map_or(serie, |n| n as f32);
    SolidPrefs {
        opacity: num("opacity", d.opacity),
        grey: num("grey", d.grey),
        edge: num("edge", d.edge),
    }
}

fn or_classic<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SolidPrefs, D::Error> {
    Ok(solid_or(serde_json::Value::deserialize(d)?, Style::Classic))
}

fn or_smoke<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SolidPrefs, D::Error> {
    Ok(solid_or(serde_json::Value::deserialize(d)?, Style::Smoke))
}

fn or_light<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SolidPrefs, D::Error> {
    Ok(solid_or(serde_json::Value::deserialize(d)?, Style::Light))
}

/// Como `lenient`, pero un valor que no se puede leer toma el de serie de ese
/// campo (no el del tipo: un Pomodoro de 0 minutos no es "lo de serie").
pub(crate) fn or_bool<'de, D: serde::Deserializer<'de>, const V: bool>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or(V))
}

fn no() -> bool {
    false
}

fn or_u32<'de, D: serde::Deserializer<'de>, const V: u32>(d: D) -> Result<u32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_u64().map(|n| n.min(u32::MAX as u64) as u32).unwrap_or(V))
}

fn or_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_str().unwrap_or_default().to_string())
}

/// Un nombre de fase sin saltos de línea ni caracteres de control, como
/// mucho [`PHASE_NAME_MAX`] caracteres. Los espacios se quedan: se limpia en
/// cada tecla y si no, no se podría escribir "Descansa la vista"; los de los
/// lados se quitan al enseñarlo (`pomodoro::phase_name`).
fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(PHASE_NAME_MAX).collect()
}

fn or_u8<'de, D: serde::Deserializer<'de>, const V: u8>(d: D) -> Result<u8, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_u64().map(|n| n.min(u8::MAX as u64) as u8).unwrap_or(V))
}

fn or_scale<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_f64().map(|n| n as f32).unwrap_or(1.0))
}

fn or_offset<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_f64().map(|n| n as f32).unwrap_or(crate::placement::DEFAULT_OFFSET))
}

/// En qué monitor vive el notch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorChoice {
    /// El monitor principal de Windows.
    #[default]
    Primary,
    /// Un monitor por su nombre de dispositivo (`\\.\DISPLAY2`), de la
    /// versión 1; se sigue leyendo.
    Named(String),
    /// Un monitor por su identificador de dispositivo, que no cambia al
    /// reconectarlo, y su nombre de entonces como respaldo (D103).
    Device { id: String, name: String },
    /// La pantalla donde está el puntero (`follow`). Un Brimsy más viejo lee
    /// esta y la siguiente como la principal (`lenient`).
    Mouse,
    /// La de la ventana activa.
    Work,
}

/// El idioma de la interfaz (D147); vive en `i18n`.
pub use crate::i18n::Lang as Language;

/// Cuál es la mascota. Todas hacen lo mismo, cada una con su cara.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MascotKind {
    #[default]
    Bolitas,
    /// Una gata.
    Michi,
    /// Un robot.
    Pixel,
    /// Un fantasma.
    Buh,
    /// Una rana.
    Kero,
    /// Un búho.
    Ollie,
    /// Una nube.
    Nimbi,
    /// Un erizo.
    Puas,
    /// Un cangrejo.
    Pinza,
    /// Una abeja.
    Bibi,
}

/// De qué color es.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MascotTint {
    /// Los suyos de siempre.
    #[default]
    Own,
    White,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
}

impl MascotKind {
    pub const ALL: [MascotKind; 10] = [
        MascotKind::Bolitas,
        MascotKind::Michi,
        MascotKind::Pixel,
        MascotKind::Buh,
        MascotKind::Kero,
        MascotKind::Ollie,
        MascotKind::Nimbi,
        MascotKind::Puas,
        MascotKind::Pinza,
        MascotKind::Bibi,
    ];
}

pub const MASCOT_NAME_MAX: usize = 16;

/// Una mascota: cuál, de qué color y cómo se llama.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MascotLook {
    #[serde(deserialize_with = "lenient")]
    pub kind: MascotKind,
    #[serde(deserialize_with = "lenient")]
    pub tint: MascotTint,
    /// Vacío: no tiene. Los espacios de los lados se quitan al enseñarlo.
    #[serde(deserialize_with = "lenient")]
    pub name: String,
}

/// La de un ayudante de IA. Apagada, se guarda para cuando se encienda.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentMascot {
    #[serde(deserialize_with = "lenient")]
    pub on: bool,
    #[serde(flatten)]
    pub look: MascotLook,
}

/// La mascota propia de cada ayudante, si tiene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentMascots {
    #[serde(deserialize_with = "lenient")]
    claude: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    codex: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    cursor: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    copilot: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    antigravity: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    qwen: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    junie: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    droid: Option<AgentMascot>,
    #[serde(deserialize_with = "lenient")]
    hermes: Option<AgentMascot>,
}

impl AgentMascots {
    pub fn get(&self, h: Helper) -> Option<&MascotLook> {
        let own = match h {
            Helper::Claude => &self.claude,
            Helper::Codex => &self.codex,
            Helper::Cursor => &self.cursor,
            Helper::Copilot => &self.copilot,
            Helper::Antigravity => &self.antigravity,
            Helper::Qwen => &self.qwen,
            Helper::Junie => &self.junie,
            Helper::Droid => &self.droid,
            Helper::Hermes => &self.hermes,
        };
        own.as_ref().filter(|m| m.on).map(|m| &m.look)
    }

    pub fn at(&mut self, h: Helper) -> &mut Option<AgentMascot> {
        match h {
            Helper::Claude => &mut self.claude,
            Helper::Codex => &mut self.codex,
            Helper::Cursor => &mut self.cursor,
            Helper::Copilot => &mut self.copilot,
            Helper::Antigravity => &mut self.antigravity,
            Helper::Qwen => &mut self.qwen,
            Helper::Junie => &mut self.junie,
            Helper::Droid => &mut self.droid,
            Helper::Hermes => &mut self.hermes,
        }
    }

    /// La enciende o la apaga. La primera vez es como la de todo, con un
    /// color que ya la distinga.
    pub fn turn(&mut self, h: Helper, on: bool, kind: MascotKind) {
        let tint = match h {
            Helper::Claude => MascotTint::Orange,
            Helper::Codex => MascotTint::White,
            Helper::Cursor => MascotTint::Purple,
            Helper::Copilot => MascotTint::Green,
            Helper::Antigravity => MascotTint::Blue,
            Helper::Qwen => MascotTint::Purple,
            Helper::Junie => MascotTint::Pink,
            Helper::Droid => MascotTint::Yellow,
            Helper::Hermes => MascotTint::Blue,
        };
        let look = MascotLook {
            kind,
            tint,
            name: String::new(),
        };
        self.at(h).get_or_insert(AgentMascot { on, look }).on = on;
    }
}

/// Como mucho, tantas herramientas del usuario.
pub const CUSTOM_MAX: usize = 8;
pub const CUSTOM_NAME_MAX: usize = 20;

/// Una herramienta del usuario que avisa con `--helper <id>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomHelper {
    /// Lo que va detrás de `--helper`. Sale del nombre al crearla y no cambia.
    #[serde(deserialize_with = "or_string")]
    pub id: String,
    #[serde(deserialize_with = "or_string")]
    pub name: String,
    /// Apagada, lo que mande no se enseña.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub on: bool,
    #[serde(deserialize_with = "lenient")]
    pub mascot: Option<AgentMascot>,
}

impl Default for CustomHelper {
    /// Encendida: al que la escribe a mano no hay que pedirle el `on`.
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            on: true,
            mascot: None,
        }
    }
}

impl CustomHelper {
    pub fn who(&self) -> Who {
        Who::Own(own_key(&self.id))
    }

    /// El que se enseña: sin nombre, su `id`.
    pub fn shown_name(&self) -> &str {
        match self.name.trim() {
            "" => &self.id,
            name => name,
        }
    }

    /// Enciende o apaga su mascota, como `AgentMascots::turn`.
    pub fn turn_mascot(&mut self, on: bool, kind: MascotKind) {
        let look = MascotLook {
            kind,
            tint: MascotTint::Pink,
            name: String::new(),
        };
        self.mascot.get_or_insert(AgentMascot { on, look }).on = on;
    }
}

/// El `id` de un nombre: letras y números en minúscula, con guiones.
fn slug(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let id: String = words.join("-").chars().take(CUSTOM_NAME_MAX).collect();
    match id.trim_end_matches('-') {
        "" => "tool".into(),
        id => id.into(),
    }
}

/// Los `id` que ya son de alguien: los de serie, y el de quien no dice el suyo.
fn taken_id(id: &str) -> bool {
    id == "agent" || Helper::of(id).is_some()
}

fn valid_id(id: &str) -> bool {
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !id.is_empty() && id.len() <= CUSTOM_NAME_MAX && id.chars().all(ok)
}

/// Un nombre sin lo que no se ve, de `max` caracteres como mucho. Los espacios
/// se quedan: se limpia en cada tecla.
fn short_name(s: &str, max: usize) -> String {
    s.chars().filter(|c| visible(*c)).take(max).collect()
}

/// Cuánto se deja ver la mascota mientras se usa el PC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MascotMood {
    /// Solo en reposo, como siempre.
    #[default]
    Quiet,
    /// Viene un momento cuando pasa algo suyo: beber, acabar una
    /// concentración, poca batería.
    Normal,
    /// También con la música.
    Playful,
}

/// Cuándo se abre el notch al pasar el puntero (spec de ajustes, 5.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoverOpen {
    /// Sin espera, y el notch crece más deprisa.
    Instant,
    Fast,
    #[default]
    Normal,
    Slow,
    /// Solo con un clic.
    ClickOnly,
}

impl HoverOpen {
    /// El retardo de apertura, o `None` si el puntero no lo abre.
    pub fn open_delay_s(self) -> Option<f64> {
        match self {
            HoverOpen::Instant => Some(0.0),
            HoverOpen::Fast => Some(0.06),
            HoverOpen::Normal => Some(0.12),
            HoverOpen::Slow => Some(0.30),
            HoverOpen::ClickOnly => None,
        }
    }

    /// Lo deprisa que crece el notch (1: como siempre).
    pub fn speed(self) -> f32 {
        if self == HoverOpen::Instant {
            INSTANT_SPEED
        } else {
            1.0
        }
    }
}

/// Lo que se acelera el movimiento con "Al instante": sigue deslizándose.
const INSTANT_SPEED: f32 = 1.6;

/// Cuánto tarda en cerrarse el notch al irse el puntero (#3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoverClose {
    /// En cuanto el puntero sale, y encoge más deprisa.
    Instant,
    Fast,
    #[default]
    Normal,
    Slow,
}

impl HoverClose {
    /// Lo que espera fuera el puntero antes de cerrarlo. Ni el rápido es
    /// cero: salirse un instante del borde no debe cerrarlo, salvo a quien lo
    /// pide así.
    pub fn close_delay_s(self) -> f64 {
        match self {
            HoverClose::Instant => 0.0,
            HoverClose::Fast => 0.10,
            HoverClose::Normal => crate::hover::CLOSE_DELAY_S,
            HoverClose::Slow => 0.80,
        }
    }

    /// Lo deprisa que encoge el notch (1: como siempre).
    pub fn speed(self) -> f32 {
        if self == HoverClose::Instant {
            INSTANT_SPEED
        } else {
            1.0
        }
    }
}

/// Qué hace el clic derecho sobre el notch (D135).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RightClick {
    /// Alterna el modo minimalista (D117).
    #[default]
    Minimal,
    /// Lleva el notch a la pantalla siguiente.
    NextMonitor,
}

/// Cuándo se ve el anillo de la batería del PC en el notch cerrado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClosedBattery {
    #[default]
    Always,
    /// Solo cuando queda poca y no está cargando.
    Low,
    Never,
}

impl ClosedBattery {
    /// Si se ve el anillo; `low` es que queda poca y no está cargando.
    pub fn shows(self, low: bool) -> bool {
        match self {
            ClosedBattery::Always => true,
            ClosedBattery::Low => low,
            ClosedBattery::Never => false,
        }
    }
}

/// Cómo se dibuja la batería del PC. Menos el anillo, son las tres del dock de
/// Rusty Files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryStyle {
    Ring,
    /// Un bloque que se llena, con el número dentro. La de fábrica: dice cuánto
    /// queda de un vistazo.
    #[default]
    Block,
    /// La pila sola.
    Symbol,
    /// La pila con el porcentaje debajo.
    Level,
    /// La que tenga puesta Rusty Files.
    Rusty,
}

impl BatteryStyle {
    /// La que se dibuja, nunca `Rusty`. `rusty` son el bloque y el porcentaje
    /// de los ajustes de Rusty Files; `None`, si no está en este PC.
    pub fn drawn(self, rusty: Option<(bool, bool)>) -> BatteryStyle {
        match (self, rusty) {
            (BatteryStyle::Rusty, None) => BatteryStyle::Block,
            (BatteryStyle::Rusty, Some((true, _))) => BatteryStyle::Block,
            (BatteryStyle::Rusty, Some((_, true))) => BatteryStyle::Level,
            (BatteryStyle::Rusty, Some(_)) => BatteryStyle::Symbol,
            (own, _) => own,
        }
    }
}

/// El estilo del notch (spec de ajustes, 7; los pinta el plan C).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Classic,
    Smoke,
    Frost,
    Liquid,
    Light,
}

impl Style {
    /// El Esmerilado y el Líquido: los que copian lo de detrás (D113).
    pub fn is_glass(self) -> bool {
        matches!(self, Style::Frost | Style::Liquid)
    }
}

/// Las claves de las páginas, en su orden de serie (el de `PageKind::ALL` en
/// la app; un test lo vigila).
pub const PAGE_KEYS: [&str; 8] = ["music", "pomodoro", "water", "shelf", "todo", "devices", "clipboard", "agents"];

/// El orden en que el usuario quiere las páginas (D128): una permutación de
/// los índices de [`PAGE_KEYS`]. Se guarda como la lista de claves; una clave
/// que no se conoce se ignora y una página que falta va al final, en su
/// orden de serie (una página nueva aparece sola).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageOrder(pub [u8; PAGE_KEYS.len()]);

impl Default for PageOrder {
    fn default() -> Self {
        let mut a = [0u8; PAGE_KEYS.len()];
        for (i, v) in a.iter_mut().enumerate() {
            *v = i as u8;
        }
        PageOrder(a)
    }
}

impl PageOrder {
    pub fn from_keys<S: AsRef<str>>(keys: &[S]) -> PageOrder {
        let mut seen = Vec::with_capacity(PAGE_KEYS.len());
        for k in keys {
            if let Some(i) = PAGE_KEYS.iter().position(|p| *p == k.as_ref()) {
                if !seen.contains(&(i as u8)) {
                    seen.push(i as u8);
                }
            }
        }
        for i in 0..PAGE_KEYS.len() as u8 {
            if !seen.contains(&i) {
                seen.push(i);
            }
        }
        let mut a = [0u8; PAGE_KEYS.len()];
        a.copy_from_slice(&seen);
        PageOrder(a)
    }

    pub fn keys(&self) -> Vec<&'static str> {
        self.0.iter().map(|i| PAGE_KEYS[*i as usize]).collect()
    }

    /// La página del puesto `from` pasa al `to`; las de en medio se corren.
    pub fn move_to(&mut self, from: usize, to: usize) {
        let n = self.0.len();
        if from >= n || to >= n {
            return;
        }
        if from < to {
            self.0[from..=to].rotate_left(1);
        } else {
            self.0[to..=from].rotate_right(1);
        }
    }

    /// Sube (`-1`) o baja (`+1`) la página que está en el puesto `slot`.
    pub fn shift(&mut self, slot: usize, by: isize) {
        let to = slot as isize + by;
        if slot < self.0.len() && (0..self.0.len() as isize).contains(&to) {
            self.0.swap(slot, to as usize);
        }
    }
}

impl Serialize for PageOrder {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.keys().serialize(s)
    }
}

impl<'de> Deserialize<'de> for PageOrder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        let keys: Vec<&str> = v
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        Ok(PageOrder::from_keys(&keys))
    }
}

/// Cómo se escribe la fecha del notch cerrado (D128).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormat {
    /// martes, 3 de noviembre.
    #[default]
    Full,
    /// mar 3 nov.
    Short,
    /// 3 de noviembre.
    DayMonth,
    /// 03/11/2026, la fecha corta de Windows.
    Numeric,
}

/// Cómo se escribe la hora (D128).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    /// La de Windows (12 o 24 h, según la región).
    #[default]
    System,
    /// 22:45.
    H24,
    /// 10:45 p. m.
    H12,
}

/// Las páginas encendidas y su orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageToggles {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub music: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub pomodoro: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub water: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub shelf: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub todo: bool,
    /// La página Dispositivos (v6): apagada de serie.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub devices: bool,
    /// El historial del portapapeles (D142): encendida de serie.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub clipboard: bool,
    /// Los ayudantes de IA y lo que llevan gastado: apagada de serie.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub agents: bool,
    /// El orden de las páginas (D128).
    pub order: PageOrder,
}

impl Default for PageToggles {
    fn default() -> Self {
        Self {
            music: true,
            pomodoro: true,
            water: true,
            shelf: true,
            todo: true,
            devices: false,
            clipboard: true,
            agents: false,
            order: PageOrder::default(),
        }
    }
}

/// El umbral del aviso de batería baja, en %.
pub const LOW_THRESHOLD_RANGE: (u8, u8) = (5, 50);

/// Lo más que puede tardar un ayudante sin que se diga que acabó (s).
pub const DONE_AFTER_MAX: u32 = 600;

/// Cuánto se ve a la mascota haciendo lo mismo que un ayudante de IA.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentShow {
    Never,
    /// Un vistazo cuando cambia de paso.
    #[default]
    Glances,
    /// Mientras trabaja, en vez del reloj.
    Always,
    /// Igual, pero con una canción sonando solo un vistazo.
    AlwaysButMusic,
}

impl AgentShow {
    /// Se queda mientras el ayudante trabaja.
    pub fn stays(self) -> bool {
        matches!(self, AgentShow::Always | AgentShow::AlwaysButMusic)
    }
}

/// Con varios ayudantes trabajando a la vez, a cuál imita la mascota.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Several {
    /// A todos: una mascota por cada uno.
    #[default]
    Together,
    /// Al último con el que habló el usuario.
    Latest,
    /// A este mientras trabaje; si no, como `Latest`.
    First(Helper),
    /// Lo mismo con una herramienta del usuario, por su clave.
    FirstOwn(u64),
}

/// Lo que enseña la página Agentes de cada uno.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPage {
    /// Lo llena que está la conversación.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub context: bool,
    /// Los límites del plan.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub limits: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub tokens: bool,
}

impl Default for AgentPage {
    fn default() -> Self {
        Self {
            context: true,
            limits: true,
            tokens: true,
        }
    }
}

/// Cómo se distinguen las sesiones de un mismo ayudante.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSessions {
    /// Cada una, con su figura.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub figures: bool,
    /// Cuándo se dice su nombre, en la página y en sus avisos.
    #[serde(deserialize_with = "lenient")]
    pub names: SessionNames,
}

impl Default for AgentSessions {
    fn default() -> Self {
        Self {
            figures: true,
            names: SessionNames::Auto,
        }
    }
}

/// Lo que se dice de un ayudante de IA.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// Que acabó, o que se paró por un error.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub done: bool,
    /// Solo si tardó al menos tantos segundos.
    #[serde(deserialize_with = "or_u32::<_, 30>")]
    pub done_after_s: u32,
    /// Que espera una respuesta.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub waits: bool,
    /// Que su conversación o un límite de su plan está casi lleno.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub full: bool,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub sound: bool,
    /// Lo que ya cuenta su mascota no sale otra vez como aviso de su app.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub once: bool,
    #[serde(deserialize_with = "lenient")]
    pub show: AgentShow,
    #[serde(deserialize_with = "lenient")]
    pub several: Several,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            done: true,
            done_after_s: 30,
            waits: true,
            full: true,
            sound: false,
            once: true,
            show: AgentShow::Glances,
            several: Several::Together,
        }
    }
}

/// Los dispositivos en su página: cada uno en su casilla, o en una lista.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceView {
    #[default]
    Tiles,
    List,
}

/// La batería de los dispositivos (spec de dispositivos, 6.3 y 7.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceSettings {
    /// Arranca los servicios que preguntan a los dispositivos.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub enabled: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub in_bar: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub low_alert: bool,
    #[serde(deserialize_with = "or_u8::<_, 15>")]
    pub low_threshold: u8,
    /// Cómo salen en la página Dispositivos.
    #[serde(deserialize_with = "lenient")]
    pub view: DeviceView,
    /// Los `DeviceId` que el usuario ocultó.
    #[serde(deserialize_with = "lenient")]
    pub hidden: Vec<String>,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            in_bar: true,
            low_alert: true,
            low_threshold: 15,
            view: DeviceView::Tiles,
            hidden: Vec::new(),
        }
    }
}

/// Cómo suenan los avisos (Pomodoro, tareas, agua).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertSound {
    /// Los de Brimsy, uno para cada cosa. Campanas; los demás son otros juegos,
    /// con sus propias melodías.
    #[default]
    Notchi,
    Marimba,
    Glass,
    Soft,
    Arcade,
    /// El recordatorio de Windows.
    Windows,
    Off,
}

impl AlertSound {
    pub const ALL: [AlertSound; 7] = [
        AlertSound::Notchi,
        AlertSound::Marimba,
        AlertSound::Glass,
        AlertSound::Soft,
        AlertSound::Arcade,
        AlertSound::Windows,
        AlertSound::Off,
    ];

    /// Con qué instrumento suena; None con el de Windows o ninguno.
    pub fn voice(self) -> Option<crate::chime::Voice> {
        use crate::chime::Voice;
        match self {
            AlertSound::Notchi => Some(Voice::Bells),
            AlertSound::Marimba => Some(Voice::Marimba),
            AlertSound::Glass => Some(Voice::Glass),
            AlertSound::Soft => Some(Voice::Soft),
            AlertSound::Arcade => Some(Voice::Arcade),
            AlertSound::Windows | AlertSound::Off => None,
        }
    }
}

/// Lo ancho que se abre el notch. El alto no cambia: es sitio para la fila de
/// arriba.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotchWidth {
    #[default]
    Normal,
    Wide,
    ExtraWide,
}

impl NotchWidth {
    pub fn dp(self) -> f32 {
        match self {
            NotchWidth::Normal => 420.0,
            NotchWidth::Wide => 500.0,
            NotchWidth::ExtraWide => 580.0,
        }
    }
}

/// En prueba: la fila de arriba, a lo ancho de la pantalla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopBar {
    #[default]
    Off,
    /// Siempre a la vista; las ventanas maximizadas le dejan sitio.
    Always,
    /// Una raya en el borde que baja al acercar el puntero.
    AutoHide,
}

/// De qué aparatos que se conectan se avisa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum GearNews {
    #[default]
    All,
    /// Solo auriculares y altavoces.
    Audio,
    Off,
}

impl GearNews {
    pub fn wants(self, audio: bool) -> bool {
        match self {
            GearNews::All => true,
            GearNews::Audio => audio,
            GearNews::Off => false,
        }
    }
}

/// Hasta la 0.8 era un interruptor, solo de auriculares: apagado sigue apagado.
impl<'de> Deserialize<'de> for GearNews {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(match (v.as_bool(), v.as_str()) {
            (Some(false), _) | (_, Some("Off")) => GearNews::Off,
            (_, Some("Audio")) => GearNews::Audio,
            _ => GearNews::All,
        })
    }
}

/// Los avisos del sistema encendidos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeToggles {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub charger: bool,
    /// Los aparatos que se conectan. En el archivo sigue con su nombre de antes.
    #[serde(rename = "headphones")]
    pub gear: GearNews,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub network: bool,
}

impl Default for NoticeToggles {
    fn default() -> Self {
        Self {
            charger: true,
            gear: GearNews::All,
            network: true,
        }
    }
}

/// Los HUDs encendidos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudToggles {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub volume: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub brightness: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub caps_lock: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub num_lock: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub language: bool,
    /// Callado o no con la tecla del teclado, o desde otro programa.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub microphone: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub airplane: bool,
}

impl Default for HudToggles {
    fn default() -> Self {
        Self {
            volume: true,
            brightness: true,
            caps_lock: true,
            num_lock: true,
            language: true,
            microphone: true,
            airplane: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PomodoroSettings {
    #[serde(deserialize_with = "or_u32::<_, 25>")]
    pub focus_min: u32,
    #[serde(deserialize_with = "or_u32::<_, 5>")]
    pub short_min: u32,
    #[serde(deserialize_with = "or_u32::<_, 15>")]
    pub long_min: u32,
    /// Los descansos empiezan solos.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub auto_breaks: bool,
    /// El notch se abre 3 s al terminar una fase (D47).
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub open_on_end: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub sound: bool,
    /// Un descanso largo tras tantas concentraciones; 0 = nunca.
    #[serde(deserialize_with = "or_u32::<_, 4>")]
    pub long_every: u32,
    /// La concentración empieza sola al acabar el descanso.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub auto_focus: bool,
    /// La concentración empieza al arrancar Notchi (que arranca con Windows).
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub start_on_launch: bool,
    /// Los nombres de las fases; vacío = el de siempre
    /// (`notchi_core::pomodoro::phase_name`).
    #[serde(deserialize_with = "or_string")]
    pub focus_name: String,
    #[serde(deserialize_with = "or_string")]
    pub short_name: String,
    #[serde(deserialize_with = "or_string")]
    pub long_name: String,
}

/// Lo más largo que puede ser el nombre de una fase del Pomodoro.
pub const PHASE_NAME_MAX: usize = 24;

impl Default for PomodoroSettings {
    fn default() -> Self {
        Self {
            focus_min: 25,
            short_min: 5,
            long_min: 15,
            auto_breaks: true,
            open_on_end: true,
            sound: true,
            long_every: 4,
            auto_focus: false,
            start_on_launch: false,
            focus_name: String::new(),
            short_name: String::new(),
            long_name: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterSettings {
    #[serde(deserialize_with = "or_u32::<_, 1500>")]
    pub goal_ml: u32,
    #[serde(deserialize_with = "or_u32::<_, 250>")]
    pub sip_ml: u32,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub reminders: bool,
    #[serde(deserialize_with = "or_u32::<_, 60>")]
    pub every_min: u32,
    #[serde(deserialize_with = "or_u8::<_, 9>")]
    pub from_hour: u8,
    #[serde(deserialize_with = "or_u8::<_, 18>")]
    pub to_hour: u8,
}

impl Default for WaterSettings {
    fn default() -> Self {
        Self {
            goal_ml: 1500,
            sip_ml: 250,
            reminders: true,
            every_min: 60,
            from_hour: 9,
            to_hour: 18,
        }
    }
}

/// Los avisos "Time's up".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TodoSettings {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub alerts: bool,
    #[serde(deserialize_with = "or_u32::<_, 10>")]
    pub snooze_min: u32,
}

impl Default for TodoSettings {
    fn default() -> Self {
        Self {
            alerts: true,
            snooze_min: 10,
        }
    }
}

/// Cada cuánto se puede pedir una pausa (min).
pub const MOVE_RANGE: (u32, u32) = (20, 120);

/// Las pausas para moverse: apagadas de serie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoveSettings {
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub on: bool,
    #[serde(deserialize_with = "or_u32::<_, 45>")]
    pub every_min: u32,
}

impl Default for MoveSettings {
    fn default() -> Self {
        Self { on: false, every_min: 45 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub settings_version: u32,
    /// Sigue a la clave Run en cuanto se lee: por sí solo no la escribe nunca.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub autostart: bool,
    /// El usuario ya contestó si Brimsy arranca con Windows (D148): se le
    /// pregunta una vez en el notch.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub autostart_asked: bool,
    /// Contestó si quería aquí los ayudantes de IA que tenía en Notchi.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub links_asked: bool,
    /// Las veces que aún se ofrece sola la visita guiada (`tour::OFFERS`). Lo
    /// pone el primer arranque de una instalación nueva: sin la clave, ninguna.
    #[serde(deserialize_with = "or_u32::<_, 0>")]
    pub tour_offers: u32,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub mascot: bool,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub minimal: bool,
    /// En minimalista, ni la raya: el notch cerrado no se ve, y sale al llevar
    /// el puntero al centro del borde de arriba (o con un aviso).
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub closed_hidden: bool,
    /// Escala del notch sobre la de Windows: 0.8 ..= 1.6.
    #[serde(deserialize_with = "or_scale")]
    pub scale: f32,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub hide_fullscreen: bool,
    /// El notch fuera de capturas, grabaciones y pantallas compartidas, con
    /// cualquier estilo (v3, D117). El cristal solo corre con él (D118).
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub hide_in_capture: bool,
    /// Como complemento, el notch sigue la skin de Rusty Files (D157): su
    /// tema, su énfasis y su fondo deciden el estilo y el cristal. Encendido de
    /// serie, como pide su lista de complementos; suelto no hace nada. Los
    /// ajustes propios del estilo y del cristal se guardan.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub follow_rusty_skin: bool,
    /// Lo mismo cuando Brimsy va por su cuenta, con Rusty Files en el mismo
    /// PC. Apagado de serie: nadie espera que otro programa lo cambie.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub follow_rusty_alone: bool,
    #[serde(deserialize_with = "lenient")]
    pub monitor: MonitorChoice,
    /// Posición horizontal del notch en el monitor: 0.0 izquierda .. 0.5 centro .. 1.0 derecha.
    #[serde(deserialize_with = "or_offset")]
    pub notch_offset: f32,
    #[serde(deserialize_with = "lenient")]
    pub pomodoro: PomodoroSettings,
    #[serde(deserialize_with = "lenient")]
    pub water: WaterSettings,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub lyrics_mode: bool,
    #[serde(deserialize_with = "lenient")]
    pub language: Language,
    /// El usuario eligió el idioma; si no, se toma el de Windows (plan B).
    /// Un `language` de la versión 1 lo escribió el valor de serie (D103).
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub language_chosen: bool,
    #[serde(deserialize_with = "lenient")]
    pub pages: PageToggles,
    #[serde(deserialize_with = "lenient")]
    pub notices: NoticeToggles,
    #[serde(deserialize_with = "lenient")]
    pub alert_sound: AlertSound,
    #[serde(deserialize_with = "lenient")]
    pub huds: HudToggles,
    #[serde(deserialize_with = "lenient")]
    pub hover: HoverOpen,
    /// Cuánto tarda en cerrarse al irse el puntero (#3).
    #[serde(deserialize_with = "lenient")]
    pub hover_close: HoverClose,
    /// Cuánto recuerda dónde estaba el usuario al irse el puntero.
    #[serde(deserialize_with = "lenient")]
    pub keep_place: KeepPlace,
    /// El notch cerrado se eleva un poco bajo el puntero (A4).
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub lift_on_hover: bool,
    /// Qué hace el clic derecho sobre el notch (D135).
    #[serde(deserialize_with = "lenient")]
    pub right_click: RightClick,
    /// Segundos sin entrada hasta la mascota (`MASCOT_AFTER_OPTIONS`).
    #[serde(deserialize_with = "or_u32::<_, 90>")]
    pub mascot_after_s: u32,
    #[serde(deserialize_with = "lenient")]
    pub mascot_kind: MascotKind,
    #[serde(deserialize_with = "lenient")]
    pub mascot_tint: MascotTint,
    #[serde(deserialize_with = "lenient")]
    pub mascot_name: String,
    /// Las de los ayudantes de IA que tienen la suya.
    #[serde(deserialize_with = "lenient")]
    pub agent_mascots: AgentMascots,
    #[serde(deserialize_with = "lenient")]
    pub mascot_mood: MascotMood,
    /// Lo que hace, elegido cosa por cosa; `None`, lo de su carácter.
    #[serde(deserialize_with = "lenient")]
    pub mascot_own: Option<crate::antics::Antics>,
    /// Pedir letras a LRCLIB (la única conexión de la app).
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub lyrics_online: bool,
    /// El ecualizador del notch cerrado.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub equalizer: bool,
    /// Los ayudantes de IA conectados: manda lo que diga el archivo de cada
    /// uno.
    #[serde(deserialize_with = "lenient")]
    pub agent_links: crate::agent_hooks::Links,
    #[serde(deserialize_with = "lenient")]
    pub agents: AgentSettings,
    #[serde(deserialize_with = "lenient")]
    pub agent_sessions: AgentSessions,
    #[serde(deserialize_with = "lenient")]
    pub agent_page: AgentPage,
    /// Preguntar a Claude Code por los límites del plan: sale a Internet.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub claude_limits: bool,
    /// Las herramientas del usuario.
    #[serde(deserialize_with = "lenient_list")]
    pub custom_helpers: Vec<CustomHelper>,
    /// La miniatura del vídeo que suena en el notch cerrado (D161).
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub video_thumb: bool,
    /// La carátula de la canción que suena, en el sitio de la batería del
    /// notch cerrado, como la miniatura de un vídeo.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub closed_cover: bool,
    /// El título y el artista de lo que suena en el centro del notch cerrado,
    /// en vez de la hora o la fecha.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub closed_music: bool,
    /// El anillo de la batería del PC en el notch cerrado.
    #[serde(deserialize_with = "lenient")]
    pub closed_battery: ClosedBattery,
    #[serde(deserialize_with = "lenient")]
    pub battery_style: BatteryStyle,
    /// La fila de arriba hace de barra de tareas (Inicio, iconos del sistema,
    /// reloj y avisos), y si lleva buscador. Apagada de serie: la visita la
    /// enseña y pregunta si se queda.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub taskbar_row: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub taskbar_search: bool,
    /// Con la fila puesta, el dock de Rusty Files quita sus islas de los lados.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub taskbar_hides_dock: bool,
    /// Con la fila, la tecla de Windows abre el Inicio del notch. Es la tecla
    /// de siempre de todos: de fábrica no se toca, y la visita lo pregunta.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub taskbar_win_key: bool,
    /// Lo que abre deslizar hacia abajo en una página, la flecha que cierra un
    /// panel, y lo que se espera al puntero que queda debajo.
    #[serde(deserialize_with = "lenient")]
    pub pull_down: PullPick,
    #[serde(deserialize_with = "lenient")]
    pub back_arrow: BackArrow,
    #[serde(deserialize_with = "lenient")]
    pub way_up: WayUp,
    /// En los paneles de Wi-Fi y Bluetooth, un clic conecta en vez de enseñar
    /// las opciones.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub one_click_connect: bool,
    #[serde(deserialize_with = "lenient")]
    pub radio_colors: RadioColors,
    #[serde(deserialize_with = "lenient")]
    pub top_bar: TopBar,
    #[serde(deserialize_with = "lenient")]
    pub notch_width: NotchWidth,
    /// Los avisos de Windows salen en el notch, y Windows se calla mientras.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub windows_notes: bool,
    /// Cuánto se ven esos avisos y los de los ayudantes de IA.
    #[serde(deserialize_with = "lenient")]
    pub note_time: NoteTime,
    /// Quita la barra de volumen y brillo de Windows: ya está el HUD. De
    /// fábrica sí, o se ven dos a la vez.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub hide_windows_hud: bool,
    /// Un punto en el notch mientras un programa usa el micrófono o la cámara.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub in_use_dot: bool,
    /// "No molestar": nada sale del notch por su cuenta.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub dnd: bool,
    /// A quién calla.
    #[serde(deserialize_with = "lenient")]
    pub dnd_holds: crate::hush::Quiet,
    /// Los atajos que valen desde cualquier programa.
    #[serde(deserialize_with = "lenient")]
    pub shortcuts: crate::shortcuts::Shortcuts,
    /// La fecha completa junto a la hora en el notch cerrado (D126).
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub clock_date: bool,
    /// Cómo se escribe la hora (D128).
    #[serde(deserialize_with = "lenient")]
    pub time_format: TimeFormat,
    /// Con qué se aparta el notch mientras se mantiene pulsado.
    #[serde(deserialize_with = "lenient")]
    pub aside: crate::step_aside::AsideSettings,
    /// Cómo se escribe la fecha del notch cerrado (D128).
    #[serde(deserialize_with = "lenient")]
    pub date_format: DateFormat,
    /// Cuántos minutos antes de una cita se avisa
    /// (`appointments::LEAD_OPTIONS`); 0, nunca.
    #[serde(deserialize_with = "or_u32::<_, 0>")]
    pub appointment_notice: u32,
    #[serde(deserialize_with = "lenient")]
    pub todo: TodoSettings,
    /// Las pausas para moverse.
    #[serde(deserialize_with = "lenient")]
    pub moves: MoveSettings,
    #[serde(deserialize_with = "lenient")]
    pub style: Style,
    /// Los ajustes de cada cristal (v5, D133): cada uno los suyos.
    #[serde(deserialize_with = "or_glass::<_, false>")]
    pub frost_glass: GlassPrefs,
    #[serde(deserialize_with = "or_glass::<_, true>")]
    pub liquid_glass: GlassPrefs,
    /// Los de los estilos sin cristal.
    #[serde(deserialize_with = "or_classic")]
    pub classic_look: SolidPrefs,
    #[serde(deserialize_with = "or_smoke")]
    pub smoke_look: SolidPrefs,
    #[serde(deserialize_with = "or_light")]
    pub light_look: SolidPrefs,
    /// La batería de los dispositivos inalámbricos (v6).
    #[serde(deserialize_with = "lenient")]
    pub devices: DeviceSettings,
    /// Guardar el historial del portapapeles en `clipboard.json` (D142);
    /// de serie solo vive en memoria.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub keep_clipboard: bool,
    /// Guardar también las imágenes copiadas (capturas, fotos) en la página
    /// Portapapeles.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub clip_images: bool,
    /// Enseñar cada recorte de pantalla en el notch, con la foto que le hace la
    /// mascota, en vez del aviso del programa que recorta.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub snip_notice: bool,
    /// Poner cada descarga terminada en el Estante. De serie; quien ya usaba
    /// Brimsy sin tenerlo escrito sigue como estaba.
    #[serde(default = "no", deserialize_with = "or_bool::<_, false>")]
    pub shelf_downloads: bool,
    /// Al arrastrar un archivo, el notch sale y enseña dónde soltarlo.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub shelf_hint: bool,
    /// Avisar de versiones nuevas preguntando a GitHub al arrancar y cada seis
    /// horas. Encendido de serie; quien lo apagó lo tiene escrito y sigue así.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub update_check: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            autostart: true,
            mascot: true,
            minimal: false,
            closed_hidden: false,
            scale: 1.0,
            hide_fullscreen: true,
            hide_in_capture: false,
            follow_rusty_skin: true,
            follow_rusty_alone: false,
            monitor: MonitorChoice::Primary,
            notch_offset: crate::placement::DEFAULT_OFFSET,
            aside: Default::default(),
            pomodoro: PomodoroSettings::default(),
            water: WaterSettings::default(),
            lyrics_mode: false,
            language: Language::En,
            language_chosen: false,
            autostart_asked: false,
            links_asked: false,
            tour_offers: 0,
            pages: PageToggles::default(),
            notices: NoticeToggles::default(),
            alert_sound: AlertSound::Notchi,
            huds: HudToggles::default(),
            hover: HoverOpen::Normal,
            hover_close: HoverClose::Normal,
            keep_place: KeepPlace::default(),
            lift_on_hover: true,
            right_click: RightClick::Minimal,
            mascot_after_s: 90,
            mascot_kind: MascotKind::Bolitas,
            mascot_tint: MascotTint::Own,
            mascot_name: String::new(),
            agent_mascots: AgentMascots::default(),
            mascot_mood: MascotMood::Quiet,
            mascot_own: None,
            lyrics_online: true,
            equalizer: true,
            agent_links: crate::agent_hooks::Links::default(),
            agents: AgentSettings::default(),
            agent_sessions: AgentSessions::default(),
            agent_page: AgentPage::default(),
            claude_limits: false,
            custom_helpers: Vec::new(),
            video_thumb: true,
            closed_cover: true,
            closed_music: true,
            closed_battery: ClosedBattery::Always,
            battery_style: BatteryStyle::Block,
            taskbar_row: false,
            taskbar_search: true,
            taskbar_hides_dock: true,
            taskbar_win_key: false,
            pull_down: PullPick::default(),
            back_arrow: BackArrow::default(),
            way_up: WayUp::default(),
            one_click_connect: false,
            radio_colors: RadioColors::default(),
            top_bar: TopBar::Off,
            notch_width: NotchWidth::Normal,
            windows_notes: false,
            note_time: NoteTime::default(),
            hide_windows_hud: true,
            in_use_dot: true,
            dnd: false,
            dnd_holds: Default::default(),
            shortcuts: Default::default(),
            clock_date: false,
            time_format: TimeFormat::System,
            date_format: DateFormat::Full,
            appointment_notice: 0,
            todo: TodoSettings::default(),
            moves: MoveSettings::default(),
            style: Style::Classic,
            frost_glass: GlassPrefs::defaults(Style::Frost),
            liquid_glass: GlassPrefs::defaults(Style::Liquid),
            classic_look: SolidPrefs::defaults(Style::Classic),
            smoke_look: SolidPrefs::defaults(Style::Smoke),
            light_look: SolidPrefs::defaults(Style::Light),
            devices: DeviceSettings::default(),
            keep_clipboard: false,
            clip_images: true,
            snip_notice: true,
            shelf_downloads: true,
            shelf_hint: true,
            update_check: true,
        }
    }
}

pub const SCALE_MIN: f32 = 0.8;
pub const SCALE_MAX: f32 = 1.6;
/// Los tiempos hasta la mascota que se pueden elegir (spec de ajustes, 5.3).
pub const MASCOT_AFTER_OPTIONS: [u32; 4] = [30, 60, 90, 180];

/// Qué servicios tienen que estar en marcha con estos ajustes (spec de
/// ajustes, 5.4; D104): lo apagado no gasta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceNeeds {
    /// Las sesiones multimedia: la página Música o el ecualizador.
    pub media: bool,
    /// El volumen maestro (Core Audio): el HUD de volumen o la página Música
    /// (su control de volumen) (O29).
    pub audio: bool,
    /// Pedir letras a LRCLIB.
    pub lyrics: bool,
    /// Los vigilantes Bluetooth del aviso de auriculares.
    pub bluetooth: bool,
    /// El aviso de Internet.
    pub network: bool,
    /// Quién usa el micrófono y la cámara.
    pub in_use: bool,
    /// Oír los iconos de los programas de fondo.
    pub tray_icons: bool,
    /// Los avisos que guarda Windows: el número de la campana.
    pub bell: bool,
    /// El hilo WMI del HUD de brillo.
    pub brightness: bool,
    pub airplane: bool,
    /// El gancho de teclado de Bloq Mayús, Bloq Num, idioma y la tecla que aparta el notch.
    pub keys: bool,
    /// Los servicios de batería de dispositivos (HID, mandos).
    pub devices: bool,
    /// El oyente del portapapeles (`AddClipboardFormatListener`, D142).
    pub clipboard: bool,
}

pub fn needs(s: &Settings) -> ServiceNeeds {
    ServiceNeeds {
        media: s.pages.music || s.equalizer || s.closed_cover || s.closed_music,
        audio: s.huds.volume || s.pages.music || s.taskbar_row,
        lyrics: s.pages.music && s.lyrics_online,
        bluetooth: s.notices.gear != GearNews::Off || s.devices.enabled,
        network: s.notices.network || s.taskbar_row,
        // La mascota también lo mira, para salir en una llamada.
        in_use: s.in_use_dot || s.taskbar_row || (s.mascot && s.antics().calls),
        tray_icons: s.taskbar_row,
        bell: s.taskbar_row || s.windows_notes,
        brightness: s.huds.brightness,
        airplane: s.huds.airplane,
        keys: s.huds.caps_lock
            || s.huds.num_lock
            || s.huds.language
            || s.aside.keys().next().is_some()
            || (s.taskbar_row && s.taskbar_win_key),
        devices: s.devices.enabled,
        clipboard: s.pages.clipboard,
    }
}

/// El monitor elegido entre los conectados, dados como (id, nombre,
/// principal): por id, luego por nombre, luego el principal (D103).
pub fn choose_monitor<'a>(choice: &MonitorChoice, connected: &'a [(String, String, bool)]) -> Option<&'a (String, String, bool)> {
    let primary = || connected.iter().find(|d| d.2).or_else(|| connected.first());
    match choice {
        // Quien sigue al usuario está donde esté; sin más, en la principal.
        MonitorChoice::Primary | MonitorChoice::Mouse | MonitorChoice::Work => primary(),
        MonitorChoice::Named(name) => connected.iter().find(|d| &d.1 == name).or_else(primary),
        MonitorChoice::Device { id, name } => connected
            .iter()
            .find(|d| &d.0 == id)
            .or_else(|| connected.iter().find(|d| &d.1 == name))
            .or_else(primary),
    }
}

/// La pantalla que sigue a la del notch entre las conectadas (en el orden de
/// Windows, el de los números de Ajustes > Pantalla; del último se vuelve al
/// primero), o `None` si no hay otra (D135).
pub fn next_monitor(choice: &MonitorChoice, connected: &[(String, String, bool)]) -> Option<MonitorChoice> {
    if connected.len() < 2 {
        return None;
    }
    let now = choose_monitor(choice, connected)?;
    let at = connected.iter().position(|d| d == now)?;
    let (id, name, _) = &connected[(at + 1) % connected.len()];
    Some(MonitorChoice::Device {
        id: id.clone(),
        name: name.clone(),
    })
}

impl Settings {
    /// Si el notch cerrado no se ve.
    pub fn hidden(&self) -> bool {
        self.minimal && self.closed_hidden
    }

    /// "No molestar" está puesto y calla a `who`.
    pub fn hushes(&self, who: crate::hush::Caller) -> bool {
        self.dnd && self.dnd_holds.holds(who)
    }

    /// Si Windows tiene que callar sus avisos: porque los enseña el notch, o
    /// porque "No molestar" calla los de los programas, salgan donde salgan.
    pub fn calms_windows(&self) -> bool {
        self.windows_notes || self.hushes(crate::hush::Caller::Programs)
    }

    /// Lo que sale, sin sonar.
    pub fn muted(&self) -> bool {
        self.dnd && self.dnd_holds.sounds
    }

    /// Elige el estilo del notch. Pasar al Esmerilado o al Líquido enciende
    /// "Ocultar en capturas", que el cristal necesita para ver lo de detrás;
    /// el usuario puede apagarlo después (D118).
    pub fn choose_style(&mut self, style: Style) {
        if style != self.style && style.is_glass() {
            self.hide_in_capture = true;
        }
        self.style = style;
    }

    /// Los ajustes del cristal de `style`, si es de cristal.
    pub fn glass_prefs(&self, style: Style) -> Option<&GlassPrefs> {
        match style {
            Style::Frost => Some(&self.frost_glass),
            Style::Liquid => Some(&self.liquid_glass),
            Style::Classic | Style::Smoke | Style::Light => None,
        }
    }

    pub fn glass_prefs_mut(&mut self, style: Style) -> Option<&mut GlassPrefs> {
        match style {
            Style::Frost => Some(&mut self.frost_glass),
            Style::Liquid => Some(&mut self.liquid_glass),
            Style::Classic | Style::Smoke | Style::Light => None,
        }
    }

    /// Los de un estilo sin cristal.
    pub fn solid_prefs(&self, style: Style) -> Option<&SolidPrefs> {
        match style {
            Style::Classic => Some(&self.classic_look),
            Style::Smoke => Some(&self.smoke_look),
            Style::Light => Some(&self.light_look),
            Style::Frost | Style::Liquid => None,
        }
    }

    pub fn solid_prefs_mut(&mut self, style: Style) -> Option<&mut SolidPrefs> {
        match style {
            Style::Classic => Some(&mut self.classic_look),
            Style::Smoke => Some(&mut self.smoke_look),
            Style::Light => Some(&mut self.light_look),
            Style::Frost | Style::Liquid => None,
        }
    }

    /// El cristal es una foto de lo de detrás y no una copia continua: el notch
    /// sale en las capturas, y se copiaría a sí mismo (D118).
    pub fn glass_still(&self) -> bool {
        self.style.is_glass() && !self.hide_in_capture
    }

    /// El archivo lo escribió una versión más nueva de la app: se puede leer
    /// (serde ignora lo que no conoce) pero no debe sobrescribirse.
    pub fn from_a_newer_version(&self) -> bool {
        self.settings_version > SETTINGS_VERSION
    }

    /// Acota lo que esté fuera de rango y fija la versión del esquema
    /// (spec de ajustes, 5.4; D103).
    /// La mascota de un ayudante; `None`, o si no tiene la suya, la de todo.
    pub fn mascot_look(&self, who: Option<Who>) -> MascotLook {
        who.and_then(|w| self.own_mascot(w)).cloned().unwrap_or_else(|| MascotLook {
            kind: self.mascot_kind,
            tint: self.mascot_tint,
            name: self.mascot_name.clone(),
        })
    }

    /// La de una de sus sesiones: la suya, con otra figura.
    pub fn guise_look(&self, guise: Option<Guise>) -> MascotLook {
        let look = self.mascot_look(guise.map(|g| g.who));
        figure(look, guise.map_or(0, |g| g.slot))
    }

    /// La suya, si la tiene y está encendida.
    pub fn own_mascot(&self, who: Who) -> Option<&MascotLook> {
        match who {
            Who::Built(h) => self.agent_mascots.get(h),
            Who::Own(_) => self.custom(who)?.mascot.as_ref().filter(|m| m.on).map(|m| &m.look),
        }
    }

    /// La herramienta del usuario que es `who`, si la apuntó.
    pub fn custom(&self, who: Who) -> Option<&CustomHelper> {
        self.custom_helpers.iter().find(|c| c.who() == who)
    }

    /// Apunta una herramienta con ese nombre; `false` si no tiene ninguno o ya
    /// no caben más.
    pub fn add_custom(&mut self, name: &str) -> bool {
        let name = short_name(name.trim(), CUSTOM_NAME_MAX).trim().to_string();
        if name.is_empty() || self.custom_helpers.len() >= CUSTOM_MAX {
            return false;
        }
        let base = slug(&name);
        let free = |id: &String| !taken_id(id) && self.custom_helpers.iter().all(|c| c.id != *id);
        let numbered = (2..).map(|n| {
            let end = format!("-{n}");
            let start: String = base.chars().take(CUSTOM_NAME_MAX - end.len()).collect();
            format!("{}{end}", start.trim_end_matches('-'))
        });
        let id = std::iter::once(base.clone()).chain(numbered).find(free).unwrap_or_default();
        self.custom_helpers.push(CustomHelper {
            id,
            name,
            on: true,
            mascot: None,
        });
        true
    }

    pub fn sanitized(mut self) -> Self {
        self.notch_offset = crate::placement::sanitize_offset(self.notch_offset);
        let short = |s: &str| short_name(s, MASCOT_NAME_MAX);
        self.mascot_name = short(&self.mascot_name);
        self.tour_offers = self.tour_offers.min(crate::tour::OFFERS);
        // A mano puede haber `id` que no valen o repetidos.
        let mut seen: Vec<String> = Vec::new();
        self.custom_helpers.retain(|c| {
            let ok = valid_id(&c.id) && !taken_id(&c.id) && !seen.contains(&c.id);
            seen.push(c.id.clone());
            ok
        });
        self.custom_helpers.truncate(CUSTOM_MAX);
        for c in &mut self.custom_helpers {
            c.name = short_name(&c.name, CUSTOM_NAME_MAX);
            if let Some(m) = &mut c.mascot {
                m.look.name = short(&m.look.name);
            }
        }
        for h in Helper::ALL {
            if let Some(m) = self.agent_mascots.at(h) {
                m.look.name = short(&m.look.name);
            }
        }
        // Hasta la v3 el cristal sacaba el notch de las capturas por su
        // cuenta; desde la v4 lo decide el interruptor (D118).
        if self.settings_version < 4 && self.style.is_glass() {
            self.hide_in_capture = true;
        }
        self.settings_version = SETTINGS_VERSION;
        self.frost_glass = self.frost_glass.clamped(Style::Frost);
        self.liquid_glass = self.liquid_glass.clamped(Style::Liquid);
        self.classic_look = self.classic_look.clamped(Style::Classic);
        self.smoke_look = self.smoke_look.clamped(Style::Smoke);
        self.light_look = self.light_look.clamped(Style::Light);
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(SCALE_MIN, SCALE_MAX)
        } else {
            1.0
        };
        let p = &mut self.pomodoro;
        p.focus_min = p.focus_min.clamp(1, 120);
        p.short_min = p.short_min.clamp(1, 60);
        p.long_min = p.long_min.clamp(1, 60);
        p.long_every = p.long_every.min(8);
        let d = &mut self.devices;
        d.low_threshold = d.low_threshold.clamp(LOW_THRESHOLD_RANGE.0, LOW_THRESHOLD_RANGE.1);
        let mut seen = Vec::with_capacity(d.hidden.len());
        for id in std::mem::take(&mut d.hidden) {
            if !id.is_empty() && !seen.contains(&id) {
                seen.push(id);
            }
        }
        d.hidden = seen;
        for n in [&mut p.focus_name, &mut p.short_name, &mut p.long_name] {
            *n = clean_name(n);
        }
        let w = &mut self.water;
        w.every_min = w.every_min.clamp(15, 240);
        w.goal_ml = w.goal_ml.clamp(250, 5_000);
        w.sip_ml = w.sip_ml.clamp(50, 1_000);
        w.from_hour = w.from_hour.min(24);
        w.to_hour = w.to_hour.min(24);
        if w.from_hour > w.to_hour {
            std::mem::swap(&mut w.from_hour, &mut w.to_hour);
        }
        if w.from_hour == w.to_hour {
            let d = WaterSettings::default();
            w.from_hour = d.from_hour;
            w.to_hour = d.to_hour;
        }
        self.agents.done_after_s = self.agents.done_after_s.min(DONE_AFTER_MAX);
        self.todo.snooze_min = self.todo.snooze_min.clamp(1, 60);
        self.moves.every_min = self.moves.every_min.clamp(MOVE_RANGE.0, MOVE_RANGE.1);
        // Un número que nadie pudo elegir no enciende el aviso.
        if !crate::appointments::LEAD_OPTIONS.contains(&self.appointment_notice) {
            self.appointment_notice = 0;
        }
        self.mascot_after_s = *MASCOT_AFTER_OPTIONS
            .iter()
            .min_by_key(|o| o.abs_diff(self.mascot_after_s))
            .unwrap_or(&90);
        let pg = &self.pages;
        if !(pg.music || pg.pomodoro || pg.water || pg.shelf || pg.todo || pg.devices || pg.clipboard || pg.agents) {
            self.pages.music = true;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_bar_is_hidden_unless_you_said_no() {
        let of = |json| serde_json::from_str::<Settings>(json).unwrap().sanitized().hide_windows_hud;
        assert!(Settings::default().hide_windows_hud && of("{}") && of(r#"{"hide_windows_hud":"x"}"#));
        assert!(!of(r#"{"hide_windows_hud":false}"#), "lo que ya estaba elegido se queda");
    }

    #[test]
    fn the_battery_of_rusty_files_is_the_one_its_dock_shows() {
        use BatteryStyle::*;
        assert_eq!(Rusty.drawn(Some((true, true))), Block, "el bloque manda, como allí");
        assert_eq!(Rusty.drawn(Some((false, true))), Level);
        assert_eq!(Rusty.drawn(Some((false, false))), Symbol);
        assert_eq!(Rusty.drawn(None), BatteryStyle::default(), "sin Rusty Files, la de fábrica");
        assert_eq!(BatteryStyle::default(), Block);
        assert_eq!(Settings::default().battery_style, Block);
        assert_eq!(Symbol.drawn(Some((true, true))), Symbol, "la elegida aquí no cambia");
    }

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert!(s.video_thumb);
        assert_eq!(
            (
                s.water.goal_ml,
                s.water.sip_ml,
                s.water.every_min,
                s.water.from_hour,
                s.water.to_hour
            ),
            (1500, 250, 60, 9, 18)
        );
        assert_eq!((s.pomodoro.focus_min, s.pomodoro.short_min, s.pomodoro.long_min), (25, 5, 15));
        assert!(s.autostart && s.update_check && s.mascot && s.hide_fullscreen && !s.minimal);
        assert!(!s.hide_in_capture, "el notch sale en las capturas salvo que se pida");
        assert_eq!(s.scale, 1.0);
        assert_eq!(s.monitor, MonitorChoice::Primary);
        assert_eq!(s.language, Language::En);
        assert!(!s.lyrics_mode);
    }

    #[test]
    fn the_page_order_survives_unknown_repeated_and_missing_keys() {
        let o = PageOrder::from_keys(&["todo", "nope", "music", "todo"]);
        assert_eq!(
            o.keys(),
            ["todo", "music", "pomodoro", "water", "shelf", "devices", "clipboard", "agents"]
        );
        let mut s = Settings::default();
        s.pages.order = o;
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains(r#""order":["todo","music","pomodoro","water","shelf","devices","clipboard","agents"]"#),
            "{json}"
        );
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.pages.order, o);
        // Un archivo de antes, sin orden, tiene el de serie.
        let old: Settings = serde_json::from_str(r#"{"pages": {"music": true}}"#).unwrap();
        assert_eq!(old.pages.order, PageOrder::default());
        let junk: Settings = serde_json::from_str(r#"{"pages": {"order": 7}, "time_format": "Nope"}"#).unwrap();
        assert_eq!(junk.pages.order, PageOrder::default());
        assert_eq!(junk.time_format, TimeFormat::System);
    }

    #[test]
    fn a_page_moves_up_or_down_one_place_and_never_out() {
        let mut o = PageOrder::default();
        o.shift(1, -1);
        assert_eq!(o.keys()[..2], ["pomodoro", "music"]);
        o.shift(0, -1);
        o.shift(7, 1);
        o.shift(9, 1);
        assert_eq!(
            o.keys(),
            ["pomodoro", "music", "water", "shelf", "todo", "devices", "clipboard", "agents"]
        );
    }

    #[test]
    fn phase_names_keep_their_spaces_but_not_control_chars_nor_length() {
        let mut s = Settings::default();
        s.pomodoro.focus_name = "Descansa la ".into();
        s.pomodoro.short_name = "a
b	c"
        .into();
        s.pomodoro.long_name = "x".repeat(40);
        s.pomodoro.long_every = 99;
        let s = s.sanitized();
        assert_eq!(s.pomodoro.focus_name, "Descansa la ", "se está escribiendo");
        assert_eq!(s.pomodoro.short_name, "abc");
        assert_eq!(s.pomodoro.long_name.chars().count(), PHASE_NAME_MAX);
        assert_eq!(s.pomodoro.long_every, 8);
    }

    #[test]
    fn sanitize_clamps_every_number() {
        let mut s = Settings::default();
        s.scale = 3.0;
        s.water.from_hour = 20;
        s.water.to_hour = 8;
        s.water.every_min = 5;
        s.water.goal_ml = 10;
        s.water.sip_ml = 5000;
        s.pomodoro.focus_min = 500;
        s.pomodoro.short_min = 99;
        s.todo.snooze_min = 0;
        s.appointment_notice = 7;
        assert_eq!(s.clone().sanitized().appointment_notice, 0, "nadie pudo elegir siete");
        s.appointment_notice = 15;
        assert_eq!(s.clone().sanitized().appointment_notice, 15);
        s.mascot_after_s = 100;
        s.settings_version = 99;
        let s = s.sanitized();
        assert_eq!(s.scale, 1.6);
        assert_eq!((s.water.from_hour, s.water.to_hour), (8, 20), "se intercambian");
        assert_eq!(s.water.every_min, 15);
        assert_eq!((s.water.goal_ml, s.water.sip_ml), (250, 1000));
        assert_eq!((s.pomodoro.focus_min, s.pomodoro.short_min), (120, 60));
        assert_eq!(s.todo.snooze_min, 1);
        assert_eq!(s.mascot_after_s, 90);
        assert_eq!(s.settings_version, SETTINGS_VERSION);
        let mut z = Settings::default();
        z.pomodoro.focus_min = 0;
        assert_eq!(z.sanitized().pomodoro.focus_min, 1);
    }

    #[test]
    fn v1_reads_into_v2_without_losing_anything() {
        let json = r#"{"settings_version":1,"minimal":true,"language":"En",
            "pomodoro":{"focus_min":30,"short_min":5,"long_min":15},
            "water":{"goal_ml":2000,"sip_ml":250,"reminders":true,"every_min":60,"from_hour":9,"to_hour":18}}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        let s = s.sanitized();
        assert_eq!((s.pomodoro.focus_min, s.water.goal_ml), (30, 2000));
        assert!(s.minimal);
        assert_eq!(s.pages, PageToggles::default());
        assert!(s.pages.music && s.pages.pomodoro && s.pages.water && s.pages.shelf && s.pages.todo);
        assert!(s.pomodoro.auto_breaks && s.pomodoro.open_on_end && s.pomodoro.sound);
        // Los ajustes del Pomodoro de antes de D126 leen lo de siempre.
        assert_eq!(s.pomodoro.long_every, 4);
        assert!(!s.pomodoro.auto_focus && !s.pomodoro.start_on_launch);
        assert!(s.pomodoro.focus_name.is_empty());
        assert!(!s.language_chosen);
        assert_eq!(s.settings_version, SETTINGS_VERSION);
    }

    #[test]
    fn v2_reads_with_the_notch_in_captures_unless_glass() {
        let s: Settings = serde_json::from_str(r#"{"settings_version":2,"minimal":true,"style":"Smoke"}"#).unwrap();
        let s = s.sanitized();
        assert!(s.minimal && !s.hide_in_capture);
        assert_eq!(s.style, Style::Smoke);
        assert_eq!(s.settings_version, SETTINGS_VERSION);
        let glass: Settings = serde_json::from_str(r#"{"settings_version":2,"style":"Liquid"}"#).unwrap();
        assert!(glass.sanitized().hide_in_capture, "el cristal ya lo dejaba fuera (D118)");
        let on: Settings = serde_json::from_str(r#"{"settings_version":3,"hide_in_capture":true}"#).unwrap();
        assert!(on.hide_in_capture);
        let bad: Settings = serde_json::from_str(r#"{"settings_version":3,"hide_in_capture":"x"}"#).unwrap();
        assert!(!bad.hide_in_capture);
    }

    #[test]
    fn v3_with_glass_keeps_the_notch_out_of_captures() {
        // En la beta.3 el cristal sacaba el notch de las capturas por su
        // cuenta: al pasar a la v4 el interruptor lo dice (D118).
        let glass: Settings = serde_json::from_str(r#"{"settings_version":3,"style":"Liquid","hide_in_capture":false}"#).unwrap();
        let glass = glass.sanitized();
        assert!(glass.hide_in_capture);
        assert_eq!(glass.settings_version, SETTINGS_VERSION);
        let plain: Settings = serde_json::from_str(r#"{"settings_version":3,"style":"Smoke"}"#).unwrap();
        assert!(!plain.sanitized().hide_in_capture);
        // Ya en la v4 manda lo guardado, aunque sea con el cristal.
        let v4: Settings = serde_json::from_str(r#"{"settings_version":4,"style":"Frost","hide_in_capture":false}"#).unwrap();
        assert!(!v4.sanitized().hide_in_capture);
    }

    #[test]
    fn an_unknown_alert_sound_is_brimsys() {
        for (text, want) in [
            (r#"{}"#, AlertSound::Notchi),
            (r#"{"alert_sound":"Trumpet"}"#, AlertSound::Notchi),
            (r#"{"alert_sound":"Glass"}"#, AlertSound::Glass),
            (r#"{"alert_sound":"Windows"}"#, AlertSound::Windows),
            (r#"{"alert_sound":"Off"}"#, AlertSound::Off),
        ] {
            let s: Settings = serde_json::from_str(text).unwrap();
            assert_eq!(s.alert_sound, want, "{text}");
        }
    }

    #[test]
    fn v4_settings_get_glass_defaults() {
        use crate::glass_prefs::GlassPrefs;
        let s: Settings = serde_json::from_str(r#"{"settings_version":4,"style":"Liquid"}"#).unwrap();
        let s = s.sanitized();
        assert_eq!(s.settings_version, SETTINGS_VERSION);
        assert_eq!(s.liquid_glass, GlassPrefs::defaults(Style::Liquid));
        assert_eq!(s.frost_glass, GlassPrefs::defaults(Style::Frost));
        assert_eq!(Settings::default().liquid_glass, GlassPrefs::defaults(Style::Liquid));
        assert_eq!(Settings::default().frost_glass, GlassPrefs::defaults(Style::Frost));
    }

    #[test]
    fn glass_prefs_survive_garbage() {
        use crate::glass_prefs::{GlassPrefs, BLUR};
        let s: Settings =
            serde_json::from_str(r#"{"scale":1.2,"liquid_glass":{"blur":"mucho","rim":1.5,"mode":"Nope"},"frost_glass":{"blur":99}}"#)
                .unwrap();
        let s = s.sanitized();
        let d = GlassPrefs::defaults(Style::Liquid);
        assert_eq!(s.liquid_glass.rim, 1.5);
        assert_eq!(s.liquid_glass.blur, d.blur);
        assert_eq!(s.liquid_glass.mode, d.mode);
        assert_eq!(s.frost_glass.blur, BLUR.max);
        assert_eq!(s.scale, 1.2, "el resto del archivo no se pierde");
        // Ni un objeto: los de serie, sin romper la carga.
        let s: Settings = serde_json::from_str(r#"{"liquid_glass":"x","scale":1.1}"#).unwrap();
        assert_eq!(s.liquid_glass, d);
        assert_eq!(s.scale, 1.1);
    }

    #[test]
    fn each_glass_keeps_its_prefs() {
        let mut s = Settings::default();
        s.choose_style(Style::Liquid);
        s.glass_prefs_mut(Style::Liquid).unwrap().blur = 2.0;
        let frost = s.frost_glass;
        s.choose_style(Style::Frost);
        assert_eq!(s.frost_glass, frost);
        assert_eq!(s.glass_prefs(Style::Liquid).unwrap().blur, 2.0);
        assert!(s.glass_prefs(Style::Classic).is_none());
        assert!(s.glass_prefs_mut(Style::Smoke).is_none());
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.liquid_glass.blur, 2.0, "se guarda y se vuelve a leer");
    }

    #[test]
    fn each_plain_style_keeps_its_own_look() {
        let s: Settings = serde_json::from_str(r#"{"smoke_look":{"opacity":0.1,"edge":"x"},"light_look":7}"#).unwrap();
        let s = s.sanitized();
        assert_eq!(s.smoke_look.opacity, crate::style_presets::OPACITY.min);
        assert_eq!(s.smoke_look.edge, 1.0);
        assert_eq!(s.light_look, SolidPrefs::defaults(Style::Light));
        assert_eq!(s.classic_look, SolidPrefs::defaults(Style::Classic));
        for style in [Style::Classic, Style::Smoke, Style::Frost, Style::Liquid, Style::Light] {
            assert!(s.solid_prefs(style).is_some() != s.glass_prefs(style).is_some());
        }
    }

    #[test]
    fn glass_stands_still_only_while_the_notch_is_in_captures() {
        let mut s = Settings::default();
        assert!(!s.glass_still());
        s.choose_style(Style::Frost);
        assert!(!s.glass_still());
        s.hide_in_capture = false;
        assert!(s.glass_still());
    }

    #[test]
    fn choosing_a_glass_style_hides_the_notch_in_captures() {
        let mut s = Settings::default();
        s.choose_style(Style::Liquid);
        assert!(s.style == Style::Liquid && s.hide_in_capture);
        // Apagarlo después es cosa del usuario, y volver a otro estilo no lo toca.
        s.hide_in_capture = false;
        s.choose_style(Style::Liquid);
        assert!(!s.hide_in_capture, "elegir el que ya está no lo vuelve a encender");
        s.choose_style(Style::Classic);
        assert!(!s.hide_in_capture);
        s.hide_in_capture = true;
        s.choose_style(Style::Light);
        assert!(s.hide_in_capture);
    }

    #[test]
    fn at_least_one_page_stays_on() {
        let mut s = Settings::default();
        s.pages = PageToggles {
            music: false,
            pomodoro: false,
            water: false,
            shelf: false,
            todo: false,
            devices: false,
            clipboard: false,
            agents: false,
            order: PageOrder::default(),
        };
        assert!(s.clone().sanitized().pages.music);
        s.pages.agents = true;
        assert!(!s.sanitized().pages.music, "la de los agentes basta");
    }

    #[test]
    fn needs_follow_the_toggles() {
        let all = ServiceNeeds {
            media: true,
            audio: true,
            lyrics: true,
            bluetooth: true,
            network: true,
            in_use: true,
            tray_icons: false,
            bell: false,
            brightness: true,
            airplane: true,
            keys: true,
            devices: false,
            clipboard: true,
        };
        assert_eq!(needs(&Settings::default()), all);
        let mut s = Settings::default();
        s.taskbar_row = true;
        assert!(needs(&s).bell);
        s.taskbar_row = false;
        s.pages.music = false;
        assert!(needs(&s).media && !needs(&s).lyrics, "sin Música con el ecualizador");
        s.equalizer = false;
        (s.closed_cover, s.closed_music) = (false, false);
        assert!(!needs(&s).media, "la miniatura sola no arranca los medios");
        s.closed_music = true;
        assert!(needs(&s).media, "el título de la canción arranca los medios");
        s.closed_music = false;
        s.closed_cover = true;
        assert!(needs(&s).media, "la carátula arranca los medios");
        s.closed_cover = false;
        assert!(s.video_thumb);
        let mut c = Settings::default();
        (c.in_use_dot, c.taskbar_row, c.mascot) = (false, false, true);
        let own = c.antics();
        let calls = |on| crate::antics::Antics { calls: on, ..own };
        c.mascot_own = Some(calls(true));
        assert!(needs(&c).in_use, "la mascota sale en una llamada");
        c.mascot_own = Some(calls(false));
        assert!(!needs(&c).in_use);
        let mut k = Settings::default();
        k.huds.caps_lock = false;
        k.huds.language = false;
        k.aside.first = crate::step_aside::Trigger::Off;
        assert!(needs(&k).keys, "Bloq Num solo");
        k.aside = Settings::default().aside;
        k.huds.num_lock = false;
        assert!(needs(&k).keys, "Mayús aparta el notch");
        k.aside.first = crate::step_aside::Trigger::Off;
        assert!(!needs(&k).keys);
        k.huds.language = true;
        assert!(needs(&k).keys);
        // La fila enseña la red y el sonido: sin ella, cada uno a lo suyo.
        let mut o = Settings::default();
        o.taskbar_row = false;
        o.lyrics_online = false;
        o.notices.gear = GearNews::Off;
        o.notices.network = false;
        o.huds.brightness = false;
        let n = needs(&o);
        assert!(!n.lyrics && !n.bluetooth && !n.network && !n.brightness && n.media);
        let mut v = Settings::default();
        v.taskbar_row = false;
        v.huds.volume = false;
        assert!(needs(&v).audio, "la página Música tiene su volumen");
        v.pages.music = false;
        assert!(!needs(&v).audio, "sin HUD ni Música, sin servicio de volumen");
    }

    #[test]
    fn the_taskbar_row_is_off_until_asked_for_and_brings_what_it_shows() {
        let mut s = Settings::default();
        assert!(!s.taskbar_row && s.taskbar_search && !s.taskbar_win_key);
        s.huds.volume = false;
        s.pages.music = false;
        s.notices.network = false;
        assert!(!needs(&s).audio && !needs(&s).network);
        s.taskbar_row = true;
        assert!(needs(&s).audio && needs(&s).network && needs(&s).tray_icons);
    }

    #[test]
    fn hover_delays() {
        assert_eq!(HoverOpen::Instant.open_delay_s(), Some(0.0));
        assert_eq!(HoverOpen::Fast.open_delay_s(), Some(0.06));
        assert_eq!(HoverOpen::Normal.open_delay_s(), Some(0.12));
        assert_eq!(HoverOpen::Slow.open_delay_s(), Some(0.30));
        assert_eq!(HoverOpen::ClickOnly.open_delay_s(), None);
        assert_eq!(Settings::default().hover, HoverOpen::Normal);
    }

    #[test]
    fn the_close_delay_stays_as_it_was_and_reads_leniently() {
        assert_eq!(Settings::default().hover_close, HoverClose::Normal);
        assert_eq!(HoverClose::Normal.close_delay_s(), 0.35);
        assert!(HoverClose::Fast.close_delay_s() < 0.35 && HoverClose::Slow.close_delay_s() > 0.35);
        let s: Settings = serde_json::from_str(r#"{"hover_close":"Fast"}"#).unwrap();
        assert_eq!(s.hover_close, HoverClose::Fast);
        let s: Settings = serde_json::from_str(r#"{"hover_close":"Instant"}"#).unwrap();
        assert_eq!(s.hover_close.close_delay_s(), 0.0);
        let s: Settings = serde_json::from_str(r#"{"hover_close":"Someday"}"#).unwrap();
        assert_eq!(s.hover_close, HoverClose::Normal);
    }

    #[test]
    fn a_missing_monitor_falls_back_and_is_kept() {
        let dev = |id: &str, name: &str, primary: bool| (id.to_string(), name.to_string(), primary);
        let want = MonitorChoice::Device {
            id: "A".into(),
            name: r"\.\DISPLAY2".into(),
        };
        let only_b = [dev("B", r"\.\DISPLAY1", true)];
        assert_eq!(choose_monitor(&want, &only_b).unwrap().0, "B");
        let both = [dev("B", r"\.\DISPLAY1", true), dev("A", r"\.\DISPLAY3", false)];
        assert_eq!(choose_monitor(&want, &both).unwrap().0, "A", "por id aunque cambie el nombre");
        let named = MonitorChoice::Named(r"\.\DISPLAY3".into());
        assert_eq!(choose_monitor(&named, &both).unwrap().0, "A");
        assert_eq!(choose_monitor(&MonitorChoice::Primary, &both).unwrap().0, "B");
        assert!(choose_monitor(&MonitorChoice::Primary, &[]).is_none());
        assert_eq!(choose_monitor(&MonitorChoice::Mouse, &both).unwrap().0, "B");
    }

    #[test]
    fn following_is_saved_by_name_and_an_unknown_choice_is_the_main_display() {
        for (choice, saved) in [
            (MonitorChoice::Mouse, r#"{"monitor":"Mouse"}"#),
            (MonitorChoice::Work, r#"{"monitor":"Work"}"#),
        ] {
            let s: Settings = serde_json::from_str(saved).unwrap();
            assert_eq!(s.monitor, choice);
            assert_eq!(serde_json::to_value(&s).unwrap()["monitor"], serde_json::to_value(&choice).unwrap());
        }
        // Lo que hace un Brimsy que aún no conoce una elección; lo demás, igual.
        let s: Settings = serde_json::from_str(r#"{"monitor":"Moon","minimal":true}"#).unwrap();
        assert!(s.monitor == MonitorChoice::Primary && s.minimal);
    }

    #[test]
    fn the_closed_battery_shows_by_default_and_reads_leniently() {
        assert_eq!(Settings::default().closed_battery, ClosedBattery::Always);
        let s: Settings = serde_json::from_str(r#"{"closed_battery":"Low"}"#).unwrap();
        assert_eq!(s.closed_battery, ClosedBattery::Low);
        let s: Settings = serde_json::from_str(r#"{"closed_battery":"Sometimes"}"#).unwrap();
        assert_eq!(s.closed_battery, ClosedBattery::Always);
        let shown = |b: ClosedBattery| (b.shows(false), b.shows(true));
        assert_eq!(shown(ClosedBattery::Always), (true, true));
        assert_eq!(shown(ClosedBattery::Low), (false, true));
        assert_eq!(shown(ClosedBattery::Never), (false, false));
    }

    #[test]
    fn right_click_minimizes_by_default_and_reads_leniently() {
        assert_eq!(Settings::default().right_click, RightClick::Minimal);
        let s: Settings = serde_json::from_str(r#"{"right_click":"NextMonitor"}"#).unwrap();
        assert_eq!(s.right_click, RightClick::NextMonitor);
        let s: Settings = serde_json::from_str(r#"{"right_click":"Sideways"}"#).unwrap();
        assert_eq!(s.right_click, RightClick::Minimal);
    }

    #[test]
    fn next_monitor_cycles_through_the_connected_ones() {
        let dev = |id: &str, name: &str, primary: bool| (id.to_string(), name.to_string(), primary);
        let three = [
            dev("A", r"\.\DISPLAY1", true),
            dev("B", r"\.\DISPLAY2", false),
            dev("C", r"\.\DISPLAY3", false),
        ];
        let on = |id: &str, name: &str| MonitorChoice::Device {
            id: id.into(),
            name: name.into(),
        };
        // Desde el principal (o siguiéndolo) pasa al siguiente de la lista.
        assert_eq!(next_monitor(&MonitorChoice::Primary, &three), Some(on("B", r"\.\DISPLAY2")));
        assert_eq!(next_monitor(&on("B", r"\.\DISPLAY2"), &three), Some(on("C", r"\.\DISPLAY3")));
        // Del último vuelve al primero.
        assert_eq!(next_monitor(&on("C", r"\.\DISPLAY3"), &three), Some(on("A", r"\.\DISPLAY1")));
        // Un monitor que ya no está cuenta como el principal.
        assert_eq!(next_monitor(&on("Z", r"\.\DISPLAY9"), &three), Some(on("B", r"\.\DISPLAY2")));
        // Con uno solo (o ninguno) no hay adónde ir.
        assert_eq!(next_monitor(&MonitorChoice::Primary, &three[..1]), None);
        assert_eq!(next_monitor(&MonitorChoice::Primary, &[]), None);
    }

    #[test]
    fn an_impossible_value_falls_back_to_default() {
        let s: Settings = serde_json::from_str(
            r#"{"settings_version":2,"hover":"Sideways","style":7,"pomodoro":{"focus_min":"x"},"huds":{"volume":false}}"#,
        )
        .unwrap();
        assert_eq!(s.hover, HoverOpen::Normal);
        assert_eq!(s.style, Style::Classic);
        assert_eq!(s.pomodoro.focus_min, 25);
        assert!(!s.huds.volume && s.huds.brightness);
    }

    #[test]
    fn the_mascot_is_bolitas_unless_another_is_chosen() {
        let kind = |json| serde_json::from_str::<Settings>(json).unwrap().mascot_kind;
        assert_eq!(kind("{}"), MascotKind::Bolitas);
        assert_eq!(kind(r#"{"mascot_kind":"Michi"}"#), MascotKind::Michi);
        assert_eq!(kind(r#"{"mascot_kind":"Dragon"}"#), MascotKind::Bolitas, "de una versión más nueva");
    }

    #[test]
    fn a_helper_without_its_own_mascot_gets_the_one_for_everything() {
        let mut s = Settings {
            mascot_kind: MascotKind::Pixel,
            mascot_name: "Pip".into(),
            ..Settings::default()
        };
        assert_eq!(s.mascot_look(Some(Helper::Claude.into())), s.mascot_look(None));
        s.agent_mascots.turn(Helper::Claude, true, s.mascot_kind);
        let own = s.mascot_look(Some(Helper::Claude.into()));
        assert_eq!((own.kind, own.tint, own.name.as_str()), (MascotKind::Pixel, MascotTint::Orange, ""));
        s.agent_mascots.at(Helper::Claude).as_mut().unwrap().look.name = "Clem\n and a very long name".into();
        s = s.sanitized();
        assert_eq!(s.mascot_look(Some(Helper::Claude.into())).name, "Clem and a very ");
        assert_eq!(s.mascot_look(Some(Helper::Codex.into())).name, "Pip");
        // Apagada se guarda.
        s.agent_mascots.turn(Helper::Claude, false, MascotKind::Bolitas);
        assert_eq!(s.mascot_look(Some(Helper::Claude.into())).name, "Pip");
        let mut back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        back.agent_mascots.turn(Helper::Claude, true, MascotKind::Bolitas);
        assert_eq!(back.mascot_look(Some(Helper::Claude.into())).kind, MascotKind::Pixel);
        let odd = r#"{"mascot_tint":"Plaid","agent_mascots":{"claude":3,"codex":{"on":true,"tint":"Plaid","kind":"Buh"}}}"#;
        let odd: Settings = serde_json::from_str(odd).unwrap();
        assert_eq!((odd.mascot_tint, odd.agent_mascots.get(Helper::Claude)), (MascotTint::Own, None));
        assert_eq!(odd.mascot_look(Some(Helper::Codex.into())).kind, MascotKind::Buh);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s: Settings = serde_json::from_str(r#"{"settings_version":1,"minimal":true}"#).unwrap();
        assert!(s.minimal);
        assert_eq!(s.water.goal_ml, 1500);
        assert_eq!(s.monitor, MonitorChoice::Primary);
        assert!(s.follow_rusty_skin, "sin elegir, sigue la skin de Rusty Files");
        let s: Settings = serde_json::from_str(r#"{"follow_rusty_skin":false}"#).unwrap();
        assert!(!s.follow_rusty_skin);
        let s: Settings = serde_json::from_str(r#"{"follow_rusty_skin":"sí"}"#).unwrap();
        assert!(s.follow_rusty_skin, "un valor ilegible toma el de serie");
    }

    #[test]
    fn v5_file_keeps_devices_off() {
        let s: Settings = serde_json::from_str(r#"{"settings_version":5,"notices":{"headphones":false}}"#).unwrap();
        let s = s.sanitized();
        assert!(!s.devices.enabled);
        assert!(s.devices.in_bar && s.devices.low_alert);
        assert_eq!(s.devices.low_threshold, 15);
        assert!(!s.pages.devices);
        let n = needs(&s);
        assert!(!n.devices);
        assert_eq!(s.notices.gear, GearNews::Off);
        assert!(!n.bluetooth);
        assert_eq!(s.settings_version, 6);
    }

    #[test]
    fn a_dragged_page_pushes_the_ones_between() {
        let mut o = PageOrder([0, 1, 2, 3, 4, 5, 6, 7]);
        o.move_to(0, 3);
        assert_eq!(o.0, [1, 2, 3, 0, 4, 5, 6, 7]);
        o.move_to(3, 0);
        assert_eq!(o.0, [0, 1, 2, 3, 4, 5, 6, 7]);
        o.move_to(2, 2);
        o.move_to(1, 9);
        assert_eq!(o.0, [0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn v5_order_gets_devices_last() {
        let s: Settings =
            serde_json::from_str(r#"{"settings_version":5,"pages":{"order":["todo","music","pomodoro","water","shelf","apps"]}}"#).unwrap();
        assert_eq!(s.pages.order.keys().first(), Some(&"todo"));
        assert_eq!(s.pages.order.keys().last(), Some(&"agents"));
        assert_eq!(s.pages.order.keys()[5], "devices");
    }

    #[test]
    fn a_file_from_the_apps_drawer_era_loads_without_it() {
        // D146: el cajón de aplicaciones se quitó. Su página, su interruptor
        // y su lista se ignoran al leer y no vuelven a escribirse.
        let s: Settings = serde_json::from_str(
            r#"{"settings_version":6,"pages":{"apps":true,"shelf":false,"order":["apps","todo","music"]},
                "apps":{"items":[{"path":"C:\\x\\A.lnk","name":"A"}]}}"#,
        )
        .unwrap();
        let s = s.sanitized();
        assert!(!s.pages.shelf, "lo demás de la página se conserva");
        assert_eq!(s.pages.order.keys()[..2], ["todo", "music"]);
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("apps"), "{json}");
    }

    #[test]
    fn a_file_without_the_clipboard_gets_it_on_and_unsaved() {
        // D142: la página nueva aparece encendida y al final; el historial
        // no se guarda en disco hasta que se pida.
        let s: Settings = serde_json::from_str(r#"{"settings_version":6,"pages":{"music":true}}"#).unwrap();
        let s = s.sanitized();
        assert!(s.pages.clipboard);
        assert!(!s.keep_clipboard);
        assert!(needs(&s).clipboard);
        let mut off = s.clone();
        off.pages.clipboard = false;
        assert!(!needs(&off).clipboard, "apagada, nadie escucha el portapapeles");
        let s: Settings = serde_json::from_str(r#"{"pages":{"clipboard":"x"},"keep_clipboard":3}"#).unwrap();
        assert!(s.pages.clipboard && !s.keep_clipboard, "lo imposible toma el de serie");
    }

    #[test]
    fn threshold_is_clamped() {
        let mut s = Settings::default();
        s.devices.low_threshold = 2;
        assert_eq!(s.clone().sanitized().devices.low_threshold, 5);
        s.devices.low_threshold = 90;
        assert_eq!(s.sanitized().devices.low_threshold, 50);
    }

    #[test]
    fn hidden_ids_are_cleaned() {
        let mut s = Settings::default();
        s.devices.hidden = vec!["ctr:a".into(), "".into(), "ctr:a".into(), "ctr:b".into()];
        assert_eq!(s.sanitized().devices.hidden, vec!["ctr:a".to_string(), "ctr:b".to_string()]);
    }

    #[test]
    fn gear_news_reads_the_old_switch() {
        let read = |v: &str| {
            serde_json::from_str::<NoticeToggles>(&format!(r#"{{"headphones":{v}}}"#))
                .unwrap()
                .gear
        };
        assert_eq!(read("true"), GearNews::All);
        assert_eq!(read("false"), GearNews::Off);
        assert_eq!(read("7"), GearNews::All, "un valor ilegible toma el de serie");
        for g in [GearNews::All, GearNews::Audio, GearNews::Off] {
            assert_eq!(read(&serde_json::to_string(&g).unwrap()), g);
        }
        assert!(GearNews::All.wants(false) && GearNews::Audio.wants(true));
        assert!(!GearNews::Audio.wants(false) && !GearNews::Off.wants(true));
    }

    #[test]
    fn devices_need_bluetooth() {
        let mut s = Settings::default();
        s.notices.gear = GearNews::Off;
        s.devices.enabled = true;
        let n = needs(&s);
        assert!(n.devices && n.bluetooth);
    }

    #[test]
    fn round_trip_v6() {
        let mut s = Settings::default();
        s.devices.enabled = true;
        s.devices.hidden = vec!["hid:046D:C52B".into()];
        s.pages.devices = true;
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn round_trips_through_json() {
        let mut s = Settings::default();
        s.monitor = MonitorChoice::Named(r"\\.\DISPLAY2".into());
        s.language = Language::Es;
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn a_file_from_a_newer_version_is_recognised() {
        let s: Settings = serde_json::from_str(r#"{"settings_version":7,"future_field":true}"#).unwrap();
        assert!(s.from_a_newer_version());
        assert!(!Settings::default().from_a_newer_version());
        // Sanear no borra la evidencia antes de que la app decida no escribir.
        assert!(!s.clone().sanitized().from_a_newer_version());
    }
    #[test]
    fn several_helpers_stand_side_by_side_unless_told_otherwise() {
        let read = |json: &str| serde_json::from_str::<AgentSettings>(json).unwrap().several;
        assert_eq!(read("{}"), Several::Together);
        assert_eq!(read(r#"{"several":"Plaid"}"#), Several::Together);
        let s = AgentSettings {
            several: Several::First(Helper::Codex),
            ..Default::default()
        };
        assert_eq!(read(&serde_json::to_string(&s).unwrap()), s.several);
        // Los de serie se escriben como siempre, y los del usuario por su clave.
        assert_eq!(read(r#"{"several":{"First":"Codex"}}"#), Several::First(Helper::Codex));
        let own = Who::of("bot");
        let Who::Own(key) = own else { panic!("{own:?}") };
        let s = AgentSettings {
            several: Several::FirstOwn(key),
            ..s
        };
        assert_eq!(read(&serde_json::to_string(&s).unwrap()), s.several);
    }

    #[test]
    fn your_own_tools_get_an_id_of_their_own() {
        let mut s = Settings::default();
        assert!(!s.add_custom("  \u{200b} "));
        for name in [
            "My Tool!",
            "my tool",
            "Claude",
            "¿¿??",
            "A very long name for a tool that goes on",
            "Ab",
        ] {
            assert!(s.add_custom(name), "{name}");
        }
        let ids: Vec<&str> = s.custom_helpers.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["my-tool", "my-tool-2", "claude-2", "tool", "a-very-long-name-for", "ab"]);
        assert!(s.custom_helpers.iter().all(|c| c.name.chars().count() <= CUSTOM_NAME_MAX && c.on));
        assert!(s.add_custom("g") && s.add_custom("h") && !s.add_custom("i"), "como mucho ocho");
        // El aviso llega con la primera en mayúscula.
        assert_eq!(s.custom(Who::of("My-tool")).map(CustomHelper::shown_name), Some("My Tool!"));
        let who = s.custom_helpers[0].who();
        assert_eq!(s.mascot_look(Some(who)), s.mascot_look(None));
        s.custom_helpers[0].turn_mascot(true, MascotKind::Buh);
        assert_eq!(s.mascot_look(Some(who)).kind, MascotKind::Buh);
        s.custom_helpers[0].turn_mascot(false, MascotKind::Michi);
        assert_eq!(s.own_mascot(who), None);
    }

    #[test]
    fn a_damaged_list_of_tools_loses_only_what_is_wrong() {
        let json = r#"{"custom_helpers":[{"id":"a","name":"A\u202e","mascot":7},{"id":"a","name":"twice"},
            {"id":"codex"},{"id":"No Way"},3,{"id":"b","name":null,"on":"yes"}]}"#;
        let s = serde_json::from_str::<Settings>(json).unwrap().sanitized();
        let kept: Vec<_> = s.custom_helpers.iter().map(|c| (c.id.as_str(), c.shown_name(), c.on)).collect();
        assert_eq!(kept, [("a", "A", true), ("b", "b", true)]);
        assert!(serde_json::from_str::<Settings>(r#"{"custom_helpers":{}}"#)
            .unwrap()
            .custom_helpers
            .is_empty());
    }
}
