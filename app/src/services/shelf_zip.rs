//! Hace un zip de lo elegido en el Estante, junto a lo primero, en su propio
//! hilo. Comprime el `tar.exe` de Windows; nombres y orden son de
//! `notchi_core::zipping`, que cuenta por qué no se le da ninguno.
//!
//! * Los originales solo se leen.
//! * Se escribe con un nombre provisional, y Windows tiene orden de borrarlo si
//!   se suelta: cerrar Brimsy a medias, o que se caiga, no deja nada. El nombre
//!   de verdad se pone al final y nunca sobre otro archivo.
//! * Si algo no se puede leer no hay zip: uno al que le falta algo engaña.
//! * El log no lleva rutas ni nombres.

use crate::events::{AppEvent, EventSink};
use notchi_core::shelf::path_name;
use notchi_core::zipping::{names_inside, numbered, padding, put_names, tar_header, zip_name, Entry, TAR_END};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use windows::core::HSTRING;
use windows::Win32::Foundation::{BOOLEAN, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_SHARING_VIOLATION, HANDLE};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{
    FileDispositionInfo, MoveFileExW, SetFileInformationByHandle, DELETE, FILE_DISPOSITION_INFO, MOVEFILE_WRITE_THROUGH,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// "a (2).zip", "a (3).zip"… hasta aquí.
const MAX_NUMBER: usize = 999;
/// Un antivirus puede tener abierto un momento lo recién escrito.
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_millis(200);

/// Contesta siempre una vez, también si el hilo se cae: sin respuesta el botón
/// se quedaría esperando.
struct Answer {
    sink: EventSink,
    made: Option<PathBuf>,
}

impl Drop for Answer {
    fn drop(&mut self) {
        let path = self.made.take().map(|p| p.to_string_lossy().into_owned());
        self.sink.send(AppEvent::Zipped(path));
    }
}

/// Hace el zip de `paths`; contesta `AppEvent::Zipped`. `many`: cómo se llama
/// si son varias cosas.
pub fn start(paths: Vec<String>, many: &'static str, sink: EventSink) {
    let answer = Answer { sink, made: None };
    let run = move || {
        // Entera: contesta al soltarse, cuando acaba el hilo.
        let mut answer = answer;
        match make(&paths, many) {
            Ok((path, n)) => {
                crate::pinfo!("shelf: zipped {n}");
                answer.made = Some(path);
            }
            Err(e) => crate::pwarn!("shelf: no zip ({:?}, {:?})", e.kind(), e.raw_os_error()),
        }
    };
    if let Err(e) = std::thread::Builder::new().name("notchi-zip".into()).spawn(run) {
        crate::pwarn!("shelf: no thread for the zip: {e}");
    }
}

/// Dónde quedó el zip, y cuántos archivos y carpetas lleva.
fn make(paths: &[String], many: &str) -> io::Result<(PathBuf, usize)> {
    let missing = || io::Error::from(io::ErrorKind::NotFound);
    let first = paths.first().ok_or_else(missing)?;
    // Una unidad entera no tiene al lado dónde dejarlo.
    let home = Path::new(first).parent().ok_or_else(missing)?;
    let mut chosen = Vec::new();
    for p in paths {
        // Una unidad tampoco tiene un nombre que valga dentro.
        Path::new(p).parent().ok_or_else(missing)?;
        chosen.push((path_name(p), fs::metadata(p)?.is_dir()));
    }
    let (temp, file) = provisional(home)?;
    let done = fill(paths, &chosen, &temp, file).and_then(|n| Ok((settle(&temp, home, &zip_name(&chosen, many))?, n)));
    if done.is_err() {
        // Ya no está si Windows atendió la orden de borrarlo.
        let _ = fs::remove_file(&temp);
    }
    done
}

/// Un archivo nuevo en `home`, que Windows borra si se suelta tal cual.
fn provisional(home: &Path) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    // Empieza así para que "Descargas en el Estante" no lo mire.
    let path = home.join(format!("~brimsy-{}-{n}.tmp", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_READ.0 | GENERIC_WRITE.0 | DELETE.0)
        .open(&path)?;
    // Alguna unidad de red no sabe: entonces solo lo borra `make`.
    let _ = delete_on_close(&file, true);
    Ok((path, file))
}

fn delete_on_close(file: &File, on: bool) -> windows::core::Result<()> {
    let info = FILE_DISPOSITION_INFO {
        DeleteFile: BOOLEAN::from(on),
    };
    // SAFETY: el tirador es de `file`, y `info` vive durante la llamada.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            &info as *const _ as *const _,
            std::mem::size_of_val(&info) as u32,
        )
    }
}

/// Escribe el zip entero en `file` y lo suelta, ya sin la orden de borrarlo.
fn fill(paths: &[String], chosen: &[(String, bool)], temp: &Path, mut file: File) -> io::Result<usize> {
    let mut list = Vec::new();
    for ((path, name), (_, folder)) in paths.iter().zip(names_inside(chosen)).zip(chosen) {
        collect(Path::new(path), name, *folder, temp, &mut list)?;
    }
    let mut tar = Command::new(system_dir()?.join("tar.exe"))
        .args(["-c", "--format", "zip", "-b", "1", "-f", "-", "@-"])
        .env_remove("TAR_READER_OPTIONS")
        .env_remove("TAR_WRITER_OPTIONS")
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::piped())
        .stdout(file.try_clone()?)
        .stderr(Stdio::null())
        .spawn()?;
    let sent = match tar.stdin.take() {
        Some(pipe) => send(&list, BufWriter::with_capacity(1 << 17, pipe)),
        None => Err(io::ErrorKind::BrokenPipe.into()),
    };
    if sent.is_err() {
        let _ = tar.kill();
    }
    let ended = tar.wait()?;
    sent?;
    if !ended.success() {
        return Err(io::Error::other("tar failed"));
    }
    let entries: Vec<Entry> = list.into_iter().map(|(_, e)| e).collect();
    let end = put_names(&mut file, &entries)?;
    file.set_len(end)?;
    file.sync_all()?;
    let _ = delete_on_close(&file, false);
    Ok(entries.len())
}

/// `path` y todo lo que lleva dentro. Un acceso a otra carpeta entra vacío:
/// seguirlo puede no acabar nunca.
fn collect(path: &Path, name: String, folder: bool, temp: &Path, list: &mut Vec<(PathBuf, Entry)>) -> io::Result<()> {
    // Una pila y no llamadas: hay carpetas muy hondas.
    let mut wait = vec![(path.to_path_buf(), name, folder, folder)];
    while let Some((path, name, folder, enter)) = wait.pop() {
        if enter {
            for inside in fs::read_dir(&path)? {
                let inside = inside?;
                let (at, link) = (inside.path(), inside.file_type()?.is_symlink());
                // Por el nombre, que es único: la ruta puede venir escrita de otra forma.
                if temp.file_name() == Some(&inside.file_name()) {
                    continue;
                }
                let is_folder = if link {
                    match fs::metadata(&at) {
                        Ok(m) => m.is_dir(),
                        // Lleva a algo que ya no está: no hay nada que guardar.
                        Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(e),
                    }
                } else {
                    inside.file_type()?.is_dir()
                };
                // Un nombre que no es texto no se puede escribir sin cambiarlo.
                let own = inside.file_name().into_string().map_err(|_| io::ErrorKind::InvalidData)?;
                wait.push((at, format!("{name}/{own}"), is_folder, is_folder && !link));
            }
        }
        list.push((path, Entry { name, folder }));
    }
    Ok(())
}

/// Le pasa a `tar.exe` todo lo de `list`.
fn send(list: &[(PathBuf, Entry)], mut out: impl Write) -> io::Result<()> {
    for (path, entry) in list {
        let secs = |m: &fs::Metadata| {
            let since = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            since.map_or(0, |d| d.as_secs())
        };
        if entry.folder {
            out.write_all(&tar_header(entry, 0, secs(&fs::metadata(path)?)))?;
            continue;
        }
        let file = File::open(path)?;
        let meta = file.metadata()?;
        let size = meta.len();
        out.write_all(&tar_header(entry, size, secs(&meta)))?;
        // Si crece mientras se lee, lo que tenía; si encoge, no vale.
        if io::copy(&mut file.take(size), &mut out)? != size {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        out.write_all(&TAR_END[..padding(size)])?;
    }
    out.write_all(&TAR_END)?;
    out.flush()
}

/// Le da a `temp` el primer nombre libre en `home`, sin pisar ninguno.
fn settle(temp: &Path, home: &Path, name: &str) -> io::Result<PathBuf> {
    let from = HSTRING::from(temp);
    let (mut n, mut tries) = (1, 0);
    loop {
        let to = home.join(numbered(name, false, n));
        // SAFETY: las dos rutas viven durante la llamada.
        let Err(e) = (unsafe { MoveFileExW(&from, &HSTRING::from(to.as_path()), MOVEFILE_WRITE_THROUGH) }) else {
            return Ok(to);
        };
        let is = |w: windows::Win32::Foundation::WIN32_ERROR| e.code() == w.to_hresult();
        if (is(ERROR_ALREADY_EXISTS) || is(ERROR_FILE_EXISTS)) && n < MAX_NUMBER {
            n += 1;
        } else if (is(ERROR_SHARING_VIOLATION) || is(ERROR_ACCESS_DENIED)) && tries < TRIES {
            tries += 1;
            std::thread::sleep(PAUSE);
        } else {
            return Err(e.into());
        }
    }
}

pub fn system_dir() -> io::Result<PathBuf> {
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    match buf.get(..n).filter(|b| !b.is_empty()) {
        Some(dir) => Ok(std::ffi::OsString::from_wide(dir).into()),
        None => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Una carpeta de prueba, que se borra al acabar.
    struct Room(PathBuf);

    impl Room {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("brimsy-zip-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str, data: &[u8]) -> String {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, data).unwrap();
            path.to_string_lossy().into_owned()
        }

        fn path(&self, name: &str) -> String {
            self.0.join(name).to_string_lossy().into_owned()
        }

        fn leftovers(&self) -> usize {
            let all = fs::read_dir(&self.0).unwrap().flatten();
            all.filter(|f| f.file_name().to_string_lossy().starts_with('~')).count()
        }

        /// Lo que saca del zip otro programa: el .NET de Windows.
        fn unzipped(&self, zip: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
            let to = self.0.join("~out");
            let _ = fs::remove_dir_all(&to);
            let script = "Add-Type -A System.IO.Compression.FileSystem; \
                          [IO.Compression.ZipFile]::ExtractToDirectory($env:BRIMSY_ZIP, $env:BRIMSY_OUT)";
            let shell = system_dir().unwrap().join(r"WindowsPowerShell\v1.0\powershell.exe");
            let ok = Command::new(shell)
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .env("BRIMSY_ZIP", zip)
                .env("BRIMSY_OUT", &to)
                .status()
                .unwrap();
            assert!(ok.success());
            let mut out = BTreeMap::new();
            let mut wait = vec![to.clone()];
            while let Some(dir) = wait.pop() {
                for f in fs::read_dir(dir).unwrap().flatten() {
                    let name = f.path().strip_prefix(&to).unwrap().to_string_lossy().replace('\\', "/");
                    if f.path().is_dir() {
                        out.insert(name, None);
                        wait.push(f.path());
                    } else {
                        out.insert(name, Some(fs::read(f.path()).unwrap()));
                    }
                }
            }
            fs::remove_dir_all(&to).unwrap();
            out
        }
    }

    impl Drop for Room {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn awkward_names_come_out_as_they_went_in() {
        let room = Room::new("names");
        let names = [
            "with space.txt",
            "a&b %PATH%.txt",
            "100%.txt",
            "it's.txt",
            "-dash.txt",
            "-C",
            "@at.txt",
            "[x];$(y)`.txt",
            "Ñandú.txt",
            "日本語 😀.txt",
            "empty.txt",
        ];
        let data = |n: &str| if n == "empty.txt" { Vec::new() } else { n.repeat(300).into_bytes() };
        let mut paths: Vec<String> = names.iter().map(|n| room.file(n, &data(n))).collect();
        room.file("folder é/日本/deep.txt", b"deep");
        fs::create_dir_all(room.path("folder é/nothing")).unwrap();
        paths.push(room.path("folder é"));

        let (zip, n) = make(&paths, "Archive").unwrap();
        assert_eq!(zip, room.0.join("Archive.zip"));
        assert_eq!((n, room.leftovers()), (names.len() + 4, 0));
        let mut want: BTreeMap<String, Option<Vec<u8>>> = names.iter().map(|n| (n.to_string(), Some(data(n)))).collect();
        want.insert("folder é".into(), None);
        want.insert("folder é/nothing".into(), None);
        want.insert("folder é/日本".into(), None);
        want.insert("folder é/日本/deep.txt".into(), Some(b"deep".to_vec()));
        assert_eq!(room.unzipped(&zip), want);
        // Y los originales siguen como estaban.
        for (p, n) in paths.iter().zip(names) {
            assert_eq!(fs::read(p).unwrap(), data(n));
        }
    }

    #[test]
    fn two_of_the_same_name_are_both_in() {
        let room = Room::new("same");
        let paths = [room.file("a/x.txt", b"one"), room.file("b/X.txt", b"two")];
        let (zip, _) = make(&paths, "Archive").unwrap();
        assert_eq!(zip, room.0.join("a").join("Archive.zip"));
        let got = room.unzipped(&zip);
        assert_eq!(got["x.txt"].as_deref(), Some(&b"one"[..]));
        assert_eq!(got["X (2).txt"].as_deref(), Some(&b"two"[..]));
    }

    #[test]
    fn a_zip_that_is_there_stays_as_it_is() {
        let room = Room::new("there");
        let path = room.file("Report.txt", b"text");
        room.file("Report.zip", b"mine");
        room.file("report (2).zip", b"mine too");
        let (zip, _) = make(&[path], "Archive").unwrap();
        assert_eq!(zip, room.0.join("Report (3).zip"));
        assert_eq!(fs::read(room.path("Report.zip")).unwrap(), b"mine");
        assert_eq!(fs::read(room.path("report (2).zip")).unwrap(), b"mine too");
    }

    #[test]
    fn what_cannot_be_read_leaves_nothing_behind() {
        let room = Room::new("locked");
        let paths = [room.file("a.txt", &[7; 100_000]), room.file("b.txt", b"b")];
        let lock = OpenOptions::new().read(true).share_mode(0).open(&paths[1]).unwrap();
        assert!(make(&paths, "Archive").is_err());
        drop(lock);
        let gone = [paths[0].clone(), room.path("gone.txt")];
        assert!(make(&gone, "Archive").is_err());
        assert!(make(&[r"C:\".into()], "Archive").is_err(), "una unidad entera");
        assert!(make(&[], "Archive").is_err());
        assert_eq!(fs::read_dir(&room.0).unwrap().count(), 2);
    }

    #[test]
    fn let_go_halfway_the_file_is_gone() {
        let room = Room::new("halfway");
        let (temp, mut file) = provisional(&room.0).unwrap();
        file.write_all(b"half").unwrap();
        drop(file);
        assert!(!temp.exists());
    }

    #[test]
    fn a_zip_next_to_a_folder_that_holds_it() {
        let room = Room::new("inside");
        let paths = [room.file("d/x.txt", b"x"), room.path("d")];
        let (zip, _) = make(&paths, "Archive").unwrap();
        let got = room.unzipped(&zip);
        assert_eq!(got.keys().collect::<Vec<_>>(), ["d", "d/x.txt", "x.txt"]);
    }
}
