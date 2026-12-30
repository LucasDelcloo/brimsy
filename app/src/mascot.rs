//! Dibuja la mascota (spec de avisos y HUDs, 5.3; D101) sobre el cuerpo del
//! notch cerrado, de 150×30. "Bolitas" son dos ojos redondos con pupila y
//! mofletes en el coral del Pomodoro, en arco al dormir y al saludar. Las
//! demás ponen otra cara a la misma `Pose`, así que todas saben hacer lo
//! mismo.

mod bibi;
mod bolitas;
mod buh;
mod extras;
mod kero;
mod michi;
mod nimbi;
mod ollie;
mod pinza;
mod pixel;
mod puas;
mod wear;

use std::cell::Cell;

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::look;
use notchi_core::mascot::{Extra, Pose};
use notchi_core::settings::{MascotKind, MascotLook, MascotTint};
use notchi_core::settings_theme::{readable, readable_on};
use notchi_core::svgpath::Seg;
use windows::Foundation::Numerics::Matrix3x2;

/// Distancia de cada ojo al centro, radio del ojo y de la pupila (dp).
const EYE_DX: f32 = 12.0;
const EYE_R: f32 = 5.3;
const PUPIL_R: f32 = 2.4;
/// Desplazamiento de la pupila: el de reposo y el de mirar a un lado.
const PUPIL_DX: f32 = 0.7;
const LOOK_DX: f32 = 1.3;
/// Mofletes: distancia al centro, bajada y tamaño.
const CHEEK_DX: f32 = 23.0;
const CHEEK_DY: f32 = 6.0;
const CHEEK_W: f32 = 5.4;
const CHEEK_H: f32 = 3.0;
/// Grosor de los ojos en arco y del ojo cerrado en un parpadeo.
const ARC_W: f32 = 1.8;

/// Lo que se desplaza la pupila hacia arriba o hacia abajo.
const LOOK_DY: f32 = 1.4;
/// La boca abierta, bajo los ojos.
const MOUTH_DY: f32 = 7.5;
const MOUTH_W: f32 = 6.0;
const MOUTH_H: f32 = 7.0;
/// Lo que baja para esconderse del todo, en altos del notch; las que son más
/// altas que dos ojos, algo más.
const HIDE: f32 = 0.8;
const HIDE_TALL: f32 = 0.95;
/// Dónde va lo que la acompaña, a un lado de la cara, y su tamaño.
const EXTRA_DX: f32 = 38.0;
const EXTRA_D: f32 = 10.0;

/// Un ojo cerrado: una línea que se curva hasta ◠ (`bend` 1) o ‿ (-1). Los
/// dos arcos son de un círculo de radio 6 cuyo centro queda fuera del ojo.
/// Con `k`, todo eso a escala.
fn draw_lid(ui: &mut Ui, eye: Point, bend: f32, ink: Color, k: f32) {
    let half = 5.1 * k;
    let sag = 2.8 * k * bend.abs();
    let width = ARC_W * k.max(0.75);
    if sag < 0.15 {
        ui.c.line(Point::new(eye.x - half, eye.y), Point::new(eye.x + half, eye.y), ink, width);
        return;
    }
    let r = (half * half + sag * sag) / (2.0 * sag);
    let sweep = 2.0 * (half / r).min(1.0).asin() / std::f32::consts::TAU;
    let (from, side) = if bend > 0.0 {
        (1.0 - sweep / 2.0, 1.0)
    } else {
        (0.5 - sweep / 2.0, -1.0)
    };
    // El punto más alto (o más bajo) queda a 1,5 dp del centro del ojo.
    let center = Point::new(eye.x, eye.y + side * (r - 1.5 * k * bend.abs()));
    ui.c.arc(center, r, from, sweep, ink, width);
}

/// Un ojo mareado, a escala `k`: se abre ya en espiral.
fn draw_spiral(ui: &mut Ui, eye: Point, turns: f32, ink: Color, k: f32) {
    ui.c.arc(eye, 4.8 * k, turns.fract(), 0.7, ink, 1.4);
    ui.c.arc(eye, 2.2 * k, (turns + 0.45).fract(), 0.6, ink, 1.3);
}

/// La ceja que diga `pose` (`side` es -1 o 1): más alta por dentro si se
/// preocupa, más baja si se empeña.
fn draw_brow(ui: &mut Ui, pose: &Pose, at: Point, side: f32, ink: Color, k: f32) {
    if pose.brow == 0.0 {
        return;
    }
    let (out, inside) = (at.x + side * 3.5 * k, at.x - side * 3.5 * k);
    let (up, down) = if pose.brow > 0.0 { (-1.5, 0.8) } else { (0.9, -1.9) };
    let (a, b) = (Point::new(inside, at.y + up * k), Point::new(out, at.y + down * k));
    // Del color del cuerpo, la ceja asoma de la silueta: su contorno entra con
    // ella. En Buh no (corre con el Claro puesto): su cara va dentro.
    let line = Shape::Line(a, b, 1.4);
    let shown = pose.brow.abs();
    if ui.c.look().light {
        line.draw(ui, ink.with_alpha(ink.a * shown), 0.0);
    } else {
        silhouette_in(ui, line, ink, shown);
    }
}

/// La boca cerrada: un arco de radio `r` con centro en `c`, que sonríe; cuanto
/// más se preocupa, más se le da la vuelta.
fn draw_smile(ui: &mut Ui, pose: &Pose, c: Point, r: f32, ink: Color, width: f32) {
    let bend = 1.0 - 1.7 * pose.brow.max(0.0);
    // Medio ancho, y lo que sube y baja desde su altura media.
    let (half, sag, mid) = (0.77 * r, 0.18 * r * bend, c.y + 0.82 * r);
    let line = [
        Seg::MoveTo(c.x - half, mid - sag),
        Seg::QuadTo(c.x, mid + 3.0 * sag, c.x + half, mid - sag),
    ];
    ui.c.path(&line, None, Some((ink, width)));
}

/// El color elegido o, si es el suyo, `own`.
fn own_or(tint: MascotTint, own: u32) -> Color {
    tint_color(tint).unwrap_or(Color::hex(own))
}

/// Un ojo blanco de radio `r` sobre su propia piel, con la pupila de radio
/// `pupil` y su brillo; mareado o cerrado, en `line`.
#[allow(clippy::too_many_arguments)]
fn draw_white_eye(ui: &mut Ui, pose: &Pose, eye: Point, side: f32, r: f32, pupil: f32, line: Color, tint: MascotTint) {
    let (open, bend) = pose.lids_of(side);
    let k = r / 6.0;
    if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
        draw_spiral(ui, eye, turns, line, k * (1.0 - open / 0.15));
    } else if open < 0.15 {
        draw_lid(ui, eye, bend, line, k);
    } else {
        let r = r * pose.eyes(0.14);
        let h = (2.0 * r * open).max(1.5);
        let at = Rect::from_center(eye, 2.0 * r, h);
        if tint == MascotTint::White {
            // Blanco sobre blanco: que se vea dónde acaba el ojo.
            let rim = Rect::from_center(eye, at.w + 1.4, at.h + 1.4);
            ui.c.fill_rrect(rim, rim.w.min(rim.h) / 2.0, Color::hex(0x9AA7BA));
        }
        ui.c.fill_rrect(at, r.min(h / 2.0), Color::white(1.0));
        if open > 0.55 {
            let at = Point::new(eye.x + pose.look * 0.32 * r, eye.y + pose.look_y * 0.3 * r);
            let pupil = pupil * pose.pupils();
            ui.c.fill_circle(at, pupil, Color::black(1.0));
            ui.c.fill_circle(
                Point::new(at.x + 0.32 * pupil, at.y - 0.32 * pupil),
                0.32 * pupil,
                Color::white(0.96),
            );
        }
    }
}

/// Un ojo oscuro de `size` sobre una cara clara, con su brillo.
fn draw_bead(ui: &mut Ui, pose: &Pose, eye: Point, side: f32, size: (f32, f32), dark: Color) {
    let (open, bend) = pose.lids_of(side);
    if let Some(turns) = pose.spin.filter(|_| open < 0.15) {
        draw_spiral(ui, eye, turns, dark, 0.6 * (1.0 - open / 0.15));
    } else if open < 0.15 {
        draw_lid(ui, eye, bend, dark, 0.6);
    } else {
        let k = pose.beads(0.18);
        let at = Rect::from_center(eye, size.0 * k, (size.1 * k * open).max(1.3));
        ui.c.fill_rrect(at, at.w.min(at.h) / 2.0, dark);
        if open > 0.55 {
            ui.c.fill_circle(Point::new(eye.x + 0.7, eye.y - 0.8 * k), 0.8 * pose.pupils(), Color::white(0.96));
        }
    }
}

thread_local! {
    /// La que eligió el usuario.
    static CHOSEN: Cell<(MascotKind, MascotTint)> = const { Cell::new((MascotKind::Bolitas, MascotTint::Own)) };
}

/// Cuál es la mascota. Se dice una vez por fotograma y no a cada uno que la
/// dibuja (el notch, un aviso): no tienen por qué saber que hay varias.
pub fn choose(look: &MascotLook) {
    CHOSEN.set((look.kind, look.tint));
}

/// El color; `None`, los suyos de siempre.
pub fn tint_color(tint: MascotTint) -> Option<Color> {
    Some(match tint {
        MascotTint::Own => return None,
        MascotTint::White => Color::white(0.96),
        MascotTint::Orange => Color::hex(0xFF8A3D),
        MascotTint::Yellow => Color::hex(0xFFD24A),
        MascotTint::Green => Color::hex(0x4FD582),
        MascotTint::Blue => Color::hex(0x5AAEFF),
        MascotTint::Purple => Color::hex(0xB28DFF),
        MascotTint::Pink => Color::hex(0xFF85BC),
    })
}

/// El segundo color, para que no sea toda del mismo: los ojos de Pixel, el
/// lazo de Buh. Contrasta con el primero.
fn accent(tint: MascotTint) -> Color {
    Color::hex(match tint {
        MascotTint::Own | MascotTint::Orange => 0x64D2FF,
        MascotTint::White | MascotTint::Purple => 0x6FE8B7,
        MascotTint::Yellow => 0xB28DFF,
        MascotTint::Green | MascotTint::Blue => 0xFFD24A,
        MascotTint::Pink => 0x8FE3FF,
    })
}

/// Sobre un notch claro, un color vivo que no se lee contra el fondo (3:1) se
/// oscurece, con su mismo tono, hasta leerse. Los grises no: esos los traduce
/// el `Look`.
fn on_ground(ui: &Ui, c: Color) -> Color {
    if !ui.c.look().light || (c.r == c.g && c.g == c.b) {
        return c;
    }
    readable(c)
}

/// El cuerpo blanco sobre claro (y la cara de Pixel): un gris claro y frío,
/// para que no se pierda.
const FAIR: u32 = 0xDCE3EE;

/// Por dónde va una figura que lleva contorno.
#[derive(Clone, Copy)]
enum Pass {
    /// Sobre oscuro: tal cual.
    Plain,
    /// Sobre claro, primero solo el contorno; lleva la opacidad de la figura.
    Rim(f32),
    /// Y después la figura.
    Figure,
}

thread_local! {
    static PASS: Cell<Pass> = const { Cell::new(Pass::Plain) };
}

/// Dibuja con `draw`; sobre claro, antes, el contorno de su silueta. Debajo de
/// todo lo demás, rodea el conjunto sin rayas por dentro. Para eso `draw` corre
/// dos veces: en la primera nada se ve (opacidad 0) salvo lo que `silhouette` agranda.
fn outlined(ui: &mut Ui, light: bool, draw: impl Fn(&mut Ui)) {
    if !light {
        return draw(ui);
    }
    let alpha = ui.c.alpha();
    PASS.set(Pass::Rim(alpha));
    ui.c.set_alpha(0.0);
    draw(ui);
    ui.c.set_alpha(alpha);
    PASS.set(Pass::Figure);
    draw(ui);
    PASS.set(Pass::Plain);
}

/// Lo que puede hacer la silueta.
enum Shape<'a> {
    Round(Rect, f32),
    Circle(Point, f32),
    Line(Point, Point, f32),
    /// Si va rellena y el ancho del trazo, si lo lleva.
    Path(&'a [Seg], bool, Option<f32>),
}

impl Shape<'_> {
    /// Tal cual, o `grow` dp mayor por todos lados.
    fn draw(&self, ui: &mut Ui, color: Color, grow: f32) {
        match *self {
            Shape::Round(r, radius) => {
                let r = Rect::new(r.x - grow, r.y - grow, r.w + 2.0 * grow, r.h + 2.0 * grow);
                ui.c.fill_rrect(r, radius + grow, color);
            }
            Shape::Circle(at, radius) => ui.c.fill_circle(at, radius + grow, color),
            Shape::Line(a, b, width) => ui.c.line(a, b, color, width + 2.0 * grow),
            // Del contorno basta el trazo: lo de dentro lo tapa la forma. El
            // relleno, invisible, es para pedir la misma geometría que ella: el
            // caché de formas es corto y distingue rellena de hueca.
            Shape::Path(segs, fill, width) if grow > 0.0 => {
                let same = fill.then_some(color.with_alpha(0.0));
                ui.c.path(segs, same, Some((color, width.unwrap_or(0.0) + 2.0 * grow)));
            }
            Shape::Path(segs, fill, width) => {
                ui.c.path(segs, fill.then_some(color), width.map(|w| (color, w)));
            }
        }
    }
}

/// Una parte de la silueta. Sobre claro, si su color no llega a 3:1, lleva un
/// contorno de 0,7 dp del mismo tono, oscurecido; si es blanca, además pasa a
/// gris claro.
fn silhouette(ui: &mut Ui, shape: Shape, color: Color) {
    silhouette_in(ui, shape, color, 1.0);
}

/// Como `silhouette`, para lo que está a medio aparecer: la forma y su contorno
/// van a `shown` (0 a 1).
fn silhouette_in(ui: &mut Ui, shape: Shape, color: Color, shown: f32) {
    const RIM: f32 = 0.7;
    // Al desvanecerse la figura, el contorno se va mucho antes: debajo de algo
    // translúcido se vería por dentro.
    const RIM_FADE: i32 = 8;
    let pass = PASS.get();
    if matches!(pass, Pass::Plain) {
        return shape.draw(ui, color.with_alpha(color.a * shown), 0.0);
    }
    let painted = ui.c.accented(ui.c.look().paint(color));
    let white = [painted.r, painted.g, painted.b] == [1.0; 3];
    let solid = if white { Color::hex(FAIR) } else { painted.with_alpha(1.0) };
    match pass {
        Pass::Rim(alpha) if readable(solid) != solid => {
            ui.c.set_alpha(alpha.powi(RIM_FADE) * shown);
            shape.draw(ui, readable(solid), RIM);
            ui.c.set_alpha(0.0);
        }
        Pass::Rim(_) => {}
        _ => {
            let color = if white { solid.with_alpha(color.a) } else { color };
            shape.draw(ui, color.with_alpha(color.a * shown), 0.0);
        }
    }
}

/// Lo pequeño que en las de siempre es coral: con un color parecido, amarillo.
fn spark(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFD24A),
        _ => palette::FOCUS,
    }
}

/// Los mofletes de Buh, sobre su propio color.
fn blush(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xD63A2B),
        _ => palette::FOCUS,
    }
}

/// Lo alto que llega su cabeza y dónde tiene la boca, desde el centro (dp).
pub fn crown_and_mouth() -> (f32, f32) {
    let f = wear::frame_of(CHOSEN.get().0);
    (f.top, f.mouth)
}

/// Dibuja a la mascota ladeada y estirada como diga `pose`. Se estira desde
/// la barbilla: lo que pesa se queda abajo.
pub fn draw_mascot(ui: &mut Ui, body: Rect, pose: Pose) {
    let (kind, tint) = CHOSEN.get();
    draw_look(ui, body, pose, kind, tint);
}

/// Como `draw_mascot`, con la que se diga (las miniaturas de los ajustes).
pub fn draw_look(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if let Some((extra, t)) = pose.extra {
        let shown = pose.extra_on * if extra.stays() { 1.0 - pose.hidden } else { 1.0 };
        extras::draw(ui, body.center(), extra, t, shown);
    }
    if pose.hidden > 0.0 {
        // Asomada al borde de abajo: lo que queda fuera del notch no se ve.
        ui.c.clip(body);
        let hide = if kind == MascotKind::Bolitas { HIDE } else { HIDE_TALL };
        let low = body.offset(0.0, hide * body.h * pose.hidden);
        draw_turned(ui, low, pose, kind, tint);
        ui.c.unclip();
    } else {
        draw_turned(ui, body, pose, kind, tint);
    }
}

fn draw_turned(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if pose.tilt == 0.0 && pose.stretch == 0.0 {
        return draw_face(ui, body, pose, kind, tint);
    }
    let prev = ui.c.save_transform();
    let base = Point::new(body.center().x + pose.sway, body.center().y + CHEEK_DY + 2.0);
    let (sin, cos) = pose.tilt.to_radians().sin_cos();
    let (sx, sy) = (1.0 - 0.7 * pose.stretch, 1.0 + pose.stretch);
    let turn = Matrix3x2 {
        M11: sx * cos,
        M12: sx * sin,
        M21: -sy * sin,
        M22: sy * cos,
        M31: base.x - base.x * sx * cos + base.y * sy * sin,
        M32: base.y - base.x * sx * sin - base.y * sy * cos,
    };
    ui.c.restore_transform(turn * prev);
    draw_face(ui, body, pose, kind, tint);
    ui.c.restore_transform(prev);
}

fn draw_face(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    let c = Point::new(body.center().x + pose.sway, body.center().y + pose.bob);
    match kind {
        MascotKind::Bolitas => bolitas::draw(ui, c, pose, tint),
        MascotKind::Michi => michi::draw(ui, c, pose, tint),
        MascotKind::Pixel => pixel::draw(ui, c, pose, tint),
        MascotKind::Buh => {
            let light = ui.c.look().light;
            outlined(ui, light, |ui| buh::draw(ui, c, pose, tint));
        }
        // Estas van rellenas, con sus propios colores: los mismos en un notch
        // claro que en uno oscuro.
        _ => {
            let before = ui.c.swap_look(look::CLASSIC);
            outlined(ui, before.light, |ui| match kind {
                MascotKind::Kero => kero::draw(ui, c, pose, tint),
                MascotKind::Ollie => ollie::draw(ui, c, pose, tint),
                MascotKind::Nimbi => nimbi::draw(ui, c, pose, tint, before.light),
                MascotKind::Puas => puas::draw(ui, c, pose, tint),
                MascotKind::Pinza => pinza::draw(ui, c, pose, tint),
                _ => bibi::draw(ui, c, pose, tint, before.light),
            });
            ui.c.swap_look(before);
        }
    }
    if let Some(worn) = pose.wear {
        // De los mismos colores en un notch claro que en uno oscuro.
        let before = ui.c.swap_look(look::CLASSIC);
        wear::draw(ui, c, &pose, kind, worn, before.light);
        ui.c.swap_look(before);
    }
    if pose.asleep > 0.99 {
        let st = TextStyle::new(8.0).color(Color::white(0.6));
        ui.c.text("z", Rect::new(c.x + 28.0, body.y + 1.0, 8.0, 10.0), &st);
    }
}
