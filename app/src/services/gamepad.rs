//! La batería de los mandos de Xbox (spec de dispositivos, 5.1):
//! `Windows.Gaming.Input`, sin HID. La llama el hilo `notchi-hidbat` en cada
//! ronda. La lista de mandos se rellena sola poco después del primer acceso,
//! así que la primera ronda puede no ver ninguno.

use notchi_core::devices::{Battery, DeviceId, DeviceKind, DeviceReading, Source};
use notchi_core::i18n::Text;
use windows::Gaming::Input::{Gamepad, RawGameController};
use windows::System::Power::BatteryStatus;

const NAME: Text = Text::new("Mando de Xbox", "Xbox controller");

/// Una lectura por mando conectado que da su batería. Los de los fabricantes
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
        let Ok(report) = pad.TryGetBatteryReport() else { continue };
        let full = report.FullChargeCapacityInMilliwattHours().and_then(|v| v.Value()).ok();
        let left = report.RemainingCapacityInMilliwattHours().and_then(|v| v.Value()).ok();
        let Some(percent) = percent(left, full) else { continue };
        let charging = report.Status().ok().map(|s| s == BatteryStatus::Charging);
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
            source: Source::Gamepad,
            name,
            kind: DeviceKind::Gamepad,
            battery: Some(Battery { percent, charging }),
            parts: Default::default(),
            asleep: false,
            link: Default::default(),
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
