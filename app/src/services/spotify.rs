//! Lo que Spotify cuenta de sí mismo por su puerto de depuración (CDP, 9222).
//!
//! El corazón de "Me gusta" no sale en la sesión multimedia de Windows: hay
//! que preguntárselo a la página del reproductor. Brimsy abre el puerto de
//! depuración de Spotify, lee el estado del botón del corazón y, cuando se
//! pulsa el corazón, le manda el mismo atajo que usaría la página
//! (Alt+Mayús+B). Todo en un hilo aparte: el hilo de la ventana no espera a
//! la red ni al puerto.

use crate::events::{AppEvent, EventSink};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// El puerto que abre Spotify con `--remote-debugging-port=9222`.
pub const PORT: u16 = 9222;
/// Cada cuánto se pregunta por el estado mientras Spotify contesta.
const POLL: Duration = Duration::from_secs(2);

/// Lo que se sabe de lo que suena, por Spotify.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Si el corazón de la canción actual está lleno. `None` si no se sabe.
    pub liked: Option<bool>,
    /// El título de la página ("Canción • Artista"): dice cuándo cambió.
    pub title: String,
}

/// El hilo que pregunta a Spotify mientras está vivo.
pub struct SpotifyService {
    stop: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}

impl SpotifyService {
    pub fn start(sink: EventSink) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let join = thread::Builder::new()
            .name("notch-spotify".into())
            .spawn(move || {
                crate::services::background_thread();
                let mut last: Option<State> = None;
                while !flag.load(Ordering::Relaxed) {
                    if let Some(st) = poll() {
                        if last.as_ref() != Some(&st) {
                            sink.send(AppEvent::Spotify(st.clone()));
                            last = Some(st);
                        }
                    }
                    // Se duerme a trocitos para atender la orden de parar.
                    let until = Instant::now() + POLL;
                    while Instant::now() < until && !flag.load(Ordering::Relaxed) {
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .ok();
        Self { stop, join }
    }
}

impl Drop for SpotifyService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Pide el corazón y le da al like, en otro hilo; al final avisa a la app.
pub fn toggle_like(sink: EventSink) {
    let _ = thread::Builder::new().name("notch-spotify-like".into()).spawn(move || {
        // El estado de partida puede tardar en llegar: se prueba unas veces.
        let mut was: Option<bool> = None;
        for _ in 0..6 {
            if let Some(s) = poll() {
                if s.liked.is_some() {
                    was = s.liked;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(150));
        }
        let expected = was.map(|l| !l);
        wake();
        press_like();
        // La página tarda un poco en reflejarlo; se espera a que cambie, pero
        // sin pasar de unos segundos. Si no se ve cambiar, vale lo esperado.
        let mut final_liked = expected;
        let mut changed = false;
        let until = Instant::now() + Duration::from_secs(6);
        thread::sleep(Duration::from_millis(350));
        while Instant::now() < until {
            if let Some(now) = poll() {
                if let Some(l) = now.liked {
                    match was {
                        Some(w) if l != w => {
                            final_liked = Some(l);
                            changed = true;
                            break;
                        }
                        Some(_) => {}
                        None => {
                            final_liked = Some(l);
                            changed = true;
                            break;
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(250));
        }
        if !changed {
            final_liked = expected.or(final_liked);
        }
        let mut st = poll().unwrap_or_default();
        st.liked = final_liked;
        crate::pinfo!("spotify: like -> {:?}", final_liked);
        sink.send(AppEvent::Spotify(st));
    });
}
/// La página del reproductor de Spotify está viva y dice su estado.
fn poll() -> Option<State> {
    let value = eval(STATE_JS, 1500)?;
    let v: Value = serde_json::from_str(&value).ok()?;
    Some(state_of(&v))
}

/// Lo que dice la página: `checked` si el botón lo trae; si no, el color del
/// corazón (verde lleno, gris vacío).
fn state_of(v: &Value) -> State {
    if !v.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return State {
            liked: None,
            title: v.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
        };
    }
    let liked = match v.get("checked").and_then(Value::as_str) {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => match v.get("fill").and_then(Value::as_str) {
            Some(f) if f.contains("30, 215, 96") => Some(true),
            Some(f) if f.contains("179, 179, 179") => Some(false),
            _ => None,
        },
    };
    State {
        liked,
        title: v.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
    }
}

const STATE_JS: &str = r#"(function(){
var bar=document.querySelector('[data-testid="now-playing-bar"]');
var o={ok:false,title:document.title};
if(bar){var b=bar.querySelector('[aria-checked]:not([data-testid])');
if(b){o.ok=true;o.checked=b.getAttribute('aria-checked');
var p=b.querySelector('svg path');o.fill=(p?getComputedStyle(p).fill:null);}}
return JSON.stringify(o);})()"#;

fn wake() {
    let _ = command("Page.setWebLifecycleState", json!({"state": "active"}), 1500);
    let _ = command("Emulation.setFocusEmulationEnabled", json!({"enabled": true}), 1500);
}

/// Alt+Mayús+B dentro de la página: el atajo de "Me gusta" de Spotify.
fn press_like() {
    let key = |kind: &str, text: bool| {
        let mut p = json!({
            "type": kind,
            "modifiers": 9,
            "key": "b",
            "code": "KeyB",
            "windowsVirtualKeyCode": 66,
            "nativeVirtualKeyCode": 66
        });
        if text {
            p["text"] = json!("b");
        }
        p
    };
    let _ = command("Input.dispatchKeyEvent", key("rawKeyDown", false), 1500);
    thread::sleep(Duration::from_millis(40));
    let _ = command("Input.dispatchKeyEvent", key("char", true), 1500);
    thread::sleep(Duration::from_millis(40));
    let _ = command("Input.dispatchKeyEvent", key("keyUp", false), 1500);
}

// ------------------------------------------------------------ CDP por TCP

fn connect() -> Option<TcpStream> {
    let addr: SocketAddr = format!("127.0.0.1:{PORT}").parse().ok()?;
    let s = TcpStream::connect_timeout(&addr, Duration::from_millis(250)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(2500)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(1000)));
    Some(s)
}

fn eval(js: &str, timeout_ms: u64) -> Option<String> {
    let r = command(
        "Runtime.evaluate",
        json!({"expression": js, "returnByValue": true, "awaitPromise": true}),
        timeout_ms,
    )?;
    r.get("result")?.get("value")?.as_str().map(str::to_string)
}

fn command(method: &str, params: Value, timeout_ms: u64) -> Option<Value> {
    let url = page_ws()?;
    let path = url.strip_prefix("ws://")?.split_once('/')?.1;
    let mut ws = Ws::open(&format!("/{path}"))?;
    let msg = json!({"id": 1, "method": method, "params": params}).to_string();
    ws.send(&msg)?;
    let until = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < until {
        let text = ws.recv()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        if v.get("id").and_then(Value::as_i64) == Some(1) {
            return v.get("result").cloned();
        }
    }
    None
}

/// `webSocketDebuggerUrl` de la página de Spotify (`/json`).
fn page_ws() -> Option<String> {
    let mut s = connect()?;
    s.write_all(b"GET /json HTTP/1.1\r\nHost: 127.0.0.1:9222\r\nConnection: close\r\n\r\n")
        .ok()?;
    // La respuesta trae Content-Length; el servidor no cierra la conexión.
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut b).ok()?;
        head.push(b[0]);
        if head.len() > 8192 {
            return None;
        }
    }
    let head = String::from_utf8_lossy(&head);
    let mut len: Option<usize> = None;
    for line in head.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            len = v.trim().parse().ok();
        }
    }
    let mut body = vec![0u8; len?];
    s.read_exact(&mut body).ok()?;
    let arr: Value = serde_json::from_slice(&body).ok()?;
    arr.as_array()?
        .iter()
        .find(|t| t.get("type").and_then(Value::as_str) == Some("page"))?
        .get("webSocketDebuggerUrl")?
        .as_str()
        .map(str::to_string)
}

/// Un cliente WebSocket mínimo (solo texto, cliente → servidor enmascarado).
struct Ws {
    s: TcpStream,
}

impl Ws {
    fn open(path: &str) -> Option<Self> {
        let mut s = connect()?;
        let key = b64(&[
            0x5a, 0x11, 0x7e, 0x33, 0x9c, 0x42, 0x08, 0xd5, 0x61, 0xaa, 0x2f, 0x74, 0xe9, 0x10, 0x83, 0xc6,
        ]);
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        s.write_all(req.as_bytes()).ok()?;
        let mut got = Vec::new();
        let mut b = [0u8; 1];
        while !got.ends_with(b"\r\n\r\n") {
            s.read_exact(&mut b).ok()?;
            got.push(b[0]);
            if got.len() > 4096 {
                return None;
            }
        }
        if !got.starts_with(b"HTTP/1.1 101") {
            return None;
        }
        Some(Self { s })
    }

    fn send(&mut self, text: &str) -> Option<()> {
        let data = text.as_bytes();
        let mut out = vec![0x81u8];
        let n = data.len();
        if n < 126 {
            out.push(0x80 | n as u8);
        } else if n <= 65535 {
            out.push(0x80 | 126);
            out.extend((n as u16).to_be_bytes());
        } else {
            out.push(0x80 | 127);
            out.extend((n as u64).to_be_bytes());
        }
        let mask = [0x37u8, 0xa1, 0x5c, 0x0e];
        out.extend(mask);
        out.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.s.write_all(&out).ok()
    }

    /// Un mensaje de texto; los `ping` se contestan y los demás se saltan.
    fn recv(&mut self) -> Option<String> {
        loop {
            let mut h = [0u8; 2];
            self.s.read_exact(&mut h).ok()?;
            let opcode = h[0] & 0x0f;
            let mut len = (h[1] & 0x7f) as usize;
            if len == 126 {
                let mut e = [0u8; 2];
                self.s.read_exact(&mut e).ok()?;
                len = u16::from_be_bytes(e) as usize;
            } else if len == 127 {
                let mut e = [0u8; 8];
                self.s.read_exact(&mut e).ok()?;
                len = u64::from_be_bytes(e) as usize;
            }
            let mut data = vec![0u8; len];
            self.s.read_exact(&mut data).ok()?;
            match opcode {
                0x1 => return String::from_utf8(data).ok(),
                0x9 => {
                    // Pong con la misma carga.
                    let mut out = vec![0x8a, 0x80 | (data.len().min(125) as u8)];
                    out.extend([0u8; 4]);
                    out.extend(&data[..data.len().min(125)]);
                    self.s.write_all(&out).ok()?;
                }
                _ => continue,
            }
        }
    }
}

fn b64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 { T[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

// ------------------------------------------------------------ arranque

use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Si Spotify contesta ya en el puerto de depuración.
pub fn alive() -> bool {
    page_ws().is_some()
}

/// Cierra Spotify y lo abre con el puerto de depuración (en otro hilo:
/// matar y arrancar un programa no se hace en el hilo de la ventana).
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
/// accesos directos de Spotify (el de Inicio y el del escritorio).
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_base64_of_the_handshake_is_right() {
        assert_eq!(b64(b""), "");
        assert_eq!(b64(b"f"), "Zg==");
        assert_eq!(b64(b"fo"), "Zm8=");
        assert_eq!(b64(b"foo"), "Zm9v");
        assert_eq!(b64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_page_tells_whether_the_heart_is_full() {
        assert_eq!(state_of(&json!({"ok": true, "checked": "true"})).liked, Some(true));
        assert_eq!(state_of(&json!({"ok": true, "checked": "false"})).liked, Some(false));
        assert_eq!(
            state_of(&json!({"ok": true, "checked": "mixed", "fill": "rgb(30, 215, 96)"})).liked,
            Some(true)
        );
        assert_eq!(state_of(&json!({"ok": true, "fill": "rgb(179, 179, 179)"})).liked, Some(false));
        assert_eq!(state_of(&json!({"ok": true})).liked, None);
        assert_eq!(state_of(&json!({"ok": false, "title": "Inicio"})).liked, None);
        let s = state_of(&json!({"ok": true, "checked": "true", "title": "Canción • Artista"}));
        assert_eq!(s.title, "Canción • Artista");
    }
}
