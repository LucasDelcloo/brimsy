//! El idioma de la interfaz: español, inglés, neerlandés, alemán, francés o
//! chino simplificado y coreano (D147, spec `superpowers/specs/2026-12-21-ingles-y-espanol-design.md`).
//!
//! Cada texto lleva el español y el inglés donde se usa, con [`t!`] o
//! [`tf!`]: el compilador no deja escribir uno sin el otro. Los demás idiomas
//! están en tablas aparte (`lang/`) con esa pareja por clave, porque una
//! misma palabra inglesa puede venir de varias españolas; lo que falte sale
//! en inglés. El idioma activo es uno
//! para todo el proceso; los tests lo cambian solo en su hilo con
//! [`scoped`], porque corren en paralelo.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[path = "lang/mod.rs"]
mod lang;
pub use lang::{Entry, Names};

/// Los idiomas de la interfaz. En `settings.json` se llama `language`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    En,
    Es,
    Nl,
    De,
    Fr,
    Zh,
    Ko,
}

impl Lang {
    /// Todos, en el orden de la lista "Idioma" de Configuración.
    pub const ALL: [Lang; 7] = [Lang::En, Lang::Es, Lang::Nl, Lang::De, Lang::Fr, Lang::Zh, Lang::Ko];

    /// Los que se traducen con una tabla aparte.
    pub const TABLED: [Lang; 5] = [Lang::Nl, Lang::De, Lang::Fr, Lang::Zh, Lang::Ko];

    /// El nombre del idioma en su propio idioma, para la lista de Configuración.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::Nl => "Nederlands",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::Zh => "简体中文",
            Lang::Ko => "한국어",
        }
    }

    /// El idioma de una etiqueta BCP 47 o de un código de Rusty Files
    /// (`"es-ES"`, `"es-419"`, `"nl-BE"`, `"de-AT"`, `"fr-CA"`, `"zh-CN"`,
    /// `"zh-Hans"`, `"ko-KR"`): el idioma de cualquier variante que hablemos; inglés si no.
    pub fn from_tag(tag: &str) -> Lang {
        let primary = tag.trim().split(['-', '_']).next().unwrap_or("");
        let is = |code: &str| primary.eq_ignore_ascii_case(code);
        match () {
            _ if is("es") => Lang::Es,
            _ if is("nl") => Lang::Nl,
            _ if is("de") => Lang::De,
            _ if is("fr") => Lang::Fr,
            _ if is("zh") => Lang::Zh,
            _ if is("ko") => Lang::Ko,
            _ => Lang::En,
        }
    }

    /// El formato de texto de DirectWrite.
    pub fn locale(self) -> &'static str {
        match self {
            Lang::En => "en-us",
            Lang::Es => "es-es",
            Lang::Nl => "nl-nl",
            Lang::De => "de-de",
            Lang::Fr => "fr-fr",
            Lang::Zh => "zh-cn",
            Lang::Ko => "ko-kr",
        }
    }

    /// Para guardarlo en un átomo.
    pub fn code(self) -> u8 {
        self as u8
    }

    /// El de [`Lang::code`].
    pub fn from_code(code: u8) -> Lang {
        Lang::ALL.into_iter().find(|l| l.code() == code).unwrap_or_default()
    }
}

/// El idioma de todo el proceso. De serie, español: es el que tenían los
/// textos antes de D147 y el que esperan los tests que ya había.
static ACTIVE: AtomicU8 = AtomicU8::new(Lang::Es as u8);

thread_local! {
    /// El de un hilo en concreto, solo para los tests ([`scoped`]).
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// El idioma activo.
pub fn lang() -> Lang {
    OVERRIDE
        .with(Cell::get)
        .unwrap_or_else(|| Lang::from_code(ACTIVE.load(Ordering::Relaxed)))
}

/// Si el idioma activo es el inglés.
pub fn is_en() -> bool {
    lang() == Lang::En
}

/// Cambia el idioma de todo el proceso.
pub fn set_lang(l: Lang) {
    ACTIVE.store(l.code(), Ordering::Relaxed);
}

/// El texto en el idioma activo.
pub fn tr(es: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Es => es,
        Lang::En => en,
        other => translated(other, es, en).unwrap_or(en),
    }
}

/// La tabla de un idioma (la del español y el inglés está en el código).
pub fn table(l: Lang) -> &'static [Entry] {
    match l {
        Lang::Es | Lang::En => &[],
        Lang::Nl => lang::nl::TABLE,
        Lang::De => lang::de::TABLE,
        Lang::Fr => lang::fr::TABLE,
        Lang::Zh => lang::zh::TABLE,
        Lang::Ko => lang::ko::TABLE,
    }
}

/// Los nombres de días y meses de un idioma con tabla; el español y el
/// inglés tienen los suyos en `todo.rs`.
pub fn names(l: Lang) -> Option<Names> {
    match l {
        Lang::Es | Lang::En => None,
        Lang::Nl => Some(lang::nl::NAMES),
        Lang::De => Some(lang::de::NAMES),
        Lang::Fr => Some(lang::fr::NAMES),
        Lang::Zh => Some(lang::zh::NAMES),
        Lang::Ko => Some(lang::ko::NAMES),
    }
}

type Index = HashMap<(&'static str, &'static str), &'static str>;

/// Los textos se piden en cada frame: cada tabla se indexa una sola vez, la
/// primera que se usa, y después buscar no reserva nada.
fn translated(l: Lang, es: &'static str, en: &'static str) -> Option<&'static str> {
    static INDEX: [OnceLock<Index>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    let index = INDEX[l.code() as usize].get_or_init(|| table(l).iter().map(|&(es, en, to)| ((es, en), to)).collect());
    index.get(&(es, en)).copied()
}

/// Un argumento de [`tf!`] cuando el texto sale de una tabla: `format!` solo
/// admite textos escritos en el código.
pub trait Arg {
    /// Escribe el valor con lo que venía tras los dos puntos (`".1"`, `"02"`).
    fn put(&self, out: &mut String, spec: &str);
}

impl<T: Display> Arg for T {
    fn put(&self, out: &mut String, spec: &str) {
        // Escribir en un String no falla.
        let _ = if let Some(places) = spec.strip_prefix('.').and_then(|p| p.parse::<usize>().ok()) {
            // El inglés, el chino y el coreano escriben los decimales con punto; los demás, con coma.
            let s = format!("{self:.places$}");
            out.write_str(&if point() == "." { s } else { s.replace('.', ",") })
        } else if let Some(width) = spec.strip_prefix('0').and_then(|w| w.parse::<usize>().ok()) {
            write!(out, "{self:0width$}")
        } else {
            write!(out, "{self}")
        };
    }
}

/// El `format!` de los textos de tabla: `{}`, `{0}` (para cambiar el orden
/// de las palabras), `{:.1}`, `{:02}`, `{{` y `}}`. Lo que no entienda se
/// queda como está, a la vista.
pub fn fill(pattern: &str, args: &[&dyn Arg]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut next = 0;
    let mut rest = pattern;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let brace = &rest[i..i + 1];
        rest = &rest[i + 1..];
        if let Some(after) = rest.strip_prefix(brace) {
            out.push_str(brace);
            rest = after;
            continue;
        }
        let Some(end) = (brace == "{").then(|| rest.find('}')).flatten() else {
            out.push_str(brace);
            continue;
        };
        let inner = &rest[..end];
        let (which, spec) = inner.split_once(':').unwrap_or((inner, ""));
        let at = if which.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            which.parse().ok()
        };
        match at.and_then(|at: usize| args.get(at)) {
            Some(arg) => arg.put(&mut out, spec),
            None => {
                out.push('{');
                out.push_str(inner);
                out.push('}');
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Si tras `n` va el nombre en plural. En francés el 0 va en singular.
pub fn plural(n: usize) -> bool {
    match lang() {
        Lang::Fr => n > 1,
        _ => n != 1,
    }
}

/// El signo de los decimales: punto en inglés, chino y coreano, coma en los demás.
pub fn point() -> &'static str {
    match lang() {
        Lang::En | Lang::Zh | Lang::Ko => ".",
        _ => ",",
    }
}

/// Cambia el idioma solo en este hilo mientras viva lo que devuelve.
pub fn scoped(l: Lang) -> Scoped {
    let before = OVERRIDE.with(|o| o.replace(Some(l)));
    Scoped { before }
}

/// Devuelve el hilo a su idioma de antes al soltarse.
pub struct Scoped {
    before: Option<Lang>,
}

impl Drop for Scoped {
    fn drop(&mut self) {
        OVERRIDE.with(|o| o.set(self.before));
    }
}

/// Qué idioma toca (spec, 3): el elegido; si no, el de Rusty Files si fija
/// uno; si no, el de Windows.
pub fn resolve(chosen: Option<Lang>, rusty_files: Option<Lang>, windows: Lang) -> Lang {
    chosen.or(rusty_files).unwrap_or(windows)
}

/// El idioma fijo que tiene Rusty Files en su `settings.toml`, si tiene uno:
/// la línea `language = "es-ES"` de arriba del todo (antes de cualquier
/// `[tabla]`). `"system"`, una línea que falta o un archivo raro dan `None`.
pub fn rusty_files_lang(settings_toml: &str) -> Option<Lang> {
    crate::addon::fixed(crate::addon::rusty_files_value(settings_toml, "language")).map(Lang::from_tag)
}

/// Las opciones de la lista "Idioma" de Configuración: Sistema y luego
/// [`Lang::ALL`]. Qué posición tiene lo guardado (`language_chosen`,
/// `language`).
pub fn choice_index(chosen: bool, lang: Lang) -> usize {
    match Lang::ALL.iter().position(|l| *l == lang) {
        Some(i) if chosen => i + 1,
        _ => 0,
    }
}

/// Lo que se guarda al elegir la opción `i` de la lista "Idioma":
/// (`language_chosen`, `language`). "Sistema" deja el idioma que hubiera.
pub fn from_choice(i: usize, current: Lang) -> (bool, Lang) {
    match i.checked_sub(1).and_then(|i| Lang::ALL.get(i)) {
        Some(l) => (true, *l),
        None => (false, current),
    }
}

/// Un número con decimales como se escribe en el idioma activo: punto en
/// inglés, chino y coreano (`1.5`), coma en los demás (`1,5`).
pub fn decimal(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");
    if point() == "." {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Un texto con sus dos versiones que se puede guardar en una constante:
/// `const EMPTY: Text = Text::new("Nada", "Nothing");`. Se escribe con `{}`
/// y se presta como `&str` (`&EMPTY`) en el idioma activo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub es: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(es: &'static str, en: &'static str) -> Text {
        Text { es, en }
    }

    /// El del idioma activo.
    pub fn get(self) -> &'static str {
        tr(self.es, self.en)
    }
}

impl std::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        self.get()
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.get())
    }
}

/// Un porcentaje como se escribe en el idioma activo: `"50%"` en inglés,
/// neerlandés, chino y coreano; `"50 %"` en español (D111), alemán y francés, con un
/// espacio que no parte la línea en los dos últimos.
pub fn percent(n: impl std::fmt::Display) -> String {
    match lang() {
        Lang::En | Lang::Nl | Lang::Zh | Lang::Ko => format!("{n}%"),
        Lang::Es => format!("{n} %"),
        Lang::De | Lang::Fr => format!("{n}\u{a0}%"),
    }
}

/// `t!("Español", "English")`: el texto (`&'static str`) en el idioma activo.
#[macro_export]
macro_rules! t {
    ($es:literal, $en:literal $(,)?) => {
        $crate::i18n::tr($es, $en)
    };
}

/// `tf!("{} elementos", "{} items", n)`: como `format!`, con el texto del
/// idioma activo. Los argumentos van por posición (`{}` o `{0}`, para que
/// cada idioma pueda cambiar el orden): los textos de tabla no ven variables.
#[macro_export]
macro_rules! tf {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en $(, $arg)*),
            $crate::i18n::Lang::Es => format!($es $(, $arg)*),
            _ => $crate::i18n::fill($crate::i18n::tr($es, $en), &[$(&$arg as &dyn $crate::i18n::Arg),*]),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_spanish_variant_is_spanish_and_the_rest_english() {
        for tag in ["es", "es-ES", "es-419", "ES_mx", " es-AR "] {
            assert_eq!(Lang::from_tag(tag), Lang::Es, "{tag}");
        }
        for tag in ["en-US", "en", "tr", "pt-BR", "", "eses", "deu"] {
            assert_eq!(Lang::from_tag(tag), Lang::En, "{tag}");
        }
        for (tag, l) in [
            ("nl-BE", Lang::Nl),
            ("de-AT", Lang::De),
            ("FR_ca", Lang::Fr),
            ("zh", Lang::Zh),
            ("zh-CN", Lang::Zh),
            ("zh-Hans", Lang::Zh),
            ("ZH_cn", Lang::Zh),
            ("ko", Lang::Ko),
            ("ko-KR", Lang::Ko),
            ("KO_kr", Lang::Ko),
        ] {
            assert_eq!(Lang::from_tag(tag), l, "{tag}");
        }
    }

    #[test]
    fn the_chosen_one_wins_then_rusty_files_then_windows() {
        assert_eq!(resolve(Some(Lang::En), Some(Lang::Es), Lang::Es), Lang::En);
        assert_eq!(resolve(None, Some(Lang::Es), Lang::En), Lang::Es);
        assert_eq!(resolve(None, None, Lang::Es), Lang::Es);
        assert_eq!(resolve(None, None, Lang::En), Lang::En);
    }

    #[test]
    fn rusty_files_settings_give_a_language_only_when_it_is_fixed() {
        assert_eq!(rusty_files_lang("theme = \"dark\"\nlanguage = \"es-ES\"\n"), Some(Lang::Es));
        assert_eq!(rusty_files_lang("language=\"de-DE\""), Some(Lang::De));
        assert_eq!(rusty_files_lang("language = \"tr\"\r\n"), Some(Lang::En));
        assert_eq!(rusty_files_lang("language = \"system\""), None);
        assert_eq!(rusty_files_lang("language = \"\""), None);
        assert_eq!(rusty_files_lang("languages = 3\n"), None);
        assert_eq!(rusty_files_lang(""), None);
        // Uno dentro de una tabla no es el idioma de la app.
        assert_eq!(rusty_files_lang("[viewer]\nlanguage = \"es\"\n"), None);
    }

    #[test]
    fn scoped_changes_only_this_thread_and_comes_back() {
        assert_eq!(lang(), Lang::Es, "de serie, español");
        {
            let _en = scoped(Lang::En);
            assert_eq!(t!("Hola", "Hello"), "Hello");
            let n = 3;
            assert_eq!(tf!("{} elementos", "{} items", n), "3 items");
            assert_eq!(tf!("{} de {}", "{} of {}", 1, 2), "1 of 2");
            std::thread::spawn(|| assert_eq!(lang(), Lang::Es, "otro hilo no lo ve"))
                .join()
                .unwrap();
        }
        assert_eq!(t!("Hola", "Hello"), "Hola");
    }

    #[test]
    fn a_text_constant_follows_the_language() {
        const HI: Text = Text::new("Hola", "Hello");
        fn takes(s: &str) -> String {
            s.to_string()
        }
        assert_eq!(takes(&HI), "Hola");
        assert_eq!(format!("{HI}!"), "Hola!");
        let _en = scoped(Lang::En);
        assert_eq!(takes(&HI), "Hello");
        assert_eq!(HI.get(), "Hello");
    }

    #[test]
    fn decimals_use_a_comma_in_spanish_and_a_point_in_english() {
        assert_eq!(decimal(1.5, 1), "1,5");
        let _en = scoped(Lang::En);
        assert_eq!(decimal(1.5, 1), "1.5");
        assert_eq!(decimal(2.0, 0), "2");
        assert_eq!(percent(50), "50%");
        drop(_en);
        assert_eq!(percent(50), "50 %");
        let _zh = scoped(Lang::Zh);
        assert_eq!(decimal(1.5, 1), "1.5");
        assert_eq!(percent(50), "50%");
        assert_eq!(fill("{:.1} h", &[&1.25_f64]), "1.2 h");
    }

    #[test]
    fn the_language_list_round_trips() {
        assert_eq!(choice_index(false, Lang::En), 0);
        assert_eq!(choice_index(true, Lang::En), 1);
        assert_eq!(choice_index(true, Lang::Es), 2);
        for (i, l) in (1..).zip(Lang::ALL) {
            let (chosen, lang) = from_choice(i, Lang::Es);
            assert_eq!((chosen, lang), (true, l));
            assert_eq!(choice_index(chosen, lang), i);
        }
        assert_eq!(from_choice(0, Lang::Es), (false, Lang::Es));
        assert_eq!(from_choice(9, Lang::Nl), (false, Lang::Nl));
    }

    #[test]
    fn each_language_names_itself() {
        assert_eq!(Lang::En.native_name(), "English");
        assert_eq!(Lang::Es.native_name(), "Español");
        assert_eq!(Lang::Zh.native_name(), "简体中文");
        assert_eq!(Lang::Ko.native_name(), "한국어");
        assert_eq!(Lang::Es.locale(), "es-es");
        assert_eq!(Lang::Zh.locale(), "zh-cn");
        assert_eq!(Lang::Ko.locale(), "ko-kr");
        for l in Lang::ALL {
            assert_eq!(Lang::from_tag(l.locale()), l);
            assert_eq!(Lang::from_code(l.code()), l);
        }
    }

    #[test]
    fn a_table_language_is_looked_up_by_both_texts_and_falls_back_to_english() {
        let _nl = scoped(Lang::Nl);
        let &(es, en, to) = &table(Lang::Nl)[0];
        assert_eq!(tr(es, en), to);
        assert_eq!(t!("no está en la tabla", "not in the table"), "not in the table");
        assert_eq!(tf!("faltan {}", "{} missing", 2), "2 missing");
        assert_eq!(decimal(1.5, 1), "1,5");
        assert_eq!(percent(50), "50%");
    }

    #[test]
    fn korean_table_and_number_formatting() {
        let _ko = scoped(Lang::Ko);
        let &(es, en, to) = &table(Lang::Ko)[0];
        assert_eq!(tr(es, en), to);
        assert_eq!(t!("no está en la tabla", "not in the table"), "not in the table");
        assert_eq!(point(), ".");
        assert_eq!(decimal(1.5, 1), "1.5");
        assert_eq!(percent(50), "50%");
        assert_eq!(fill("{:.1}시간", &[&1.25_f64]), "1.2시간");
    }

    #[test]
    fn the_runtime_format_reorders_and_keeps_the_specs() {
        assert_eq!(fill("{} de {}", &[&1, &2]), "1 de 2");
        assert_eq!(fill("{1} {0}", &[&"a", &"b"]), "b a");
        assert_eq!(fill("{{{}}} {:02}", &[&"x", &7]), "{x} 07");
        assert_eq!(fill("{2} {n} {", &[]), "{2} {n} {");
        let _de = scoped(Lang::De);
        assert_eq!(fill("{:.1} h", &[&1.25_f64]), "1,2 h");
    }

    #[test]
    fn french_counts_zero_as_one() {
        assert!(plural(0) && !plural(1) && plural(2));
        let _fr = scoped(Lang::Fr);
        assert!(!plural(0) && !plural(1) && plural(2));
    }
}
