//! Los dispositivos que no dicen su batería: un ratón de cable, un receptor
//! que nadie sabe leer. Solo sale lo que Windows ya cuenta al enumerar (qué
//! es y cómo se llama); no se les pregunta nada.

use super::hid::HidInfo;
use notchi_core::devices::{DeviceId, DeviceKind, DeviceReading, Link, Source, Via};
use notchi_core::t;
use std::collections::{BTreeMap, HashSet};

/// Las llaves de seguridad escriben como un teclado, y no lo son.
const FIDO_PAGE: u16 = 0xF1D0;
const LOGITECH: u16 = 0x046D;

/// Por USB y de fuera del PC: los de Bluetooth los dice su servicio, y los
/// mandos (`IG_` si son de Xbox), `Windows.Gaming.Input`.
fn plugged_in(i: &HidInfo) -> bool {
    let id = i.instance_id.to_ascii_uppercase();
    id.starts_with("HID\\VID_") && !id.contains("IG_")
}

fn is_receiver(name: &str) -> bool {
    let n = name.to_lowercase();
    ["receiver", "dongle", "2.4g"].iter().any(|w| n.contains(w))
}

/// Lo que es, por su nombre o por sus colecciones. Un teclado puede llevar una
/// de ratón, y al revés: manda la de la primera interfaz.
fn kind_of(all: &[&HidInfo], name: &str) -> Option<DeviceKind> {
    let at = |page, usage| {
        all.iter()
            .filter(|i| (i.collection.usage_page, i.collection.usage) == (page, usage))
            .map(|i| i.interface().unwrap_or(0))
            .min()
    };
    let (mouse, keys, headset) = (at(0x01, 0x02), at(0x01, 0x06), at(0x0B, 0x05));
    let n = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| n.contains(w));
    match (mouse, keys) {
        (None, None) => headset.map(|_| DeviceKind::Headset),
        (Some(_), _) if says(&["mouse"]) => Some(DeviceKind::Mouse),
        (_, Some(_)) if says(&["keyboard", "keypad"]) => Some(DeviceKind::Keyboard),
        _ if headset.is_some() || says(&["headset", "headphone"]) => Some(DeviceKind::Headset),
        (Some(m), Some(k)) if k < m => Some(DeviceKind::Keyboard),
        (Some(_), _) => Some(DeviceKind::Mouse),
        (None, Some(_)) => Some(DeviceKind::Keyboard),
    }
}

/// Como se llama si él no lo dice.
fn plain_name(kind: DeviceKind, wireless: bool) -> &'static str {
    match (kind, wireless) {
        (DeviceKind::Mouse, true) => t!("Ratón inalámbrico", "Wireless mouse"),
        (DeviceKind::Mouse, false) => t!("Ratón", "Mouse"),
        (DeviceKind::Keyboard, true) => t!("Teclado inalámbrico", "Wireless keyboard"),
        (DeviceKind::Keyboard, false) => t!("Teclado", "Keyboard"),
        _ => t!("Auriculares", "Headphones"),
    }
}

/// Los que están y nadie leyó. `answered`: los contenedores que alguna vez
/// contestaron a un lector, o a los que se les pregunta; si callan es que su
/// dispositivo está apagado, y el receptor solo no cuenta.
pub fn round(infos: &[HidInfo], answered: &HashSet<String>) -> Vec<DeviceReading> {
    let mut by: BTreeMap<&str, Vec<&HidInfo>> = BTreeMap::new();
    for i in infos.iter().filter(|i| plugged_in(i)) {
        if let Some(g) = i.container.as_deref().filter(|g| !answered.contains(*g)) {
            by.entry(g).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for (guid, all) in by {
        if all.iter().any(|i| i.collection.usage_page == FIDO_PAGE) {
            continue;
        }
        let name = all.iter().find_map(|i| i.product.as_deref()).unwrap_or_default().trim();
        let receiver = is_receiver(name);
        // Al de Logitech ya se le pregunta quién tiene emparejado.
        let quiet = brimsy_devices::tells_who_is_there;
        let c = &all[0].collection;
        if quiet(c.vid, c.pid) || (receiver && c.vid == LOGITECH) {
            continue;
        }
        let Some(kind) = kind_of(&all, name) else { continue };
        let named = !receiver && !name.is_empty();
        out.push(DeviceReading {
            id: DeviceId::container(guid, None),
            source: Source::Present,
            name: if named {
                name.to_string()
            } else {
                plain_name(kind, receiver).to_string()
            },
            kind,
            battery: None,
            parts: Default::default(),
            asleep: false,
            link: Link {
                via: Some(if receiver { Via::Receiver } else { Via::Usb }),
                address: None,
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::devices::table::Collection;

    const A: &str = "{AAAAAAAA-0000-1111-2222-333344445555}";

    fn info(usb: (u16, u16), mi: u8, usage: (u16, u16), name: &str) -> HidInfo {
        HidInfo {
            path: vec![0],
            collection: Collection {
                vid: usb.0,
                pid: usb.1,
                usage_page: usage.0,
                usage: usage.1,
                input_len: 0,
                output_len: 0,
                feature_len: 0,
            },
            instance_id: format!("HID\\VID_{:04X}&PID_{:04X}&MI_{mi:02X}\\7&0", usb.0, usb.1),
            container: Some(A.into()),
            product: (!name.is_empty()).then(|| name.to_string()),
        }
    }

    const USB: (u16, u16) = (0x1234, 0x0001);
    const MOUSE: (u16, u16) = (1, 2);
    const KEYS: (u16, u16) = (1, 6);

    fn seen(infos: &[HidInfo]) -> Vec<(DeviceKind, String, Option<Via>)> {
        let all = round(infos, &HashSet::new());
        all.into_iter().map(|r| (r.kind, r.name, r.link.via)).collect()
    }

    #[test]
    fn a_wired_mouse_is_there_once_without_a_battery() {
        let infos = [info(USB, 0, MOUSE, "Example Mouse "), info(USB, 1, KEYS, "Example Mouse ")];
        let r = round(&infos, &HashSet::new());
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].name.as_str(), r[0].kind), ("Example Mouse", DeviceKind::Mouse));
        assert!(r[0].battery.is_none() && !r[0].asleep && r[0].source == Source::Present);
        assert_eq!(r[0].link.via, Some(Via::Usb));
    }

    #[test]
    fn the_first_interface_says_what_it_is_unless_its_name_does() {
        let kind = |a, b, name| seen(&[info(USB, 0, a, name), info(USB, 1, b, name)])[0].0;
        assert_eq!(kind(KEYS, MOUSE, "X75"), DeviceKind::Keyboard);
        assert_eq!(kind(MOUSE, KEYS, "G3"), DeviceKind::Mouse);
        assert_eq!(kind(KEYS, MOUSE, "Example Gaming Mouse"), DeviceKind::Mouse);
        assert_eq!(seen(&[info(USB, 3, (0x0B, 5), "H1")])[0].0, DeviceKind::Headset);
        assert!(seen(&[info(USB, 3, (0x0C, 1), "Webcam")]).is_empty());
    }

    #[test]
    fn a_receiver_is_called_what_it_carries() {
        let r = seen(&[info(USB, 0, MOUSE, "2.4G Receiver")]);
        assert_eq!(r[0].2, Some(Via::Receiver));
        assert_eq!(r[0].1, plain_name(DeviceKind::Mouse, true));
    }

    #[test]
    fn what_someone_reads_or_is_no_device_stays_out() {
        let mouse = info(USB, 0, MOUSE, "Example Mouse");
        assert!(round(std::slice::from_ref(&mouse), &HashSet::from([A.to_string()])).is_empty());
        let mut inside = mouse.clone();
        inside.container = None;
        let mut bluetooth = mouse.clone();
        bluetooth.instance_id = "HID\\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&021234".into();
        let mut pad = mouse;
        pad.instance_id = "HID\\VID_045E&PID_028E&IG_00\\8&0".into();
        assert!(seen(&[inside, bluetooth, pad]).is_empty());
        assert!(seen(&[info(USB, 0, KEYS, "Key"), info(USB, 1, (FIDO_PAGE, 1), "Key")]).is_empty());
        assert!(seen(&[info((LOGITECH, 0xC52B), 1, MOUSE, "USB Receiver")]).is_empty());
        assert!(seen(&[info((0x248A, 0x5C2F), 0, MOUSE, "")]).is_empty(), "sin su ratón");
    }
}
