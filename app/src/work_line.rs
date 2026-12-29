//! La raya bajo la mascota de una herramienta del usuario que dice por dónde va
//! (`--progress`), en el notch cerrado. Cómo se mueve está en
//! `notchi_core::work_line`.

use crate::state::AppState;
use crate::ui::Ui;
use notchi_core::agent::Who;
use notchi_core::geom::{palette, Color, Rect};
use notchi_core::visit::{Moment, Visit};
use notchi_core::work_line::{Want, LINE_H, LINE_W};

/// Entre la raya y el borde de abajo del notch: justo bajo la más alta.
const UNDER: f32 = 0.8;

pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let want = wanted(st);
    let (lines, moving) = st.work_lines.step(&want, ui.now, ui.input.calm);
    for l in lines {
        let x = body.center().x + l.x - LINE_W / 2.0;
        let r = Rect::new(x, body.bottom() - UNDER - LINE_H, LINE_W, LINE_H);
        ui.c.fill_rrect(r, LINE_H / 2.0, palette::TRACK.mul_alpha(l.alpha));
        if l.share > 0.0 {
            let done = Rect::new(r.x, r.y, (r.w * l.share).max(r.h), r.h);
            ui.c.fill_rrect(done, LINE_H / 2.0, Color::white(0.85 * l.alpha));
        }
    }
    if moving {
        ui.request_anim();
    }
}

/// Las de las mascotas que se ven trabajando.
fn wanted(st: &AppState) -> Vec<Want> {
    let now = crate::clock::mono();
    let one = |session: u64, x: f32, v: &Visit| {
        // Contenta o preocupada, ya no trabaja en ello.
        let works = matches!(v.moment, Moment::Work(_));
        let percent = st.agents.progress(session, now).0.filter(|_| works)?;
        Some(Want {
            session,
            x,
            seen: 1.0 - v.pose(now, (0.0, 0.0)).hidden,
            percent,
        })
    };
    if let Some(v) = st.visits.showing() {
        let leading = st.agents.leading(now, st.followed_first());
        // Si ya se sigue a otro, la que se ve no es la suya.
        let its = leading.filter(|(session, who, _)| st.guise(*session, Who::of(who)) == v.who);
        return its.and_then(|(session, ..)| one(session, 0.0, &v)).into_iter().collect();
    }
    st.crowd.seats(now).filter_map(|(session, x, v)| one(session, x, &v)).collect()
}
