//! La batería de los mandos de Xbox (spec de dispositivos, 5.1):
//! `Windows.Gaming.Input`, sin HID. La llama el hilo `notchi-hidbat` en cada
//! ronda. La lista de mandos se rellena sola poco después del primer acceso,
//! así que la primera ronda puede no ver ninguno.

use notchi_core::devices::{Battery, DeviceId, DeviceKind, DeviceReading, Link, Source, Via};
use notchi_core::i18n::Text;
use windows::core::Interface;
use windows::Gaming::Input::{Gamepad, IGameController, RawGameController};
use windows::System::Power::BatteryStatus;

const NAME: Text = Text::new("Mando de Xbox", "Xbox controller");

/// Una lectura por mando conectado que da su batería, o que va por cable. Los de los fabricantes
/// `read` ya los leyó otro con su propio protocolo, y aquí no hay contenedor
/// PnP con que unir las dos lecturas: saldrían dos veces.
pub fn read_all(read: &[u16]) -> Vec<DeviceReading> {
    let Ok(pads) = Gamepad::Gamepads() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for pad in pads {
        let raw = RawGameController::FromGameController(&pad).ok();
        let maker = raw.as_ref().and_then(|r| r.HardwareVendorId().ok());
        if maker.is_some_and(|m| read.contains(&m)) {
            continue;
        }
        // Uno de cable puede no dar informe ninguno.
        let report = pad.TryGetBatteryReport().ok();
        let report = report.as_ref();
        let full = report.and_then(|r| r.FullChargeCapacityInMilliwattHours().and_then(|v| v.Value()).ok());
        let left = report.and_then(|r| r.RemainingCapacityInMilliwattHours().and_then(|v| v.Value()).ok());
        let charging = report.and_then(|r| r.Status().ok()).map(|s| s == BatteryStatus::Charging);
        let battery = percent(left, full).map(|percent| Battery { percent, charging });
        // Uno inalámbrico que calla acaba de llegar, o lo lee Bluetooth.
        let wired = || pad.cast::<IGameController>().and_then(|c| c.IsWireless()) == Ok(false);
        if battery.is_none() && !wired() {
            continue;
        }
        let id = raw
            .as_ref()
            .and_then(|r| r.NonRoamableId().ok())
            .map(|s| DeviceId::xbox(&s.to_string()))
            .unwrap_or_else(|| DeviceId::xbox("0"));
        let name = raw
            .and_then(|r| r.DisplayName().ok())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| NAME.to_string());
        out.push(DeviceReading {
            id,
            source: if battery.is_some() { Source::Gamepad } else { Source::Present },
            name,
            kind: DeviceKind::Gamepad,
            battery,
            parts: Default::default(),
            asleep: false,
            link: Link {
                via: battery.is_none().then_some(Via::Usb),
                address: None,
            },
        });
    }
    out
}

/// El porcentaje de lo que queda sobre la carga completa.
fn percent(left: Option<i32>, full: Option<i32>) -> Option<u8> {
    let (l, f) = (left?, full?);
    (f > 0 && l >= 0).then(|| ((l as i64 * 100 + f as i64 / 2) / f as i64).min(100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_of_capacity() {
        assert_eq!(percent(Some(500), Some(1000)), Some(50));
        assert_eq!(percent(Some(1200), Some(1000)), Some(100));
        assert_eq!(percent(Some(5), Some(0)), None);
        assert_eq!(percent(None, Some(1000)), None);
    }
}
