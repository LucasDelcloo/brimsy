//! Las sesiones de los ayudantes de IA, cada una con su figura y su nombre: con
//! tres de Claude Code a la vez hace falta saber cuál es cuál. El color sigue
//! diciendo de qué ayudante son; lo que cambia es la figura. El nombre sale
//! solo: la carpeta, y si dos comparten carpeta, el título de cada una.

use crate::agent::{clean, Act, Signal, Who};
use crate::settings::{MascotKind, MascotLook};
use serde::{Deserialize, Serialize};

/// Callada tanto rato (s), su sitio queda libre.
const HELD_S: f64 = 20.0 * 60.0;
/// Cada cuánto se vuelve a mirar cómo se llama una (s): el título puede llegar
/// tarde o cambiar.
const TITLE_S: f64 = 30.0;
const MAX: usize = 32;
/// Lo que cabe de un título en una casilla.
const WORDS: usize = 3;
const LETTERS: usize = 20;

/// Cuándo se dice el nombre de cada sesión.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionNames {
    /// Con varias del mismo ayudante.
    #[default]
    Auto,
    Always,
    Never,
}

/// Con qué cara sale un ayudante: la suya, o la de una de sus otras sesiones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guise {
    pub who: Who,
    /// 0, la elegida para él; las demás, las figuras que siguen.
    pub slot: usize,
}

impl<W: Into<Who>> From<W> for Guise {
    fn from(who: W) -> Self {
        Self { who: who.into(), slot: 0 }
    }
}

/// La figura del sitio `slot` junto a la elegida: otra, del mismo color.
pub fn figure(base: MascotLook, slot: usize) -> MascotLook {
    let kinds = MascotKind::ALL;
    let at = kinds.iter().position(|k| *k == base.kind).unwrap_or(0);
    MascotLook {
        kind: kinds[(at + slot) % kinds.len()],
        ..base
    }
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub session: u64,
    pub who: Who,
    pub slot: usize,
    pub folder: String,
    title: String,
    /// Cuándo se miró su título.
    asked: Option<f64>,
    /// Qué número hace entre las de su carpeta.
    nth: usize,
    last: f64,
    /// Cuándo acabó lo último; `None`, sigue en ello.
    pub done: Option<f64>,
    /// Se cerró o se interrumpió. Si vuelve y su sitio sigue libre, es suyo.
    gone: bool,
    /// La ventana en la que trabaja, la última que dijo; 0 si no se sabe.
    pub window: i64,
    /// Su conversación, para abrirla en su app; vacía si no se puede.
    pub talk: String,
}

impl Seat {
    fn held(&self, now: f64) -> bool {
        !self.gone && now - self.last < HELD_S
    }
}

/// El primer número que no está en `taken`.
fn lowest(taken: impl Iterator<Item = usize> + Clone) -> usize {
    (0..).find(|n| !taken.clone().any(|t| t == *n)).unwrap_or(0)
}

#[derive(Debug, Default)]
pub struct Seats {
    list: Vec<Seat>,
}

impl Seats {
    /// Un paso de un ayudante.
    pub fn on(&mut self, s: &Signal, now: f64) {
        let who = Who::of(&s.who);
        let at = self.list.iter().position(|x| x.session == s.session && x.who == who);
        let i = match at {
            // Cerrar una que no se conocía no la trae.
            None if s.act == Act::Gone => return,
            None => {
                if self.list.len() == MAX {
                    let oldest = (0..MAX).min_by(|a, b| self.list[*a].last.total_cmp(&self.list[*b].last));
                    self.list.remove(oldest.unwrap_or(0));
                }
                self.list.push(Seat {
                    session: s.session,
                    who,
                    slot: 0,
                    folder: String::new(),
                    title: String::new(),
                    asked: None,
                    nth: 0,
                    last: f64::NEG_INFINITY,
                    done: None,
                    gone: true,
                    window: 0,
                    talk: String::new(),
                });
                self.list.len() - 1
            }
            Some(i) => i,
        };
        let fresh = at.is_none();
        if !self.list[i].held(now) {
            // Llega o vuelve: a su sitio si está libre, o al primero que lo esté.
            let others = self.peers(who, now).map(|x| x.slot);
            let slot = self.list[i].slot;
            if fresh || others.clone().any(|n| n == slot) {
                self.list[i].slot = lowest(others);
            }
        }
        let moved = !s.folder.is_empty() && s.folder != self.list[i].folder;
        if moved || !self.list[i].held(now) {
            let folder = if s.folder.is_empty() {
                self.list[i].folder.clone()
            } else {
                s.folder.clone()
            };
            let twins = self.peers(who, now).filter(|x| x.session != s.session && x.folder == folder);
            let nth = lowest(twins.map(|x| x.nth));
            (self.list[i].folder, self.list[i].nth) = (folder, nth);
        }
        let x = &mut self.list[i];
        x.last = now;
        // Casi ningún paso la trae: sigue valiendo la de antes.
        if s.window != 0 {
            x.window = s.window;
        }
        if !s.talk.is_empty() {
            x.talk.clone_from(&s.talk);
        }
        x.gone = s.act == Act::Gone;
        x.done = matches!(s.act, Act::Done | Act::Fail | Act::Gone).then_some(now);
    }

    /// Las que tienen sitio, en el orden en que llegaron.
    pub fn live(&self, now: f64) -> impl Iterator<Item = &Seat> + Clone {
        self.list.iter().filter(move |x| x.held(now))
    }

    fn peers(&self, who: Who, now: f64) -> impl Iterator<Item = &Seat> + Clone {
        self.live(now).filter(move |x| x.who == who)
    }

    /// Las de `who`.
    pub fn of(&self, who: Who, now: f64) -> Vec<&Seat> {
        self.peers(who, now).collect()
    }

    /// El sitio de una sesión; 0 si no se sabe de ella.
    pub fn slot(&self, session: u64, who: Who) -> usize {
        self.find(session, who).map_or(0, |x| x.slot)
    }

    /// La ventana de una sesión; 0 si no se sabe.
    pub fn window(&self, session: u64, who: Who) -> i64 {
        self.find(session, who).map_or(0, |x| x.window)
    }

    /// Lo que abre su conversación, si su app sabe hacerlo.
    pub fn link(&self, session: u64, who: Who) -> Option<String> {
        crate::agent::talk_link(who, &self.find(session, who)?.talk)
    }

    fn find(&self, session: u64, who: Who) -> Option<&Seat> {
        self.list.iter().find(|x| x.session == session && x.who == who)
    }

    /// El nombre de una sesión, si toca decirlo. `tool` es el de su ayudante,
    /// para la que no dice en qué carpeta está.
    pub fn name(&self, session: u64, who: Who, tool: &str, names: SessionNames, now: f64) -> Option<String> {
        let me = self.find(session, who)?;
        let others = || self.peers(who, now).filter(|x| x.session != session);
        match names {
            SessionNames::Never => return None,
            SessionNames::Auto if others().next().is_none() => return None,
            _ => {}
        }
        let mut twins = others().filter(|x| x.folder == me.folder).peekable();
        if twins.peek().is_none() && !me.folder.is_empty() {
            return Some(me.folder.clone());
        }
        let title = short_title(&me.title);
        if !title.is_empty() && !twins.any(|x| short_title(&x.title) == title) {
            return Some(title);
        }
        let base = if me.folder.is_empty() { tool } else { &me.folder };
        Some(match me.nth {
            0 => base.to_string(),
            n => format!("{base} {}", n + 1),
        })
    }

    /// Las sesiones cuyo título hace falta y toca mirar: solo si la carpeta no
    /// basta. Quedan apuntadas como miradas.
    pub fn untitled(&mut self, names: SessionNames, now: f64) -> Vec<(Who, u64)> {
        let need = |x: &Seat| {
            let mut twins = self.peers(x.who, now).filter(|y| y.session != x.session && y.folder == x.folder);
            let shown = twins.next().is_some() || (names == SessionNames::Always && x.folder.is_empty());
            names != SessionNames::Never && shown && x.asked.is_none_or(|t| now - t >= TITLE_S)
        };
        let wanted: Vec<(Who, u64)> = self.live(now).filter(|x| need(x)).map(|x| (x.who, x.session)).collect();
        for x in &mut self.list {
            if wanted.contains(&(x.who, x.session)) {
                x.asked = Some(now);
            }
        }
        wanted
    }

    /// Cómo se llama una; `true` si cambia algo.
    pub fn entitle(&mut self, who: Who, session: u64, title: &str) -> bool {
        let title = clean(title, 80);
        match self.list.iter_mut().find(|x| x.session == session && x.who == who) {
            Some(x) if !title.is_empty() && x.title != title => {
                x.title = title;
                true
            }
            _ => false,
        }
    }

    /// Lo de `who` se olvida: se apagó o se quitó.
    pub fn forget(&mut self, who: Who) {
        self.list.retain(|x| x.who != who);
    }
}

/// Las primeras palabras de un título, las que caben.
pub fn short_title(title: &str) -> String {
    let mut out = String::new();
    for word in title.split_whitespace().take(WORDS) {
        let len = out.chars().count() + word.chars().count() + usize::from(!out.is_empty());
        if len > LETTERS {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        // Una sola palabra larguísima.
        out = title.trim().chars().take(LETTERS - 1).collect();
        if !out.is_empty() {
            out.push('\u{2026}');
        }
    }
    out.trim_end_matches([',', ':', ';', '.', '-']).trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_hooks::Helper;
    use SessionNames::{Always, Auto, Never};

    const CLAUDE: Who = Who::Built(Helper::Claude);

    fn step(session: u64, folder: &str, act: Act) -> Signal {
        Signal {
            who: "Claude".into(),
            session,
            act,
            folder: folder.into(),
            at: 0,
            asked: false,
            window: 0,
            talk: String::new(),
            progress: None,
            detail: None,
        }
    }

    fn name(s: &Seats, session: u64, names: SessionNames, now: f64) -> Option<String> {
        s.name(session, CLAUDE, "Claude", names, now)
    }

    #[test]
    fn each_session_gets_its_own_figure_in_the_same_colour() {
        let mut s = Seats::default();
        for n in 1..=5 {
            s.on(&step(n, "app", Act::Think), 0.0);
        }
        let slots: Vec<usize> = (1..=5).map(|n| s.slot(n, CLAUDE)).collect();
        assert_eq!(slots, [0, 1, 2, 3, 4]);
        let base = MascotLook {
            kind: MascotKind::Pixel,
            tint: crate::settings::MascotTint::Orange,
            name: "Clem".into(),
        };
        let kinds: Vec<MascotKind> = slots.iter().map(|n| figure(base.clone(), *n).kind).collect();
        use MascotKind::*;
        assert_eq!(kinds, [Pixel, Buh, Kero, Ollie, Nimbi]);
        assert_eq!(figure(base.clone(), 10).kind, Pixel, "la undécima repite figura");
        assert!(slots.iter().all(|n| figure(base.clone(), *n).tint == base.tint), "nunca color");
    }

    #[test]
    fn a_figure_stays_and_a_free_one_is_used_again() {
        let mut s = Seats::default();
        s.on(&step(1, "a", Act::Think), 0.0);
        s.on(&step(2, "b", Act::Think), 1.0);
        // Acabar una tarea no es irse.
        s.on(&step(1, "a", Act::Done), 2.0);
        s.on(&step(3, "c", Act::Think), 3.0);
        assert_eq!((s.slot(1, CLAUDE), s.slot(2, CLAUDE), s.slot(3, CLAUDE)), (0, 1, 2));
        // Cerrada, la siguiente vuelve a la elegida; al volver, otra libre.
        s.on(&step(1, "a", Act::Gone), 4.0);
        s.on(&step(4, "d", Act::Think), 5.0);
        assert_eq!(s.slot(4, CLAUDE), 0);
        s.on(&step(1, "a", Act::Think), 6.0);
        assert_eq!(s.slot(1, CLAUDE), 3);
        // Interrumpida y seguida, la misma.
        s.on(&step(2, "b", Act::Gone), 7.0);
        s.on(&step(2, "b", Act::Think), 8.0);
        assert_eq!(s.slot(2, CLAUDE), 1);
        // Sola tras un buen rato, la elegida.
        s.on(&step(9, "z", Act::Think), 8.0 + HELD_S);
        assert_eq!((s.slot(9, CLAUDE), s.live(8.0 + HELD_S).count()), (0, 1));
    }

    #[test]
    fn another_helper_has_figures_of_its_own() {
        let mut s = Seats::default();
        s.on(&step(1, "a", Act::Think), 0.0);
        let codex = Signal {
            who: "Codex".into(),
            ..step(2, "a", Act::Think)
        };
        s.on(&codex, 0.0);
        assert_eq!(s.slot(2, Who::Built(Helper::Codex)), 0);
        assert_eq!(name(&s, 1, Auto, 1.0), None, "la única de Claude");
    }

    #[test]
    fn the_name_is_the_folder_then_the_title_then_a_number() {
        let mut s = Seats::default();
        s.on(&step(1, "shop", Act::Think), 0.0);
        assert_eq!(name(&s, 1, Auto, 0.0), None);
        assert_eq!(name(&s, 1, Always, 0.0).as_deref(), Some("shop"));
        s.on(&step(2, "docs", Act::Think), 0.0);
        assert_eq!(name(&s, 1, Auto, 0.0).as_deref(), Some("shop"));
        assert!(s.untitled(Auto, 0.0).is_empty(), "la carpeta basta");
        s.on(&step(3, "shop", Act::Think), 0.0);
        assert_eq!(name(&s, 3, Auto, 0.0).as_deref(), Some("shop 2"));
        assert_eq!(s.untitled(Auto, 0.0), [(CLAUDE, 1), (CLAUDE, 3)]);
        assert!(s.untitled(Auto, 1.0).is_empty(), "acaba de mirarse");
        assert!(s.entitle(CLAUDE, 3, "Fix the login page bug"));
        assert!(!s.entitle(CLAUDE, 3, "Fix the login page bug"));
        assert_eq!(name(&s, 3, Auto, 1.0).as_deref(), Some("Fix the login"));
        assert_eq!(name(&s, 1, Auto, 1.0).as_deref(), Some("shop"));
        // Con el mismo título no se distinguen: el número.
        s.entitle(CLAUDE, 1, "Fix the login form");
        assert_eq!(name(&s, 3, Auto, 1.0).as_deref(), Some("shop 2"));
        assert_eq!(name(&s, 3, Never, 1.0), None);
        assert!(s.untitled(Never, 99.0).is_empty());
    }

    #[test]
    fn without_a_folder_the_helper_gives_the_name() {
        let mut s = Seats::default();
        s.on(&step(1, "", Act::Think), 0.0);
        s.on(&step(2, "", Act::Think), 0.0);
        assert_eq!(name(&s, 1, Auto, 0.0).as_deref(), Some("Claude"));
        assert_eq!(name(&s, 2, Auto, 0.0).as_deref(), Some("Claude 2"));
        // La carpeta que se sabe no se pierde en un paso que no la dice.
        s.on(&step(2, "docs", Act::Read), 1.0);
        s.on(&step(2, "", Act::Done), 2.0);
        assert_eq!(name(&s, 2, Auto, 2.0).as_deref(), Some("docs"));
    }

    #[test]
    fn each_session_opens_its_own_conversation() {
        let mut s = Seats::default();
        let ids = ["local_aaaaaaaa-1", "local_bbbbbbbb-2"];
        for (n, id) in ids.iter().enumerate() {
            let talk = id.to_string();
            s.on(
                &Signal {
                    talk,
                    ..step(n as u64, "shop", Act::Think)
                },
                0.0,
            );
        }
        s.on(&step(0, "shop", Act::Run), 1.0);
        let link = |n| s.link(n, CLAUDE).unwrap_or_default();
        assert!(link(0).ends_with(ids[0]) && link(1).ends_with(ids[1]));
        assert_eq!(link(7), "");
    }

    #[test]
    fn each_session_remembers_its_window() {
        let mut s = Seats::default();
        let at = |session, act, window| Signal {
            window,
            ..step(session, "shop", act)
        };
        s.on(&at(1, Act::Think, 70), 0.0);
        s.on(&at(2, Act::Think, 80), 0.0);
        // Las herramientas no la dicen, y un Brimsy más viejo nunca.
        s.on(&at(1, Act::Run, 0), 1.0);
        s.on(&at(3, Act::Run, 0), 1.0);
        assert_eq!([1, 2, 3, 4].map(|n| s.window(n, CLAUDE)), [70, 80, 0, 0]);
        // Se siguió en otra terminal.
        s.on(&at(1, Act::Think, 90), 2.0);
        assert_eq!(s.window(1, CLAUDE), 90);
        assert_eq!(s.window(1, Who::Built(Helper::Codex)), 0, "la de otro no es la suya");
    }

    #[test]
    fn titles_are_cut_at_whole_words() {
        assert_eq!(short_title("Login fix"), "Login fix");
        assert_eq!(short_title("  Refactor: the payment service "), "Refactor: the");
        assert_eq!(short_title("Release, then sleep well"), "Release, then sleep");
        assert_eq!(short_title("Donaudampfschifffahrtsgesellschaft"), "Donaudampfschifffah…");
        assert_eq!(short_title(" "), "");
    }

    #[test]
    fn it_never_grows_without_end() {
        let mut s = Seats::default();
        for n in 0..100 {
            s.on(&step(n, "a", Act::Think), n as f64);
        }
        assert_eq!(s.live(100.0).count(), MAX);
        s.forget(CLAUDE);
        assert_eq!(s.live(100.0).count(), 0);
        s.on(&step(1, "a", Act::Gone), 101.0);
        assert!(s.list.is_empty());
    }
}
