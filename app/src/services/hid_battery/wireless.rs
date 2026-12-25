//! Los lectores de BatTray (el crate `brimsy-devices`) como una fuente más del
//! libro de dispositivos: ratones, teclados, cascos y mandos de 2,4 GHz, los
//! auriculares que dicen lo de cada lado y los SAI. Trabajan en el hilo
//! `notchi-hidbat`, por turnos con los de aquí: dos que preguntan a la vez a
//! una misma interfaz se quitarían las respuestas.

use super::hid::{HidInfo, ROOT_CONTAINER};
use brimsy_devices::{Connection, Extra, Kind, Part, Poller, Reading};
use notchi_core::devices::{Battery, DeviceId, DeviceKind, DeviceReading, Link, Parts, Source, Via};
use notchi_core::t;
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct Wireless {
    poller: Poller,
}

/// Lo que se leyó en una ronda.
#[derive(Default)]
pub struct Found {
    pub readings: Vec<DeviceReading>,
    /// Los fabricantes de los mandos leídos.
    pub pad_makers: Vec<u16>,
}

impl Wireless {
    /// `stop` corta una ronda a medias; `wake`, cuando un dispositivo que lo
    /// anuncia se despierta. Se crea en el hilo que lo usa.
    pub fn new(stop: Arc<AtomicBool>, wake: impl Fn() + Send + Sync + 'static) -> Self {
        // El uso HID estándar y el nivel que da Windows por Bluetooth ya se
        // leen aquí, igual de bien.
        let mut poller = Poller::new(stop, Extra::default());
        poller.on_wake(wake);
        Self { poller }
    }

    /// Una ronda, sin tocar los dispositivos que ya leyó otro (`done`).
    pub fn round(&mut self, done: &[DeviceReading]) -> Found {
        let leave: HashSet<String> = done.iter().filter_map(|r| r.id.guid()).map(unbraced).collect();
        let mut found = Found::default();
        for r in self.poller.poll(&leave) {
            if let (Kind::Gamepad, Some((maker, _))) = (r.kind, r.usb) {
                found.pad_makers.push(maker);
            }
            found.readings.push(translate(r));
        }
        found
    }
}

impl Found {
    /// Si ya se leyó el dispositivo de esta colección: no hace falta que otro
    /// le pregunte lo mismo.
    pub fn covers(&self, info: &HidInfo) -> bool {
        let id = match &info.container {
            Some(g) => return self.readings.iter().any(|r| r.id.guid() == Some(g)),
            None => DeviceId::hid(info.collection.vid, info.collection.pid, None),
        };
        self.readings.iter().any(|r| r.id == id)
    }
}

/// BatTray escribe el contenedor en minúsculas y sin llaves; el resto de la
/// app, `{GUID}` en mayúsculas, que es lo que guardan los ajustes.
fn braced(guid: &str) -> String {
    format!("{{{guid}}}").to_uppercase()
}

fn unbraced(guid: &str) -> String {
    guid.trim_matches(['{', '}']).to_lowercase()
}

fn id_of(r: &Reading) -> DeviceId {
    let guid = r.container.as_deref().map(braced).filter(|g| g != ROOT_CONTAINER);
    match (guid, r.slot.as_deref(), r.usb) {
        // Unos cascos de Logitech con el protocolo viejo: su receptor solo
        // lleva uno, como los que contestan en 0xFF.
        (Some(g), Some("hs"), _) => DeviceId::container(&g, Some(0xFF)),
        (Some(g), Some(slot), _) => DeviceId::sibling(&g, slot),
        (Some(g), None, _) => DeviceId::container(&g, None),
        (None, slot, Some((vid, pid))) => DeviceId::hid(vid, pid, slot.and_then(|s| s.parse().ok())),
        (None, ..) => DeviceId(r.id.clone()),
    }
}

fn translate(r: Reading) -> DeviceReading {
    let level = |p: Option<Part>| p.map(|p| p.percent).filter(|p| *p <= 100);
    // Dormido, el nivel es el de antes: el libro ya lo guarda, con su hora.
    let percent = r.percent.filter(|p| *p <= 100 && !r.sleeping);
    DeviceReading {
        id: id_of(&r),
        source: Source::Vendor,
        kind: match r.kind {
            Kind::Mouse => DeviceKind::Mouse,
            Kind::Keyboard => DeviceKind::Keyboard,
            Kind::Headset => DeviceKind::Headset,
            Kind::Gamepad => DeviceKind::Gamepad,
            Kind::Speaker | Kind::Ups | Kind::Other => DeviceKind::Other,
        },
        battery: percent.map(|percent| Battery {
            percent,
            charging: r.charging,
        }),
        parts: if percent.is_some() {
            Parts {
                left: level(r.left),
                right: level(r.right),
                case: level(r.case),
            }
        } else {
            Parts::default()
        },
        asleep: r.sleeping,
        link: Link {
            via: Some(match r.connection {
                Connection::Radio => Via::Receiver,
                Connection::Bluetooth => Via::Bluetooth,
                Connection::Cable => Via::Cable,
            }),
            address: None,
        },
        name: match r.name.as_str() {
            brimsy_devices::UNNAMED_MOUSE => t!("Ratón inalámbrico", "Wireless mouse").to_string(),
            _ => r.name,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::devices::table::Collection;

    const GUID: &str = "0a1b2c3d-0000-1111-2222-333344445555";
    const BRACED: &str = "{0A1B2C3D-0000-1111-2222-333344445555}";

    fn mouse(container: Option<&str>, slot: Option<&str>) -> Reading {
        Reading {
            id: "hid:00000000000000ff".into(),
            container: container.map(Into::into),
            slot: slot.map(Into::into),
            usb: Some((0x1532, 0x00C1)),
            name: "Mouse".into(),
            kind: Kind::Mouse,
            connection: Connection::Radio,
            percent: Some(55),
            charging: Some(false),
            sleeping: false,
            left: None,
            right: None,
            case: None,
        }
    }

    #[test]
    fn a_device_has_the_id_the_other_readers_give_it() {
        let id = |c, s| id_of(&mouse(c, s)).0;
        assert_eq!(id(Some(GUID), None), format!("ctr:{BRACED}"));
        assert_eq!(id(Some(GUID), Some("2")), DeviceId::container(BRACED, Some(2)).0);
        assert_eq!(id(Some(GUID), Some("hs")), DeviceId::container(BRACED, Some(255)).0);
        assert_eq!(id(Some(GUID), Some("kb")), format!("ctr:{BRACED}#kb"));
        assert_eq!(id(None, None), "hid:1532:00C1");
        let inside = unbraced(ROOT_CONTAINER);
        assert_eq!(id(Some(&inside), None), "hid:1532:00C1", "el del propio PC no une nada");
        assert_eq!(unbraced(BRACED), GUID);
    }

    #[test]
    fn asleep_leaves_the_old_level_to_the_book() {
        let mut r = mouse(Some(GUID), None);
        r.sleeping = true;
        let r = translate(r);
        assert!(r.asleep && r.battery.is_none());
        let mut wrong = mouse(Some(GUID), None);
        wrong.percent = Some(255);
        assert_eq!(translate(wrong).battery, None);
    }

    #[test]
    fn what_was_read_is_not_asked_again() {
        let info = |container: Option<&str>, pid| HidInfo {
            path: vec![0],
            collection: Collection {
                vid: 0x1532,
                pid,
                usage_page: 0xFF00,
                usage: 1,
                input_len: 0,
                output_len: 0,
                feature_len: 0,
            },
            instance_id: String::new(),
            container: container.map(Into::into),
            product: None,
        };
        let found = Found {
            readings: vec![translate(mouse(Some(GUID), Some("1"))), translate(mouse(None, None))],
            pad_makers: Vec::new(),
        };
        assert!(found.covers(&info(Some(BRACED), 1)));
        assert!(!found.covers(&info(Some("{OTHER}"), 0xC1)));
        assert!(found.covers(&info(None, 0xC1)));
        assert!(!found.covers(&info(None, 0xC2)));
    }
}
