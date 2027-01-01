//! La batería de los dispositivos inalámbricos (spec
//! `2026-11-18-baterias-dispositivos-design.md`): los tipos que comparten los
//! servicios y la UI, el libro que une las lecturas de un mismo dispositivo,
//! el aviso de batería baja, el ritmo de consulta y los protocolos.
//! Todo es lógica pura: los bytes llegan de `app`.

use serde::{Deserialize, Serialize};

pub mod alert;
pub mod book;
pub mod drain;
pub mod hidpp;
pub mod news;
pub mod schedule;
pub mod table;

pub use book::DeviceBook;
pub use drain::Drain;

/// Lo que es el dispositivo, para su icono y su nombre de reserva.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Mouse,
    Keyboard,
    Headset,
    Gamepad,
    Other,
}

/// De dónde sale una lectura. El orden de las variantes es la prioridad: si
/// un mismo dispositivo llega por varios caminos, manda la primera (spec 5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// El protocolo del fabricante (tabla, HID++, los lectores de BatTray).
    Vendor,
    /// El uso HID estándar de batería.
    HidStandard,
    Bluetooth,
    /// `Windows.Gaming.Input` o XInput.
    Gamepad,
    /// Solo se sabe que está: un ratón de cable, por ejemplo.
    Present,
}

/// Un porcentaje (0..=100) y, si el dispositivo lo dice, si está cargando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: Option<bool>,
}

/// Lo que queda en cada auricular y en su estuche, si lo dicen por separado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
}

impl Parts {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Identidad estable entre arranques (la guardan los ajustes para ocultar):
/// `ctr:{guid}[#ranura]` si hay contenedor PnP; si no, `hid:VVVV:PPPP[#n]`
/// o `xbox:{NonRoamableId}`. Dos aparatos de un mismo receptor que no tienen
/// ranura se distinguen por su nombre: `ctr:{guid}#kb`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn container(guid: &str, slot: Option<u8>) -> Self {
        match slot {
            Some(s) => DeviceId(format!("ctr:{guid}#{s}")),
            None => DeviceId(format!("ctr:{guid}")),
        }
    }

    /// El otro aparato `name` de un contenedor.
    pub fn sibling(guid: &str, name: &str) -> Self {
        DeviceId(format!("ctr:{guid}#{name}"))
    }

    /// Su contenedor PnP, sin la ranura.
    pub fn guid(&self) -> Option<&str> {
        self.0.strip_prefix("ctr:")?.split('#').next()
    }

    pub fn hid(vid: u16, pid: u16, n: Option<u8>) -> Self {
        match n {
            Some(n) => DeviceId(format!("hid:{vid:04X}:{pid:04X}#{n}")),
            None => DeviceId(format!("hid:{vid:04X}:{pid:04X}")),
        }
    }

    pub fn xbox(non_roamable: &str) -> Self {
        DeviceId(format!("xbox:{non_roamable}"))
    }
}

/// Por dónde llega al PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    /// Con su propio receptor.
    Receiver,
    Bluetooth,
    Cable,
    /// En un puerto USB, sin saber si es su cable o un receptor.
    Usb,
}

/// Cómo está conectado, si se sabe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub via: Option<Via>,
    /// La dirección Bluetooth, si desde aquí se puede conectar y soltar.
    pub address: Option<String>,
}

/// Una lectura de una fuente.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceReading {
    pub id: DeviceId,
    pub source: Source,
    pub name: String,
    pub kind: DeviceKind,
    /// `None` con `asleep`: no contestó y se conserva el último valor.
    pub battery: Option<Battery>,
    pub parts: Parts,
    pub asleep: bool,
    pub link: Link,
}

/// Lo que se enseña de un dispositivo, unidas sus fuentes.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: DeviceId,
    pub name: String,
    pub kind: DeviceKind,
    pub battery: Option<Battery>,
    pub parts: Parts,
    pub asleep: bool,
    /// Segundos monótonos de la última lectura con batería.
    pub seen_s: f64,
    /// La fuente que manda (para la lista de Ajustes).
    pub source: Source,
    pub link: Link,
}
