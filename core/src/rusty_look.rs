//! El aspecto de Rusty Files como lo cuenta a sus complementos: `look.json`,
//! en la carpeta de los complementos (su `docs/addons.md`). Lo escribe entero
//! cada vez que cambia algo. Aquí solo se lee: lo que falta o no se entiende
//! se ignora, y un color que no se leería no se usa.

use crate::geom::Color;
use crate::rusty_skin::{parse_hex, HyperGlass};
use crate::settings_theme::contrast;

/// Los colores de su ventana, ya opacos los fondos: los suyos dejan ver el
/// material de detrás, que aquí no está.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub window: Color,
    pub sidebar: Color,
    pub card: Color,
    pub text: Color,
    pub text2: Color,
    pub border: Color,
    pub divider: Color,
    pub hover: Color,
    pub accent_text: Color,
    /// La ventana y la tarjeta como las da él, con su alfa: van sobre el
    /// material.
    pub window_see: Color,
    pub card_see: Color,
    /// Lo que él pone encima de la ventana, bajo el contenido.
    pub content_see: Option<Color>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RustyLook {
    pub dark: bool,
    /// El idioma en que está, ya resuelto (nunca `system`).
    pub language: Option<String>,
    pub accent: Option<u32>,
    pub font: Option<String>,
    /// El tamaño del texto respecto al normal: 1.0 es el de siempre.
    pub text: f32,
    /// `mica`, `mica_alt`, `acrylic`, `solid` o `glass`.
    pub material: String,
    pub glass: HyperGlass,
    pub colors: Option<Colors>,
}

/// `#RRGGBB` o `#RRGGBBAA`, con su alfa.
fn color(text: &str) -> Option<Color> {
    let c = Color::hex(parse_hex(text)?);
    let t = text.trim().trim_start_matches('#');
    let alpha = if t.len() == 8 { u8::from_str_radix(&t[6..], 16).ok()? } else { 255 };
    Some(c.with_alpha(f32::from(alpha) / 255.0))
}

/// `c` sobre `under`, opaco.
fn over(c: Color, under: Color) -> Color {
    Color::lerp(under, c.with_alpha(1.0), c.a).with_alpha(1.0)
}

/// Los colores, o `None` si falta alguno o su texto no se leería.
fn colors(v: &serde_json::Value, dark: bool, accent: Option<u32>) -> Option<Colors> {
    let get = |k: &str| color(v.get(k)?.as_str()?);
    // Lo que hay detrás de un fondo translúcido: Mica, a ojo.
    let behind = Color::hex(if dark { 0x202020 } else { 0xF3F3F3 });
    let window = over(get("window")?, behind);
    let mut c = Colors {
        window,
        sidebar: over(get("sidebar")?, window),
        card: over(get("card")?, window),
        text: get("text")?,
        text2: get("text_secondary")?,
        border: get("border")?,
        divider: get("divider")?,
        hover: get("hover")?,
        accent_text: get("accent_text")?,
        window_see: get("window")?,
        card_see: get("card")?,
        content_see: get("content"),
    };
    let reads = |fg: Color, min: f32| [c.window, c.sidebar, c.card].iter().all(|bg| contrast(fg, *bg) >= min);
    if !reads(c.text, 4.5) || !reads(c.text2, 3.0) {
        return None;
    }
    let on = Color::hex(accent?);
    if contrast(c.accent_text, on) < 3.0 {
        let (black, white) = (Color::black(0.9), Color::white(1.0));
        c.accent_text = if contrast(black, on) > contrast(white, on) { black } else { white };
    }
    Some(c)
}

/// Lee `look.json`. `None` si no es un aspecto: sin `theme` no hay nada que
/// seguir.
pub fn parse(text: &str) -> Option<RustyLook> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let word = |k: &str| v.get(k)?.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let dark = crate::addon::theme_is_dark(&word("theme")?)?;
    let glass = |k: &str| v.get("glass")?.get(k)?.as_u64().map(|n| n.min(100) as u8);
    let accent = word("accent").and_then(|a| parse_hex(&a));
    let percent = v.get("text_percent").and_then(serde_json::Value::as_f64).unwrap_or(100.0);
    Some(RustyLook {
        dark,
        language: word("language"),
        accent,
        font: word("font").filter(|f| f.len() <= 100),
        text: (percent as f32 / 100.0).clamp(0.8, 1.3),
        material: word("material").unwrap_or_else(|| "mica".into()),
        glass: HyperGlass {
            frost: glass("frost"),
            tint: glass("tint"),
            refraction: glass("refraction"),
            saturation: glass("saturation"),
            surface: glass("surface"),
        },
        colors: v.get("colors").and_then(|c| colors(c, dark, accent)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El ejemplo de `docs/addons.md`.
    pub const DARK: &str = r##"{"version":1,"theme":"dark","theme_setting":"system","language":"en","accent":"#29F7FF",
        "font":"Segoe UI Variable Text","text_percent":112,"material":"glass",
        "glass":{"frost":50,"tint":40,"refraction":30,"saturation":20,"surface":50},
        "colors":{"window":"#20202066","sidebar":"#00000000","content":"#14141473","card":"#2C2C2C","text":"#FFFFFFF0",
        "text_secondary":"#FFFFFFB3","text_tertiary":"#FFFFFF75","border":"#FFFFFF14","divider":"#FFFFFF12",
        "accent":"#29F7FF","accent_text":"#000000E6","hover":"#FFFFFF0F","pressed":"#FFFFFF1A","selection":"#FFFFFF16",
        "danger":"#FF99A4"}}"##;

    #[test]
    fn the_documented_example_reads_whole() {
        let l = parse(DARK).unwrap();
        assert!(l.dark);
        assert_eq!((l.accent, l.text, l.material.as_str()), (Some(0x29F7FF), 1.12, "glass"));
        assert_eq!(l.font.as_deref(), Some("Segoe UI Variable Text"));
        assert_eq!(l.language.as_deref(), Some("en"));
        assert_eq!((l.glass.frost, l.glass.saturation, l.glass.surface), (Some(50), Some(20), Some(50)));
        let c = l.colors.unwrap();
        assert_eq!(c.window, Color::hex(0x202020), "translúcido, sobre lo de detrás");
        assert_eq!(c.sidebar, c.window, "transparente es la ventana");
        assert_eq!(c.card, Color::hex(0x2C2C2C));
        assert!((c.text2.a - 0.70).abs() < 0.01);
        assert!((c.content_see.unwrap().a - 0.45).abs() < 0.01);
    }

    #[test]
    fn black_is_dark_and_unknown_fields_do_not_matter() {
        let l = parse(r#"{"theme":"black","new":{"a":1}}"#).unwrap();
        assert!(l.dark && l.colors.is_none() && l.font.is_none());
        assert_eq!((l.text, l.material.as_str()), (1.0, "mica"));
    }

    #[test]
    fn what_is_not_a_look_is_none() {
        for t in ["", "{", "[]", "{}", r#"{"theme":3}"#, r#"{"theme":"system"}"#] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn text_nobody_could_read_leaves_the_colours_out() {
        let bad = DARK.replace("\"text\":\"#FFFFFFF0\"", "\"text\":\"#303030\"");
        let l = parse(&bad).unwrap();
        assert!(l.colors.is_none() && l.dark);
        assert!(parse(&DARK.replace("\"card\":\"#2C2C2C\"", "\"card\":\"rojo\""))
            .unwrap()
            .colors
            .is_none());
    }

    #[test]
    fn the_knob_is_seen_on_the_accent() {
        let l = parse(&DARK.replace("\"accent_text\":\"#000000E6\"", "\"accent_text\":\"#FFFFFF\"")).unwrap();
        assert_eq!(l.colors.unwrap().accent_text, Color::black(0.9));
    }

    #[test]
    fn a_wild_text_size_is_held() {
        for (p, want) in [("9000", 1.3), ("1", 0.8), ("-5", 0.8), ("\"x\"", 1.0)] {
            assert_eq!(parse(&DARK.replace("112", p)).unwrap().text, want, "{p}");
        }
    }
}
