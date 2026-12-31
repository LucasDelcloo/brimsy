//! Desplazar una lista de filas con la rueda o con dos dedos: avanza lo que
//! se mueve el dedo, se desliza hasta allí y al parar queda en una fila
//! entera. Un panel táctil manda muchas muescas pequeñas: contar una fila por
//! cada una hacía volar la lista.

/// Lo rápido que se llega (1/s), y cuánto sin rueda antes de cuadrar la fila (s).
const FOLLOW: f32 = 16.0;
const SETTLE_S: f64 = 0.14;

#[derive(Clone, Copy, Debug, Default)]
pub struct RowScroll {
    at: f32,
    to: f32,
    wheel_t: f64,
    last_t: f64,
}

impl RowScroll {
    /// Cuánto está desplazada (dp).
    pub fn at(&self) -> f32 {
        self.at
    }

    /// `wheel` muescas (positivo: hacia arriba), una fila por muesca entera.
    pub fn wheel(&mut self, wheel: f32, row: f32, max: f32, now: f64) {
        self.to = (self.to - wheel * row).clamp(0.0, max);
        self.wheel_t = now;
    }

    /// Lo mismo en una tira con paradas. Las muescas enteras de un ratón van
    /// derechas a la suya: pasarse y volver se ve como un tirón.
    pub fn wheel_to_stops(&mut self, wheel: f32, row: f32, max: f32, now: f64, settle: impl Fn(f32) -> f32) {
        self.wheel(wheel, row, max, now);
        if wheel.fract() == 0.0 {
            self.to = settle(self.to).clamp(0.0, max);
        }
    }

    /// Lo justo para quedar entre `least` y `most`.
    pub fn reveal(&mut self, least: f32, most: f32) {
        self.to = self.to.clamp(least, most);
    }

    /// Arrastrando la barra: ahí mismo, y sin cuadrar la fila hasta soltarla.
    pub fn hold(&mut self, y: f32, max: f32, now: f64) {
        self.to = y.clamp(0.0, max);
        self.at = self.to;
        self.wheel_t = now;
    }

    pub fn back_up(&mut self) {
        self.to = 0.0;
    }

    /// Avanza. Al parar la rueda va a donde diga `settle`, el borde de una
    /// fila. Devuelve si sigue moviéndose.
    pub fn step(&mut self, max: f32, now: f64, calm: bool, settle: impl Fn(f32) -> f32) -> bool {
        let dt = (now - self.last_t).clamp(0.0, 0.05) as f32;
        self.last_t = now;
        let waiting = now - self.wheel_t < SETTLE_S;
        if !waiting {
            self.to = settle(self.to);
        }
        self.to = self.to.clamp(0.0, max);
        self.at = self.at.min(max);
        self.at += (self.to - self.at) * if calm { 1.0 } else { 1.0 - (-dt * FOLLOW).exp() };
        if (self.to - self.at).abs() < 0.05 {
            self.at = self.to;
        }
        // Mientras falte cuadrar la fila hacen falta más frames.
        self.at != self.to || (waiting && settle(self.to) != self.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 22.0;

    fn whole(y: f32) -> f32 {
        (y / ROW).round() * ROW
    }

    fn rest(s: &mut RowScroll, max: f32, t: &mut f64) {
        for _ in 0..240 {
            *t += 1.0 / 60.0;
            if !s.step(max, *t, false, whole) {
                return;
            }
        }
        panic!("no se para");
    }

    #[test]
    fn a_notch_is_one_row_however_it_arrives() {
        for parts in [1, 10, 40] {
            let (mut s, mut t) = (RowScroll::default(), 5.0);
            for _ in 0..parts {
                t += 0.008;
                s.wheel(-1.0 / parts as f32, ROW, 200.0, t);
                s.step(200.0, t, false, whole);
            }
            rest(&mut s, 200.0, &mut t);
            assert_eq!(s.at(), ROW, "en {parts} partes");
        }
    }

    #[test]
    fn a_mouse_notch_goes_straight_to_its_stop() {
        // Las paradas del Estante, con un trozo de tarjeta a cada lado.
        let stop = |x: f32| ((x / ROW + 0.25).round() - 0.25) * ROW;
        let (mut s, mut t) = (RowScroll::default(), 5.0);
        s.wheel_to_stops(-1.0, ROW, 200.0, t, stop);
        let mut last = 0.0;
        for _ in 0..60 {
            t += 1.0 / 60.0;
            s.step(200.0, t, false, stop);
            assert!(s.at() >= last && s.at() <= 0.75 * ROW + 0.01, "{} tras {last}", s.at());
            last = s.at();
        }
        assert_eq!(s.at(), 0.75 * ROW);
        // Los dedos se siguen: poco movimiento, poco desplazamiento.
        s.wheel_to_stops(-0.2, ROW, 200.0, t, stop);
        t += 1.0 / 60.0;
        s.step(200.0, t, false, stop);
        assert!(s.at() > last && s.at() < 0.95 * ROW);
    }

    #[test]
    fn it_glides_and_ends_on_a_whole_row() {
        let (mut s, mut t) = (RowScroll::default(), 5.0);
        s.wheel(-2.4, ROW, 200.0, t);
        let mut last = 0.0;
        for _ in 0..6 {
            t += 1.0 / 60.0;
            assert!(s.step(200.0, t, false, whole));
            assert!(s.at() > last && s.at() < 2.4 * ROW);
            last = s.at();
        }
        rest(&mut s, 200.0, &mut t);
        assert_eq!(s.at(), 2.0 * ROW);
    }

    #[test]
    fn it_stays_inside_also_when_the_list_shrinks() {
        let (mut s, mut t) = (RowScroll::default(), 5.0);
        s.wheel(3.0, ROW, 200.0, t);
        rest(&mut s, 200.0, &mut t);
        assert_eq!(s.at(), 0.0);
        s.wheel(-50.0, ROW, 7.0 * ROW, t);
        rest(&mut s, 7.0 * ROW, &mut t);
        assert_eq!(s.at(), 7.0 * ROW);
        rest(&mut s, 2.0 * ROW, &mut t);
        assert_eq!(s.at(), 2.0 * ROW);
    }

    #[test]
    fn dragging_the_bar_is_followed_and_ends_on_a_whole_row() {
        let (mut s, mut t) = (RowScroll::default(), 5.0);
        s.hold(50.0, 200.0, t);
        assert!(s.step(200.0, t, false, whole), "aún falta cuadrar la fila");
        assert_eq!(s.at(), 50.0);
        rest(&mut s, 200.0, &mut t);
        assert_eq!(s.at(), 2.0 * ROW);
        s.hold(900.0, 200.0, t);
        assert_eq!(s.at(), 200.0);
    }

    #[test]
    fn without_animations_it_does_not_glide() {
        let mut s = RowScroll::default();
        s.wheel(-1.0, ROW, 200.0, 5.0);
        assert!(!s.step(200.0, 5.0, true, whole));
        assert_eq!(s.at(), ROW);
    }
}
