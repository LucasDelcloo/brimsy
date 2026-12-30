//! El texto de una imagen, con el reconocimiento que trae Windows
//! (`Windows.Media.Ocr`): todo en este PC, nada sale de él. Lo llama el
//! trabajador de las imágenes copiadas (`clip_images`). Al log solo va que
//! falló; nunca lo que se leyó.

use crate::services::imaging::{to_pbgra, wic_factory};
use crate::services::media::{wait, OpErr};
use notchi_core::ocr::{join_lines, read_size};
use std::time::Duration;
use windows::core::{Interface, Result as WinResult};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSCRIPTS};
use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource};

/// Lo que se espera a Windows. Lo normal es menos de un segundo; mientras, las
/// demás imágenes esperan en la cola.
const PATIENCE: Duration = Duration::from_secs(15);

/// Lo que dio de sí una imagen.
#[derive(Clone)]
pub enum Got {
    Text(String),
    Nothing,
    /// Windows no tiene reconocimiento para los idiomas del usuario.
    NoEngine,
    Failed,
}

/// Sin el texto: un evento que se escriba entero no lo puede enseñar.
impl std::fmt::Debug for Got {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Got::Text(_) => "Text",
            Got::Nothing => "Nothing",
            Got::NoEngine => "NoEngine",
            Got::Failed => "Failed",
        })
    }
}

/// El de los idiomas del usuario. Si Windows no tiene el suyo, uno que lea las
/// mismas letras: un texto en neerlandés se lee bien con el de inglés.
pub fn engine() -> Option<OcrEngine> {
    // Sin idioma que valga no da un error, sino nada: es lo mismo aquí.
    if let Ok(e) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Some(e);
    }
    if !writes_latin() {
        return None;
    }
    let all: Vec<_> = OcrEngine::AvailableRecognizerLanguages().ok()?.into_iter().collect();
    let tag = |l: &windows::Globalization::Language| l.LanguageTag().map(|t| t.to_string_lossy()).unwrap_or_default();
    let latin = |l: &&windows::Globalization::Language| l.Script().is_ok_and(|s| s == "Latn");
    let other = all.iter().find(|l| tag(l).starts_with("en")).or_else(|| all.iter().find(latin))?;
    OcrEngine::TryCreateFromLanguage(other).ok()
}

/// Si el usuario de Windows escribe con letras latinas.
fn writes_latin() -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_SSCRIPTS, Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..usize::try_from(n).unwrap_or(0)]).contains("Latn")
}

/// Lee una imagen de `w`×`h` en BGRA sin premultiplicar. Tarda lo suyo: nunca
/// en el hilo de UI. El hilo tiene que estar en el apartamento multihilo.
pub fn read(engine: &OcrEngine, w: u32, h: u32, mut bgra: Vec<u8>) -> Got {
    over_white(&mut bgra);
    match recognise(engine, w, h, bgra) {
        Ok(Some(text)) => Got::Text(text),
        Ok(None) => Got::Nothing,
        Err(e) => {
            crate::pwarn!("ocr: reading an image failed ({:#010x})", e.code().0);
            Got::Failed
        }
    }
}

fn recognise(engine: &OcrEngine, w: u32, h: u32, bgra: Vec<u8>) -> WinResult<Option<String>> {
    let (tw, th) = read_size(w, h, OcrEngine::MaxImageDimension()?);
    let px = if (tw, th) == (w, h) {
        bgra
    } else {
        unsafe {
            let factory = wic_factory()?;
            let source: IWICBitmapSource = factory
                .CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, &bgra)?
                .cast()?;
            drop(bgra);
            to_pbgra(&factory, &source, (w, h), (tw, th))?
        }
    };
    let writer = DataWriter::new()?;
    writer.WriteBytes(&px)?;
    drop(px);
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, tw as i32, th as i32)?;
    let mut lines = Vec::new();
    let read = wait(&engine.RecognizeAsync(&bitmap)?, PATIENCE).map_err(|e| match e {
        OpErr::Os(e) => e,
        OpErr::Timeout => E_ABORT.into(),
    })?;
    for line in read.Lines()? {
        lines.push(line.Text()?.to_string_lossy());
    }
    Ok(join_lines(lines))
}

/// La deja opaca, sobre blanco: una letra negra sobre transparente sería negro
/// sobre negro.
fn over_white(bgra: &mut [u8]) {
    for p in bgra.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            }
            p[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparency_goes_over_white() {
        let mut px = [10, 20, 30, 0, 10, 20, 30, 255, 0, 0, 0, 128];
        over_white(&mut px);
        assert_eq!(px, [255, 255, 255, 255, 10, 20, 30, 255, 127, 127, 127, 255]);
    }

    #[test]
    fn the_text_does_not_show_in_a_log() {
        assert_eq!(format!("{:?}", Got::Text("secret".into())), "Text");
    }

    /// Unas líneas negras sobre blanco, dibujadas en memoria: ni pantalla ni
    /// portapapeles.
    fn picture(w: i32, h: i32, size: i32, text: &str) -> Vec<u8> {
        use windows::core::w;
        use windows::Win32::Foundation::{COLORREF, RECT};
        use windows::Win32::Graphics::Gdi::*;
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, bmp);
            let font = CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, w!("Segoe UI"));
            let old_font = SelectObject(dc, font);
            let mut r = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            FillRect(dc, &r, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            SetTextColor(dc, COLORREF(0));
            SetBkMode(dc, TRANSPARENT);
            (r.left, r.top) = (4, 2);
            DrawTextW(dc, &mut text.encode_utf16().collect::<Vec<_>>(), &mut r, DT_LEFT | DT_NOPREFIX);
            let _ = GdiFlush();
            let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            SelectObject(dc, old_font);
            SelectObject(dc, old);
            let _ = (DeleteObject(font), DeleteObject(bmp), DeleteDC(dc));
            px
        }
    }

    /// Con el motor de verdad, y solo con imágenes hechas aquí:
    /// `cargo test -p brimsy the_real_engine -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the text recognition of Windows"]
    fn the_real_engine_reads_a_picture() {
        let _com = crate::services::http::MtaGuard::new();
        let engine = engine().expect("an engine");
        let max = OcrEngine::MaxImageDimension().unwrap();
        println!("largest side: {max}");
        for (w, h, size, text) in [
            (420, 60, 15, "Meeting on Thursday\nBring the blue folder"),
            (150, 22, 12, "Invoice number 4821"),
            (1920, 1080, 24, "Meeting on Thursday\nBring the blue folder"),
            (max as i32 + 400, 200, 60, "Meeting on Thursday\nBring the blue folder"),
        ] {
            let t = std::time::Instant::now();
            let got = read(&engine, w as u32, h as u32, picture(w, h, size, text));
            println!("{w}x{h}: {got:?} in {:?}", t.elapsed());
            let Got::Text(said) = got else { panic!("{w}x{h}: {got:?}") };
            assert_eq!(said, text.replace('\n', "\r\n"), "{w}x{h}");
        }
        // Sin texto, y tan pequeñas que no puede haberlo: no es un fallo.
        for (w, h) in [(300, 100), (12, 12), (1, 1), (900, 1)] {
            let got = read(&engine, w, h, vec![255; (w * h * 4) as usize]);
            assert!(matches!(got, Got::Nothing), "{w}x{h}: {got:?}");
        }
    }
}
