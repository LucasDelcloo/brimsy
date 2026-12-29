//! Los calendarios que apunta el usuario y el aviso de su próxima cita: qué
//! dirección vale, qué redirección se sigue y cuál es el aviso que toca. Bajar
//! y guardar es cosa de la app.
//!
//! La dirección de un calendario es un secreto: quien la tiene lo lee entero.
//! De aquí no sale en ningún error, y a la vista solo queda su servidor.

use crate::datetime::Date;
use crate::ical::{occurrences, Event, Occurrence, ToLocal};
use serde::{Deserialize, Serialize};

/// Los calendarios que se pueden apuntar.
pub const MAX_CALENDARS: usize = 5;
/// Lo más larga que puede ser una dirección. La de Google ronda las 150 letras
/// y la de Outlook, las 250.
pub const MAX_ADDRESS: usize = 2000;
/// Los minutos de antes que se pueden elegir; 0, sin aviso.
pub const LEAD_OPTIONS: [u32; 5] = [0, 5, 10, 15, 30];
/// Pasados estos minutos desde que empezó, avisar ya no sirve de nada.
const LATE: i64 = 5;
/// Hasta dónde se mira. De sobra para que el PC duerma una noche entera sin que
/// se escape ninguna.
const AHEAD: i64 = 48 * 60;
const DAY: i64 = 24 * 60;

/// Por qué no vale una dirección. Sin la dirección dentro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No es la dirección de un calendario.
    NotAnAddress,
    /// `http://`: el calendario viajaría a la vista de cualquiera.
    NotSafe,
}

/// La dirección tal como se pide, si vale: `webcal://` es `https://`.
pub fn accept_address(text: &str) -> Result<String, Refusal> {
    let text = text.trim();
    if text.chars().count() > MAX_ADDRESS || text.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return Err(Refusal::NotAnAddress);
    }
    let (scheme, rest) = text.split_once("://").ok_or(Refusal::NotAnAddress)?;
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "webcal" | "webcals" => {}
        "http" => return Err(Refusal::NotSafe),
        _ => return Err(Refusal::NotAnAddress),
    }
    let rest = rest.split('#').next().unwrap_or(rest);
    let host = rest.split(['/', '?']).next().unwrap_or("");
    // Con usuario y contraseña (`a@b`) lo que se ve no es a donde va.
    let fine = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']');
    if !host.starts_with(|c: char| c.is_alphanumeric() || c == '[') || !host.chars().all(fine) {
        return Err(Refusal::NotAnAddress);
    }
    Ok(format!("https://{rest}"))
}

/// Si se puede ir a donde manda un servidor: solo a otra dirección segura.
pub fn may_follow(address: &str) -> bool {
    let safe = address.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    safe && accept_address(address).is_ok()
}

/// El servidor, que es lo único que se enseña de una dirección.
pub fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, r)| r);
    rest.split(['/', '?', '#', ':']).next().unwrap_or("")
}

/// FNV-1a: da lo mismo en todas las versiones y arranques.
fn mark(parts: &[&[u8]]) -> u64 {
    let bytes = parts.iter().flat_map(|p| p.iter().copied().chain([0]));
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// El número de un calendario: reconoce el que ya está sin tener su dirección a
/// mano, y nombra su archivo.
pub fn id_of(address: &str) -> u64 {
    mark(&[address.as_bytes()])
}

/// Minutos desde 1970, en UTC, de una hora de este PC. Entre dos citas o hasta
/// una de ellas solo se puede restar así: el día del cambio de hora no tiene
/// 24 horas. De la que ese día se repite vale la primera; una que ese día no
/// existe cuenta con la hora de antes del cambio, como hace Windows.
pub fn instant(day: Date, minute: u16, to_local: ToLocal) -> i64 {
    let here = day.days() * DAY + minute as i64;
    let offset = |utc: i64| {
        let (d, m) = to_local(Date::from_days(utc.div_euclid(DAY)), utc.rem_euclid(DAY) as u16);
        d.days() * DAY + m as i64 - utc
    };
    let (before, after) = (offset(here - DAY), offset(here + DAY));
    let tries = [here - before.max(after), here - before.min(after)];
    let real = tries.into_iter().find(|u| u + offset(*u) == here);
    real.unwrap_or(here - before)
}

/// Una cita que aún puede avisar. Su texto es del usuario: no va al log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upcoming {
    /// Cuándo empieza, como [`instant`].
    pub start: i64,
    pub what: Occurrence,
}

/// Las citas con hora de las próximas 48 h, por orden. Las de todo el día no
/// avisan: no empiezan en ningún momento.
pub fn upcoming(events: &[Event], now: i64, to_local: ToLocal) -> Vec<Upcoming> {
    let today = Date::from_days(now.div_euclid(DAY));
    let all = occurrences(events, today.add_days(-1), today.add_days(3), to_local);
    let mut out: Vec<Upcoming> = all
        .into_iter()
        .filter_map(|what| {
            let start = instant(what.day, what.time?, to_local);
            (start >= now - LATE && start <= now + AHEAD).then_some(Upcoming { start, what })
        })
        .collect();
    out.sort_by_key(|u| u.start);
    out
}

/// De qué citas ya se avisó, para no repetirlo al reiniciar. Solo el momento y
/// un número: ni el nombre ni el sitio.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Told(Vec<(i64, u64)>);

impl Told {
    fn key(u: &Upcoming) -> (i64, u64) {
        (u.start, mark(&[u.what.title.as_bytes(), u.what.place.as_bytes()]))
    }

    pub fn has(&self, u: &Upcoming) -> bool {
        self.0.contains(&Self::key(u))
    }

    /// Apunta `u` y olvida las que ya no pueden volver a salir.
    pub fn add(&mut self, u: &Upcoming, now: i64) {
        self.0.retain(|(start, _)| *start >= now - DAY);
        if !self.has(u) {
            self.0.push(Self::key(u));
        }
    }

    /// Lo que se vio a medias puede volver a salir.
    pub fn forget(&mut self, u: &Upcoming) {
        self.0.retain(|k| *k != Self::key(u));
    }
}

/// La cita de la que toca avisar ahora con `lead` minutos de antes: la primera
/// que está al caer y de la que aún no se ha dicho nada.
pub fn due<'a>(list: &'a [Upcoming], told: &Told, now: i64, lead: u32) -> Option<&'a Upcoming> {
    if lead == 0 {
        return None;
    }
    let near = |u: &&Upcoming| u.start - lead as i64 <= now && now <= u.start + LATE;
    list.iter().filter(near).filter(|u| !told.has(u)).min_by_key(|u| u.start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ical::parse;

    fn d(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    /// Madrid o Ámsterdam en 2026: verano del 29 de marzo al 25 de octubre,
    /// cambiando a la 01:00 UTC.
    fn here(day: Date, minute: u16) -> (Date, u16) {
        let utc = day.days() * DAY + minute as i64;
        let edge = |day: Date| day.days() * DAY + 60;
        let summer = (edge(d(2026, 3, 29))..edge(d(2026, 10, 25))).contains(&utc);
        let t = utc + if summer { 120 } else { 60 };
        (Date::from_days(t.div_euclid(DAY)), t.rem_euclid(DAY) as u16)
    }

    fn utc(day: Date, h: i64, m: i64) -> i64 {
        day.days() * DAY + h * 60 + m
    }

    fn feed(lines: &str) -> Vec<Event> {
        parse(&format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\n{lines}\nEND:VEVENT\nEND:VCALENDAR"))
    }

    #[test]
    fn a_calendar_address_is_https() {
        let ok = |s: &str| accept_address(s).unwrap();
        assert_eq!(
            ok("  https://example.com/a/basic.ics?k=1#top "),
            "https://example.com/a/basic.ics?k=1"
        );
        assert_eq!(ok("webcal://example.com/x.ics"), "https://example.com/x.ics");
        assert_eq!(
            ok("WebCal://p01.example.com/published/2/abc"),
            "https://p01.example.com/published/2/abc"
        );
        assert_eq!(accept_address("http://example.com/x.ics"), Err(Refusal::NotSafe));
        assert_eq!(accept_address("HTTP://example.com/x.ics"), Err(Refusal::NotSafe));
        for bad in [
            "",
            "example.com/x.ics",
            "https://",
            "https:///x.ics",
            "file:///C:/x.ics",
            "ftp://example.com/x",
            "https://exa mple.com/x",
            "https://example.com/a b",
            "https://me:pass@example.com/x",
            "https://example.com\\@other.com/x",
            "https://example.com/x\nHost: other",
        ] {
            assert_eq!(accept_address(bad), Err(Refusal::NotAnAddress), "{bad:?}");
        }
        assert!(accept_address(&format!("https://example.com/{}", "a".repeat(MAX_ADDRESS))).is_err());
    }

    #[test]
    fn a_redirect_never_leaves_https() {
        assert!(may_follow("https://other.example.com/x.ics"));
        assert!(!may_follow("http://example.com/x.ics"));
        assert!(!may_follow("webcal://example.com/x.ics"), "solo lo escribe una persona");
        assert!(!may_follow("file:///C:/Windows/win.ini") && !may_follow(""));
    }

    #[test]
    fn only_the_server_is_shown() {
        assert_eq!(host("https://calendar.example.com/ical/secret/basic.ics"), "calendar.example.com");
        assert_eq!(host("https://example.com:8443?token=secret"), "example.com");
    }

    #[test]
    fn a_calendar_keeps_its_number() {
        let a = "https://example.com/a.ics";
        // Escrito a mano: con otro, los archivos de antes se quedarían sueltos.
        assert_eq!(id_of(""), 0xaf63_bd4c_8601_b7df);
        assert_eq!(id_of(a), id_of(a));
        assert_ne!(id_of(a), id_of("https://example.com/b.ics"));
    }

    #[test]
    fn an_hour_is_a_moment_also_when_the_clocks_change() {
        assert_eq!(instant(d(2026, 1, 10), 9 * 60, &here), utc(d(2026, 1, 10), 8, 0));
        assert_eq!(instant(d(2026, 7, 10), 9 * 60, &here), utc(d(2026, 7, 10), 7, 0));
        // La mañana del cambio, y la noche de antes.
        assert_eq!(instant(d(2026, 3, 29), 9 * 60, &here), utc(d(2026, 3, 29), 7, 0));
        assert_eq!(instant(d(2026, 3, 29), 60, &here), utc(d(2026, 3, 29), 0, 0));
        assert_eq!(instant(d(2026, 10, 25), 9 * 60, &here), utc(d(2026, 10, 25), 8, 0));
        // Las 02:30 no existen en marzo; en octubre pasan dos veces.
        assert_eq!(instant(d(2026, 3, 29), 150, &here), utc(d(2026, 3, 29), 1, 30));
        assert_eq!(instant(d(2026, 10, 25), 150, &here), utc(d(2026, 10, 25), 0, 30));
    }

    #[test]
    fn what_comes_has_an_hour_and_an_order() {
        let mut events = feed("SUMMARY:Late\nDTSTART:20260710T180000");
        events.extend(feed("SUMMARY:Holiday\nDTSTART;VALUE=DATE:20260710"));
        events.extend(feed("SUMMARY:Early\nDTSTART:20260710T060000Z"));
        events.extend(feed("SUMMARY:Far\nDTSTART:20260720T090000"));
        events.extend(feed("SUMMARY:Gone\nDTSTART:20260710T070000"));
        let now = utc(d(2026, 7, 10), 5, 30);
        let list = upcoming(&events, now, &here);
        let names: Vec<_> = list.iter().map(|u| u.what.title.as_str()).collect();
        assert_eq!(names, ["Early", "Late"]);
        assert_eq!(list[0].start, utc(d(2026, 7, 10), 6, 0));
    }

    #[test]
    fn each_time_of_a_series_is_told_once() {
        let events = feed("SUMMARY:Stand-up\nDTSTART:20260709T090000\nRRULE:FREQ=DAILY");
        let at = |day, h, m| utc(d(2026, 7, day), h, m);
        let now = at(9, 6, 40);
        let list = upcoming(&events, now, &here);
        let mut told = Told::default();
        assert_eq!(due(&list, &told, now, 15), None, "aún faltan veinte minutos");
        assert_eq!(due(&list, &told, now, 0), None, "apagado");
        let now = at(9, 6, 45);
        let first = due(&list, &told, now, 15).unwrap().clone();
        assert_eq!(first.start, at(9, 7, 0));
        told.add(&first, now);
        assert_eq!(due(&list, &told, now + 5, 15), None);
        // Tras reiniciar, lo apuntado sigue valiendo.
        let json = serde_json::to_string(&told).unwrap();
        assert!(!json.contains("Stand"), "sin nombres");
        let told: Told = serde_json::from_str(&json).unwrap();
        assert_eq!(due(&list, &told, now + 5, 15), None);
        // El de mañana es otro.
        assert_eq!(due(&list, &told, at(10, 6, 50), 15).unwrap().start, at(10, 7, 0));
    }

    #[test]
    fn after_sleeping_only_what_is_still_worth_it() {
        let list = upcoming(&feed("SUMMARY:Call\nDTSTART:20260710T090000"), utc(d(2026, 7, 10), 5, 0), &here);
        let told = Told::default();
        let start = list[0].start;
        assert!(due(&list, &told, start + 5, 10).is_some());
        assert!(due(&list, &told, start + 6, 10).is_none());
        // Un reinicio a tres minutos de ella todavía avisa.
        assert!(due(&list, &told, start - 3, 10).is_some());
    }

    #[test]
    fn two_at_once_are_both_told() {
        let mut events = feed("SUMMARY:One\nDTSTART:20260710T090000");
        events.extend(feed("SUMMARY:Two\nDTSTART:20260710T090000"));
        let now = utc(d(2026, 7, 10), 6, 55);
        let list = upcoming(&events, now, &here);
        let mut told = Told::default();
        let mut seen = Vec::new();
        while let Some(u) = due(&list, &told, now, 5).cloned() {
            told.add(&u, now);
            seen.push(u);
        }
        assert_eq!(seen.len(), 2);
        told.forget(&seen[0]);
        assert_eq!(due(&list, &told, now, 5), Some(&seen[0]));
    }

    #[test]
    fn what_was_told_is_not_kept_forever() {
        let list = upcoming(
            &feed("SUMMARY:Gym\nDTSTART:20260701T090000\nRRULE:FREQ=DAILY"),
            utc(d(2026, 7, 10), 5, 0),
            &here,
        );
        let mut told = Told::default();
        told.add(&list[0], list[0].start);
        told.add(&list[1], list[1].start + DAY);
        assert_eq!(told.0.len(), 1);
    }

    #[test]
    fn the_notice_keeps_its_distance_on_the_night_of_the_change() {
        // A las 03:05 del 29 de marzo, diez minutos antes son las 01:55.
        let events = feed("SUMMARY:Ferry\nDTSTART:20260329T030500");
        let list = upcoming(&events, utc(d(2026, 3, 28), 20, 0), &here);
        let told = Told::default();
        assert!(due(&list, &told, utc(d(2026, 3, 29), 0, 54), 10).is_none());
        assert!(due(&list, &told, utc(d(2026, 3, 29), 0, 55), 10).is_some());
    }
}
