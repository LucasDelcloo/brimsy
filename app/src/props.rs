//! Lo que usa la mascota en sus escenas (`notchi_core::scenes`): el mando, el
//! enchufe, el regalo… De los mismos colores en un notch claro y en uno oscuro.

use crate::gfx::Canvas;
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::Pose;
use notchi_core::scenes::{curl, flight, puff, Prop};
use notchi_core::svgpath::Seg;
use windows::Foundation::Numerics::Matrix3x2;

const SHELL: Color = Color::hex(0xE5E5EA);
const INK: Color = Color::hex(0x1C1C1E);
const CORD: Color = Color::hex(0x8E8E93);
const GOLD: Color = Color::hex(0xFFD60A);

/// Lo que pinta `f`, girado `turn` (radianes) y a escala `k`, con su centro en
/// `at`: dentro, el centro es (0, 0).
pub fn placed(ui: &mut Ui, at: Point, turn: f32, k: f32, f: impl FnOnce(&mut Ui)) {
    let prev = ui.c.save_transform();
    let (sin, cos) = turn.sin_cos();
    let m = Matrix3x2 {
        M11: k * cos,
        M12: k * sin,
        M21: -k * sin,
        M22: k * cos,
        M31: at.x,
        M32: at.y,
    };
    ui.c.restore_transform(m * prev);
    f(ui);
    ui.c.restore_transform(prev);
}

/// Lo que pinta `f`, a `shown` de opacidad.
pub fn faded(ui: &mut Ui, shown: f32, f: impl FnOnce(&mut Ui)) {
    if shown <= 0.01 {
        return;
    }
    let before = ui.c.alpha();
    ui.c.set_alpha(before * shown.min(1.0));
    f(ui);
    ui.c.set_alpha(before);
}

fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn block(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    c.fill_rrect(Rect::from_center(p(x, y), w, h), r, color);
}

/// Dibuja `prop`. `c` es el centro de la escena: el del aviso, el de la cara o,
/// en el despertador, el café, el micrófono y las teclas, el del propio objeto.
pub fn draw(ui: &mut Ui, c: Point, prop: Prop, pose: &Pose, room_h: f32) {
    ui.own_colors(|ui, light| match prop {
        Prop::Pad { shown, up, turn } => {
            // Se agacha con ella, a su escala.
            const K: f32 = 1.22;
            let y = (16.0 - up + pose.bob + 0.95 * room_h / K * pose.hidden) * K;
            faded(ui, shown, |ui| placed(ui, p(c.x, c.y + y), turn, 1.2, pad));
        }
        Prop::Plug { shown, gap, joined, spark } => faded(ui, shown, |ui| {
            placed(ui, p(c.x, c.y + 18.0), 0.0, 1.0, |ui| plug(ui, gap, joined, spark))
        }),
        Prop::Glow(k) => ui.c.glow(c, 55.0, palette::GREEN.with_alpha(0.45 * k)),
        Prop::Shield { shown, shine } => faded(ui, shown, |ui| placed(ui, p(c.x + 26.0, c.y), 0.0, 1.0, |ui| shield(ui, shine))),
        Prop::Gift { shown, up } => faded(ui, shown, |ui| placed(ui, p(c.x + 24.0, c.y + 4.0 - up), 0.0, 1.0, gift)),
        Prop::Confetti(t) => confetti(ui, c, t),
        Prop::Alarm { swing, ring } => placed(ui, c, 0.16 * swing, 1.0, |ui| alarm(ui, ring)),
        Prop::Wind { at, shown } => wind(ui, c, at, shown),
        Prop::Mic {
            shudder,
            muted,
            slash,
            wave,
        } => placed(ui, p(c.x + 0.9 * shudder, c.y), 0.0, 1.0, |ui| mic(ui, muted, slash, wave, light)),
        Prop::PaperPlane { u, takeoff, runway, dust } => paper_plane(ui, c, (u, takeoff), runway, dust, light),
        Prop::Numpad { lit, led } => placed(ui, c, 0.0, 1.0, |ui| numpad(ui, lit, led)),
        Prop::Coffee { at, steam } => placed(ui, c, 0.0, 1.0, |ui| coffee(ui, at, steam, light)),
    });
}

fn pad(ui: &mut Ui) {
    let c = &mut *ui.c;
    block(c, 0.0, 0.0, 25.0, 13.0, 6.5, Color::black(1.0));
    let body = Rect::from_center(p(0.0, 0.0), 23.0, 11.0);
    c.fill_rrect(body, 5.5, Color::hex(0x2F3036));
    c.stroke_rrect(body, 5.5, Color::hex(0x6E707A), 1.0);
    // La cruceta y los botones.
    c.line(p(-6.5, 0.0), p(-3.5, 0.0), Color::white(1.0), 1.6);
    c.line(p(-5.0, -1.5), p(-5.0, 1.5), Color::white(1.0), 1.6);
    c.fill_circle(p(4.5, -1.5), 1.2, palette::GREEN);
    c.fill_circle(p(6.8, 0.5), 1.2, palette::RED);
    c.fill_circle(p(4.5, 2.2), 1.2, palette::BLUE);
}

fn plug(ui: &mut Ui, gap: f32, joined: bool, spark: f32) {
    let (l, r) = (-6.0 - gap, 6.0 + gap);
    let c = &mut *ui.c;
    let half = |own: Color| if joined { palette::GREEN } else { own };
    c.line(p(l - 12.0, 0.0), p(l - 3.0, 0.0), CORD, 2.0);
    block(c, l, 0.0, 9.0, 8.0, 2.2, half(SHELL));
    for y in [-2.0, 2.0] {
        c.line(p(l + 4.5, y), p(l + 7.5, y), GOLD, 1.5);
    }
    c.line(p(r + 3.0, 0.0), p(r + 12.0, 0.0), CORD, 2.0);
    block(c, r, 0.0, 9.0, 8.0, 2.2, half(Color::hex(0x636366)));
    if joined {
        // La Wi-Fi que vuelve.
        c.arc(p(0.0, -6.0), 5.5, 0.85, 0.3, palette::GREEN, 1.4);
        c.arc(p(0.0, -6.0), 9.0, 0.85, 0.3, palette::GREEN.with_alpha(0.55), 1.3);
    }
    faded(ui, spark, |ui| {
        ui.c.line(p(-2.0, -5.0), p(2.0, -9.0), palette::ORANGE, 1.4);
        ui.c.line(p(2.0, 5.0), p(-2.0, 9.0), GOLD, 1.4);
        ui.c.fill_circle(p(0.0, 0.0), 2.2, GOLD);
    });
}

fn shield(ui: &mut Ui, shine: f32) {
    let edge = Color::hex(0x8FD3FF);
    let shape = [
        Seg::MoveTo(0.0, -9.0),
        Seg::LineTo(7.5, -6.0),
        Seg::QuadTo(7.5, 3.5, 0.0, 9.0),
        Seg::QuadTo(-7.5, 3.5, -7.5, -6.0),
        Seg::Close,
    ];
    ui.c.path(&shape, Some(palette::BLUE), Some((edge, 1.2)));
    ui.c.icon(Icon::Check, Rect::from_center(p(0.0, 0.0), 9.5, 9.5), Color::white(1.0));
    if shine > 0.05 {
        ui.c.glow(p(0.0, -2.0), 14.0, edge.with_alpha(0.52 * shine));
    }
}

fn gift(ui: &mut Ui) {
    let c = &mut *ui.c;
    block(c, 0.0, 0.0, 18.0, 15.0, 2.8, palette::BLUE);
    c.fill_rrect(Rect::new(-10.0, -8.5, 20.0, 4.2), 1.8, Color::hex(0x389BFF));
    c.fill_rrect(Rect::new(-1.8, -8.5, 3.6, 16.0), 0.5, GOLD);
    for x in [-2.6, 2.6] {
        c.stroke_circle(p(x, -9.8), 2.4, GOLD, 1.4);
    }
}

fn confetti(ui: &mut Ui, c: Point, t: f32) {
    let up = (std::f32::consts::PI * t).sin();
    let bits = [
        (-36.0, palette::FOCUS),
        (-22.0, GOLD),
        (24.0, palette::GREEN),
        (38.0, palette::PURPLE),
    ];
    for (i, (x, color)) in bits.into_iter().enumerate() {
        let y = c.y - 4.0 - 16.0 * up + if i % 2 == 1 { 5.0 } else { 0.0 };
        ui.c.fill_circle(p(c.x + x * (0.5 + 0.7 * t), y), 2.0, color.with_alpha(up.max(0.0)));
    }
}

fn alarm(ui: &mut Ui, ring: f32) {
    let c = &mut *ui.c;
    for x in [-6.5, 6.5] {
        c.fill_circle(p(x, -7.2), 3.2, palette::ORANGE);
    }
    c.fill_circle(p(0.0, 0.0), 8.8, Color::black(1.0));
    c.fill_circle(p(0.0, 0.0), 7.6, Color::hex(0xFFFFFC));
    c.stroke_circle(p(0.0, 0.0), 7.6, palette::ORANGE, 1.6);
    c.line(p(0.0, 0.0), p(0.0, -4.2), INK, 1.5);
    c.line(p(0.0, 0.0), p(3.2, 1.6), palette::RED, 1.3);
    c.fill_circle(p(0.0, 0.0), 1.1, INK);
    // Los timbres suenan.
    let loud = palette::ORANGE.with_alpha(((ring - 0.1) * 3.0).clamp(0.0, 1.0));
    c.arc(p(11.0, -7.0), 3.5, 0.05, 0.25, loud, 1.3);
    c.arc(p(-11.0, -7.0), 3.5, 0.7, 0.25, loud, 1.3);
}

/// El aire del altavoz le da de lado: `c` es el centro de la cara.
fn wind(ui: &mut Ui, c: Point, at: f32, shown: f32) {
    for i in 0..3 {
        let t = puff(at, i, 3);
        let (x, y) = (c.x - 36.0 + 18.0 * t, c.y - 6.0 + 6.0 * i as f32);
        let ink = palette::ORANGE.with_alpha(0.7 * shown * (std::f32::consts::PI * t).sin().max(0.0));
        ui.c.line(p(x, y), p(x + 8.0, y), ink, 1.3);
    }
}

fn coffee(ui: &mut Ui, at: f32, steam: f32, light: bool) {
    let c = &mut *ui.c;
    let cup = Color::hex(0xF5F5F5);
    // En un notch claro, la taza blanca necesita un borde y el vapor, sombra.
    let air = if light { Color::black(1.0) } else { Color::white(1.0) };
    if light {
        let edge = Color::hex(0x8E8E93);
        block(c, 0.0, 2.0, 13.6, 11.6, 3.3, edge);
        c.arc(p(6.0, 2.0), 2.8, 0.05, 0.45, edge, 3.2);
    }
    block(c, 0.0, 2.0, 12.0, 10.0, 2.5, cup);
    c.arc(p(6.0, 2.0), 2.8, 0.05, 0.45, cup, 1.6);
    c.fill_rrect(Rect::new(-4.5, -1.5, 9.0, 2.2), 1.0, Color::hex(0x8D5524));
    for i in 0..2 {
        let t = puff(at, i, 2);
        let x = -2.2 + 4.4 * i as f32 + 1.4 * curl(t);
        let most = if light { 0.35 } else { 0.7 };
        let ink = air.with_alpha(most * steam * (std::f32::consts::PI * t).sin().max(0.0));
        c.fill_circle(p(x, -4.5 - 6.5 * t), 1.3, ink);
    }
}

/// Un micrófono de estudio, siempre derecho: la raya cruza de arriba abajo.
fn mic(ui: &mut Ui, muted: bool, slash: f32, wave: f32, light: bool) {
    let c = &mut *ui.c;
    let stand = if light { Color::hex(0x636366) } else { CORD };
    c.arc(p(0.0, -2.5), 5.8, 0.25, 0.5, stand, 1.4);
    c.line(p(0.0, 3.3), p(0.0, 7.5), stand, 1.4);
    c.line(p(-3.4, 8.0), p(3.4, 8.0), stand, 1.6);
    let head = Rect::from_center(p(0.0, -4.0), 7.4, 12.0);
    c.fill_rrect(head, 3.7, if light { Color::hex(0x48484A) } else { SHELL });
    for y in [-7.0, -5.2] {
        c.line(p(-1.8, y), p(1.8, y), CORD, 0.8);
    }
    c.fill_circle(p(0.0, -1.2), 1.5, if muted { palette::RED } else { palette::GREEN });
    for (i, r) in [9.0, 12.0].into_iter().enumerate() {
        let on = (wave * 2.0 - i as f32).clamp(0.0, 1.0);
        c.arc(
            p(0.0, -3.5),
            r,
            0.17,
            0.16,
            palette::GREEN.with_alpha(on * (1.0 - 0.4 * i as f32)),
            1.4,
        );
    }
    if slash > 0.02 {
        let (from, to) = (p(-7.0, -9.5), p(7.0 * (2.0 * slash - 1.0), -9.5 + 17.0 * slash));
        // El corte la separa del micrófono.
        c.line(from, to, if light { Color::white(1.0) } else { Color::black(1.0) }, 4.2);
        c.line(from, to, palette::RED, 2.0);
    }
}

/// El avioncito de papel y su pista; `c` es el centro de la cara.
fn paper_plane(ui: &mut Ui, c: Point, (u, takeoff): (f32, bool), runway: f32, dust: f32, light: bool) {
    let ground = c.y + 13.0;
    let mid = c.x + if takeoff { -29.0 } else { 33.0 };
    let ink = if light { Color::black(0.35) } else { Color::white(0.4) };
    for x in [-7.0, 0.0, 7.0] {
        let x = mid + x;
        ui.c.line(p(x - 2.0, ground), p(x + 2.0, ground), ink.with_alpha(ink.a * runway), 1.2);
    }
    if dust > 0.0 && dust < 1.0 {
        for (x, r) in [(-6.0, 1.9), (-10.0, 1.4)] {
            let at = p(c.x + 33.0 + x - 4.0 * dust, ground - 1.5 - 3.0 * dust);
            ui.c.fill_circle(at, r * (0.6 + dust), ink.with_alpha(ink.a * (1.0 - dust)));
        }
    }
    let (x, y, turn) = flight(u, takeoff);
    placed(ui, p(c.x + x, c.y + y), turn, 1.0, |ui| {
        let tri =
            |a: (f32, f32), b: (f32, f32), c: (f32, f32)| [Seg::MoveTo(a.0, a.1), Seg::LineTo(b.0, b.1), Seg::LineTo(c.0, c.1), Seg::Close];
        let (nose, fold) = ((8.0, 0.5), (-4.0, 1.5));
        let edge = if light { Color::hex(0x636366) } else { Color::black(1.0) };
        let (wing, keel) = (tri(nose, (-7.0, -5.0), fold), tri(nose, fold, (-3.0, 5.5)));
        ui.c.path(&keel, Some(Color::hex(0x9FC3E6)), Some((edge, 0.9)));
        ui.c.path(&wing, Some(Color::hex(0xF5F9FF)), Some((edge, 0.9)));
    });
}

/// Las teclas del 1 al 9, de abajo arriba como en un teclado, y su luz.
fn numpad(ui: &mut Ui, lit: f32, led: f32) {
    let c = &mut *ui.c;
    let body = Rect::from_center(p(0.0, 0.0), 18.0, 23.0);
    c.fill_rrect(body, 3.6, Color::hex(0x2F3036));
    c.stroke_rrect(body, 3.6, Color::hex(0x6E707A), 1.0);
    c.fill_circle(p(5.0, -8.2), 1.4, Color::hex(0x55575F));
    if led > 0.0 {
        c.fill_circle(p(5.0, -8.2), 1.4, palette::GREEN.with_alpha(led));
    }
    for i in 0..9 {
        let (x, y) = (-5.0 + 5.0 * (i % 3) as f32, 7.4 - 5.0 * (i / 3) as f32);
        let on = (lit - i as f32).clamp(0.0, 1.0);
        block(c, x, y, 4.0, 4.0, 1.1, Color::hex(0x55575F));
        if on > 0.0 {
            block(c, x, y, 4.0, 4.0, 1.1, palette::BLUE.with_alpha(on));
        }
    }
}

/// Lo que se suelta en el Estante, una caja.
pub fn draw_box(ui: &mut Ui, at: Point, k: f32, turn: f32, shown: f32) {
    ui.own_colors(|ui, _| {
        faded(ui, shown, |ui| {
            placed(ui, at, turn, k, |ui| {
                let c = &mut *ui.c;
                block(c, 0.0, 0.0, 21.0, 17.0, 3.5, Color::black(1.0));
                block(c, 0.0, 0.0, 19.0, 15.0, 2.8, Color::hex(0xD98C42));
                c.fill_rrect(Rect::new(-9.5, -7.5, 19.0, 4.5), 2.0, Color::hex(0xE8A55D));
                c.fill_rrect(Rect::new(-2.4, -7.5, 4.8, 15.0), 0.8, Color::hex(0xF7E3C6));
                c.line(p(-9.5, -3.0), p(9.5, -3.0), Color::black(0.22), 1.0);
            });
        })
    });
}

/// La luz de la cámara (verde) o del micrófono (naranja), que late mientras
/// ella la mira.
pub fn draw_on_air(ui: &mut Ui, at: Point, camera: bool, t: f32, shown: f32) {
    let pulse = shown * (0.65 + 0.35 * (t * 6.0).sin());
    if camera {
        ui.c.glow(at, 8.0, palette::GREEN.with_alpha(0.6 * pulse));
        ui.c.fill_circle(at, 2.5, palette::GREEN.with_alpha(shown));
    } else {
        ui.c.fill_circle(at, 2.5, palette::ORANGE.with_alpha(shown));
        ui.c.arc(at, 5.5, 0.15, 0.25, palette::ORANGE.with_alpha(0.75 * pulse), 1.3);
    }
}
