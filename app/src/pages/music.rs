//! La página Música (sección 5.6 del diseño): carátula, título y artista,
//! barra de progreso con salto, anterior / pausa / siguiente, botón de
//! letras y volumen maestro al pasar por el altavoz. Dibuja sobre el cuerpo
//! entero (la cabecera va encima) con la disposición de
//! `core::music_layout`; en modo Letras ocupa la columna izquierda.

use crate::commands::{Command, MediaCmd};
use crate::gfx::{Image, TextStyle, Weight};
use crate::icons::Icon;
use crate::state::{AppState, MediaSession};
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::fade::Fade;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::i18n::Text;
use notchi_core::music_layout::{
    fmt_times, layout, mute_command, skip_target, song_layout, video_layout, volume_command, volume_covers_next, volume_covers_player,
    Layout, SKIP_S,
};
use notchi_core::nowplaying::video_line;
use notchi_core::shell_app;
use notchi_core::spring::Spring;
use notchi_core::timeline::Timeline;
use notchi_core::{t, tf};

// Textos de la interfaz (en español, D111).
const NOTHING_PLAYING: Text = Text::new("No suena nada", "Nothing playing");

/// Los botones de saltar dentro de un vídeo, iguales en los dos idiomas.
const BACK: &str = "−10";
const FORWARD: &str = "+10";

/// Tamaño del texto de artista y álbum.
const ARTIST_SIZE: f32 = 12.0;
/// Al cambiar de canción: lo que tardan en deslizarse los textos y en fundirse
/// la carátula, y cuánto se mueven.
const SWAP_S: f64 = 0.38;
const SWAP_X: f32 = 14.0;
/// Lo que se espera a la carátula nueva con la anterior a la vista.
const ART_WAIT_S: f64 = 1.5;
/// Sin dibujarse más de esto, la página no estaba a la vista.
const AWAY_S: f64 = 1.0;
/// El botón de los reproductores: lo que tarda en salir (o en irse) y el lado
/// del icono del programa.
const PLAYER_S: f64 = 0.16;
const PLAYER_ICON: f32 = 14.0;
/// Radio de la carátula y escala en pausa.
const ART_RADIUS: f32 = 10.0;
const ART_PAUSED_SCALE: f32 = 0.94;
/// Grosor de la barra de progreso y del deslizador de volumen.
const BAR_THICK: f32 = 4.0;

/// Estado animado de la página, dentro de `PageUiState`.
#[derive(Clone, Debug)]
pub struct MusicUi {
    /// 0 = altavoz solo, 1 = deslizador de volumen desplegado.
    volume_reveal: Spring,
    /// Escala de la carátula (1 sonando, menor en pausa).
    art_scale: Spring,
    last_t: f64,
    /// Los textos y la carátula a la vista, y los que se van.
    texts: (String, String),
    old_texts: (String, String),
    texts_in: Fade,
    track_key: String,
    changed_at: f64,
    art: Option<Image>,
    old_art: Option<Image>,
    color: Color,
    old_color: Color,
    art_in: Fade,
    /// Hacia dónde se fue: 1 la siguiente, -1 la anterior.
    way: f32,
    /// El botón de los reproductores, si hay varios.
    player_in: Fade,
    /// El que enseña: su icono y su nombre.
    player_next: Option<(String, String)>,
}

impl Default for MusicUi {
    fn default() -> Self {
        Self {
            volume_reveal: Spring::smooth(0.0),
            art_scale: Spring::smooth(1.0),
            last_t: 0.0,
            texts: Default::default(),
            old_texts: Default::default(),
            texts_in: Fade::still(1.0),
            track_key: String::new(),
            changed_at: 0.0,
            art: None,
            old_art: None,
            color: palette::BLUE,
            old_color: palette::BLUE,
            art_in: Fade::still(1.0),
            way: 1.0,
            player_in: Fade::still(0.0),
            player_next: None,
        }
    }
}

impl MusicUi {
    /// Toma lo que suena ahora. `still`: sin deslizar nada (la página acaba de
    /// salir, o no hay animaciones). Devuelve si espera a una carátula.
    fn follow(&mut self, m: &MediaSession, line: String, now: f64, still: bool) -> bool {
        let another = self.track_key != m.track_key;
        if another {
            self.track_key = m.track_key.clone();
            self.changed_at = now;
        }
        let texts = (m.title.clone(), line);
        if self.texts != texts {
            self.old_texts = std::mem::replace(&mut self.texts, texts);
            // Un dato que llega tarde (el álbum) no es otra canción.
            self.texts_in = if still || !another { Fade::still(1.0) } else { slide_in(now) };
        }
        // La carátula llega un poco después que el título: mientras, la de antes.
        if m.art.is_none() && !still && self.art.is_some() && now - self.changed_at < ART_WAIT_S {
            return true;
        }
        let id = |i: &Option<Image>| i.as_ref().map(|i| i.id);
        if id(&self.art) != id(&m.art) {
            self.old_color = self.color_at(now);
            self.old_art = std::mem::replace(&mut self.art, m.art.clone());
            self.color = m.art_color.unwrap_or(palette::BLUE);
            self.art_in = if still { Fade::still(1.0) } else { slide_in(now) };
        }
        if self.art_in.done(now) {
            self.old_art = None;
        }
        false
    }

    /// El color de la carátula, de camino del de antes al de ahora.
    fn color_at(&self, now: f64) -> Color {
        if self.art_in.done(now) {
            return self.color;
        }
        Color::lerp(self.old_color, self.color, self.art_in.at(now))
    }
}

fn slide_in(now: f64) -> Fade {
    let mut f = Fade::still(0.0);
    f.aim(1.0, SWAP_S, now);
    f
}

/// Dibuja la página sobre `body` y atiende su entrada. `lyrics_mode`: la
/// columna izquierda del modo Letras.
pub fn draw(ui: &mut Ui, st: &mut AppState, body: Rect, lyrics_mode: bool) {
    let now = ui.now;
    // En modo Letras no hay sitio para la miniatura entera ni para ±10 s.
    let video = !lyrics_mode && st.media.as_ref().is_some_and(|m| m.is_video());
    let l = match &st.media {
        _ if video => video_layout(body),
        Some(m) if !lyrics_mode => song_layout(body, m.timeline.duration_s),
        _ => layout(body, lyrics_mode),
    };
    let l = if st.row_shown() && video {
        notchi_core::music_layout::below_row(l, body)
    } else {
        l
    };
    let mu = &mut st.ui.music;
    let dt = if mu.last_t == 0.0 {
        0.0
    } else {
        (now - mu.last_t).clamp(0.0, 0.1) as f32
    };
    let still = mu.last_t == 0.0 || now - mu.last_t > AWAY_S || ui.input.calm;
    mu.last_t = now;

    let Some(m) = st.media.as_ref() else {
        mu.art_scale.snap(1.0);
        mu.volume_reveal.snap(0.0);
        mu.track_key.clear();
        draw_nothing(ui, body, lyrics_mode);
        return;
    };
    let mut cmds = Vec::new();
    let artist_line = if video {
        // Sin título, el nombre de la app ya está en la primera línea.
        video_line(&m.artist, if m.untitled { "" } else { &m.app_name })
    } else if m.album.trim().is_empty() {
        m.artist.clone()
    } else {
        format!("{} - {}", m.artist, m.album)
    };
    if mu.follow(m, artist_line, now, still) {
        ui.request_live_fps(4.0);
    }
    if !mu.texts_in.done(now) || !mu.art_in.done(now) {
        ui.request_anim();
    }
    let accent = mu.color_at(now);

    // --- carátula
    mu.art_scale.set_target(if m.is_playing() { 1.0 } else { ART_PAUSED_SCALE });
    mu.art_scale.step(dt);
    if !mu.art_scale.is_settled() {
        ui.request_anim();
    }
    let art_r = Rect::from_center(l.art.center(), l.art.w * mu.art_scale.value, l.art.h * mu.art_scale.value);
    let k = mu.art_in.at(now);
    if let Some(img) = mu.old_art.as_ref().filter(|_| k < 1.0) {
        ui.c.image(img, art_r, ART_RADIUS);
    }
    ui.c.with_alpha(k, |c| match &mu.art {
        Some(img) => c.image(img, art_r, ART_RADIUS),
        None => {
            c.fill_rrect(art_r, ART_RADIUS, palette::SURFACE);
            c.icon(Icon::Music, Rect::from_center(art_r.center(), 26.0, 26.0), palette::TEXT_DIM);
        }
    });

    // --- el corazón de Spotify, en la esquina de la carátula: la fila de
    // botones ya no tiene sitio para uno más.
    if !video && st.settings.spotify_cdp && m.app_name.eq_ignore_ascii_case("spotify") {
        let r = Rect::from_center(Point::new(art_r.right() - 13.0, art_r.y + 13.0), 24.0, 24.0);
        let full = st.spotify.liked == Some(true) || st.liked.as_ref().is_some_and(|(_, until)| crate::clock::mono() < *until);
        let style = if full {
            PillStyle::UtilityAccent(palette::RED)
        } else {
            PillStyle::Utility
        };
        let icon = if full { Icon::HeartFill } else { Icon::Heart };
        if ui.pill(wid("music.like"), r, "", Some(icon), style).clicked {
            cmds.push(Command::LikeTrack);
        }
    }

    // --- textos: los de antes se van hacia un lado y los nuevos entran por el otro
    let k = mu.texts_in.at(now);
    let mut texts = |t: &(String, String), alpha: f32, dx: f32| {
        let at = |r: Rect| Rect::new(r.x + dx, r.y, r.w, r.h);
        ui.c.with_alpha(alpha, |c| {
            c.text(&t.0, at(l.title), &TextStyle::headline().color(palette::TEXT));
            c.text(&t.1, at(l.artist), &TextStyle::new(ARTIST_SIZE).color(palette::TEXT_DIM));
        });
    };
    if k < 1.0 {
        // Primero se va lo de antes: nunca un texto sobre otro.
        texts(&mu.old_texts, (1.0 - 2.0 * k).max(0.0), -SWAP_X * k * mu.way);
        texts(&mu.texts, (2.0 * k - 1.0).max(0.0), SWAP_X * (1.0 - k) * mu.way);
    } else {
        texts(&mu.texts, 1.0, 0.0);
        mu.way = 1.0;
    }

    // --- barra y tiempos (solo con duración conocida)
    if m.timeline.has_duration() {
        let bar = Rect::new(l.bar.x, l.bar.center().y - BAR_THICK / 2.0, l.bar.w, BAR_THICK);
        let scrub = ui.progress_bar(wid("music.bar"), bar, m.timeline.progress_at(now), accent, m.can_seek);
        // Mientras se arrastra, los tiempos siguen al pulgar.
        let shown = match scrub.held {
            Some(f) => Timeline::new(f as f64 * m.timeline.duration_s, m.timeline.duration_s, now, false),
            None => m.timeline,
        };
        let (elapsed, remaining) = fmt_times(&shown, now);
        let times = TextStyle::caption().tabular().color(palette::TEXT_DIM);
        ui.c.text(&elapsed, l.elapsed, &times);
        ui.c.text(&remaining, l.remaining, &times.right());
        if let Some(f) = scrub.released {
            cmds.push(Command::Media(MediaCmd::Seek(f as f64 * m.timeline.duration_s)));
        }
        if m.is_playing() && scrub.held.is_none() {
            // Solo los frames que mueven la barra o cambian el segundo (O7).
            ui.request_live_fps(notchi_core::music_layout::progress_fps(bar.w, m.timeline.duration_s));
        }
    }

    // --- transporte: reproducir es la acción principal, llena del color de la
    // carátula (blanca si es en blanco y negro).
    let skip = |on: bool| if on { PillStyle::Neutral } else { PillStyle::Disabled };
    if ui.pill(wid("music.prev"), l.prev, "", Some(Icon::Prev), skip(m.can_prev)).clicked && m.can_prev {
        mu.way = -1.0;
        cmds.push(Command::Media(MediaCmd::Prev));
    }
    let play_icon = if m.is_playing() { Icon::Pause } else { Icon::Play };
    let play_style = if m.can_play_pause {
        PillStyle::Solid(accent)
    } else {
        PillStyle::Disabled
    };
    if ui.pill(wid("music.play"), l.play, "", Some(play_icon), play_style).clicked && m.can_play_pause {
        cmds.push(Command::Media(MediaCmd::PlayPause));
    }
    // Donde no caben los dos, "siguiente" cede su sitio al deslizador del volumen
    // mientras está desplegado: se desvanece y no se puede pulsar.
    let covered = if volume_covers_next(&l) && st.volume.known {
        mu.volume_reveal.value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if covered > 0.02 {
        let icon = Rect::from_center(l.next.center(), 13.0, 13.0);
        let color = if m.can_next { palette::TEXT } else { palette::DISABLED };
        ui.c.with_alpha(1.0 - covered, |c| {
            c.fill_rrect(l.next, l.next.h / 2.0, palette::SURFACE);
            c.icon(Icon::Next, icon, color);
        });
    } else if ui.pill(wid("music.next"), l.next, "", Some(Icon::Next), skip(m.can_next)).clicked && m.can_next {
        cmds.push(Command::Media(MediaCmd::Next));
    }
    if video {
        for (id, r, label, delta) in [("music.back", l.back, BACK, -SKIP_S), ("music.forward", l.forward, FORWARD, SKIP_S)] {
            let to = skip_target(&m.timeline, now, delta).filter(|_| m.can_seek);
            if ui.pill(wid(id), r, label, None, skip(to.is_some())).clicked {
                cmds.extend(to.map(|s| Command::Media(MediaCmd::Seek(s))));
            }
        }
    }

    // --- ir a la ventana de lo que suena
    if l.open_btn.w > 0.0 {
        let id = wid("music.open");
        if ui.pill(id, l.open_btn, "", Some(Icon::Open), PillStyle::Utility).clicked {
            cmds.push(Command::ShowMediaWindow);
        }
        crate::tips::tip(ui, id, l.open_btn, || t!("Ir a su ventana", "Go to its window").into());
    }

    // --- letras
    let lyrics_style = if st.settings.lyrics_mode {
        PillStyle::UtilityAccent(palette::BLUE)
    } else {
        PillStyle::Utility
    };
    if ui
        .pill(wid("music.lyrics"), l.lyrics_btn, "", Some(Icon::Lyrics), lyrics_style)
        .clicked
    {
        cmds.push(Command::ToggleLyricsMode);
    }

    // --- otro reproductor
    draw_player(ui, st, &l, &mut cmds, still);

    // --- volumen
    if l.volume_btn.w > 0.0 {
        draw_volume(ui, st, &l, &mut cmds, dt);
    }

    st.cmds.extend(cmds);
}

/// Con varios reproductores, el icono del siguiente: al pulsarlo se pasa a él.
/// Donde el volumen se despliega encima, le cede el sitio.
fn draw_player(ui: &mut Ui, st: &mut AppState, l: &Layout, cmds: &mut Vec<Command>, still: bool) {
    let next = st.players.next().map(|(app, name)| (shell_app::key(app), name.to_string()));
    let mu = &mut st.ui.music;
    let to = if next.is_some() { 1.0 } else { 0.0 };
    if still {
        mu.player_in = Fade::still(to);
    }
    mu.player_in.aim(to, PLAYER_S, ui.now);
    if !mu.player_in.done(ui.now) {
        ui.request_anim();
    }
    let covered = if volume_covers_player(l) && st.volume.known {
        mu.volume_reveal.value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let there = mu.player_in.at(ui.now);
    let shown = there * (1.0 - covered);
    if next.is_some() {
        mu.player_next.clone_from(&next);
    }
    // Yéndose, el que ya había.
    let Some((key, name)) = mu.player_next.clone().filter(|_| shown > 0.0) else {
        return;
    };
    let id = wid("music.player");
    let r = l.player_btn;
    let outer = ui.c.save_transform();
    let alpha = ui.c.alpha();
    ui.c.set_alpha(alpha * shown);
    ui.c.scale_about(r.center(), 0.96 + 0.04 * there);
    let icon = |ui: &mut Ui, st: &mut AppState| {
        super::panels::app_icon(ui, st, &key, &name, r.center(), PLAYER_ICON, palette::TEXT, 1.0);
    };
    match next {
        Some(_) if covered <= 0.02 => {
            if ui.tile(id, r, r.h / 2.0, palette::SURFACE, |ui, _| icon(ui, st)).clicked {
                cmds.push(Command::Media(MediaCmd::NextPlayer));
            }
            crate::tips::tip(ui, id, r, || tf!("Pasar a {}", "Switch to {}", name));
        }
        // Yéndose: se ve, pero ya no se pulsa.
        _ => {
            ui.c.fill_rrect(r, r.h / 2.0, palette::SURFACE);
            icon(ui, st);
        }
    }
    ui.c.set_alpha(alpha);
    ui.c.restore_transform(outer);
}

/// El altavoz y, al pasar por él, el deslizador de volumen a su izquierda.
fn draw_volume(ui: &mut Ui, st: &mut AppState, l: &Layout, cmds: &mut Vec<Command>, dt: f32) {
    let v = st.volume;
    let mu = &mut st.ui.music;
    let dragging = ui.input.down && ui.input.pressed_id == Some(wid("music.volume.slider"));
    let hovered = dragging || ui.hovered(l.volume_btn) || (mu.volume_reveal.value > 0.5 && ui.hovered(l.volume_slider.inset(-8.0, -10.0)));
    mu.volume_reveal.set_target(if hovered { 1.0 } else { 0.0 });
    mu.volume_reveal.step(dt);
    if !mu.volume_reveal.is_settled() {
        ui.request_anim();
    }
    let reveal = mu.volume_reveal.value.clamp(0.0, 1.0);
    let icon = if v.muted || v.level <= 0.001 {
        Icon::VolumeMute
    } else if v.level < 0.5 {
        Icon::VolumeLow
    } else {
        Icon::Volume
    };
    let style = if v.known { PillStyle::Utility } else { PillStyle::Disabled };
    // Pulsar el altavoz silencia o quita el silencio, como el de Windows.
    if ui.pill(wid("music.volume"), l.volume_btn, "", Some(icon), style).clicked {
        if let Some(muted) = mute_command(v.known, v.muted) {
            cmds.push(Command::SetMute(muted));
        }
    }
    if reveal > 0.02 && v.known {
        let slider = Rect::new(
            l.volume_slider.x,
            l.volume_slider.center().y - BAR_THICK / 2.0,
            l.volume_slider.w,
            BAR_THICK,
        );
        let prev_alpha = ui.c.alpha();
        ui.c.set_alpha(prev_alpha * reveal);
        // En silencio el nivel se conserva, atenuado, como en Windows.
        let fill = if v.muted { palette::TEXT_FAINT } else { palette::TEXT };
        let scrub = ui.progress_bar(wid("music.volume.slider"), slider, v.level, fill, true);
        ui.c.set_alpha(prev_alpha);
        if let Some(f) = volume_command(scrub.held.or(scrub.released), v.level) {
            cmds.push(Command::SetVolume(f));
        }
    }
}

/// Sin reproductor: el icono y "Nothing playing", centrados en el espacio
/// entre la cabecera y los puntos.
fn draw_nothing(ui: &mut Ui, body: Rect, lyrics_mode: bool) {
    let w = if lyrics_mode {
        notchi_core::music_layout::LYRICS_SPLIT_X
    } else {
        body.w
    };
    let area = Rect::new(body.x, body.y + 36.0, w, 90.0);
    let c = area.center();
    ui.c.icon(
        Icon::Music,
        Rect::from_center(Point::new(c.x, c.y - 14.0), 22.0, 22.0),
        palette::TEXT_FAINT,
    );
    ui.c.text(
        &NOTHING_PLAYING,
        Rect::new(area.x, c.y + 2.0, area.w, 24.0),
        &TextStyle::headline().weight(Weight::Regular).color(palette::TEXT_DIM).center(),
    );
}
