//! Silenciar el micrófono desde cualquier sitio, y saber cómo está
//! (`notchi_core::microphone`). Un hilo hace las dos cosas: nace la primera vez
//! que hacen falta y duerme en un `recv`. Mientras importa (un programa usa el
//! micrófono, se ve el panel de sonido, o la tecla de silencio saca su HUD) le
//! pide a Windows que avise de los cambios; nada sondea.
//!
//! Al irse, el micrófono se queda como lo dejó el usuario.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use notchi_core::microphone::State;
use windows::core::{implement, Result, PCWSTR};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
    MMDeviceEnumerator, AUDCLNT_E_DEVICE_INVALIDATED, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

use super::audio::device_id;
use crate::events::{AppEvent, EventSink};

enum Msg {
    /// Callarlo, o que vuelva a oír: lo contrario de como esté.
    Press,
    Set(bool),
    /// Avisar de los cambios, o dejar de hacerlo.
    Listen(bool),
    /// Alguien calló un micrófono, o lo contrario.
    Look,
    /// El micrófono por defecto es otro, o ya no hay.
    Devices,
    Quit,
}

/// Al soltarlo el hilo termina solo, sin esperarlo.
pub struct Microphone {
    tx: Sender<Msg>,
}

impl Microphone {
    pub fn start(sink: EventSink) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let ear = tx.clone();
        // Sin `background_thread`: contesta a una tecla.
        let work = move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            work(&sink, &rx, ear);
            if com {
                unsafe { CoUninitialize() };
            }
        };
        match std::thread::Builder::new().name("microphone".into()).spawn(work) {
            Ok(_) => Some(Self { tx }),
            Err(e) => {
                crate::pwarn!("microphone: no thread: {e}");
                None
            }
        }
    }

    /// Lo calla o le quita el silencio; contesta con un `AppEvent::Microphone`.
    pub fn press(&self) {
        let _ = self.tx.send(Msg::Press);
    }

    pub fn set(&self, muted: bool) {
        let _ = self.tx.send(Msg::Set(muted));
    }

    pub fn listen(&self, on: bool) {
        let _ = self.tx.send(Msg::Listen(on));
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
    }
}

fn work(sink: &EventSink, rx: &Receiver<Msg>, tx: Sender<Msg>) {
    let tell = |state, asked| sink.send(AppEvent::Microphone { news: false, state, asked });
    let all: IMMDeviceEnumerator = match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
        Ok(all) => all,
        Err(e) => {
            crate::pwarn!("microphone: Windows gives no devices ({e})");
            while let Ok(m) = rx.recv() {
                match m {
                    Msg::Press => tell(State::Missing, true),
                    Msg::Set(_) => tell(State::Missing, false),
                    Msg::Quit => return,
                    _ => {}
                }
            }
            return;
        }
    };
    let mut ear: Option<Ear> = None;
    let mut last = State::Unknown;
    'work: while let Ok(first) = rx.recv() {
        // Un cambio de dispositivo avisa una vez por papel: se mira una.
        let (mut look, mut devices) = (false, false);
        for m in std::iter::once(first).chain(rx.try_iter()) {
            match m {
                Msg::Press => {
                    if let Some(muted) = look_at(&all).pressed() {
                        mute(&all, muted);
                    }
                    // Lo que quedó de verdad, no lo que se pidió.
                    last = look_at(&all);
                    tell(last, true);
                }
                Msg::Set(muted) => {
                    mute(&all, muted);
                    last = look_at(&all);
                    tell(last, false);
                }
                Msg::Listen(true) => {
                    // Primero se escucha y luego se lee: un cambio entre medias
                    // no se pierde.
                    ear.get_or_insert_with(|| Ear::open(&all, &tx));
                    last = look_at(&all);
                    tell(last, false);
                }
                Msg::Listen(false) => ear = None,
                Msg::Look => look = true,
                Msg::Devices => devices = true,
                Msg::Quit => break 'work,
            }
        }
        let Some(ear) = &mut ear else { continue };
        if devices {
            ear.bind();
        }
        if look || devices {
            let now = look_at(&all);
            if now != last {
                last = now;
                // Otro dispositivo no es que alguien lo haya callado.
                let news = !devices;
                sink.send(AppEvent::Microphone {
                    news,
                    state: now,
                    asked: false,
                });
            }
        }
    }
}

/// Los micrófonos por defecto, el de siempre y el de las llamadas; uno solo si
/// son el mismo.
fn defaults(all: &IMMDeviceEnumerator) -> Vec<IAudioEndpointVolume> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for role in [eConsole, eCommunications] {
        // Sin ninguno, da error.
        let Ok(d) = (unsafe { all.GetDefaultAudioEndpoint(eCapture, role) }) else {
            continue;
        };
        let id = device_id(&d);
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        match unsafe { d.Activate(CLSCTX_ALL, None) } {
            Ok(v) => out.push(v),
            Err(e) => crate::pwarn!("microphone: no volume control ({e})"),
        }
    }
    out
}

/// Cómo están ahora.
pub fn look_at(all: &IMMDeviceEnumerator) -> State {
    let muted: Vec<bool> = defaults(all)
        .iter()
        .filter_map(|v| unsafe { v.GetMute() }.ok())
        .map(|m| m.as_bool())
        .collect();
    State::of(&muted)
}

fn mute(all: &IMMDeviceEnumerator, muted: bool) {
    for v in defaults(all) {
        if let Err(e) = unsafe { v.SetMute(muted, std::ptr::null()) } {
            crate::pwarn!("microphone: Windows did not do it ({e})");
        }
    }
}

/// Lo que se le ha pedido a Windows que avise; al soltarlo, deja de hacerlo.
struct Ear {
    all: IMMDeviceEnumerator,
    tx: Sender<Msg>,
    devices: Option<IMMNotificationClient>,
    mutes: Vec<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)>,
}

impl Ear {
    fn open(all: &IMMDeviceEnumerator, tx: &Sender<Msg>) -> Self {
        let client: IMMNotificationClient = DeviceClient { tx: tx.clone() }.into();
        let devices = match unsafe { all.RegisterEndpointNotificationCallback(&client) } {
            Ok(()) => Some(client),
            Err(e) => {
                crate::pwarn!("microphone: Windows does not tell of other devices ({e})");
                None
            }
        };
        let mut ear = Self {
            all: all.clone(),
            tx: tx.clone(),
            devices,
            mutes: Vec::new(),
        };
        ear.bind();
        ear
    }

    /// Escucha a los que son ahora los de por defecto. También si son los
    /// mismos: desconectar y volver a conectar deja mudo el objeto viejo.
    fn bind(&mut self) {
        self.unbind();
        for v in defaults(&self.all) {
            let callback: IAudioEndpointVolumeCallback = MuteCallback {
                tx: self.tx.clone(),
                seen: AtomicU8::new(u8::MAX),
            }
            .into();
            match unsafe { v.RegisterControlChangeNotify(&callback) } {
                Ok(()) => self.mutes.push((v, callback)),
                Err(e) => crate::pwarn!("microphone: Windows does not tell of changes ({e})"),
            }
        }
    }

    fn unbind(&mut self) {
        for (v, callback) in self.mutes.drain(..) {
            match unsafe { v.UnregisterControlChangeNotify(&callback) } {
                // Uno desconectado ya no está, ni su registro.
                Err(e) if e.code() != AUDCLNT_E_DEVICE_INVALIDATED => {
                    crate::pwarn!("microphone: UnregisterControlChangeNotify failed ({e})")
                }
                _ => {}
            }
        }
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        self.unbind();
        if let Some(client) = self.devices.take() {
            if let Err(e) = unsafe { self.all.UnregisterEndpointNotificationCallback(&client) } {
                crate::pwarn!("microphone: UnregisterEndpointNotificationCallback failed ({e})");
            }
        }
    }
}

// Las devoluciones llegan en hilos de Windows, desde donde no se puede tocar
// Core Audio: solo despiertan al nuestro.

#[implement(IAudioEndpointVolumeCallback)]
struct MuteCallback {
    tx: Sender<Msg>,
    /// Lo último que dijo: los programas de llamadas mueven el nivel sin parar,
    /// y eso no despierta a nadie.
    seen: AtomicU8,
}

impl IAudioEndpointVolumeCallback_Impl for MuteCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        // SAFETY: Core Audio pasa null o una estructura válida mientras dura
        // esta llamada; solo se lee un campo.
        if let Some(data) = unsafe { pnotify.as_ref() } {
            let muted = data.bMuted.as_bool() as u8;
            if self.seen.swap(muted, Ordering::Relaxed) != muted {
                let _ = self.tx.send(Msg::Look);
            }
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceClient {
    tx: Sender<Msg>,
}

impl IMMNotificationClient_Impl for DeviceClient_Impl {
    // Uno que se quita y vuelve deja mudo el objeto viejo, aunque siga siendo el
    // de por defecto.
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
        let _ = self.tx.send(Msg::Devices);
        Ok(())
    }

    fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
        if flow == eCapture && (role == eConsole || role == eCommunications) {
            let _ = self.tx.send(Msg::Devices);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En este PC, a mano: no cambia nada, solo mira y escucha un momento.
    #[test]
    #[ignore = "reads this PC's microphone"]
    fn this_pc() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let all: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.unwrap();
        let t = std::time::Instant::now();
        println!("microphone {:?}, {} ms", look_at(&all), t.elapsed().as_millis());
        let (tx, _rx) = mpsc::channel();
        let ear = Ear::open(&all, &tx);
        println!("listening to {}, devices {}", ear.mutes.len(), ear.devices.is_some());
    }
}
