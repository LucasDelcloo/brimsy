//! El icono de verdad de un programa, para los avisos y el mezclador. Sacarlo
//! puede leer el disco: va en su propio hilo, y cada uno se pide una vez.
//!
//! La clave es la ruta de su `.exe` o `shell:AppsFolder\` y su identificador.
//! De una app de la Tienda se usa su logotipo sin el borde vacío: el icono que
//! da el Shell es ese mismo, pequeño sobre un cuadro de color.

use std::sync::mpsc::{self, Sender};

use windows::core::{Interface, Result as WinResult, HSTRING};
use windows::ApplicationModel::AppInfo;
use windows::Foundation::Size;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{E_FAIL, SIZE};
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::{IWICBitmapSource, WICBitmapUsePremultipliedAlpha};
use windows::Win32::System::Com::COINIT_MULTITHREADED;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

use notchi_core::icon_fit::{close_up, shrunk, trimmed, Square};

use crate::events::{AppEvent, EventSink};
use crate::gfx::{Image, ImageData};
use crate::services::imaging::{decode_art, fit_within, source_size, to_pbgra, wic_factory, ComInit};

/// A lo que se pide: el dibujo grande del programa, que se reduce una sola vez.
const PX: u32 = 256;
/// Lo que mide el de un programa antiguo, sin dibujo grande: Windows lo da
/// perdido en medio de uno vacío.
const OLD_PX: u32 = 48;

pub struct AppIcons(Sender<(String, u32)>);

impl AppIcons {
    pub fn start(sink: EventSink) -> Option<Self> {
        let (tx, rx) = mpsc::channel::<(String, u32)>();
        let work = move || {
            let _com = ComInit::new(COINIT_MULTITHREADED);
            for (key, px) in rx {
                let image = load(&key, px);
                sink.send(AppEvent::AppIcon { key, px, image });
            }
        };
        match std::thread::Builder::new().name("app-icons".into()).spawn(work) {
            Ok(_) => Some(AppIcons(tx)),
            Err(e) => {
                crate::pwarn!("app icons: no thread: {e}");
                None
            }
        }
    }

    pub fn ask(&self, key: String, px: u32) {
        let _ = self.0.send((key, px));
    }
}

/// El icono, a `px` píxeles de lado (o menos, si no lo hay tan grande).
fn load(key: &str, px: u32) -> Option<Image> {
    let (side, pixels) = shrunk(close_up(source(key)?), px);
    Some(ImageData::new(side, side, pixels))
}

fn source(key: &str) -> Option<Square> {
    let id = key.strip_prefix(notchi_core::shell_app::APPS_FOLDER);
    let packaged = id.filter(|id| id.contains('!'));
    packaged.and_then(logo).or_else(|| program_icon(key)).or_else(|| sender_icon(id?))
}

/// El de un programa que manda avisos sin estar en Inicio: el que dejó escrito
/// para ellos, o el del programa que tiene el icono junto al reloj.
fn sender_icon(id: &str) -> Option<Square> {
    use super::note_open::{registered, tray_program};
    if let Some(exe) = tray_program(id) {
        return program_icon(&exe);
    }
    let path = registered(id, "IconUri")?;
    // `programa.exe,0`: el número es cuál de los suyos.
    let file = path
        .rsplit_once(',')
        .filter(|(_, n)| n.trim().parse::<i32>().is_ok())
        .map_or(path.as_str(), |(f, _)| f);
    if file.to_ascii_lowercase().ends_with(".exe") {
        return program_icon(file);
    }
    /// Un icono no pesa más.
    const MAX: u64 = 4 * 1024 * 1024;
    let small = std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() <= MAX);
    let img = small
        .then(|| std::fs::read(file).ok())
        .flatten()
        .and_then(|b| decode_art(&b, PX).ok())?;
    trimmed(&img.pixels, img.width, img.height)
}

/// Para la prueba a mano de los avisos.
#[cfg(test)]
pub fn has_icon(key: &str) -> bool {
    source(key).is_some()
}

fn logo(id: &str) -> Option<Square> {
    let side = Size {
        Width: PX as f32,
        Height: PX as f32,
    };
    let bytes = || -> WinResult<Vec<u8>> {
        let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(id))?;
        let stream = info.DisplayInfo()?.GetLogo(side)?.OpenReadAsync()?.get()?;
        let n = stream.Size()?.min(4 * 1024 * 1024) as u32;
        let reader = DataReader::CreateDataReader(&stream)?;
        // Puede dar menos de lo que dijo.
        let n = reader.LoadAsync(n)?.get()?;
        let mut bytes = vec![0u8; n as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    let img = decode_art(&bytes().ok()?, PX).ok()?;
    trimmed(&img.pixels, img.width, img.height)
}

/// El de un programa, con su propio margen si es el grande.
fn program_icon(key: &str) -> Option<Square> {
    let large = unsafe { shell_icon(key, PX) }.ok()?;
    let seen = trimmed(&large.pixels, large.width, large.height)?;
    if large.width == large.height && seen.0 > 2 * OLD_PX {
        return Some((large.width, large.pixels.to_vec()));
    }
    let old = unsafe { shell_icon(key, OLD_PX) }.ok()?;
    trimmed(&old.pixels, old.width, old.height)
}

unsafe fn shell_icon(key: &str, px: u32) -> WinResult<Image> {
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(key), None)?;
    let size = SIZE {
        cx: px as i32,
        cy: px as i32,
    };
    let bitmap = item.GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
    let image = || -> WinResult<Image> {
        let factory = wic_factory()?;
        let source: IWICBitmapSource = factory
            .CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?
            .cast()?;
        let (w, h) = source_size(&source)?;
        let to = fit_within(w, h, px);
        let mut pixels = to_pbgra(&factory, &source, (w, h), to)?;
        // Del todo transparente: no hay dibujo.
        if pixels.iter().all(|v| *v == 0) {
            return Err(E_FAIL.into());
        }
        // Sin alfa: opaco.
        if pixels.iter().skip(3).step_by(4).all(|a| *a == 0) {
            pixels.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        Ok(ImageData::new(to.0, to.1, pixels))
    };
    let done = image();
    let _ = DeleteObject(bitmap);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_gives_the_icon_of_a_program() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let root = std::env::var("SystemRoot").unwrap();
        let i = load(&format!(r"{root}\explorer.exe"), 39).expect("an icon");
        assert!((i.width, i.height) == (39, 39) && i.pixels.iter().any(|p| *p != 0));
        assert!(load(r"C:\no such folder\none.exe", 39).is_none());
    }
}
