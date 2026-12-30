//! El recorrido de búsqueda de una letra: qué pasos dar y en qué orden. El
//! servicio `lyrics` de la app los ejecuta (caché en disco, peticiones a
//! LRCLIB) y se detiene en el primero que responde con algo usable.

use crate::lrclib::{title_guesses, TrackQuery};

/// Un paso de la búsqueda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// La caché en disco de la consulta normalizada.
    Cache,
    /// `GET /api/get` con título, artista y duración; con álbum o sin él. La
    /// variante sin duración va después de las búsquedas: una grabación de
    /// otra longitud (radio, en vivo) sigue encontrándose, pero no gana a la
    /// que tiene la duración correcta.
    Get { with_album: bool, with_duration: bool },
    /// `GET /api/search` por título y artista, y la mejor coincidencia.
    Search,
    /// `GET /api/search?q=artista título` — la búsqueda libre de la web.
    SearchQ,
    /// `GET /api/search` solo por título; vale una coincidencia que acredite
    /// a alguno de los artistas (`lrclib::best_title_match`, D119).
    SearchTitle,
    /// `/api/search` con la n-ésima lectura alternativa de un título de vídeo
    /// (`lrclib::title_guesses`: "Artista - Canción", "Canción - Artista").
    Guess(usize),
}

/// Los pasos para `query`, en orden. El paso con álbum solo existe si hay
/// álbum; las lecturas alternativas del título solo para navegadores (sus
/// pestañas informan el título del vídeo, con el canal como artista).
pub fn lookup_plan(query: &TrackQuery, browser: bool) -> Vec<Step> {
    let mut plan = vec![Step::Cache];
    if !query.album.trim().is_empty() {
        plan.push(Step::Get {
            with_album: true,
            with_duration: true,
        });
    }
    plan.push(Step::Get {
        with_album: false,
        with_duration: true,
    });
    plan.push(Step::Search);
    if !query.artist.trim().is_empty() {
        plan.push(Step::SearchQ);
    }
    // Sin duración: cualquier grabación con ese título y artista. Va después
    // de las búsquedas, que sí miran la duración, para no ganar con una copia
    // de otra longitud cuando hay una con la buena.
    if query.duration_s > 0 {
        plan.push(Step::Get {
            with_album: false,
            with_duration: false,
        });
    }
    if !query.artist.trim().is_empty() {
        plan.push(Step::SearchTitle);
    }
    if browser {
        plan.extend((0..title_guesses(query).len()).map(Step::Guess));
    }
    plan
}

/// Lo más corto que se busca: menos es un aviso, una sintonía o un anuncio.
pub const MIN_SONG_S: f64 = 45.0;

/// Si vale la pena buscar la letra de lo que suena (O3): con título, con
/// artista o un título de vídeo "Artista - Canción", y sin una duración
/// conocida de menos de [`MIN_SONG_S`]. Lo demás (el sonido de una
/// notificación en el navegador, un clip) no gasta peticiones.
pub fn worth_lookup(title: &str, artist: &str, duration_s: Option<f64>) -> bool {
    let title = title.trim();
    if title.is_empty() || duration_s.is_some_and(|d| d > 0.0 && d < MIN_SONG_S) {
        return false;
    }
    !artist.trim().is_empty() || title.contains(" - ") || title.contains(" – ")
}

/// Si el "no está" que deja una búsqueda sin letra se puede guardar en la
/// caché. Solo cuando todas las búsquedas contestaron: una que se quedó sin
/// tiempo no prueba que la canción no tenga letra, y guardarla escondería la
/// letra tres días.
pub fn miss_can_be_cached(a_search_ran_out_of_time: bool) -> bool {
    !a_search_ran_out_of_time
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(title: &str, artist: &str, album: &str) -> TrackQuery {
        TrackQuery {
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_s: 200,
        }
    }

    #[test]
    fn only_what_looks_like_a_song_is_worth_a_lookup() {
        // El sonido de una notificación en el navegador: 10 s y sin artista.
        assert!(!worth_lookup("(29) WhatsApp", "", Some(10.0)));
        assert!(!worth_lookup("Intro", "Band", Some(30.0)), "menos de 45 s");
        assert!(worth_lookup("Song", "Band", Some(200.0)));
        assert!(worth_lookup("Song", "Band", None), "la duración puede llegar después");
        // Sin artista vale un título de vídeo con "Artista - Canción".
        assert!(worth_lookup("Queen - Bohemian Rhapsody", "", None));
        assert!(!worth_lookup("Mi vídeo", "  ", None));
        assert!(!worth_lookup("   ", "Band", Some(200.0)));
    }

    #[test]
    fn plan_skips_the_album_step_without_an_album_and_guesses_only_for_browsers() {
        assert_eq!(
            lookup_plan(&q("Song", "Band", ""), false),
            vec![
                Step::Cache,
                Step::Get {
                    with_album: false,
                    with_duration: true
                },
                Step::Search,
                Step::SearchQ,
                Step::Get {
                    with_album: false,
                    with_duration: false
                },
                Step::SearchTitle
            ]
        );
        // Sin artista no hay con qué comprobar una búsqueda solo por título.
        assert!(!lookup_plan(&q("Song", "", ""), false).contains(&Step::SearchTitle));
        let with_album = lookup_plan(&q("Song", "Band", "LP"), false);
        assert_eq!(
            with_album,
            vec![
                Step::Cache,
                Step::Get {
                    with_album: true,
                    with_duration: true
                },
                Step::Get {
                    with_album: false,
                    with_duration: true
                },
                Step::Search,
                Step::SearchQ,
                Step::Get {
                    with_album: false,
                    with_duration: false
                },
                Step::SearchTitle
            ]
        );
        // Un navegador con un título de vídeo "Artista - Canción" prueba las dos lecturas.
        let browser = lookup_plan(&q("Band - Song (Official Video)", "Channel", ""), true);
        assert_eq!(
            browser.iter().filter(|s| matches!(s, Step::Guess(_))).count(),
            title_guesses(&q("Band - Song (Official Video)", "Channel", "")).len()
        );
        assert!(browser.ends_with(&[Step::Guess(0), Step::Guess(1)]) || browser.ends_with(&[Step::Guess(0)]));
        // Sin guion en el título no hay lecturas alternativas, ni en un navegador.
        assert_eq!(
            lookup_plan(&q("Song", "Channel", ""), true),
            vec![
                Step::Cache,
                Step::Get {
                    with_album: false,
                    with_duration: true
                },
                Step::Search,
                Step::SearchQ,
                Step::Get {
                    with_album: false,
                    with_duration: false
                },
                Step::SearchTitle
            ]
        );
    }

    #[test]
    fn the_lookup_without_duration_comes_after_the_searches_that_look_at_it() {
        let plan = lookup_plan(&q("Song", "Band", "LP"), false);
        let at = |step: &Step| {
            plan.iter()
                .position(|s| s == step)
                .unwrap_or_else(|| panic!("falta {step:?} en {plan:?}"))
        };
        let no_duration = Step::Get {
            with_album: false,
            with_duration: false,
        };
        assert!(at(&Step::Search) < at(&no_duration), "{plan:?}");
        assert!(at(&Step::SearchQ) < at(&no_duration), "{plan:?}");
    }

    #[test]
    fn a_lookup_that_ran_out_of_time_does_not_count_as_not_found() {
        assert!(miss_can_be_cached(false), "todas contestaron: se puede guardar");
        assert!(!miss_can_be_cached(true), "una sin tiempo: no se guarda");
    }
}
