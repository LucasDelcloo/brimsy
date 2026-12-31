//! Por dónde sale el sonido, el micrófono y el volumen de cada programa. Elegir la salida usa
//! `IPolicyConfig`, la interfaz del propio panel de Windows, que Microsoft no
//! documenta: se declara a mano y solo se llama a `SetDefaultEndpoint`. La de
//! las llamadas se deja como está, igual que hace Windows.

use std::collections::HashMap;
use std::ffi::c_void;

use notchi_core::microphone::State;
use notchi_core::panels::{mixer, Gear, Mic, Output, Playing, Sound};
use windows::core::{Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, AudioSessionStateExpired, EDataFlow, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

use super::wide;
use crate::services::microphone;

use policy::IPolicyConfig;

mod policy {
    // Los nombres de Windows, tal cual.
    #![allow(non_snake_case)]

    use std::ffi::c_void;

    use windows::core::{interface, HRESULT};
    use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

    /// Los métodos van en su orden solo para que `SetDefaultEndpoint` caiga en su
    /// sitio; a ningún otro se le llama.
    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: windows::core::IUnknown {
        fn GetMixFormat(&self, id: *const u16, format: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(&self, id: *const u16, default: i32, format: *mut *mut c_void) -> HRESULT;
        fn ResetDeviceFormat(&self, id: *const u16) -> HRESULT;
        fn SetDeviceFormat(&self, id: *const u16, endpoint: *mut c_void, mix: *mut c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, id: *const u16, default: i32, usual: *mut i64, least: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, id: *const u16, period: *mut i64) -> HRESULT;
        fn GetShareMode(&self, id: *const u16, mode: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, id: *const u16, mode: *mut c_void) -> HRESULT;
        fn GetPropertyValue(&self, id: *const u16, key: *const PROPERTYKEY, value: *mut c_void) -> HRESULT;
        fn SetPropertyValue(&self, id: *const u16, key: *const PROPERTYKEY, value: *mut c_void) -> HRESULT;
        pub fn SetDefaultEndpoint(&self, id: *const u16, role: i32) -> HRESULT;
    }
}

const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

const FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};

pub fn make_default(id: &str) -> windows::core::Result<()> {
    let id = wide(id);
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
        for role in [eMultimedia, eConsole] {
            policy.SetDefaultEndpoint(id.as_ptr(), role.0).ok()?;
        }
    }
    Ok(())
}

/// El nivel del micrófono en uso. Callarlo es de `services::microphone`.
pub fn set_mic(level: f32) -> windows::core::Result<()> {
    let all = enumerator()?;
    unsafe {
        let v: IAudioEndpointVolume = all.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
        v.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
    }
}

fn mic(all: &IMMDeviceEnumerator) -> windows::core::Result<Mic> {
    unsafe {
        let v: IAudioEndpointVolume = all.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
        Ok(Mic {
            level: v.GetMasterVolumeLevelScalar()?,
            // Como el notch: callado solo si también lo está el de las llamadas.
            muted: microphone::look_at(all) == State::Muted,
        })
    }
}

/// Los de una clase, con el que se usa ahora marcado.
fn choices(all: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<Output> {
    let current = unsafe { all.GetDefaultAudioEndpoint(flow, eConsole) }
        .map(|d| id_of(&d))
        .unwrap_or_default();
    devices(all, flow)
        .iter()
        .map(|d| (id_of(d), d))
        .map(|(id, d)| Output {
            name: name_of(d).unwrap_or_default(),
            current: !id.is_empty() && id == current,
            gear: if flow == eCapture { Gear::Mic } else { gear_of(d) },
            id,
        })
        .filter(|o| !o.id.is_empty() && !o.name.is_empty())
        .collect()
}

/// Lo que suena, y cómo se llama cada proceso y cuál es su archivo: solo se
/// mira una vez.
#[derive(Default)]
pub struct Mixer {
    names: HashMap<u32, (String, String)>,
}

impl Mixer {
    pub fn read(&mut self) -> Option<Sound> {
        let all = enumerator().ok()?;
        let apps = devices(&all, eRender)
            .iter()
            .flat_map(sessions)
            .filter_map(|(pid, volume)| {
                let (name, path) = self.name(pid)?;
                Some(Playing {
                    name,
                    path,
                    level: unsafe { volume.GetMasterVolume() }.ok()?,
                    muted: unsafe { volume.GetMute() }.is_ok_and(|m| m.as_bool()),
                })
            })
            .collect();
        Some(Sound {
            outputs: choices(&all, eRender),
            inputs: choices(&all, eCapture),
            mic: mic(&all).ok(),
            apps: mixer(apps),
        })
    }

    /// Pone a `level` todo lo que suena de ese programa.
    pub fn set(&mut self, app: &str, level: f32) {
        self.each(app, |volume| unsafe {
            let _ = volume.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null());
            // Subirlo quita el silencio, como en Windows.
            if level > 0.0 {
                let _ = volume.SetMute(false, std::ptr::null());
            }
        });
    }

    /// Calla (o no) todo lo que suena de ese programa.
    pub fn mute(&mut self, app: &str, on: bool) {
        self.each(app, |volume| unsafe {
            let _ = volume.SetMute(on, std::ptr::null());
        });
    }

    fn each(&mut self, app: &str, f: impl Fn(&ISimpleAudioVolume)) {
        let Ok(all) = enumerator() else { return };
        for (pid, volume) in devices(&all, eRender).iter().flat_map(sessions) {
            if self.name(pid).is_some_and(|n| n.0 == app) {
                f(&volume);
            }
        }
    }

    fn name(&mut self, pid: u32) -> Option<(String, String)> {
        if let Some(n) = self.names.get(&pid) {
            return Some(n.clone());
        }
        let name = program(pid)?;
        self.names.insert(pid, name.clone());
        Some(name)
    }
}

pub(super) fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn devices(all: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<IMMDevice> {
    unsafe {
        let Ok(list) = all.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.Item(i).ok()).collect()
    }
}

/// Un texto de `CoTaskMemAlloc`, que se suelta aquí.
pub(super) fn owned(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: termina en NUL, es nuestro y se libera una sola vez.
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

pub(super) fn id_of(d: &IMMDevice) -> String {
    unsafe { d.GetId() }.map(owned).unwrap_or_default()
}

fn name_of(d: &IMMDevice) -> Option<String> {
    unsafe {
        let store = d.OpenPropertyStore(STGM_READ).ok()?;
        let v = store.GetValue(&FRIENDLY_NAME).ok()?;
        PropVariantToStringAlloc(&v).ok().map(owned)
    }
}

/// Qué clase de salida es, según su controlador.
fn gear_of(d: &IMMDevice) -> Gear {
    // Los de `EndpointFormFactor`: 3 auriculares, 5 con micrófono, 6 un
    // teléfono, 9 lo que va por el cable de la pantalla.
    let form = unsafe {
        d.OpenPropertyStore(STGM_READ)
            .and_then(|s| s.GetValue(&FORM_FACTOR))
            .and_then(|v| PropVariantToUInt32(&v))
    };
    match form {
        Ok(3 | 5 | 6) => Gear::Headphones,
        Ok(9) => Gear::Screen,
        _ => Gear::Speaker,
    }
}

/// Lo que suena por una salida: el proceso y su volumen. Sin los sonidos del
/// sistema, que no son de ningún programa.
fn sessions(d: &IMMDevice) -> Vec<(u32, ISimpleAudioVolume)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(list) = d
            .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            .and_then(|m| m.GetSessionEnumerator())
        else {
            return out;
        };
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(s) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else {
                continue;
            };
            if s.GetState() == Ok(AudioSessionStateExpired) || s.IsSystemSoundsSession() == S_OK {
                continue;
            }
            if let (Ok(pid), Ok(volume)) = (s.GetProcessId(), s.cast::<ISimpleAudioVolume>()) {
                out.push((pid, volume));
            }
        }
    }
    out
}

/// Dónde está el programa de un proceso, si sigue en marcha.
pub fn program_path(pid: u32) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(p);
        read.ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// Cómo se llama un programa (lo que dice su archivo o, si no dice nada, el
/// nombre del archivo) y dónde está. `None` si el proceso ya no está.
fn program(pid: u32) -> Option<(String, String)> {
    let path = program_path(pid)?;
    let stem = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
    Some((described(&path).unwrap_or(stem), path))
}

/// La descripción que lleva un ejecutable ("Google Chrome").
pub fn described(path: &str) -> Option<String> {
    let path = wide(path);
    let file = PCWSTR(path.as_ptr());
    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 {
            return None;
        }
        // De u16 en u16: dentro hay textos anchos, y así quedan alineados.
        let mut data = vec![0u16; (size as usize).div_ceil(2)];
        GetFileVersionInfoW(file, 0, size, data.as_mut_ptr().cast()).ok()?;
        let value = |name: &str| -> Option<(*const u16, usize)> {
            let (name, mut p, mut len) = (wide(name), std::ptr::null_mut::<c_void>(), 0u32);
            let found = VerQueryValueW(data.as_ptr().cast(), PCWSTR(name.as_ptr()), &mut p, &mut len).as_bool();
            (found && !p.is_null() && len > 0).then_some((p as *const u16, len as usize))
        };
        // SAFETY: Windows apunta dentro de `data`, que vive hasta el final; el
        // idioma y la página de códigos son dos u16, y el texto mide `len`.
        let (t, bytes) = value(r"\VarFileInfo\Translation")?;
        if bytes < 4 {
            return None;
        }
        let (lang, page) = (*t, *t.add(1));
        let (p, len) = value(&format!(r"\StringFileInfo\{lang:04x}{page:04x}\FileDescription"))?;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        let text = text.trim_matches('\0').trim().to_string();
        (!text.is_empty() && text.chars().count() <= 60).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_the_name_its_file_gives_it() {
        let win = std::env::var("SystemRoot").unwrap();
        // Lo que diga cambia con el idioma de Windows; que diga algo, no.
        assert!(described(&format!(r"{win}\explorer.exe")).is_some_and(|n| !n.contains('\0')));
        assert_eq!(described(r"C:\no such file.exe"), None);
        assert!(program(std::process::id()).is_some());
    }
}
