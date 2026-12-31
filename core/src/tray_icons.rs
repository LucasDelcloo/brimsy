//! Los iconos de los programas de fondo, leídos de lo que cada programa manda a
//! la barra de tareas (`Shell_NotifyIcon`): Windows no deja preguntar cuáles
//! hay, solo oírlos llegar. Aquí, sin tocar Windows: qué dice cada mensaje, qué
//! iconos quedan y qué se le contesta a un programa cuando se pulsa el suyo.
//!
//! Los mensajes vienen de otros procesos: nada de lo que digan puede hacer
//! fallar esto, solo no entenderse.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use std::collections::HashMap;

use crate::taskbar_row::TrayIcon;

/// `dwData` de los mensajes que tratan de iconos.
pub const ABOUT_ICONS: usize = 1;
/// Más no se guardan, mande lo que mande un programa.
const MOST: usize = 256;

const SIGNATURE: u32 = 0x3475_3423;
/// Lo que va antes del `NOTIFYICONDATAW` (con identificadores de 32 bits).
const HEAD: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Add,
    Modify,
    Delete,
    Focus,
    SetVersion,
}

/// Cómo quiere un programa que le cuenten los clics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V0,
    V3,
    V4,
}

/// Quién es un icono: su GUID si lo tiene; si no, su ventana y su número.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Guid([u8; 16]),
    Window(u32, u32),
}

/// Lo que pide un programa. Cada campo, solo si dice traerlo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub verb: Verb,
    pub id: Id,
    pub window: u32,
    pub uid: u32,
    pub callback: Option<u32>,
    /// Su `HICON`; cero lo quita.
    pub icon: Option<u32>,
    pub tip: Option<String>,
    pub hidden: Option<bool>,
    pub version: Option<Version>,
}

/// Lee un mensaje, o `None` si no se entiende.
pub fn parse(bytes: &[u8]) -> Option<Request> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if word(0)? != SIGNATURE {
        return None;
    }
    let verb = match word(4)? {
        0 => Verb::Add,
        1 => Verb::Modify,
        2 => Verb::Delete,
        3 => Verb::Focus,
        4 => Verb::SetVersion,
        _ => return None,
    };
    let field = |at: usize| word(HEAD + at);
    let (window, uid, flags) = (field(0x04)?, field(0x08)?, field(0x0C)?);
    let has = |flag: u32| flags & flag != 0;
    let tip = || {
        let from = HEAD + 0x18;
        let raw = bytes.get(from..bytes.len().min(from + 256))?;
        let units = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
        let text: Vec<u16> = units.take_while(|u| *u != 0).collect();
        Some(String::from_utf16_lossy(&text))
    };
    let guid = || bytes.get(HEAD + 0x3A8..HEAD + 0x3B8)?.try_into().ok().filter(|g| *g != [0u8; 16]);
    const HIDDEN: u32 = 1;
    Some(Request {
        verb,
        id: has(0x20).then(guid).flatten().map_or(Id::Window(window, uid), Id::Guid),
        window,
        uid,
        callback: has(0x01).then(|| field(0x10)).flatten(),
        icon: has(0x02).then(|| field(0x14)).flatten(),
        tip: has(0x04).then(tip).flatten(),
        hidden: match has(0x08).then(|| field(0x11C)).flatten() {
            Some(mask) if mask & HIDDEN != 0 => field(0x118).map(|s| s & HIDDEN != 0),
            _ => None,
        },
        version: match (verb, field(0x320)) {
            (Verb::SetVersion, Some(0)) => Some(Version::V0),
            (Verb::SetVersion, Some(3)) => Some(Version::V3),
            (Verb::SetVersion, Some(4)) => Some(Version::V4),
            _ => None,
        },
    })
}

/// Ancho, alto y píxeles BGRA premultiplicados.
pub type Picture = (u32, u32, Vec<u8>);

/// Lo que se miró en el programa mientras espera respuesta.
#[derive(Default)]
pub struct Seen {
    /// `Some(None)` si quita su dibujo.
    pub picture: Option<Option<Picture>>,
    /// De qué proceso es la ventana.
    pub pid: Option<u32>,
    /// Lo que contestó Windows a lo mismo; `None` si no contestó.
    pub windows_said: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// Lo que diría una barra de tareas si nadie más contesta.
    pub yes: bool,
    /// No se conocía.
    pub fresh: bool,
}

#[derive(Clone, Debug)]
struct Icon {
    key: u64,
    id: Id,
    window: u32,
    uid: u32,
    callback: Option<u32>,
    /// `None`: lo tiene Windows de antes y no hay forma de preguntárselo.
    version: Option<Version>,
    tip: String,
    hidden: bool,
    picture: Option<Picture>,
    pid: u32,
}

/// A quién avisar de un clic y con qué.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub window: u32,
    pub pid: u32,
    pub message: u32,
    /// `wParam` y `lParam` de cada aviso, en orden.
    pub words: Vec<(usize, isize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    /// El segundo de dos seguidos.
    Double,
    Right,
}

#[derive(Default)]
pub struct Icons {
    all: Vec<Icon>,
    last: u64,
    /// La versión que un programa fijó para un icono que aún no se conoce.
    versions: HashMap<Id, Version>,
}

impl Icons {
    pub fn knows(&self, id: Id) -> bool {
        self.all.iter().any(|i| i.id == id)
    }

    pub fn apply(&mut self, r: Request, seen: Seen) -> Answer {
        let at = self.all.iter().position(|i| i.id == r.id);
        let refused = seen.windows_said == Some(false);
        match r.verb {
            // Sin que Windows lo aceptara, su lista y esta dejarían de coincidir.
            Verb::Modify | Verb::SetVersion if refused => Answer::default(),
            Verb::Add => self.add(at, r, seen, refused),
            Verb::Modify => match at {
                Some(at) => {
                    self.merge(at, r, seen);
                    Answer { yes: true, fresh: false }
                }
                // Windows lo tiene y aquí se perdió su llegada: si trae todo lo
                // que hace falta para enseñarlo y pulsarlo, es como si llegara.
                None if seen.windows_said == Some(true)
                    && r.callback.is_some()
                    && r.hidden != Some(true)
                    && seen.pid.is_some()
                    && matches!(seen.picture, Some(Some(_))) =>
                {
                    self.add(None, r, seen, true)
                }
                None => Answer::default(),
            },
            Verb::Delete => {
                self.versions.remove(&r.id);
                let yes = at.map(|at| self.all.remove(at)).is_some();
                Answer { yes, fresh: false }
            }
            Verb::SetVersion => {
                let Some(v) = r.version else { return Answer::default() };
                match at {
                    Some(at) => self.all[at].version = Some(v),
                    None if self.versions.len() < MOST => {
                        self.versions.insert(r.id, v);
                    }
                    None => {}
                }
                let yes = at.is_some();
                Answer { yes, fresh: false }
            }
            Verb::Focus => Answer { yes: true, fresh: false },
        }
    }

    /// `kept`: Windows ya tenía este icono y se quedó con el suyo, y con la
    /// versión que su programa le puso.
    fn add(&mut self, at: Option<usize>, r: Request, seen: Seen, kept: bool) -> Answer {
        let remembered = self.versions.remove(&r.id);
        let fresh = at.is_none();
        let at = match at {
            Some(at) => at,
            None if self.all.len() >= MOST => return Answer::default(),
            None => {
                self.last += 1;
                self.all.push(Icon {
                    key: self.last,
                    id: r.id,
                    window: r.window,
                    uid: r.uid,
                    callback: None,
                    version: remembered,
                    tip: String::new(),
                    hidden: false,
                    picture: None,
                    pid: 0,
                });
                self.all.len() - 1
            }
        };
        let i = &mut self.all[at];
        if !kept {
            // Cada llegada empieza de cero.
            i.version = Some(Version::V0);
        }
        (i.window, i.uid) = (r.window, r.uid);
        i.pid = seen.pid.unwrap_or(0);
        self.merge(at, r, seen);
        Answer { yes: fresh, fresh }
    }

    fn merge(&mut self, at: usize, r: Request, seen: Seen) {
        let i = &mut self.all[at];
        i.callback = r.callback.or(i.callback);
        i.tip = r.tip.unwrap_or_else(|| std::mem::take(&mut i.tip));
        i.hidden = r.hidden.unwrap_or(i.hidden);
        if let Some(p) = seen.picture {
            i.picture = p;
        }
    }

    /// Los que hay que enseñar, por orden de llegada. Se van los de programas
    /// que ya no están: `lives` dice si esa ventana sigue siendo de ese proceso.
    pub fn list(&mut self, lives: impl Fn(u32, u32) -> bool) -> Vec<TrayIcon> {
        self.all.retain(|i| lives(i.window, i.pid));
        let shown = self
            .all
            .iter()
            .filter(|i| !i.hidden && i.callback.is_some() && !already_in_the_row(i.id));
        shown
            .map(|i| TrayIcon {
                key: i.key,
                tip: i.tip.clone(),
                picture: i.picture.clone(),
            })
            .collect()
    }

    /// Lo que espera oír el programa de ese icono cuando se pulsa en `at`
    /// (píxeles de pantalla).
    pub fn press(&self, key: u64, click: Click, at: (i32, i32)) -> Option<Press> {
        let i = self.all.iter().find(|i| i.key == key)?;
        const DOWN: u32 = 0x201;
        const UP: u32 = 0x202;
        const TWICE: u32 = 0x203;
        const RIGHT_DOWN: u32 = 0x204;
        const RIGHT_UP: u32 = 0x205;
        const SELECT: u32 = 0x400;
        const MENU: u32 = 0x7B;
        let (buttons, last) = match click {
            Click::Left => ([DOWN, UP], SELECT),
            Click::Double => ([TWICE, UP], SELECT),
            Click::Right => ([RIGHT_DOWN, RIGHT_UP], MENU),
        };
        let old = |event: u32| (i.uid as usize, event as isize);
        let half = |v: i32| v.clamp(i16::MIN.into(), i16::MAX.into()) as i16 as u16 as usize;
        let new = |event: u32| (half(at.0) | half(at.1) << 16, ((event & 0xFFFF) | (i.uid & 0xFFFF) << 16) as isize);
        let words = match i.version {
            Some(Version::V0) => buttons.map(old).to_vec(),
            Some(Version::V3) => [buttons[0], buttons[1], last].map(old).to_vec(),
            Some(Version::V4) => [buttons[0], buttons[1], last].map(new).to_vec(),
            // Sin saberla, lo que entiende uno antiguo y, al final, lo único que
            // mira uno nuevo: a cada uno lo del otro no le dice nada.
            None => vec![old(buttons[0]), old(buttons[1]), new(last)],
        };
        Some(Press {
            window: i.window,
            pid: i.pid,
            message: i.callback?,
            words,
        })
    }
}

/// Los de volumen, red y batería del propio Windows: la fila ya los tiene.
fn already_in_the_row(id: Id) -> bool {
    // {7820AE73..75-23E3-4229-82C1-E41CB67D5B9C}
    const REST: [u8; 15] = [
        0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
    ];
    matches!(id, Id::Guid(g) if (0x73..=0x75).contains(&g[0]) && g[1..] == REST)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un mensaje como los que arma Windows.
    fn message(verb: u32, window: u32, uid: u32, flags: u32) -> Vec<u8> {
        let mut b = vec![0u8; 964];
        for (at, v) in [
            (0, SIGNATURE),
            (4, verb),
            (HEAD, 956),
            (HEAD + 4, window),
            (HEAD + 8, uid),
            (HEAD + 0xC, flags),
        ] {
            put(&mut b, at, v);
        }
        put(&mut b, HEAD + 0x10, 0x8001);
        put(&mut b, HEAD + 0x14, 77);
        for (i, u) in "Sync".encode_utf16().enumerate() {
            b[HEAD + 0x18 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn version(window: u32, uid: u32, v: u32) -> Request {
        let mut b = message(4, window, uid, 0);
        put(&mut b, HEAD + 0x320, v);
        parse(&b).unwrap()
    }

    fn seen(said: Option<bool>) -> Seen {
        Seen {
            picture: Some(Some((1, 1, vec![9; 4]))),
            pid: Some(5),
            windows_said: said,
        }
    }

    const ALL: u32 = 0x01 | 0x02 | 0x04;

    fn with_one(said: bool) -> Icons {
        let mut i = Icons::default();
        let a = i.apply(parse(&message(0, 10, 3, ALL)).unwrap(), seen(Some(said)));
        assert_eq!(a, Answer { yes: true, fresh: true });
        i
    }

    #[test]
    fn a_message_says_only_what_its_flags_say() {
        let r = parse(&message(0, 10, 3, ALL)).unwrap();
        assert_eq!(
            (r.verb, r.id, r.callback, r.icon),
            (Verb::Add, Id::Window(10, 3), Some(0x8001), Some(77))
        );
        assert_eq!((r.tip.as_deref(), r.hidden, r.version), (Some("Sync"), None, None));
        let r = parse(&message(1, 10, 3, 0)).unwrap();
        assert_eq!((r.callback, r.icon, r.tip), (None, None, None));

        let mut b = message(0, 10, 3, 0x20 | 0x08);
        b[HEAD + 0x3A8] = 4;
        put(&mut b, HEAD + 0x118, 1);
        assert_eq!(parse(&b).unwrap().hidden, None, "la máscara no habla de esconderlo");
        put(&mut b, HEAD + 0x11C, 1);
        let r = parse(&b).unwrap();
        assert!(matches!(r.id, Id::Guid(g) if g[0] == 4) && r.hidden == Some(true));
    }

    #[test]
    fn nothing_a_program_sends_can_break_it() {
        let full = message(0, 10, 3, u32::MAX);
        let mut icons = Icons::default();
        for n in 0..full.len() {
            if let Some(r) = parse(&full[..n]) {
                icons.apply(r, Seen::default());
            }
        }
        // Bytes al azar con la firma buena, siempre los mismos.
        let mut x = 0x2545_F491u32;
        for _ in 0..4000 {
            let mut b: Vec<u8> = (0..(x % 1100) as usize)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    x as u8
                })
                .collect();
            x = x.wrapping_add(7);
            if b.len() >= 8 {
                put(&mut b, 0, SIGNATURE);
                put(&mut b, 4, x % 6);
            }
            if let Some(r) = parse(&b) {
                icons.apply(r, seen(None));
            }
        }
        for uid in 0..600 {
            icons.apply(parse(&message(0, 1, uid, ALL)).unwrap(), seen(None));
        }
        assert_eq!(icons.all.len(), MOST);
    }

    #[test]
    fn it_comes_changes_and_goes() {
        let mut i = with_one(true);
        let shown = i.list(|w, pid| (w, pid) == (10, 5));
        assert_eq!((shown.len(), shown[0].tip.as_str(), shown[0].picture.is_some()), (1, "Sync", true));

        // Solo el dibujo: el nombre se queda.
        i.apply(
            parse(&message(1, 10, 3, 0x02)).unwrap(),
            Seen {
                picture: Some(None),
                ..seen(Some(true))
            },
        );
        let shown = i.list(|_, _| true);
        assert_eq!((shown[0].tip.as_str(), &shown[0].picture), ("Sync", &None));

        assert!(i.apply(parse(&message(2, 10, 3, 0)).unwrap(), Seen::default()).yes);
        assert!(i.list(|_, _| true).is_empty());
    }

    #[test]
    fn a_program_that_is_gone_takes_its_icon_with_it() {
        let mut i = with_one(true);
        assert!(i.list(|_, _| false).is_empty() && !i.knows(Id::Window(10, 3)));
    }

    #[test]
    fn hidden_ones_and_those_of_the_row_are_not_shown() {
        let mut i = Icons::default();
        let mut b = message(0, 10, 3, ALL | 0x20);
        let volume = [
            0x73, 0xAE, 0x20, 0x78, 0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
        ];
        b[HEAD + 0x3A8..HEAD + 0x3B8].copy_from_slice(&volume);
        i.apply(parse(&b).unwrap(), seen(Some(true)));
        let mut b = message(0, 11, 3, ALL | 0x08);
        put(&mut b, HEAD + 0x118, 1);
        put(&mut b, HEAD + 0x11C, 1);
        i.apply(parse(&b).unwrap(), seen(Some(true)));
        assert!(i.all.len() == 2 && i.list(|_, _| true).is_empty());
    }

    #[test]
    fn one_windows_had_already_is_taken_from_a_change_that_brings_it_all() {
        let mut i = Icons::default();
        let change = |flags| parse(&message(1, 10, 3, flags)).unwrap();
        assert!(!i.apply(change(0x02), seen(Some(true))).fresh, "sin a quién avisar no sirve");
        assert!(!i.apply(change(ALL), seen(Some(false))).fresh, "Windows no lo tiene");
        assert!(!i.apply(change(ALL), seen(None)).fresh);
        assert!(i.apply(change(ALL), seen(Some(true))).fresh);
        assert_eq!(i.all[0].version, None);
    }

    #[test]
    fn a_click_speaks_the_version_of_the_program() {
        let at = (-2, 300);
        let place = 0xFFFE | 300 << 16;
        let words = |i: &Icons, c| i.press(1, c, at).unwrap().words;

        let mut i = with_one(true);
        assert_eq!(words(&i, Click::Left), [(3, 0x201), (3, 0x202)]);
        assert_eq!(words(&i, Click::Double), [(3, 0x203), (3, 0x202)]);
        i.apply(version(10, 3, 3), seen(Some(true)));
        assert_eq!(words(&i, Click::Right), [(3, 0x204), (3, 0x205), (3, 0x7B)]);
        i.apply(version(10, 3, 4), seen(Some(true)));
        assert_eq!(words(&i, Click::Left), [(place, 0x3_0201), (place, 0x3_0202), (place, 0x3_0400)]);
        let p = i.press(1, Click::Left, at).unwrap();
        assert_eq!((p.window, p.pid, p.message), (10, 5, 0x8001));
        assert_eq!(i.press(2, Click::Left, at), None);

        // La tenía Windows de antes: no se sabe cuál es.
        let mut i = with_one(false);
        assert_eq!(words(&i, Click::Right), [(3, 0x204), (3, 0x205), (place, 0x3_007B)]);
        // Volver a llegar, y que Windows lo acepte, empieza de cero.
        i.apply(version(10, 3, 4), seen(Some(true)));
        i.apply(parse(&message(0, 10, 3, ALL)).unwrap(), seen(Some(false)));
        assert_eq!(i.all[0].version, Some(Version::V4));
        i.apply(parse(&message(0, 10, 3, ALL)).unwrap(), seen(Some(true)));
        assert_eq!(i.all[0].version, Some(Version::V0));
    }

    #[test]
    fn a_version_set_before_the_icon_is_known_is_kept_for_it() {
        let mut i = Icons::default();
        i.apply(version(10, 3, 4), seen(Some(true)));
        i.apply(parse(&message(0, 10, 3, ALL)).unwrap(), seen(Some(false)));
        assert_eq!(i.all[0].version, Some(Version::V4));
    }
}
