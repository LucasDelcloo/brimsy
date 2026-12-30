//! Las imágenes del portapapeles (capturas, fotos del navegador): un hilo que
//! las lee, las guarda como PNG en la carpeta de la caché, saca sus miniaturas
//! y las vuelve a copiar. Una captura 4K son 33 MB: nada de esto pasa por el
//! hilo de UI.
//!
//! Las miniaturas no se piden al Shell, que guardaría las suyas en la caché de
//! Windows: lo que se borra aquí, se borra del todo.

use crate::events::{AppEvent, EventSink, SendHwnd};
use crate::gfx::{Image, ImageData};
use crate::services::clipboard::{self, ImageBytes};
use crate::services::imaging::{source_size, to_pbgra, wic_factory, ComInit};
use crate::services::ocr;
use notchi_core::cliphist::{image_hash, image_name, is_image_name};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use windows::core::{Interface, Result as WinResult, HSTRING};
use windows::Win32::Foundation::{E_INVALIDARG, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::COINIT_MULTITHREADED;

/// El lado más largo que se guarda.
const MAX_SIDE: u32 = 16_384;
/// Ni más píxeles: abierta son cuatro bytes por cada uno, y un PNG de pocos KB
/// puede decir que mide lo que quiera. Tres pantallas 4K son 25 millones.
const MAX_PIXELS: u64 = 64_000_000;

enum Job {
    /// Leer la imagen que hay en el portapapeles (o, en una prueba, en este
    /// archivo) y guardarla.
    Grab(Option<PathBuf>, EventSink),
    /// Copiar una a la carpeta Capturas; `true`, para el Estante.
    Keep(String, bool, EventSink),
    Thumb(String, u32, EventSink),
    /// Leer el texto de una. En esta cola y no en un hilo suyo: si la imagen
    /// se acaba de copiar, el texto llega al portapapeles después de ella.
    Read(u64, String, EventSink),
    /// Volver a copiarlas: una como imagen, varias como archivos.
    Copy(Vec<String>, SendHwnd),
    Delete(Vec<String>),
    /// Borrar lo que no esté en esta lista (al arrancar: lo que dejó un cierre
    /// a medias).
    KeepOnly(Vec<String>),
}

static QUEUE: Mutex<Option<Sender<Job>>> = Mutex::new(None);

fn send(mut job: Job) {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(tx) = queue.as_ref() {
        match tx.send(job) {
            Ok(()) => return,
            Err(mpsc::SendError(j)) => job = j,
        }
    }
    let (tx, rx) = mpsc::channel();
    match std::thread::Builder::new().name("notchi-clips".into()).spawn(move || worker(rx)) {
        Ok(_) => {
            let _ = tx.send(job);
            *queue = Some(tx);
        }
        Err(e) => crate::pwarn!("clipboard: the image worker failed to start ({e})"),
    }
}

/// Contesta `AppEvent::ClipImage` si había una imagen que se pueda guardar.
pub fn grab(sink: EventSink) {
    send(Job::Grab(None, sink));
}

/// Como `grab`, de un archivo: las pruebas no tocan el portapapeles.
pub fn grab_file(path: PathBuf, sink: EventSink) {
    send(Job::Grab(Some(path), sink));
}

/// Contesta `AppEvent::SnipKept`.
pub fn keep(name: String, shelf: bool, sink: EventSink) {
    send(Job::Keep(name, shelf, sink));
}

/// Contesta `AppEvent::ShelfThumb` con la ruta (`path_of`) de `name`.
pub fn request_thumb(name: String, px: u32, sink: EventSink) {
    send(Job::Thumb(name, px, sink));
}

/// Contesta `AppEvent::ImageRead`.
pub fn read_text(id: u64, name: String, sink: EventSink) {
    send(Job::Read(id, name, sink));
}

pub fn copy(names: Vec<String>, owner: SendHwnd) {
    send(Job::Copy(names, owner));
}

pub fn delete(names: Vec<String>) {
    if !names.is_empty() {
        send(Job::Delete(names));
    }
}

/// Sin carpeta no hay nada que limpiar, ni hilo que arrancar.
pub fn keep_only(names: Vec<String>) {
    if crate::paths::clip_images_dir().is_dir() {
        send(Job::KeepOnly(names));
    }
}

/// Las borra todas, aquí y ahora (al cerrar sin guardar el historial).
pub fn wipe() {
    match std::fs::remove_dir_all(crate::paths::clip_images_dir()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => crate::pwarn!("clipboard: removing the images failed ({e})"),
        _ => {}
    }
}

pub fn path_of(name: &str) -> PathBuf {
    crate::paths::clip_images_dir().join(name)
}

fn worker(rx: Receiver<Job>) {
    crate::services::background_thread();
    let _com = ComInit::new(COINIT_MULTITHREADED);
    let dir = crate::paths::clip_images_dir();
    while let Ok(job) = rx.recv() {
        match job {
            Job::Grab(from, sink) => {
                let bytes = match from {
                    Some(path) => std::fs::read(path).ok().map(ImageBytes::Png),
                    None => clipboard::read_image(),
                };
                let Some(bytes) = bytes else {
                    sink.send(AppEvent::ClipImageLost);
                    continue;
                };
                match store(&dir, bytes, &image_name(crate::clock::local_now())) {
                    Ok((w, h, hash, name)) => sink.send(AppEvent::ClipImage { w, h, hash, name }),
                    Err(e) => {
                        crate::pwarn!("clipboard: an image could not be kept ({e})");
                        sink.send(AppEvent::ClipImageLost);
                    }
                }
            }
            Job::Keep(name, shelf, sink) => {
                let kept = crate::paths::screenshots_dir()
                    .ok_or_else(|| "no Screenshots folder".to_string())
                    .and_then(|to| keep_in(&to, &dir.join(&name)));
                if let Err(e) = &kept {
                    crate::pwarn!("clipboard: a snip was not saved ({e})");
                }
                let path = kept.ok().map(|p| p.to_string_lossy().into_owned());
                sink.send(AppEvent::SnipKept { path, shelf });
            }
            Job::Thumb(name, px, sink) => {
                let path = dir.join(&name);
                let image = std::fs::read(&path).ok().and_then(|b| thumb(&b, px).ok());
                sink.send(AppEvent::ShelfThumb {
                    path: path.to_string_lossy().into_owned(),
                    image,
                });
            }
            Job::Read(id, name, sink) => {
                // Primero el motor: sin él sobra abrir la imagen, que puede ser grande.
                let got = ocr::engine().map_or(ocr::Got::NoEngine, |engine| {
                    let image = std::fs::read(dir.join(&name)).ok().and_then(|b| decode(&b).ok());
                    image.map_or(ocr::Got::Failed, |(w, h, px)| ocr::read(&engine, w, h, px))
                });
                sink.send(AppEvent::ImageRead { id, got });
            }
            Job::Copy(names, owner) => {
                let ok = match names.as_slice() {
                    [one] => std::fs::read(dir.join(one))
                        .ok()
                        .and_then(|png| decode(&png).ok().map(|p| (png, p)))
                        .is_some_and(|(png, (w, h, px))| clipboard::set_image(owner.hwnd(), &png, &to_dib(w, h, &px))),
                    many => clipboard::set_files(owner.hwnd(), &many.iter().map(|n| dir.join(n)).collect::<Vec<_>>()),
                };
                crate::pinfo!(
                    "clipboard: {} image(s) copied again{}",
                    names.len(),
                    if ok { "" } else { " (failed)" }
                );
            }
            Job::Delete(names) => {
                for n in names {
                    let _ = std::fs::remove_file(dir.join(n));
                }
            }
            Job::KeepOnly(names) => {
                for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    if !f.file_name().to_str().is_some_and(|n| names.iter().any(|k| k == n)) {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
            }
        }
    }
}

/// Guarda la imagen en `dir` con el nombre `stem` (y un número si ya está).
/// Devuelve su tamaño, su huella y su nombre.
fn store(dir: &Path, bytes: ImageBytes, stem: &str) -> Result<(u32, u32, u64, String), String> {
    let bmp;
    let (raw, png) = match &bytes {
        ImageBytes::Png(b) => (b.as_slice(), true),
        ImageBytes::Dib(b) => {
            bmp = with_bmp_header(b).ok_or("not a bitmap")?;
            (bmp.as_slice(), false)
        }
    };
    let (w, h, px) = decode(raw).map_err(|e| e.to_string())?;
    let hash = image_hash(w, h, &px);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = (1..1000)
        .map(|n| {
            if n == 1 {
                format!("{stem}.png")
            } else {
                format!("{stem} ({n}).png")
            }
        })
        .find(|n| !dir.join(n).exists())
        .filter(|n| is_image_name(n))
        .ok_or("no free name")?;
    // Primero al lado: una a medias no lleva nombre de imagen.
    let part = dir.join("new.part");
    let saved = if png {
        std::fs::write(&part, raw).map_err(|e| e.to_string())
    } else {
        unsafe { encode(&part, w, h, &px) }.map_err(|e| e.to_string())
    };
    saved.and_then(|()| std::fs::rename(&part, dir.join(&name)).map_err(|e| e.to_string()))?;
    Ok((w, h, hash, name))
}

/// Copia `from` en la carpeta `to` y dice dónde quedó. El Recortes de Windows
/// ya guarda ahí los suyos: si está, no se repite.
fn keep_in(to: &Path, from: &Path) -> Result<PathBuf, String> {
    const RECENT: std::time::Duration = std::time::Duration::from_secs(600);
    const LOOK_AT: usize = 6;
    let png = std::fs::read(from).map_err(|e| e.to_string())?;
    let of = |bytes: &[u8]| decode(bytes).map(|(w, h, px)| image_hash(w, h, &px));
    let hash = of(&png).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let mut recent: Vec<_> = std::fs::read_dir(to)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .filter(|(at, _)| at.elapsed().is_ok_and(|e| e < RECENT))
        .collect();
    recent.sort_by_key(|f| std::cmp::Reverse(f.0));
    let same = |p: &Path| std::fs::read(p).ok().and_then(|b| of(&b).ok()) == Some(hash);
    if let Some((_, there)) = recent.into_iter().take(LOOK_AT).find(|(_, p)| same(p)) {
        return Ok(there);
    }
    let stem = from.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let free = (1..1000)
        .map(|n| {
            to.join(if n == 1 {
                format!("{stem}.png")
            } else {
                format!("{stem} ({n}).png")
            })
        })
        .find(|p| !p.exists())
        .ok_or("no free name")?;
    std::fs::write(&free, png).map_err(|e| e.to_string())?;
    Ok(free)
}

/// Un `.bmp` a partir de un DIB: le falta la cabecera de archivo, con dónde
/// empiezan los píxeles.
fn with_bmp_header(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |i: usize| Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?));
    let head = u32_at(0)?;
    if !(40..=1024).contains(&head) {
        return None;
    }
    let (bits, compression, used) = (dib.get(14).copied()?, u32_at(16)?, u32_at(32)?);
    // Las máscaras van detrás de una cabecera corta; las largas las traen.
    let masks = match (head, compression) {
        (40, 3) => 12,
        (40, 6) => 16,
        _ => 0,
    };
    let colors = match used {
        0 if bits <= 8 => 1u32 << bits,
        n => n.min(256),
    };
    let size = 14 + u32::try_from(dib.len()).ok()?;
    let mut out = Vec::with_capacity(size as usize);
    out.extend(b"BM");
    out.extend(size.to_le_bytes());
    out.extend([0; 4]);
    out.extend((14 + head + masks + colors * 4).to_le_bytes());
    out.extend(dib);
    Some(out)
}

/// Un DIB de 32 bits, de abajo arriba. Sin transparencia (muchos programas la
/// pintarían de negro): sobre blanco.
fn to_dib(w: u32, h: u32, bgra: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(40 + bgra.len());
    for v in [40, w, h, 1 | 32 << 16, 0, bgra.len() as u32, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for row in bgra.chunks_exact(w as usize * 4).rev() {
        for p in row.as_chunks::<4>().0 {
            let over = |c: u8| ((c as u32 * p[3] as u32 + 255 * (255 - p[3] as u32) + 127) / 255) as u8;
            out.extend([over(p[0]), over(p[1]), over(p[2]), 255]);
        }
    }
    out
}

unsafe fn first_frame(factory: &IWICImagingFactory, bytes: &[u8]) -> WinResult<(IWICBitmapSource, u32, u32)> {
    let stream = factory.CreateStream()?;
    stream.InitializeFromMemory(bytes)?;
    let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
    let source: IWICBitmapSource = decoder.GetFrame(0)?.cast()?;
    let (w, h) = source_size(&source)?;
    if w.max(h) > MAX_SIDE || w as u64 * h as u64 > MAX_PIXELS {
        return Err(E_INVALIDARG.into());
    }
    Ok((source, w, h))
}

/// Los píxeles en BGRA sin premultiplicar: ida y vuelta a PNG salen iguales, y
/// su huella también.
fn decode(bytes: &[u8]) -> WinResult<(u32, u32, Vec<u8>)> {
    unsafe {
        let factory = wic_factory()?;
        let (source, w, h) = first_frame(&factory, bytes)?;
        let conv = factory.CreateFormatConverter()?;
        conv.Initialize(
            &source,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut px = vec![0u8; w as usize * h as usize * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        // Muchos dejan a cero un alfa que no usan.
        if px.iter().skip(3).step_by(4).all(|a| *a == 0) {
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        Ok((w, h, px))
    }
}

pub(crate) unsafe fn encode(path: &Path, w: u32, h: u32, bgra: &[u8]) -> WinResult<()> {
    let factory = wic_factory()?;
    let stream = factory.CreateStream()?;
    stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
    let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let mut frame = None;
    encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
    let frame = frame.ok_or_else(windows::core::Error::from_win32)?;
    frame.Initialize(None)?;
    frame.SetSize(w, h)?;
    let mut format = GUID_WICPixelFormat32bppBGRA;
    frame.SetPixelFormat(&mut format)?;
    if format != GUID_WICPixelFormat32bppBGRA {
        return Err(E_INVALIDARG.into());
    }
    frame.WritePixels(h, w * 4, bgra)?;
    frame.Commit()?;
    encoder.Commit()
}

/// La miniatura que cubre un cuadrado de `px`.
fn thumb(bytes: &[u8], px: u32) -> WinResult<Image> {
    unsafe {
        let factory = wic_factory()?;
        let (source, w, h) = first_frame(&factory, bytes)?;
        let (tw, th) = crate::services::shelf_worker::cover(w, h, px);
        Ok(ImageData::new(tw, th, to_pbgra(&factory, &source, (w, h), (tw, th))?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("brimsy-clips-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// 3×2 con colores distintos y opaca.
    fn sample() -> Vec<u8> {
        (0..6u8).flat_map(|i| [i * 40, 255 - i * 30, i * 7, 255]).collect()
    }

    #[test]
    fn a_screenshot_is_stored_and_copied_again_as_the_same_image() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let d = dir("same");
        let px = sample();
        let (w, h, hash, name) = store(&d, ImageBytes::Dib(to_dib(3, 2, &px)), "Image").unwrap();
        assert_eq!((w, h, name.as_str()), (3, 2, "Image.png"));
        let png = std::fs::read(d.join(&name)).unwrap();
        assert_eq!(decode(&png).unwrap(), (3, 2, px));
        // Al volver a copiarla vuelve por aquí, como PNG: misma huella.
        let (.., again, second) = store(&d, ImageBytes::Png(png), "Image").unwrap();
        assert_eq!(again, hash);
        assert_eq!(second, "Image (2).png", "no pisa a la que hay");
        assert!(!d.join("new.part").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_snip_that_windows_already_saved_is_not_saved_twice() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let (d, to) = (dir("keep"), dir("keep-to"));
        let (.., name) = store(&d, ImageBytes::Dib(to_dib(3, 2, &sample())), "Image").unwrap();
        let first = keep_in(&to, &d.join(&name)).unwrap();
        assert_eq!(first, to.join("Image.png"));
        std::fs::rename(&first, to.join("Screenshot 1.png")).unwrap();
        assert_eq!(keep_in(&to, &d.join(&name)).unwrap(), to.join("Screenshot 1.png"));
        // Otra imagen con el mismo nombre no la pisa.
        let other: Vec<u8> = sample().iter().map(|b| b / 2 | 128).collect();
        std::fs::write(to.join("Image.png"), b"x").unwrap();
        let (.., second) = store(&d, ImageBytes::Dib(to_dib(3, 2, &other)), "Image").unwrap();
        std::fs::rename(d.join(second), d.join("b.png")).unwrap();
        std::fs::rename(d.join("b.png"), d.join("Image.png")).unwrap();
        assert_eq!(keep_in(&to, &d.join("Image.png")).unwrap(), to.join("Image (2).png"));
        std::fs::remove_dir_all(d).unwrap();
        std::fs::remove_dir_all(to).unwrap();
    }

    #[test]
    fn transparency_goes_over_white_in_the_bitmap() {
        let dib = to_dib(1, 2, &[10, 20, 30, 0, 10, 20, 30, 255]);
        assert_eq!(&dib[40..], [10, 20, 30, 255, 255, 255, 255, 255], "de abajo arriba");
    }

    #[test]
    fn bitmaps_with_masks_and_palettes_say_where_their_pixels_start() {
        let head = |size: u32, bits: u8, comp: u32, used: u32| {
            let mut b = vec![0u8; size as usize];
            b[..4].copy_from_slice(&size.to_le_bytes());
            b[14] = bits;
            b[16..20].copy_from_slice(&comp.to_le_bytes());
            b[32..36].copy_from_slice(&used.to_le_bytes());
            let f = with_bmp_header(&b).unwrap();
            u32::from_le_bytes(f[10..14].try_into().unwrap())
        };
        assert_eq!(head(40, 32, 0, 0), 54);
        assert_eq!(head(40, 32, 3, 0), 66);
        assert_eq!(head(124, 32, 3, 0), 138);
        assert_eq!(head(40, 8, 0, 0), 54 + 1024);
        assert_eq!(head(40, 4, 0, 2), 54 + 8);
        assert!(with_bmp_header(&[0; 60]).is_none());
        assert!(with_bmp_header(&[40, 0, 0]).is_none());
    }

    #[test]
    fn rubbish_is_not_stored() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let d = dir("bad");
        assert!(store(&d, ImageBytes::Png(b"not a picture".to_vec()), "Image").is_err());
        assert!(!d.exists());
    }

    /// Con el portapapeles de verdad, pero en una estación de ventanas propia:
    /// el del usuario no se toca. Cambia todo el proceso, así que va solo:
    /// `cargo test -p brimsy its_own_clipboard -- --ignored`.
    #[test]
    #[ignore = "changes the window station of the whole process"]
    fn it_goes_round_through_its_own_clipboard() {
        use windows::core::{w, PCWSTR};
        use windows::Win32::Foundation::{HANDLE, HWND};
        use windows::Win32::System::DataExchange::GetClipboardData;
        use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_EX_STYLE, WINDOW_STYLE};
        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowStationW(name: PCWSTR, flags: u32, access: u32, sa: *const u8) -> HANDLE;
            fn SetProcessWindowStation(h: HANDLE) -> i32;
            fn CreateDesktopW(name: PCWSTR, dev: PCWSTR, mode: *const u8, flags: u32, access: u32, sa: *const u8) -> HANDLE;
            fn SetThreadDesktop(h: HANDLE) -> i32;
        }
        let hwnd: HWND = unsafe {
            let ws = CreateWindowStationW(PCWSTR::null(), 0, 0x37F, std::ptr::null());
            assert!(!ws.is_invalid() && SetProcessWindowStation(ws) != 0);
            let desk = CreateDesktopW(w!("clips"), PCWSTR::null(), std::ptr::null(), 0, 0x1FF, std::ptr::null());
            assert!(!desk.is_invalid() && SetThreadDesktop(desk) != 0);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let d = dir("round");
        assert!(clipboard::read_image().is_none(), "vacío");
        let (w, h, hash, name) = store(&d, ImageBytes::Dib(to_dib(3, 2, &sample())), "Image").unwrap();
        let png = std::fs::read(d.join(&name)).unwrap();
        assert!(clipboard::set_image(hwnd, &png, &to_dib(w, h, &sample())));
        assert_eq!(clipboard::read_for_history(hwnd), clipboard::HistoryRead::Image);
        let back = clipboard::read_image().expect("la imagen copiada");
        assert!(matches!(back, ImageBytes::Png(_)));
        assert_eq!(store(&d, back, "Image").unwrap().2, hash);
        // Un texto manda sobre la imagen; los archivos no son ninguna de las dos.
        clipboard::set_text(hwnd, "text");
        assert!(clipboard::read_image().is_none());
        assert!(clipboard::set_files(hwnd, &[d.join("a.png"), d.join("b.png")]));
        assert_eq!(clipboard::read_for_history(hwnd), clipboard::HistoryRead::Nothing);
        unsafe {
            use windows::Win32::System::DataExchange::{CloseClipboard, OpenClipboard};
            OpenClipboard(hwnd).unwrap();
            let files = HDROP(GetClipboardData(15).unwrap().0);
            assert_eq!(DragQueryFileW(files, u32::MAX, None), 2);
            CloseClipboard().unwrap();
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_thumb_covers_the_square() {
        let _com = ComInit::new(COINIT_MULTITHREADED);
        let d = dir("thumb");
        let px: Vec<u8> = [9, 9, 9, 255].repeat(200 * 100);
        let (.., name) = store(&d, ImageBytes::Dib(to_dib(200, 100, &px)), "Image").unwrap();
        let t = thumb(&std::fs::read(d.join(name)).unwrap(), 50).unwrap();
        assert_eq!((t.width, t.height), (100, 50));
        std::fs::remove_dir_all(d).unwrap();
    }
}
