//! El aviso de un recorte de pantalla, sobre un cuerpo de `W`×60: la mascota
//! le hace la foto (`notchi_core::snapshot`) y al lado quedan su tamaño y qué
//! hacer con ella, también copiar el texto que se lea en ella. Un clic fuera
//! de los botones abre las imágenes copiadas.

use crate::clock;
use crate::commands::{Command, SnipCmd};
use crate::gfx::{Image, TextStyle, Weight};
use crate::icons::Icon;
use crate::image_text::{self, Reading};
use crate::state::AppState;
use crate::ui::{wid, Ui};
use notchi_core::cliphist::ClipImage;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::snapshot::{photo_width, scene, Scene};
use notchi_core::t;
use windows::Foundation::Numerics::Matrix3x2;

/// Un botón más ancho que los demás avisos: caben cuatro y lo que dicen.
pub const W: f32 = 342.0;
/// La foto en su sitio: dónde empieza y su alto.
const PHOTO_X: f32 = 14.0;
const PHOTO_H: f32 = 42.0;
const PHOTO_R: f32 = 6.0;
/// Los botones, desde la derecha.
const BUTTON: f32 = 30.0;
const BUTTON_STEP: f32 = 32.0;
const RIGHT: f32 = 12.0;
/// La mascota es aquí algo mayor: tiene el aviso entero para ella.
const SCALE: f32 = 1.3;
/// La cámara: su tamaño y a qué altura va, abajo y delante de la cara.
const CAM: (f32, f32) = (23.0, 14.0);
const CAM_LOW: f32 = 19.0;
const CAM_UP: f32 = 9.0;

/// Papel y luz son blancos con cualquier estilo; un blanco puro sería en el
/// claro el color de la tinta (`Look::paint`).
const PAPER: Color = Color::hex(0xFFFFFC);

/// En qué quedó guardarla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kept {
    #[default]
    No,
    Waiting,
    Done,
    Failed,
}

/// El recorte del aviso.
#[derive(Clone, Copy, Debug, Default)]
pub struct Snip {
    /// Cuándo salió el aviso.
    pub at: f64,
    /// Su imagen en el historial, cuando ya está guardada.
    pub clip: Option<u64>,
    /// Cuándo llegó su miniatura.
    pub ready: Option<f64>,
    pub saved: Kept,
    pub shelved: Kept,
    /// En qué quedó copiar su texto.
    pub read: Option<Reading>,
    /// Fue lo último que se pidió: el título habla de ello.
    pub read_last: bool,
}

impl Snip {
    pub fn new(at: f64) -> Self {
        Self { at, ..Self::default() }
    }
}

pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect) {
    let Some(clip) = st.snip.clip.and_then(|id| st.clips.image(id)).cloned() else {
        return draw_scene(ui, st, body, None);
    };
    draw_scene(ui, st, body, Some(clip));
}

fn draw_scene(ui: &mut Ui, st: &mut AppState, body: Rect, clip: Option<ClipImage>) {
    let now = clock::mono();
    let thumb = clip.as_ref().and_then(|c| {
        let path = crate::services::clip_images::path_of(&c.name).to_string_lossy().into_owned();
        st.shelf_thumbs.get(&path).cloned().flatten()
    });
    if thumb.is_some() && st.snip.ready.is_none() {
        st.snip.ready = Some(now);
    }
    // Con "No molestar", o si no hace fotos, la mascota no viene: solo la foto.
    let alone = ui.input.calm || !notchi_core::acting::plays(&st.settings, notchi_core::antics::Bit::Snips);
    let s = scene(now - st.snip.at, st.snip.ready.map(|r| r - st.snip.at), alone);
    if s.moving {
        ui.request_anim();
    }
    if !alone && s.pose.hidden < 0.999 {
        draw_photographer(ui, body, &s, SCALE);
    }
    let Some(clip) = clip else { return };
    if let (Some(k), Some(img)) = (s.photo, &thumb) {
        let to = photo_place(body, photo_width(clip.w, clip.h, PHOTO_H));
        draw_print(ui, img, photo_rect(lens(body, SCALE), to, k), PHOTO_R / PHOTO_H, s.blank);
    }
    if s.words > 0.0 {
        let alpha = ui.c.alpha();
        ui.c.set_alpha(alpha * s.words);
        draw_words(ui, st, body, &clip);
        ui.c.set_alpha(alpha);
    }
    if s.flash > 0.0 {
        draw_flash(ui, body, s.flash, SCALE);
    }
}

/// La misma escena sobre una página (`body`), más grande: la foto vuela a
/// `to`, donde se queda; `fly`, si aún no está. Dice si algo se mueve.
pub fn draw_act(ui: &mut Ui, body: Rect, s: &Scene, pic: Option<&Image>, to: Rect, fly: bool) -> bool {
    const BIG: f32 = 2.0;
    if s.pose.hidden < 0.999 {
        draw_photographer(ui, body, s, BIG);
    }
    if let (Some(k), Some(img), true) = (s.photo, pic, fly) {
        let radius = crate::pages::clipboard::PIC_R / to.h;
        draw_print(ui, img, photo_rect(lens(body, BIG), to, k), radius, s.blank);
    }
    if s.flash > 0.0 {
        draw_flash(ui, body, s.flash, BIG);
    }
    s.moving
}

/// La foto que sale de la cámara, a medio revelar. `round`: su esquina, por
/// alto.
fn draw_print(ui: &mut Ui, img: &Image, r: Rect, round: f32, blank: f32) {
    let radius = round * r.h;
    ui.c.image(img, r, radius);
    if blank > 0.0 {
        ui.c.fill_rrect(r, radius, PAPER.with_alpha(blank));
    }
    // Un recorte negro no se pierde en el notch.
    ui.c.stroke_rrect(r, radius, Color::white(0.22), 1.0);
}

/// La cámara, a la altura a la que dispara.
fn lens(body: Rect, scale: f32) -> Point {
    Point::new(body.center().x, body.center().y + CAM_UP * scale)
}

/// El destello, desde la cámara: se apaga antes de llegar a los lados, así que
/// no enseña dónde acaba el cuerpo del aviso.
fn draw_flash(ui: &mut Ui, body: Rect, flash: f32, scale: f32) {
    const REACH: f32 = 150.0;
    ui.c.clip(body);
    ui.c.glow(lens(body, scale), REACH, PAPER.with_alpha(0.95 * flash));
    ui.c.unclip();
}

/// Donde queda la foto en el aviso, de `w` de ancho.
fn photo_place(body: Rect, w: f32) -> Rect {
    Rect::new(body.x + PHOTO_X, body.center().y - PHOTO_H / 2.0, w, PHOTO_H)
}

/// La foto por el camino `k`: sale pequeña de la cámara y crece hasta su sitio.
fn photo_rect(from: Point, place: Rect, k: f32) -> Rect {
    let to = place.center();
    let size = 0.28 + 0.72 * k;
    // En arco: primero sube.
    let lift = 7.0 * (std::f32::consts::PI * k).sin();
    let c = Point::new(from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * k - lift);
    Rect::from_center(c, place.w * size, place.h * size)
}

/// La mascota con su cámara, en el centro del aviso.
fn draw_photographer(ui: &mut Ui, body: Rect, s: &Scene, scale: f32) {
    let c = body.center();
    let prev = ui.c.save_transform();
    let grow = Matrix3x2 {
        M11: scale,
        M12: 0.0,
        M21: 0.0,
        M22: scale,
        M31: c.x * (1.0 - scale),
        M32: c.y * (1.0 - scale),
    };
    ui.c.restore_transform(grow * prev);
    // El mismo cuerpo, visto a esa escala: se esconde bajo el borde de verdad.
    let room = Rect::from_center(c, body.w / scale, body.h / scale);
    ui.c.clip(room);
    crate::mascot::draw_mascot(ui, room.offset(0.0, -3.0), s.pose);
    let y = CAM_LOW + (CAM_UP - CAM_LOW) * s.camera + s.pose.bob + 0.95 * room.h * s.pose.hidden;
    // Con sus colores en cualquier notch: su borde negro no se vuelve blanco.
    let before = ui.c.swap_look(notchi_core::look::CLASSIC);
    draw_camera(ui, Point::new(c.x, c.y + y), s.flash);
    ui.c.swap_look(before);
    ui.c.unclip();
    ui.c.restore_transform(prev);
}

fn draw_camera(ui: &mut Ui, c: Point, flash: f32) {
    let (w, h) = CAM;
    let shell = Color::hex(0xE5E5EA);
    let dark = Color::hex(0x2C2C2E);
    let r = Rect::from_center(c, w, h);
    // Un borde oscuro la separa de la cara.
    ui.c.fill_rrect(r.inset(-1.2, -1.2), 4.2, Color::black(1.0));
    ui.c.fill_rrect(Rect::new(c.x - 4.5, r.y - 2.4, 9.0, 5.0), 1.6, shell);
    ui.c.fill_rrect(Rect::new(r.x + 2.6, r.y - 1.4, 3.6, 3.0), 1.0, palette::RED);
    ui.c.fill_rrect(r, 3.2, shell);
    ui.c.fill_rect(Rect::new(r.x, c.y - 1.6, w, 5.0), Color::hex(0x8E8E93));
    ui.c.fill_circle(c, 5.6, shell);
    ui.c.fill_circle(c, 4.6, dark);
    ui.c.fill_circle(c, 2.7, Color::lerp(palette::BLUE, PAPER, flash));
    ui.c.fill_circle(Point::new(c.x - 1.2, c.y - 1.3), 0.9, PAPER.with_alpha(0.9));
    let lamp = Color::lerp(Color::hex(0xFFD60A), PAPER, flash);
    ui.c.fill_rrect(Rect::new(r.right() - 5.6, r.y + 1.6, 3.4, 2.4), 0.8, lamp);
}

/// "Copiado" y su tamaño, y los botones; bajo el puntero, lo que hace cada uno.
fn draw_words(ui: &mut Ui, st: &mut AppState, body: Rect, clip: &ClipImage) {
    let snip = st.snip;
    let slot = |i: usize| {
        let x = body.right() - RIGHT - BUTTON - BUTTON_STEP * i as f32;
        Rect::new(x, body.center().y - BUTTON / 2.0, BUTTON, BUTTON)
    };
    let done = |k: Kept, icon: Icon| match k {
        Kept::Done => (Icon::Check, palette::GREEN),
        _ => (icon, palette::TEXT),
    };
    // Guardado, dice en qué carpeta.
    let mut say = (snip.saved == Kept::Done && !snip.read_last).then(|| t!("Capturas", "Screenshots"));
    let mut i = 0;
    if st.settings.pages.shelf {
        let (icon, color) = done(snip.shelved, Icon::Tray);
        let b = ui.icon_button(wid("snip.shelf"), slot(i), icon, color, 16.0);
        if b.hovered && snip.shelved == Kept::No {
            say = Some(t!("Al estante", "To the shelf"));
        }
        if b.clicked && matches!(snip.shelved, Kept::No | Kept::Failed) {
            st.cmd(Command::Snip(SnipCmd::Shelve));
        }
        i += 1;
    }
    let (icon, color) = done(snip.saved, Icon::Save);
    let b = ui.icon_button(wid("snip.save"), slot(i), icon, color, 16.0);
    if b.hovered && snip.saved == Kept::No {
        say = Some(t!("Guardar", "Save"));
    }
    if b.clicked && matches!(snip.saved, Kept::No | Kept::Failed) {
        st.cmd(Command::Snip(SnipCmd::Save));
    }
    i += 1;
    let edit = slot(i);
    let b = ui.icon_button(wid("snip.edit"), edit, Icon::Pencil, palette::TEXT, 16.0);
    if b.hovered {
        say = Some(t!("Editar", "Edit"));
    }
    if b.clicked {
        st.cmd(Command::Snip(SnipCmd::Edit));
    }
    // El último, a la izquierda: los demás se quedan donde estaban.
    let read = slot(i + 1);
    let (icon, color) = image_text::face(snip.read, palette::TEXT);
    let b = ui.icon_button(wid("snip.read"), read, icon, color, 16.0);
    if snip.read == Some(Reading::Busy) {
        say = Some(Reading::Busy.words());
    } else {
        if b.hovered && snip.read.is_none() {
            say = Some(image_text::label());
        }
        if b.clicked {
            st.cmd(Command::Snip(SnipCmd::Read));
        }
    }
    let told = snip.read.filter(|r| snip.read_last && *r != Reading::Busy);
    let title = match (snip.saved, snip.shelved) {
        _ if told == Some(Reading::Done) => Reading::Done.words(),
        (Kept::Failed, _) | (_, Kept::Failed) => t!("No se guardó", "Not saved"),
        (_, Kept::Done) => t!("En el estante", "On the shelf"),
        (Kept::Done, _) => t!("Guardado", "Saved"),
        _ => t!("Copiado", "Copied"),
    };
    let x = body.x + PHOTO_X + photo_width(clip.w, clip.h, PHOTO_H) + 12.0;
    let line = |y: f32, h: f32| Rect::new(x, body.y + y, read.x - 4.0 - x, h);
    if let Some(why) = told.filter(|r| *r != Reading::Done) {
        // Una frase entera: ocupa el sitio de las dos líneas.
        return ui.c.text(why.words(), line(6.0, 48.0), &TextStyle::new(11.0).wrap());
    }
    ui.c.text(title, line(14.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    let size = format!("{} × {}", clip.w, clip.h);
    let small = TextStyle::new(11.5).color(palette::TEXT_DIM).tabular();
    ui.c.text(say.unwrap_or(&size), line(32.0, 14.0), &small);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_leaves_the_camera_and_lands_inside_the_notice() {
        let body = Rect::new(100.0, 0.0, 310.0, 60.0);
        let place = photo_place(body, 42.0);
        let start = photo_rect(lens(body, SCALE), place, 0.0);
        assert!((start.center().x - body.center().x).abs() < 1e-3 && start.w < 14.0);
        let end = photo_rect(lens(body, SCALE), place, 1.0);
        assert!((end.x - 114.0).abs() < 1e-3 && (end.y - 9.0).abs() < 1e-3);
        assert!((end.w - 42.0).abs() < 1e-3 && (end.h - PHOTO_H).abs() < 1e-3);
    }
}
