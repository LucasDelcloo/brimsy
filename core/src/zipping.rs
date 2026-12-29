//! El zip de lo elegido en el Estante: cómo se llama, cómo se llaman las cosas
//! dentro y lo que hace falta para que lo escriba el `tar.exe` de Windows.
//!
//! A `tar.exe` no se le da ningún nombre: con uno que no cabe en la página de
//! códigos del PC (japonés, un emoji) se cae. Lee de su entrada un tar hecho
//! aquí, con nombres de relleno que ocupan lo mismo que los de verdad, y al
//! acabar se ponen los de verdad en su sitio.

use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom, Write};

/// Una cosa que entra en el zip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Su nombre dentro, con `/`; el de una carpeta no acaba en una.
    pub name: String,
    pub folder: bool,
}

impl Entry {
    /// Como va en el zip: una carpeta acaba en `/`.
    fn stored(&self) -> String {
        match self.folder {
            true => format!("{}/", self.name),
            false => self.name.clone(),
        }
    }
}

/// El nombre sin su extensión, y la extensión con su punto. Una carpeta no
/// tiene, ni tampoco lo que no lo parece ("Oferta v1. final").
fn split(name: &str, folder: bool) -> (&str, &str) {
    let title = crate::shelf::title_and_kind(name).0;
    match folder {
        true => (name, ""),
        false => name.split_at(title.len()),
    }
}

/// `name` con su número: "a.txt", "a (2).txt", "a (3).txt"…
pub fn numbered(name: &str, folder: bool, n: usize) -> String {
    if n < 2 {
        return name.to_string();
    }
    let (title, kind) = split(name, folder);
    format!("{title} ({n}){kind}")
}

/// Los nombres de lo elegido dentro del zip, en su orden. Dos que se llaman
/// igual vienen de carpetas distintas: el segundo lleva un número, para que al
/// descomprimir no se pierda ninguno. Windows no distingue mayúsculas.
pub fn names_inside(chosen: &[(String, bool)]) -> Vec<String> {
    let mut used = HashSet::new();
    let mut free = |name: &str, folder: bool| {
        (1..)
            .map(|n| numbered(name, folder, n))
            .find(|n| used.insert(n.to_lowercase()))
            .unwrap_or_default()
    };
    chosen.iter().map(|(name, folder)| free(name, *folder)).collect()
}

/// Cómo se llama el zip: como lo elegido si es una cosa, o `many` si son varias.
pub fn zip_name(chosen: &[(String, bool)], many: &str) -> String {
    let title = match chosen {
        [(name, folder)] => split(name, *folder).0,
        _ => many,
    };
    format!("{title}.zip")
}

/// Un bloque de tar.
pub const BLOCK: usize = 512;
/// Lo que cabe en el campo del nombre, y en el del tamaño en octal.
const SHORT: usize = 99;
const OCTAL_SIZE: u64 = 0o777_7777_7777;

/// Lo que va en el tar delante de los bytes de `entry`. `mtime`: segundos
/// desde 1970.
pub fn tar_header(entry: &Entry, size: u64, mtime: u64) -> Vec<u8> {
    let len = entry.stored().len();
    let filler = "n".repeat(len - entry.folder as usize) + if entry.folder { "/" } else { "" };
    let mut out = Vec::new();
    if len > SHORT {
        // Uno largo va antes, en un registro aparte.
        let record = pax_record("path", &filler);
        out.extend(block("n", record.len() as u64, mtime, b'x'));
        out.extend(&record);
        out.resize(out.len() + padding(record.len() as u64), 0);
    }
    let name = if len > SHORT { "n" } else { &filler };
    out.extend(block(name, size, mtime, if entry.folder { b'5' } else { b'0' }));
    out
}

/// Los ceros que faltan tras `size` bytes para acabar el bloque.
pub fn padding(size: u64) -> usize {
    (size.next_multiple_of(BLOCK as u64) - size) as usize
}

/// El final de un tar.
pub const TAR_END: [u8; 2 * BLOCK] = [0; 2 * BLOCK];

/// "13 path=abcd\n": el número cuenta la línea entera, también a sí mismo.
fn pax_record(key: &str, value: &str) -> Vec<u8> {
    let rest = format!(" {key}={value}\n");
    let mut len = rest.len();
    while len != rest.len() + len.to_string().len() {
        len = rest.len() + len.to_string().len();
    }
    format!("{len}{rest}").into_bytes()
}

fn block(name: &str, size: u64, mtime: u64, kind: u8) -> [u8; BLOCK] {
    let mut b = [0u8; BLOCK];
    let mut put = |at: usize, bytes: &[u8]| b[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, name.as_bytes());
    put(100, if kind == b'5' { b"0000755" } else { b"0000644" });
    put(108, b"0000000");
    put(116, b"0000000");
    if size <= OCTAL_SIZE {
        put(124, format!("{size:011o}").as_bytes());
    } else {
        // Más de 8 GB: en binario, con el primer bit puesto.
        put(124, &[0x80, 0, 0, 0]);
        put(128, &size.to_be_bytes());
    }
    put(136, format!("{:011o}", mtime.min(OCTAL_SIZE)).as_bytes());
    put(148, b"        ");
    put(156, &[kind]);
    put(257, b"ustar\x0000");
    let sum: u32 = b.iter().map(|c| u32::from(*c)).sum();
    b[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    b
}

/// El nombre va en UTF-8.
const UTF8: u16 = 1 << 11;

fn broken(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("zip: {what}"))
}

fn u16_at(b: &[u8], at: usize) -> io::Result<u16> {
    let two = b.get(at..at + 2).and_then(|b| b.try_into().ok());
    two.map(u16::from_le_bytes).ok_or_else(|| broken("cut short"))
}

fn u32_at(b: &[u8], at: usize) -> io::Result<u32> {
    let four = b.get(at..at + 4).and_then(|b| b.try_into().ok());
    four.map(u32::from_le_bytes).ok_or_else(|| broken("cut short"))
}

fn u64_at(b: &[u8], at: usize) -> io::Result<u64> {
    let eight = b.get(at..at + 8).and_then(|b| b.try_into().ok());
    eight.map(u64::from_le_bytes).ok_or_else(|| broken("cut short"))
}

/// Pone en el zip que escribió `tar.exe` los nombres de verdad sobre los de
/// relleno, y devuelve dónde acaba (detrás solo hay ceros). Falla si no trae
/// justo `entries`, en su orden: mejor ningún zip que uno al que le falta algo.
pub fn put_names(zip: &mut (impl Read + Write + Seek), entries: &[Entry]) -> io::Result<u64> {
    let len = zip.seek(SeekFrom::End(0))?;
    let from = len.saturating_sub(4 * BLOCK as u64);
    zip.seek(SeekFrom::Start(from))?;
    let mut tail = Vec::new();
    zip.read_to_end(&mut tail)?;
    let at = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| broken("no end"))?;
    let end = tail.get(at..).filter(|e| e.len() >= 22).ok_or_else(|| broken("cut short"))?;
    let mut count = u64::from(u16_at(end, 10)?);
    let mut size = u64::from(u32_at(end, 12)?);
    let mut start = u64::from(u32_at(end, 16)?);
    if count == 0xFFFF || size == 0xFFFF_FFFF || start == 0xFFFF_FFFF {
        // Muy grande: los números de verdad están en otro registro.
        let locator = at.checked_sub(20).map(|l| &tail[l..at]).filter(|l| l.starts_with(b"PK\x06\x07"));
        let place = u64_at(locator.ok_or_else(|| broken("no zip64 end"))?, 8)?;
        zip.seek(SeekFrom::Start(place))?;
        let mut big = [0u8; 56];
        zip.read_exact(&mut big)?;
        if !big.starts_with(b"PK\x06\x06") {
            return Err(broken("no zip64 end"));
        }
        (count, size, start) = (u64_at(&big, 32)?, u64_at(&big, 40)?, u64_at(&big, 48)?);
    }
    if count != entries.len() as u64 || start.checked_add(size).is_none_or(|e| e > len) {
        return Err(broken("not what went in"));
    }
    let mut list = vec![0u8; size as usize];
    zip.seek(SeekFrom::Start(start))?;
    zip.read_exact(&mut list)?;
    let mut at = 0;
    for e in entries {
        let name = e.stored();
        let head = list.get(at..).filter(|h| h.starts_with(b"PK\x01\x02"));
        let head = head.ok_or_else(|| broken("no entry"))?;
        let (n, extra, note) = (u16_at(head, 28)?, u16_at(head, 30)?, u16_at(head, 32)?);
        let (n, extra) = (usize::from(n), usize::from(extra));
        if n != name.len() || head.len() < 46 + n + extra {
            return Err(broken("another name"));
        }
        let flags = u16_at(head, 8)? | UTF8;
        let local = local_offset(head, &head[46 + n..46 + n + extra])?;
        list[at + 8..at + 10].copy_from_slice(&flags.to_le_bytes());
        list[at + 46..at + 46 + n].copy_from_slice(name.as_bytes());
        at += 46 + n + extra + usize::from(note);

        zip.seek(SeekFrom::Start(local))?;
        let mut first = [0u8; 30];
        zip.read_exact(&mut first)?;
        if !first.starts_with(b"PK\x03\x04") || usize::from(u16_at(&first, 26)?) != n {
            return Err(broken("another entry"));
        }
        let flags = u16_at(&first, 6)? | UTF8;
        first[6..8].copy_from_slice(&flags.to_le_bytes());
        zip.seek(SeekFrom::Start(local))?;
        zip.write_all(&[&first[..], name.as_bytes()].concat())?;
    }
    zip.seek(SeekFrom::Start(start))?;
    zip.write_all(&list)?;
    zip.flush()?;
    Ok(from + (tail.len() - end.len()) as u64 + 22)
}

/// Dónde empieza lo de esta entrada. Pasados los 4 GB va en su registro
/// aparte, detrás de los tamaños que tampoco quepan.
fn local_offset(head: &[u8], mut extra: &[u8]) -> io::Result<u64> {
    let offset = u32_at(head, 42)?;
    if offset != u32::MAX {
        return Ok(u64::from(offset));
    }
    let before = [20, 24].map(|at| u32_at(head, at).is_ok_and(|v| v == u32::MAX));
    let skip = 8 * before.into_iter().filter(|b| *b).count();
    while extra.len() >= 4 {
        let (id, len) = (u16_at(extra, 0)?, usize::from(u16_at(extra, 2)?));
        if id == 1 {
            return u64_at(extra, 4 + skip);
        }
        extra = extra.get(4 + len..).unwrap_or_default();
    }
    Err(broken("no zip64 offset"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn chosen(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        v.iter().map(|(n, f)| (n.to_string(), *f)).collect()
    }

    fn file(name: &str) -> Entry {
        Entry {
            name: name.into(),
            folder: false,
        }
    }

    #[test]
    fn a_number_goes_before_the_extension() {
        assert_eq!(numbered("a.txt", false, 1), "a.txt");
        assert_eq!(numbered("a.txt", false, 2), "a (2).txt");
        assert_eq!(numbered("Trip 2.0", true, 3), "Trip 2.0 (3)");
        assert_eq!(numbered(".gitignore", false, 2), ".gitignore (2)");
        assert_eq!(numbered("日本.txt", false, 2), "日本 (2).txt");
    }

    #[test]
    fn two_with_the_same_name_both_stay() {
        let got = names_inside(&chosen(&[
            ("a.txt", false),
            ("A.TXT", false),
            ("a (2).txt", false),
            ("b", true),
            ("b", false),
        ]));
        assert_eq!(got, ["a.txt", "A (2).TXT", "a (2) (2).txt", "b", "b (2)"]);
    }

    #[test]
    fn the_zip_is_named_after_a_single_item() {
        assert_eq!(zip_name(&chosen(&[("Report.docx", false)]), "Archive"), "Report.zip");
        assert_eq!(zip_name(&chosen(&[("Trip 2.0", true)]), "Archive"), "Trip 2.0.zip");
        assert_eq!(zip_name(&chosen(&[(".env", false)]), "Archive"), ".env.zip");
        assert_eq!(zip_name(&chosen(&[("a", false), ("b", false)]), "Archive"), "Archive.zip");
    }

    #[test]
    fn a_tar_header_adds_up() {
        for e in [
            file("a.txt"),
            file(&"é".repeat(150)),
            Entry {
                name: "d".into(),
                folder: true,
            },
        ] {
            for size in [0, 700, OCTAL_SIZE, OCTAL_SIZE + 1] {
                let h = tar_header(&e, size, 1_790_000_000);
                assert_eq!(h.len() % BLOCK, 0);
                let last = &h[h.len() - BLOCK..];
                let sum: u32 = last
                    .iter()
                    .enumerate()
                    .map(|(i, c)| if (148..156).contains(&i) { 32 } else { u32::from(*c) })
                    .sum();
                assert_eq!(&last[148..154], format!("{sum:06o}").as_bytes());
                assert_eq!(last[156], if e.folder { b'5' } else { b'0' });
            }
        }
        assert_eq!((padding(0), padding(1), padding(512)), (0, 511, 0));
        assert_eq!(pax_record("path", "abc"), b"12 path=abc\n");
        assert_eq!(pax_record("path", &"a".repeat(91)).len(), 101, "el número pasa a tener tres cifras");
    }

    /// Un zip como los de `tar.exe`, con nombres de relleno y ceros detrás.
    /// `big`: con los números en los registros de más de 4 GB.
    fn filled(entries: &[Entry], big: bool) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        let u16s = |v: &mut Vec<u8>, n: &[u16]| n.iter().for_each(|n| v.extend(n.to_le_bytes()));
        for e in entries {
            let (name, at) = (vec![b'n'; e.stored().len()], out.len());
            out.extend(b"PK\x03\x04");
            u16s(&mut out, &[20, 8, 8, 0, 0, 0, 0, 0, 0, 0, 0, name.len() as u16, 0]);
            out.extend(&name);
            out.extend(b"data");
            list.extend(b"PK\x01\x02");
            u16s(&mut list, &[20, 20, 8, 8, 0, 0, 0, 0]);
            let sizes = if big { [u32::MAX; 2] } else { [4; 2] };
            sizes.iter().for_each(|s| list.extend(s.to_le_bytes()));
            u16s(&mut list, &[name.len() as u16, if big { 28 } else { 0 }, 0, 0, 0, 0, 0]);
            list.extend(if big { u32::MAX } else { at as u32 }.to_le_bytes());
            list.extend(&name);
            if big {
                u16s(&mut list, &[1, 24]);
                [4, 4, at as u64].iter().for_each(|n| list.extend(n.to_le_bytes()));
            }
        }
        let start = out.len();
        out.extend(&list);
        let n = entries.len();
        if big {
            let place = out.len() as u64;
            out.extend(b"PK\x06\x06");
            out.extend([0; 28]);
            [n, list.len(), start].iter().for_each(|v| out.extend((*v as u64).to_le_bytes()));
            out.extend(b"PK\x06\x07\0\0\0\0");
            out.extend(place.to_le_bytes());
            out.extend([1, 0, 0, 0]);
        }
        out.extend(b"PK\x05\x06\0\0\0\0");
        let count = if big { u16::MAX } else { n as u16 };
        u16s(&mut out, &[count, count]);
        out.extend(if big { u32::MAX } else { list.len() as u32 }.to_le_bytes());
        out.extend(if big { u32::MAX } else { start as u32 }.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn the_real_names_land_in_both_places() {
        let entries = [
            file("日本 😀.txt"),
            Entry {
                name: "dir é".into(),
                folder: true,
            },
            file("other/-x.txt"),
        ];
        for big in [false, true] {
            let clean = filled(&entries, big);
            let mut zip = Cursor::new([clean.clone(), vec![0; 300]].concat());
            assert_eq!(put_names(&mut zip, &entries).unwrap(), clean.len() as u64, "{big}");
            let zip = zip.into_inner();
            for name in entries.iter().map(Entry::stored) {
                let n = zip.windows(name.len()).filter(|w| *w == name.as_bytes()).count();
                assert_eq!(n, 2, "{name}");
            }
            assert_eq!(u16_at(&zip, 6).unwrap() & UTF8, UTF8);
        }
    }

    #[test]
    fn a_zip_that_misses_something_is_refused() {
        let entries = [file("a.txt"), file("bb.txt")];
        let whole = filled(&entries, false);
        assert!(put_names(&mut Cursor::new(whole.clone()), &entries[..1]).is_err());
        assert!(put_names(&mut Cursor::new(whole.clone()), &[file("a.txt"), file("b.txt")]).is_err());
        for cut in 0..whole.len() {
            assert!(put_names(&mut Cursor::new(whole[..cut].to_vec()), &entries).is_err(), "{cut}");
        }
    }
}
