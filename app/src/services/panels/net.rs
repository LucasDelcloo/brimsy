//! La Wi-Fi y el Bluetooth: sus interruptores (WinRT `Radio`) y las redes a la
//! vista (Native Wifi, la lista que enseña el propio Windows). Desde Windows 11
//! 24H2 los nombres de las redes son datos de ubicación: sin ese permiso la
//! lista se niega, y el panel lo dice. No se guarda ni se pide ninguna
//! contraseña, y al log no va el nombre de ninguna red.

use std::ffi::c_void;

use notchi_core::panels::{networks, Network, Radio as Switch, Wifi};
use windows::core::{GUID, PCWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_infrastructure, wlan_connection_mode_discovery_unsecure, wlan_connection_mode_profile, wlan_interface_state_connected,
    WlanCloseHandle, WlanConnect, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan, DOT11_SSID,
    WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
};

use super::wide;

struct Wlan(HANDLE);

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, None);
        }
    }
}

/// Una red como la da Windows, con el perfil que tiene guardado.
struct Seen {
    wifi: Wifi,
    ssid: DOT11_SSID,
    profile: Option<String>,
}

impl Wlan {
    fn open() -> Option<Self> {
        let (mut version, mut handle) = (0u32, HANDLE::default());
        (unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) } == 0).then_some(Wlan(handle))
    }

    /// La tarjeta conectada o, si no hay, la primera.
    fn card(&self) -> Option<GUID> {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if unsafe { WlanEnumInterfaces(self.0, None, &mut list) } != 0 || list.is_null() {
            return None;
        }
        // SAFETY: Windows escribió `dwNumberOfItems` entradas tras la cabecera
        // y el bloque es nuestro hasta soltarlo abajo.
        unsafe {
            let all: &[WLAN_INTERFACE_INFO] = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize);
            let found = all
                .iter()
                .find(|i| i.isState == wlan_interface_state_connected)
                .or(all.first())
                .map(|i| i.InterfaceGuid);
            WlanFreeMemory(list as *const c_void);
            found
        }
    }

    /// Las redes a la vista, o el código con el que Windows las niega.
    fn seen(&self, card: &GUID) -> Result<Vec<Seen>, u32> {
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let code = unsafe { WlanGetAvailableNetworkList(self.0, card, 0, None, &mut list) };
        if code != 0 || list.is_null() {
            return Err(code);
        }
        // SAFETY: como arriba.
        unsafe {
            let all: &[WLAN_AVAILABLE_NETWORK] = std::slice::from_raw_parts((*list).Network.as_ptr(), (*list).dwNumberOfItems as usize);
            let out = all.iter().map(seen).collect();
            WlanFreeMemory(list as *const c_void);
            Ok(out)
        }
    }
}

fn seen(n: &WLAN_AVAILABLE_NETWORK) -> Seen {
    let name = &n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)];
    let end = n.strProfileName.iter().position(|c| *c == 0).unwrap_or(n.strProfileName.len());
    let profile = String::from_utf16_lossy(&n.strProfileName[..end]);
    let profile = (n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0 && !profile.is_empty()).then_some(profile);
    Seen {
        wifi: Wifi {
            name: String::from_utf8_lossy(name).trim_matches('\0').to_string(),
            signal: n.wlanSignalQuality.min(100) as u8,
            secured: n.bSecurityEnabled.as_bool(),
            saved: profile.is_some(),
            connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
        },
        ssid: n.dot11Ssid,
        profile,
    }
}

pub struct Net {
    wlan: Option<Wlan>,
}

impl Net {
    pub fn open() -> Self {
        let wlan = Wlan::open();
        // Que Windows busque ya: las nuevas llegan en las lecturas siguientes.
        if let Some((w, card)) = wlan.as_ref().and_then(|w| Some((w, w.card()?))) {
            unsafe {
                WlanScan(w.0, &card, None, None, None);
            }
        }
        Net { wlan }
    }

    pub fn read(&self) -> Network {
        let (wifi, bluetooth) = radios();
        let card = self.wlan.as_ref().and_then(|w| Some((w, w.card()?)));
        let mut out = Network {
            // Hay tarjeta aunque la lista de radios falle un momento.
            wifi: wifi.or(card.is_some().then_some(Switch::On)),
            bluetooth,
            ..Default::default()
        };
        if out.wifi == Some(Switch::On) {
            match card.map(|(w, g)| w.seen(&g)) {
                Some(Ok(all)) => out.list = networks(all.into_iter().map(|s| s.wifi).collect()),
                Some(Err(code)) => out.hidden = code == ERROR_ACCESS_DENIED.0,
                None => {}
            }
        }
        out
    }

    /// Entra en una red con lo que Windows guarda de ella, o en una abierta.
    pub fn join(&self, name: &str) -> Result<(), String> {
        let wlan = self.wlan.as_ref().ok_or("no Wi-Fi service")?;
        let card = wlan.card().ok_or("no Wi-Fi card")?;
        let all = wlan.seen(&card).map_err(|c| format!("no list of networks ({c})"))?;
        let mine: Vec<&Seen> = all.iter().filter(|s| s.wifi.name == name).collect();
        let profile = mine.iter().find_map(|s| s.profile.as_deref()).map(wide);
        let mut ssid = mine.first().ok_or("the network is gone")?.ssid;
        if profile.is_none() && mine.iter().any(|s| s.wifi.secured) {
            return Err("the network wants a password".into());
        }
        let p = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: if profile.is_some() {
                wlan_connection_mode_profile
            } else {
                wlan_connection_mode_discovery_unsecure
            },
            strProfile: profile.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
            pDot11Ssid: if profile.is_some() { std::ptr::null_mut() } else { &mut ssid },
            pDesiredBssidList: std::ptr::null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: 0,
        };
        match unsafe { WlanConnect(wlan.0, &card, &p, None) } {
            0 => Ok(()),
            code => Err(format!("connecting: {code}")),
        }
    }
}

fn all_radios() -> windows::core::Result<Vec<Radio>> {
    Ok(Radio::GetRadiosAsync()?.get()?.into_iter().collect())
}

/// La Wi-Fi y el Bluetooth de este PC; `None` el que no tenga.
fn radios() -> (Option<Switch>, Option<Switch>) {
    let all = all_radios().unwrap_or_default();
    let of = |kind: RadioKind| {
        let r = all.iter().find(|r| r.Kind() == Ok(kind))?;
        Some(match r.State() {
            Ok(RadioState::On) => Switch::On,
            Ok(RadioState::Disabled) => Switch::Locked,
            _ => Switch::Off,
        })
    };
    (of(RadioKind::WiFi), of(RadioKind::Bluetooth))
}

/// Enciende o apaga la Wi-Fi (o el Bluetooth). Tarda un segundo o dos.
pub fn switch(wifi: bool, on: bool) -> Result<(), String> {
    let kind = if wifi { RadioKind::WiFi } else { RadioKind::Bluetooth };
    let text = |e: windows::core::Error| e.to_string();
    let all = all_radios().map_err(text)?;
    let radio = all.iter().find(|r| r.Kind() == Ok(kind)).ok_or("no such radio")?;
    let state = if on { RadioState::On } else { RadioState::Off };
    match radio.SetStateAsync(state).and_then(|op| op.get()).map_err(text)? {
        RadioAccessStatus::Allowed => Ok(()),
        s => Err(format!("switching a radio: {}", s.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_network_as_windows_gives_it() {
        let mut n = WLAN_AVAILABLE_NETWORK {
            wlanSignalQuality: 180,
            dwFlags: WLAN_AVAILABLE_NETWORK_CONNECTED | WLAN_AVAILABLE_NETWORK_HAS_PROFILE,
            ..Default::default()
        };
        n.dot11Ssid.uSSIDLength = 4;
        n.dot11Ssid.ucSSID[..4].copy_from_slice(b"Home");
        let s = seen(&n);
        // Dice que tiene perfil pero no cuál: no hay con qué entrar.
        assert!(s.wifi.connected && !s.wifi.saved && s.profile.is_none());
        assert_eq!((s.wifi.name.as_str(), s.wifi.signal), ("Home", 100));
        n.strProfileName[..4].copy_from_slice(&wide("Home")[..4]);
        assert_eq!(seen(&n).profile.as_deref(), Some("Home"));
    }
}
