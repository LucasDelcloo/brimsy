//! Cómo está la batería después de los años: lo que cabe en ella frente a
//! cuando era nueva, y cómo ha ido bajando, sacado del informe que hace
//! `powercfg /batteryreport /xml`.

use crate::datetime::Date;
use serde::Deserialize;

/// Lo que cabía de nueva y lo que cabe ahora, en la misma unidad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Capacity {
    pub design: u32,
    pub full: u32,
}

impl Capacity {
    /// Lo que queda de ella, en %. Una nueva puede pasar de lo anunciado: 100.
    /// `None` si el fabricante no lo dice.
    pub fn percent(self) -> Option<u8> {
        if self.design == 0 || self.full == 0 {
            return None;
        }
        let pct = (self.full as f64 / self.design as f64 * 100.0).round();
        Some(pct.clamp(1.0, 100.0) as u8)
    }
}

/// Lo que cuenta el informe.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Past {
    /// El día (`Date::days`) y lo que quedaba de ella, del más viejo al último.
    pub points: Vec<(i64, u8)>,
    /// Lo que Windows calcula que dura llena, y lo que duraría nueva (s).
    pub full_s: Option<u32>,
    pub new_s: Option<u32>,
}

/// Con menos días que estos no hay una línea que enseñar.
const MIN_DAYS: i64 = 30;
/// Los puntos que se guardan: más no se distinguen en el notch.
const MAX_POINTS: usize = 60;
/// Un cálculo de menos o más que esto no es de fiar: el informe de un PC que
/// casi no se ha desenchufado.
const BELIEVED: std::ops::RangeInclusive<u32> = 600..=72 * 3600;

impl Past {
    /// Los puntos, si dan para una línea.
    pub fn line(&self) -> Option<&[(i64, u8)]> {
        let (first, last) = (self.points.first()?, self.points.last()?);
        (self.points.len() >= 3 && last.0 - first.0 >= MIN_DAYS).then_some(&self.points[..])
    }

    pub fn parse(xml: &str) -> Past {
        let mut points: Vec<(i64, u8)> = xml.split("<HistoryEntry").skip(1).filter_map(point).collect();
        points.sort_by_key(|p| p.0);
        points.dedup_by_key(|p| p.0);
        let runtime = |of: &str| {
            let all = between(xml, "<RuntimeEstimates>", "</RuntimeEstimates>")?;
            let one = between(all, &format!("<{of}>"), &format!("</{of}>"))?;
            seconds(between(one, "<ActiveRuntime>", "</ActiveRuntime>")?).filter(|s| BELIEVED.contains(s))
        };
        Past {
            points: thinned(points),
            full_s: runtime("FullChargeCapacity"),
            new_s: runtime("DesignCapacity"),
        }
    }
}

/// Un trozo del historial, desde sus atributos.
fn point(entry: &str) -> Option<(i64, u8)> {
    let tag = &entry[..entry.find('>')?];
    let number = |name| attribute(tag, name)?.parse::<u32>().ok();
    let day = Date::parse(attribute(tag, "LocalEndDate")?.get(..10)?)?;
    let capacity = Capacity {
        design: number("DesignCapacity")?,
        full: number("FullChargeCapacity")?,
    };
    Some((day.days(), capacity.percent()?))
}

/// Como mucho [`MAX_POINTS`], repartidos, con el primero y el último.
fn thinned(all: Vec<(i64, u8)>) -> Vec<(i64, u8)> {
    if all.len() <= MAX_POINTS {
        return all;
    }
    let last = all.len() - 1;
    (0..MAX_POINTS).map(|i| all[i * last / (MAX_POINTS - 1)]).collect()
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let rest = &s[s.find(from)? + from.len()..];
    Some(&rest[..rest.find(to)?])
}

/// El valor de `name="…"`, y no el de otro que acabe igual.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.split_whitespace().find_map(|w| w.strip_prefix(name)?.strip_prefix("=\""))?;
    Some(&at[..at.find('"')?])
}

/// `"P1DT22H48M5S"`, en segundos.
fn seconds(text: &str) -> Option<u32> {
    let (mut total, mut number, mut in_time) = (0u64, String::new(), false);
    for c in text.trim().strip_prefix('P')?.chars() {
        let unit = match c {
            'T' => {
                in_time = true;
                continue;
            }
            '0'..='9' | '.' => {
                number.push(c);
                continue;
            }
            'D' => 86_400.0,
            'H' => 3600.0,
            'M' if in_time => 60.0,
            'S' => 1.0,
            _ => return None,
        };
        total += (number.parse::<f64>().ok()? * unit) as u64;
        number.clear();
    }
    u32::try_from(total).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(day: &str, design: u32, full: u32) -> String {
        format!(
            "<HistoryEntry\r\n  StartDate=\"2024-01-01T00:00:00Z\"\r\n  EndDate=\"1999-01-01T00:00:00Z\"\r\n  LocalEndDate=\"{day}T03:53:46\"\r\n  DesignCapacity=\"{design}\"\r\n  FullChargeCapacity=\"{full}\"\r\n  CycleCount=\"0\"\r\n  />"
        )
    }

    fn report(entries: &str) -> String {
        format!(
            "<Batteries><Battery><DesignCapacity>53015</DesignCapacity></Battery></Batteries>
             <History>{entries}</History>
             <RuntimeEstimates>
               <DesignCapacity><Capacity>53015</Capacity><ActiveRuntime>PT7H19M33S</ActiveRuntime></DesignCapacity>
               <FullChargeCapacity><Capacity>43463</Capacity><ActiveRuntime>PT6H0M21S</ActiveRuntime></FullChargeCapacity>
             </RuntimeEstimates>"
        )
    }

    #[test]
    fn what_is_left_of_it() {
        let of = |design, full| Capacity { design, full }.percent();
        assert_eq!(of(53015, 43463), Some(82));
        assert_eq!(of(50000, 52000), Some(100), "una nueva puede pasar de lo anunciado");
        assert_eq!((of(0, 40000), of(50000, 0)), (None, None));
    }

    #[test]
    fn the_report_of_windows() {
        let all = [
            entry("2024-05-20", 53015, 52955),
            entry("2026-12-29", 53015, 43463),
            // Días en los que no se midió nada.
            entry("2025-01-01", 0, 0),
            entry("2025-05-20", 53015, 48000),
        ];
        let past = Past::parse(&report(&all.concat()));
        assert_eq!(past.points.iter().map(|p| p.1).collect::<Vec<_>>(), [100, 91, 82]);
        assert_eq!(Date::from_days(past.points[0].0), Date::parse("2024-05-20").unwrap());
        assert_eq!((past.full_s, past.new_s), (Some(21_621), Some(26_373)));
        assert!(past.line().is_some());
    }

    #[test]
    fn a_young_pc_has_no_line_yet() {
        let days = ["2026-12-01", "2026-12-08", "2026-12-15"];
        let all: String = days.iter().map(|d| entry(d, 50000, 50000)).collect();
        let past = Past::parse(&report(&all));
        assert_eq!(past.points.len(), 3);
        assert_eq!(past.line(), None);
    }

    #[test]
    fn many_years_are_thinned_and_keep_both_ends() {
        let start = Date::parse("2020-01-01").unwrap().days();
        let all: Vec<_> = (0..500).map(|i| (start + i * 7, 90)).collect();
        let few = thinned(all.clone());
        assert_eq!(few.len(), MAX_POINTS);
        assert_eq!((few.first(), few.last()), (all.first(), all.last()));
        assert!(few.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn a_report_that_makes_no_sense_says_nothing() {
        for bad in ["", "<HistoryEntry", "<HistoryEntry LocalEndDate=\"é\">", "<RuntimeEstimates>"] {
            assert_eq!(Past::parse(bad), Past::default());
        }
        let odd = report("").replace("PT6H0M21S", "PT0S").replace("PT7H19M33S", "P40D");
        assert_eq!(Past::parse(&odd), Past::default(), "un cálculo que no es de fiar");
    }

    #[test]
    fn times_as_windows_writes_them() {
        assert_eq!(seconds("P1DT22H48M5S"), Some(168_485));
        assert_eq!(seconds("PT45M"), Some(2700));
        assert_eq!((seconds("P2M"), seconds("6:00"), seconds("PTxH")), (None, None, None));
    }
}
