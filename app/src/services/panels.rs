//! Lo que enseña el panel abierto dentro del notch, leído de Windows: un hilo
//! que nace al abrirlo y termina al cerrarlo. Mientras vive vuelve a leer cada
//! par de segundos y hace lo que se pide; cerrado, nada de esto gasta.
//!
//! Cada lectura dice cuántas órdenes se habían hecho ya: así una que empezó
//! antes de un clic no deshace en pantalla lo que ese clic acaba de cambiar.
//!
//! Las llamadas son las mismas que usa el centro de control de Rusty Files
//! (MIT, de gelenmedya), donde llevan tiempo probadas.

mod net;
mod notes;
mod power;
mod sound;

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use notchi_core::panels::{latest, Do, Kind, News};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use crate::events::{AppEvent, EventSink};

enum Msg {
    Do(Do),
    Quit,
}

/// El hilo del panel abierto. Al soltarlo termina solo, sin esperarlo.
pub struct PanelService {
    tx: Sender<Msg>,
    asked: u32,
}

impl PanelService {
    /// `None` para el calendario, que no lee nada de Windows.
    pub fn start(kind: Kind, sink: EventSink) -> Option<Self> {
        let every = match kind {
            Kind::Network => Duration::from_millis(2500),
            Kind::Volume => Duration::from_millis(1200),
            Kind::Battery => Duration::from_secs(4),
            Kind::Notifications => Duration::from_secs(2),
            Kind::Calendar => return None,
        };
        let (tx, rx) = mpsc::channel();
        let work = move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            {
                let mut source = Source::open(kind);
                let mut last: Option<News> = None;
                let mut done = 0u32;
                let mut fresh = true;
                loop {
                    let news = source.read();
                    // Tras una orden se cuenta aunque sea lo mismo: lo que se
                    // esperaba pudo no pasar.
                    if let Some(news) = news.filter(|n| fresh || last.as_ref() != Some(n)) {
                        last = Some(news.clone());
                        sink.send(AppEvent::Panel { news, done });
                    }
                    fresh = false;
                    let first = match rx.recv_timeout(every) {
                        Ok(Msg::Do(d)) => d,
                        Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => continue,
                    };
                    let (mut all, mut quit) = (vec![first], false);
                    while let Ok(m) = rx.try_recv() {
                        match m {
                            Msg::Do(d) => all.push(d),
                            Msg::Quit => quit = true,
                        }
                    }
                    done += all.len() as u32;
                    fresh = true;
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
    Network(net::Net),
    Sound(sound::Mixer),
    Power,
    Notes(notes::Reader),
}

impl Source {
    fn open(kind: Kind) -> Self {
        match kind {
            Kind::Network => Source::Network(net::Net::open()),
            Kind::Volume => Source::Sound(sound::Mixer::default()),
            Kind::Notifications => Source::Notes(notes::Reader::open()),
            Kind::Battery | Kind::Calendar => Source::Power,
        }
    }

    fn read(&mut self) -> Option<News> {
        match self {
            Source::Network(n) => Some(News::Network(n.read())),
            Source::Sound(m) => m.read().map(News::Sound),
            Source::Power => Some(News::Power(power::read())),
            Source::Notes(n) => n.read().map(News::Notes),
        }
    }

    fn act(&mut self, what: &Do) {
        let r = match (self, what) {
            (Source::Network(_), Do::Wifi(on)) => net::switch(true, *on),
            (Source::Network(_), Do::Bluetooth(on)) => net::switch(false, *on),
            (Source::Network(n), Do::Join(name)) => n.join(name),
            (Source::Sound(_), Do::Output(id)) => sound::make_default(id).map_err(|e| e.to_string()),
            (Source::Sound(m), Do::AppVolume(name, level)) => {
                m.set(name, *level);
                Ok(())
            }
            (Source::Power, Do::Mode(m)) => power::set_mode(*m),
            (Source::Power, Do::Brightness(b)) => power::set_brightness(*b),
            (Source::Notes(n), Do::Dismiss(ids)) => n.dismiss(ids),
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
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for kind in [Kind::Network, Kind::Volume, Kind::Battery, Kind::Notifications] {
            let t = std::time::Instant::now();
            let mut s = Source::open(kind);
            let news = s.read().expect("something to show");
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
                    if n.wifi == Some(notchi_core::panels::Radio::On) {
                        println!("  wifi on again: {:?}", net::switch(true, true));
                    }
                }
                News::Sound(n) => {
                    println!("sound {ms} ms: {} outputs, {} programs", n.outputs.len(), n.apps.len());
                    if let Some(o) = n.outputs.iter().find(|o| o.current) {
                        println!("  same output again: {:?}", sound::make_default(&o.id));
                    }
                }
                News::Power(p) => {
                    println!("power {ms} ms: {p:?}");
                    println!("  same mode again: {:?}", p.mode.map(power::set_mode));
                    println!("  same brightness again: {:?}", p.brightness.map(power::set_brightness));
                }
                News::Notes(Notes::List(l)) => println!("notes {ms} ms: {}", l.len()),
                News::Notes(Notes::NoAccess) => println!("notes {ms} ms: no access"),
            }
        }
    }
}
