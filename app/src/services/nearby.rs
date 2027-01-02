//! Buscar dispositivos Bluetooth sin emparejar y emparejar uno, para la página
//! Dispositivos. Un hilo que nace al abrir la búsqueda y termina al cerrarla:
//! cerrada, no se busca nada.
//!
//! Dos `DeviceWatcher` (clásico y de baja energía) mandan lo que ven a ese
//! hilo. Una búsqueda de Windows dura medio minuto; se repite unas pocas veces
//! y luego descansa, hasta que se pida otra vez.
//!
//! Al log van cuentas y estados, nunca un nombre, una dirección ni un código.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use notchi_core::nearby::{shown, Answer, Do, Found, News, Question, Sighting};
use notchi_core::panels::Radio;
use windows::core::{IInspectable, Result, HSTRING};
use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationCustomPairing, DeviceInformationKind, DeviceInformationUpdate, DevicePairingKinds,
    DevicePairingRequestedEventArgs, DevicePairingResult, DevicePairingResultStatus, DeviceWatcher, DeviceWatcherStatus,
};
use windows::Foundation::Collections::IIterable;
use windows::Foundation::{
    AsyncOperationCompletedHandler, AsyncStatus, Deferral, EventRegistrationToken, IAsyncOperation, TypedEventHandler,
};

use super::bluetooth::{kind_said, Kind};
use super::panels::{self, bt};
use crate::events::{AppEvent, EventSink};

/// Cuántas veces se busca sin que nadie lo pida, y lo que se descansa entre
/// dos.
const ROUNDS: u32 = 4;
const PAUSE: Duration = Duration::from_secs(3);
/// Cada cuánto se mira si siguen ahí la radio y la búsqueda.
const LOOK: Duration = Duration::from_secs(2);
/// Lo más que se espera a un dispositivo que no contesta.
const PAIR_MOST: Duration = Duration::from_secs(60);

const PKEY_CAN_PAIR: &str = "System.Devices.Aep.CanPair";
const PKEY_IS_PAIRED: &str = "System.Devices.Aep.IsPaired";

enum Msg {
    Do(Do),
    Seen {
        round: u32,
        kind: Kind,
        info: DeviceInformation,
    },
    Changed {
        round: u32,
        update: DeviceInformationUpdate,
    },
    Gone {
        round: u32,
        id: String,
    },
    /// Ese buscador terminó su vuelta.
    Ended {
        round: u32,
        kind: Kind,
    },
    Asked {
        attempt: u32,
        question: Question,
        wait: Option<Wait>,
    },
    Result {
        attempt: u32,
        status: Option<DevicePairingResultStatus>,
    },
    Quit,
}

/// Windows espera la respuesta; al completar `deferral` sin aceptar, es un no.
/// Al soltarla sin contestar, también: si no, Windows seguiría esperando.
struct Wait {
    args: DevicePairingRequestedEventArgs,
    deferral: Option<Deferral>,
}

impl Wait {
    fn answer(mut self, a: &Answer) {
        let Some(deferral) = self.deferral.take() else { return };
        let done = match a {
            Answer::Yes => self.args.Accept(),
            Answer::Code(pin) => self.args.AcceptWithPin(&HSTRING::from(pin.as_str())),
            Answer::No => Ok(()),
        };
        if let Err(e) = done.and(deferral.Complete()) {
            crate::pwarn!("nearby: the answer did not arrive ({:#010x})", e.code().0);
        }
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        if let Some(d) = self.deferral.take() {
            let _ = d.Complete();
        }
    }
}

/// Quien oye lo que pregunta Windows por un dispositivo. Al soltarlo deja de
/// oír: en un segundo intento serían dos contestando a lo mismo.
struct Ear {
    custom: DeviceInformationCustomPairing,
    token: EventRegistrationToken,
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.custom.RemovePairingRequested(self.token);
    }
}

/// La búsqueda en marcha. Al soltarla termina, sin esperarla.
pub struct Finder {
    tx: Sender<Msg>,
}

impl Finder {
    /// `gen` va con cada noticia: las de una búsqueda ya cerrada no cuentan.
    pub fn start(gen: u32, sink: EventSink) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let own = tx.clone();
        let work = move || {
            let _com = super::http::MtaGuard::new();
            Worker::new(gen, sink, own).run(rx);
        };
        match std::thread::Builder::new().name("notchi-nearby".into()).spawn(work) {
            Ok(_) => Some(Self { tx }),
            Err(e) => {
                crate::pwarn!("nearby: no thread: {e}");
                None
            }
        }
    }

    pub fn ask(&self, what: Do) {
        let _ = self.tx.send(Msg::Do(what));
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
    }
}

/// Un buscador. Al soltarlo se para.
struct Watch(DeviceWatcher);

impl Watch {
    fn start(kind: Kind, round: u32, tx: &Sender<Msg>) -> Result<Self> {
        let aqs = match kind {
            Kind::Classic => BluetoothDevice::GetDeviceSelectorFromPairingState(false),
            Kind::Le => BluetoothLEDevice::GetDeviceSelectorFromPairingState(false),
        }?;
        // Sin pedirle `CanPair`, el buscador dice de todos que no se pueden
        // emparejar, aunque se pueda.
        let props = [kind.class_key(), PKEY_CAN_PAIR, PKEY_IS_PAIRED].map(HSTRING::from).to_vec();
        let props = IIterable::<HSTRING>::try_from(props)?;
        let what = DeviceInformationKind::AssociationEndpoint;
        let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&aqs, &props, what)?;
        let t = tx.clone();
        w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, info| {
            if let Some(info) = info.clone() {
                let _ = t.send(Msg::Seen { round, kind, info });
            }
            Ok(())
        }))?;
        let t = tx.clone();
        w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
            if let Some(update) = u.clone() {
                let _ = t.send(Msg::Changed { round, update });
            }
            Ok(())
        }))?;
        let t = tx.clone();
        w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
            if let Some(id) = u.as_ref().and_then(|u| u.Id().ok()) {
                let _ = t.send(Msg::Gone {
                    round,
                    id: id.to_string_lossy(),
                });
            }
            Ok(())
        }))?;
        // Windows pide los cuatro para avisar de todo lo demás; y uno parado
        // por un fallo también ha terminado su vuelta.
        let ended = |t: Sender<Msg>| {
            TypedEventHandler::<DeviceWatcher, IInspectable>::new(move |_, _| {
                let _ = t.send(Msg::Ended { round, kind });
                Ok(())
            })
        };
        w.EnumerationCompleted(&ended(tx.clone()))?;
        w.Stopped(&ended(tx.clone()))?;
        w.Start()?;
        Ok(Self(w))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let running = [DeviceWatcherStatus::Started, DeviceWatcherStatus::EnumerationCompleted];
        if self.0.Status().is_ok_and(|s| running.contains(&s)) {
            let _ = self.0.Stop();
        }
    }
}

/// Uno a la vista, con lo que hace falta para emparejarlo.
struct Entry {
    info: DeviceInformation,
    kind: Kind,
    sighting: Sighting,
    round: u32,
    /// Desde cuándo no se le oye.
    quiet: Option<Instant>,
}

impl Entry {
    fn read(info: DeviceInformation, kind: Kind, round: u32) -> Option<Self> {
        let id = info.Id().ok()?.to_string_lossy();
        let pairing = info.Pairing().ok()?;
        // Una baliza, o uno que ya está: nada que ofrecer.
        if pairing.IsPaired().unwrap_or(false) || !pairing.CanPair().unwrap_or(true) {
            return None;
        }
        let name = info.Name().map(|n| n.to_string_lossy().trim().to_string()).unwrap_or_default();
        let found = Found {
            kind: kind_said(kind, &info, &name),
            name,
            id: id.clone(),
        };
        Some(Self {
            sighting: Sighting {
                found,
                address: bt::address_of(&id),
                low_energy: kind == Kind::Le,
            },
            info,
            kind,
            round,
            quiet: None,
        })
    }
}

/// El que se está emparejando.
struct Attempt {
    op: IAsyncOperation<DevicePairingResult>,
    wait: Option<Wait>,
    until: Instant,
    _ear: Ear,
}

struct Worker {
    gen: u32,
    sink: EventSink,
    tx: Sender<Msg>,
    watches: Vec<Watch>,
    round: u32,
    /// Las vueltas que quedan, los buscadores que aún no terminaron la suya, y
    /// cuándo empieza la siguiente.
    left: u32,
    busy: Vec<Kind>,
    next: Option<Instant>,
    entries: Vec<Entry>,
    /// Los que esta vuelta aún no se dejan emparejar: al ponerlos en ese modo,
    /// Windows solo cuenta el cambio.
    shut: Vec<(String, DeviceInformation, Kind)>,
    paired: Vec<String>,
    radio: Option<Option<Radio>>,
    /// Cuántos se vieron en esta vuelta, para el log.
    seen: usize,
    attempts: u32,
    attempt: Option<Attempt>,
    /// Lo último que se contó, para no repetirlo.
    told: Option<Vec<Found>>,
    searching: Option<bool>,
}

impl Worker {
    fn new(gen: u32, sink: EventSink, tx: Sender<Msg>) -> Self {
        Self {
            gen,
            sink,
            tx,
            watches: Vec::new(),
            round: 0,
            left: 0,
            busy: Vec::new(),
            next: None,
            entries: Vec::new(),
            shut: Vec::new(),
            paired: Vec::new(),
            radio: None,
            seen: 0,
            attempts: 0,
            attempt: None,
            told: None,
            searching: None,
        }
    }

    fn tell(&self, news: News) {
        self.sink.send(AppEvent::Nearby { gen: self.gen, news });
    }

    fn run(mut self, rx: Receiver<Msg>) {
        self.look_at_radio();
        loop {
            self.report();
            let until = [self.next, self.attempt.as_ref().map(|a| a.until)].into_iter().flatten().min();
            let wait = until.map_or(LOOK, |t| t.saturating_duration_since(Instant::now()).min(LOOK));
            match rx.recv_timeout(wait) {
                Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(m) => self.handle(m),
                Err(RecvTimeoutError::Timeout) => self.look_at_radio(),
            }
            // Lo que llegó junto se cuenta de una vez.
            let mut quit = false;
            while let Ok(m) = rx.try_recv() {
                match m {
                    Msg::Quit => quit = true,
                    m => self.handle(m),
                }
            }
            if quit {
                break;
            }
            self.on_time();
        }
        self.cancel();
    }

    fn look_at_radio(&mut self) {
        let radio = panels::bluetooth_radio();
        let was = self.radio.replace(radio);
        if was == Some(radio) {
            return;
        }
        self.tell(News::Radio(radio));
        if radio == Some(Radio::On) {
            self.begin();
        } else {
            self.rest();
            self.entries.clear();
            self.shut.clear();
            if self.attempt.is_some() {
                self.cancel();
                self.failed("Bluetooth went off");
            }
        }
    }

    /// Empieza a buscar, con todas sus vueltas por delante.
    fn begin(&mut self) {
        // La página ya enseña que se busca: si no se puede, hay que decirlo.
        self.searching = None;
        if self.attempt.is_some() || self.radio != Some(Some(Radio::On)) {
            return;
        }
        self.left = ROUNDS;
        self.search();
    }

    fn search(&mut self) {
        self.watches.clear();
        self.next = None;
        self.left = self.left.saturating_sub(1);
        self.round += 1;
        self.seen = 0;
        // Uno que se quitó de Windows con la búsqueda abierta vuelve a salir.
        self.paired = bt::paired();
        self.busy.clear();
        self.shut.clear();
        for kind in Kind::ALL {
            match Watch::start(kind, self.round, &self.tx) {
                Ok(w) => {
                    self.watches.push(w);
                    self.busy.push(kind);
                }
                Err(e) => crate::pwarn!("nearby: no {} search ({:#010x})", kind.label(), e.code().0),
            }
        }
    }

    /// Deja de buscar; lo encontrado se queda.
    fn rest(&mut self) {
        self.watches.clear();
        self.busy.clear();
        self.next = None;
        self.left = 0;
    }

    /// Muchos se anuncian a ratos y Windows los da por idos entre medias: se
    /// quedan un poco, para que la lista no salte bajo el puntero.
    fn fell_quiet(&mut self, who: impl Fn(&Entry) -> bool) {
        let now = Instant::now();
        for e in self.entries.iter_mut().filter(|e| who(e)) {
            e.quiet.get_or_insert(now);
        }
    }

    fn on_time(&mut self) {
        let now = Instant::now();
        self.entries.retain(|e| !notchi_core::nearby::left(e.quiet.map(|q| now - q)));
        if self.next.is_some_and(|t| now >= t) {
            self.search();
        }
        if self.attempt.as_ref().is_some_and(|a| now >= a.until) {
            self.cancel();
            self.failed("no answer");
        }
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Do(d) => self.act(d),
            Msg::Seen { round, kind, info } if round == self.round => {
                self.seen += 1;
                self.keep(info, kind);
            }
            Msg::Changed { round, update } if round == self.round => {
                let id = update.Id().map(|i| i.to_string_lossy()).unwrap_or_default();
                let known = self.entries.iter().find(|e| e.sighting.found.id == id);
                let known = known.map(|e| (e.info.clone(), e.kind));
                let shut = || self.shut.iter().find(|s| s.0 == id).map(|s| (s.1.clone(), s.2));
                let Some((info, kind)) = known.or_else(shut) else {
                    return;
                };
                if info.Update(&update).is_ok() {
                    self.keep(info, kind);
                }
            }
            Msg::Gone { round, id } if round == self.round => {
                self.shut.retain(|s| s.0 != id);
                self.fell_quiet(|e| e.sighting.found.id == id);
            }
            Msg::Ended { round, kind } if round == self.round && !self.busy.is_empty() => {
                self.busy.retain(|k| *k != kind);
                if self.busy.is_empty() {
                    // Los que esta vuelta ya no vio.
                    self.fell_quiet(|e| e.round != round);
                    crate::pinfo!("nearby: {} seen, {} can be paired", self.seen, self.entries.len());
                    self.next = (self.left > 0).then(|| Instant::now() + PAUSE);
                    if self.next.is_none() {
                        // La última: sin soltarlos, seguirían gastando radio.
                        self.watches.clear();
                    }
                }
            }
            Msg::Asked { attempt, question, wait } => match self.attempt.as_mut().filter(|_| attempt == self.attempts) {
                Some(a) => {
                    a.wait = wait;
                    a.until = Instant::now() + PAIR_MOST;
                    self.tell(News::Ask(question));
                }
                None => {
                    if let Some(w) = wait {
                        w.answer(&Answer::No);
                    }
                }
            },
            Msg::Result { attempt, status } if attempt == self.attempts && self.attempt.is_some() => {
                self.attempt = None;
                match status {
                    Some(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired) => {
                        crate::pinfo!("nearby: paired");
                        self.tell(News::Paired);
                    }
                    s => self.failed(&format!("status {:?}", s.map(|s| s.0))),
                }
            }
            _ => {}
        }
    }

    /// Uno nuevo, al final; uno que ya estaba, en su sitio.
    fn keep(&mut self, info: DeviceInformation, kind: Kind) {
        let id = info.Id().map(|i| i.to_string_lossy()).unwrap_or_default();
        let at = self.entries.iter().position(|e| e.sighting.found.id == id);
        self.shut.retain(|s| s.0 != id);
        match (at, Entry::read(info.clone(), kind, self.round)) {
            (Some(i), Some(e)) => self.entries[i] = e,
            (None, Some(e)) => self.entries.push(e),
            (at, None) => {
                if let Some(i) = at {
                    self.entries.remove(i);
                }
                self.shut.push((id, info, kind));
            }
        }
    }

    fn act(&mut self, d: Do) {
        match d {
            Do::Pair(f) => self.pair(&f.id),
            Do::Answer(Answer::No) | Do::Leave => {
                self.cancel();
                self.begin();
            }
            Do::Answer(a) => {
                if let Some(w) = self.attempt.as_mut().and_then(|a| a.wait.take()) {
                    w.answer(&a);
                }
            }
            Do::Again => self.begin(),
            Do::TurnOn => {
                if let Err(e) = panels::turn_bluetooth_on() {
                    crate::pwarn!("nearby: Bluetooth stays off: {e}");
                }
                // Aunque siga igual hay que decirlo: la página lo espera.
                self.radio = None;
                self.look_at_radio();
            }
        }
    }

    fn pair(&mut self, id: &str) {
        self.cancel();
        // Buscar y emparejar a la vez se estorban: es la misma radio.
        self.rest();
        let info = self.entries.iter().find(|e| e.sighting.found.id == id).map(|e| e.info.clone());
        let Some(info) = info else {
            return self.failed("it is gone");
        };
        self.attempts += 1;
        match ask_windows(&info, self.attempts, &self.tx) {
            Ok((op, ear)) => {
                self.attempt = Some(Attempt {
                    _ear: ear,
                    op,
                    wait: None,
                    until: Instant::now() + PAIR_MOST,
                })
            }
            Err(e) => self.failed(&format!("{:#010x}", e.code().0)),
        }
    }

    fn failed(&mut self, why: &str) {
        crate::pinfo!("nearby: not paired ({why})");
        self.attempt = None;
        self.tell(News::Failed);
        self.begin();
    }

    fn cancel(&mut self) {
        let Some(a) = self.attempt.take() else { return };
        if let Some(w) = a.wait {
            w.answer(&Answer::No);
        }
        let _ = a.op.Cancel();
    }

    fn report(&mut self) {
        let searching = !self.busy.is_empty() || self.next.is_some();
        if self.radio == Some(Some(Radio::On)) && self.searching != Some(searching) {
            self.searching = Some(searching);
            self.tell(News::Searching(searching));
        }
        let all: Vec<Sighting> = self.entries.iter().map(|e| e.sighting.clone()).collect();
        let list = shown(&all, &self.paired);
        if self.told.as_ref() != Some(&list) {
            self.told = Some(list.clone());
            self.tell(News::List(list));
        }
    }
}

/// Pide a Windows que empareje; lo que pregunte y lo que salga llega por `tx`.
fn ask_windows(info: &DeviceInformation, attempt: u32, tx: &Sender<Msg>) -> Result<(IAsyncOperation<DevicePairingResult>, Ear)> {
    let custom = info.Pairing()?.Custom()?;
    let t = tx.clone();
    let token = custom.PairingRequested(
        &TypedEventHandler::<DeviceInformationCustomPairing, DevicePairingRequestedEventArgs>::new(move |_, args| {
            let Some(args) = args.as_ref() else { return Ok(()) };
            let pin = || args.Pin().map(|p| p.to_string_lossy()).unwrap_or_default();
            let (question, waits) = match args.PairingKind()? {
                // El clic en su fila ya fue decir que sí.
                DevicePairingKinds::ConfirmOnly => return args.Accept(),
                DevicePairingKinds::DisplayPin => {
                    args.Accept()?;
                    (Question::Type(pin()), false)
                }
                DevicePairingKinds::ConfirmPinMatch => (Question::Same(pin()), true),
                DevicePairingKinds::ProvidePin => (Question::Give, true),
                _ => return Ok(()),
            };
            let wait = match waits {
                true => Some(Wait {
                    args: args.clone(),
                    deferral: Some(args.GetDeferral()?),
                }),
                false => None,
            };
            let _ = t.send(Msg::Asked { attempt, question, wait });
            Ok(())
        }),
    )?;
    let ear = Ear { custom, token };
    let kinds = DevicePairingKinds::ConfirmOnly
        | DevicePairingKinds::DisplayPin
        | DevicePairingKinds::ConfirmPinMatch
        | DevicePairingKinds::ProvidePin;
    let op = ear.custom.PairAsync(kinds)?;
    let t = tx.clone();
    op.SetCompleted(&AsyncOperationCompletedHandler::<DevicePairingResult>::new(move |op, how| {
        let done = op.as_ref().filter(|_| how == AsyncStatus::Completed);
        let status = done.and_then(|o| o.GetResults().ok()).and_then(|r| r.Status().ok());
        let _ = t.send(Msg::Result { attempt, status });
        Ok(())
    }))?;
    Ok((op, ear))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_again_is_always_answered() {
        let (out, heard) = mpsc::channel();
        let (tx, _rx) = mpsc::channel();
        let mut w = Worker::new(1, EventSink::new(out, crate::events::SendHwnd(0)), tx);
        let told = |w: &mut Worker| {
            w.report();
            let all: Vec<AppEvent> = heard.try_iter().collect();
            all.iter().any(|e| {
                matches!(
                    e,
                    AppEvent::Nearby {
                        news: News::Searching(false),
                        ..
                    }
                )
            })
        };
        w.radio = Some(Some(Radio::On));
        assert!(told(&mut w) && !told(&mut w), "una vez");
        // Nada que buscar, como cuando Windows no deja empezar: se dice igual.
        w.radio = None;
        w.act(Do::Again);
        w.radio = Some(Some(Radio::On));
        assert!(told(&mut w));
    }

    /// En este PC, a mano: busca un momento y cuenta lo que ve. No empareja
    /// nada y no escribe ningún nombre.
    #[test]
    #[ignore = "searches with this PC's radio"]
    fn this_pc() {
        let (tx, rx) = mpsc::channel();
        let sink = EventSink::new(tx, crate::events::SendHwnd(0));
        let finder = Finder::start(7, sink).unwrap();
        let until = Instant::now() + Duration::from_secs(45);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let Ok(AppEvent::Nearby { gen: 7, news }) = rx.recv_timeout(left) else {
                break;
            };
            match news {
                News::List(l) => {
                    let known = l.iter().filter(|f| f.kind != notchi_core::devices::DeviceKind::Other).count();
                    println!("{} found, {known} of a known kind", l.len());
                }
                News::Radio(r) => println!("radio {r:?}"),
                News::Searching(on) => println!("searching {on}"),
                _ => panic!("nobody asked to pair"),
            }
        }
        drop(finder);
    }
}
