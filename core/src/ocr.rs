//! Leer el texto de una imagen: a qué tamaño se le da al motor de Windows y
//! cómo se juntan las líneas que encuentra. El motor es de la app.

/// Hasta tantos píxeles, una imagen es pequeña: un recorte de unas líneas, con
/// la letra al tamaño de la pantalla, se lee mejor al doble.
const SMALL_PX: u64 = 1_000_000;

/// El tamaño con el que se lee una imagen de `w`×`h`, si el motor admite lados
/// de hasta `max`: el doble si es pequeña y cabe; encogida, con su forma, si no
/// cabe; si no, el suyo.
pub fn read_size(w: u32, h: u32, max: u32) -> (u32, u32) {
    let (w, h, max) = (w.max(1), h.max(1), max.max(1));
    let side = w.max(h);
    if side > max {
        let fit = |v: u32| ((v as u64 * max as u64 / side as u64) as u32).max(1);
        return (fit(w), fit(h));
    }
    let small = w as u64 * h as u64 <= SMALL_PX;
    if small && side <= max / 2 {
        return (w * 2, h * 2);
    }
    (w, h)
}

/// Las líneas leídas, una debajo de otra como las espera cualquier programa de
/// Windows. `None` si no hay ningún texto.
pub fn join_lines<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> Option<String> {
    let lines: Vec<String> = lines
        .into_iter()
        .map(|l| without_gaps(l.as_ref().trim()))
        .filter(|l| !l.is_empty())
        .collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

/// El motor separa con espacios cada signo chino o japonés, que se escriben
/// seguidos.
fn without_gaps(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let between = c == ' ' && out.chars().next_back().is_some_and(is_solid) && chars.peek().copied().is_some_and(is_solid);
        if !between {
            out.push(c);
        }
    }
    out
}

/// Signos que van sin espacios: chinos, kana y su puntuación. El coreano sí
/// los lleva.
fn is_solid(c: char) -> bool {
    matches!(c, '\u{3001}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_snip_is_read_at_twice_its_size() {
        assert_eq!(read_size(300, 40, 10_000), (600, 80));
        assert_eq!(read_size(1920, 1080, 10_000), (1920, 1080), "una pantalla entera ya no es pequeña");
        assert_eq!(read_size(1500, 40, 2600), (1500, 40), "al doble no cabría");
        assert_eq!(read_size(1300, 40, 2600), (2600, 80), "justo cabe");
    }

    #[test]
    fn a_large_picture_shrinks_and_keeps_its_shape() {
        assert_eq!(read_size(3840, 2160, 2600), (2600, 1462));
        assert_eq!(read_size(2160, 3840, 2600), (1462, 2600));
        assert_eq!(read_size(2600, 2600, 2600), (2600, 2600));
        assert_eq!(read_size(16_000, 2, 2600), (2600, 1), "ningún lado se queda en nada");
        assert_eq!(read_size(0, 0, 0), (1, 1));
    }

    #[test]
    fn lines_stay_lines() {
        assert_eq!(
            join_lines(["Hello world ", "", "  second"]).as_deref(),
            Some("Hello world\r\nsecond")
        );
        assert_eq!(join_lines(["one"]).as_deref(), Some("one"));
        assert_eq!(join_lines(["", "  "]), None);
        assert_eq!(join_lines(Vec::<String>::new()), None);
    }

    #[test]
    fn chinese_and_japanese_lose_the_gaps_between_signs() {
        assert_eq!(join_lines(["日 本 語 の テ キ ス ト"]).as_deref(), Some("日本語のテキスト"));
        assert_eq!(join_lines(["版 本 2 beta 版"]).as_deref(), Some("版本 2 beta 版"));
        assert_eq!(join_lines(["한국 어"]).as_deref(), Some("한국 어"));
    }
}
