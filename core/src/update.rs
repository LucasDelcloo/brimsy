//! Las versiones nuevas, lo que se puede decidir sin red: leer la respuesta de
//! GitHub, comparar versiones y saber cuándo toca mirar otra vez.
//!
//! La respuesta se trata como ajena: de ella solo se toma un número de versión,
//! y la dirección que se abre se compone con `REPO_URL`, nunca con la suya.

use crate::links::REPO_URL;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Como mucho una vez al día.
pub const DAY_S: i64 = 24 * 60 * 60;
/// La respuesta de una versión con sus archivos son unas decenas de KB.
pub const MAX_JSON: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// `X.Y.Z`, solo cifras: sin sufijos, signos ni espacios.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.split('.');
        let mut next = || {
            let p = parts.next()?;
            let digits = !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse::<u32>().ok()).flatten()
        };
        let v = Version(next()?, next()?, next()?);
        parts.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// La versión de la respuesta de `releases/latest`, si es la de una versión
/// publicada de nuestro repositorio con etiqueta `vX.Y.Z`.
pub fn parse_release(json: &str) -> Option<Version> {
    if json.len() > MAX_JSON {
        return None;
    }
    let v: Value = serde_json::from_str(json).ok()?;
    if v.get("draft").and_then(Value::as_bool) != Some(false) || v.get("prerelease").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    // GitHub no distingue mayúsculas en el usuario ni en el repositorio.
    let page = v.get("html_url")?.as_str()?;
    let ours = format!("{REPO_URL}/");
    if !page.get(..ours.len()).is_some_and(|p| p.eq_ignore_ascii_case(&ours)) {
        return None;
    }
    Version::parse(v.get("tag_name")?.as_str()?.strip_prefix('v')?)
}

/// Adónde se pregunta.
pub fn api_url() -> String {
    let repo = REPO_URL.trim_start_matches("https://github.com/");
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

/// La página de una versión, o la de todas.
pub fn release_url(v: Option<Version>) -> String {
    match v {
        Some(v) => format!("{REPO_URL}/releases/tag/v{v}"),
        None => format!("{REPO_URL}/releases"),
    }
}

/// La lista de sumas que lleva cada versión.
pub const SUMS: &str = "SHA256SUMS.txt";
/// Lo más que puede ocupar un instalador (hoy, unos 3 MB).
pub const MAX_SETUP: u64 = 64 * 1024 * 1024;

/// El instalador de `v`, como lo llama tools/installer.iss. `arch`: el de
/// `std::env::consts::ARCH`.
pub fn setup_name(v: Version, arch: &str) -> String {
    let arch = if arch == "aarch64" { "arm64" } else { "x64" };
    format!("brimsy-{v}-{arch}-setup.exe")
}

/// Un archivo de la versión `v`.
pub fn asset_url(v: Version, name: &str) -> String {
    format!("{REPO_URL}/releases/download/v{v}/{name}")
}

/// La suma de `name` en `SHA256SUMS.txt` (`<64 cifras>  <archivo>`).
pub fn sum_of(sums: &str, name: &str) -> Option<[u8; 32]> {
    let hex = sums.lines().find_map(|l| {
        let (sum, file) = l.trim().split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name).then_some(sum)
    })?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Lo que se recuerda entre arranques.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// La última versión que se puso en marcha aquí, para contar lo nuevo.
    #[serde(default)]
    pub ran: String,
    /// Cuándo se preguntó por última vez (segundos unix), haya ido bien o no.
    pub checked_at: i64,
    /// La última versión de la que ya se avisó en el notch.
    pub told: String,
}

/// Cuántos segundos faltan para volver a preguntar. Un reloj atrasado a mano
/// (la última vez queda en el futuro) no deja de preguntar para siempre.
pub fn next_check_s(now: i64, checked_at: i64) -> u64 {
    let since = now.saturating_sub(checked_at);
    if !(0..DAY_S).contains(&since) {
        return 0;
    }
    (DAY_S - since) as u64
}

/// Si `found` merece el aviso del notch: más nueva que esta y sin avisar aún.
pub fn should_tell(found: Version, current: &str, told: &str) -> bool {
    newer(found, current) && found.to_string() != told
}

/// Si `found` es más nueva que la de este exe.
pub fn newer(found: Version, current: &str) -> bool {
    Version::parse(current).is_some_and(|c| found > c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, page: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"{page}","draft":false,"prerelease":false,"name":"x","assets":[]}}"#)
    }

    fn page(tag: &str) -> String {
        format!("{REPO_URL}/releases/tag/{tag}")
    }

    #[test]
    fn a_release_of_ours_gives_its_version() {
        assert_eq!(parse_release(&release("v1.2.0", &page("v1.2.0"))), Some(Version(1, 2, 0)));
        let upper = page("v1.2.0").replace("brimsy", "Brimsy");
        assert_eq!(parse_release(&release("v1.2.0", &upper)), Some(Version(1, 2, 0)));
    }

    #[test]
    fn anything_odd_is_refused() {
        for page in [
            "https://github.com/someone/brimsy/releases/tag/v1.2.0",
            "https://github.com/LucasDelcloo/brimsy-evil/releases/tag/v1.2.0",
            "https://github.com.evil.example/LucasDelcloo/brimsy/releases",
            "http://github.com/LucasDelcloo/brimsy/releases",
            "",
        ] {
            assert_eq!(parse_release(&release("v1.2.0", page)), None, "{page}");
        }
        for tag in [
            "1.2.0",
            "v1.2",
            "v1.2.0.1",
            "v1.2.0-beta",
            "v+1.2.0",
            "v1..0",
            "v9999999.0.0",
            "v1.2.0 ",
        ] {
            assert_eq!(parse_release(&release(tag, &page(tag))), None, "{tag}");
        }
        let draft = release("v1.2.0", &page("v1.2.0")).replace("\"draft\":false", "\"draft\":true");
        assert_eq!(parse_release(&draft), None);
        let pre = release("v1.2.0", &page("v1.2.0")).replace("\"prerelease\":false", "\"prerelease\":true");
        assert_eq!(parse_release(&pre), None);
        assert_eq!(parse_release(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_release("<html>"), None);
        let huge = release("v1.2.0", &page("v1.2.0")) + &" ".repeat(MAX_JSON);
        assert_eq!(parse_release(&huge), None);
    }

    #[test]
    fn the_addresses_come_from_the_repository() {
        assert_eq!(api_url(), "https://api.github.com/repos/LucasDelcloo/brimsy/releases/latest");
        assert_eq!(release_url(Some(Version(1, 2, 0))), page("v1.2.0"));
        assert_eq!(release_url(None), format!("{REPO_URL}/releases"));
    }

    #[test]
    fn the_installer_is_the_one_for_this_pc() {
        let v = Version(1, 2, 0);
        assert_eq!(setup_name(v, "x86_64"), "brimsy-1.2.0-x64-setup.exe");
        assert_eq!(setup_name(v, "aarch64"), "brimsy-1.2.0-arm64-setup.exe");
        assert_eq!(asset_url(v, SUMS), format!("{REPO_URL}/releases/download/v1.2.0/SHA256SUMS.txt"));
    }

    #[test]
    fn a_checksum_is_read_only_when_it_is_whole() {
        let sum = "0a".repeat(32);
        let list = format!(
            "{}  other.exe\r\n{sum}  a.exe\r\n{sum} *b.exe\r\nabc  short.exe\r\n",
            "ff".repeat(32)
        );
        assert_eq!(sum_of(&list, "a.exe"), Some([10; 32]));
        assert_eq!(sum_of(&list, "b.exe"), Some([10; 32]));
        assert_eq!(sum_of(&list, "short.exe"), None);
        assert_eq!(sum_of(&list, "exe"), None);
        assert_eq!(sum_of(&format!("{}  c.exe", "é".repeat(32)), "c.exe"), None);
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer(Version(0, 10, 0), "0.9.0"));
        assert!(!newer(Version(0, 2, 0), "0.2.0"));
        assert!(!newer(Version(0, 1, 9), "0.2.0"));
        assert!(should_tell(Version(1, 0, 0), "0.2.0", ""));
        assert!(!should_tell(Version(1, 0, 0), "0.2.0", "1.0.0"), "ya se avisó");
        assert!(should_tell(Version(1, 0, 1), "0.2.0", "1.0.0"));
    }

    #[test]
    fn once_a_day_at_most() {
        assert_eq!(next_check_s(1_000_000, 0), 0, "nunca se miró");
        assert_eq!(next_check_s(1_000_000, 1_000_000), DAY_S as u64);
        assert_eq!(next_check_s(1_000_000 + 3600, 1_000_000), (DAY_S - 3600) as u64);
        assert_eq!(next_check_s(1_000_000 + DAY_S, 1_000_000), 0);
        assert_eq!(next_check_s(500, 1_000_000), 0, "reloj atrasado");
    }
}
