//! Los dispositivos Bluetooth: cuáles hay, su batería, y conectar o soltar unos
//! auriculares o un altavoz. Windows no tiene una llamada para conectar "un
//! dispositivo": lo está mientras se usa algo suyo. Para el sonido, el
//! controlador de audio Bluetooth atiende dos peticiones, las mismas del panel
//! de sonido de Windows; un ratón o un teclado se conectan solos.
//!
//! Todo va por la dirección del dispositivo, que es lo que comparten los
//! nombres que Windows le da en cada sitio. Al log no va ninguna.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use notchi_core::panels::{devices, Device};
use windows::core::{Interface, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW,
    SetupDiGetDevicePropertyW, SetupDiOpenDeviceInfoW, DIGCF_PRESENT, GUID_DEVCLASS_BLUETOOTH, GUID_DEVCLASS_SYSTEM, HDEVINFO,
    SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::{DEVPROPTYPE, DEVPROP_TYPE_BYTE, DEVPROP_TYPE_GUID};
use windows::Win32::Media::Audio::{
    eAll, eCapture, IDeviceTopology, IMMDevice, IMMEndpoint, DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED,
};
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_TYPE_GET};
use windows::Win32::System::Com::CLSCTX_ALL;

use super::sound::{enumerator, id_of, owned};
use super::wide;

fn is_hex12(s: &[u8]) -> bool {
    s.len() == 12 && s.iter().all(u8::is_ascii_hexdigit)
}

/// La dirección en el identificador de WinRT, que acaba en `-aa:bb:cc:dd:ee:ff`.
pub fn address_of(id: &str) -> Option<String> {
    let tail = id.rsplit('-').next()?;
    let hex: String = tail.chars().filter(|c| *c != ':').collect();
    (tail.len() == 17 && is_hex12(hex.as_bytes())).then(|| hex.to_ascii_uppercase())
}

/// La dirección en el nombre de un nodo de dispositivo o de un filtro de audio:
/// las doce cifras tras `DEV_` o tras el último `&`. Las que cierran un GUID
/// van tras un guion: no son.
fn address_in(id: &str) -> Option<String> {
    let b = id.as_bytes();
    let mut found = None;
    for i in 0..b.len().saturating_sub(11) {
        if !is_hex12(&b[i..i + 12]) || b.get(i + 12).is_some_and(u8::is_ascii_alphanumeric) {
            continue;
        }
        let before = &b[..i];
        if before.last() == Some(&b'&') || (i >= 4 && before[i - 4..].eq_ignore_ascii_case(b"dev_")) {
            found = Some(id[i..i + 12].to_ascii_uppercase());
        }
    }
    found
}

/// Los dispositivos emparejados, como se enseñan.
pub fn read() -> Vec<Device> {
    let ends: Vec<End> = walk().into_iter().map(|(e, _)| e).collect();
    let batteries = batteries();
    let mut raw = found(true);
    raw.extend(found(false));
    let mut out = devices(raw);
    for d in out.iter_mut().filter(|d| !d.address.is_empty()) {
        d.battery = batteries.iter().find(|(a, _)| *a == d.address).map(|b| b.1);
        if let Some(playing) = sound_of(&d.address, &ends) {
            // Con el sonido suelto, Windows dice "emparejado" aunque su lado de
            // baja energía, el que cuenta la batería, siga conectado.
            d.audio = true;
            d.connected &= playing;
        }
    }
    devices(out)
}

/// Las direcciones de los que ya están emparejados.
pub fn paired() -> Vec<String> {
    found(true).into_iter().map(|d| d.address).filter(|a| !a.is_empty()).collect()
}

/// Los emparejados (`paired`) o los conectados, clásicos y de baja energía.
fn found(paired: bool) -> Vec<Device> {
    let on = BluetoothConnectionStatus::Connected;
    let selectors: [windows::core::Result<HSTRING>; 2] = if paired {
        [
            BluetoothDevice::GetDeviceSelectorFromPairingState(true),
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(true),
        ]
    } else {
        [
            BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on),
            BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on),
        ]
    };
    let mut out = Vec::new();
    for sel in selectors.into_iter().flatten() {
        let Ok(all) = DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|op| op.get()) else {
            continue;
        };
        for d in all {
            let name = d.Name().map(|n| n.to_string()).unwrap_or_default();
            if name.trim().is_empty() {
                continue;
            }
            let address = d.Id().ok().and_then(|id| address_of(&id.to_string())).unwrap_or_default();
            out.push(Device {
                address,
                name,
                connected: !paired,
                ..Default::default()
            });
        }
    }
    out
}

struct DevInfo(HDEVINFO);

impl Drop for DevInfo {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

fn blank() -> SP_DEVINFO_DATA {
    SP_DEVINFO_DATA {
        cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    }
}

/// La batería, en el nodo de un dispositivo Bluetooth: un byte, en tanto por
/// ciento.
const BATTERY: windows::Win32::Devices::Properties::DEVPROPKEY = windows::Win32::Devices::Properties::DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

/// Lo que comparten todas las partes de un dispositivo.
const CONTAINER: windows::Win32::Devices::Properties::DEVPROPKEY = windows::Win32::Devices::Properties::DEVPROPKEY {
    fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
    pid: 2,
};

/// Las baterías que cuentan los dispositivos, por dirección. También en la
/// clase Sistema: la de unos auriculares puede estar solo en su nodo de manos
/// libres.
fn batteries() -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = Vec::new();
    for class in [GUID_DEVCLASS_BLUETOOTH, GUID_DEVCLASS_SYSTEM] {
        unsafe {
            let Ok(set) = SetupDiGetClassDevsW(Some(&class), PCWSTR::null(), None, DIGCF_PRESENT) else {
                continue;
            };
            let set = DevInfo(set);
            for index in 0.. {
                let mut dev = blank();
                if SetupDiEnumDeviceInfo(set.0, index, &mut dev).is_err() {
                    break;
                }
                let (mut kind, mut level) = (DEVPROPTYPE::default(), [0u8; 1]);
                let read = SetupDiGetDevicePropertyW(set.0, &dev, &BATTERY, &mut kind, Some(&mut level), None, 0);
                let mut id = [0u16; 512];
                if read.is_err() || kind != DEVPROP_TYPE_BYTE || SetupDiGetDeviceInstanceIdW(set.0, &dev, Some(&mut id), None).is_err() {
                    continue;
                }
                let end = id.iter().position(|c| *c == 0).unwrap_or(id.len());
                if let Some(address) = address_in(&String::from_utf16_lossy(&id[..end])) {
                    if !out.iter().any(|(a, _)| *a == address) {
                        out.push((address, level[0].min(100)));
                    }
                }
            }
        }
    }
    out
}

/// El servicio de audio en estéreo, en el nombre del filtro que da la música.
const A2DP: &str = "0000110b";

/// Una entrada o salida de sonido de un dispositivo Bluetooth.
#[derive(Clone, Debug, Default)]
struct End {
    /// La dirección, si el filtro la lleva: el de manos libres puede no
    /// llevarla, y entonces solo el contenedor dice de quién es.
    address: Option<String>,
    filter: String,
    capture: bool,
    active: bool,
    container: Option<[u8; 16]>,
}

/// De quién es: su dirección, o la de otra parte del mismo contenedor.
fn owner<'a>(end: &'a End, all: &'a [End]) -> Option<&'a str> {
    end.address.as_deref().or_else(|| {
        let c = end.container?;
        all.iter().filter(|o| o.container == Some(c)).find_map(|o| o.address.as_deref())
    })
}

/// Si el dispositivo tiene sonido aquí y, de tenerlo, si se puede usar ahora:
/// su música o su micrófono.
fn sound_of(address: &str, all: &[End]) -> Option<bool> {
    let mine: Vec<&End> = all.iter().filter(|e| owner(e, all) == Some(address)).collect();
    let playing = mine.iter().any(|e| e.active && (e.capture || e.filter.contains(A2DP)));
    (!mine.is_empty()).then_some(playing)
}

/// El contenedor, en el nodo de la propia entrada o salida.
unsafe fn container_of(endpoint: &str) -> Option<[u8; 16]> {
    let set = DevInfo(SetupDiCreateDeviceInfoList(None, None).ok()?);
    let node = wide(&format!(r"SWD\MMDEVAPI\{endpoint}"));
    let mut dev = blank();
    SetupDiOpenDeviceInfoW(set.0, PCWSTR(node.as_ptr()), None, 0, Some(&mut dev)).ok()?;
    let (mut kind, mut id) = (DEVPROPTYPE::default(), [0u8; 16]);
    SetupDiGetDevicePropertyW(set.0, &dev, &CONTAINER, &mut kind, Some(&mut id), None, 0).ok()?;
    (kind == DEVPROP_TYPE_GUID).then_some(id)
}

/// Las entradas y salidas Bluetooth, conectadas o no, con el filtro del que
/// cuelgan. No abre nada en el filtro.
fn walk() -> Vec<(End, windows::core::Result<IMMDevice>)> {
    let mut out = Vec::new();
    let Ok(all) = enumerator() else { return out };
    unsafe {
        let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
        let Ok(list) = all.EnumAudioEndpoints(eAll, states) else {
            return out;
        };
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(endpoint) = list.Item(i) else { continue };
            let filter = endpoint
                .Activate::<IDeviceTopology>(CLSCTX_ALL, None)
                .and_then(|t| t.GetConnector(0))
                .and_then(|c| c.GetDeviceIdConnectedTo());
            let Ok(PWSTR(raw)) = filter else { continue };
            let id = owned(PWSTR(raw));
            if !id.to_ascii_lowercase().contains("bth") {
                continue;
            }
            let device = all.GetDevice(&HSTRING::from(id.as_str()));
            let end = End {
                address: address_in(&id),
                capture: endpoint
                    .cast::<IMMEndpoint>()
                    .and_then(|e| e.GetDataFlow())
                    .is_ok_and(|f| f == eCapture),
                active: endpoint.GetState().is_ok_and(|s| s == DEVICE_STATE_ACTIVE),
                filter: id.to_ascii_lowercase(),
                container: container_of(&id_of(&endpoint)),
            };
            out.push((end, device));
        }
    }
    out
}

const BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
const RECONNECT: u32 = 0;
const DISCONNECT: u32 = 1;

/// Lo mismo que `link`, en su hilo: el controlador tarda.
pub fn link_soon(address: String, on: bool) {
    let spawned = std::thread::Builder::new().name("notchi-link".into()).spawn(move || {
        let _com = crate::services::http::MtaGuard::new();
        if let Err(e) = link(&address, on) {
            crate::pwarn!("devices: {e}");
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("devices: no thread to link one ({e})");
    }
}

/// Pide al controlador que conecte el sonido de `address`, o que lo suelte.
pub fn link(address: &str, on: bool) -> Result<(), String> {
    let request = KSIDENTIFIER {
        Anonymous: KSIDENTIFIER_0 {
            Anonymous: KSIDENTIFIER_0_0 {
                Set: BT_AUDIO,
                Id: if on { RECONNECT } else { DISCONNECT },
                Flags: KSPROPERTY_TYPE_GET,
            },
        },
    };
    let (ends, filters): (Vec<End>, Vec<_>) = walk().into_iter().unzip();
    let mut asked: Vec<&str> = Vec::new();
    let (mut taken, mut refused) = (0, None);
    for (end, filter) in ends.iter().zip(filters) {
        // Un altavoz y un micrófono pueden colgar del mismo: se le pide una vez.
        if owner(end, &ends) != Some(address) || asked.contains(&end.filter.as_str()) {
            continue;
        }
        asked.push(&end.filter);
        let mut returned = 0u32;
        let done = filter.and_then(|f| unsafe {
            let control = f.Activate::<IKsControl>(CLSCTX_ALL, None)?;
            control.KsProperty(
                &request,
                std::mem::size_of::<KSIDENTIFIER>() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
            )
        });
        match done {
            Ok(()) => taken += 1,
            Err(e) => refused = Some(format!("Bluetooth sound: {:#010x}", e.code().0)),
        }
    }
    match taken {
        0 => Err(refused.unwrap_or_else(|| "Bluetooth: the device has no sound here".into())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(address: Option<&str>, filter: &str, capture: bool, active: bool, container: u8) -> End {
        End {
            address: address.map(str::to_string),
            filter: filter.into(),
            capture,
            active,
            container: Some([container; 16]),
        }
    }

    #[test]
    fn the_address_in_every_name_windows_gives() {
        let winrt = "BluetoothLE#BluetoothLE00:1a:7d:da:71:13-f0:0d:ca:fe:00:01";
        assert_eq!(address_of(winrt).as_deref(), Some("F00DCAFE0001"));
        assert_eq!(address_of("Bluetooth#Bluetooth00:1a:7d:da:71:13"), None);
        let some = |id: &str| address_in(id);
        assert_eq!(some(r"BTHLE\DEV_f00dcafe0001\8&2a3b4c5d&0").as_deref(), Some("F00DCAFE0001"));
        let classic = r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0D58\7&1EBF1D05&0&94DB56ABCDEF_C00000000";
        assert_eq!(some(classic).as_deref(), Some("94DB56ABCDEF"));
        for none in [
            r"BTHHFENUM\BTHHFPAUDIO\8&1ECA2556&0&97",
            r"SWD\MMDEVAPI\{0.0.0.00000000}.{6994ad04-93ef-11d0-a3cc-00a0c9223196}",
            r"X\DEV_F00DCAFE00012\1",
            "",
        ] {
            assert_eq!(some(none), None, "{none}");
        }
    }

    #[test]
    fn the_sound_of_a_headset_is_its_own() {
        let headset = |a, c, music, voice| {
            [
                end(Some(a), "bthenum#{0000110b-0000}", false, music, c),
                end(None, "bthhfenum#bthhfpaudio", false, voice, c),
                end(None, "bthhfenum#bthhfpaudio", true, voice, c),
            ]
        };
        let mut all = headset("A", 1, false, false).to_vec();
        all.extend(headset("B", 2, true, false));
        all.extend(headset("C", 3, false, true));
        assert_eq!(sound_of("A", &all), Some(false));
        assert_eq!((sound_of("B", &all), sound_of("C", &all)), (Some(true), Some(true)));
        assert_eq!(sound_of("D", &all), None, "un ratón");
        // Sin contenedor que lo diga no es de nadie: a nadie más se le pide nada.
        let lone = [end(None, "bthhfenum", true, true, 9)];
        assert_eq!(owner(&lone[0], &lone), None);
    }
}
