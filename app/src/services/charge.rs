//! El límite de carga de un portátil Acer: su "modo de salud" para la carga en
//! el 80 %. Lo ofrece el firmware por WMI (`root\WMI:BatteryControl`) y Windows
//! solo deja tocarlo a un administrador. Por eso, al pulsar el interruptor,
//! Brimsy se lanza a sí mismo con permiso (`--charge-limit on|off`), hace ese
//! único cambio y sale; quien da el permiso es el usuario, en la ventana de
//! Windows. El Brimsy de siempre sigue sin permisos.
//!
//! Portado de Rusty Files (MIT, de gelenmedya).

use notchi_core::panels::care_center_with;
use windows::core::{w, BSTR, HSTRING, PCWSTR, VARIANT};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, E_FAIL, E_NOTIMPL, HWND, WAIT_OBJECT_0};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::System::Variant::{InitVariantFromBuffer, VariantToBuffer};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_FLAG_RETURN_WBEM_COMPLETE,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::events::{AppEvent, EventSink, SendHwnd};

const FLAG: &str = "--charge-limit";
/// Lo que se espera a que el firmware conteste, ya con el permiso dado.
const WAIT_MS: u32 = 30_000;

/// `--charge-limit on|off`, antes que nada en `main`: el que tiene permiso.
/// Sale con 0 si el firmware lo hizo.
pub fn run(args: &[String]) -> Option<i32> {
    let on = match args {
        [flag, v] if flag == FLAG && v == "on" => true,
        [flag, v] if flag == FLAG && v == "off" => false,
        [flag, ..] if flag == FLAG => return Some(2),
        _ => return None,
    };
    Some(if set(on).is_ok() { 0 } else { 1 })
}

/// Pide el cambio: sale la ventana de permiso de Windows y, al terminar, la
/// app recibe si se pudo. Decir que no en esa ventana no es un fallo.
pub fn ask(on: bool, owner: HWND, sink: EventSink) {
    let owner = SendHwnd::new(owner);
    let send = sink.clone();
    let work = move || {
        let ok = match elevated(on, owner.hwnd()) {
            Ok(code) => code == 0,
            Err(e) => e.code() == ERROR_CANCELLED.to_hresult(),
        };
        crate::pinfo!(
            "charge limit: {} ({})",
            if on { "on" } else { "off" },
            if ok { "answered" } else { "failed" }
        );
        send.send(AppEvent::ChargeLimit { ok });
    };
    if std::thread::Builder::new().name("charge-limit".into()).spawn(work).is_err() {
        sink.send(AppEvent::ChargeLimit { ok: false });
    }
}

fn elevated(on: bool, owner: HWND) -> windows::core::Result<u32> {
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(E_FAIL))?;
    let exe = HSTRING::from(exe.as_path());
    let args = HSTRING::from(format!("{FLAG} {}", if on { "on" } else { "off" }));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            hwnd: owner,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut info)?;
        let mut code = 1u32;
        let ended = WaitForSingleObject(info.hProcess, WAIT_MS) == WAIT_OBJECT_0;
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read?;
        if ended {
            Ok(code)
        } else {
            Err(E_FAIL.into())
        }
    }
}

// ------------------------------------------------------- con permiso

/// El firmware cuenta sus baterías desde 1; un portátil tiene la una.
const BATTERY: u8 = 1;
/// El modo de salud en la lista de funciones. El 2 es la calibración, que no
/// se manda nunca.
const HEALTH: u8 = 1;

struct Firmware {
    services: IWbemServices,
    class: IWbemClassObject,
    path: BSTR,
}

fn open() -> windows::core::Result<Firmware> {
    const AUTHN_WINNT: u32 = 10;
    const AUTHZ_NONE: u32 = 0;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let no = BSTR::new();
        let services = locator.ConnectServer(&BSTR::from(r"ROOT\WMI"), &no, &no, &no, 0, &no, None)?;
        CoSetProxyBlanket(
            &services,
            AUTHN_WINNT,
            AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        let mut class = None;
        services.GetObject(
            &BSTR::from("BatteryControl"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            Some(&mut class),
            None,
        )?;
        let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
        let rows = services.ExecQuery(&BSTR::from("WQL"), &BSTR::from("SELECT * FROM BatteryControl"), flags, None)?;
        let (mut one, mut got) = ([None], 0u32);
        let _ = rows.Next(10_000, &mut one, &mut got);
        let (Some(class), Some(it)) = (class, one[0].take()) else {
            return Err(E_NOTIMPL.into());
        };
        let mut path = VARIANT::default();
        it.Get(w!("__PATH"), 0, &mut path, None, None)?;
        let path = BSTR::try_from(&path)?;
        Ok(Firmware { services, class, path })
    }
}

/// Los bytes reservados de cada llamada, a cero.
fn zeros(n: usize) -> windows::core::Result<VARIANT> {
    unsafe { InitVariantFromBuffer([0u8; 8][..n].as_ptr().cast(), n as u32) }
}

/// Un número de la respuesta o, si es una lista de bytes, el primero.
fn number(out: &IWbemClassObject, name: PCWSTR) -> Option<u32> {
    let mut v = VARIANT::default();
    unsafe { out.Get(name, 0, &mut v, None, None) }.ok()?;
    if let Ok(n) = u32::try_from(&v) {
        return Some(n);
    }
    let mut b = 0u8;
    unsafe { VariantToBuffer(&v, (&mut b as *mut u8).cast(), 1) }.ok()?;
    Some(b.into())
}

fn call(fw: &Firmware, method: PCWSTR, args: &[(PCWSTR, VARIANT)]) -> windows::core::Result<IWbemClassObject> {
    unsafe {
        let mut shape = None;
        fw.class.GetMethod(method, 0, &mut shape, std::ptr::null_mut())?;
        let input = shape.ok_or(E_FAIL)?.SpawnInstance(0)?;
        for (name, v) in args {
            input.Put(*name, 0, v, 0)?;
        }
        let mut out = None;
        let name = BSTR::from_wide(method.as_wide())?;
        fw.services
            .ExecMethod(&fw.path, &name, WBEM_FLAG_RETURN_WBEM_COMPLETE, None, &input, Some(&mut out), None)?;
        out.ok_or(E_FAIL.into())
    }
}

/// `None`: este firmware no sabe hacerlo.
fn status(fw: &Firmware) -> windows::core::Result<Option<bool>> {
    let out = call(
        fw,
        w!("GetBatteryHealthControlStatus"),
        &[
            (w!("uBatteryNo"), VARIANT::from(BATTERY)),
            (w!("uFunctionQuery"), VARIANT::from(1u8)),
            (w!("uReserved"), zeros(2)?),
        ],
    )?;
    let functions = number(&out, w!("uFunctionList")).ok_or(E_FAIL)?;
    let on = number(&out, w!("uFunctionStatus")).unwrap_or(0) != 0;
    Ok((functions & u32::from(HEALTH) != 0).then_some(on))
}

fn set(on: bool) -> windows::core::Result<()> {
    let fw = open()?;
    // Al que no lo tiene no se le escribe nada.
    if status(&fw)?.is_none() {
        return Err(E_NOTIMPL.into());
    }
    let out = call(
        &fw,
        w!("SetBatteryHealthControl"),
        &[
            (w!("uBatteryNo"), VARIANT::from(BATTERY)),
            (w!("uFunctionMask"), VARIANT::from(HEALTH)),
            (w!("uFunctionStatus"), VARIANT::from(u8::from(on))),
            (w!("uReservedIn"), zeros(5)?),
        ],
    )?;
    if number(&out, w!("uReturn")).is_some_and(|r| r != 0) || status(&fw)? != Some(on) {
        return Err(E_FAIL.into());
    }
    tell_care_center(on);
    Ok(())
}

/// El servicio de Acer vuelve a poner lo que tenga apuntado tras actualizar
/// Windows: se deja igual, y de ahí lo lee también el dibujo de la batería.
fn tell_care_center(on: bool) {
    let Some(path) = super::power::care_center() else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    if let Some(new) = care_center_with(&text, on) {
        let _ = std::fs::write(&path, new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_two_orders_are_taken() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(run(&args(&[])), None);
        assert_eq!(run(&args(&["--quit"])), None);
        assert_eq!(run(&args(&["--quit", FLAG, "on"])), None);
        for bad in [&[FLAG][..], &[FLAG, "1"], &[FLAG, "on", "off"], &[FLAG, "ON"]] {
            assert_eq!(run(&args(bad)), Some(2), "{bad:?}");
        }
    }

    #[test]
    fn a_list_of_bytes_is_made_and_read() {
        let v = zeros(5).unwrap();
        let mut b = [7u8; 5];
        unsafe { VariantToBuffer(&v, b.as_mut_ptr().cast(), 5) }.unwrap();
        assert_eq!(b, [0; 5]);
    }
}
