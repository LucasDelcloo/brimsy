//! El historial del portapapeles (spec
//! `superpowers/specs/2026-12-21-rustyfiles-portapapeles-design.md`, 3; D142).
//!
//! Textos e imágenes, cada uno en su lista. Las entradas fijadas no salen al llenarse la lista ni al
//! vaciarla. Vive en memoria; con "Guardar el historial" se escribe en
//! `clipboard.json`, aparte de `data.json`. De una imagen aquí solo está la
//! ficha: sus píxeles son un PNG en la carpeta de la caché (`name`).

use serde::{Deserialize, Serialize};

/// Como mucho tantas entradas sin fijar.
pub const MAX_ITEMS: usize = 50;
/// Como mucho tantas fijadas.
pub const MAX_PINNED: usize = 20;
/// Como mucho tantos caracteres por entrada (lo que pase se corta).
pub const MAX_CHARS: usize = 16_000;
/// Como mucho tantos caracteres en la línea que se ve.
pub const LINE_CHARS: usize = 120;
/// Como mucho tantas imágenes sin fijar, y tantas fijadas.
pub const MAX_IMAGES: usize = 30;
pub const MAX_PINNED_IMAGES: usize = 10;
/// La versión de `clipboard.json`.
pub const VERSION: u32 = 1;

/// Una entrada.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub text: String,
    /// Cuándo se copió por última vez (segundos Unix).
    pub at: i64,
    #[serde(default)]
    pub pinned: bool,
    /// La línea que se ve (`line_of(text)`); no se guarda.
    #[serde(skip)]
    pub line: String,
}

/// Una imagen copiada: una captura, una foto del navegador…
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipImage {
    pub id: u64,
    pub at: i64,
    #[serde(default)]
    pub pinned: bool,
    pub w: u32,
    pub h: u32,
    /// La huella de sus píxeles: la misma imagen no entra dos veces.
    pub hash: u64,
    /// Su PNG, dentro de la carpeta de las imágenes. Es el nombre que se ve al
    /// arrastrarla o pegarla en otro sitio.
    pub name: String,
}

/// Si `name` es un PNG de la propia carpeta: nada leído de disco puede
/// señalar a otra parte.
pub fn is_image_name(name: &str) -> bool {
    let stem = name.strip_suffix(".png").unwrap_or("");
    !stem.is_empty() && name.chars().count() <= 100 && !name.contains(|c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

/// El nombre de una imagen copiada en ese momento.
pub fn image_name(at: crate::datetime::LocalDateTime) -> String {
    format!(
        "{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}",
        crate::t!("Imagen", "Image"),
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        at.second
    )
}

/// La huella (FNV-1a de 64 bits, de ocho en ocho bytes) de una imagen.
pub fn image_hash(w: u32, h: u32, pixels: &[u8]) -> u64 {
    let mut x = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |v: u64| {
        x = (x ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        // Sin esto, los bits altos de cada bloque no bajarían nunca.
        x ^= x >> 32;
    };
    mix((w as u64) << 32 | h as u64);
    let (blocks, rest) = pixels.as_chunks::<8>();
    for b in blocks {
        mix(u64::from_le_bytes(*b));
    }
    for b in rest {
        mix(*b as u64);
    }
    x
}

/// El historial: la entrada más nueva primero.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipHistory {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub items: Vec<Clip>,
    #[serde(default)]
    pub images: Vec<ClipImage>,
    #[serde(default)]
    pub next_id: u64,
}

impl Default for ClipHistory {
    fn default() -> Self {
        Self {
            version: VERSION,
            items: Vec::new(),
            images: Vec::new(),
            next_id: 1,
        }
    }
}

/// El texto de una entrada en una línea: los espacios y saltos seguidos se
/// juntan en uno, sin los de los bordes, y cortada con "…".
pub fn line_of(text: &str) -> String {
    let mut out = String::new();
    let mut n = 0usize;
    let mut cut = false;
    for word in text.split_whitespace() {
        for ch in (!out.is_empty()).then_some(' ').into_iter().chain(word.chars()) {
            if n == LINE_CHARS {
                cut = true;
                break;
            }
            out.push(ch);
            n += 1;
        }
        if cut {
            break;
        }
    }
    if cut {
        out.pop();
        out.push('…');
    }
    out
}

/// Lo que se guarda de un texto copiado: cortado a `MAX_CHARS` caracteres, o
/// `None` si está vacío o solo son espacios.
pub fn keepable(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    Some(match text.char_indices().nth(MAX_CHARS) {
        Some((at, _)) => text[..at].to_string(),
        None => text.to_string(),
    })
}

impl ClipHistory {
    /// Apunta un texto copiado en `now`. Uno que ya está sube arriba (con su
    /// chincheta). Devuelve su id, o `None` si no se guarda (vacío).
    pub fn add(&mut self, text: &str, now: i64) -> Option<u64> {
        let text = keepable(text)?;
        if let Some(pos) = self.items.iter().position(|c| c.text == text) {
            let mut clip = self.items.remove(pos);
            clip.at = now;
            let id = clip.id;
            self.items.insert(0, clip);
            return Some(id);
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let line = line_of(&text);
        self.items.insert(
            0,
            Clip {
                id,
                text,
                at: now,
                pinned: false,
                line,
            },
        );
        self.trim();
        Some(id)
    }

    /// Acota las no fijadas a `MAX_ITEMS` y las fijadas a `MAX_PINNED` (las
    /// de más, las más viejas, se sueltan).
    fn trim(&mut self) {
        let mut pinned = 0;
        for c in self.items.iter_mut() {
            if c.pinned {
                pinned += 1;
                if pinned > MAX_PINNED {
                    c.pinned = false;
                }
            }
        }
        let mut loose = 0;
        self.items.retain(|c| {
            if c.pinned {
                return true;
            }
            loose += 1;
            loose <= MAX_ITEMS
        });
    }

    pub fn get(&self, id: u64) -> Option<&Clip> {
        self.items.iter().find(|c| c.id == id)
    }

    /// Fija o suelta una entrada. `false` si no está o si ya hay
    /// `MAX_PINNED` fijadas.
    pub fn set_pinned(&mut self, id: u64, pinned: bool) -> bool {
        let full = self.pinned_count() >= MAX_PINNED;
        match self.items.iter_mut().find(|c| c.id == id) {
            Some(c) if c.pinned == pinned => true,
            Some(_) if pinned && full => false,
            Some(c) => {
                c.pinned = pinned;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|c| c.id != id);
    }

    /// Quita las no fijadas.
    pub fn clear_unpinned(&mut self) {
        self.items.retain(|c| c.pinned);
    }

    pub fn pinned_count(&self) -> usize {
        self.items.iter().filter(|c| c.pinned).count()
    }

    /// Las entradas en el orden de la página: las fijadas arriba, después el
    /// resto; dentro de cada grupo, la más nueva primero. Sin reservar.
    pub fn ordered(&self) -> impl Iterator<Item = &Clip> {
        self.items
            .iter()
            .filter(|c| c.pinned)
            .chain(self.items.iter().filter(|c| !c.pinned))
    }

    /// Apunta una imagen copiada en `now`. Una que ya está sube arriba (con su
    /// chincheta) y conserva su archivo. Devuelve su id.
    pub fn add_image(&mut self, w: u32, h: u32, hash: u64, name: &str, now: i64) -> u64 {
        if let Some(pos) = self.images.iter().position(|c| c.hash == hash) {
            let mut clip = self.images.remove(pos);
            clip.at = now;
            let id = clip.id;
            self.images.insert(0, clip);
            return id;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.images.insert(
            0,
            ClipImage {
                id,
                at: now,
                pinned: false,
                w,
                h,
                hash,
                name: name.to_string(),
            },
        );
        self.trim_images();
        id
    }

    fn trim_images(&mut self) {
        let (mut pinned, mut loose) = (0, 0);
        self.images.retain_mut(|c| {
            if c.pinned {
                pinned += 1;
                c.pinned = pinned <= MAX_PINNED_IMAGES;
            }
            if !c.pinned {
                loose += 1;
            }
            c.pinned || loose <= MAX_IMAGES
        });
    }

    pub fn image(&self, id: u64) -> Option<&ClipImage> {
        self.images.iter().find(|c| c.id == id)
    }

    /// Fija o suelta una imagen. `false` si no está o si ya hay
    /// `MAX_PINNED_IMAGES` fijadas.
    pub fn set_image_pinned(&mut self, id: u64, pinned: bool) -> bool {
        let full = self.images.iter().filter(|c| c.pinned && c.id != id).count() >= MAX_PINNED_IMAGES;
        match self.images.iter_mut().find(|c| c.id == id) {
            Some(_) if pinned && full => false,
            Some(c) => {
                c.pinned = pinned;
                true
            }
            None => false,
        }
    }

    pub fn remove_images(&mut self, ids: &[u64]) {
        self.images.retain(|c| !ids.contains(&c.id));
    }

    /// Quita las imágenes sin fijar.
    pub fn clear_images(&mut self) {
        self.images.retain(|c| c.pinned);
    }

    /// Las imágenes en el orden de la página, como `ordered`.
    pub fn ordered_images(&self) -> impl Iterator<Item = &ClipImage> {
        self.images
            .iter()
            .filter(|c| c.pinned)
            .chain(self.images.iter().filter(|c| !c.pinned))
    }

    /// Repara lo leído de disco: quita vacías y repetidas, corta textos,
    /// acota cuántas hay, rehace las líneas y los ids repetidos o a 0.
    pub fn sanitize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        let mut next = self.next_id.max(1);
        for c in &self.items {
            next = next.max(c.id.saturating_add(1));
        }
        self.items.retain_mut(|c| {
            let Some(text) = keepable(&c.text) else { return false };
            if !seen.insert(text.clone()) {
                return false;
            }
            c.text = text;
            c.line = line_of(&c.text);
            if c.id == 0 || !ids.insert(c.id) {
                c.id = next;
                next += 1;
                ids.insert(c.id);
            }
            true
        });
        let mut seen = std::collections::HashSet::new();
        for c in &self.images {
            next = next.max(c.id.saturating_add(1));
        }
        self.images.retain_mut(|c| {
            if c.w == 0 || c.h == 0 || !is_image_name(&c.name) || !seen.insert(c.hash) {
                return false;
            }
            if c.id == 0 || !ids.insert(c.id) {
                c.id = next;
                next += 1;
                ids.insert(c.id);
            }
            true
        });
        self.next_id = next;
        self.version = VERSION;
        self.trim();
        self.trim_images();
    }
}

/// Cuánto hace que se copió, para la columna de la derecha: "ahora", "5 min",
/// "2 h", "ayer", "3 d" ("now" y "yesterday" en inglés).
pub fn age_label(now: i64, at: i64) -> String {
    let secs = (now - at).max(0);
    match secs {
        s if s < 60 => crate::t!("ahora", "now").to_string(),
        s if s < 3600 => format!("{} min", s / 60),
        s if s < 86_400 => format!("{} h", s / 3600),
        s if s < 2 * 86_400 => crate::t!("ayer", "yesterday").to_string(),
        s => format!("{} d", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_collapse_whitespace_and_are_cut() {
        assert_eq!(line_of("  hola\n\n  mundo\t!  "), "hola mundo !");
        let long = "a".repeat(LINE_CHARS + 10);
        let l = line_of(&long);
        assert_eq!(l.chars().count(), LINE_CHARS);
        assert!(l.ends_with('…'));
        assert_eq!(line_of(&"é".repeat(LINE_CHARS)), "é".repeat(LINE_CHARS), "justo cabe: sin cortar");
    }

    #[test]
    fn blank_text_is_not_kept_and_long_text_is_cut() {
        assert_eq!(keepable(""), None);
        assert_eq!(keepable(" \r\n\t "), None);
        assert_eq!(keepable("x").as_deref(), Some("x"));
        assert_eq!(keepable(" x ").as_deref(), Some(" x "), "se guarda tal cual se copió");
        let big = "ñ".repeat(MAX_CHARS + 5);
        assert_eq!(keepable(&big).unwrap().chars().count(), MAX_CHARS);
    }

    #[test]
    fn newest_first_and_no_repeats() {
        let mut h = ClipHistory::default();
        let a = h.add("uno", 10).unwrap();
        let b = h.add("dos", 20).unwrap();
        assert_ne!(a, b);
        assert_eq!(h.items[0].text, "dos");
        assert_eq!(h.items[0].line, "dos");
        assert_eq!(h.add("uno", 30), Some(a), "el repetido conserva su id");
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[0].text, "uno");
        assert_eq!(h.items[0].at, 30);
        assert_eq!(h.add("   ", 40), None);
        assert_eq!(h.items.len(), 2);
    }

    #[test]
    fn a_full_list_drops_the_oldest_unpinned() {
        let mut h = ClipHistory::default();
        let first = h.add("primero", 0).unwrap();
        assert!(h.set_pinned(first, true));
        let second = h.add("segundo", 1).unwrap();
        for i in 0..MAX_ITEMS {
            h.add(&format!("t{i}"), 2 + i as i64);
        }
        assert!(h.get(first).is_some(), "la fijada se queda");
        assert!(h.get(second).is_none(), "la más vieja sin fijar sale");
        assert_eq!(h.items.iter().filter(|c| !c.pinned).count(), MAX_ITEMS);
    }

    #[test]
    fn a_repeated_pinned_copy_stays_pinned() {
        let mut h = ClipHistory::default();
        let id = h.add("fija", 0).unwrap();
        h.set_pinned(id, true);
        h.add("otra", 1);
        h.add("fija", 2);
        assert!(h.get(id).unwrap().pinned);
    }

    #[test]
    fn pins_have_a_limit() {
        let mut h = ClipHistory::default();
        let ids: Vec<u64> = (0..=MAX_PINNED).map(|i| h.add(&format!("p{i}"), i as i64).unwrap()).collect();
        for id in &ids[..MAX_PINNED] {
            assert!(h.set_pinned(*id, true));
        }
        assert!(!h.set_pinned(ids[MAX_PINNED], true), "ya hay MAX_PINNED");
        assert!(h.set_pinned(ids[0], false));
        assert!(h.set_pinned(ids[MAX_PINNED], true));
        assert!(!h.set_pinned(999, true), "una que no está");
    }

    #[test]
    fn pinned_come_first_in_the_page() {
        let mut h = ClipHistory::default();
        let a = h.add("a", 0).unwrap();
        h.add("b", 1);
        h.add("c", 2);
        h.set_pinned(a, true);
        let order: Vec<&str> = h.ordered().map(|c| c.text.as_str()).collect();
        assert_eq!(order, ["a", "c", "b"]);
    }

    #[test]
    fn clearing_keeps_the_pinned() {
        let mut h = ClipHistory::default();
        let a = h.add("a", 0).unwrap();
        h.add("b", 1);
        h.set_pinned(a, true);
        h.clear_unpinned();
        assert_eq!(h.items.len(), 1);
        h.remove(a);
        assert!(h.items.is_empty());
    }

    #[test]
    fn what_is_read_from_disk_is_repaired() {
        let json = r#"{"version":1,"next_id":2,"items":[
            {"id":1,"text":"hola\nmundo","at":5,"pinned":true},
            {"id":1,"text":"otra","at":4},
            {"id":0,"text":"  ","at":3},
            {"id":7,"text":"hola\nmundo","at":2}
        ]}"#;
        let mut h: ClipHistory = serde_json::from_str(json).unwrap();
        h.sanitize();
        let texts: Vec<&str> = h.items.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["hola\nmundo", "otra"], "sin vacías ni repetidas");
        assert_eq!(h.items[0].line, "hola mundo");
        assert_ne!(h.items[0].id, h.items[1].id, "ids sin repetir");
        assert!(h.items.iter().all(|c| c.id != 0 && c.id < h.next_id));
        let id = h.add("nueva", 9).unwrap();
        assert_eq!(h.items.iter().filter(|c| c.id == id).count(), 1);
    }

    #[test]
    fn too_many_on_disk_are_trimmed() {
        let mut h = ClipHistory::default();
        for i in 0..(MAX_ITEMS + MAX_PINNED + 10) {
            h.items.push(Clip {
                id: i as u64 + 1,
                text: format!("t{i}"),
                at: 0,
                pinned: i < MAX_PINNED + 5,
                line: String::new(),
            });
        }
        h.sanitize();
        assert_eq!(h.pinned_count(), MAX_PINNED);
        assert!(h.items.iter().filter(|c| !c.pinned).count() <= MAX_ITEMS);
    }

    #[test]
    fn images_have_their_own_list_and_do_not_repeat() {
        let mut h = ClipHistory::default();
        h.add("texto", 1);
        let a = h.add_image(10, 5, 7, "a.png", 2);
        let b = h.add_image(10, 5, 8, "b.png", 3);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.add_image(10, 5, 7, "c.png", 4), a, "la misma sube arriba");
        assert_eq!(h.images[0].name, "a.png", "con su archivo de siempre");
        assert_eq!(h.images.iter().map(|c| c.id).collect::<Vec<_>>(), [a, b]);
        assert!(h.set_image_pinned(b, true));
        assert_eq!(h.ordered_images().next().unwrap().id, b);
        h.clear_unpinned();
        assert_eq!(h.images.len(), 2, "vaciar los textos no toca las imágenes");
        h.clear_images();
        assert_eq!(h.images.len(), 1);
        h.remove_images(&[b]);
        assert!(h.images.is_empty());
    }

    #[test]
    fn a_full_list_of_images_drops_the_oldest_unpinned() {
        let mut h = ClipHistory::default();
        let first = h.add_image(1, 1, 1000, "x.png", 0);
        h.set_image_pinned(first, true);
        for i in 0..MAX_IMAGES as u64 + 3 {
            h.add_image(1, 1, i, "x.png", 1);
        }
        assert_eq!(h.images.len(), MAX_IMAGES + 1);
        assert!(h.image(first).is_some());
        let ids: Vec<u64> = h.images.iter().map(|c| c.id).take(MAX_PINNED_IMAGES).collect();
        assert_eq!(ids.iter().filter(|i| h.set_image_pinned(**i, true)).count(), MAX_PINNED_IMAGES - 1);
    }

    #[test]
    fn images_read_from_disk_are_repaired() {
        let json = r#"{"next_id":1,"items":[{"id":3,"text":"a","at":1}],"images":[
            {"id":3,"at":1,"w":2,"h":2,"hash":5,"name":"a.png"},{"id":4,"at":1,"w":2,"h":2,"hash":5,"name":"b.png"},
            {"id":5,"at":1,"w":0,"h":2,"hash":6,"name":"c.png"},{"id":6,"at":1,"w":2,"h":2,"hash":7,"name":"..\\\\x.png"}]}"#;
        let mut h: ClipHistory = serde_json::from_str(json).unwrap();
        h.sanitize();
        assert_eq!(h.images.len(), 1);
        assert_ne!(h.images[0].id, h.items[0].id, "un id es de una sola entrada");
        assert!(is_image_name("Image 2026-12-25 22.03.12 (2).png"));
        for bad in ["", ".png", "a.txt", "..\\a.png", "a/b.png", "C:a.png", "a\n.png"] {
            assert!(!is_image_name(bad), "{bad:?}");
        }
        let old: ClipHistory = serde_json::from_str(r#"{"items":[]}"#).unwrap();
        assert!(old.images.is_empty(), "un archivo de antes de las imágenes");
    }

    #[test]
    fn the_hash_sees_every_pixel_and_the_shape() {
        let px = vec![9u8; 4 * 4 * 3];
        let base = image_hash(4, 3, &px);
        assert_ne!(base, image_hash(3, 4, &px));
        for i in 0..px.len() {
            let mut other = px.clone();
            other[i] ^= 0x80;
            assert_ne!(base, image_hash(4, 3, &other), "byte {i}");
        }
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(age_label(100, 100), "ahora");
        assert_eq!(age_label(100, 50), "ahora");
        assert_eq!(age_label(1000, 1000 - 5 * 60), "5 min");
        assert_eq!(age_label(10_000, 10_000 - 2 * 3600), "2 h");
        assert_eq!(age_label(200_000, 200_000 - 30 * 3600), "ayer");
        assert_eq!(age_label(1_000_000, 1_000_000 - 3 * 86_400), "3 d");
        assert_eq!(age_label(0, 100), "ahora", "un reloj que fue hacia atrás");
    }

    #[test]
    fn ages_in_english() {
        let _en = crate::i18n::scoped(crate::i18n::Lang::En);
        assert_eq!(age_label(100, 90), "now");
        assert_eq!(age_label(1_000_000, 1_000_000 - 90_000), "yesterday");
    }
}
