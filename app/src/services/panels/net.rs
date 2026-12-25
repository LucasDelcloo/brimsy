//! La Wi-Fi y el Bluetooth: sus interruptores (WinRT `Radio`) y las redes a la
//! vista (Native Wifi, la lista que enseña el propio Windows). Desde Windows 11
//! 24H2 los nombres de las redes son datos de ubicación: sin ese permiso la
//! lista se niega, y el panel lo dice.
//!
//! Una contraseña que se escribe en el panel va derecha a Windows, en el mismo
//! perfil que hace su propia lista de redes; aquí no se guarda. Si con ella no
//! se entra, el perfil se quita. Al log no van ni ella ni el nombre de ninguna
//! red.

use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notchi_core::panels::{networks, wipe, Network, Radio as Switch, Secret, Wifi};
use windows::core::{GUID, PCWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_infrastructure, wlan_connection_mode_discovery_unsecure, wlan_connection_mode_profile, wlan_interface_state_connected,
    WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
    WlanOpenHandle, WlanScan, WlanSetProfile, DOT11_AUTH_ALGORITHM, DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_SSID,
    WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WLAN_PROFILE_USER,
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
    auth: DOT11_AUTH_ALGORITHM,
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
            typed: n.bSecurityEnabled.as_bool() && home_kind(n.dot11DefaultAuthAlgorithm).is_some(),
        },
        ssid: n.dot11Ssid,
        profile,
        auth: n.dot11DefaultAuthAlgorithm,
    }
}

pub struct Net {
    wlan: Option<Wlan>,
    /// La red cuya contraseña no valió; lo escribe el hilo que probó.
    failed: Arc<Mutex<Option<String>>>,
    /// Los dispositivos tardan: en la primera lectura no van.
    quick: bool,
}

impl Net {
    pub fn open() -> Self {
        let net = Net {
            wlan: Wlan::open(),
            failed: Arc::default(),
            quick: true,
        };
        net.scan();
        net
    }

    /// Que Windows busque ya: las nuevas llegan en las lecturas siguientes.
    pub fn scan(&self) {
        if let Some((w, card)) = self.wlan.as_ref().and_then(|w| Some((w, w.card()?))) {
            unsafe {
                WlanScan(w.0, &card, None, None, None);
            }
        }
    }

    pub fn read(&mut self) -> Network {
        let (wifi, bluetooth) = radios();
        let card = self.wlan.as_ref().and_then(|w| Some((w, w.card()?)));
        let mut out = Network {
            // Hay tarjeta aunque la lista de radios falle un momento.
            wifi: wifi.or(card.is_some().then_some(Switch::On)),
            bluetooth,
            sign_in: wants_sign_in(),
            failed: self.failed.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            ..Default::default()
        };
        if !std::mem::take(&mut self.quick) && bluetooth == Some(Switch::On) {
            out.devices = Some(super::bt::read());
        }
        if out.wifi == Some(Switch::On) {
            match card.map(|(w, g)| w.seen(&g)) {
                Some(Ok(all)) => out.list = networks(all.into_iter().map(|s| s.wifi).collect()),
                Some(Err(code)) => out.hidden = code == ERROR_ACCESS_DENIED.0,
                None => {}
            }
        }
        out
    }

    /// Prueba una contraseña, en un hilo: tarda hasta que Windows entra o se
    /// rinde, y sigue aunque se cierre el panel.
    pub fn join_with(&self, name: &str, secret: &Secret) {
        *self.failed.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let (name, secret, failed) = (name.to_string(), secret.clone(), self.failed.clone());
        let work = move || {
            if let Err(e) = try_password(&name, &secret) {
                crate::pwarn!("panel: a network was not joined: {e}");
                *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(name);
            }
        };
        if let Err(e) = std::thread::Builder::new().name("wifi-join".into()).spawn(work) {
            crate::pwarn!("panel: no thread: {e}");
        }
    }

    /// Sale de la red.
    pub fn leave(&self) -> Result<(), String> {
        let wlan = self.wlan.as_ref().ok_or("no Wi-Fi service")?;
        let card = wlan.card().ok_or("no Wi-Fi card")?;
        match unsafe { WlanDisconnect(wlan.0, &card, None) } {
            0 => Ok(()),
            code => Err(format!("leaving the network: {code}")),
        }
    }

    /// Entra en una red con lo que Windows guarda de ella, o en una abierta.
    pub fn join(&self, name: &str) -> Result<(), String> {
        *self.failed.lock().unwrap_or_else(|e| e.into_inner()) = None;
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

/// Cómo llama un perfil a las redes de casa de hoy. Las de empresa y las
/// antiguas (WEP, WPA) no se conectan desde aquí.
fn home_kind(auth: DOT11_AUTH_ALGORITHM) -> Option<&'static str> {
    match auth {
        a if a == DOT11_AUTH_ALGO_RSNA_PSK => Some("WPA2PSK"),
        a if a == DOT11_AUTH_ALGO_WPA3_SAE => Some("WPA3SAE"),
        _ => None,
    }
}

/// El perfil que guarda Windows de una red de casa, conectándose sola de aquí
/// en adelante.
fn profile_xml(name: &str, ssid: &[u8], kind: &str, password: &str) -> String {
    let text = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    };
    let hex: String = ssid.iter().map(|b| format!("{b:02X}")).collect();
    let (name, key) = (text(name), text(password));
    format!(
        "<?xml version=\"1.0\"?>\
         <WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{name}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID></SSIDConfig>\
         <connectionType>ESS</connectionType><connectionMode>auto</connectionMode>\
         <MSM><security><authEncryption><authentication>{kind}</authentication><encryption>AES</encryption>\
         <useOneX>false</useOneX></authEncryption>\
         <sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{key}</keyMaterial></sharedKey>\
         </security></MSM></WLANProfile>"
    )
}

/// Lo que se le deja a Windows para entrar con una contraseña nueva.
const JOIN_WAIT: Duration = Duration::from_secs(15);

fn try_password(name: &str, secret: &Secret) -> Result<(), String> {
    let wlan = Wlan::open().ok_or("no Wi-Fi service")?;
    let card = wlan.card().ok_or("no Wi-Fi card")?;
    let all = wlan.seen(&card).map_err(|c| format!("no list of networks ({c})"))?;
    let mine = || all.iter().filter(|s| s.wifi.name == name);
    // Con un perfil guardado no se pregunta: el de alguien no se pisa ni se quita.
    if mine().any(|s| s.profile.is_some()) {
        return Err("the network is already saved".into());
    }
    let (net, kind) = mine().find_map(|s| Some((s, home_kind(s.auth)?))).ok_or("the network is gone")?;
    let ssid = &net.ssid.ucSSID[..(net.ssid.uSSIDLength as usize).min(32)];
    let mut xml = profile_xml(name, ssid, kind, secret.show());
    let mut xml_w = wide(&xml);
    let name_w = wide(name);
    let set = |flags: u32| unsafe {
        let mut reason = 0u32;
        WlanSetProfile(
            wlan.0,
            &card,
            flags,
            PCWSTR(xml_w.as_ptr()),
            PCWSTR::null(),
            false,
            None,
            &mut reason,
        )
    };
    // Para todos los usuarios, como lo guarda Windows; donde no se deja, para este.
    let mut code = set(0);
    if code == ERROR_ACCESS_DENIED.0 {
        code = set(WLAN_PROFILE_USER);
    }
    wipe(&mut xml);
    xml_w.fill(0);
    std::hint::black_box(&xml_w);
    if code != 0 {
        return Err(format!("Windows did not take the profile ({code})"));
    }
    let p = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: PCWSTR(name_w.as_ptr()),
        pDot11Ssid: std::ptr::null_mut(),
        pDesiredBssidList: std::ptr::null_mut(),
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: 0,
    };
    let code = unsafe { WlanConnect(wlan.0, &card, &p, None) };
    let until = Instant::now() + JOIN_WAIT;
    while code == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(700));
        let inside = |s: &Seen| s.wifi.connected && s.wifi.name == name;
        if wlan.seen(&card).is_ok_and(|all| all.iter().any(inside)) {
            return Ok(());
        }
    }
    unsafe {
        WlanDeleteProfile(wlan.0, &card, PCWSTR(name_w.as_ptr()), None);
    }
    Err(format!("not connected with that password ({code})"))
}

/// Si la red pide entrar en su página antes de dar Internet.
fn wants_sign_in() -> bool {
    NetworkInformation::GetInternetConnectionProfile()
        .and_then(|p| p.GetNetworkConnectivityLevel())
        .is_ok_and(|l| l == NetworkConnectivityLevel::ConstrainedInternetAccess)
}

fn all_radios() -> windows::core::Result<Vec<Radio>> {
    Ok(Radio::GetRadiosAsync()?.get()?.into_iter().collect())
}

/// La Wi-Fi y el Bluetooth de este PC; `None` el que no tenga.
pub(super) fn radios() -> (Option<Switch>, Option<Switch>) {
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

/// Lo que apagó el modo avión, para volver a encender eso y nada más.
static FLYING: Mutex<Vec<RadioKind>> = Mutex::new(Vec::new());

/// Apaga todo lo que emite (también los datos móviles), o enciende lo que
/// estaba; sin saber qué estaba, la Wi-Fi. Todo lo que se pueda, aunque algo
/// falle.
pub fn airplane(on: bool) -> Result<(), String> {
    let all = all_radios().map_err(|e| e.to_string())?;
    let mut before = FLYING.lock().map_err(|e| e.to_string())?;
    let which: Vec<RadioKind> = if on {
        let lit = all.iter().filter(|r| r.State() == Ok(RadioState::On));
        *before = lit.filter_map(|r| r.Kind().ok()).collect();
        before.clone()
    } else {
        let known = std::mem::take(&mut *before);
        if known.is_empty() {
            vec![RadioKind::WiFi]
        } else {
            known
        }
    };
    let want = if on { RadioState::Off } else { RadioState::On };
    let mut out = Ok(());
    for r in all.iter().filter(|r| r.Kind().is_ok_and(|k| which.contains(&k))) {
        match r.SetStateAsync(want).and_then(|op| op.get()) {
            Ok(RadioAccessStatus::Allowed) => {}
            Ok(s) => out = Err(format!("a radio: {}", s.0)),
            Err(e) => out = Err(format!("a radio: {e}")),
        }
    }
    out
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
        assert!(!seen(&n).wifi.typed, "abierta");
        n.bSecurityEnabled = true.into();
        n.dot11DefaultAuthAlgorithm = DOT11_AUTH_ALGO_RSNA_PSK;
        assert!(seen(&n).wifi.typed);
    }

    #[test]
    fn the_profile_of_a_home_network() {
        let xml = profile_xml("Tom & Co", b"Tom & Co", "WPA3SAE", "a<b>\"c'd&");
        assert!(xml.contains("<hex>546F6D202620436F</hex><name>Tom &amp; Co</name>"));
        assert!(xml.contains("<keyMaterial>a&lt;b&gt;&quot;c&apos;d&amp;</keyMaterial>"));
        assert!(xml.contains("<authentication>WPA3SAE</authentication>"));
    }
}
