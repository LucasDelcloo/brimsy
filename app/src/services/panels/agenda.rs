//! La agenda del usuario: la copia que el dock de Rusty Files ya guarda en
//! este PC (`calendar*.ics`, junto a sus ajustes) y renueva cada media hora, y
//! las de los calendarios apuntados en Brimsy (`services::calendars`). Aquí no
//! se pide ninguna dirección ni se baja nada. Sus textos no van al log.

use std::path::{Path, PathBuf};

use notchi_core::datetime::Date;
use notchi_core::ical::{occurrences, parse, Event, Occurrence};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

use crate::services::calendars::{self, MAX_BYTES};

pub struct Agenda {
    events: Vec<Event>,
    days: Option<(Date, Date, Date)>,
}

impl Agenda {
    pub fn open() -> Self {
        Agenda {
            events: everything(),
            days: None,
        }
    }

    pub fn look(&mut self, from: Date, to: Date, day: Date) {
        self.days = Some((from, to, day));
    }

    /// Lo de los días que se miran; `None` hasta saber cuáles.
    pub fn read(&self) -> Option<Vec<Occurrence>> {
        let (from, to, day) = self.days?;
        let mut out = occurrences(&self.events, from, to, &local);
        if !(from..=to).contains(&day) {
            out.extend(occurrences(&self.events, day, day, &local));
        }
        Some(out)
    }
}

/// Los de Rusty Files y los de Brimsy, juntos: lo que esté en los dos lo quita
/// después `occurrences`.
pub fn everything() -> Vec<Event> {
    let mut out = calendars::rusty_dir().map(|d| read(&d)).unwrap_or_default();
    out.extend(calendars::events());
    out
}

/// Las copias que hay en la carpeta de Rusty Files.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    all.flatten()
        .filter(|f| ours(&f.file_name().to_string_lossy()))
        .filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES))
        .map(|f| f.path())
        .collect()
}

fn read(dir: &Path) -> Vec<Event> {
    let texts = files(dir).into_iter().filter_map(|f| std::fs::read(f).ok());
    texts.flat_map(|t| parse(&String::from_utf8_lossy(&t))).collect()
}

/// `calendar.ics`, o `calendar-` y las dieciséis cifras de los demás.
fn ours(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("calendar").and_then(|r| r.strip_suffix(".ics")) else {
        return false;
    };
    rest.is_empty()
        || rest
            .strip_prefix('-')
            .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// De UTC a la hora de este PC, con el horario de verano que tocaba ese día.
pub fn local(day: Date, minute: u16) -> (Date, u16) {
    let utc = SYSTEMTIME {
        wYear: day.year.clamp(1601, 30_000) as u16,
        wMonth: day.month as u16,
        wDay: day.day as u16,
        wHour: minute / 60,
        wMinute: minute % 60,
        ..Default::default()
    };
    let mut here = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut here) }.is_err() {
        return (day, minute);
    }
    let day = Date {
        year: here.wYear as i32,
        month: here.wMonth as u8,
        day: here.wDay as u8,
    };
    (day, here.wHour * 60 + here.wMinute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_calendars_of_rusty_files() {
        assert!(ours("calendar.ics") && ours("calendar-0123456789abcdef.ics"));
        assert!(!ours("calendar-x.ics") && !ours("calendar.ics.bak") && !ours("my calendar.ics"));
    }

    #[test]
    fn what_a_folder_holds_for_a_month() {
        let dir = std::env::temp_dir().join(format!("brimsy-agenda-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = "X-RUSTYFILES-FEED:0\nBEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Choir\nDTSTART:20261203T190000\nRRULE:FREQ=WEEKLY\nEND:VEVENT\nEND:VCALENDAR";
        std::fs::write(dir.join("calendar.ics"), text).unwrap();
        std::fs::write(dir.join("notes.ics"), text).unwrap();
        let mut a = Agenda {
            events: read(&dir),
            days: None,
        };
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(a.read(), None);
        let d = |month, day| Date { year: 2026, month, day };
        a.look(d(12, 1), d(12, 11), d(12, 17));
        let days: Vec<u8> = a.read().unwrap().iter().map(|o| o.day.day).collect();
        assert_eq!(days, [3, 10, 17], "también el elegido, de otro mes");
    }
}
