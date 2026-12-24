//! Los atajos de teclado que valen desde cualquier programa
//! (`notchi_core::shortcuts`): se le piden a Windows con `RegisterHotKey`, sin
//! ningún gancho ni nada que mire las teclas. Cada pulsación llega a la
//! ventana auxiliar como `WM_HOTKEY`, con el puesto de su acción.

use notchi_core::shortcuts::{Action, Chord, Shortcuts, ALT, CTRL, SHIFT, WIN};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, MapVirtualKeyExW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC,
    MOD_NOREPEAT, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

pub struct Hotkeys {
    hwnd: HWND,
    /// Los que Windows nos dio.
    on: Vec<Action>,
    /// Los que ya tenía otro programa.
    taken: Vec<Action>,
    want: Shortcuts,
    paused: bool,
}

impl Hotkeys {
    /// `hwnd` es la ventana que recibirá `WM_HOTKEY`, de este mismo hilo.
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            on: Vec::new(),
            taken: Vec::new(),
            want: Shortcuts::default(),
            paused: false,
        }
    }

    /// Los atajos de los ajustes. `paused`, mientras se elige uno: si no, al
    /// pulsar unas teclas ya puestas harían lo suyo en vez de elegirse.
    pub fn set(&mut self, want: &Shortcuts, paused: bool) {
        if *want == self.want && paused == self.paused {
            return;
        }
        (self.want, self.paused) = (want.clone(), paused);
        self.release();
        if paused {
            return;
        }
        self.taken.clear();
        for (a, c) in want.iter() {
            let mods = HOT_KEY_MODIFIERS(c.mods as u32) | MOD_NOREPEAT;
            // SAFETY: `hwnd` es de este hilo y vive más que la app.
            match unsafe { RegisterHotKey(self.hwnd, a.index() as i32, mods, c.vk as u32) } {
                Ok(()) => self.on.push(a),
                Err(e) => {
                    pwarn!("hotkeys: {a:?} not available ({e})");
                    self.taken.push(a);
                }
            }
        }
        pinfo!("hotkeys: {} on, {} taken", self.on.len(), self.taken.len());
    }

    pub fn taken(&self) -> &[Action] {
        &self.taken
    }

    fn release(&mut self) {
        for a in self.on.drain(..) {
            // SAFETY: lo registró `set` en esta ventana.
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, a.index() as i32);
            }
        }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.release();
    }
}

/// Los modificadores pulsados ahora.
pub fn held() -> u8 {
    // SAFETY: solo lee el estado del teclado de este hilo.
    let down = |k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    let mut mods = 0;
    for (m, on) in [
        (CTRL, down(VK_CONTROL)),
        (ALT, down(VK_MENU)),
        (SHIFT, down(VK_SHIFT)),
        (WIN, down(VK_LWIN) || down(VK_RWIN)),
    ] {
        if on {
            mods |= m;
        }
    }
    mods
}

/// El signo que escriben esas teclas en el teclado de ahora: AltGr es Ctrl+Alt,
/// y con un atajo ahí ya no se podría escribir (el € de muchos teclados).
pub fn types(c: Chord) -> Option<char> {
    if c.mods & (CTRL | ALT | WIN) != CTRL | ALT {
        return None;
    }
    let mut keys = [0u8; 256];
    keys[VK_CONTROL.0 as usize] = 0x80;
    keys[VK_MENU.0 as usize] = 0x80;
    if c.mods & SHIFT != 0 {
        keys[VK_SHIFT.0 as usize] = 0x80;
    }
    let mut out = [0u16; 8];
    /// Que no toque las teclas muertas pendientes del teclado.
    const KEEP_STATE: u32 = 1 << 2;
    // SAFETY: los dos búferes viven durante la llamada.
    let n = unsafe {
        let layout = GetKeyboardLayout(0);
        let scan = MapVirtualKeyExW(c.vk as u32, MAPVK_VK_TO_VSC, layout);
        ToUnicodeEx(c.vk as u32, scan, &keys, &mut out, KEEP_STATE, layout)
    };
    // Negativo, una tecla muerta: también escribe.
    let n = (n.unsigned_abs() as usize).min(out.len());
    char::decode_utf16(out[..n].iter().copied())
        .flatten()
        .find(|c| !c.is_control() && !c.is_whitespace())
}
