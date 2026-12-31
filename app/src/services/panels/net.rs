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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use notchi_core::panels::{networks, still_there, wipe, Network, Radio as Switch, Secret, Wifi};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::{ConnectionProfile, NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_infrastructure, wlan_connection_mode_discovery_unsecure, wlan_connection_mode_profile, wlan_interface_state_connected,
    WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
    WlanGetProfile, WlanOpenHandle, WlanRegisterNotification, WlanScan, WlanSetProfile, DOT11_AUTH_ALGORITHM, DOT11_AUTH_ALGO_80211_OPEN,
    DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_SSID, L2_NOTIFICATION_DATA, WLAN_AVAILABLE_NETWORK,
    WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_PARAMETERS,
    WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WLAN_NOTIFICATION_SOURCE_ACM, WLAN_NOTIFICATION_SOURCE_NONE, WLAN_PROFILE_USER,
};

use super::{wide, Msg};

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

    /// El perfil guardado con ese nombre. La contraseña viene cifrada: aquí no
    /// se pide la otra.
    fn profile(&self, card: &GUID, name: &str) -> Result<Profile, String> {
        let name = wide(name);
        let (mut xml, mut flags, mut access) = (PWSTR::null(), 0u32, 0u32);
        let code = unsafe {
            WlanGetProfile(
                self.0,
                card,
                PCWSTR(name.as_ptr()),
                None,
                &mut xml,
                Some(&mut flags),
                Some(&mut access),
            )
        };
        if code != 0 || xml.is_null() {
            return Err(format!("reading a profile: {code}"));
        }
        // SAFETY: un texto terminado en NUL que es nuestro hasta soltarlo.
        let text = unsafe {
            let text = xml.to_string();
            WlanFreeMemory(xml.0 as *const c_void);
            text
        };
        let own = flags & WLAN_PROFILE_USER != 0;
        Ok(Profile {
            xml: text.map_err(|e| e.to_string())?,
            flags: flags & WLAN_PROFILE_USER,
            // El permiso solo cuenta en los de todos los usuarios.
            locked: !own && access & WLAN_WRITE_ACCESS != WLAN_WRITE_ACCESS,
        })
    }

    /// Cambia si Windows se conecta solo con ese perfil; lo demás queda igual.
    fn set_auto(&self, card: &GUID, name: &str, on: bool) -> Result<(), String> {
        let p = self.profile(card, name)?;
        if is_auto(&p.xml) == Some(on) {
            return Ok(());
        }
        let xml = wide(&with_auto(&p.xml, on).ok_or("a profile without its mode")?);
        let mut reason = 0u32;
        match unsafe { WlanSetProfile(self.0, card, p.flags, PCWSTR(xml.as_ptr()), PCWSTR::null(), true, None, &mut reason) } {
            0 => Ok(()),
            code => Err(format!("changing a profile: {code} ({reason})")),
        }
    }
}

/// `WLAN_WRITE_ACCESS`: el permiso para cambiar un perfil.
const WLAN_WRITE_ACCESS: u32 = 0x70023;

/// Un perfil como lo guarda Windows.
struct Profile {
    xml: String,
    flags: u32,
    /// Solo lo cambia un administrador.
    locked: bool,
}

const MODE: (&str, &str) = ("<connectionMode>", "</connectionMode>");

/// Dónde está el modo de conexión en un perfil.
fn mode_in(xml: &str) -> Option<std::ops::Range<usize>> {
    let from = xml.find(MODE.0)? + MODE.0.len();
    let to = from + xml[from..].find(MODE.1)?;
    Some(from..to)
}

fn is_auto(xml: &str) -> Option<bool> {
    Some(xml[mode_in(xml)?].trim() == "auto")
}

fn with_auto(xml: &str, on: bool) -> Option<String> {
    let mut out = xml.to_string();
    out.replace_range(mode_in(xml)?, if on { "auto" } else { "manual" });
    Some(out)
}

/// Lo que Windows avisa mientras el panel está abierto: que terminó de buscar, o
/// que se entró en una red o se salió de ella.
struct Ear {
    wlan: HANDLE,
    heard: Box<Heard>,
}

struct Heard {
    bell: Mutex<Sender<Msg>>,
    searching: AtomicBool,
}

/// Los avisos que interesan (`WLAN_NOTIFICATION_ACM`).
const SCAN_DONE: [u32; 2] = [7, 8];
const CHANGED: [u32; 4] = [10, 11, 21, 26];

unsafe extern "system" fn on_news(data: *mut L2_NOTIFICATION_DATA, heard: *mut c_void) {
    // SAFETY: Windows da un aviso válido, y `heard` vive hasta que `Ear` se da
    // de baja, que espera a los avisos a medias.
    let (code, heard) = ((*data).NotificationCode, &*(heard as *const Heard));
    let done = SCAN_DONE.contains(&code);
    if done {
        heard.searching.store(false, Ordering::Relaxed);
    }
    if done || CHANGED.contains(&code) {
        if let Ok(bell) = heard.bell.lock() {
            let _ = bell.send(Msg::Look);
        }
    }
}

impl Ear {
    /// `None` si Windows no quiere avisar: queda leer cada poco.
    fn open(wlan: &Wlan, bell: Sender<Msg>) -> Option<Self> {
        let heard = Box::new(Heard {
            bell: Mutex::new(bell),
            searching: AtomicBool::new(false),
        });
        let at: *const Heard = &*heard;
        let code = unsafe {
            WlanRegisterNotification(
                wlan.0,
                WLAN_NOTIFICATION_SOURCE_ACM,
                false,
                Some(on_news),
                Some(at as *const c_void),
                None,
                None,
            )
        };
        (code == 0).then_some(Ear { wlan: wlan.0, heard })
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        unsafe {
            WlanRegisterNotification(self.wlan, WLAN_NOTIFICATION_SOURCE_NONE, false, None, None, None, None);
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
            plain: !n.bSecurityEnabled.as_bool() && n.dot11DefaultAuthAlgorithm == DOT11_AUTH_ALGO_80211_OPEN,
            ..Default::default()
        },
        ssid: n.dot11Ssid,
        profile,
        auth: n.dot11DefaultAuthAlgorithm,
    }
}

/// Las redes de la última lectura, para enseñarlas al volver a abrir. Solo en
/// memoria, y un rato: en otro sitio hay otras.
static BEFORE: Mutex<Option<(Instant, Vec<Wifi>)>> = Mutex::new(None);
const REMEMBER: Duration = Duration::from_secs(180);

/// Mientras Windows busca se mira más a menudo, y como mucho esto.
const LOOK: Duration = Duration::from_millis(300);
const SEARCH: Duration = Duration::from_secs(5);

pub struct Net {
    /// Antes que `wlan`: se da de baja con el servicio aún abierto.
    ear: Option<Ear>,
    asked: Option<Instant>,
    wlan: Option<Wlan>,
    /// La red cuya contraseña no valió; lo escribe el hilo que probó.
    failed: Arc<Mutex<Option<String>>>,
    /// Los dispositivos tardan: en la primera lectura no van.
    quick: bool,
}

impl Net {
    pub(super) fn open(bell: Sender<Msg>) -> Self {
        let wlan = Wlan::open();
        let mut net = Net {
            ear: wlan.as_ref().and_then(|w| Ear::open(w, bell)),
            asked: None,
            wlan,
            failed: Arc::default(),
            quick: true,
        };
        net.scan();
        net
    }

    /// Que Windows busque ya: las nuevas llegan en las lecturas siguientes.
    pub fn scan(&mut self) {
        let Some((w, card)) = self.wlan.as_ref().and_then(|w| Some((w, w.card()?))) else {
            return;
        };
        let searching = |on| {
            if let Some(e) = &self.ear {
                e.heard.searching.store(on, Ordering::Relaxed);
            }
        };
        // Antes de pedirlo: el aviso de que terminó puede llegar enseguida.
        searching(true);
        let ok = unsafe { WlanScan(w.0, &card, None, None, None) } == 0;
        if !ok {
            searching(false);
        }
        self.asked = ok.then(Instant::now);
    }

    fn searching(&self) -> bool {
        let going = self.ear.as_ref().is_none_or(|e| e.heard.searching.load(Ordering::Relaxed));
        going && self.asked.is_some_and(|t| t.elapsed() < SEARCH)
    }

    /// Cuándo volver a mirar, si está buscando.
    pub fn soon(&self) -> Option<Duration> {
        self.searching().then_some(LOOK)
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
            // Antes de leer: si termina a medias, esta lista aún puede ser corta.
            out.searching = self.searching();
            match card.map(|(w, g)| (w.seen(&g), w, g)).map(|(r, w, g)| r.map(|all| told(w, &g, all))) {
                Some(Ok(all)) => {
                    let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
                    out.list = match &*before {
                        Some((at, old)) if out.searching && at.elapsed() < REMEMBER => still_there(all, old),
                        _ => networks(all),
                    };
                    if !out.searching {
                        *before = Some((Instant::now(), out.list.clone()));
                    }
                }
                Some(Err(code)) => out.hidden = code == ERROR_ACCESS_DENIED.0,
                None => {}
            }
        }
        out
    }

    /// Que Windows entre solo en una red guardada, o no.
    pub fn auto_join(&self, name: &str, on: bool) -> Result<(), String> {
        let wlan = self.wlan.as_ref().ok_or("no Wi-Fi service")?;
        let card = wlan.card().ok_or("no Wi-Fi card")?;
        let all = wlan.seen(&card).map_err(|c| format!("no list of networks ({c})"))?;
        let mut names: Vec<String> = all.into_iter().filter(|s| s.wifi.name == name).filter_map(|s| s.profile).collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Err("the network is not saved".into());
        }
        names.iter().try_for_each(|p| wlan.set_auto(&card, p, on))
    }

    /// Prueba una contraseña, en un hilo: tarda hasta que Windows entra o se
    /// rinde, y sigue aunque se cierre el panel.
    pub fn join_with(&self, name: &str, secret: &Secret, auto: bool) {
        *self.failed.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let (name, secret, failed) = (name.to_string(), secret.clone(), self.failed.clone());
        let work = move || {
            if let Err(e) = try_new(&name, &secret, auto) {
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

/// Lo que cuenta el perfil de cada red guardada.
fn told(wlan: &Wlan, card: &GUID, all: Vec<Seen>) -> Vec<Wifi> {
    let one = |s: Seen| {
        let p = s.profile.as_deref().and_then(|p| wlan.profile(card, p).ok());
        Wifi {
            auto: p.as_ref().and_then(|p| is_auto(&p.xml)),
            auto_locked: p.is_some_and(|p| p.locked),
            ..s.wifi
        }
    };
    all.into_iter().map(one).collect()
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

/// El perfil que guarda Windows de una red de casa (o de una abierta, sin
/// `kind`); `auto`, si se conecta solo de aquí en adelante.
fn profile_xml(name: &str, ssid: &[u8], kind: Option<&str>, password: &str, auto: bool) -> String {
    let text = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    };
    let hex: String = ssid.iter().map(|b| format!("{b:02X}")).collect();
    let (name, key) = (text(name), text(password));
    let mode = if auto { "auto" } else { "manual" };
    let (kind, cipher, key) = match kind {
        Some(k) => (
            k,
            "AES",
            format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{key}</keyMaterial></sharedKey>"),
        ),
        None => ("open", "none", String::new()),
    };
    format!(
        "<?xml version=\"1.0\"?>\
         <WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{name}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID></SSIDConfig>\
         <connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode>\
         <MSM><security><authEncryption><authentication>{kind}</authentication><encryption>{cipher}</encryption>\
         <useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>"
    )
}

/// Lo que se le deja a Windows para entrar en una red nueva.
const JOIN_WAIT: Duration = Duration::from_secs(15);

fn try_new(name: &str, secret: &Secret, auto: bool) -> Result<(), String> {
    let wlan = Wlan::open().ok_or("no Wi-Fi service")?;
    let card = wlan.card().ok_or("no Wi-Fi card")?;
    let all = wlan.seen(&card).map_err(|c| format!("no list of networks ({c})"))?;
    let mine = || all.iter().filter(|s| s.wifi.name == name);
    // Con un perfil guardado no se pregunta: el de alguien no se pisa ni se quita.
    if mine().any(|s| s.profile.is_some()) {
        return Err("the network is already saved".into());
    }
    let home = mine().find_map(|s| Some((s, Some(home_kind(s.auth)?))));
    let open = || mine().find(|s| s.wifi.plain).map(|s| (s, None));
    let (net, kind) = home.or_else(open).ok_or("the network is gone")?;
    let ssid = &net.ssid.ucSSID[..(net.ssid.uSSIDLength as usize).min(32)];
    let mut xml = profile_xml(name, ssid, kind, secret.show(), auto);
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
    Err(format!("not connected ({code})"))
}

/// Si la red pide entrar en su página antes de dar Internet.
fn wants_sign_in() -> bool {
    let level = |p: &ConnectionProfile| p.GetNetworkConnectivityLevel().ok();
    match NetworkInformation::GetInternetConnectionProfile().ok().as_ref().and_then(level) {
        Some(NetworkConnectivityLevel::ConstrainedInternetAccess) => true,
        Some(NetworkConnectivityLevel::InternetAccess) => false,
        // Con la página sin pasar, Windows puede no dar ninguna conexión "de
        // Internet" (visto en un tren): se miran todas.
        _ => NetworkInformation::GetConnectionProfiles().is_ok_and(|all| {
            all.into_iter()
                .any(|p| level(&p) == Some(NetworkConnectivityLevel::ConstrainedInternetAccess))
        }),
    }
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
        let xml = profile_xml("Tom & Co", b"Tom & Co", Some("WPA3SAE"), "a<b>\"c'd&", true);
        assert!(xml.contains("<hex>546F6D202620436F</hex><name>Tom &amp; Co</name>"));
        assert!(xml.contains("<keyMaterial>a&lt;b&gt;&quot;c&apos;d&amp;</keyMaterial>"));
        assert!(xml.contains("<authentication>WPA3SAE</authentication>"));
        assert_eq!(is_auto(&xml), Some(true));
        let open = profile_xml("Cafe", b"Cafe", None, "", false);
        assert!(open.contains("<authentication>open</authentication><encryption>none</encryption>") && !open.contains("sharedKey"));
        assert_eq!(is_auto(&open), Some(false));
    }

    #[test]
    fn only_the_mode_of_a_profile_changes() {
        let xml = "<a><connectionMode>manual</connectionMode><b>manual</b></a>";
        let auto = with_auto(xml, true).unwrap();
        assert_eq!(auto, "<a><connectionMode>auto</connectionMode><b>manual</b></a>");
        assert_eq!(with_auto(&auto, false).as_deref(), Some(xml));
        assert_eq!((is_auto("<a/>"), with_auto("<a/>", true)), (None, None));
    }

    /// En este PC, a mano: guarda una red inventada, cambia su modo y la quita.
    /// Y cuánto tardan en llegar las redes al abrir el panel.
    #[test]
    #[ignore = "writes a made-up network on this PC and removes it"]
    fn on_this_pc() {
        let _com = crate::services::http::MtaGuard::new();
        let w = Wlan::open().unwrap();
        let card = w.card().unwrap();
        let name = "Brimsy test 4f1c";
        assert!(w.profile(&card, name).is_err(), "ya existe");
        let (xml, wname, mut why) = (
            wide(&profile_xml(name, name.as_bytes(), Some("WPA2PSK"), "not a real one", false)),
            wide(name),
            0,
        );
        let set = unsafe { WlanSetProfile(w.0, &card, 0, PCWSTR(xml.as_ptr()), PCWSTR::null(), false, None, &mut why) };
        let seen = || w.profile(&card, name).map(|p| (is_auto(&p.xml), p.locked));
        let first = seen();
        let on = w.set_auto(&card, name, true);
        let second = seen();
        let off = w.set_auto(&card, name, false);
        let third = seen();
        let gone = unsafe { WlanDeleteProfile(w.0, &card, PCWSTR(wname.as_ptr()), None) };
        println!("saved {set}, {first:?}, on {on:?} {second:?}, off {off:?} {third:?}, removed {gone}");
        assert_eq!((set, gone), (0, 0));

        let (tx, rx) = std::sync::mpsc::channel();
        for round in 1..=2 {
            let t = Instant::now();
            let mut net = Net::open(tx.clone());
            while t.elapsed() < Duration::from_secs(4) {
                let n = net.read();
                println!(
                    "round {round}, {} ms: {} networks, searching {}",
                    t.elapsed().as_millis(),
                    n.list.len(),
                    n.searching
                );
                let _ = rx.recv_timeout(net.soon().unwrap_or(Duration::from_millis(2500)));
            }
        }
    }
}
