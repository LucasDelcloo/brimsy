//! Los calendarios que el usuario apunta por su dirección iCal: se piden cada
//! media hora y se guarda la última copia buena, para quien no tiene Rusty
//! Files. Y las citas que vienen, para el aviso de antes.
//!
//! La dirección es un secreto (quien la tiene lee el calendario entero). Vive
//! cifrada en su propio archivo, y las copias también; no va a los ajustes, ni
//! al log, ni a la pantalla: ahí se ve el nombre del calendario o su servidor.
//! Tampoco van al log los textos de las citas.
//!
//! El hilo existe solo mientras tenga algo que esperar: sin calendarios ni
//! aviso, se va.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use notchi_core::appointments::{accept_address, host, id_of, may_follow, upcoming, MAX_CALENDARS};
use notchi_core::ical::{calendar_name, is_calendar, parse, Event};
use serde::{Deserialize, Serialize};

use super::http::{self, Client, FetchError, Page};
use super::seal::{seal, unseal};
use crate::events::{AppEvent, EventSink};

/// Un calendario más grande que esto no se lee.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;
const EVERY: Duration = Duration::from_secs(30 * 60);
/// Tras un fallo se insiste un poco antes, unas pocas veces.
const AGAIN: Duration = Duration::from_secs(5 * 60);
const TRIES: u32 = 3;
/// Al despertar el PC, la red tarda unos segundos en volver.
const SETTLE: Duration = Duration::from_secs(10);
/// Uno recién leído no se vuelve a pedir porque la red vaya y venga.
const RECENT: Duration = Duration::from_secs(2 * 60);
/// Con una conexión lenta, un calendario de años tarda.
const TIMEOUT: Duration = Duration::from_secs(60);
const HOPS: usize = 5;
/// Las citas se miran con dos días por delante: aunque nada cambie, se vuelven
/// a mirar antes de que se acaben.
const LOOK_AGAIN_S: i64 = 12 * 3600;

/// Cómo está la copia de un calendario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Aún no ha llegado la primera.
    Waiting,
    Fine,
    /// No se pudo leer; `copy`: se sigue viendo la de antes.
    Failed {
        copy: bool,
    },
}

/// Lo que los ajustes enseñan de un calendario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u64,
    pub name: String,
    pub state: State,
}

/// Uno apuntado, como se guarda. Sin `Debug`: lleva la dirección.
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    address: String,
    #[serde(default)]
    name: String,
}

impl Entry {
    fn id(&self) -> u64 {
        id_of(&self.address)
    }

    fn shown(&self) -> String {
        if self.name.is_empty() {
            host(&self.address).to_string()
        } else {
            self.name.clone()
        }
    }
}

enum Order {
    /// La lista cambió, o se acaba de arrancar.
    Changed,
    /// El PC despertó o volvió la red.
    Nudge,
    /// Las citas otra vez: se encendió el aviso o cambió la hora.
    Look,
}

static SINK: OnceLock<EventSink> = OnceLock::new();
static SIMULATED: AtomicBool = AtomicBool::new(false);
static NOTICE: AtomicBool = AtomicBool::new(false);
static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());
/// La puerta del hilo, si está en marcha.
static DOOR: Mutex<Option<Sender<Order>>> = Mutex::new(None);
/// La lista y las copias, de uno en uno.
static FILES: Mutex<()> = Mutex::new(());

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Al arrancar. En una prueba (`simulated`) no se pide nada a nadie: contesta
/// el archivo que diga `STABAR_ICS`.
pub fn init(sink: EventSink, simulated: bool, notice: bool) {
    SIMULATED.store(simulated, Ordering::Relaxed);
    NOTICE.store(notice, Ordering::Relaxed);
    let _ = SINK.set(sink);
    ask(Order::Changed);
}

/// Si una prueba trae su propio calendario.
pub fn pretends() -> bool {
    SIMULATED.load(Ordering::Relaxed) && std::env::var_os("STABAR_ICS").is_some()
}

pub fn rows() -> Vec<Row> {
    locked(&ROWS).clone()
}

/// Apunta un calendario por una dirección que ya se aceptó.
pub fn add(address: String) {
    let entry = Entry {
        address,
        name: String::new(),
    };
    {
        let mut rows = locked(&ROWS);
        if rows.len() >= MAX_CALENDARS || rows.iter().any(|r| r.id == entry.id()) {
            return;
        }
        rows.push(Row {
            id: entry.id(),
            name: entry.shown(),
            state: State::Waiting,
        });
    }
    change(move |list| {
        if list.len() < MAX_CALENDARS && list.iter().all(|e| e.id() != entry.id()) {
            list.push(entry);
        }
    });
}

/// Olvida un calendario: su dirección y su copia se borran del disco.
pub fn remove(id: u64) {
    locked(&ROWS).retain(|r| r.id != id);
    change(move |list| list.retain(|e| e.id() != id));
}

/// El PC despertó o volvió la red.
pub fn nudge() {
    if !locked(&ROWS).is_empty() {
        ask(Order::Nudge);
    }
}

/// Si alguien quiere saber qué citas vienen.
pub fn set_notice(on: bool) {
    if NOTICE.swap(on, Ordering::Relaxed) != on {
        ask(Order::Look);
    }
}

/// La hora o la zona del PC cambió: las citas caen en otro momento.
pub fn look_again() {
    if NOTICE.load(Ordering::Relaxed) {
        ask(Order::Look);
    }
}

/// Los acontecimientos de las copias guardadas. Lee del disco.
pub fn events() -> Vec<Event> {
    let _one = locked(&FILES);
    let list = read_list().unwrap_or_default();
    let texts = list.iter().filter_map(|e| read_sealed(&copy_path(e.id())));
    texts.flat_map(|t| parse(&String::from_utf8_lossy(&t))).collect()
}

/// Donde el dock de Rusty Files deja sus copias. Una prueba no enseña las del
/// usuario: solo las de la carpeta que se le diga.
pub fn rusty_dir() -> Option<PathBuf> {
    if SIMULATED.load(Ordering::Relaxed) && std::env::var_os("RUSTYFILES_CONFIG_DIR").is_none() {
        return None;
    }
    crate::addon::calendar_dir()
}

// ---------------------------------------------------------------- en disco

fn folder() -> PathBuf {
    // Los tests nunca tocan los del usuario.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("brimsy-calendars-{}", std::process::id()));
    }
    crate::paths::data_dir().join("calendars")
}

fn list_path() -> PathBuf {
    folder().join("list.bin")
}

fn copy_path(id: u64) -> PathBuf {
    folder().join(format!("{id:016x}.bin"))
}

fn read_sealed(path: &std::path::Path) -> Option<Vec<u8>> {
    unseal(&std::fs::read(path).ok()?)
}

/// Cifrado, y de una vez: un corte de luz deja lo de antes o lo nuevo.
fn write_sealed(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let shut = seal(bytes).ok_or("Windows did not encrypt it")?;
    let part = path.with_extension("part");
    std::fs::create_dir_all(folder())
        .and_then(|()| std::fs::write(&part, shut))
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|e| e.kind().to_string())
}

/// La lista. `None` si está pero ahora no se puede leer: no se escribe encima.
fn read_list() -> Option<Vec<Entry>> {
    let shut = match std::fs::read(list_path()) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(e) => {
            crate::pwarn!("calendars: the list cannot be read now ({})", e.kind());
            return None;
        }
    };
    // De otra cuenta u otro PC no se abre nunca: se empieza de cero.
    let list = unseal(&shut).and_then(|b| serde_json::from_slice::<Vec<Entry>>(&b).ok());
    if list.is_none() {
        crate::pwarn!("calendars: the list was not made by this Windows user, or is damaged");
    }
    let mut list = list.unwrap_or_default();
    list.retain(|e| may_follow(&e.address));
    list.truncate(MAX_CALENDARS);
    Some(list)
}

/// Cambia la lista en el disco, fuera del hilo de UI y sin esperar a una
/// descarga en marcha: quitar un calendario borra lo suyo ya.
fn change(f: impl FnOnce(&mut Vec<Entry>) + Send + 'static) {
    let work = move || {
        super::background_thread();
        {
            let _one = locked(&FILES);
            let Some(mut list) = read_list() else {
                return ask(Order::Changed);
            };
            f(&mut list);
            if let Err(e) = save_list(&list) {
                crate::pwarn!("calendars: the list was not saved ({e})");
            }
            sweep(&list);
            crate::pinfo!("calendars: {} added by the user", list.len());
        }
        ask(Order::Changed);
    };
    if let Err(e) = std::thread::Builder::new().name("calendar-list".into()).spawn(work) {
        crate::pwarn!("calendars: no thread ({e})");
    }
}

/// Borra lo que no es de ningún calendario de la lista: la copia del que se
/// quitó, la que antes no se dejó borrar y la que quedó a medias.
fn sweep(list: &[Entry]) {
    let ours: Vec<PathBuf> = list.iter().map(|e| copy_path(e.id())).chain([list_path()]).collect();
    let Ok(all) = std::fs::read_dir(folder()) else { return };
    let mut left = 0;
    for f in all.flatten().map(|f| f.path()).filter(|p| !ours.contains(p)) {
        left += std::fs::remove_file(f).is_err() as usize;
    }
    if left > 0 {
        crate::pwarn!("calendars: {left} old copies could not be removed");
    }
}

fn save_list(list: &[Entry]) -> Result<(), String> {
    if list.is_empty() {
        // Sin calendarios no queda ni el archivo.
        return match std::fs::remove_file(list_path()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.kind().to_string()),
            _ => Ok(()),
        };
    }
    write_sealed(&list_path(), &serde_json::to_vec(list).map_err(|_| "not written")?)
}

// ------------------------------------------------------------------ el hilo

fn ask(order: Order) {
    let mut door = locked(&DOOR);
    let order = match door.as_ref().map(|d| d.send(order)) {
        Some(Ok(())) => return,
        Some(Err(back)) => back.0,
        None => Order::Changed,
    };
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(order);
    match std::thread::Builder::new().name("calendars".into()).spawn(move || run(&rx)) {
        Ok(_) => *door = Some(tx),
        Err(e) => crate::pwarn!("calendars: no thread ({e})"),
    }
}

/// Lo siguiente que se pida; sin nada, cierra la puerta y se acaba. Con la
/// puerta cogida: una orden que llegue a la vez arranca otro hilo.
fn next_or_leave(rx: &Receiver<Order>) -> Option<Order> {
    let mut door = locked(&DOOR);
    let order = rx.try_recv().ok();
    if order.is_none() {
        *door = None;
    }
    order
}

/// Cuándo le toca a un calendario y cómo le fue.
struct Turn {
    next: Instant,
    asked: Option<Instant>,
    fails: u32,
    state: State,
}

#[derive(Default)]
struct Worker {
    list: Vec<Entry>,
    turns: HashMap<u64, Turn>,
    /// Con qué archivos se miraron las citas la última vez, y cuándo.
    looked: Option<(Vec<Seen>, i64)>,
}

/// Un archivo con citas: cuál es, su tamaño y su fecha.
type Seen = (PathBuf, u64, Option<SystemTime>);

fn run(rx: &Receiver<Order>) {
    super::background_thread();
    let _com = http::MtaGuard::new();
    let mut w = Worker::default();
    w.reload();
    loop {
        while let Ok(o) = rx.try_recv() {
            w.take(o);
        }
        w.publish();
        w.tell();
        if let Some(e) = w.overdue() {
            w.renew(&e);
            continue;
        }
        let order = match w.wait() {
            Some(t) => match rx.recv_timeout(t) {
                Ok(o) => Some(o),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match next_or_leave(rx) {
                Some(o) => Some(o),
                None => return,
            },
        };
        if let Some(o) = order {
            w.take(o);
        }
    }
}

impl Worker {
    fn take(&mut self, order: Order) {
        match order {
            Order::Changed => self.reload(),
            Order::Look => self.looked = None,
            Order::Nudge => {
                let now = Instant::now();
                for t in self.turns.values_mut() {
                    let recent = t.asked.is_some_and(|a| now.duration_since(a) < RECENT);
                    if !recent || matches!(t.state, State::Failed { .. }) {
                        t.next = t.next.min(now + SETTLE);
                    }
                }
            }
        }
    }

    fn reload(&mut self) {
        let _one = locked(&FILES);
        // Si ahora no se puede leer, se sigue con la que había.
        if let Some(list) = read_list() {
            self.list = list;
        }
        let ids: Vec<u64> = self.list.iter().map(Entry::id).collect();
        self.turns.retain(|id, _| ids.contains(id));
        for id in ids {
            self.turns.entry(id).or_insert_with(|| Turn {
                next: Instant::now(),
                asked: None,
                fails: 0,
                state: if copy_path(id).is_file() { State::Fine } else { State::Waiting },
            });
        }
    }

    /// El que ya toca pedir, si alguno.
    fn overdue(&self) -> Option<Entry> {
        let now = Instant::now();
        let late = |e: &&Entry| self.turns.get(&e.id()).is_some_and(|t| t.next <= now);
        self.list.iter().find(late).cloned()
    }

    /// Hasta cuándo dormir; `None`, no hay nada que esperar.
    fn wait(&self) -> Option<Duration> {
        let now = Instant::now();
        let next = self.turns.values().map(|t| t.next.saturating_duration_since(now)).min();
        // Los de Rusty Files los renueva su dock: basta con mirar si cambiaron.
        let watch = NOTICE.load(Ordering::Relaxed) && (next.is_some() || rusty_dir().is_some_and(|d| d.is_dir()));
        match (next, watch) {
            (Some(t), true) => Some(t.min(EVERY)),
            (None, true) => Some(EVERY),
            (t, false) => t,
        }
    }

    fn renew(&mut self, e: &Entry) {
        let id = e.id();
        let got = fetch(&e.address).and_then(|text| keep(id, &text).map(|()| text));
        let Some(t) = self.turns.get_mut(&id) else { return };
        let now = Instant::now();
        t.asked = Some(now);
        match got {
            Ok(text) => {
                if t.state != State::Fine {
                    crate::pinfo!("calendars: one read");
                }
                (t.fails, t.state, t.next) = (0, State::Fine, now + EVERY);
                self.rename(id, calendar_name(&text).unwrap_or_default());
            }
            Err(why) => {
                t.fails = t.fails.saturating_add(1);
                t.next = now + if t.fails <= TRIES { AGAIN } else { EVERY };
                if !matches!(t.state, State::Failed { .. }) {
                    crate::pwarn!("calendars: one not read ({why:?})");
                }
                t.state = State::Failed {
                    copy: copy_path(id).is_file(),
                };
            }
        }
    }

    fn rename(&mut self, id: u64, name: String) {
        let _one = locked(&FILES);
        let Some(mut list) = read_list() else { return };
        let Some(e) = list.iter_mut().find(|e| e.id() == id && e.name != name) else {
            return;
        };
        e.name = name;
        if let Err(e) = save_list(&list) {
            crate::pwarn!("calendars: a name was not saved ({e})");
        }
        self.list = list;
    }

    /// Lo que enseñan los ajustes, si cambió.
    fn publish(&self) {
        let now: Vec<Row> = self
            .list
            .iter()
            .map(|e| Row {
                id: e.id(),
                name: e.shown(),
                state: self.turns.get(&e.id()).map_or(State::Waiting, |t| t.state),
            })
            .collect();
        let changed = {
            let mut rows = locked(&ROWS);
            let changed = *rows != now;
            *rows = now;
            changed
        };
        if let Some(sink) = SINK.get().filter(|_| changed) {
            sink.send(AppEvent::Calendars);
        }
    }

    /// Manda las citas que vienen, si alguien las quiere y pueden ser otras.
    fn tell(&mut self) {
        if !NOTICE.load(Ordering::Relaxed) {
            self.looked = None;
            return;
        }
        let now = crate::clock::unix_now();
        let files = seen(&self.list);
        let same = |(f, at): &(Vec<Seen>, i64)| *f == files && (0..LOOK_AGAIN_S).contains(&(now - at));
        if self.looked.as_ref().is_some_and(same) {
            return;
        }
        let list = upcoming(
            &super::panels::agenda::everything(),
            now.div_euclid(60),
            &super::panels::agenda::local,
        );
        crate::pinfo!("calendars: {} appointments in the next two days", list.len());
        self.looked = Some((files, now));
        if let Some(sink) = SINK.get() {
            sink.send(AppEvent::Upcoming(list));
        }
    }
}

/// Los archivos de los que salen las citas: los propios y los de Rusty Files.
fn seen(list: &[Entry]) -> Vec<Seen> {
    let own = list.iter().map(|e| copy_path(e.id()));
    let theirs = rusty_dir().map(|d| super::panels::agenda::files(&d)).unwrap_or_default();
    let mut out: Vec<Seen> = own
        .chain(theirs)
        .filter_map(|p| {
            let m = p.metadata().ok()?;
            Some((p, m.len(), m.modified().ok()))
        })
        .collect();
    out.sort();
    out
}

/// Guarda la copia de `id`, si nadie lo quitó mientras se bajaba.
fn keep(id: u64, text: &str) -> Result<(), Why> {
    let _one = locked(&FILES);
    if !read_list().is_some_and(|l| l.iter().any(|e| e.id() == id)) {
        return Err(Why::Removed);
    }
    // La misma no se reescribe: ni disco, ni volver a mirar las citas.
    if read_sealed(&copy_path(id)).is_some_and(|old| old == text.as_bytes()) {
        return Ok(());
    }
    write_sealed(&copy_path(id), text.as_bytes()).map_err(|_| Why::NotSaved)
}

/// Por qué no se leyó un calendario, para el log: sin la dirección ni el
/// texto de Windows, que podría llevarla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Timeout,
    Network,
    Status(u16),
    TooBig,
    NotSafe,
    NotACalendar,
    NotSaved,
    Removed,
    Other,
}

impl From<FetchError> for Why {
    fn from(e: FetchError) -> Why {
        match e {
            FetchError::Timeout => Why::Timeout,
            FetchError::Network(_) => Why::Network,
            FetchError::Other(_) => Why::Other,
        }
    }
}

fn fetch(address: &str) -> Result<String, Why> {
    let bytes = if SIMULATED.load(Ordering::Relaxed) {
        pretend().ok_or(Why::Network)?
    } else {
        download(address)?
    };
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let text = String::from_utf8_lossy(bytes).into_owned();
    if is_calendar(&text) {
        Ok(text)
    } else {
        Err(Why::NotACalendar)
    }
}

/// Una prueba no sale a la red: contesta el archivo que diga `STABAR_ICS`.
fn pretend() -> Option<Vec<u8>> {
    let path = PathBuf::from(std::env::var_os("STABAR_ICS")?);
    path.metadata().ok().filter(|m| m.len() <= MAX_BYTES)?;
    std::fs::read(path).ok()
}

/// Las redirecciones se siguen aquí, una a una: ninguna sale de `https`.
fn download(address: &str) -> Result<Vec<u8>, Why> {
    // Lo guardado pasó por aquí al apuntarlo; el archivo pudo tocarse después.
    let mut at = accept_address(address).map_err(|_| Why::NotSafe)?;
    let client = Client::for_secrets(super::update::USER_AGENT)?;
    let end = Instant::now() + TIMEOUT;
    for _ in 0..=HOPS {
        let left = end.saturating_duration_since(Instant::now());
        match client.get_page(&at, left, MAX_BYTES)? {
            Page::Body(b) => return Ok(b),
            Page::TooBig => return Err(Why::TooBig),
            Page::Status(s) => return Err(Why::Status(s)),
            Page::Moved(to) if may_follow(&to) => at = to,
            Page::Moved(_) => return Err(Why::NotSafe),
        }
    }
    Err(Why::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(address: &str, name: &str) -> Entry {
        Entry {
            address: address.into(),
            name: name.into(),
        }
    }

    #[test]
    fn a_row_shows_the_name_or_the_server_never_the_address() {
        let e = entry("https://calendar.example.com/ical/made-up-secret/basic.ics", "");
        assert_eq!(e.shown(), "calendar.example.com");
        assert_eq!(
            Entry {
                name: "Family".into(),
                ..e
            }
            .shown(),
            "Family"
        );
    }

    #[test]
    fn what_goes_to_the_log_has_no_address() {
        let why: Why = FetchError::Other("invalid URL: https://example.com/made-up-secret".into()).into();
        assert_eq!(format!("{why:?}"), "Other");
        assert_eq!(download("http://example.com/x.ics"), Err(Why::NotSafe));
    }

    /// Espera a que el hilo lo haga; lo suyo son milisegundos.
    fn soon(what: impl Fn() -> bool) -> bool {
        (0..500).any(|_| {
            what() || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        })
    }

    #[test]
    fn a_calendar_comes_and_goes_without_leaving_anything() {
        let _ = std::fs::remove_dir_all(folder());
        let feed = std::env::temp_dir().join(format!("brimsy-feed-{}.ics", std::process::id()));
        let text = |title: &str| {
            format!(
                "BEGIN:VCALENDAR\nX-WR-CALNAME:Family\nBEGIN:VEVENT\nSUMMARY:{title}\nDTSTART:20261203T190000\nEND:VEVENT\nEND:VCALENDAR"
            )
        };
        std::fs::write(&feed, text("Choir")).unwrap();
        std::env::set_var("STABAR_ICS", &feed);
        SIMULATED.store(true, Ordering::Relaxed);
        let address = "https://calendar.example.com/made-up-secret/basic.ics";
        add(address.into());
        add(address.into());
        assert_eq!(rows().len(), 1, "el mismo, una vez");
        let state = |s: State| move || rows().first().is_some_and(|r| r.name == "Family" && r.state == s);
        assert!(soon(state(State::Fine)));
        assert_eq!(events().len(), 1);
        for f in std::fs::read_dir(folder()).unwrap().flatten() {
            let bytes = std::fs::read(f.path()).unwrap();
            let shows = |w: &[u8]| bytes.windows(w.len()).any(|x| x == w);
            assert!(!shows(b"example.com") && !shows(b"Choir") && !shows(b"Family"));
        }
        // Quien lo publica falla: se sigue viendo la copia.
        std::fs::write(&feed, "<html>Not now</html>").unwrap();
        let mut w = Worker::default();
        w.reload();
        w.renew(&w.list[0].clone());
        w.publish();
        assert!(state(State::Failed { copy: true })());
        assert_eq!(events().len(), 1);
        // Quitado, no queda ni la dirección ni la copia, ni el hilo; tampoco
        // una copia suelta de antes.
        std::fs::write(folder().join("0000000000000001.part"), "old").unwrap();
        remove(id_of(address));
        assert!(rows().is_empty());
        assert!(soon(|| std::fs::read_dir(folder()).unwrap().next().is_none()));
        assert!(events().is_empty());
        assert!(soon(|| locked(&DOOR).is_none()));
        let _ = std::fs::remove_dir_all(folder());
        let _ = std::fs::remove_file(feed);
    }

    #[test]
    fn waking_up_asks_again_for_what_is_old_or_failed() {
        let now = Instant::now();
        let turn = |state, asked: Option<Duration>| Turn {
            next: now + EVERY,
            asked: asked.and_then(|a| now.checked_sub(a)),
            fails: 0,
            state,
        };
        let mut w = Worker::default();
        w.turns.insert(1, turn(State::Fine, Some(Duration::ZERO)));
        w.turns.insert(2, turn(State::Failed { copy: true }, Some(Duration::ZERO)));
        w.turns.insert(3, turn(State::Fine, None));
        w.take(Order::Nudge);
        let soon = |id| w.turns[&id].next < now + Duration::from_secs(60);
        assert!(!soon(1) && soon(2) && soon(3));
    }
}
