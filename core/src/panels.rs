//! Los paneles que los botones de la fila abren dentro del notch: red, sonido,
//! batería, calendario y avisos. Aquí, lo que se sabe de cada uno y cómo se
//! ordena; leerlo de Windows y dibujarlo es de la app.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Kind {
    Network,
    Volume,
    Battery,
    Calendar,
    Notifications,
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
}

impl Wifi {
    /// De 1 a 4 barras.
    pub fn bars(&self) -> u8 {
        self.signal.min(100).div_ceil(25).max(1)
    }

    /// Se puede entrar sin escribir nada. Las demás las conecta Windows: aquí
    /// no se piden contraseñas.
    pub fn joins(&self) -> bool {
        self.saved || !self.secured
    }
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

/// Una salida de sonido.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub current: bool,
}

/// Un programa que suena (o que sonó y sigue abierto), con su volumen.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Playing {
    pub name: String,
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
    /// Windows no enseña las redes sin permiso de ubicación.
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub outputs: Vec<Output>,
    pub apps: Vec<Playing>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Power {
    pub mode: Option<PowerMode>,
    /// Lo que queda de batería, en segundos; `None` si Windows no lo sabe aún.
    pub left_s: Option<u32>,
    /// El brillo de la pantalla del portátil, de 0 a 100.
    pub brightness: Option<u8>,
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
    Network(Network),
    Sound(Sound),
    Power(Power),
    Notes(Notes),
}

/// Lo que se le pide.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Wifi(bool),
    Bluetooth(bool),
    /// Entrar en una red guardada o abierta.
    Join(String),
    /// Que el sonido salga por aquí.
    Output(String),
    AppVolume(String, f32),
    Mode(PowerMode),
    Brightness(u8),
    /// Quitar estos avisos.
    Dismiss(Vec<u32>),
}

/// Lo que se espera a que una red conecte antes de dejar de decirlo.
const JOIN_S: f64 = 15.0;

/// Lo que se sabe para dibujar los paneles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub network: Option<Network>,
    pub sound: Option<Sound>,
    pub power: Option<Power>,
    pub notes: Option<Notes>,
    /// La red en la que se está entrando, y hasta cuándo se dice.
    joining: Option<(String, f64)>,
}

impl Data {
    pub fn take(&mut self, news: News) {
        match news {
            News::Network(n) => {
                if self
                    .joining
                    .as_ref()
                    .is_some_and(|(j, _)| n.list.iter().any(|w| w.connected && w.name == *j))
                {
                    self.joining = None;
                }
                self.network = Some(n);
            }
            News::Sound(s) => self.sound = Some(s),
            News::Power(p) => self.power = Some(p),
            News::Notes(n) => self.notes = Some(n),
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
            Do::Join(name) => self.joining = Some((name.clone(), now + JOIN_S)),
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

    /// Los textos de los avisos no se quedan en memoria con el panel cerrado.
    pub fn forget_texts(&mut self) {
        self.notes = None;
    }
}

/// De lo que se ha pedido seguido, lo que hay que hacer: al arrastrar un
/// deslizador llega un nivel por fotograma y solo cuenta el último.
pub fn latest(all: Vec<Do>) -> Vec<Do> {
    let same = |a: &Do, b: &Do| match (a, b) {
        (Do::AppVolume(x, _), Do::AppVolume(y, _)) => x == y,
        (Do::Brightness(_), Do::Brightness(_)) => true,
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
        }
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
    fn bars_and_joining_without_a_password() {
        let bars = |s| wifi("a", s, false, false).bars();
        assert_eq!([0, 1, 25, 26, 75, 100, 200].map(bars), [1, 1, 1, 2, 3, 4, 4]);
        assert!(!wifi("a", 50, false, false).joins());
        assert!(wifi("a", 50, true, false).joins());
        let open = Wifi {
            secured: false,
            ..wifi("a", 50, false, false)
        };
        assert!(open.joins());
    }

    #[test]
    fn a_program_is_one_row_in_the_mixer() {
        let p = |name: &str, level, muted| Playing {
            name: name.into(),
            level,
            muted,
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
            hidden: false,
        }));
        d.expect(&Do::Join("Home".into()), 10.0);
        assert!(d.joining("Home", 11.0) && !d.joining("Work", 11.0) && !d.joining("Home", 30.0));
        d.take(News::Network(Network {
            wifi: Some(Radio::On),
            list: vec![wifi("Home", 70, true, true)],
            ..Default::default()
        }));
        assert!(!d.joining("Home", 11.0), "ya está dentro");
        d.expect(&Do::Wifi(false), 0.0);
        let n = d.network.as_ref().unwrap();
        assert_eq!((n.wifi, n.list.len()), (Some(Radio::Off), 0));

        let out = |id: &str, current| Output {
            id: id.into(),
            name: id.into(),
            current,
        };
        d.take(News::Sound(Sound {
            outputs: vec![out("a", true), out("b", false)],
            apps: vec![Playing {
                name: "Player".into(),
                level: 0.0,
                muted: true,
            }],
        }));
        d.expect(&Do::Output("b".into()), 0.0);
        d.expect(&Do::AppVolume("Player".into(), 0.5), 0.0);
        let s = d.sound.as_ref().unwrap();
        assert!(!s.outputs[0].current && s.outputs[1].current);
        assert!(s.apps[0].level == 0.5 && !s.apps[0].muted);
    }

    #[test]
    fn dismissed_notes_go_and_the_texts_do_not_stay() {
        let note = |id| Note {
            id,
            title: "secret".into(),
            ..Default::default()
        };
        let mut d = Data::default();
        d.take(News::Notes(Notes::List(vec![note(1), note(2), note(3)])));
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
