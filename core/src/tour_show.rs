//! Cómo se enseña cada gesto de la visita guiada: dónde van los dedos, el
//! puntero y las teclas en cada momento, y el confeti del final. Funciones
//! puras del tiempo (segundos desde que empezó): el mismo reloj mueve lo que se
//! ve sobre la página y lo que se ve junto a la mascota.

use crate::geom::lerp;
use std::f32::consts::{PI, TAU};

/// Lo que dura cada vuelta: el gesto y un respiro, para poder imitarlo.
pub const SWIPE_S: f64 = 2.3;
pub const CLICK_S: f64 = 2.7;
pub const VISIT_S: f64 = 4.0;
pub const HOLD_S: f64 = 3.0;
/// Las teclas del recorte, y el trozo que se elige después.
pub const SNIP_S: f64 = 4.6;
/// Lo que dura el confeti.
pub const PARTY_S: f64 = 2.4;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Arranca y frena con ganas, como una mano.
fn hand(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        8.0 * t.powi(4)
    } else {
        1.0 - 8.0 * (1.0 - t).powi(4)
    }
}

/// Por dónde va la vuelta de `secs`.
fn turn(t: f64, secs: f64) -> f32 {
    t.max(0.0).rem_euclid(secs) as f32
}

/// Entre `from` y `from + secs`, de 0 a 1.
fn part(t: f32, from: f32, secs: f32) -> f32 {
    smooth((t - from) / secs)
}

/// Dos dedos que deslizan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swipe {
    /// Del principio (0) al final (1) del camino.
    pub at: f32,
    /// Lo que se ven.
    pub alpha: f32,
    /// Lo apoyados que están: al llegar y al irse, en el aire.
    pub down: f32,
    /// Lo que se deja llevar la página, y vuelve.
    pub pull: f32,
}

pub fn swipe(t: f64) -> Swipe {
    let t = turn(t, SWIPE_S);
    let at = hand((t - 0.4) / 0.75);
    Swipe {
        at,
        alpha: part(t, 0.05, 0.22) * (1.0 - part(t, 1.2, 0.25)),
        down: part(t, 0.15, 0.2) * (1.0 - part(t, 1.15, 0.2)),
        pull: at * (1.0 - part(t, 1.2, 0.45)),
    }
}

/// El puntero que va a un sitio y pulsa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    /// Del principio (0) a lo que se pulsa (1).
    pub at: f32,
    pub alpha: f32,
    pub down: f32,
    /// La onda del clic, de 0 a 1.
    pub wave: Option<f32>,
}

fn press(t: f32, when: f32) -> (f32, Option<f32>) {
    let down = part(t, when, 0.09) * (1.0 - part(t, when + 0.14, 0.14));
    let w = (t - when - 0.06) / 0.6;
    (down, (0.0..1.0).contains(&w).then_some(w))
}

pub fn click(t: f64) -> Click {
    let t = turn(t, CLICK_S);
    let (down, wave) = press(t, 1.15);
    Click {
        at: hand((t - 0.2) / 0.8),
        alpha: part(t, 0.05, 0.2) * (1.0 - part(t, 1.95, 0.3)),
        down,
        wave,
    }
}

/// El puntero que señala los puntos, los ve abrirse y pulsa un icono.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    /// Hasta los puntos, y de ellos al icono.
    pub to_dots: f32,
    pub to_icon: f32,
    /// Los puntos están abiertos en iconos.
    pub open: bool,
    pub alpha: f32,
    pub down: f32,
    pub wave: Option<f32>,
}

pub fn visit(t: f64) -> Visit {
    let t = turn(t, VISIT_S);
    let (down, wave) = press(t, 2.25);
    Visit {
        to_dots: hand((t - 0.2) / 0.75),
        to_icon: hand((t - 1.45) / 0.65),
        open: (0.85..3.35).contains(&t),
        alpha: part(t, 0.05, 0.2) * (1.0 - part(t, 3.0, 0.3)),
        down,
        wave,
    }
}

/// Una tecla que se mantiene: lo hundida que está, y lo apartado que está el
/// notch mientras.
pub fn hold(t: f64) -> (f32, f32) {
    let t = turn(t, HOLD_S);
    let down = part(t, 0.35, 0.13) * (1.0 - part(t, 1.85, 0.14));
    let away = hand((t - 0.5) / 0.5) * (1.0 - hand((t - 2.0) / 0.5));
    (down, away)
}

/// Lo hundida que está la tecla `i` de varias que se pulsan a la vez: una tras
/// otra, y se sueltan juntas.
pub fn chord(t: f64, i: usize) -> f32 {
    let t = turn(t, SNIP_S);
    part(t, 0.35 + 0.24 * i as f32, 0.13) * (1.0 - part(t, 1.6, 0.16))
}

/// El trozo de pantalla que se elige, ya con las teclas sueltas: cuánto se ha
/// arrastrado y cuánto se ve.
pub fn marquee(t: f64) -> (f32, f32) {
    let t = turn(t, SNIP_S);
    let alpha = part(t, 1.85, 0.15) * (1.0 - part(t, 3.4, 0.3));
    (hand((t - 2.05) / 0.95), alpha)
}

/// El aro que llama la atención sobre lo que hay que pulsar: cuánto ha crecido
/// (0 a 1) y cuánto se ve.
pub fn beat(t: f64) -> (f32, f32) {
    let t = turn(t, 1.7) / 1.1;
    let k = 1.0 - (1.0 - t.min(1.0)).powi(3);
    (k, (1.0 - t).max(0.0))
}

/// Un papelito.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    /// Desde donde salen (dp).
    pub x: f32,
    pub y: f32,
    /// Vueltas dadas, y lo de canto que se ve (0 a 1).
    pub turn: f32,
    pub flat: f32,
    pub alpha: f32,
    /// Para elegir su color.
    pub kind: usize,
}

/// Una cifra entre 0 y 1 que siempre es la misma para `i` y `k`.
fn dice(i: usize, k: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}

/// El papelito `i` a los `t` segundos: sale disparado hacia arriba, abriéndose
/// `spread` dp a cada lado, y cae despacio.
pub fn paper(i: usize, t: f64, spread: f32) -> Option<Paper> {
    let late = 0.12 * dice(i, 1);
    let t = t as f32 - late;
    let life = PARTY_S as f32 - late;
    if !(0.0..life).contains(&t) {
        return None;
    }
    // El aire lo frena: la velocidad se agota pronto y luego solo cae.
    let drag = 1.0 - (-3.2 * t).exp();
    let side = 2.0 * dice(i, 2) - 1.0;
    let sway = 5.0 * (t * (2.0 + 2.0 * dice(i, 3)) + TAU * dice(i, 4)).sin();
    Some(Paper {
        x: spread * side * drag + sway * drag,
        y: -(40.0 + 90.0 * dice(i, 5)) * drag + 34.0 * t * t,
        turn: dice(i, 6) + t * (0.6 + dice(i, 7)) * side.signum(),
        flat: ((t * (5.0 + 4.0 * dice(i, 8)) + PI * dice(i, 9)).cos()).abs().max(0.15),
        alpha: smooth(t / 0.08) * (1.0 - smooth((t / life - 0.7) / 0.3)),
        kind: (dice(i, 10) * 1000.0) as usize,
    })
}

/// Algo que se repite cada `every` segundos desde `from`: cuándo empezó la
/// vuelta de ahora.
pub fn again(from: f64, every: f64, now: f64) -> f64 {
    from + ((now - from) / every).floor().max(0.0) * every
}

/// De `a` a `b`, en un arco que sube `lift` a medio camino.
pub fn arc(a: (f32, f32), b: (f32, f32), k: f32, lift: f32) -> (f32, f32) {
    (lerp(a.0, b.0, k), lerp(a.1, b.1, k) - lift * (PI * k).sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(secs: f64) -> impl Iterator<Item = f64> {
        (0..=(secs * 120.0) as usize).map(|i| i as f64 / 120.0)
    }

    /// Lo más que puede saltar algo de un frame a otro (120 Hz).
    fn glides(what: &str, secs: f64, seen: impl Fn(f64) -> f32, v: impl Fn(f64) -> f32) {
        let mut was = None;
        for t in steps(2.0 * secs) {
            // Escondido puede volver al principio.
            if seen(t) < 0.02 {
                was = None;
                continue;
            }
            let now = v(t);
            if let Some(w) = was.replace(now) {
                assert!((now - w).abs() < 0.12, "{what} salta en {t:.2}: {w} a {now}");
            }
        }
    }

    #[test]
    fn everything_glides_and_comes_back_unseen() {
        glides("dedos", SWIPE_S, |t| swipe(t).alpha, |t| swipe(t).at);
        glides("dedos, lo que se ven", SWIPE_S, |_| 1.0, |t| swipe(t).alpha);
        glides("página", SWIPE_S, |_| 1.0, |t| swipe(t).pull);
        glides("puntero", CLICK_S, |t| click(t).alpha, |t| click(t).at);
        glides("puntero, lo que se ve", CLICK_S, |_| 1.0, |t| click(t).alpha);
        glides("a los puntos", VISIT_S, |t| visit(t).alpha, |t| visit(t).to_dots);
        glides("al icono", VISIT_S, |t| visit(t).alpha, |t| visit(t).to_icon);
        glides("tecla", HOLD_S, |_| 1.0, |t| hold(t).0);
        glides("notch", HOLD_S, |_| 1.0, |t| hold(t).1);
        for i in 0..3 {
            glides("teclas", SNIP_S, |_| 1.0, |t| chord(t, i));
        }
        glides("trozo", SNIP_S, |t| marquee(t).1, |t| marquee(t).0);
    }

    #[test]
    fn a_press_lands_where_it_points() {
        for t in steps(CLICK_S) {
            let c = click(t);
            assert!(c.down < 0.01 || c.at > 0.99, "pulsa por el camino en {t}");
        }
        for t in steps(VISIT_S) {
            let v = visit(t);
            assert!(v.down < 0.01 || (v.to_icon > 0.99 && v.open), "pulsa sin icono en {t}");
            assert!(v.to_icon < 0.01 || v.to_dots > 0.99, "va al icono antes de llegar en {t}");
        }
        for t in steps(SWIPE_S) {
            let s = swipe(t);
            assert!(!(0.02..0.98).contains(&s.at) || s.down > 0.5, "desliza en el aire en {t}");
        }
    }

    #[test]
    fn keys_go_down_in_order_and_up_together() {
        let first = |i| steps(SNIP_S).find(|t| chord(*t, i) > 0.5).unwrap();
        assert!(first(0) < first(1) && first(1) < first(2));
        assert!(steps(SNIP_S).any(|t| (0..3).all(|i| chord(t, i) > 0.99)));
        assert!((0..3).all(|i| chord(2.4, i) == 0.0));
        // Primero las teclas, y luego se arrastra.
        assert!(steps(SNIP_S).all(|t| marquee(t).1 == 0.0 || chord(t, 2) < 0.01));
    }

    #[test]
    fn the_paper_flies_up_and_is_gone_in_time() {
        for i in 0..60 {
            assert!(paper(i, PARTY_S, 200.0).is_none());
            let high = steps(PARTY_S).filter_map(|t| paper(i, t, 200.0)).map(|p| p.y).fold(0.0, f32::min);
            assert!(high < -15.0, "el {i} apenas sube: {high}");
            assert!(steps(PARTY_S).filter_map(|t| paper(i, t, 200.0)).all(|p| p.x.abs() < 212.0));
        }
        let left = (0..60).filter(|i| paper(*i, 1.0, 200.0).is_some_and(|p| p.x < 0.0)).count();
        assert!((18..42).contains(&left), "repartidos: {left} a la izquierda");
    }

    #[test]
    fn a_round_starts_again_on_its_own_beat() {
        assert_eq!(again(10.0, 4.0, 10.0), 10.0);
        assert_eq!(again(10.0, 4.0, 13.9), 10.0);
        assert_eq!(again(10.0, 4.0, 18.5), 18.0);
        assert_eq!(again(10.0, 4.0, 9.0), 10.0, "aún no ha empezado");
        assert_eq!(arc((0.0, 0.0), (10.0, 0.0), 0.5, 4.0), (5.0, -4.0));
    }
}
