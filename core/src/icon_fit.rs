//! El icono de un programa, listo para dibujarse: sin borde vacío, con la
//! figura a buen tamaño y reducido una sola vez, a los píxeles justos en los
//! que se va a ver. Píxeles de 4 bytes con el alfa premultiplicado al final.

/// Una imagen cuadrada: su lado y sus píxeles.
pub type Square = (u32, Vec<u8>);

/// Un alfa que ya se ve.
const SEEN: u8 = 10;
/// Cuánto puede variar un fondo para seguir siendo liso (el de un JPEG).
const FLAT: u8 = 6;
/// Lo que mide el redondel, sobre lo que ocupa la figura.
const AIR: f32 = 1.12;
/// Con menos píxeles no hay de dónde acercar nada.
const ENOUGH: u32 = 48;

/// Lo que ocupa lo que cumple `is`, `(x, y, ancho, alto)`.
fn bounds(w: u32, h: u32, is: impl Fn(u32, u32) -> bool) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if is(x, y) {
                (x0, y0) = (x0.min(x), y0.min(y));
                (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    (x1 > x0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

fn at(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    px.get(i..i + 4).map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
}

/// Sin el borde transparente, y cuadrada. `None` si no hay nada que ver.
pub fn trimmed(px: &[u8], w: u32, h: u32) -> Option<Square> {
    if (px.len() as u64) < w as u64 * h as u64 * 4 {
        return None;
    }
    let (x0, y0, cw, ch) = bounds(w, h, |x, y| at(px, w, x, y)[3] > SEEN)?;
    let side = cw.max(ch);
    let (ox, oy) = ((side - cw) / 2, (side - ch) / 2);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..ch {
        let from = (((y0 + y) * w + x0) * 4) as usize;
        let to = (((oy + y) * side + ox) * 4) as usize;
        let n = (cw * 4) as usize;
        out[to..to + n].copy_from_slice(&px[from..from + n]);
    }
    Some((side, out))
}

/// Un dibujo pequeño en medio de un cuadro o un redondel lisos (los de muchas
/// apps de la Tienda y webs instaladas), como un redondel con el dibujo
/// grande: a este tamaño el margen se lo come. Lo que no es así vuelve igual.
pub fn close_up((side, px): Square) -> Square {
    round_plate(side, &px).unwrap_or((side, px))
}

fn round_plate(side: u32, px: &[u8]) -> Option<Square> {
    if side < ENOUGH {
        return None;
    }
    let (mid, near) = (side / 2, side / 16);
    let ground = at(px, side, mid, near);
    let flat = |p: [u8; 4]| p.iter().zip(ground).all(|(a, b)| a.abs_diff(b) <= FLAT);
    let edges = [(near, mid), (side - 1 - near, mid), (mid, side - 1 - near)];
    if ground[3] != 255 || !edges.iter().all(|&(x, y)| flat(at(px, side, x, y))) {
        return None;
    }
    let half = side as f32 / 2.0;
    let from = |x: u32, y: u32, (cx, cy): (f32, f32)| (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
    // El fondo llena al menos su redondel: si no, es la forma del dibujo.
    let holes = |x: u32, y: u32| from(x, y, (half, half)) < half * 0.94 && at(px, side, x, y)[3] < 250;
    if bounds(side, side, holes).is_some() {
        return None;
    }
    // El borde suavizado del fondo no es parte de la figura.
    let ink = |x: u32, y: u32| {
        let p = at(px, side, x, y);
        p[3] >= 250 && !flat(p) && from(x, y, (half, half)) < half * 0.96
    };
    let (x0, y0, w, h) = bounds(side, side, ink)?;
    let c = (x0 as f32 + w as f32 / 2.0, y0 as f32 + h as f32 / 2.0);
    let reach = (0..side * side)
        .map(|i| (i % side, i / side))
        .filter(|&(x, y)| ink(x, y))
        .fold(0.0f32, |far, (x, y)| far.max(from(x, y, c)));
    let to = (reach * 2.0 * AIR).ceil();
    // Una mota no es un dibujo: de cerca sería una mancha, o nada.
    if to >= side as f32 || to < side as f32 / 10.0 {
        return None;
    }
    let (n, r) = (to as u32, to / 2.0);
    let (ox, oy) = ((c.0 - r).round() as i32, (c.1 - r).round() as i32);
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (sx, sy) = (ox + x as i32, oy + y as i32);
            let inside = (0..side as i32).contains(&sx) && (0..side as i32).contains(&sy);
            let p = if inside { at(px, side, sx as u32, sy as u32) } else { ground };
            let p = if p[3] == 255 { p } else { ground };
            let cover = (r - from(x, y, (r, r)) + 0.5).clamp(0.0, 1.0);
            out.extend(p.map(|v| (f32::from(v) * cover).round() as u8));
        }
    }
    Some((n, out))
}

/// Reducida a `to` píxeles de lado: cada uno es la media de los que tapa, así
/// no salen dientes. Una más pequeña vuelve igual.
pub fn shrunk((side, px): Square, to: u32) -> Square {
    if to == 0 || side <= to {
        return (side, px);
    }
    let (n, m) = (side as usize, to as usize);
    let step = side as f32 / to as f32;
    // Primero a lo ancho y luego a lo alto.
    let wide = halfway(&px, n, n, m, step, |line, i| (line * n + i) * 4);
    let tall = halfway(&wide, m, n, m, step, |line, i| (i * m + line) * 4);
    // Salió por columnas: se le da la vuelta.
    let mut out = vec![0u8; m * m * 4];
    for x in 0..m {
        for y in 0..m {
            for c in 0..4 {
                out[(y * m + x) * 4 + c] = tall[(x * m + y) * 4 + c].round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (to, out)
}

/// `lines` líneas de `n` píxeles, cada una reducida a `m`.
fn halfway<T: Copy + Into<f32>>(px: &[T], lines: usize, n: usize, m: usize, step: f32, place: impl Fn(usize, usize) -> usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(lines * m * 4);
    for line in 0..lines {
        for i in 0..m {
            let (a, b) = (i as f32 * step, ((i + 1) as f32 * step).min(n as f32));
            let mut sum = [0.0f32; 4];
            for k in a as usize..(b.ceil() as usize).min(n) {
                let part = b.min(k as f32 + 1.0) - a.max(k as f32);
                let p = place(line, k);
                for (s, v) in sum.iter_mut().zip(&px[p..p + 4]) {
                    *s += (*v).into() * part;
                }
            }
            out.extend(sum.map(|s| s / (b - a)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speck_on_a_plate_or_too_few_pixels_do_no_harm() {
        let mut px: Vec<u8> = [30, 30, 30, 255].repeat(100 * 100);
        px[(50 * 100 + 50) * 4] = 255;
        assert!(close_up((100, px.clone())) == (100, px));
        assert!(trimmed(&[255; 40], 100, 100).is_none());
    }

    const WHITE: [u8; 4] = [255; 4];
    const GREEN: [u8; 4] = [60, 200, 30, 255];

    /// Un cuadro de `side` con otro de `w`×`h` dentro.
    fn picture(side: u32, ground: [u8; 4], (x0, y0, w, h): (u32, u32, u32, u32), ink: [u8; 4]) -> Vec<u8> {
        (0..side * side)
            .flat_map(|i| {
                let (x, y) = (i % side, i / side);
                let inside = (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y);
                if inside {
                    ink
                } else {
                    ground
                }
            })
            .collect()
    }

    #[test]
    fn the_empty_edge_goes_and_it_stays_square() {
        let px = picture(6, [0; 4], (3, 2, 2, 1), GREEN);
        let (side, out) = trimmed(&px, 6, 6).unwrap();
        assert_eq!((side, out.len()), (2, 16));
        assert_eq!(out.chunks(4).filter(|p| *p == GREEN).count(), 2);
        assert!(trimmed(&[0; 16], 2, 2).is_none());
    }

    #[test]
    fn a_small_figure_on_a_plain_square_becomes_a_round_icon() {
        let px = picture(100, WHITE, (30, 34, 40, 32), GREEN);
        let (side, out) = close_up((100, px));
        // La esquina de la figura cabe en el redondel, y las del cuadro se van.
        assert!((55..60).contains(&side), "{side}");
        assert_eq!(at(&out, side, 0, 0), [0; 4]);
        assert_eq!(at(&out, side, side / 2, 1), WHITE);
        let (x, y, w, h) = bounds(side, side, |x, y| at(&out, side, x, y) == GREEN).unwrap();
        assert_eq!((w, h), (40, 32));
        assert!((x * 2 + w).abs_diff(side) <= 1 && (y * 2 + h).abs_diff(side) <= 1);
    }

    #[test]
    fn a_plain_round_one_comes_closer_too() {
        let mut px = picture(100, WHITE, (35, 35, 30, 30), GREEN);
        for i in 0..100 * 100 {
            let (x, y) = ((i % 100) as f32 - 49.5, (i / 100) as f32 - 49.5);
            if x.hypot(y) > 50.0 {
                px[i * 4..i * 4 + 4].fill(0);
            }
        }
        assert!((45..52).contains(&close_up((100, px)).0));
    }

    #[test]
    fn other_icons_stay_as_they_are() {
        // Una casa: un liso que no llena su redondel.
        let mut house = picture(60, GREEN, (25, 25, 10, 10), WHITE);
        for i in 0..60 * 60 {
            if i % 60 + i / 60 < 30 {
                house[i * 4..i * 4 + 4].fill(0);
            }
        }
        for px in [
            house,
            // Sin fondo, y uno que llega al borde.
            picture(60, [0; 4], (24, 24, 12, 12), GREEN),
            picture(60, WHITE, (0, 24, 12, 12), GREEN),
            // Liso del todo, y con la figura ya grande.
            picture(60, WHITE, (0, 0, 0, 0), GREEN),
            picture(60, WHITE, (5, 5, 50, 50), GREEN),
        ] {
            assert!(close_up((60, px.clone())) == (60, px));
        }
        let small = picture(20, WHITE, (8, 8, 4, 4), GREEN);
        assert!(close_up((20, small.clone())) == (20, small));
    }

    #[test]
    fn a_smaller_one_is_the_mean_of_what_it_covers() {
        // La mitad izquierda verde: de 6 a 2 queda igual de partida.
        let px = picture(6, WHITE, (0, 0, 3, 6), GREEN);
        assert_eq!(shrunk((6, px.clone()), 2).1, [GREEN, WHITE, GREEN, WHITE].concat());
        // Rayas de un píxel: un gris parejo, no unas sí y otras no.
        let stripes: Vec<u8> = (0..64u32).flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }; 4]).collect();
        assert!(shrunk((8, stripes), 4).1.iter().all(|v| *v == 100));
        // Con un paso que no es entero, un liso sigue liso.
        assert!(shrunk((7, vec![90; 7 * 7 * 4]), 3).1.iter().all(|v| *v == 90));
        assert_eq!(shrunk((6, px.clone()), 9), (6, px), "nunca se amplía");
    }
}
