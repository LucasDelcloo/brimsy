//! Lo que enseña el panel abierto dentro del notch, leído de Windows: un hilo
//! que nace al abrirlo y termina al cerrarlo. Mientras vive vuelve a leer cada
//! par de segundos y hace lo que se pide; cerrado, nada de esto gasta.
//!
//! Cada lectura dice cuántas órdenes se habían hecho ya: así una que empezó
//! antes de un clic no deshace en pantalla lo que ese clic acaba de cambiar.
//!
//! Las llamadas son las mismas que usa el centro de control de Rusty Files
//! (MIT, de gelenmedya), donde llevan tiempo probadas.

pub(super) mod agenda;
pub mod bt;
mod net;
pub mod notes;
pub mod power;
pub mod quiet;
mod screens;
mod sound;
mod start;
mod tray;

pub use sound::{described, program_path};

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use notchi_core::battery_life::Past;
use notchi_core::panels::{latest, Do, Kind, News};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use crate::events::{AppEvent, EventSink};

/// Cómo está el Bluetooth; `None` si este PC no tiene.
pub fn bluetooth_radio() -> Option<notchi_core::panels::Radio> {
    net::radios().1
}

/// Lo enciende; tarda un segundo o dos.
pub fn turn_bluetooth_on() -> Result<(), String> {
    net::switch(false, true)
}

enum Msg {
    Do(Do),
    /// Algo cambió en Windows: a leer ya.
    Look,
    Quit,
}

/// El hilo del panel abierto. Al soltarlo termina solo, sin esperarlo.
pub struct PanelService {
    tx: Sender<Msg>,
    asked: u32,
}

impl PanelService {
    /// `None` para un menú, que no lee nada, o si Windows no da ni un hilo.
    pub fn start(kind: Kind, sink: EventSink) -> Option<Self> {
        let every = match kind {
            Kind::Network | Kind::More => Duration::from_millis(2500),
            Kind::Volume => Duration::from_millis(1200),
            Kind::Battery => Duration::from_secs(4),
            Kind::Notifications => Duration::from_secs(2),
            // Nadie cambia la agenda mientras se mira.
            Kind::Calendar | Kind::Start => Duration::from_secs(600),
            Kind::Menu(_) => return None,
        };
        let (tx, rx) = mpsc::channel();
        let bell = tx.clone();
        let work = move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            {
                let mut source = Source::open(kind, &sink, bell);
                let mut last: Option<News> = None;
                let mut done = 0u32;
                let mut fresh = true;
                let mut first_read = true;
                loop {
                    let news = source.read();
                    // Tras una orden se cuenta aunque sea lo mismo: lo que se
                    // esperaba pudo no pasar.
                    if let Some(news) = news.filter(|n| fresh || last.as_ref() != Some(n)) {
                        last = Some(news.clone());
                        sink.send(AppEvent::Panel { news, done });
                    }
                    fresh = false;
                    // Lo que tarda (los dispositivos, los monitores) llega justo después de lo
                    // primero que se enseña.
                    let wait = match std::mem::take(&mut first_read) && kind.arrives_twice() {
                        true => Duration::from_millis(1),
                        false => source.soon().unwrap_or(every),
                    };
                    let first = match rx.recv_timeout(wait) {
                        Ok(Msg::Do(d)) => Some(d),
                        Ok(Msg::Look) => None,
                        Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => continue,
                    };
                    let (mut all, mut quit) = (Vec::from_iter(first), false);
                    while let Ok(m) = rx.try_recv() {
                        match m {
                            Msg::Do(d) => all.push(d),
                            Msg::Look => {}
                            Msg::Quit => quit = true,
                        }
                    }
                    done += all.len() as u32;
                    fresh = !all.is_empty();
                    for d in latest(all) {
                        source.act(&d);
                    }
                    if quit {
                        break;
                    }
                }
            }
            if com {
                unsafe { CoUninitialize() };
            }
        };
        match std::thread::Builder::new().name("panel".into()).spawn(work) {
            Ok(_) => Some(Self { tx, asked: 0 }),
            Err(e) => {
                crate::pwarn!("panel: no thread: {e}");
                None
            }
        }
    }

    pub fn ask(&mut self, what: Do) {
        if self.tx.send(Msg::Do(what)).is_ok() {
            self.asked += 1;
        }
    }

    /// Si una lectura con `done` órdenes hechas ya cuenta todas las pedidas.
    pub fn is_current(&self, done: u32) -> bool {
        done >= self.asked
    }
}

impl Drop for PanelService {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
    }
}

enum Source {
    More(screens::Screens, tray::Programs),
    Start(start::Programs),
    Network(net::Net),
    Sound(sound::Mixer),
    Power(screens::Screens, Option<Past>),
    Notes(notes::Reader),
    Agenda(agenda::Agenda),
}

impl Source {
    fn open(kind: Kind, sink: &EventSink, bell: Sender<Msg>) -> Self {
        match kind {
            Kind::More => Source::More(Default::default(), tray::Programs::new(sink.clone())),
            Kind::Start => Source::Start(Default::default()),
            Kind::Network => Source::Network(net::Net::open(bell)),
            Kind::Volume => Source::Sound(sound::Mixer::default()),
            Kind::Notifications => Source::Notes(notes::Reader::open()),
            Kind::Battery | Kind::Menu(_) => Source::Power(Default::default(), None),
            Kind::Calendar => Source::Agenda(agenda::Agenda::open()),
        }
    }

    /// Cuándo volver a leer, si no es a su ritmo.
    fn soon(&self) -> Option<Duration> {
        match self {
            Source::Network(n) => n.soon(),
            _ => None,
        }
    }

    fn read(&mut self) -> Option<News> {
        match self {
            Source::More(s, t) => {
                let (wifi, bluetooth) = net::radios();
                Some(News::More {
                    quick: notchi_core::panels::Quick {
                        wifi,
                        bluetooth,
                        dark: super::quick::is_dark(),
                        night: super::quick::night(),
                        show: screens::shown(),
                        quiet: quiet::read(),
                    },
                    power: notchi_core::panels::Power {
                        screens: s.read(),
                        ..power::read()
                    },
                    tray: t.read(),
                })
            }
            Source::Start(s) => s.read().map(News::Start),
            Source::Network(n) => Some(News::Network(n.read())),
            Source::Sound(m) => m.read().map(News::Sound),
            Source::Power(s, past) => Some(News::Power(notchi_core::panels::Power {
                screens: s.read(),
                past: past.clone(),
                ..power::read()
            })),
            Source::Notes(n) => n.read().map(|notes| News::Notes {
                notes,
                quiet: quiet::read(),
            }),
            Source::Agenda(a) => a.read().map(News::Agenda),
        }
    }

    fn act(&mut self, what: &Do) {
        let r = match (self, what) {
            (Source::Network(_), Do::Wifi(on)) => net::switch(true, *on),
            (Source::Network(_), Do::Bluetooth(on)) => net::switch(false, *on),
            (Source::Network(n), Do::Join(name)) => n.join(name),
            (Source::Network(n), Do::JoinWith(name, secret, auto)) => {
                n.join_with(name, secret, *auto);
                Ok(())
            }
            (Source::Network(n), Do::AutoJoin(name, on)) => n.auto_join(name, *on),
            (Source::Network(n), Do::Leave) => n.leave(),
            (Source::Network(n), Do::Scan) => {
                n.scan();
                Ok(())
            }
            (Source::Network(_), Do::Link(address, on)) => bt::link(address, *on),
            (Source::Sound(_), Do::Output(id) | Do::Input(id)) => sound::make_default(id).map_err(|e| e.to_string()),
            (Source::Sound(_), Do::MicLevel(level)) => sound::set_mic(*level).map_err(|e| e.to_string()),
            (Source::Sound(m), Do::AppMute(name, on)) => {
                m.mute(name, *on);
                Ok(())
            }
            (Source::Sound(m), Do::AppVolume(name, level)) => {
                m.set(name, *level);
                Ok(())
            }
            (Source::More(..), Do::Dark(on)) => super::quick::set_dark(*on).map_err(|e| e.to_string()),
            (Source::More(..), Do::Night(on)) => super::quick::set_night(*on),
            (Source::More(..), Do::Airplane(on)) => net::airplane(*on),
            (Source::More(..), Do::Show(s)) => screens::show(*s, true),
            (Source::More(..), Do::Tray(key, right)) => tray::click(*key, *right),
            (Source::More(..), Do::Quiet(on)) => quiet::set(*on).map_err(|e| e.to_string()),
            (Source::Power(s, _) | Source::More(s, _), Do::Screen(i, level)) => s.set(*i, *level),
            (Source::Power(_, past), Do::BatteryPast) => {
                let read = power::past();
                // Aunque no se pueda leer hay que dejar de esperarlo.
                *past = Some(read.as_ref().cloned().unwrap_or_default());
                read.map(|_| ()).map_err(|e| format!("battery report: {e}"))
            }
            (Source::Power(..) | Source::More(..), Do::Saver(on)) => power::set_saver(*on),
            (Source::Power(..) | Source::More(..), Do::Mode(m)) => power::set_mode(*m),
            (Source::Power(..) | Source::More(..), Do::Brightness(b)) => power::set_brightness(*b),
            (Source::Notes(n), Do::Dismiss(ids)) => n.dismiss(ids),
            (Source::Notes(_), Do::Quiet(on)) => quiet::set(*on).map_err(|e| e.to_string()),
            (Source::Agenda(a), Do::Days(from, to, day)) => {
                a.look(*from, *to, *day);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = r {
            crate::pwarn!("panel: Windows did not do it: {e}");
        }
    }
}

/// Un texto de Windows terminado en NUL.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::panels::Notes;

    /// En este PC, a mano: lee cada panel y repite el valor que ya hay, que no
    /// cambia nada. Solo cuenta; no escribe nombres de redes ni avisos.
    #[test]
    #[ignore = "reads this PC"]
    fn this_pc() {
        println!("{:?}", crate::services::touchpad::look());
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let t = std::time::Instant::now();
        let mut a = agenda::Agenda::open();
        let d = |month, day| notchi_core::datetime::Date { year: 2026, month, day };
        a.look(d(12, 1), d(12, 31), d(12, 1));
        println!("agenda {} ms: {} in a month", t.elapsed().as_millis(), a.read().unwrap().len());
        let (tx, _rx) = mpsc::channel();
        let sink = EventSink::new(tx, crate::events::SendHwnd(0));
        for kind in [
            Kind::Start,
            Kind::More,
            Kind::Network,
            Kind::Volume,
            Kind::Battery,
            Kind::Notifications,
        ] {
            let t = std::time::Instant::now();
            let mut s = Source::open(kind, &sink, mpsc::channel().0);
            let news = s.read().or_else(|| s.read()).expect("something to show");
            let ms = t.elapsed().as_millis();
            match news {
                News::Network(n) => {
                    let on = n.list.iter().filter(|w| w.connected).count();
                    println!(
                        "network {ms} ms: {:?} {:?} {} networks, {on} connected, hidden {}",
                        n.wifi,
                        n.bluetooth,
                        n.list.len(),
                        n.hidden
                    );
                    let t = std::time::Instant::now();
                    let Some(News::Network(n)) = s.read() else { panic!("no network") };
                    let count = |f: fn(&notchi_core::panels::Device) -> bool| n.devices.iter().flatten().filter(|d| f(d)).count();
                    println!(
                        "  {} ms with {} devices: {} connected, {} with sound, {} with a battery; sign in {}",
                        t.elapsed().as_millis(),
                        count(|_| true),
                        count(|d| d.connected),
                        count(|d| d.audio),
                        count(|d| d.battery.is_some()),
                        n.sign_in
                    );
                    if n.wifi == Some(notchi_core::panels::Radio::On) {
                        println!("  wifi on again: {:?}", net::switch(true, true));
                    }
                }
                News::Start(a) => println!("start {ms} ms: {} apps, {} pinned", a.all.len(), a.pinned.len()),
                News::More { quick: n, tray, .. } => {
                    let count = tray.map(|t| (t.len(), t.iter().filter(|i| !i.icon.is_empty()).count()));
                    println!("more {ms} ms: background programs and their pictures {count:?}");
                    println!("  night light {:?}, two screens {:?}, airplane {:?}", n.night, n.show, n.airplane());
                    use notchi_core::panels::Show;
                    for s in [Show::Pc, Show::Same, Show::Wide, Show::Other] {
                        println!("  would show {s:?}: {:?}", screens::show(s, false));
                    }
                    println!("  dark {}, same again: {:?}", n.dark, super::super::quick::set_dark(n.dark));
                }
                News::Sound(n) => {
                    println!(
                        "sound {ms} ms: {} outputs, {} microphones, mic {:?}, {} programs",
                        n.outputs.len(),
                        n.inputs.len(),
                        n.mic,
                        n.apps.len()
                    );
                    if let Some(m) = n.mic {
                        println!("  same microphone again: {:?}", sound::set_mic(m.level));
                    }
                    if let Some(o) = n.outputs.iter().find(|o| o.current) {
                        println!("  same output again: {:?}", sound::make_default(&o.id));
                    }
                }
                News::Power(p) => {
                    println!("power {ms} ms: {p:?}");
                    let t = std::time::Instant::now();
                    if let Some(News::Power(p)) = s.read() {
                        println!("  {} ms with {} external screens", t.elapsed().as_millis(), p.screens.len());
                    }
                    let t = std::time::Instant::now();
                    let past = power::past().expect("a battery report");
                    println!(
                        "  report {} ms: {} points, a line {}, {:?} of {:?} s",
                        t.elapsed().as_millis(),
                        past.points.len(),
                        past.line().is_some(),
                        past.full_s,
                        past.new_s
                    );
                    println!("  same mode again: {:?}", p.mode.map(power::set_mode));
                    println!("  same brightness again: {:?}", p.brightness.map(power::set_brightness));
                }
                News::Notes { notes, quiet } => {
                    match notes {
                        Notes::List(l) => println!("notes {ms} ms: {}, do not disturb {quiet:?}", l.len()),
                        Notes::NoAccess => println!("notes {ms} ms: no access, do not disturb {quiet:?}"),
                    }
                    println!("  same do not disturb again: {:?}", quiet.map(quiet::set));
                }
                News::Agenda(_) => unreachable!(),
            }
        }
    }
}
