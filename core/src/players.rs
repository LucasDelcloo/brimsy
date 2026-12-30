//! Con varios reproductores a la vez, cuál enseña el notch: el que elige solo,
//! o el que el usuario pidió con el botón de la página Música. Aquí, cuándo
//! manda lo que pidió y a quién le toca después.

/// Al pasar de canción muchos reproductores se paran, o quitan su sesión, un
/// momento. Hasta estos segundos es el mismo que sigue, no uno que empieza.
pub const GAP_S: f64 = 3.0;

/// Un reproductor en una mirada.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// El de su sesión: crece, y ninguna repite el de otra.
    pub id: u64,
    pub app: String,
    pub playing: bool,
    /// Contesta. A uno que no, ni se le elige ni se le cuenta.
    pub alive: bool,
}

/// Lo que se enseña en la página: los nombres, sus apps y cuál es el de ahora.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Players {
    pub names: Vec<String>,
    /// La app de cada uno, en el mismo orden: por ella se pide su icono.
    pub apps: Vec<String>,
    pub shown: usize,
}

impl Players {
    /// La app y el nombre del que saldrá al pulsar; `None` si no hay más que uno.
    pub fn next(&self) -> Option<(&str, &str)> {
        let n = self.names.len();
        let i = (self.shown + 1) % n.max(1);
        (n > 1).then(|| (self.apps.get(i).map_or("", String::as_str), self.names[i].as_str()))
    }
}

/// Uno que ya se vio, y desde cuándo está callado: `None`, sonaba la última vez.
#[derive(Clone, Debug)]
struct Seen {
    id: u64,
    app: String,
    quiet: Option<f64>,
}

/// El elegido, su app y cuándo se le echó en falta.
#[derive(Clone, Debug)]
struct Pick {
    id: u64,
    app: String,
    gone: Option<f64>,
}

/// Lo que eligió el usuario, y lo que hace falta para saber cuándo deja de valer.
#[derive(Clone, Debug, Default)]
pub struct Choice {
    pick: Option<Pick>,
    seen: Vec<Seen>,
    /// El último que empezó a sonar, y su app.
    latest: Option<(u64, String)>,
}

impl Choice {
    /// Pasa al siguiente de `shown`, por orden de llegada y dando la vuelta: el
    /// orden de Windows cambia solo, y al pulsar seguido se saltaría alguno.
    pub fn next(&mut self, shown: Option<u64>, players: &[Player]) {
        // Un segundo clic antes de que se vea el primero sigue desde aquel.
        let shown = shown.map(|s| self.pick.as_ref().map_or(s, |p| p.id));
        let mut alive: Vec<&Player> = players.iter().filter(|p| p.alive).collect();
        alive.sort_by_key(|p| p.id);
        if alive.len() < 2 {
            return;
        }
        let after = alive.iter().find(|p| shown.is_some_and(|s| p.id > s)).unwrap_or(&alive[0]);
        self.pick = Some(Pick {
            id: after.id,
            app: after.app.clone(),
            gone: None,
        });
    }

    /// El elegido, mientras valga: hasta que se cierra o hasta que otro empieza
    /// a sonar. Que él se pare no cuenta. Hay que llamarla en cada mirada,
    /// también sin nadie elegido: así se sabe quién sonaba ya.
    pub fn hold(&mut self, players: &[Player], now: f64) -> Option<u64> {
        let known = std::mem::take(&mut self.seen);
        let there = |id: u64| players.iter().any(|p| p.id == id);
        let recent = |at: f64| now - at < GAP_S;
        // Una sesión nueva de una app que acaba de quitar la suya es la misma.
        let before = |p: &Player| {
            let same = known.iter().find(|s| s.id == p.id);
            same.or_else(|| known.iter().find(|s| s.app == p.app && !there(s.id)))
        };
        let starts = |p: &Player| p.alive && p.playing && before(p).is_none_or(|s| s.quiet.is_some_and(|at| !recent(at)));
        let mut started = players.iter().filter(|p| starts(p));
        match (started.next(), started.next()) {
            (Some(p), None) => self.latest = Some((p.id, p.app.clone())),
            // Varios a la vez, como al arrancar: no se sabe cuál.
            (Some(_), Some(_)) => self.latest = None,
            (None, _) => {
                self.latest = self.latest.take().and_then(|(id, app)| {
                    if let Some(p) = players.iter().find(|p| p.id == id) {
                        let gap = known.iter().any(|s| s.id == id && s.quiet.is_none_or(recent));
                        return (p.alive && (p.playing || gap)).then_some((id, app));
                    }
                    let same = players.iter().find(|p| p.app == app && !known.iter().any(|s| s.id == p.id));
                    let gap = known.iter().any(|s| s.id == id);
                    same.map(|p| p.id).or(gap.then_some(id)).map(|id| (id, app))
                });
            }
        }
        self.pick = self.pick.take().and_then(|mut k| {
            match players.iter().find(|p| p.id == k.id) {
                Some(p) if !p.alive => return None,
                Some(_) => k.gone = None,
                None if !recent(*k.gone.get_or_insert(now)) => return None,
                None => {
                    let new = |p: &&Player| p.app == k.app && !known.iter().any(|s| s.id == p.id);
                    if let Some(p) = players.iter().find(new) {
                        (k.id, k.gone) = (p.id, None);
                    }
                }
            }
            (!players.iter().any(|p| p.id != k.id && starts(p))).then_some(k)
        });
        let mut seen: Vec<Seen> = players
            .iter()
            .map(|p| Seen {
                id: p.id,
                app: p.app.clone(),
                quiet: match before(p) {
                    _ if p.playing => None,
                    Some(s) => s.quiet.or(Some(now)),
                    None => Some(f64::NEG_INFINITY),
                },
            })
            .collect();
        // Los que se acaban de ir, por si vuelven.
        // Otra ventana del mismo navegador, que ya estaba, no es él.
        let back = |app: &str| players.iter().any(|p| p.app == app && !known.iter().any(|k| k.id == p.id));
        for s in known.iter().filter(|s| !there(s.id)) {
            let at = s.quiet.unwrap_or(now);
            if recent(at) && !back(&s.app) {
                seen.push(Seen {
                    quiet: Some(at),
                    ..s.clone()
                });
            }
        }
        self.seen = seen;
        self.pick.as_ref().map(|k| k.id).filter(|id| there(*id))
    }

    /// El último que empezó, si suena. Con dos a la vez Windows puede seguir
    /// señalando al de antes (issue 3); lo que se quiere ver es lo que se acaba
    /// de poner. Vale lo de la última mirada de `hold`.
    pub fn latest(&self, players: &[Player]) -> Option<u64> {
        let (id, _) = self.latest.as_ref()?;
        players.iter().any(|p| p.id == *id && p.alive && p.playing).then_some(*id)
    }

    /// Suelta al elegido, si lo hay: no se le puede enseñar.
    pub fn let_go(&mut self) -> bool {
        self.pick.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: u64, app: &str, playing: bool) -> Player {
        Player {
            id,
            app: app.into(),
            playing,
            alive: true,
        }
    }

    /// Spotify y el navegador suenan, y el usuario pasa al navegador.
    fn picked() -> Choice {
        let mut c = Choice::default();
        let both = [p(1, "spotify", true), p(2, "edge", true)];
        assert_eq!(c.hold(&both, 0.0), None, "sin elegir, decide el notch");
        c.next(Some(1), &both);
        assert_eq!(c.hold(&both, 0.1), Some(2));
        c
    }

    #[test]
    fn two_quick_clicks_go_two_players_on() {
        let mut c = Choice::default();
        let all = [p(1, "a", true), p(2, "b", true), p(3, "c", true)];
        c.hold(&all, 0.0);
        c.next(Some(1), &all);
        // Aún se ve el primero.
        c.next(Some(1), &all);
        assert_eq!(c.hold(&all, 0.1), Some(3));
    }

    #[test]
    fn the_last_to_start_is_the_one_shown() {
        let mut c = Choice::default();
        let look = |c: &mut Choice, all: &[Player], now: f64| {
            c.hold(all, now);
            c.latest(all)
        };
        let both = |a: bool, b: bool| [p(1, "edge", a), p(2, "brave", b)];
        assert_eq!(look(&mut c, &both(true, true), 0.0), None, "al arrancar decide Windows");
        assert_eq!(look(&mut c, &both(true, false), 1.0), None);
        assert_eq!(
            look(&mut c, &both(true, true), 9.0),
            Some(2),
            "volvió a empezar con el otro sonando"
        );
        assert_eq!(look(&mut c, &both(true, true), 60.0), Some(2));
        // Entre dos canciones se para un momento: es el mismo que sigue.
        assert_eq!(look(&mut c, &both(true, false), 61.0), None);
        assert_eq!(look(&mut c, &both(true, true), 61.5), Some(2));
        // Parado de verdad, ya no; y al empezar el otro, el otro.
        look(&mut c, &both(true, false), 70.0);
        assert_eq!(look(&mut c, &both(false, false), 80.0), None);
        assert_eq!(look(&mut c, &both(true, false), 90.0), Some(1));
    }

    #[test]
    fn a_window_of_the_same_browser_may_come_back_with_another_session() {
        let mut c = Choice::default();
        let two = [p(1, "edge", true), p(2, "edge", true), p(3, "spotify", true)];
        c.hold(&two, 0.0);
        c.next(Some(2), &two);
        assert_eq!(c.hold(&two, 0.1), Some(3));
        // La primera quita su sesión entre dos canciones: no es otra que empieza.
        c.hold(&two[1..], 1.0);
        let back = [p(2, "edge", true), p(3, "spotify", true), p(4, "edge", true)];
        assert_eq!(c.hold(&back, 1.5), Some(3));
        assert_eq!(c.latest(&back), None);
    }

    #[test]
    fn the_last_to_start_may_come_back_with_another_session() {
        let mut c = Choice::default();
        c.hold(&[p(1, "edge", true)], 0.0);
        c.hold(&[p(1, "edge", true), p(2, "brave", true)], 5.0);
        c.hold(&[p(1, "edge", true)], 6.0);
        let back = [p(1, "edge", true), p(3, "brave", true)];
        c.hold(&back, 6.5);
        assert_eq!(c.latest(&back), Some(3));
    }

    #[test]
    fn a_click_goes_round_in_the_order_they_came() {
        let mut c = Choice::default();
        // En el orden de Windows, que cambia.
        let mut all = vec![p(3, "c", false), p(1, "a", false), p(2, "b", false)];
        let mut shown = Some(1);
        for want in [2, 3, 1, 2] {
            c.next(shown, &all);
            shown = c.hold(&all, 0.0);
            assert_eq!(shown, Some(want));
            all.rotate_left(1);
        }
        c.next(None, &all);
        assert_eq!(c.hold(&all, 0.0), Some(1), "sin ninguno a la vista, el primero");
        assert!(c.let_go() && !c.let_go());
        assert_eq!(c.hold(&all, 0.0), None);
    }

    #[test]
    fn with_one_player_there_is_nothing_to_choose() {
        let mut c = Choice::default();
        let mut two = [p(1, "a", true), p(2, "b", false)];
        two[1].alive = false;
        c.next(Some(1), &two);
        c.next(Some(1), &two[..1]);
        assert_eq!(c.hold(&two, 0.0), None);
    }

    #[test]
    fn pausing_the_chosen_one_does_not_make_it_jump() {
        let mut c = picked();
        let paused = [p(1, "spotify", true), p(2, "edge", false)];
        for now in [1.0, 60.0, 3600.0] {
            assert_eq!(c.hold(&paused, now), Some(2));
        }
        assert_eq!(c.hold(&[p(1, "spotify", true), p(2, "edge", true)], 3700.0), Some(2), "y sigue");
    }

    #[test]
    fn another_that_starts_playing_ends_it() {
        let mut c = picked();
        assert_eq!(
            c.hold(&[p(1, "spotify", false), p(2, "edge", true)], 10.0),
            Some(2),
            "que otro pare, no"
        );
        let both = [p(1, "spotify", true), p(2, "edge", true)];
        assert_eq!(c.hold(&both, 60.0), None);
        assert_eq!(c.hold(&both, 61.0), None, "y no vuelve");
        // También uno nuevo, cuando suena y no antes.
        let mut c = picked();
        let mut three = [p(1, "spotify", true), p(2, "edge", true), p(3, "vlc", false)];
        assert_eq!(c.hold(&three, 10.0), Some(2));
        three[2].playing = true;
        assert_eq!(c.hold(&three, 10.5), None, "nunca había sonado: empieza");
    }

    #[test]
    fn the_other_one_going_to_its_next_song_does_not_end_it() {
        let mut c = picked();
        let both = [p(1, "spotify", true), p(2, "edge", true)];
        // Se para un momento, mucho después de la última mirada.
        assert_eq!(c.hold(&[p(1, "spotify", false), p(2, "edge", true)], 200.0), Some(2));
        assert_eq!(c.hold(&both, 200.4), Some(2));
        // O quita su sesión y vuelve con otra.
        let alone = [p(2, "edge", true)];
        assert_eq!(c.hold(&alone, 400.0), Some(2));
        assert_eq!(c.hold(&[p(3, "spotify", true), p(2, "edge", true)], 401.0), Some(2));
        // Mucho después ya es empezar.
        assert_eq!(c.hold(&alone, 600.0), Some(2));
        assert_eq!(c.hold(&[p(4, "spotify", true), p(2, "edge", true)], 610.0), None);
    }

    #[test]
    fn it_lasts_until_that_player_closes() {
        let mut c = picked();
        let alone = [p(1, "spotify", true)];
        assert_eq!(c.hold(&alone, 10.0), None);
        // Volvió enseguida: solo cambiaba de canción.
        assert_eq!(c.hold(&[p(1, "spotify", true), p(5, "edge", true)], 11.0), Some(5));
        assert_eq!(c.hold(&alone, 20.0), None);
        let again = [p(1, "spotify", true), p(6, "edge", false)];
        assert_eq!(c.hold(&again, 30.0), None, "eso es abrirlo otra vez");
        let mut c = picked();
        let mut broken = [p(1, "spotify", true), p(2, "edge", true)];
        broken[1].alive = false;
        assert_eq!(c.hold(&broken, 1.0), None, "dejó de contestar");
    }

    #[test]
    fn two_windows_of_one_browser_are_two_players() {
        let mut c = Choice::default();
        let mut all = [p(1, "edge", true), p(2, "edge", false), p(3, "spotify", true)];
        c.hold(&all, 0.0);
        c.next(Some(2), &all);
        assert_eq!(c.hold(&all, 1.0), Some(3));
        all[1].playing = true;
        assert_eq!(c.hold(&all, 10.0), None, "empieza la otra ventana, aunque la primera ya sonara");
    }

    #[test]
    fn the_page_knows_who_comes_next() {
        let of = |names: &[&str], shown| Players {
            names: names.iter().map(|s| s.to_string()).collect(),
            apps: names.iter().map(|s| s.to_lowercase()).collect(),
            shown,
        };
        assert_eq!(of(&["Spotify", "Edge"], 1).next(), Some(("spotify", "Spotify")));
        assert_eq!(of(&["Spotify", "Edge"], 0).next(), Some(("edge", "Edge")));
        assert_eq!((of(&["Spotify"], 0).next(), Players::default().next()), (None, None));
    }
}
