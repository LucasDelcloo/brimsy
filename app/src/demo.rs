//! Los datos de ejemplo de la visita guiada: una página vacía no enseña nada, y
//! las cosas de quien mira no son para practicar. Están en el estado solo
//! mientras se dibuja una página: lo de verdad ni se toca ni se guarda, y lo
//! que se pulsa se queda en el ejemplo.

use crate::commands::{ClipCmd, ClockCmd, Command, MediaCmd, PomodoroCmd, ShelfCmd, TodoCmd};
use crate::gfx::{Image, ImageData};
use crate::services::clip_images;
use crate::state::{AppState, LyricsState, LyricsStatus, MediaSession, VolumeState};
use notchi_core::agent::{Act, Signal};
use notchi_core::agent_hooks::{Helper, Links};
use notchi_core::cliphist::ClipHistory;
use notchi_core::datetime::{Date, LocalDateTime};
use notchi_core::devices::{Battery, DeviceBook, DeviceId, DeviceKind, DeviceReading, Link, Parts, Source};
use notchi_core::geom::{Point, Rect};
use notchi_core::lrc::{LyricLine, Lyrics};
use notchi_core::pomodoro::Pomodoro;
use notchi_core::settings::{AgentSettings, DeviceSettings, Settings};
use notchi_core::shelf::{PathInfo, Shelf};
use notchi_core::t;
use notchi_core::timeline::Timeline;
use notchi_core::todo::Todo;
use notchi_core::tour::Chosen;
use notchi_core::usage::{Context, Limit, Usage};
use notchi_core::visit::Moment;
use notchi_core::water::WaterEntry;
use std::mem::swap;

/// Lo que va delante de los archivos y las imágenes que no existen: nadie los
/// pide a Windows.
const MADE_UP: &str = "demo-";
const SONGS: [(&str, &str, f64); 2] = [
    ("Golden Hour", "Nova Lane", 214.0),
    ("Paper Planes at Dusk", "The Night Buses", 187.0),
];
/// El recorte que hace la mascota.
pub const SNIP: &str = "demo-snip.png";
const PIC: (u32, u32) = (320, 200);

pub struct Demo {
    water: Vec<WaterEntry>,
    todo: Todo,
    shelf: Shelf,
    rev: u64,
    media: Option<MediaSession>,
    players: notchi_core::players::Players,
    lyrics: LyricsState,
    volume: VolumeState,
    pomodoro: Pomodoro,
    clocks: notchi_core::stopclock::Clocks,
    agents: notchi_core::agent::Agents,
    seats: notchi_core::seats::Seats,
    usage: Vec<(Helper, Usage)>,
    devices: DeviceBook,
    clips: ClipHistory,
    links: Links,
    device_settings: DeviceSettings,
    ui: Looks,
    /// Lo que se sabe de cada archivo del ejemplo, y sus miniaturas.
    info: Vec<(String, PathInfo)>,
    pics: Vec<(String, Image)>,
    covers: [Image; 2],
    song: usize,
    /// Ya se marcó una tarea, y se acaba de usar un botón de una imagen.
    ticked: bool,
    used: bool,
}

/// Lo que recuerda cada página: desplazamientos, lo elegido…
#[derive(Default)]
struct Looks {
    music: crate::pages::music::MusicUi,
    clocks: crate::pages::stopclock::ClocksUi,
    water: crate::pages::water::WaterUi,
    lyrics: crate::pages::lyrics::LyricsUi,
    todo: crate::pages::todo::TodoUi,
    shelf: crate::pages::shelf::ShelfUi,
    clipboard: crate::pages::clipboard::ClipUi,
    devices: crate::pages::devices::DevicesUi,
    agents: crate::pages::agents::AgentsUi,
}

fn clip_path(name: &str) -> String {
    clip_images::path_of(name).to_string_lossy().into_owned()
}

impl Demo {
    pub fn new(s: &Settings, now: f64, wall: f64, local: LocalDateTime) -> Self {
        let mut pomodoro = Pomodoro::new(s.pomodoro.clone());
        pomodoro.toggle(wall - 8.0 * 60.0);
        let covers = [picture(200, 200, dusk), picture(200, 200, night)];
        let (shelf, info) = files(local);
        let mut clips = ClipHistory::default();
        let mut pics = vec![
            (clip_path(SNIP), picture(PIC.0, PIC.1, hills)),
            (file(photo_name()), picture(PIC.0, PIC.1, dusk)),
        ];
        let wall = wall as i64;
        for (i, text) in [
            t!("Leche, huevos, pan y café", "Milk, eggs, bread and coffee"),
            "https://example.com/weekend-trip",
            t!("La reunión pasa al jueves a las 10:00", "The meeting moved to Thursday, 10:00"),
        ]
        .into_iter()
        .enumerate()
        {
            clips.add(text, wall - 60 * (24 - 9 * i as i64));
        }
        for (i, draw) in [chart as Draw, night, swatches, dusk].into_iter().enumerate().rev() {
            let name = format!("{MADE_UP}{i}.png");
            clips.add_image(1280, 800, i as u64 + 1, &name, wall - 60 * (4 + 17 * i as i64));
            pics.push((clip_path(&name), picture(PIC.0, PIC.1, draw)));
        }
        let mut links = Links::default();
        (*links.at(Helper::Claude), *links.at(Helper::Codex)) = (true, true);
        let (agents, seats) = helpers(now, &s.agents);
        let mut demo = Self {
            water: glasses(local, s.water.goal_ml),
            todo: tasks(local),
            shelf,
            rev: 1,
            media: None,
            players: Default::default(),
            lyrics: LyricsState::default(),
            volume: VolumeState {
                level: 0.6,
                muted: false,
                known: true,
            },
            pomodoro,
            clocks: Default::default(),
            agents,
            seats,
            usage: spent(wall),
            devices: gear(now),
            clips,
            links,
            device_settings: DeviceSettings {
                enabled: true,
                hidden: Default::default(),
                ..s.devices.clone()
            },
            ui: Looks::default(),
            info,
            pics,
            covers,
            song: 0,
            ticked: false,
            used: false,
        };
        demo.play(0, 62.0, now);
        demo
    }

    fn play(&mut self, song: usize, from: f64, now: f64) {
        self.song = song % SONGS.len();
        let (media, lyrics) = track(self.song, self.covers[self.song].clone(), from, now);
        (self.media, self.lyrics) = (Some(media), lyrics);
    }

    /// Lo que la página del Portapapeles alarga el notch.
    pub fn extra(&self) -> f32 {
        self.ui.clipboard.extra()
    }

    /// Las imágenes del Portapapeles a la vista, desde la primera.
    pub fn show_images(&mut self) {
        self.ui.clipboard = Default::default();
        self.ui.clipboard.images = true;
    }

    /// Lo elegido entre las imágenes.
    pub fn chosen(&self) -> Chosen {
        Chosen {
            count: self.ui.clipboard.selection.ids().len(),
            all: self.clips.images.len(),
            used: self.used,
        }
    }

    /// Lo mismo; el botón usado cuenta una vez.
    pub fn take_chosen(&mut self) -> Chosen {
        let c = self.chosen();
        self.used = false;
        c
    }

    /// La primera imagen que falta por elegir.
    pub fn free_card(&self, body: Rect) -> Option<Rect> {
        self.ui.clipboard.free_card(&self.clips, body)
    }

    /// Solo pruebas: con la primera elegida.
    pub fn choose_first(&mut self) {
        if let Some(id) = self.clips.ordered_images().next().map(|c| c.id) {
            self.ui.clipboard.selection.toggle(id);
        }
    }

    /// El círculo de una tarea por marcar, hasta que se marque una.
    pub fn tick_at(&self) -> Option<Point> {
        self.ui.todo.open_at.filter(|_| !self.ticked)
    }

    /// Un recorte nuevo, el primero de la fila.
    pub fn add_snip(&mut self, w: u32, h: u32, hash: u64, name: &str, wall: f64) {
        self.show_images();
        self.clips.add_image(w, h, hash, name, wall as i64);
    }

    /// Lo que se suelta de verdad en el Estante también se ve aquí.
    pub fn add_files(&mut self, paths: &[String], local: LocalDateTime) {
        self.shelf.add(paths, local);
    }

    fn trade(&mut self, st: &mut AppState) {
        swap(&mut self.water, &mut st.store.water);
        swap(&mut self.todo, &mut st.store.todo);
        swap(&mut self.shelf, &mut st.store.shelf);
        swap(&mut self.rev, &mut st.store_rev);
        swap(&mut self.media, &mut st.media);
        swap(&mut self.players, &mut st.players);
        swap(&mut self.lyrics, &mut st.lyrics);
        swap(&mut self.volume, &mut st.volume);
        swap(&mut self.pomodoro, &mut st.pomodoro);
        swap(&mut self.clocks, &mut st.clocks);
        swap(&mut self.agents, &mut st.agents);
        swap(&mut self.seats, &mut st.seats);
        swap(&mut self.usage, &mut st.usage);
        swap(&mut self.devices, &mut st.devices);
        swap(&mut self.clips, &mut st.clips);
        swap(&mut self.links, &mut st.settings.agent_links);
        swap(&mut self.device_settings, &mut st.settings.devices);
        swap(&mut self.ui.music, &mut st.ui.music);
        swap(&mut self.ui.clocks, &mut st.ui.clocks);
        swap(&mut self.ui.water, &mut st.ui.water);
        swap(&mut self.ui.lyrics, &mut st.ui.lyrics);
        swap(&mut self.ui.todo, &mut st.ui.todo);
        swap(&mut self.ui.shelf, &mut st.ui.shelf);
        swap(&mut self.ui.clipboard, &mut st.ui.clipboard);
        swap(&mut self.ui.devices, &mut st.ui.devices);
        swap(&mut self.ui.agents, &mut st.ui.agents);
    }

    /// Sus miniaturas van con las de verdad: sus nombres no se cruzan.
    fn lend_pictures(&self, st: &mut AppState) {
        for (path, pic) in &self.pics {
            if !matches!(st.shelf_thumbs.get(path), Some(Some(_))) {
                st.shelf_thumbs.insert(path.clone(), Some(pic.clone()));
            }
        }
        for (path, info) in &self.info {
            if !st.shelf_info.contains_key(path) {
                st.shelf_info.insert(path.clone(), *info);
            }
        }
    }

    fn take_pictures_back(&self, st: &mut AppState) {
        for (path, _) in &self.pics {
            st.shelf_thumbs.remove(path);
        }
        for (path, _) in &self.info {
            st.shelf_info.remove(path);
        }
    }

    /// Hace en el ejemplo lo que se pidió en su página, y devuelve lo que es
    /// para la app (pasar de página, la visita, los paneles). `st` lleva los
    /// datos del ejemplo.
    fn answer(&mut self, c: Command, st: &mut AppState) -> (Option<Command>, Option<Moment>) {
        let now = st.now;
        let mut act = None;
        match c {
            Command::Drink => {
                st.store.water.push(WaterEntry {
                    at: st.local,
                    ml: st.settings.water.sip_ml,
                });
                st.ui.water.drank = true;
                act = Some(Moment::Sip);
            }
            Command::Todo(c) => {
                let (todo, local) = (&mut st.store.todo, st.local);
                match c {
                    TodoCmd::Add { title, date } => {
                        todo.add(&title, date, local);
                    }
                    TodoCmd::Check(id) => {
                        todo.check(id, local);
                        self.ticked = true;
                        act = Some(Moment::Proud);
                    }
                    TodoCmd::Uncheck(id, day) => {
                        todo.uncheck(id, day);
                    }
                    TodoCmd::SetTitle(id, s) => {
                        todo.set_title(id, &s);
                    }
                    TodoCmd::Delete(id) => {
                        todo.delete(id);
                    }
                    _ => {}
                }
                st.store_rev += 1;
            }
            Command::Media(MediaCmd::Next | MediaCmd::Prev) => {
                self.song = (self.song + 1) % SONGS.len();
                (st.media, st.lyrics) = {
                    let (m, l) = track(self.song, self.covers[self.song].clone(), 0.0, now);
                    (Some(m), l)
                };
                act = Some(Moment::Music);
            }
            Command::Media(c) => {
                if let Some(m) = &mut st.media {
                    m.timeline.position_s = match c {
                        MediaCmd::Seek(s) => s.max(0.0),
                        _ => m.timeline.position_at(now),
                    };
                    m.timeline.sampled_at = now;
                    m.timeline.playing ^= c == MediaCmd::PlayPause;
                }
            }
            Command::SetVolume(v) => st.volume.level = v.clamp(0.0, 1.0),
            Command::SetMute(on) => st.volume.muted = on,
            Command::Pomodoro(c) => match c {
                PomodoroCmd::Toggle => st.pomodoro.toggle(st.wall),
                PomodoroCmd::Reset => st.pomodoro.reset(),
                PomodoroCmd::SetPhase(p) => st.pomodoro.set_phase(p),
                PomodoroCmd::SkipBreak => st.pomodoro.skip_break(st.wall),
            },
            Command::Clock(c) => match c {
                ClockCmd::ToggleTimer => st.clocks.timer.toggle(st.wall),
                ClockCmd::ResetTimer => st.clocks.timer.reset(),
                ClockCmd::SetMinutes(m) => st.clocks.timer.set_minutes(m),
                ClockCmd::Turn(n) => st.clocks.timer.turn(n),
                ClockCmd::ToggleWatch => st.clocks.watch.toggle(st.wall),
                ClockCmd::ResetWatch => st.clocks.watch.reset(),
                ClockCmd::Snooze(minutes) => st.clocks.timer.snooze(st.wall, minutes),
            },
            Command::Shelf(ShelfCmd::Remove(ids)) => st.store.shelf.items.retain(|i| !ids.contains(&i.id)),
            Command::Shelf(ShelfCmd::Clear) => st.store.shelf.items.clear(),
            // Las de los archivos de verdad que se acaban de soltar.
            Command::Shelf(ShelfCmd::WantThumbs(mut paths)) => {
                paths.retain(|p| !p.starts_with(MADE_UP));
                return ((!paths.is_empty()).then_some(Command::Shelf(ShelfCmd::WantThumbs(paths))), None);
            }
            Command::Clip(c) => match c {
                ClipCmd::Remove(id) => st.clips.items.retain(|c| c.id != id),
                ClipCmd::Clear => st.clips.items.clear(),
                ClipCmd::RemoveImages(ids) => {
                    st.clips.images.retain(|c| !ids.contains(&c.id));
                    self.used = true;
                }
                ClipCmd::OpenImage(_) | ClipCmd::ReadImage(_) => {
                    self.used = true;
                    act = Some(Moment::Curious);
                }
                ClipCmd::ClearImages => st.clips.images.clear(),
                ClipCmd::Pin(id, on) => st.clips.items.iter_mut().filter(|c| c.id == id).for_each(|c| c.pinned = on),
                ClipCmd::PinImage(id, on) => st.clips.images.iter_mut().filter(|c| c.id == id).for_each(|c| c.pinned = on),
                ClipCmd::Copy(_) | ClipCmd::CopyImages(_) => act = Some(Moment::Petted),
                ClipCmd::WantThumbs(mut names) => {
                    names.retain(|n| !n.starts_with(MADE_UP));
                    return ((!names.is_empty()).then_some(Command::Clip(ClipCmd::WantThumbs(names))), None);
                }
                _ => {}
            },
            // Saldrían de la visita, o contarían algo de verdad.
            Command::Shelf(_)
            | Command::SaveStore
            | Command::SaveSettings
            | Command::WantUsage
            | Command::OpenAgentSettings
            | Command::GoToAgent(..)
            | Command::LinkDevice(..)
            | Command::Nearby(_)
            | Command::RefreshDevices
            | Command::ShowMediaWindow
            | Command::ToggleLyricsMode
            | Command::SetWaterReminders(_)
            | Command::OpenPlanner(_) => {}
            other => return (Some(other), None),
        }
        (None, act)
    }
}

/// La foto del recorte de ejemplo.
pub fn photo() -> crate::pages::tour::Photo {
    crate::pages::tour::Photo {
        name: SNIP.into(),
        size: PIC,
        hash: 99,
        ..Default::default()
    }
}

/// Dibuja `f` con los datos de ejemplo, si están puestos. Dentro de otra
/// llamada no hace nada: ya están.
pub fn stage<R>(st: &mut AppState, f: impl FnOnce(&mut AppState) -> R) -> R {
    let Some(mut demo) = st.demo.take() else { return f(st) };
    demo.lend_pictures(st);
    demo.trade(st);
    let before = std::mem::take(&mut st.cmds);
    let out = f(st);
    let asked = std::mem::replace(&mut st.cmds, before);
    let mut moment = None;
    for c in asked {
        let (rest, act) = demo.answer(c, st);
        st.cmds.extend(rest);
        moment = act.or(moment);
    }
    demo.trade(st);
    if let Some(m) = moment {
        st.ui.tour.react(m, st.now);
    }
    st.demo = Some(demo);
    out
}

/// Quita los datos de ejemplo.
pub fn drop_from(st: &mut AppState) {
    if let Some(d) = st.demo.take() {
        d.take_pictures_back(st);
    }
}

fn track(i: usize, cover: Image, from: f64, now: f64) -> (MediaSession, LyricsState) {
    let (title, artist, secs) = SONGS[i];
    let key = MediaSession::make_track_key(title, artist, "");
    let lines = [
        "The windows glow like embers",
        "The street is turning gold",
        "We leave the lights off longer",
        "And let the evening hold",
        "One more song before the dark",
    ];
    let media = MediaSession {
        app_id: format!("{MADE_UP}player"),
        app_name: "Spotify".into(),
        title: title.into(),
        artist: artist.into(),
        album: String::new(),
        art_color: Some(cover.accent_color().unwrap_or(notchi_core::geom::palette::TEXT)),
        art: Some(cover),
        timeline: Timeline::new(from, secs, now, true),
        can_prev: true,
        can_next: true,
        can_play_pause: true,
        can_seek: true,
        reported_video: false,
        untitled: false,
        video_pending: false,
        track_key: key.clone(),
    };
    let lyrics = LyricsState {
        track_key: key,
        status: LyricsStatus::Found,
        lyrics: Some(Lyrics {
            lines: (0..40)
                .map(|n| LyricLine {
                    time_s: 5.0 * n as f64,
                    text: lines[n % lines.len()].into(),
                })
                .collect(),
            synced: true,
        }),
        source: String::new(),
    };
    (media, lyrics)
}

/// Más de medio día bebido, en vasos de hoy.
fn glasses(local: LocalDateTime, goal: u32) -> Vec<WaterEntry> {
    // Repartida por el día, y no siempre igual de llena.
    let all = (goal * 3 / 5).max(250);
    let mut out = Vec::new();
    for (i, share) in [2, 4, 3, 5, 1].into_iter().enumerate() {
        let mut at = local;
        at.hour = local.hour.saturating_sub(2 * (4 - i as u8));
        out.push(WaterEntry { at, ml: all * share / 15 });
    }
    out
}

fn tasks(local: LocalDateTime) -> Todo {
    let mut todo = Todo::default();
    let today = Some(Date::of(&local));
    let done = todo.add(t!("Enviar la factura", "Send the invoice"), today, local);
    todo.add(t!("Regar las plantas", "Water the plants"), today, local);
    todo.add(t!("Llamar al dentista", "Call the dentist"), today, local);
    todo.add(t!("Reservar el tren", "Book the train"), today, local);
    if let Some(id) = done {
        todo.check(id, local);
    }
    todo
}

/// En una carpeta que no existe, y así solo se lee su nombre.
fn file(name: &str) -> String {
    format!("{MADE_UP}\\{name}")
}

fn photo_name() -> &'static str {
    t!("Vacaciones.jpg", "Holiday.jpg")
}

fn files(local: LocalDateTime) -> (Shelf, Vec<(String, PathInfo)>) {
    let all = [
        (photo_name(), PathInfo::File(3_400_000)),
        (t!("Informe.pdf", "Report.pdf"), PathInfo::File(820_000)),
        (t!("Presupuesto.xlsx", "Budget.xlsx"), PathInfo::File(46_000)),
        (t!("Proyecto", "Project"), PathInfo::Folder),
    ];
    let info: Vec<_> = all.map(|(n, i)| (file(n), i)).into();
    let mut shelf = Shelf::default();
    shelf.add(&info.iter().map(|i| i.0.clone()).collect::<Vec<_>>(), local);
    (shelf, info)
}

fn gear(now: f64) -> DeviceBook {
    let mut book = DeviceBook::default();
    for (i, (name, kind, percent, charging)) in [
        (t!("Auriculares", "Headphones"), DeviceKind::Headset, 82, false),
        (t!("Ratón", "Mouse"), DeviceKind::Mouse, 46, false),
        (t!("Mando", "Controller"), DeviceKind::Gamepad, 71, true),
    ]
    .into_iter()
    .enumerate()
    {
        let r = DeviceReading {
            id: DeviceId(format!("{MADE_UP}{i}")),
            source: Source::Vendor,
            name: name.into(),
            kind,
            battery: Some(Battery {
                percent,
                charging: Some(charging),
            }),
            parts: Parts::default(),
            asleep: false,
            link: Link::default(),
        };
        book.upsert(r, now);
    }
    book
}

fn helpers(now: f64, cfg: &AgentSettings) -> (notchi_core::agent::Agents, notchi_core::seats::Seats) {
    let (mut agents, mut seats) = (notchi_core::agent::Agents::default(), notchi_core::seats::Seats::default());
    for (i, (h, act, folder)) in [(Helper::Claude, Act::Write, "website"), (Helper::Codex, Act::Read, "shop")]
        .into_iter()
        .enumerate()
    {
        let s = Signal {
            who: h.id().into(),
            session: i as u64 + 1,
            act,
            folder: folder.into(),
            at: 0,
            asked: true,
            window: 0,
            talk: String::new(),
            progress: None,
            detail: None,
        };
        agents.on(&s, now, cfg);
        seats.on(&s, now);
    }
    (agents, seats)
}

fn spent(wall: i64) -> Vec<(Helper, Usage)> {
    let one = |used: u64, session: u64, short: f32, long: f32, today: u64, folder: &str| {
        let context = Context { used, size: 200_000 };
        let limit = |minutes: u32, used: f32, hours: i64| Limit {
            minutes,
            used,
            resets_at: wall + 3600 * hours,
        };
        Usage {
            context: Some(context),
            limits: vec![limit(300, short, 2), limit(7 * 24 * 60, long, 76)],
            limits_at: wall,
            today,
            recent: today / 3,
            folder: folder.into(),
            at: wall,
            sessions: vec![(session, context, wall)],
            ..Usage::default()
        }
    };
    vec![
        (Helper::Claude, one(84_000, 1, 38.0, 21.0, 412_000, "website")),
        (Helper::Codex, one(52_000, 2, 17.0, 44.0, 186_000, "shop")),
    ]
}

// ---------------------------------------------------------------- dibujos

/// El color en (x, y), de 0 a 1, con `r` de ancho por alto.
type Draw = fn(f32, f32, f32) -> [f32; 3];

fn picture(w: u32, h: u32, draw: Draw) -> Image {
    let ratio = w as f32 / h as f32;
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = draw((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32, ratio);
            px.extend([b, g, r].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            px.push(255);
        }
    }
    ImageData::new(w, h, px)
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// 1 dentro (d < 0), 0 fuera, con el borde suave.
fn inside(d: f32) -> f32 {
    (0.5 - d * 120.0).clamp(0.0, 1.0)
}

fn dusk(x: f32, y: f32, r: f32) -> [f32; 3] {
    let sky = mix([0.29, 0.16, 0.45], [0.98, 0.55, 0.35], y * 1.35);
    let sun = (((x - 0.5) * r).powi(2) + (y - 0.56).powi(2)).sqrt();
    let c = mix(sky, [1.0, 0.78, 0.5], 0.5 * (1.0 - (sun - 0.17) * 3.0).clamp(0.0, 1.0));
    let c = mix(c, [1.0, 0.91, 0.68], inside(sun - 0.17));
    let far = 0.7 + 0.04 * (x * 7.0).sin() - y;
    let near = 0.83 + 0.05 * (x * 5.0 + 2.0).sin() - y;
    let c = mix(c, [0.45, 0.2, 0.42], inside(far));
    mix(c, [0.2, 0.1, 0.27], inside(near))
}

fn night(x: f32, y: f32, r: f32) -> [f32; 3] {
    let sky = mix([0.05, 0.08, 0.22], [0.16, 0.34, 0.55], y);
    let moon = (((x - 0.68) * r).powi(2) + (y - 0.3).powi(2)).sqrt();
    let bite = (((x - 0.68) * r - 0.07).powi(2) + (y - 0.25).powi(2)).sqrt();
    let mut c = mix(sky, [0.98, 0.95, 0.82], inside(moon - 0.13) * (1.0 - inside(bite - 0.11)));
    for i in 0..14 {
        let (sx, sy) = ((i as f32 * 0.37).fract(), (i as f32 * 0.23).fract() * 0.55 + 0.05);
        let d = (((x - sx) * r).powi(2) + (y - sy).powi(2)).sqrt();
        c = mix(c, [1.0, 1.0, 1.0], 0.8 * inside(d - 0.008));
    }
    let hill = 0.8 + 0.06 * (x * 6.0).sin() - y;
    mix(c, [0.03, 0.06, 0.15], inside(hill))
}

fn hills(x: f32, y: f32, r: f32) -> [f32; 3] {
    let sky = mix([0.34, 0.68, 0.98], [0.82, 0.94, 1.0], y * 1.5);
    let sun = (((x - 0.8) * r).powi(2) + (y - 0.22).powi(2)).sqrt();
    let c = mix(sky, [1.0, 0.86, 0.35], inside(sun - 0.1));
    let peak = |at: f32, high: f32, wide: f32| high + (x - at).abs() * wide - y;
    let c = mix(c, [0.45, 0.55, 0.72], inside(peak(0.32, 0.3, 0.9)));
    let c = mix(c, [1.0, 1.0, 1.0], inside(peak(0.32, 0.3, 0.9)) * inside(y - 0.4));
    let c = mix(c, [0.36, 0.45, 0.62], inside(peak(0.66, 0.44, 0.8)));
    let c = mix(c, [0.35, 0.72, 0.42], inside(0.74 + 0.05 * (x * 6.0).sin() - y));
    mix(c, [0.2, 0.55, 0.33], inside(0.87 + 0.04 * (x * 8.0 + 1.0).sin() - y))
}

/// Una caja centrada en (cx, cy), de medio lado (hw, hh).
fn boxed(x: f32, y: f32, c: (f32, f32), half: (f32, f32)) -> f32 {
    inside(((x - c.0).abs() - half.0).max((y - c.1).abs() - half.1))
}

fn chart(x: f32, y: f32, _: f32) -> [f32; 3] {
    let mut c = [0.96, 0.97, 0.99];
    c = mix(c, [0.8, 0.83, 0.88], boxed(x, y, (0.24, 0.13), (0.14, 0.025)));
    for (i, high) in [0.24, 0.36, 0.3, 0.48, 0.58].into_iter().enumerate() {
        let on = boxed(x, y, (0.18 + 0.16 * i as f32, 0.86 - high / 2.0), (0.048, high / 2.0));
        let blue = if i == 4 { [0.04, 0.52, 1.0] } else { [0.6, 0.79, 1.0] };
        c = mix(c, blue, on);
    }
    c
}

fn swatches(x: f32, y: f32, _: f32) -> [f32; 3] {
    let all = [
        [1.0, 0.62, 0.04],
        [1.0, 0.27, 0.35],
        [0.69, 0.32, 0.87],
        [0.04, 0.52, 1.0],
        [0.2, 0.78, 0.6],
        [0.98, 0.84, 0.25],
    ];
    all[((x * 3.0) as usize).min(2) + 3 * ((y * 2.0) as usize).min(1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::PageKind;
    use notchi_core::settings::Settings;
    use notchi_core::store::Store;
    use notchi_core::water::today_ml;

    fn state() -> AppState {
        let mut st = AppState::new(Settings::default(), Store::default());
        st.local = crate::clock::local_now();
        (st.now, st.wall) = (100.0, crate::clock::wall());
        st.demo = Some(Box::new(Demo::new(&st.settings, st.now, st.wall, st.local)));
        st
    }

    #[test]
    fn every_page_has_something_to_show() {
        let mut st = state();
        stage(&mut st, |st| {
            assert!(st.media.as_ref().is_some_and(|m| m.is_playing() && !m.is_video()));
            assert!(st.pomodoro.is_running());
            let ml = today_ml(&st.store.water, &st.local);
            assert!((1..st.settings.water.goal_ml).contains(&ml));
            assert_eq!((st.store.shelf.items.len(), st.store.todo.tasks.len()), (4, 4));
            assert_eq!(st.devices.visible(&st.settings.devices.hidden).len(), 3);
            assert_eq!((st.clips.items.len(), st.clips.images.len()), (3, 4));
            assert_eq!(st.usage.len(), 2);
            // Nada se pide a Windows.
            for i in &st.store.shelf.items {
                assert!(st.shelf_info.contains_key(&i.path));
            }
            for c in &st.clips.images {
                assert!(matches!(st.shelf_thumbs.get(&clip_path(&c.name)), Some(Some(_))));
            }
        });
    }

    #[test]
    fn what_is_clicked_stays_in_the_example() {
        let mut st = state();
        st.cmd(Command::SetPage(PageKind::Water));
        let ml = stage(&mut st, |st| {
            st.cmd(Command::Drink);
            st.cmd(Command::SaveStore);
            st.cmd(Command::Media(MediaCmd::PlayPause));
            st.cmd(Command::Clip(ClipCmd::WantThumbs(vec!["demo-1.png".into(), "real.png".into()])));
            st.cmd(Command::SetPage(PageKind::Todo));
            today_ml(&st.store.water, &st.local)
        });
        assert!(st.store.water.is_empty() && st.media.is_none() && st.clips.images.is_empty());
        let want = Command::Clip(ClipCmd::WantThumbs(vec!["real.png".into()]));
        assert_eq!(
            st.cmds,
            [Command::SetPage(PageKind::Water), want, Command::SetPage(PageKind::Todo)],
            "lo de antes sigue primero, y solo sale lo que es de la app"
        );
        stage(&mut st, |st| {
            assert_eq!(today_ml(&st.store.water, &st.local), ml + st.settings.water.sip_ml);
            assert!(st.media.as_ref().is_some_and(|m| !m.is_playing()));
        });
    }

    #[test]
    fn the_real_things_come_back_untouched() {
        let mut st = state();
        st.clips.add("mine", 1);
        st.store.todo.add("mine", None, st.local);
        let (links, devices) = (st.settings.agent_links, st.settings.devices.clone());
        stage(&mut st, |st| {
            // Uno dentro de otro no lo deshace.
            stage(st, |st| assert_eq!(st.clips.items.len(), 3));
            st.clips.items.clear();
            st.store.todo.tasks.clear();
        });
        assert_eq!((st.clips.items.len(), st.store.todo.tasks.len()), (1, 1));
        assert!(st.settings.agent_links == links && st.settings.devices == devices);
        drop_from(&mut st);
        assert!(st.shelf_thumbs.is_empty() && st.shelf_info.is_empty() && st.demo.is_none());
    }
}
