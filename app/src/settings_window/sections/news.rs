//! Qué hay de nuevo: lo principal en cuatro casillas de color, y el resto en
//! una lista de frases cortas (nuevo, cambiado, arreglado). Lo que tiene un
//! ajuste lleva a él. Aquí se escribe corto y en todos los idiomas; el detalle
//! está en `CHANGELOG.md`.

use super::super::controls::{Target, ICON_STEP};
use super::*;
use notchi_core::geom::palette;
use notchi_core::links::CHANGELOG_URL;
use notchi_core::mascot::Pose;

/// La versión de la que habla esta página. Una prueba falla si se sube la del
/// programa sin repasarla.
#[cfg(test)]
const FOR: &str = "0.12.0";

/// Una de las casillas.
struct Tile {
    icon: Icon,
    tint: Color,
    title: Text,
    sub: Text,
    to: To,
}

/// Una frase de la lista.
struct Item {
    icon: Icon,
    text: Text,
    to: Option<To>,
}

/// Una sección, y en ella la fila que se llama así.
type To = (Section, Option<Text>);

const TILES: [Tile; 4] = [
    Tile {
        icon: Icon::Bluetooth,
        tint: palette::BLUE,
        title: Text::new("Añada un dispositivo desde el notch", "Add a device from the notch"),
        sub: Text::new(
            "Unos auriculares, un ratón o un teclado: búsquelo y emparéjelo en la página Dispositivos.",
            "Headphones, a mouse or a keyboard: find and pair it on the Devices page.",
        ),
        to: (Section::Devices, None),
    },
    Tile {
        icon: Icon::Sliders,
        tint: palette::PURPLE,
        title: Text::new("Una configuración más sencilla", "Simpler Settings"),
        sub: Text::new(
            "Todo tiene su sitio, y cada apartado enseña lo que lleva dentro. Sus ajustes siguen igual.",
            "Everything has its place, and each entry shows what is in it. Yours stay as they are.",
        ),
        to: (Section::Pages, None),
    },
    Tile {
        icon: Icon::Battery,
        tint: palette::GREEN,
        title: Text::new("Cuántas horas le quedan", "How many hours are left"),
        sub: Text::new(
            "Brimsy mide lo que gastan sus dispositivos y dice cuánto aguantan aún.",
            "Brimsy measures how fast your devices run down, and says how long they still last.",
        ),
        to: (Section::Devices, None),
    },
    Tile {
        icon: Icon::Moon,
        tint: palette::ORANGE,
        title: Text::new("No molestar, pero bien", "A better Do not disturb"),
        sub: Text::new(
            "Los avisos de Windows también callan, y el final de un Pomodoro sí le llega, sin sonido.",
            "Windows' own notifications stay away too, and the end of a Pomodoro still reaches you, silently.",
        ),
        to: (Section::Notices, None),
    },
];

const NEW: &[Item] = &[
    Item {
        icon: Icon::Devices,
        text: Text::new("Avisos solo de dispositivos Bluetooth", "Notices for Bluetooth devices only"),
        to: Some((Section::PcNotices, Some(Text::new("Dispositivos", "Devices")))),
    },
    Item {
        icon: Icon::MoonFill,
        text: Text::new("Un dispositivo dormido lo dice", "A device that sleeps says so"),
        to: Some((Section::Devices, None)),
    },
    Item {
        icon: Icon::Music,
        text: Text::new("Su canción en el notch cerrado", "Your song in the closed notch"),
        to: Some((Section::Playing, Some(Text::new("Canción", "Song")))),
    },
    Item {
        icon: Icon::Face,
        text: Text::new("Su mascota lo representa", "Your mascot acts it out"),
        to: Some((Section::Visits, Some(Text::new("Carácter", "Character")))),
    },
    Item {
        icon: Icon::Windows,
        text: Text::new("Su barra de tareas en el notch", "Your taskbar in the notch"),
        to: Some((
            Section::Taskbar,
            Some(Text::new("Barra de tareas en el notch", "Taskbar in the notch")),
        )),
    },
    Item {
        icon: Icon::Sparkle,
        text: Text::new("Directo a su ayudante de IA", "Straight to your AI helper"),
        to: Some((Section::Agents, None)),
    },
    Item {
        icon: Icon::Folder,
        text: Text::new(
            "Arrastre un archivo y el notch lo recoge",
            "Drag a file and the notch comes to catch it",
        ),
        to: Some((Section::Shelf, Some(Text::new("Enseñar dónde soltar", "Show where to drop")))),
    },
    Item {
        icon: Icon::Battery,
        text: Text::new(
            "Cuánto le queda a la batería de su portátil",
            "How much of your laptop's battery is left",
        ),
        to: None,
    },
    Item {
        icon: Icon::Plane,
        text: Text::new("Bloq Num y el modo avión, en el notch", "Num Lock and airplane mode in the notch"),
        to: Some((Section::Huds, None)),
    },
    Item {
        icon: Icon::Timer,
        text: Text::new("Un minuto más cuando acaba el temporizador", "One more minute when a timer ends"),
        to: Some((Section::Pomodoro, None)),
    },
    Item {
        icon: Icon::Lyrics,
        text: Text::new("Brimsy habla chino simplificado", "Brimsy speaks Simplified Chinese"),
        to: Some((Section::General, Some(Text::new("Idioma", "Language")))),
    },
    Item {
        icon: Icon::Face,
        text: Text::new("Apague una sola animación de su mascota", "Switch off one animation of your mascot"),
        to: Some((Section::Visits, Some(Text::new("Carácter", "Character")))),
    },
    Item {
        icon: Icon::Search,
        text: Text::new("Busque en lo que ha copiado", "Search in what you copied"),
        to: Some((Section::Clipboard, None)),
    },
    Item {
        icon: Icon::TextScan,
        text: Text::new("Copie el texto de una imagen", "Copy the text out of a picture"),
        to: Some((
            Section::AppNotices,
            Some(Text::new("Una foto de cada recorte", "A photo of every snip")),
        )),
    },
    Item {
        icon: Icon::Monitor,
        text: Text::new("El notch le sigue a otra pantalla", "The notch follows you to another display"),
        to: Some((Section::Display, Some(Text::new("El notch está en", "The notch is on")))),
    },
    Item {
        icon: Icon::Calendar,
        text: Text::new(
            "Sus calendarios, también sin Rusty Files",
            "Your own calendars, also without Rusty Files",
        ),
        to: Some((Section::Calendar, None)),
    },
    Item {
        icon: Icon::Clock,
        text: Text::new("Un aviso antes de una cita", "A notice before an appointment"),
        to: Some((Section::Calendar, Some(Text::new("Antes de una cita", "Before an appointment")))),
    },
    Item {
        icon: Icon::Activity,
        text: Text::new("Un aviso si un ayudante está casi lleno", "A notice when a helper is nearly full"),
        to: Some((Section::AgentNotices, Some(Text::new("Avisar si está casi lleno", "Nearly full")))),
    },
    Item {
        icon: Icon::Terminal,
        text: Text::new("Sus herramientas dicen cuánto llevan", "Your own tools show how far they are"),
        to: Some((Section::Agents, Some(Text::new("Sus herramientas", "Your own tools")))),
    },
    Item {
        icon: Icon::Save,
        text: Text::new("Guarde sus ajustes en un archivo", "Save your settings to a file"),
        to: Some((Section::Backup, Some(Text::new("Archivo de ajustes", "Settings file")))),
    },
    Item {
        icon: Icon::Info,
        text: Text::new("Una visita guiada en el notch de verdad", "A tour in the real notch"),
        to: Some((Section::Help, Some(Text::new("Visita guiada", "Take the tour")))),
    },
];

const CHANGED: &[Item] = &[
    Item {
        icon: Icon::Volume,
        text: Text::new(
            "El panel de sonido enseña solo lo que usa",
            "The sound panel shows only what you use",
        ),
        to: None,
    },
    Item {
        icon: Icon::Eye,
        text: Text::new(
            "Recién instalado, una sola barra de volumen",
            "New installs show one volume bar, not two",
        ),
        to: Some((
            Section::Huds,
            Some(Text::new("Quitar la barra de volumen de Windows", "Hide Windows' volume bar")),
        )),
    },
    Item {
        icon: Icon::Info,
        text: Text::new("La ayuda, con su propio icono en cada fila", "Help has an icon on every row"),
        to: Some((Section::Help, None)),
    },
    Item {
        icon: Icon::Tray,
        text: Text::new("Las descargas van al estante de serie", "New installs put downloads on the Shelf"),
        to: Some((Section::Shelf, Some(Text::new("Descargas en el estante", "Downloads on the shelf")))),
    },
    Item {
        icon: Icon::Timer,
        text: Text::new("Una página Pomodoro más tranquila", "A calmer Pomodoro page"),
        to: Some((Section::Pomodoro, None)),
    },
    Item {
        icon: Icon::Music,
        text: Text::new("La página Música abre el reproductor", "The Music page opens your player"),
        to: None,
    },
];

const FIXED: &[Item] = &[
    Item {
        icon: Icon::Headphones,
        text: Text::new(
            "La batería de sus auriculares sale enseguida",
            "Your headphones show their battery right away",
        ),
        to: None,
    },
    Item {
        icon: Icon::Sparkle,
        text: Text::new(
            "Configuración dice por qué no va el cristal",
            "Settings says why the glass can't work",
        ),
        to: Some((Section::Appearance, None)),
    },
    Item {
        icon: Icon::Scissors,
        text: Text::new("La visita sigue justo después de un recorte", "The tour goes on right after a snip"),
        to: None,
    },
    Item {
        icon: Icon::Wifi,
        text: Text::new(
            "La página de acceso del Wi-Fi está siempre a mano",
            "The sign-in page of a Wi-Fi is always there",
        ),
        to: None,
    },
    Item {
        icon: Icon::Bell,
        text: Text::new("Muchas notificaciones se abren al momento", "Many notifications open at once"),
        to: None,
    },
    Item {
        icon: Icon::Sparkle,
        text: Text::new("Los iconos de las apps se ven nítidos", "The icons of apps are sharp"),
        to: None,
    },
    Item {
        icon: Icon::Monitor,
        text: Text::new(
            "El cristal vuelve tras una pantalla girada",
            "Glass comes back after a rotated display",
        ),
        to: None,
    },
    Item {
        icon: Icon::Mic,
        text: Text::new(
            "La tecla de micrófono del teclado se ve siempre",
            "Your keyboard's microphone key always shows",
        ),
        to: None,
    },
    Item {
        icon: Icon::Terminal,
        text: Text::new(
            "Una herramienta que acabó ya no parece ocupada",
            "A tool that is done no longer looks busy",
        ),
        to: None,
    },
];

const TABS: [(Text, &[Item]); 3] = [
    (Text::new("Nuevo", "New"), NEW),
    (Text::new("Cambiado", "Changed"), CHANGED),
    (Text::new("Arreglado", "Fixed"), FIXED),
];

const HEAD_H: f32 = 84.0;
const FACE: (f32, f32) = (84.0, 52.0);
const TILE_GAP: f32 = 12.0;
const TILE_PAD: f32 = 16.0;
const CHIP_H: f32 = 30.0;
/// Lo que ocupa a la derecha el nombre de la sección a la que se va.
const PLACE_W: f32 = 160.0;

pub(super) fn news(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &Settings) {
    head(ui, ctl, p, s);
    tiles(ui, ctl, p);
    let items = tabs(ui, ctl, p);
    let rows = p.card(ui, ctl, &vec![RowKind::Plain; items.len()]);
    for (i, (item, r)) in items.iter().zip(rows).enumerate() {
        line(ui, ctl, wid_n("news.item", i as u64), item, r);
    }
    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let title = t!("Todos los detalles", "All the details");
    let sub = t!("Lo de cada versión, en inglés, en GitHub", "Every version, on GitHub");
    if link_row(ui, ctl, wid("news.all"), rows[0], Icon::Notes, title, Some(sub), Icon::Open) {
        super::about::open_web(CHANGELOG_URL);
    }
}

/// La mascota del usuario, de fiesta, y la versión.
fn head(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &Settings) {
    let c = ctl.c();
    let r = p.free_card(ui, ctl, HEAD_H);
    let face = Rect::new(r.x + 16.0, r.center().y - FACE.1 / 2.0, FACE.0, FACE.1);
    ui.c.unthemed(|c| c.fill_rrect(face, 10.0, Color::black(1.0)));
    ui.c.clip(face);
    if s.mascot {
        let pose = Pose {
            wear: Some((notchi_core::mascot::Wear::PartyHat, 1.0)),
            ..Pose::happy()
        };
        // Algo más abajo, para que quepa el gorro.
        crate::mascot::draw_look(ui, face.offset(0.0, 6.0), pose, s.mascot_kind, s.mascot_tint);
    } else {
        ui.c.icon(Icon::Sparkle, Rect::from_center(face.center(), 22.0, 22.0), Color::white(0.95));
    }
    ui.c.unclip();
    let x = face.right() + 18.0;
    let w = r.right() - 18.0 - x;
    let title = TextStyle::new(18.0).weight(Weight::Semibold).color(c.text);
    let version = format!("Brimsy {}", env!("CARGO_PKG_VERSION"));
    ui.c.text(&version, Rect::new(x, r.center().y - 24.0, w, 26.0), &title);
    let sub = t!(
        "Lo nuevo de 0.10 a 0.12, lo principal primero. Un clic lleva a su ajuste.",
        "What 0.10 to 0.12 brought, the main things first. A click takes you to the setting."
    );
    let st = TextStyle::new(12.0).color(c.text2).wrap().top();
    ui.c.text(sub, Rect::new(x, r.center().y + 4.0, w, 34.0), &st);
}

/// Las casillas, de dos en dos.
fn tiles(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) {
    p.y += TILE_GAP;
    let w = (p.w - 2.0 * PAD - TILE_GAP) / 2.0;
    let inner = w - 2.0 * TILE_PAD;
    let c = ctl.c();
    let title = TextStyle::new(14.0).weight(Weight::Semibold).color(c.text).wrap().top();
    let sub = TextStyle::new(12.0).color(c.text2).wrap().top();
    for (n, pair) in TILES.chunks(2).enumerate() {
        // Las dos de una fila, igual de altas.
        let heads = pair.iter().map(|t| ui.c.measure(&t.title, &title, inner).1).fold(0.0, f32::max);
        let subs = pair.iter().map(|t| ui.c.measure(&t.sub, &sub, inner).1).fold(0.0, f32::max);
        let h = TILE_PAD + 24.0 + 10.0 + heads + 4.0 + subs + 10.0 + 18.0 + TILE_PAD - 2.0;
        for (i, t) in pair.iter().enumerate() {
            let r = Rect::new(p.x + PAD + i as f32 * (w + TILE_GAP), p.y, w, h);
            let id = wid_n("news.tile", (n * 2 + i) as u64);
            let over = go_on_click(ui, ctl, id, r, &t.to);
            // En una ventana clara, el icono algo más oscuro.
            let ink = if c.text.r < 0.5 {
                Color::lerp(t.tint, Color::black(1.0), 0.28)
            } else {
                t.tint
            };
            ui.c.fill_rrect(r, 12.0, t.tint.with_alpha(0.14 + 0.08 * over));
            ui.c.stroke_rrect(r.inset(0.5, 0.5), 11.5, ink.with_alpha(0.30 + 0.35 * over), 1.0);
            let sign = Rect::new(r.x + TILE_PAD, r.y + TILE_PAD, 24.0, 24.0);
            ui.c.icon(t.icon, sign, ink);
            // La cara sola son dos ojos: con su cabeza pesa lo que los demás.
            if t.icon == Icon::Face {
                ui.c.stroke_rrect(sign.inset(1.5, 2.5), 7.0, ink, 1.8);
            }
            let mut y = r.y + TILE_PAD + 34.0;
            ui.c.text(&t.title, Rect::new(r.x + TILE_PAD, y, inner, heads + 2.0), &title);
            y += heads + 4.0;
            ui.c.text(&t.sub, Rect::new(r.x + TILE_PAD, y, inner, subs + 2.0), &sub);
            let at = Rect::new(r.x + TILE_PAD, r.bottom() - TILE_PAD - 16.0, inner, 18.0);
            let st = TextStyle::new(12.0).weight(Weight::Semibold).color(c.text);
            let place = sidebar::name_from_afar(t.to.0);
            ui.c.text(place, at, &st);
            let end = at.x + ui.c.measure(place, &st, inner).0 + 5.0 + 3.0 * over;
            ui.c.icon(Icon::ChevronRight, Rect::new(end, at.center().y - 6.0, 12.0, 12.0), c.text);
        }
        p.y += h + if n == 0 { TILE_GAP } else { HEADER_GAP };
    }
}

/// Nuevo, cambiado y arreglado, con cuántos hay; devuelve los del elegido.
fn tabs(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) -> &'static [Item] {
    let c = ctl.c();
    let mut x = p.x + PAD;
    for (i, (name, items)) in TABS.iter().enumerate() {
        let on = ctl.news == i;
        let st = TextStyle::new(13.0).weight(if on { Weight::Semibold } else { Weight::Regular });
        let text = format!("{}  {}", &**name, items.len());
        let w = ui.c.measure(&text, &st, 300.0).0 + 28.0;
        let r = Rect::new(x, p.y, w, CHIP_H);
        let resp = ui.interact(wid_n("news.tab", i as u64), r, CursorKind::Hand);
        let (_, key) = ctl.focus(r, CHIP_H / 2.0);
        if resp.clicked || key == Some(super::super::controls::CtlKey::Activate) {
            ctl.news = i;
            ui.request_repaint();
        }
        let (fill, ink) = match on {
            true => (c.selected, c.accent_text),
            false if resp.hovered => (c.border, c.text),
            false => (c.hover, c.text),
        };
        ui.c.fill_rrect(r, CHIP_H / 2.0, fill);
        ui.c.text(&text, r, &st.color(ink).center());
        x += w + 8.0;
    }
    p.y += CHIP_H + NOTE_DOWN;
    p.last = Last::Nothing;
    TABS[ctl.news.min(TABS.len() - 1)].1
}

/// Una frase, con la sección a la que lleva a la derecha.
fn line(ui: &mut Ui, ctl: &mut Ctl, id: crate::ui::WidgetId, item: &Item, r: Rect) {
    let c = ctl.c();
    let over = item.to.as_ref().map(|to| (go_on_click(ui, ctl, id, r, to), to.0));
    if let Some((over, _)) = over {
        ui.c.fill_rrect(r, notchi_core::settings_layout::CARD_R, c.hover.mul_alpha(over));
    }
    let slot = row(
        ui,
        r,
        Some((item.icon, c.text)),
        &item.text,
        None,
        if over.is_some() { PLACE_W } else { 0.0 },
        c,
    );
    if let Some((over, to)) = over {
        let st = TextStyle::new(13.0).color(Color::lerp(c.text2, c.text, over));
        let icon = Rect::new(slot.right() - 12.0, slot.center().y - 6.0, 12.0, 12.0);
        let text = Rect::new(slot.x - ICON_STEP, slot.y, slot.w - 18.0 + ICON_STEP, slot.h);
        ui.c.text(sidebar::name_from_afar(to), text, &st.right());
        ui.c.icon(Icon::ChevronRight, icon, Color::lerp(c.text2, c.text, over));
    }
}

/// Un clic en `r` lleva al ajuste. Devuelve cuánto está bajo el puntero.
fn go_on_click(ui: &mut Ui, ctl: &mut Ctl, id: crate::ui::WidgetId, r: Rect, to: &To) -> f32 {
    let resp = ui.interact(id, r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, 10.0);
    if resp.clicked || key == Some(super::super::controls::CtlKey::Activate) {
        ctl.find = Some(Target {
            section: to.0,
            row: to.1.map(Text::get),
        });
    }
    ui.ease(id, 0.0, if resp.hovered { 1.0 } else { 0.0 }, 0.12)
}

/// Todas las filas a las que se lleva desde aquí.
#[cfg(test)]
pub(in crate::settings_window) fn targets() -> Vec<Target> {
    let lists = TABS.iter().flat_map(|(_, items)| items.iter()).filter_map(|i| i.to.as_ref());
    TILES
        .iter()
        .map(|t| &t.to)
        .chain(lists)
        .map(|(section, row)| Target {
            section: *section,
            row: row.map(Text::get),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_talks_about_this_version() {
        assert_eq!(
            FOR,
            env!("CARGO_PKG_VERSION"),
            "versión nueva: repase las casillas y la lista, y ponga aquí su número"
        );
    }

    /// Lo que Windows enseña en las propiedades del archivo.
    #[test]
    fn the_file_says_this_version_everywhere() {
        let v = env!("CARGO_PKG_VERSION");
        let rc = include_str!("../../../res/brimsy.rc");
        let commas = format!("{},0", v.replace('.', ","));
        assert!(rc.contains(&format!("\nFILEVERSION {commas}")), "FILEVERSION");
        assert!(rc.contains(&format!("\nPRODUCTVERSION {commas}")), "PRODUCTVERSION");
        assert_eq!(rc.matches(&format!("\"{v}\\0\"")).count(), 2, "FileVersion y ProductVersion");
        assert!(include_str!("../../../res/brimsy.manifest").contains(&format!("version=\"{v}.0\"")));
    }
}
