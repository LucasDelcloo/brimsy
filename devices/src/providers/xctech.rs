// Brimsy's own reader, not from BatTray. Mice of Ajazz, Inphic and others that share one
// receiver by XCTECH (248A:5C2F and 249A:5C2F, "Wireless-Receiver") and one protocol.
//
// The frames are documented by aj179-linux (Rockeyxx, MIT) and MouseDock (late-autumn-gif,
// MIT); on 248A:5C2F the answer without a mouse was seen on a real receiver.

use std::time::Instant;

use crate::hid_util::{HidDeviceEntry, HidHandle};
use crate::model::{ChargeStatus, ConnectionType, DeviceBattery, DeviceKind};

/// The name of a mouse whose model the receiver does not give away.
pub const UNNAMED: &str = "Wireless mouse";

const MAKERS: [u16; 2] = [0x248A, 0x249A];
const RECEIVER: u16 = 0x5C2F;
const ON_CABLE: [u16; 3] = [0x5C2E, 0x5D2E, 0x5E2E];
/// Report id 0 and 32 bytes, both ways.
const LEN: usize = 33;
/// "Who are you, and how is your battery": it only reads.
const INFO: u8 = 0x10;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Info {
    model: String,
    percent: u8,
    charging: bool,
    connected: bool,
}

fn speaks_it(dev: &HidDeviceEntry) -> bool {
    let known = (MAKERS.contains(&dev.vid) && dev.pid == RECEIVER)
        || (dev.vid == MAKERS[0] && ON_CABLE.contains(&dev.pid));
    known
        && matches!((dev.usage_page, dev.usage), (0xFF01, 0x10) | (0x01, 0x00))
        && usize::from(dev.input_len) == LEN
        && usize::from(dev.output_len) == LEN
}

/// All zeros but the first bytes when no mouse is on the receiver. What follows byte 15
/// can be a password kept in the mouse, so nothing past it is looked at.
fn parse(reply: &[u8]) -> Option<Info> {
    if reply.len() < 16 || reply[0] != 0 || reply[1] != INFO {
        return None;
    }
    let model = &reply[5..9];
    if !model
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return None;
    }
    let (percent, connected) = (reply[14], reply[15] == 1);
    if percent > 100 || (percent == 0 && !connected) {
        return None;
    }
    Some(Info {
        model: String::from_utf8_lossy(model).into_owned(),
        percent,
        charging: reply[13] != 0,
        connected,
    })
}

fn ask(dev: &HidDeviceEntry) -> Option<Info> {
    let handle = HidHandle::open_rw_overlapped(&dev.path)?;
    handle.flush_queue();
    // The last byte is the sum of the arguments: there are none.
    let mut request = [0u8; LEN];
    request[1] = INFO;
    if !handle.write_overlapped(&request, 150) {
        return None;
    }
    let mut reply = [0u8; LEN];
    // A mouse in use sends reports of its own in between.
    for _ in 0..4 {
        let len = handle.read_overlapped(&mut reply, 150)?;
        if reply[..len].starts_with(&[0, INFO]) {
            return parse(&reply[..len]);
        }
    }
    None
}

fn name_of(model: &str) -> &'static str {
    match model {
        "M129" => "Ajazz AJ139 Pro",
        "M139" => "Ajazz AJ139 V2 Pro",
        "M620" => "Ajazz AJ159",
        "M630" => "Ajazz AJ159 MC",
        "M179" | "M603" => "Ajazz AJ179",
        "M910" => "Inphic IN9",
        _ => UNNAMED,
    }
}

/// These mice also do Bluetooth: one that is connected that way is not asleep on its
/// receiver, and Windows already tells its level.
fn on_bluetooth(entries: &[HidDeviceEntry]) -> bool {
    entries.iter().any(|d| {
        MAKERS.contains(&d.vid)
            && (d.usage_page, d.usage) == (0x01, 0x02)
            && d.path_str.to_ascii_lowercase().contains("{00001812-")
    })
}

pub fn poll(entries: &[HidDeviceEntry]) -> Vec<DeviceBattery> {
    poll_with(entries, ask)
}

fn poll_with(
    entries: &[HidDeviceEntry],
    mut ask: impl FnMut(&HidDeviceEntry) -> Option<Info>,
) -> Vec<DeviceBattery> {
    let mut out = Vec::new();
    for dev in entries.iter().filter(|d| speaks_it(d)) {
        let Some(info) = ask(dev) else { continue };
        let cable = dev.pid != RECEIVER;
        let awake = cable || info.connected;
        if !awake && on_bluetooth(entries) {
            continue;
        }
        out.push(DeviceBattery {
            id: dev.stable_id(format!("xctech:{:04x}:{:04x}", dev.vid, dev.pid)),
            name: name_of(&info.model).into(),
            kind: DeviceKind::Mouse,
            connection: if cable {
                ConnectionType::Usb
            } else {
                ConnectionType::Wireless24G
            },
            percent: awake.then_some(info.percent),
            status: match (awake, info.charging, info.percent) {
                (false, ..) => ChargeStatus::Sleeping,
                (_, true, 100) => ChargeStatus::Full,
                (_, true, _) => ChargeStatus::Charging,
                _ => ChargeStatus::Discharging,
            },
            container_id: dev.container_id.clone(),
            eta_minutes: None,
            since_charge_mins: None,
            battery_parts: None,
            history_points: Vec::new(),
            last_seen: Instant::now(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(vid: u16, pid: u16, usage: (u16, u16), path: &str) -> HidDeviceEntry {
        HidDeviceEntry {
            path: vec![0],
            path_str: path.into(),
            vid,
            pid,
            usage_page: usage.0,
            usage: usage.1,
            input_len: LEN as u16,
            output_len: LEN as u16,
            feature_len: 0,
            product: "Wireless-Receiver".into(),
            container_id: Some("c".into()),
        }
    }

    fn reply(model: &[u8; 4], charging: u8, percent: u8, connected: u8) -> [u8; LEN] {
        let mut r = [0u8; LEN];
        r[1] = INFO;
        r[5..9].copy_from_slice(model);
        (r[13], r[14], r[15]) = (charging, percent, connected);
        r
    }

    #[test]
    fn a_receiver_without_a_mouse_says_nothing() {
        // As a real 248A:5C2F answers while its mouse is on Bluetooth.
        let mut r = [0u8; LEN];
        (r[1], r[2]) = (INFO, 0x02);
        assert_eq!(parse(&r), None);
    }

    #[test]
    fn the_answer_tells_model_level_and_charge() {
        let i = parse(&reply(b"M910", 1, 73, 1)).unwrap();
        assert_eq!((i.model.as_str(), i.percent), ("M910", 73));
        assert!(i.charging && i.connected);
        assert_eq!(parse(&reply(b"M910", 0, 101, 1)), None);
        assert_eq!(parse(&reply(b"M9\x001", 0, 50, 1)), None);
        assert_eq!(parse(&reply(b"M910", 0, 50, 1)[..12]), None);
    }

    #[test]
    fn only_the_documented_shape_is_asked() {
        let ok = entry(0x248A, 0x5C2F, (0xFF01, 0x10), "mi_02");
        assert!(speaks_it(&ok));
        assert!(!speaks_it(&entry(0x248A, 0x5B2F, (0xFF01, 0x10), "")));
        assert!(!speaks_it(&entry(0x248A, 0x5C2F, (0x01, 0x02), "")));
        assert!(!speaks_it(&HidDeviceEntry {
            output_len: 20,
            ..ok
        }));
    }

    #[test]
    fn asleep_keeps_its_place_unless_it_is_on_bluetooth() {
        let receiver = entry(0x248A, 0x5C2F, (0xFF01, 0x10), "mi_02");
        let asleep = |_: &HidDeviceEntry| parse(&reply(b"M999", 0, 60, 0));
        let found = poll_with(std::slice::from_ref(&receiver), asleep);
        assert_eq!(found[0].status, ChargeStatus::Sleeping);
        assert_eq!((found[0].percent, found[0].name.as_str()), (None, UNNAMED));
        let bluetooth = entry(0x248A, 0x82E0, (1, 2), "hid#{00001812-0000-1000}");
        assert!(poll_with(&[receiver, bluetooth], asleep).is_empty());
    }
}
