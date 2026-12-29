//! "Copiar el texto" de una imagen: en qué quedó, para decirlo donde se pulsó.
//! Lo comparten el aviso de un recorte y la página Portapapeles.

use crate::icons::Icon;
use notchi_core::geom::{palette, Color};
use notchi_core::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Busy,
    Done,
    /// La imagen no tiene texto.
    Nothing,
    /// Windows no reconoce texto en ninguno de los idiomas del usuario.
    NoEngine,
    Failed,
}

impl Reading {
    pub fn words(self) -> &'static str {
        match self {
            Reading::Busy => t!("Leyendo…", "Reading…"),
            Reading::Done => t!("Texto copiado", "Text copied"),
            Reading::Nothing => t!("No hay texto", "No text found"),
            Reading::NoEngine => t!(
                "Windows no reconoce texto en su idioma",
                "Windows has no text recognition for your language"
            ),
            Reading::Failed => t!("No se copió el texto", "The text was not copied"),
        }
    }
}

/// Lo que hace el botón.
pub fn label() -> &'static str {
    t!("Copiar el texto", "Copy text")
}

/// La cara del botón: mientras lee se apaga, y al copiarlo lleva el visto.
pub fn face(state: Option<Reading>, ink: Color) -> (Icon, Color) {
    match state {
        Some(Reading::Busy) => (Icon::TextScan, palette::DISABLED),
        Some(Reading::Done) => (Icon::Check, palette::GREEN),
        _ => (Icon::TextScan, ink),
    }
}
