//! Qué archivo nuevo de la carpeta Descargas es una descarga terminada, para
//! ponerla en el Estante. Los navegadores escriben con un nombre provisional y
//! al acabar le dan el suyo: ese cambio es la señal segura. Lo que llega ya
//! con su nombre solo cuenta si Windows lo marcó como venido de Internet, para
//! no guardar lo que el usuario mueve, edita o renombra ahí.

use std::collections::HashSet;

/// Sin cambios de tamaño durante este rato, el archivo está completo (s).
pub const SETTLE_S: f64 = 1.0;
/// La marca de Internet se escribe un poco después; más tarde ya no llega (s).
pub const GIVE_UP_S: f64 = 10.0;
/// Uno sin nombre provisional tiene que ser así de reciente (s).
pub const FRESH_S: f64 = 600.0;

/// Lo que Windows cuenta de la carpeta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Added(String),
    Renamed { from: String, to: String },
    Written(String),
    Removed(String),
}

/// Lo que se ve de un archivo al mirarlo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub size: u64,
    /// Con la marca de Internet.
    pub from_web: bool,
    /// Escrito hace menos de `FRESH_S`.
    pub fresh: bool,
}

/// Un nombre provisional de un navegador o de un gestor de descargas.
pub fn is_partial(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        ".crdownload",
        ".part",
        ".partial",
        ".download",
        ".opdownload",
        ".aria2",
        ".!ut",
        ".fdmdownload",
        ".hdpart",
        ".hdpart.json",
    ]
    .iter()
    .any(|e| name.ends_with(e))
}

/// Los que usan los programas para guardar por el camino.
fn is_scratch(name: &str) -> bool {
    name.starts_with('~') || name.to_lowercase().ends_with(".tmp") || name.eq_ignore_ascii_case("desktop.ini")
}

/// Si `Zone.Identifier` dice que el archivo vino de Internet.
pub fn zone_is_web(text: &str) -> bool {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("ZoneId="))
        .any(|z| matches!(z.trim(), "3" | "4"))
}

#[derive(Clone, Debug)]
struct Waiting {
    name: String,
    /// Dejó atrás su nombre provisional.
    sure: bool,
    size: Option<u64>,
    /// La última vez que cambió.
    since: f64,
}

/// Los archivos que acaban de llegar y aún no se sabe si están completos.
#[derive(Clone, Debug, Default)]
pub struct Arrivals {
    /// Los que ya estaban o ya pasaron: volver a guardar uno no es descargarlo.
    known: HashSet<String>,
    waiting: Vec<Waiting>,
}

impl Arrivals {
    pub fn new(there: impl IntoIterator<Item = String>) -> Self {
        Self {
            known: there.into_iter().map(|n| n.to_lowercase()).collect(),
            waiting: Vec::new(),
        }
    }

    /// Hay algo que mirar dentro de un momento.
    pub fn busy(&self) -> bool {
        !self.waiting.is_empty()
    }

    fn wait_for(&mut self, name: String, sure: bool, now: f64) {
        let new = self.known.insert(name.to_lowercase());
        if let Some(w) = self.waiting.iter_mut().find(|w| w.name.eq_ignore_ascii_case(&name)) {
            w.sure |= sure;
            w.since = now;
        } else if sure || new {
            self.waiting.push(Waiting {
                name,
                sure,
                size: None,
                since: now,
            });
        }
    }

    pub fn feed(&mut self, change: Change, now: f64) {
        match change {
            Change::Added(n) if !is_partial(&n) && !is_scratch(&n) => self.wait_for(n, false, now),
            Change::Renamed { from, to } => {
                let old = self.waiting.iter().position(|w| w.name.eq_ignore_ascii_case(&from));
                let old = old.map(|i| self.waiting.remove(i));
                if is_partial(&to) || is_scratch(&to) {
                } else if is_partial(&from) {
                    self.wait_for(to, true, now);
                } else if is_scratch(&from) {
                    self.wait_for(to, false, now);
                } else {
                    // Un cambio de nombre a mano: sigue esperando si esperaba.
                    self.known.insert(to.to_lowercase());
                    self.waiting.extend(old.map(|w| Waiting { name: to, ..w }));
                }
            }
            Change::Written(n) => {
                if let Some(w) = self.waiting.iter_mut().find(|w| w.name.eq_ignore_ascii_case(&n)) {
                    w.since = now;
                }
            }
            Change::Removed(n) => self.waiting.retain(|w| !w.name.eq_ignore_ascii_case(&n)),
            Change::Added(_) => {}
        }
    }

    /// Mira los que esperan y devuelve los que ya están. `look` da `None` si
    /// no hay un archivo que guardar (una carpeta, uno oculto, uno borrado).
    pub fn ready(&mut self, now: f64, look: impl Fn(&str) -> Option<Look>) -> Vec<String> {
        let mut done = Vec::new();
        self.waiting.retain_mut(|w| {
            let Some(l) = look(&w.name) else { return false };
            if w.size.replace(l.size) != Some(l.size) {
                w.since = now;
                return true;
            }
            let quiet = now - w.since;
            if quiet < SETTLE_S {
                return true;
            }
            if l.size > 0 && (w.sure || (l.from_web && l.fresh)) {
                done.push(w.name.clone());
                return false;
            }
            quiet < GIVE_UP_S
        });
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(n: &str) -> Change {
        Change::Added(n.into())
    }

    fn renamed(from: &str, to: &str) -> Change {
        Change::Renamed {
            from: from.into(),
            to: to.into(),
        }
    }

    const PLAIN: Look = Look {
        size: 9,
        from_web: false,
        fresh: true,
    };
    const WEB: Look = Look { from_web: true, ..PLAIN };

    /// Lo que sale mirando cada medio segundo hasta `until`.
    fn run(a: &mut Arrivals, until: f64, l: Look) -> Vec<String> {
        let mut out = Vec::new();
        let mut t = 0.0;
        while t <= until {
            out.extend(a.ready(t, |_| Some(l)));
            t += 0.5;
        }
        out
    }

    #[test]
    fn a_browser_download_arrives_when_it_gets_its_name() {
        // Chrome y Edge.
        let mut a = Arrivals::default();
        a.feed(added("7f3a.tmp"), 0.0);
        a.feed(renamed("7f3a.tmp", "Unconfirmed 12.crdownload"), 0.0);
        assert!(!a.busy(), "a medias no se espera a nadie");
        a.feed(renamed("Unconfirmed 12.crdownload", "report.pdf"), 0.0);
        assert_eq!(run(&mut a, 3.0, PLAIN), ["report.pdf"]);
        assert!(!a.busy());
        // Firefox guarda el sitio con un archivo vacío.
        a.feed(added("song.mp3"), 0.0);
        a.feed(added("song.x1.mp3.part"), 0.0);
        assert!(run(&mut a, 20.0, Look { size: 0, ..PLAIN }).is_empty());
        a.feed(renamed("song.x1.mp3.part", "song.mp3"), 0.0);
        assert_eq!(run(&mut a, 3.0, PLAIN), ["song.mp3"]);
    }

    #[test]
    fn a_long_download_of_hyperdownload_arrives_too() {
        let mut a = Arrivals::default();
        a.feed(added("app.zip.hdpart"), 0.0);
        a.feed(added("app.zip.hdpart.json.tmp"), 0.0);
        a.feed(renamed("app.zip.hdpart.json.tmp", "app.zip.hdpart.json"), 0.0);
        assert!(!a.busy(), "a medias no se espera a nadie");
        // Reserva todo el sitio al empezar: Windows no cuenta nada más hasta el final.
        assert!(run(&mut a, 60.0, PLAIN).is_empty());
        a.feed(renamed("app.zip.hdpart", "app.zip"), 60.0);
        assert!(a.ready(60.5, |_| Some(PLAIN)).is_empty());
        assert_eq!(a.ready(62.0, |_| Some(PLAIN)), ["app.zip"]);
    }

    #[test]
    fn a_file_with_its_own_name_needs_the_mark_of_the_web() {
        let mut a = Arrivals::default();
        a.feed(added("mail.docx"), 0.0);
        assert_eq!(run(&mut a, 3.0, WEB), ["mail.docx"]);
        a.feed(added("mine.docx"), 0.0);
        assert!(run(&mut a, 20.0, PLAIN).is_empty());
        assert!(!a.busy(), "no se mira para siempre");
        a.feed(added("old.zip"), 0.0);
        assert!(run(&mut a, 20.0, Look { fresh: false, ..WEB }).is_empty());
    }

    #[test]
    fn saving_or_renaming_is_not_downloading() {
        let mut a = Arrivals::new(["Report.docx".to_string()]);
        a.feed(renamed("Report.docx", "~WRL1.tmp"), 0.0);
        a.feed(renamed("~WRD2.tmp", "report.docx"), 0.0);
        assert!(!a.busy(), "Word lo guarda así");
        a.feed(renamed("report.docx", "Report 2.docx"), 0.0);
        assert!(!a.busy());
    }

    #[test]
    fn a_growing_file_is_waited_for() {
        let mut a = Arrivals::default();
        a.feed(renamed("a.part", "a.iso"), 0.0);
        for i in 0..20 {
            let l = Look { size: 1 + i, ..PLAIN };
            assert!(a.ready(i as f64, |_| Some(l)).is_empty());
        }
        assert_eq!(a.ready(20.5, |_| Some(Look { size: 20, ..PLAIN })), ["a.iso"]);
    }

    #[test]
    fn what_goes_away_or_changes_its_name_is_followed() {
        let mut a = Arrivals::default();
        a.feed(renamed("a.part", "a.pdf"), 0.0);
        a.feed(renamed("a.pdf", "b.pdf"), 0.1);
        assert_eq!(run(&mut a, 3.0, PLAIN), ["b.pdf"]);
        a.feed(renamed("c.part", "c.pdf"), 0.0);
        a.feed(Change::Removed("C.pdf".into()), 0.1);
        assert!(!a.busy());
        a.feed(renamed("d.part", "d"), 0.0);
        assert!(a.ready(0.5, |_| None).is_empty());
        assert!(!a.busy(), "una carpeta no se guarda");
    }

    #[test]
    fn the_zone_file_is_read() {
        assert!(zone_is_web("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n"));
        assert!(!zone_is_web("[ZoneTransfer]\r\nZoneId=0\r\n"));
        assert!(!zone_is_web(""));
    }
}
