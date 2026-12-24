//! Bloquear, suspender, reiniciar y apagar, desde el menú de Inicio. Como los
//! botones de Windows: un programa con algo sin guardar puede impedirlo.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use windows::core::{w, Error, Result};
use windows::Win32::Foundation::{CloseHandle, BOOLEAN, HANDLE, LPARAM, LUID, WPARAM};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
    TOKEN_QUERY,
};
use windows::Win32::System::Power::{GetPwrCapabilities, SetSuspendState, SYSTEM_POWER_CAPABILITIES};
use windows::Win32::System::Shutdown::{ExitWindowsEx, LockWorkStation, EWX_REBOOT, EWX_SHUTDOWN, EXIT_WINDOWS_FLAGS, SHUTDOWN_REASON};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SendMessageW, SC_MONITORPOWER, WM_SYSCOMMAND, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Lock,
    Sleep,
    Restart,
    ShutDown,
}

impl Act {
    /// Lo que cierra los programas se pide dos veces.
    pub fn asks_twice(self) -> bool {
        matches!(self, Act::Restart | Act::ShutDown)
    }
}

pub fn act(what: Act) {
    crate::pinfo!("start menu: {what:?}");
    let run = move || {
        if let Err(e) = perform(what) {
            crate::pwarn!("start menu: {what:?} was refused ({:#010x})", e.code().0);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("start-menu".into()).spawn(run) {
        crate::pwarn!("start menu: no thread: {e}");
    }
}

fn perform(what: Act) -> Result<()> {
    // Previsto, sin más motivo.
    let planned = SHUTDOWN_REASON(0x8000_0000);
    // El arranque rápido, donde esté puesto: lo que hace el botón de Windows.
    const HYBRID: u32 = 0x0040_0000;
    unsafe {
        match what {
            Act::Lock => LockWorkStation(),
            Act::Sleep if modern_standby() => standby(),
            Act::Sleep => {
                allow_shutdown()?;
                match SetSuspendState(BOOLEAN(0), BOOLEAN(0), BOOLEAN(0)).as_bool() {
                    true => Ok(()),
                    false => Err(Error::from_win32()),
                }
            }
            Act::Restart => {
                allow_shutdown()?;
                ExitWindowsEx(EWX_REBOOT, planned)
            }
            Act::ShutDown => {
                allow_shutdown()?;
                ExitWindowsEx(EXIT_WINDOWS_FLAGS(EWX_SHUTDOWN.0 | HYBRID), planned)
            }
        }
    }
}

/// Un PC sin los estados de suspensión de siempre: `SetSuspendState` no vale.
fn modern_standby() -> bool {
    let mut c = SYSTEM_POWER_CAPABILITIES::default();
    let known = unsafe { GetPwrCapabilities(&mut c) }.as_bool();
    known && c.AoAc.as_bool() && ![c.SystemS1, c.SystemS2, c.SystemS3].iter().any(|s| s.as_bool())
}

/// En esos, apagar la pantalla es lo que suspende. Se pide a una ventana
/// propia: una ajena podría estar colgada.
unsafe fn standby() -> Result<()> {
    // El propio clic volvería a encenderla.
    std::thread::sleep(std::time::Duration::from_millis(300));
    let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let hwnd = CreateWindowExW(style, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None)?;
    const OFF: isize = 2;
    SendMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(OFF));
    DestroyWindow(hwnd)
}

/// El usuario ya tiene este permiso, pero apagado.
unsafe fn allow_shutdown() -> Result<()> {
    let mut token = HANDLE::default();
    OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
    let mut luid = LUID::default();
    let done = LookupPrivilegeValueW(None, w!("SeShutdownPrivilege"), &mut luid).and_then(|_| {
        let p = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        AdjustTokenPrivileges(token, false, Some(&p), 0, None, None)
    });
    let _ = CloseHandle(token);
    done
}
