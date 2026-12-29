//! Buscar en los textos copiados: qué entradas llevan todas las palabras que se
//! escriben, sin mirar mayúsculas ni tildes.
//!
//! Cada texto se prepara una vez (`plain`), al empezar a buscar, y cada letra
//! solo recorre lo preparado. Con el historial lleno son 70 textos de 16.000
//! caracteres (`cliphist` ya los corta ahí): nada que notar al escribir, y sin
//! buscar no se guarda ninguna copia.

use crate::cliphist::ClipHistory;

/// Como mucho tantos caracteres en el buscador.
pub const MAX_QUERY: usize = 60;

/// Minúsculas y sin tildes: "cafe" encuentra "CAFÉ", también con la tilde en un
/// carácter aparte, como la escriben los Mac.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        // Casi todo es ASCII, y así va varias veces más deprisa.
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
            continue;
        }
        for c in c.to_lowercase() {
            match c {
                '\u{300}'..='\u{36f}' => {}
                'à'..='å' | 'ā' | 'ă' | 'ą' => out.push('a'),
                'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => out.push('c'),
                'ď' | 'đ' => out.push('d'),
                'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => out.push('e'),
                'ĝ' | 'ğ' | 'ġ' | 'ģ' => out.push('g'),
                'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => out.push('i'),
                'ķ' => out.push('k'),
                'ĺ' | 'ļ' | 'ľ' | 'ł' => out.push('l'),
                'ñ' | 'ń' | 'ņ' | 'ň' => out.push('n'),
                'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => out.push('o'),
                'ŕ' | 'ŗ' | 'ř' => out.push('r'),
                'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => out.push('s'),
                'ţ' | 'ť' | 'ț' => out.push('t'),
                'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => out.push('u'),
                'ŵ' => out.push('w'),
                'ý' | 'ÿ' | 'ŷ' => out.push('y'),
                'ź' | 'ż' | 'ž' => out.push('z'),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                c => out.push(c),
            }
        }
    }
    out
}

/// Si un texto ya preparado lleva todas las palabras de `query`, también
/// preparada, en cualquier orden. Sin palabras, siempre.
pub fn has_all(text: &str, query: &str) -> bool {
    query.split_whitespace().all(|w| text.contains(w))
}

/// Una búsqueda en marcha. Vive mientras el buscador está abierto.
#[derive(Debug, Default)]
pub struct ClipSearch {
    /// Los textos preparados, por id: el texto de un id no cambia nunca.
    plain: Vec<(u64, String)>,
    /// Lo último que se preguntó, y en qué lista.
    asked: Option<(String, Vec<u64>)>,
    found: Vec<u64>,
}

impl ClipSearch {
    /// Las entradas que responden a `query`, en el orden de la página (las
    /// fijadas primero). Repetir la pregunta no vuelve a buscar.
    pub fn find(&mut self, query: &str, clips: &ClipHistory) -> &[u64] {
        let order: Vec<u64> = clips.ordered().map(|c| c.id).collect();
        let query = plain(query);
        if self.asked.as_ref().is_some_and(|(q, o)| *q == query && *o == order) {
            return &self.found;
        }
        if query.trim().is_empty() {
            self.found = order.clone();
        } else {
            self.plain.retain(|(id, _)| order.contains(id));
            for c in clips.ordered() {
                if !self.plain.iter().any(|(id, _)| *id == c.id) {
                    self.plain.push((c.id, plain(&c.text)));
                }
            }
            let hit = |id: &u64| self.plain.iter().any(|(i, text)| i == id && has_all(text, &query));
            self.found = order.iter().copied().filter(hit).collect();
        }
        self.asked = Some((query, order));
        &self.found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(texts: &[&str]) -> ClipHistory {
        let mut h = ClipHistory::default();
        // La primera, arriba.
        for (i, t) in texts.iter().rev().enumerate() {
            h.add(t, i as i64);
        }
        h
    }

    fn found<'a>(h: &'a ClipHistory, query: &str) -> Vec<&'a str> {
        let mut s = ClipSearch::default();
        s.find(query, h).iter().map(|id| h.get(*id).unwrap().text.as_str()).collect()
    }

    #[test]
    fn case_and_accents_do_not_matter() {
        assert_eq!(plain("Café MÚSICA Straße Łódź Œuvre"), "cafe musica strasse lodz oeuvre");
        assert_eq!(plain("cafe\u{301}"), "cafe", "la tilde en un carácter aparte");
        assert_eq!(plain("日本 Привет"), "日本 привет", "lo demás se queda");
        let h = history(&["Een café in Zürich", "nothing"]);
        assert_eq!(found(&h, "CAFE zurich"), ["Een café in Zürich"]);
        assert_eq!(found(&h, "Café"), ["Een café in Zürich"]);
    }

    #[test]
    fn every_word_has_to_be_there_in_any_order() {
        let h = history(&["train to Paris\nplatform 4", "train to Rome", "Paris"]);
        assert_eq!(found(&h, "paris train"), ["train to Paris\nplatform 4"]);
        assert_eq!(found(&h, "  train  "), ["train to Paris\nplatform 4", "train to Rome"]);
        assert_eq!(found(&h, "plat"), ["train to Paris\nplatform 4"], "un trozo de palabra vale");
        assert!(found(&h, "train berlin").is_empty());
    }

    #[test]
    fn an_empty_query_is_the_whole_list() {
        let h = history(&["a", "b"]);
        assert_eq!(found(&h, ""), ["a", "b"]);
        assert_eq!(found(&h, "   "), ["a", "b"]);
        assert!(found(&ClipHistory::default(), "a").is_empty());
    }

    #[test]
    fn pinned_come_first_as_in_the_page() {
        let mut h = history(&["note one", "other", "note two"]);
        let last = h.items[2].id;
        h.set_pinned(last, true);
        assert_eq!(found(&h, "note"), ["note two", "note one"]);
    }

    #[test]
    fn what_is_copied_or_removed_meanwhile_counts() {
        let mut h = history(&["red apple"]);
        let mut s = ClipSearch::default();
        assert_eq!(s.find("red", &h).len(), 1);
        let new = h.add("red car", 9).unwrap();
        assert_eq!(s.find("red", &h)[0], new);
        assert_eq!(s.find("red", &h).len(), 2);
        h.remove(new);
        assert_eq!(s.find("red", &h).len(), 1);
        assert_eq!(s.plain.len(), 1, "de lo quitado no queda copia");
    }

    /// 200 copias de 100 kB, casi el triple de las que caben en el historial, que
    /// las corta al entrar. El límite es amplio, por los PC lentos: en uno normal
    /// son unos milisegundos.
    #[test]
    fn long_texts_are_searched_fast() {
        let copied = "Lorem ipsum dolor sit amét, consectetur. ".repeat(2450);
        let text = plain(&crate::cliphist::keepable(&copied).unwrap());
        let texts = vec![text; 200];
        for q in ["z", "zur", "dolor zurich"] {
            let t = std::time::Instant::now();
            assert!(!texts.iter().any(|t| has_all(t, q)));
            println!("{q:?}: {:?}", t.elapsed());
            assert!(t.elapsed().as_millis() < 500, "{q:?}: {:?}", t.elapsed());
        }
    }
}
