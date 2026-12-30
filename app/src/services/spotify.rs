//! Arrancar Spotify con su puerto de depuración local y dejarlo escrito en su
//! arranque con Windows y en sus accesos directos.
//!
//! Algunas cosas de Spotify (el corazón de "Me gusta", por ejemplo) no están
//! en la sesión multimedia de Windows y solo se pueden leer por el puerto que
//! abre con `--remote-debugging-port=9222` (solo localhost). Esto pone ese
//! puerto en el arranque de Spotify y en sus accesos, o abre Spotify con él
//! ahora mismo.

use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// El puerto que abre Spotify con `--remote-debugging-port=9222`.
pub const PORT: u16 = 9222;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Si Spotify contesta ya en el puerto de depuración.
pub fn alive() -> bool {
    let Ok(addr) = format!("127.0.0.1:{PORT}").parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
}

/// Cierra Spotify y lo abre con el puerto de depuración (en otro hilo: matar
/// y arrancar un programa no se hace en el hilo de la ventana).
pub fn restart_with_debug() {
    let _ = thread::Builder::new().name("notch-spotify-start".into()).spawn(|| {
        if alive() {
            crate::pinfo!("spotify: already on the debugging port");
            return;
        }
        let Some(exe) = spotify_exe() else {
            crate::pwarn!("spotify: Spotify.exe not found");
            return;
        };
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", "Spotify.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        thread::sleep(Duration::from_millis(1500));
        match std::process::Command::new(&exe)
            .arg(format!("--remote-debugging-port={PORT}"))
            .spawn()
        {
            Ok(_) => crate::pinfo!("spotify: started with the debugging port"),
            Err(e) => crate::pwarn!("spotify: could not be started ({e})"),
        }
    });
}

fn spotify_exe() -> Option<String> {
    let appdata = std::env::var_os("APPDATA")?;
    let exe = std::path::PathBuf::from(appdata).join("Spotify").join("Spotify.exe");
    exe.is_file().then(|| exe.to_string_lossy().to_string())
}

static PATCH_ONCE: AtomicBool = AtomicBool::new(false);

/// Al arrancar: si el ajuste está puesto, se aplica una vez (por si Spotify
/// volvió a escribir su arranque o sus accesos).
pub fn ensure_launch_patch(on: bool) {
    if on && !PATCH_ONCE.swap(true, Ordering::Relaxed) {
        patch_launch(true);
    }
}

/// Pone o quita el puerto de depuración del arranque con Windows y de los
/// accesos directos de Spotify (el de Inicio, el del escritorio y el de la
/// barra de tareas).
pub fn patch_launch(on: bool) {
    let _ = thread::Builder::new().name("notch-spotify-patch".into()).spawn(move || {
        let script = r#"param([string]$Mode = 'on')
$ErrorActionPreference = 'SilentlyContinue'
$sp = Join-Path $env:APPDATA 'Spotify\Spotify.exe'
$flag = '--remote-debugging-port=9222'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$cur = (Get-ItemProperty -Path $run -Name 'Spotify' -ErrorAction SilentlyContinue).Spotify
if (-not $cur) { $cur = '"' + $sp + '" --autostart --minimized' }
if ($Mode -eq 'on') {
  if ($cur -notmatch 'remote-debugging-port') { $cur = ($cur + ' ' + $flag).Trim() }
} else {
  $cur = ($cur -replace '\s*--remote-debugging-port=\d+', '').Trim()
}
if (Test-Path $sp) { Set-ItemProperty -Path $run -Name 'Spotify' -Value $cur }
$ws = New-Object -ComObject WScript.Shell
$links = @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Spotify.lnk", "$env:USERPROFILE\Desktop\Spotify.lnk", "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Spotify.lnk")
foreach ($lnk in $links) {
  if (Test-Path $lnk) {
    $s = $ws.CreateShortcut($lnk)
    $a = [string]$s.Arguments
    if ($Mode -eq 'on') { if ($a -notmatch 'remote-debugging-port') { $a = ($a + ' ' + $flag).Trim() } }
    else { $a = ($a -replace '\s*--remote-debugging-port=\d+', '').Trim() }
    $s.Arguments = $a
    $s.Save()
  }
}
"#;
        let path = std::env::temp_dir().join("brimsy-spotify-launch.ps1");
        if std::fs::write(&path, script).is_err() {
            return;
        }
        let mode = if on { "on" } else { "off" };
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .arg(mode)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::fs::remove_file(&path);
        crate::pinfo!("spotify: launch files patched ({mode})");
    });
}
