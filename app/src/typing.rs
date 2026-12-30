//! Lo que Windows cuenta al escribir, igual para el notch y para la ventana de
//! ajustes: las letras de `WM_CHAR` y el sitio de la ventana del IME.

use notchi_core::geom::Rect;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::Ime::{ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow, CFS_POINT, COMPOSITIONFORM};

/// La letra que trae un `WM_CHAR`. Un emoji llega en dos mensajes: la primera
/// mitad espera en `high`. Los caracteres de control no se escriben.
pub fn typed(high: &mut Option<u16>, unit: u32) -> Option<char> {
    let c = if (0xD800..0xDC00).contains(&unit) {
        *high = Some(unit as u16);
        None
    } else if (0xDC00..0xE000).contains(&unit) {
        high.take()
            .and_then(|h| char::decode_utf16([h, unit as u16]).next().and_then(|r| r.ok()))
    } else {
        *high = None;
        char::from_u32(unit)
    };
    c.filter(|c| !c.is_control())
}

/// Pone la ventana de composición del IME de `hwnd` junto al cursor (D56);
/// `top` son los píxeles que hay encima del contenido. El resto lo hace
/// `DefWindowProc`, que manda el resultado como `WM_CHAR`.
pub fn place_ime(hwnd: HWND, caret: Rect, scale: f32, top: i32) {
    let (x, y) = ime_point(caret, scale);
    unsafe {
        let himc = ImmGetContext(hwnd);
        if !himc.is_invalid() {
            let form = COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: POINT { x, y: y + top },
                ..Default::default()
            };
            let _ = ImmSetCompositionWindow(himc, &form);
            let _ = ImmReleaseContext(hwnd, himc);
        }
    }
}

/// Dónde va, en píxeles de la ventana: el cursor de texto está en dp.
fn ime_point(caret: Rect, scale: f32) -> (i32, i32) {
    ((caret.x * scale).round() as i32, (caret.y * scale).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ime_point_is_in_window_pixels() {
        assert_eq!(ime_point(Rect::new(100.4, 20.0, 1.5, 16.0), 1.25), (126, 25));
    }

    #[test]
    fn an_emoji_arrives_in_two_halves() {
        let mut high = None;
        let mut write = |units: &[u16]| units.iter().filter_map(|u| typed(&mut high, *u as u32)).collect::<String>();
        let text: Vec<u16> = "a😀é".encode_utf16().collect();
        assert_eq!(write(&text), "a😀é");
        assert_eq!(write(&[0x08, 0x0D, 0x1B]), "", "los de control no");
        // Media letra suelta no estropea la siguiente.
        assert_eq!(write(&[0xD83D, 'b' as u16, 0xDE00]), "b");
    }
}
