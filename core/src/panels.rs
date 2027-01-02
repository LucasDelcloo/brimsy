//! Los paneles que los botones de la fila abren dentro del notch: Inicio, el
//! resto (la flecha), red, sonido, batería, calendario y avisos. Aquí, lo que se sabe de cada uno y cómo se
//! ordena; leerlo de Windows y dibujarlo es de la app.

use crate::datetime::Date;
use crate::geom::{palette, Color};
use crate::ical::Occurrence;
use crate::start::Apps;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Kind {
    /// Lo que abre la flecha: los botones rápidos, el brillo, el modo de
    /// energía y los iconos de los programas de fondo.
    More,
    /// Los programas, y buscarlos.
    Start,
    Network,
    Volume,
    Battery,
    Calendar,
    Notifications,
    /// Lo que sale con el clic derecho en un icono de la fila.
    Menu(Place),
}

impl Kind {
    /// Los que abre un clic; los menús, aparte.
    pub const ALL: [Kind; 7] = [
        Kind::Start,
        Kind::More,
        Kind::Network,
        Kind::Volume,
        Kind::Battery,
        Kind::Calendar,
        Kind::Notifications,
    ];

    /// Por los que se pasa deslizando dos dedos o con las flechas, en el orden
    /// de la fila. La Seguridad de Windows no está: se abre fuera del notch.
    const SWIPED: [Kind; 7] = [
        Kind::Start,
        Kind::More,
        Kind::Network,
        Kind::Volume,
        Kind::Battery,
        Kind::Calendar,
        Kind::Notifications,
    ];

    /// El de al lado entre los que hay (`there`); da la vuelta, como las
    /// páginas. `None` para un menú, que no está en la fila.
    pub fn beside(self, forward: bool, there: impl Fn(Kind) -> bool) -> Option<Kind> {
        let n = Self::SWIPED.len();
        let at = Self::SWIPED.iter().position(|k| *k == self)?;
        (1..n)
            .map(|i| Self::SWIPED[if forward { at + i } else { at + n - i } % n])
            .find(|k| there(*k))
    }

    /// Si tiene otros a los lados.
    pub fn in_the_row(self) -> bool {
        Self::SWIPED.contains(&self)
    }

    /// Si parte de lo suyo tarda (los monitores, los dispositivos, la lista de
    /// programas) y se enseña justo después de lo primero.
    pub fn arrives_twice(self) -> bool {
        matches!(self, Kind::More | Kind::Start | Kind::Network | Kind::Battery)
    }

    /// Hacia dónde se va de uno a otro; `None` si no están en la misma fila.
    pub fn is_after(self, other: Kind) -> Option<bool> {
        let at = |k| Self::SWIPED.iter().position(|o| *o == k);
        // Del último al primero también se avanza.
        Some(crate::pageslide::is_forward(at(other)?, at(self)?, Self::SWIPED.len()))
    }
}

/// Lo que abre deslizar hacia abajo en una página.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullPick {
    /// Nada: el panel táctil cambia de página, como la rueda.
    Off,
    Start,
    #[default]
    More,
    Wifi,
    Bluetooth,
    Volume,
    Battery,
    Calendar,
    Notifications,
}

impl PullPick {
    pub const ALL: [PullPick; 9] = [
        PullPick::Off,
        PullPick::Start,
        PullPick::More,
        PullPick::Wifi,
        PullPick::Bluetooth,
        PullPick::Volume,
        PullPick::Battery,
        PullPick::Calendar,
        PullPick::Notifications,
    ];

    /// El panel, entre los que hay: sin batería, el resto. `None`: apagado.
    pub fn kind(self, there: impl Fn(Kind) -> bool) -> Option<Kind> {
        let kind = match self {
            PullPick::Off => return None,
            PullPick::Start => Kind::Start,
            PullPick::More => Kind::More,
            PullPick::Wifi | PullPick::Bluetooth => Kind::Network,
            PullPick::Volume => Kind::Volume,
            PullPick::Battery => Kind::Battery,
            PullPick::Calendar => Kind::Calendar,
            PullPick::Notifications => Kind::Notifications,
        };
        Some(if there(kind) { kind } else { Kind::More })
    }
}

/// La flecha de abajo, que vuelve del panel a la página.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackArrow {
    /// Solo sin panel táctil: con él basta deslizar hacia arriba.
    #[default]
    Auto,
    On,
    Off,
}

impl BackArrow {
    pub fn shows(self, touchpad: bool) -> bool {
        match self {
            BackArrow::Auto => !touchpad,
            BackArrow::On => true,
            BackArrow::Off => false,
        }
    }
}

/// Un panel es más alto que la página: al volver, el puntero queda por debajo
/// del notch. Lo que se le espera para que suba.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WayUp {
    Off,
    #[default]
    Short,
    Normal,
    Long,
}

/// Los colores de la Wi-Fi y el Bluetooth en su panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RadioColors {
    /// Los dos azules, con cualquier tema: un énfasis rojo parece una avería.
    #[default]
    Blue,
    /// Azul y violeta.
    Own,
    /// Los dos con el énfasis de Rusty Files; sin él, azules.
    Theme,
}

impl RadioColors {
    pub const ALL: [RadioColors; 3] = [RadioColors::Blue, RadioColors::Own, RadioColors::Theme];

    pub fn wifi(self) -> Color {
        match self {
            RadioColors::Theme => palette::BLUE,
            _ => palette::WIFI,
        }
    }

    pub fn bluetooth(self) -> Color {
        match self {
            RadioColors::Own => palette::TASK_VIOLET,
            other => other.wifi(),
        }
    }
}

impl WayUp {
    pub const ALL: [WayUp; 4] = [WayUp::Off, WayUp::Short, WayUp::Normal, WayUp::Long];

    pub fn seconds(self) -> f64 {
        match self {
            WayUp::Off => 0.0,
            WayUp::Short => 0.8,
            WayUp::Normal => 1.5,
            WayUp::Long => 3.0,
        }
    }
}

/// Cuánto se recuerda lo que enseñaba el notch cuando el puntero se fue: quien
/// vuelve antes lo encuentra como lo dejó.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeepPlace {
    Off,
    Short,
    #[default]
    Normal,
    Long,
}

impl KeepPlace {
    pub const ALL: [KeepPlace; 4] = [KeepPlace::Off, KeepPlace::Short, KeepPlace::Normal, KeepPlace::Long];

    pub fn seconds(self) -> f64 {
        match self {
            KeepPlace::Off => 0.0,
            KeepPlace::Short => 5.0,
            KeepPlace::Normal => 10.0,
            KeepPlace::Long => 30.0,
        }
    }
}

/// Cuánto se ve el aviso de un programa o de un ayudante de IA. Con el puntero
/// encima no se va.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteTime {
    Brief,
    #[default]
    Normal,
    Long,
    Longer,
}

impl NoteTime {
    pub const ALL: [NoteTime; 4] = [NoteTime::Brief, NoteTime::Normal, NoteTime::Long, NoteTime::Longer];

    pub fn seconds(self) -> f64 {
        match self {
            NoteTime::Brief => 2.5,
            NoteTime::Normal => 4.0,
            NoteTime::Long => 7.0,
            NoteTime::Longer => 12.0,
        }
    }
}

/// El icono de la fila al que se le pidió su menú.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Place {
    Start,
    Network,
    Volume,
    Battery,
    Security,
    Eject,
    Clock,
    Bell,
}

/// Un interruptor de radio. `Locked`: lo tiene apagado el equipo (un botón, la
/// BIOS) y desde Windows no se cambia.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Radio {
    On,
    Off,
    Locked,
}

/// Una red Wi-Fi a la vista.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Wifi {
    pub name: String,
    /// La señal, de 0 a 100.
    pub signal: u8,
    pub secured: bool,
    /// Windows guarda su contraseña.
    pub saved: bool,
    pub connected: bool,
    /// Es de las de casa (WPA2 o WPA3 con contraseña): se puede escribir aquí.
    pub typed: bool,
    /// Abierta del todo: sin contraseña ni cifrado.
    pub plain: bool,
    /// Si Windows se conecta solo a ella; `None` si no la guarda.
    pub auto: Option<bool>,
    /// Lo decide un administrador: aquí solo se enseña.
    pub auto_locked: bool,
}

/// Cómo se entra en una red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Sin escribir nada: está guardada o abierta.
    Join,
    /// Escribiendo su contraseña en el panel.
    Type,
    /// La de una empresa, con usuario, o una de las antiguas: con Windows.
    Windows,
}

impl Wifi {
    /// De 1 a 4 barras.
    pub fn bars(&self) -> u8 {
        self.signal.min(100).div_ceil(25).max(1)
    }

    pub fn way(&self) -> Way {
        match self {
            w if w.saved || !w.secured => Way::Join,
            w if w.typed => Way::Type,
            _ => Way::Windows,
        }
    }

    /// Si se puede elegir que Windows se conecte solo, y cómo está. En una
    /// nueva es lo que se hará al entrar: las de casa, solas, como siempre; las
    /// abiertas no se guardan si no se pide.
    pub fn auto_choice(&self) -> Option<bool> {
        match self.auto {
            Some(on) => Some(on),
            None if self.saved => None,
            None if self.typed => Some(true),
            None => self.plain.then_some(false),
        }
    }
}

/// Mientras Windows busca solo da la red en la que se está: las que había hace
/// un momento (`before`) se quedan a la vista hasta que termina.
pub fn still_there(mut now: Vec<Wifi>, before: &[Wifi]) -> Vec<Wifi> {
    let gone = before.iter().filter(|b| !now.iter().any(|n| n.name == b.name));
    let gone: Vec<Wifi> = gone
        .map(|b| Wifi {
            connected: false,
            ..b.clone()
        })
        .collect();
    now.extend(gone);
    networks(now)
}

/// Una contraseña camino de Windows: no sale en el log y se borra al soltarla.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn show(&self) -> &str {
        &self.0
    }

    /// Donde se va escribiendo.
    pub fn typing(&mut self) -> &mut String {
        &mut self.0
    }

    /// Las redes de casa las tienen de 8 a 63 caracteres.
    pub fn fits(&self) -> bool {
        (8..=63).contains(&self.0.chars().count())
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

/// Pone a cero un texto antes de vaciarlo.
pub fn wipe(s: &mut String) {
    let n = s.len();
    s.clear();
    // Tantos ceros como bytes había, en el mismo sitio.
    s.extend(std::iter::repeat_n('\0', n));
    std::hint::black_box(&*s);
    s.clear();
}

/// Un dispositivo Bluetooth emparejado.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Device {
    /// Doce cifras hexadecimales: con ella se encuentran su batería y su sonido.
    pub address: String,
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
    /// Unos auriculares o un altavoz: se conectan y se sueltan desde aquí. Un
    /// ratón se conecta solo.
    pub audio: bool,
}

/// Los dispositivos como se enseñan. Windows da a menudo el mismo dos veces,
/// con dos nombres y una dirección: aquí, una fila con el más largo. Primero
/// los conectados, y por nombre.
pub fn devices(raw: Vec<Device>) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    for d in raw {
        let same = |o: &&mut Device| match d.address.is_empty() {
            true => o.address.is_empty() && o.name == d.name,
            false => o.address == d.address,
        };
        match out.iter_mut().find(same) {
            Some(o) => {
                o.connected |= d.connected;
                o.audio |= d.audio;
                o.battery = o.battery.or(d.battery);
                if d.name.chars().count() > o.name.chars().count() {
                    o.name = d.name;
                }
            }
            None => out.push(d),
        }
    }
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

/// Las redes como se enseñan. Windows da una entrada por perfil y por banda:
/// aquí, una fila por nombre, con la mejor señal. Primero la conectada, luego
/// las guardadas, y por señal; una que no dice su nombre no se puede elegir.
pub fn networks(raw: Vec<Wifi>) -> Vec<Wifi> {
    let mut out: Vec<Wifi> = Vec::new();
    for w in raw {
        if w.name.trim().is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.name == w.name) {
            Some(o) => {
                o.signal = o.signal.max(w.signal);
                o.secured |= w.secured;
                o.saved |= w.saved;
                o.connected |= w.connected;
                o.typed |= w.typed;
                o.plain &= w.plain;
                // Con dos perfiles, basta uno que se conecte solo.
                o.auto = o.auto.max(w.auto);
                o.auto_locked |= w.auto_locked;
            }
            None => out.push(w),
        }
    }
    // Por barras y no por señal: si no, las filas bailan con cada lectura.
    out.sort_by(|a, b| {
        (b.connected, b.saved, b.bars())
            .cmp(&(a.connected, a.saved, a.bars()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Una salida de sonido, o un micrófono.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub current: bool,
    pub gear: Gear,
}

/// Lo que es, para su dibujo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Gear {
    #[default]
    Speaker,
    Headphones,
    /// El altavoz de una pantalla o de un televisor.
    Screen,
    Mic,
}

impl Output {
    /// Windows lo llama "Altavoces (Realtek(R) Audio)": qué es, y de quién.
    /// Lo de quién sin el número que añade si lo vio en otro enchufe ("2- ").
    pub fn names(&self) -> (&str, &str) {
        let Some((what, who)) = self.name.split_once(" (").filter(|n| !n.0.is_empty()) else {
            return (&self.name, "");
        };
        let who = who.strip_suffix(')').unwrap_or(who);
        let bare = who.trim_start_matches(|c: char| c.is_ascii_digit());
        (what, bare.strip_prefix("- ").filter(|_| bare.len() < who.len()).unwrap_or(who))
    }
}

/// Un programa que suena (o que sonó y sigue abierto), con su volumen.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Playing {
    pub name: String,
    pub level: f32,
    pub muted: bool,
    /// Su ejecutable, de donde sale su icono.
    pub path: String,
}

/// El micrófono en uso.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Mic {
    pub level: f32,
    pub muted: bool,
}

/// Una fila por programa, aunque suene por varios procesos: el nivel del más
/// alto, y callado solo si lo están todos.
pub fn mixer(raw: Vec<Playing>) -> Vec<Playing> {
    let mut out: Vec<Playing> = Vec::new();
    for p in raw {
        match out.iter_mut().find(|o| o.name == p.name) {
            Some(o) => {
                o.level = o.level.max(p.level);
                o.muted &= p.muted;
            }
            None => out.push(p),
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// El modo de energía de Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum PowerMode {
    Saver,
    Balanced,
    Fast,
}

/// Un aviso del centro de notificaciones. Sus textos son del usuario: no se
/// guardan ni van al log, y se olvidan al cerrar el panel.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: u32,
    /// Con qué se abre la app que lo mandó.
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    /// Segundos Unix; 0 si Windows no lo dice.
    pub at: i64,
}

impl std::fmt::Debug for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Note({})", self.id)
    }
}

/// Lo más largo que se guarda de un texto de un aviso.
pub const NOTE_CHARS: usize = 200;

/// Un texto en una línea, sin espacios de más y sin pasar de [`NOTE_CHARS`].
pub fn one_line(s: &str) -> String {
    let mut out = String::new();
    for w in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out.chars().take(NOTE_CHARS).collect()
}

/// Los textos de un aviso, cada uno en su línea.
pub fn lines(texts: impl IntoIterator<Item = String>) -> String {
    let all: Vec<String> = texts.into_iter().map(|t| one_line(&t)).filter(|t| !t.is_empty()).collect();
    all.join("\n").chars().take(NOTE_CHARS).collect()
}

/// Los avisos por programa, como índices de `all`: los grupos en el orden de
/// su aviso más nuevo, y dentro los nuevos primero.
pub fn groups(all: &[Note]) -> Vec<Vec<usize>> {
    let key = |n: &Note| {
        if n.app_id.is_empty() {
            n.app.clone()
        } else {
            n.app_id.to_lowercase()
        }
    };
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, n) in all.iter().enumerate() {
        let k = key(n);
        match out.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(i),
            None => out.push((k, vec![i])),
        }
    }
    out.into_iter().map(|g| g.1).collect()
}

/// Cuánto hace, en la unidad que toca.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ago {
    Now,
    Minutes(i64),
    Hours(i64),
    Days(i64),
}

pub fn ago(at: i64, now: i64) -> Option<Ago> {
    if at <= 0 {
        return None;
    }
    Some(match (now - at).max(0) {
        s if s < 60 => Ago::Now,
        s if s < 3600 => Ago::Minutes(s / 60),
        s if s < 86_400 => Ago::Hours(s / 3600),
        s => Ago::Days(s / 86_400),
    })
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Network {
    /// `None`: el equipo no la tiene.
    pub wifi: Option<Radio>,
    pub bluetooth: Option<Radio>,
    pub list: Vec<Wifi>,
    /// Windows aún está buscando: pueden llegar más.
    pub searching: bool,
    /// Windows no enseña las redes sin permiso de ubicación.
    pub hidden: bool,
    /// La red pide entrar en su página (un hotel, un tren).
    pub sign_in: bool,
    /// La red cuya contraseña no valió.
    pub failed: Option<String>,
    /// `None` hasta que se leen: tardan un poco más.
    pub devices: Option<Vec<Device>>,
}

/// La página en la que una red pide entrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Portal {
    /// Windows la ha visto.
    Asked,
    /// No lo dice, pero se está en la Wi-Fi y no hay Internet: puede que sí.
    Maybe,
}

impl Network {
    /// Si hay que ofrecer su página. Windows no siempre reconoce una a tiempo,
    /// y sin el botón habría que saberse la dirección.
    pub fn portal(&self, online: Option<bool>) -> Option<Portal> {
        if self.sign_in {
            return Some(Portal::Asked);
        }
        let inside = self.list.iter().any(|w| w.connected);
        (inside && online == Some(false)).then_some(Portal::Maybe)
    }
}

/// Los botones rápidos del panel de la flecha.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Quick {
    pub wifi: Option<Radio>,
    pub bluetooth: Option<Radio>,
    /// Windows está en modo oscuro.
    pub dark: bool,
    /// La luz nocturna; `None` si Windows no la tiene o no se entiende.
    pub night: Option<bool>,
    /// En qué pantallas se ve; `None` si solo hay una.
    pub show: Option<Show>,
    /// El "No molestar" de Windows; `None` si no se puede saber.
    pub quiet: Option<bool>,
}

/// Un programa de fondo con icono en la bandeja del sistema.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Tray {
    /// Como lo conoce el dock, para decirle cuál se pulsó.
    pub key: u64,
    /// Lo que dice al pasar el ratón.
    pub tip: String,
    /// Su dibujo, entre los iconos ya cargados.
    pub icon: String,
}

/// Desde cuántos iconos iguales se enseña uno solo con su número: dos pueden
/// ser dos programas; muchos son uno que no recoge los viejos.
pub const CROWD: usize = 3;

impl Tray {
    /// El mismo dibujo y el mismo nombre.
    pub fn alike(&self, o: &Tray) -> bool {
        !self.icon.is_empty() && self.icon == o.icon && self.tip == o.tip
    }
}

/// Los que se enseñan, y cuántos hay de los que van juntos (en los demás, 0). De
/// esos se ve el último que llegó, que es el que seguro contesta; con `open`,
/// todos los que son como él, y el número en el primero.
pub fn gathered<'a>(all: &'a [Tray], open: Option<&Tray>) -> Vec<(&'a Tray, usize)> {
    let mut out = Vec::with_capacity(all.len());
    for (i, t) in all.iter().enumerate() {
        let same = || all.iter().filter(|o| o.alike(t));
        let n = same().count();
        let first = !all[..i].iter().any(|o| o.alike(t));
        if n < CROWD {
            out.push((t, 0));
        } else if open.is_some_and(|o| o.alike(t)) {
            out.push((t, if first { n } else { 0 }));
        } else if first {
            out.push((same().max_by_key(|o| o.key).unwrap_or(t), n));
        }
    }
    out
}

impl Quick {
    /// Si todo lo que emite está apagado; `None` si no hay nada que apagar.
    pub fn airplane(&self) -> Option<bool> {
        let all = [self.wifi, self.bluetooth];
        let mut there = all.iter().flatten().filter(|r| **r != Radio::Locked).peekable();
        there.peek()?;
        Some(there.all(|r| *r == Radio::Off))
    }
}

/// Lo que se enseña con dos pantallas, como en Win+P.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Show {
    /// Solo la del PC.
    Pc,
    /// Lo mismo en las dos.
    Same,
    /// Una detrás de otra.
    Wide,
    /// Solo la segunda.
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub outputs: Vec<Output>,
    /// Los micrófonos, y cómo está el que se usa.
    pub inputs: Vec<Output>,
    pub mic: Option<Mic>,
    pub apps: Vec<Playing>,
}

/// Un monitor externo que deja cambiar su brillo.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub name: String,
    /// De 0 a 100.
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Power {
    pub mode: Option<PowerMode>,
    /// Lo que queda de batería, en segundos; `None` si Windows no lo sabe aún.
    pub left_s: Option<u32>,
    /// El brillo de la pantalla del portátil, de 0 a 100.
    pub brightness: Option<u8>,
    /// Los monitores externos que contestan.
    pub screens: Vec<Screen>,
    /// Si la carga para en el 80 %; `None` si aquí no se puede elegir.
    pub limit: Option<bool>,
    /// Con cuánta batería empieza Windows a ahorrar: 100, siempre que no esté
    /// enchufado; 0, nunca. `None` si no hay batería o no lo dice.
    pub saver: Option<u8>,
    /// Un sobremesa: sin batería de la que hablar.
    pub alone: bool,
    /// Lo que cabe en la batería y lo que cabía de nueva; `None` si no se sabe.
    pub capacity: Option<crate::battery_life::Capacity>,
    /// Lo que cuenta el informe de Windows, desde que se pide.
    pub past: Option<crate::battery_life::Past>,
}

impl Power {
    /// Lo que queda de la batería que fue, en %.
    pub fn health(&self) -> Option<u8> {
        self.capacity.filter(|_| !self.alone)?.percent()
    }
}

/// Los programas que usan ahora el micrófono y la cámara, por su nombre.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct InUse {
    pub microphone: Vec<String>,
    pub camera: Vec<String>,
}

impl InUse {
    pub fn any(&self) -> bool {
        !self.microphone.is_empty() || !self.camera.is_empty()
    }

    /// La ruta de un programa de los de siempre: Windows la guarda con `#` en
    /// lugar de las barras.
    pub fn path_of(key: &str) -> String {
        key.replace('#', "\\")
    }

    /// El nombre corto de una app de la Store: el de su paquete, sin quién la
    /// publica ni su firma, y con las palabras separadas.
    pub fn package_name(family: &str) -> String {
        let name = family.split('_').next().unwrap_or(family);
        let name = name.rsplit('.').next().unwrap_or(name);
        let mut out = String::new();
        let mut before = ' ';
        for c in name.chars() {
            if c.is_uppercase() && before.is_lowercase() {
                out.push(' ');
            }
            out.push(c);
            before = c;
        }
        out
    }
}

/// El archivo de ajustes de Acer Care Center con su modo de salud en `on`: el
/// número tras `"BatteryHealthy":` y ni un byte más. `None` si no hay nada
/// que cambiar. Portado de Rusty Files (MIT, de gelenmedya).
pub fn care_center_with(text: &str, on: bool) -> Option<String> {
    let (at, now) = care_center_value(text)?;
    let want = if on { "1" } else { "0" };
    (now != want).then(|| format!("{}{want}{}", &text[..at], &text[at + now.len()..]))
}

/// Si está puesto; `None` si el archivo no lo dice.
pub fn care_center_limit(text: &str) -> Option<bool> {
    care_center_value(text).map(|(_, v)| v.bytes().any(|b| b != b'0'))
}

/// Dónde empieza el número, y el número.
fn care_center_value(text: &str) -> Option<(usize, &str)> {
    const KEY: &str = "\"BatteryHealthy\"";
    let rest = &text[text.find(KEY)? + KEY.len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0).then(|| (text.len() - rest.len(), &rest[..digits]))
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Notes {
    /// Windows no deja leerlos.
    NoAccess,
    List(Vec<Note>),
}

/// Lo que cuenta el hilo del panel abierto.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum News {
    More {
        #[serde(default)]
        quick: Quick,
        #[serde(default)]
        power: Power,
        /// Los programas de fondo; `None` si nadie los cuenta.
        #[serde(default)]
        tray: Option<Vec<Tray>>,
    },
    Start(Apps),
    Network(Network),
    Sound(Sound),
    Power(Power),
    Notes {
        notes: Notes,
        /// El "No molestar" de Windows; `None` si no se puede saber.
        #[serde(default)]
        quiet: Option<bool>,
    },
    /// Lo que hay en los días que se miran.
    Agenda(Vec<Occurrence>),
}

/// Lo que se le pide.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Wifi(bool),
    Bluetooth(bool),
    /// Entrar en una red guardada o abierta.
    Join(String),
    /// Entrar en una red nueva y guardarla: con la contraseña que se acaba de
    /// escribir (vacía en una abierta), y si Windows entrará solo otras veces.
    JoinWith(String, Secret, bool),
    /// Que Windows se conecte solo a una red guardada, o no.
    AutoJoin(String, bool),
    /// Salir de la red.
    Leave,
    /// Buscar redes otra vez.
    Scan,
    /// Conectar o soltar el sonido de un dispositivo Bluetooth.
    Link(String, bool),
    /// Que el sonido salga por aquí.
    Output(String),
    /// Que el micrófono sea este.
    Input(String),
    MicLevel(f32),
    MicMute(bool),
    AppVolume(String, f32),
    AppMute(String, bool),
    Mode(PowerMode),
    /// Ahorrar siempre que no esté enchufado, o como estaba antes.
    Saver(bool),
    /// Leer el informe de la batería, que tarda cerca de un segundo.
    BatteryPast,
    Brightness(u8),
    /// El brillo de un monitor externo, por su sitio en la lista.
    Screen(usize, u8),
    /// El modo oscuro de Windows.
    Dark(bool),
    /// La luz nocturna.
    Night(bool),
    /// Apagar todo lo que emite, o encender lo que estaba.
    Airplane(bool),
    Show(Show),
    /// Pulsar el icono de un programa de fondo; con el botón derecho, su menú.
    Tray(u64, bool),
    /// Quitar estos avisos.
    Dismiss(Vec<u32>),
    /// El "No molestar" de Windows.
    Quiet(bool),
    /// Qué días enseña el calendario: desde, hasta y el elegido.
    Days(Date, Date, Date),
}

/// Lo que se espera a que una red conecte antes de dejar de decirlo.
const JOIN_S: f64 = 15.0;
/// Con una contraseña nueva, Windows prueba más despacio.
const JOIN_WITH_S: f64 = 20.0;
/// Lo que tardan unos auriculares en contestar, y una búsqueda de redes.
const LINK_S: f64 = 12.0;
const SCAN_S: f64 = 4.0;

/// Lo que se sabe para dibujar los paneles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub quick: Option<Quick>,
    pub tray: Option<Vec<Tray>>,
    pub apps: Option<Apps>,
    pub network: Option<Network>,
    pub sound: Option<Sound>,
    pub power: Option<Power>,
    pub notes: Option<Notes>,
    /// El "No molestar" de Windows, si se sabe.
    pub quiet: Option<bool>,
    pub agenda: Vec<Occurrence>,
    /// La red en la que se está entrando, y hasta cuándo se dice.
    joining: Option<(String, f64)>,
    /// El dispositivo que se conecta o se suelta, y hasta cuándo se dice.
    linking: Option<(String, bool, f64)>,
    scanning: f64,
}

impl Data {
    pub fn take(&mut self, news: News) {
        match news {
            News::More { quick, power, tray } => {
                self.quiet = quick.quiet;
                self.quick = Some(quick);
                self.power = Some(power);
                self.tray = tray;
            }
            News::Start(a) => self.apps = Some(a),
            News::Network(n) => {
                let done = |j: &str| n.failed.as_deref() == Some(j) || n.list.iter().any(|w| w.connected && w.name == *j);
                if self.joining.as_ref().is_some_and(|(j, _)| done(j)) {
                    self.joining = None;
                }
                let linked = |a: &str, on: bool| n.devices.iter().flatten().any(|d| d.address == a && d.connected == on);
                if self.linking.as_ref().is_some_and(|(a, on, _)| linked(a, *on)) {
                    self.linking = None;
                }
                self.network = Some(n);
            }
            News::Sound(s) => self.sound = Some(s),
            News::Power(p) => self.power = Some(p),
            News::Notes { notes, quiet } => {
                self.notes = Some(notes);
                self.quiet = quiet;
            }
            News::Agenda(a) => self.agenda = a,
        }
    }

    /// Lo que se acaba de pedir se ve ya, sin esperar a que Windows conteste.
    pub fn expect(&mut self, what: &Do, now: f64) {
        let on = |b: bool| if b { Radio::On } else { Radio::Off };
        match what {
            Do::Wifi(b) => {
                if let Some(n) = &mut self.network {
                    n.wifi = Some(on(*b));
                    if !b {
                        n.list.clear();
                    }
                }
            }
            Do::Bluetooth(b) => {
                if let Some(n) = &mut self.network {
                    n.bluetooth = Some(on(*b));
                }
            }
            Do::Join(name) | Do::JoinWith(name, ..) => {
                let wait = if matches!(what, Do::Join(_)) { JOIN_S } else { JOIN_WITH_S };
                self.joining = Some((name.clone(), now + wait));
                if let Some(n) = &mut self.network {
                    n.failed = None;
                }
            }
            Do::Leave => {
                for w in self.network.iter_mut().flat_map(|n| &mut n.list) {
                    w.connected = false;
                }
            }
            Do::AutoJoin(name, on) => {
                for w in self.network.iter_mut().flat_map(|n| &mut n.list).filter(|w| w.name == *name) {
                    w.auto = w.auto.map(|_| *on);
                }
            }
            Do::Scan => self.scanning = now + SCAN_S,
            Do::Link(address, on) => self.linking = Some((address.clone(), *on, now + LINK_S)),
            Do::Input(id) => {
                for o in self.sound.iter_mut().flat_map(|s| &mut s.inputs) {
                    o.current = o.id == *id;
                }
            }
            Do::MicLevel(level) => {
                if let Some(m) = self.sound.as_mut().and_then(|s| s.mic.as_mut()) {
                    m.level = *level;
                }
            }
            Do::MicMute(on) => {
                if let Some(m) = self.sound.as_mut().and_then(|s| s.mic.as_mut()) {
                    m.muted = *on;
                }
            }
            Do::AppMute(name, on) => {
                for a in self.sound.iter_mut().flat_map(|s| &mut s.apps).filter(|a| a.name == *name) {
                    a.muted = *on;
                }
            }
            Do::Quiet(on) => {
                self.quiet = Some(*on);
                if let Some(q) = &mut self.quick {
                    q.quiet = Some(*on);
                }
            }
            Do::Days(..) | Do::Tray(..) | Do::BatteryPast => {}
            Do::Output(id) => {
                for o in self.sound.iter_mut().flat_map(|s| &mut s.outputs) {
                    o.current = o.id == *id;
                }
            }
            Do::AppVolume(name, level) => {
                for a in self.sound.iter_mut().flat_map(|s| &mut s.apps).filter(|a| a.name == *name) {
                    a.level = *level;
                    a.muted &= *level <= 0.0;
                }
            }
            Do::Saver(on) => {
                if let Some(p) = &mut self.power {
                    p.saver = Some(if *on { 100 } else { 0 });
                }
            }
            Do::Mode(m) => {
                if let Some(p) = &mut self.power {
                    p.mode = Some(*m);
                }
            }
            Do::Brightness(b) => {
                if let Some(p) = &mut self.power {
                    p.brightness = Some(*b);
                }
            }
            Do::Screen(i, level) => {
                if let Some(s) = self.power.as_mut().and_then(|p| p.screens.get_mut(*i)) {
                    s.level = *level;
                }
            }
            Do::Dark(on) => {
                if let Some(n) = &mut self.quick {
                    n.dark = *on;
                }
            }
            Do::Night(on) => {
                if let Some(n) = &mut self.quick {
                    n.night = Some(*on);
                }
            }
            Do::Show(show) => {
                if let Some(n) = &mut self.quick {
                    n.show = Some(*show);
                }
            }
            Do::Airplane(fly) => {
                if let Some(n) = &mut self.quick {
                    let free = |r: &&mut Radio| **r != Radio::Locked;
                    if let Some(r) = n.wifi.as_mut().filter(free) {
                        *r = on(!fly);
                    }
                    // El Bluetooth vuelve solo si estaba: lo dirá la lectura.
                    if let Some(r) = n.bluetooth.as_mut().filter(free).filter(|_| *fly) {
                        *r = Radio::Off;
                    }
                }
            }
            Do::Dismiss(ids) => {
                if let Some(Notes::List(l)) = &mut self.notes {
                    l.retain(|n| !ids.contains(&n.id));
                }
            }
        }
    }

    /// Si se está entrando en `name`.
    pub fn joining(&self, name: &str, now: f64) -> bool {
        self.joining.as_ref().is_some_and(|(j, until)| j == name && now < *until)
    }

    /// Si `address` se está conectando (o soltando).
    pub fn linking(&self, address: &str, now: f64) -> Option<bool> {
        self.linking
            .as_ref()
            .filter(|(a, _, until)| a == address && now < *until)
            .map(|l| l.1)
    }

    pub fn scanning(&self, now: f64) -> bool {
        now < self.scanning
    }

    /// Los textos del usuario no se quedan en memoria con el panel cerrado.
    pub fn forget_texts(&mut self) {
        self.notes = None;
        self.agenda.clear();
        self.tray = None;
    }
}

/// De lo que se ha pedido seguido, lo que hay que hacer: al arrastrar un
/// deslizador llega un nivel por fotograma y solo cuenta el último.
pub fn latest(all: Vec<Do>) -> Vec<Do> {
    let same = |a: &Do, b: &Do| match (a, b) {
        (Do::AppVolume(x, _), Do::AppVolume(y, _)) => x == y,
        (Do::Screen(x, _), Do::Screen(y, _)) => x == y,
        (Do::Brightness(_), Do::Brightness(_)) | (Do::MicLevel(_), Do::MicLevel(_)) | (Do::Days(..), Do::Days(..)) => true,
        _ => false,
    };
    let mut out: Vec<Do> = Vec::new();
    for d in all {
        out.retain(|o| !same(o, &d));
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wifi(name: &str, signal: u8, saved: bool, connected: bool) -> Wifi {
        Wifi {
            name: name.into(),
            signal,
            secured: true,
            saved,
            connected,
            typed: false,
            ..Default::default()
        }
    }

    #[test]
    fn many_of_the_same_icon_show_as_one() {
        let t = |key, tip: &str, icon: &str| Tray {
            key,
            tip: tip.into(),
            icon: icon.into(),
        };
        let all = [
            t(1, "Mail", "m"),
            t(2, "Graphics", "g"),
            t(3, "Graphics", "g"),
            t(4, "Chat", "c"),
            t(7, "Graphics", "g"),
            t(5, "Chat", "c"),
            t(6, "Graphics", "other"),
        ];
        let keys = |open| gathered(&all, open).iter().map(|(t, n)| (t.key, *n)).collect::<Vec<_>>();
        assert_eq!(keys(None), [(1, 0), (7, 3), (4, 0), (5, 0), (6, 0)]);
        let open = keys(Some(&all[2]));
        assert_eq!(open, [(1, 0), (2, 3), (3, 0), (4, 0), (7, 0), (5, 0), (6, 0)]);
        let blank = [t(1, "", ""), t(2, "", ""), t(3, "", "")];
        assert_eq!(gathered(&blank, None).len(), 3, "sin dibujo no se sabe");
    }

    #[test]
    fn a_wifi_without_internet_always_offers_its_page() {
        let mut n = Network {
            list: vec![Wifi::default()],
            ..Network::default()
        };
        assert_eq!(n.portal(Some(false)), None, "no se está en ninguna");
        n.list[0].connected = true;
        assert_eq!(n.portal(Some(false)), Some(Portal::Maybe));
        assert_eq!((n.portal(Some(true)), n.portal(None)), (None, None));
        n.sign_in = true;
        assert_eq!(n.portal(Some(true)), Some(Portal::Asked));
    }

    #[test]
    fn a_device_says_what_it_is_and_whose() {
        let names = |name: &str| {
            let o = Output {
                name: name.into(),
                ..Output::default()
            };
            let (what, who) = o.names();
            (what.to_string(), who.to_string())
        };
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(names("Speakers (Realtek(R) Audio)"), pair("Speakers", "Realtek(R) Audio"));
        assert_eq!(names("Headphones (2- WH-1000XM4)"), pair("Headphones", "WH-1000XM4"));
        assert_eq!(names("Microphone (3D Sound)"), pair("Microphone", "3D Sound"), "ese número es suyo");
        assert_eq!(names("CABLE Output"), pair("CABLE Output", ""));
        assert_eq!(names(" (x)"), pair(" (x)", ""));
    }

    #[test]
    fn who_uses_the_microphone_has_a_name_people_know() {
        assert_eq!(InUse::path_of("C:#Program Files#App#app.exe"), r"C:\Program Files\App\app.exe");
        assert_eq!(InUse::package_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Windows Camera");
        assert_eq!(InUse::package_name("MSTeams_8wekyb3d8bbwe"), "MSTeams");
        assert!(!InUse::default().any());
    }

    #[test]
    fn only_the_number_of_the_health_mode_changes() {
        let off = "{\r\n  \"A\": 1, \"BatteryHealthy\" : 0,\r\n  \"B\": 0 }";
        let on = off.replace(": 0,", ": 1,");
        assert_eq!(care_center_with(off, true).as_deref(), Some(on.as_str()));
        assert_eq!(care_center_with(&on, false).as_deref(), Some(off));
        assert_eq!(care_center_with(off, false), None);
        assert_eq!((care_center_limit(off), care_center_limit(&on)), (Some(false), Some(true)));
        for odd in [
            "",
            "{\"B\": 1}",
            "{\"BatteryHealthy\": true}",
            "{\"BatteryHealthy\"",
            "{\"BatteryHealthy\":",
        ] {
            assert_eq!((care_center_with(odd, true), care_center_limit(odd)), (None, None), "{odd}");
        }
    }

    #[test]
    fn airplane_mode_is_every_radio_off() {
        let of = |wifi, bluetooth| Quick {
            wifi,
            bluetooth,
            ..Default::default()
        };
        assert_eq!(of(None, None).airplane(), None);
        assert_eq!(of(Some(Radio::Locked), None).airplane(), None);
        assert_eq!(of(Some(Radio::Off), Some(Radio::On)).airplane(), Some(false));
        assert_eq!(of(Some(Radio::Off), None).airplane(), Some(true));
        let mut d = Data::default();
        d.take(News::More {
            quick: of(Some(Radio::On), Some(Radio::On)),
            power: Power::default(),
            tray: None,
        });
        d.expect(&Do::Airplane(true), 0.0);
        assert_eq!(d.quick.as_ref().unwrap().airplane(), Some(true));
        d.expect(&Do::Airplane(false), 0.0);
        let n = d.quick.unwrap();
        assert_eq!((n.wifi, n.bluetooth), (Some(Radio::On), Some(Radio::Off)));
    }

    #[test]
    fn a_swipe_goes_along_the_row_and_stops_at_its_ends() {
        let all = |_| true;
        assert_eq!(Kind::More.beside(true, all), Some(Kind::Network));
        assert_eq!(Kind::Volume.beside(false, all), Some(Kind::Network));
        assert_eq!(Kind::More.beside(false, all), Some(Kind::Start));
        assert_eq!(Kind::Start.beside(false, all), Some(Kind::Notifications), "da la vuelta");
        assert_eq!(Kind::Notifications.beside(true, all), Some(Kind::Start));
        assert_eq!(Kind::Menu(Place::Bell).beside(true, all), None);
        let desktop = |k| k != Kind::Battery;
        assert_eq!(Kind::Volume.beside(true, desktop), Some(Kind::Calendar), "sin batería, se la salta");
        assert_eq!(Kind::Volume.beside(true, |_| false), None);
        assert_eq!(Kind::Volume.is_after(Kind::Network), Some(true));
        assert_eq!(Kind::Network.is_after(Kind::Battery), Some(false));
        assert_eq!(Kind::Start.is_after(Kind::Notifications), Some(true), "la vuelta también avanza");
        assert_eq!(Kind::Notifications.is_after(Kind::Start), Some(false));
        assert_eq!(Kind::Network.is_after(Kind::Menu(Place::Bell)), None);
    }

    #[test]
    fn dragging_two_screens_keeps_the_last_of_each() {
        let all = latest(vec![Do::Screen(0, 10), Do::Screen(1, 20), Do::Screen(0, 30)]);
        assert_eq!(all, [Do::Screen(1, 20), Do::Screen(0, 30)]);
    }

    #[test]
    fn a_network_is_one_row_and_yours_come_first() {
        let l = networks(vec![
            wifi("Cafe", 90, false, false),
            wifi("Home", 40, true, false),
            wifi("", 99, false, false),
            wifi("Home", 70, false, true),
            wifi("Work", 30, true, false),
            wifi("attic", 88, false, false),
        ]);
        let names: Vec<&str> = l.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Home", "Work", "attic", "Cafe"]);
        assert_eq!((l[0].signal, l[0].saved, l[0].connected), (70, true, true));
    }

    #[test]
    fn bars_and_the_way_into_a_network() {
        let bars = |s| wifi("a", s, false, false).bars();
        assert_eq!([0, 1, 25, 26, 75, 100, 200].map(bars), [1, 1, 1, 2, 3, 4, 4]);
        let home = Wifi {
            typed: true,
            ..wifi("a", 50, false, false)
        };
        let open = Wifi {
            secured: false,
            ..wifi("a", 50, false, false)
        };
        assert_eq!(wifi("a", 50, false, false).way(), Way::Windows);
        assert_eq!(wifi("a", 50, true, false).way(), Way::Join);
        assert_eq!((home.way(), open.way()), (Way::Type, Way::Join));
    }

    #[test]
    fn a_password_is_never_shown_nor_kept() {
        let secret = |s: &str| Secret(s.into());
        let s = secret("correct horse");
        assert!(s.fits() && !secret("short").fits() && !secret(&"a".repeat(64)).fits());
        assert!(!format!("{:?}", Do::JoinWith("Home".into(), s, true)).contains("horse"));
        let mut gone = String::from("é secret");
        wipe(&mut gone);
        assert!(gone.is_empty());
    }

    #[test]
    fn a_device_listed_twice_is_one_row() {
        let dev = |address: &str, name: &str, connected, battery| Device {
            address: address.into(),
            name: name.into(),
            connected,
            battery,
            audio: false,
        };
        let l = devices(vec![
            dev("A", "Buds", false, None),
            dev("B", "mouse", true, Some(40)),
            dev("A", "Emma's Buds", false, Some(80)),
            dev("", "Pen", false, None),
            dev("", "Board", false, None),
        ]);
        let seen: Vec<_> = l.iter().map(|d| (d.name.as_str(), d.battery)).collect();
        assert_eq!(
            seen,
            [("mouse", Some(40)), ("Board", None), ("Emma's Buds", Some(80)), ("Pen", None)]
        );
    }

    #[test]
    fn notes_go_by_program() {
        let n = |app_id: &str, app: &str| Note {
            app_id: app_id.into(),
            app: app.into(),
            ..Default::default()
        };
        let all = [
            n("mail", "Mail"),
            n("", "Backup"),
            n("Mail", "Mail"),
            n("", "Backup"),
            n("chat", "Chat"),
        ];
        assert_eq!(groups(&all), [vec![0, 2], vec![1, 3], vec![4]]);
        assert_eq!(lines(["a  b".into(), " ".into(), "c".into()]), "a b\nc");
    }

    #[test]
    fn a_program_is_one_row_in_the_mixer() {
        let p = |name: &str, level, muted| Playing {
            name: name.into(),
            level,
            muted,
            path: String::new(),
        };
        let l = mixer(vec![p("Spotify", 0.4, false), p("browser", 0.2, true), p("browser", 0.8, false)]);
        assert_eq!(l, [p("browser", 0.8, false), p("Spotify", 0.4, false)]);
    }

    #[test]
    fn how_long_ago() {
        assert_eq!(ago(0, 1000), None);
        assert_eq!(ago(1000, 1030), Some(Ago::Now));
        assert_eq!(ago(2000, 1000), Some(Ago::Now), "un reloj que va por delante");
        assert_eq!(ago(1000, 1000 + 61), Some(Ago::Minutes(1)));
        assert_eq!(ago(1000, 1000 + 7200), Some(Ago::Hours(2)));
        assert_eq!(ago(1000, 1000 + 3 * 86_400), Some(Ago::Days(3)));
    }

    #[test]
    fn what_was_asked_shows_at_once() {
        let mut d = Data::default();
        // Sin lectura aún, no se inventa nada.
        d.expect(&Do::Wifi(false), 0.0);
        assert_eq!(d.network, None);
        d.take(News::Network(Network {
            wifi: Some(Radio::On),
            bluetooth: Some(Radio::Off),
            list: vec![wifi("Home", 70, true, false)],
            ..Default::default()
        }));
        d.expect(&Do::Join("Home".into()), 10.0);
        assert!(d.joining("Home", 11.0) && !d.joining("Work", 11.0) && !d.joining("Home", 30.0));
        d.take(News::Network(Network {
            wifi: Some(Radio::On),
            list: vec![wifi("Home", 70, true, true)],
            ..Default::default()
        }));
        assert!(!d.joining("Home", 11.0), "ya está dentro");
        d.expect(&Do::JoinWith("Work".into(), Secret::default(), true), 10.0);
        d.expect(&Do::Link("A".into(), true), 10.0);
        d.expect(&Do::Scan, 10.0);
        assert!(d.joining("Work", 29.0) && d.scanning(11.0) && !d.scanning(15.0));
        assert_eq!(
            (d.linking("A", 11.0), d.linking("B", 11.0), d.linking("A", 30.0)),
            (Some(true), None, None)
        );
        d.take(News::Network(Network {
            wifi: Some(Radio::On),
            list: vec![wifi("Home", 70, true, true)],
            failed: Some("Work".into()),
            devices: Some(vec![Device {
                address: "A".into(),
                connected: true,
                ..Default::default()
            }]),
            ..Default::default()
        }));
        assert!(!d.joining("Work", 11.0) && d.linking("A", 11.0).is_none());
        d.expect(&Do::Leave, 0.0);
        assert!(!d.network.as_ref().unwrap().list[0].connected);
        d.expect(&Do::Wifi(false), 0.0);
        let n = d.network.as_ref().unwrap();
        assert_eq!((n.wifi, n.list.len()), (Some(Radio::Off), 0));

        let out = |id: &str, current| Output {
            id: id.into(),
            name: id.into(),
            current,
            gear: Gear::Speaker,
        };
        d.take(News::Sound(Sound {
            outputs: vec![out("a", true), out("b", false)],
            apps: vec![Playing {
                name: "Player".into(),
                level: 0.0,
                muted: true,
                path: String::new(),
            }],
            inputs: vec![out("m", false)],
            mic: Some(Mic::default()),
        }));
        d.expect(&Do::Input("m".into()), 0.0);
        d.expect(&Do::MicLevel(0.4), 0.0);
        d.expect(&Do::MicMute(true), 0.0);
        let s = d.sound.as_ref().unwrap();
        assert!(s.inputs[0].current && s.mic == Some(Mic { level: 0.4, muted: true }));
        d.expect(&Do::Output("b".into()), 0.0);
        d.expect(&Do::AppVolume("Player".into(), 0.5), 0.0);
        let s = d.sound.as_ref().unwrap();
        assert!(!s.outputs[0].current && s.outputs[1].current);
        assert!(s.apps[0].level == 0.5 && !s.apps[0].muted);
        d.expect(&Do::AppMute("Player".into(), true), 0.0);
        assert!(d.sound.as_ref().unwrap().apps[0].muted);
    }

    #[test]
    fn only_the_theme_choice_takes_the_accent() {
        let red = Color::hex(0xFF4017);
        let seen = |c: RadioColors| [c.wifi(), c.bluetooth()].map(|c| crate::rusty_skin::with_accent(c, red));
        assert_eq!(seen(RadioColors::Own), [palette::WIFI, palette::TASK_VIOLET]);
        assert_eq!(seen(RadioColors::Blue), [palette::WIFI; 2]);
        assert_eq!(seen(RadioColors::Theme), [red; 2]);
    }

    #[test]
    fn who_decides_that_windows_connects_by_itself() {
        let base = wifi("a", 50, false, false);
        assert_eq!(base.auto_choice(), None, "con usuario: se hace en Windows");
        let home = Wifi {
            typed: true,
            ..base.clone()
        };
        let open = Wifi {
            secured: false,
            plain: true,
            ..base.clone()
        };
        assert_eq!((home.auto_choice(), open.auto_choice()), (Some(true), Some(false)));
        let saved = |auto| Wifi {
            saved: true,
            auto,
            ..home.clone()
        };
        assert_eq!(
            [Some(false), Some(true), None].map(|a| saved(a).auto_choice()),
            [Some(false), Some(true), None]
        );
        let mut d = Data::default();
        d.take(News::Network(Network {
            list: vec![saved(Some(true))],
            ..Default::default()
        }));
        d.expect(&Do::AutoJoin("a".into(), false), 0.0);
        assert_eq!(d.network.unwrap().list[0].auto, Some(false));
    }

    #[test]
    fn the_networks_of_a_moment_ago_stay_while_windows_looks() {
        let before = [wifi("Home", 70, true, true), wifi("Cafe", 40, false, false)];
        let now = still_there(vec![wifi("Work", 60, true, true)], &before);
        let seen: Vec<_> = now.iter().map(|w| (w.name.as_str(), w.connected)).collect();
        assert_eq!(seen, [("Work", true), ("Home", false), ("Cafe", false)]);
        let same = still_there(vec![wifi("Home", 20, true, false)], &before);
        assert!(same[0].signal == 20 && !same[0].connected && same.len() == 2, "vale lo de ahora");
    }

    #[test]
    fn dismissed_notes_go_and_the_texts_do_not_stay() {
        let note = |id| Note {
            id,
            title: "secret".into(),
            ..Default::default()
        };
        let mut d = Data::default();
        d.take(News::Notes {
            notes: Notes::List(vec![note(1), note(2), note(3)]),
            quiet: Some(false),
        });
        d.expect(&Do::Quiet(true), 0.0);
        assert_eq!(d.quiet, Some(true));
        d.expect(&Do::Dismiss(vec![1, 3]), 0.0);
        assert_eq!(d.notes, Some(Notes::List(vec![note(2)])));
        assert!(!format!("{d:?}").contains("secret"), "ni en el log");
        d.forget_texts();
        assert_eq!(d.notes, None);
    }

    #[test]
    fn of_a_drag_only_the_last_level_counts() {
        let v = |n: &str, l| Do::AppVolume(n.into(), l);
        let all = vec![
            v("a", 0.1),
            Do::Brightness(10),
            v("b", 0.2),
            Do::Wifi(true),
            v("a", 0.3),
            Do::Brightness(20),
        ];
        assert_eq!(latest(all), [v("b", 0.2), Do::Wifi(true), v("a", 0.3), Do::Brightness(20)]);
    }

    #[test]
    fn a_note_is_one_line_and_not_endless() {
        assert_eq!(one_line("  two\n\n lines\there "), "two lines here");
        assert_eq!(one_line(&"a".repeat(900)).chars().count(), NOTE_CHARS);
    }
}
