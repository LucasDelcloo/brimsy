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
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::{IWICBitmapSource, WICBitmapUsePremultipliedAlpha};
use windows::Win32::System::Com::COINIT_MULTITHREADED;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

use crate::events::{AppEvent, EventSink};
use crate::gfx::{Image, ImageData};
use crate::services::imaging::{decode_art, fit_within, source_size, to_pbgra, wic_factory, ComInit};

/// Lo que mide: se dibuja a 18 dp, y sobra para una pantalla densa.
const PX: u32 = 48;

pub struct AppIcons(Sender<String>);

impl AppIcons {
    pub fn start(sink: EventSink) -> Option<Self> {
        let (tx, rx) = mpsc::channel::<String>();
        let work = move || {
            let _com = ComInit::new(COINIT_MULTITHREADED);
            for key in rx {
                let image = load(&key);
                sink.send(AppEvent::AppIcon { key, image });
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

    pub fn ask(&self, key: String) {
        let _ = self.0.send(key);
    }
}

fn load(key: &str) -> Option<Image> {
    let packaged = key.strip_prefix(notchi_core::shell_app::APPS_FOLDER).filter(|id| id.contains('!'));
    packaged.and_then(logo).or_else(|| unsafe { shell_icon(key) }.ok())
}

fn logo(id: &str) -> Option<Image> {
    let side = Size { Width: 96.0, Height: 96.0 };
    let bytes = || -> WinResult<Vec<u8>> {
        let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(id))?;
        let stream = info.DisplayInfo()?.GetLogo(side)?.OpenReadAsync()?.get()?;
        let n = stream.Size()?.min(4 * 1024 * 1024) as u32;
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(n)?.get()?;
        let mut bytes = vec![0u8; n as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    let img = decode_art(&bytes().ok()?, 96).ok()?;
    let (w, h, pixels) = trimmed(&img.pixels, img.width, img.height)?;
    Some(ImageData::new(w, h, pixels))
}

unsafe fn shell_icon(key: &str) -> WinResult<Image> {
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(key), None)?;
    let size = SIZE {
        cx: PX as i32,
        cy: PX as i32,
    };
    let bitmap = item.GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
    let image = || -> WinResult<Image> {
        let factory = wic_factory()?;
        let source: IWICBitmapSource = factory
            .CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?
            .cast()?;
        let (w, h) = source_size(&source)?;
        let to = fit_within(w, h, PX);
        let mut pixels = to_pbgra(&factory, &source, (w, h), to)?;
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

/// Sin el borde transparente, y cuadrada. `None` si no hay nada que ver.
fn trimmed(px: &[u8], w: u32, h: u32) -> Option<(u32, u32, Vec<u8>)> {
    let seen = |x: u32, y: u32| px.get(((y * w + x) * 4 + 3) as usize).is_some_and(|a| *a > 10);
    let xs: Vec<u32> = (0..w).filter(|x| (0..h).any(|y| seen(*x, y))).collect();
    let ys: Vec<u32> = (0..h).filter(|y| (0..w).any(|x| seen(x, *y))).collect();
    let (x0, x1, y0, y1) = (*xs.first()?, *xs.last()?, *ys.first()?, *ys.last()?);
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let side = cw.max(ch);
    let (ox, oy) = ((side - cw) / 2, (side - ch) / 2);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..ch {
        let from = (((y0 + y) * w + x0) * 4) as usize;
        let to = (((oy + y) * side + ox) * 4) as usize;
        let n = (cw * 4) as usize;
        out[to..to + n].copy_from_slice(&px[from..from + n]);
    }
    Some((side, side, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_edge_goes_and_it_stays_square() {
        // 6×4, con dos píxeles juntos en la fila 2.
        let mut px = vec![0u8; 6 * 4 * 4];
        for x in [3, 4] {
            px[(2 * 6 + x) * 4 + 3] = 255;
        }
        let (w, h, out) = trimmed(&px, 6, 4).unwrap();
        assert_eq!((w, h, out.len()), (2, 2, 16));
        assert_eq!(out.iter().filter(|b| **b == 255).count(), 2);
        assert!(trimmed(&[0; 16], 2, 2).is_none());
    }

    #[test]
    fn windows_gives_the_icon_of_a_program() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let root = std::env::var("SystemRoot").unwrap();
        let i = load(&format!(r"{root}\explorer.exe")).expect("an icon");
        assert!(i.width <= PX && i.pixels.iter().any(|p| *p != 0));
        assert!(load(r"C:\no such folder\none.exe").is_none());
    }
}
