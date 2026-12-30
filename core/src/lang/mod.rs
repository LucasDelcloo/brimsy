//! Los idiomas con tabla, un archivo cada uno. La clave de cada texto es la
//! pareja (español, inglés) tal como está en el código; el guardián
//! (`app/src/i18n_guard.rs`) falla si a una tabla le falta una, le sobra o
//! cambia los huecos, y escribe las líneas que hay que pegar.

pub mod de;
pub mod fr;
pub mod ko;
pub mod nl;
pub mod zh;

/// Una línea de una tabla: (español, inglés, traducción).
pub type Entry = (&'static str, &'static str, &'static str);

/// Los nombres de días (de domingo a sábado) y meses de un idioma.
#[derive(Clone, Copy, Debug)]
pub struct Names {
    pub weekdays: &'static [&'static str; 7],
    pub weekdays_short: &'static [&'static str; 7],
    pub months: &'static [&'static str; 12],
    pub months_short: &'static [&'static str; 12],
}
