//! El "No molestar" de Windows. Lo guarda como el perfil de "horas de silencio"
//! elegido, y se llega a él por la interfaz que usa su propia configuración,
//! que Microsoft no documenta: los avisos callan y se siguen guardando.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};

use super::sound::owned;
use settings::IQuietHoursSettings;

mod settings {
    use windows::core::{interface, HRESULT, PCWSTR, PWSTR};

    /// Solo los dos primeros métodos: a ninguno más se le llama.
    #[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
    pub unsafe trait IQuietHoursSettings: windows::core::IUnknown {
        pub fn get_profile(&self, id: *mut PWSTR) -> HRESULT;
        pub fn set_profile(&self, id: PCWSTR) -> HRESULT;
    }
}

const QUIET_HOURS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OFF: PCWSTR = w!("Microsoft.QuietHoursProfile.Unrestricted");
const ON: PCWSTR = w!("Microsoft.QuietHoursProfile.PriorityOnly");

fn open() -> windows::core::Result<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&QUIET_HOURS, None, CLSCTX_LOCAL_SERVER) }
}

/// Si está puesto; `None` si este Windows no lo dice.
pub fn read() -> Option<bool> {
    let mut id = PWSTR::null();
    unsafe { open().ok()?.get_profile(&mut id) }.ok().ok()?;
    let id = owned(id);
    (!id.is_empty()).then(|| id != unsafe { OFF.to_string() }.unwrap_or_default())
}

pub fn set(on: bool) -> windows::core::Result<()> {
    unsafe { open()?.set_profile(if on { ON } else { OFF }).ok() }
}
