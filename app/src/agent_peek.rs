//! El aviso de un ayudante de IA cuando lo da su mascota: ella, su nombre y lo
//! que pasó; debajo, qué ayudante es y en qué carpeta.

use crate::activities::system_peek_text;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::{AppState, PeekKind};
use crate::ui::Ui;
use notchi_core::acting::Play;
use notchi_core::agent::{Notice, NoticeKind};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::Pose;
use notchi_core::seats::Guise;
use notchi_core::settings::{MascotLook, Settings};

/// La que da el aviso: la suya, o la de todo si tiene nombre. `None`, el
/// aviso de siempre.
fn teller(s: &Settings, n: &Notice, slot: usize) -> Option<MascotLook> {
    if !s.mascot || matches!(n.kind, NoticeKind::NotFound | NoticeKind::Unreadable) {
        return None;
    }
    let look = s.guise_look(Some(Guise { who: n.from, slot }));
    let own = s.own_mascot(n.from).is_some();
    (own || !look.name.trim().is_empty()).then_some(look)
}

/// Lo que dice: con nombre, es ella quien acabó, y debajo se dice de quién es.
fn told(n: &Notice, name: &str) -> (String, String) {
    let name = name.trim();
    if name.is_empty() {
        return system_peek_text(&PeekKind::Agent(n.clone()));
    }
    let folder = match n.folder.as_str() {
        "" => n.who.clone(),
        f => format!("{} · {f}", n.who),
    };
    system_peek_text(&PeekKind::Agent(Notice {
        who: name.to_string(),
        folder,
        kind: n.kind,
        from: n.from,
        window: n.window,
        session: n.session,
        detail: n.detail.clone(),
    }))
}

/// Dibuja el aviso sobre el cuerpo de 310×60. `false` si no hay mascota que
/// lo dé.
pub fn draw(ui: &mut Ui, st: &AppState, body: Rect, n: &Notice) -> bool {
    let Some(look) = teller(&st.settings, n, st.slot_of(n.session, n.from)) else {
        return false;
    };
    let awake = Pose::awake();
    // Sin su escena da el aviso igual, quieta.
    let mut act = |p: Play| {
        if p.comes(&st.settings) {
            crate::acting::pose(ui, st, p)
        } else {
            awake
        }
    };
    let (pose, icon, color) = match n.kind {
        NoticeKind::Done(_) => (act(Play::Cheer), Icon::CheckCircle, palette::GREEN),
        NoticeKind::Wait => (act(Play::Nudge), Icon::Bell, palette::ORANGE),
        NoticeKind::Full(_) => (Pose { brow: 0.6, ..awake }, Icon::Info, palette::ORANGE),
        _ => (act(Play::Oops), Icon::Info, palette::RED),
    };
    let cy = body.y + 30.0;
    // El signo de interrogación, entre ella y el texto.
    let x = if n.kind == NoticeKind::Wait { 36.0 } else { 42.0 };
    let face = Rect::from_center(Point::new(body.x + x, cy), 60.0, 30.0);
    crate::mascot::draw_look(ui, face, pose, look.kind, look.tint);
    ui.c.icon(icon, Rect::from_center(Point::new(body.right() - 26.0, cy), 18.0, 18.0), color);
    let (title, sub) = told(n, &look.name);
    let line = |y: f32, h: f32| Rect::new(body.x + 80.0, body.y + y, body.w - 80.0 - 44.0, h);
    let st = TextStyle::new(13.0).weight(Weight::Semibold).color(Color::white(0.96));
    ui.c.text(&title, line(14.0, 18.0), &st);
    ui.c.text(&sub, line(32.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::agent::{Filling, Who};
    use notchi_core::agent_hooks::Helper;
    use notchi_core::settings::MascotKind;

    fn notice(folder: &str, kind: NoticeKind) -> Notice {
        Notice {
            who: "Claude".into(),
            folder: folder.into(),
            kind,
            from: Who::Built(Helper::Claude),
            window: 0,
            session: 0,
            detail: String::new(),
        }
    }

    #[test]
    fn a_named_mascot_tells_it_and_says_whose_it_is() {
        let (title, sub) = told(&notice("notes", NoticeKind::Done(Some(65))), " Clem ");
        assert!(title.starts_with("Clem "), "{title}");
        assert_eq!(sub, "Claude · notes · 1 min");
        assert_eq!(told(&notice("", NoticeKind::Wait), "Clem").1, "Claude");
        assert!(told(&notice("notes", NoticeKind::Wait), " ").0.starts_with("Claude "));
        let _en = notchi_core::i18n::scoped(notchi_core::i18n::Lang::En);
        let full = |what| NoticeKind::Full(what);
        let sub = told(&notice("notes", full(Filling::Context(87))), "Clem").1;
        assert_eq!(sub, "Context 87% · Claude · notes");
        let (title, sub) = told(&notice("5 hours · resets 14:30", full(Filling::Limit)), "");
        assert_eq!(
            (title.as_str(), sub.as_str()),
            ("Claude is near its limit", "5 hours · resets 14:30")
        );
    }

    #[test]
    fn what_the_tool_told_is_the_second_line() {
        let with = |kind| Notice {
            detail: "812 photos".into(),
            ..notice("notes", kind)
        };
        for name in ["", "Clem"] {
            assert_eq!(told(&with(NoticeKind::Done(Some(65))), name).1, "812 photos");
            assert_eq!(told(&with(NoticeKind::Fail), name).1, "812 photos");
        }
    }

    #[test]
    fn without_a_mascot_of_its_own_or_a_name_the_notice_stays_as_it_was() {
        let n = notice("notes", NoticeKind::Wait);
        let mut s = Settings::default();
        assert_eq!(teller(&s, &n, 0), None);
        s.mascot_name = "Pip".into();
        assert_eq!(teller(&s, &n, 0).unwrap().name, "Pip");
        s.agent_mascots.turn(Helper::Claude, true, MascotKind::Buh);
        assert_eq!(teller(&s, &n, 0).unwrap().kind, MascotKind::Buh);
        assert_eq!(teller(&s, &notice("", NoticeKind::NotFound), 0), None);
        s.mascot = false;
        assert_eq!(teller(&s, &n, 0), None);
    }

    #[test]
    fn a_tool_of_your_own_tells_it_with_its_mascot() {
        let mut s = Settings::default();
        assert!(s.add_custom("My tool"));
        let n = Notice {
            who: "My tool".into(),
            from: s.custom_helpers[0].who(),
            ..notice("", NoticeKind::Wait)
        };
        assert_eq!(teller(&s, &n, 0), None);
        s.custom_helpers[0].turn_mascot(true, MascotKind::Michi);
        assert_eq!(teller(&s, &n, 0).unwrap().kind, MascotKind::Michi);
    }
}
