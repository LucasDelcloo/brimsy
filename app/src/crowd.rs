//! Dibuja las mascotas de los ayudantes de IA que trabajan a la vez, en fila
//! sobre el notch cerrado.

use crate::clock;
use crate::gfx::{TextStyle, Weight};
use crate::mascot::draw_look;
use crate::state::AppState;
use crate::ui::Ui;
use notchi_core::crowd::MORE_W;
use notchi_core::geom::{Color, Rect};
use notchi_core::visit::STAY_FPS;

pub fn draw(ui: &mut Ui, st: &AppState, body: Rect) {
    let now = clock::mono();
    let mut calm = !st.crowd.sliding(now);
    for (_, x, visit) in st.crowd.seats(now) {
        let pose = visit.pose(now, (0.0, 0.0));
        calm &= visit.stays() && !visit.changing(now) && pose.hidden == 0.0;
        let look = st.settings.guise_look(visit.who);
        draw_look(ui, body.offset(x, 0.0), pose, look.kind, look.tint);
    }
    if st.crowd.more() > 0 {
        let at = more_rect(st, body);
        let style = TextStyle::new(12.0).weight(Weight::Semibold).color(Color::white(0.6)).center();
        ui.c.text(&format!("+{}", st.crowd.more()), at, &style);
    }
    if calm {
        ui.request_live_fps(STAY_FPS);
    } else {
        ui.request_live();
    }
}

/// El sitio del "+N": desde el centro de la fila, no desde el borde derecho
/// del cuerpo. En el notch cerrado con canción el cuerpo que llega está movido
/// a la derecha, y el borde derecho quedaría fuera del notch. Sin canción el
/// cuerpo es el del notch y es el mismo sitio de siempre.
fn more_rect(st: &AppState, body: Rect) -> Rect {
    Rect::new(body.center().x + st.crowd.width() / 2.0 - MORE_W - 10.0, body.y, MORE_W, body.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::agent::Act;

    #[test]
    fn the_more_count_stays_inside_the_notch() {
        let now = clock::mono();
        let mut st = AppState::new(Default::default(), Default::default());
        let doing: Vec<notchi_core::crowd::Doing> = (0..5).map(|i| (i as u64, None, Act::Think)).collect();
        st.crowd.follow(&doing, true, false, now);
        assert_eq!(st.crowd.more(), 2);
        // En el notch cerrado con canción el cuerpo llega movido a la derecha.
        let notch = Rect::new(100.0, 0.0, 400.0, 30.0);
        let row_w = st.crowd.width();
        let body = notch.offset(notch.w / 2.0 - row_w / 2.0 - 5.0, 0.0);
        let at = more_rect(&st, body);
        assert!(at.right() <= notch.right(), "{at:?} fuera de {notch:?}");
        // Sin canción el cuerpo mide lo que la fila: el mismo sitio que antes.
        let rest = Rect::new(100.0, 0.0, row_w, 30.0);
        let at_rest = more_rect(&st, rest);
        assert_eq!(at_rest.right(), rest.right() - 10.0);
    }
}
