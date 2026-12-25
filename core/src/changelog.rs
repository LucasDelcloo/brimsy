//! Las novedades de una versión, leídas de `CHANGELOG.md`.

use crate::update::Version;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// `None` en una compilación que aún no tiene número.
    pub version: Option<Version>,
    /// Los apartados ("New", "Better", "Fixed"), con sus puntos.
    pub parts: Vec<(String, Vec<String>)>,
}

/// Las de lo más nuevo: lo primero del archivo que diga algo.
pub fn newest(text: &str) -> Option<News> {
    let mut found: Option<News> = None;
    for l in text.lines() {
        if let Some(title) = l.strip_prefix("## ") {
            if found.as_ref().is_some_and(|n| !n.parts.is_empty()) {
                break;
            }
            found = Some(News {
                version: Version::parse(title.trim()),
                parts: Vec::new(),
            });
        } else if let Some(n) = found.as_mut() {
            if let Some(part) = l.strip_prefix("### ") {
                n.parts.push((part.trim().to_string(), Vec::new()));
            } else if let (Some(item), Some(part)) = (l.strip_prefix("- "), n.parts.last_mut()) {
                part.1.push(plain(item));
            }
        }
    }
    let mut n = found?;
    n.parts.retain(|p| !p.1.is_empty());
    (!n.parts.is_empty()).then_some(n)
}

/// Sin las marcas de Markdown: `[texto](dirección)` queda en su texto.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('[') {
        let link = rest[at + 1..]
            .split_once("](")
            .and_then(|(text, after)| Some((text, after.split_once(')')?.1)));
        out.push_str(&rest[..at]);
        match link {
            Some((text, after)) => {
                out.push_str(text);
                rest = after;
            }
            None => {
                out.push('[');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out.replace(['`', '*'], "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_is_read_without_its_marks() {
        let n = newest("# Changelog\n\nIntro.\n\n## Unreleased\n\n## 1.2.0\n\nOn [X](https://x).\n\n### New\n- A [link](https://a) and `code`.\n- B [x]\n\n### Fixed\n\n## 1.1.0\n### New\n- Old\n").unwrap();
        assert_eq!(n.version, Some(Version(1, 2, 0)));
        assert_eq!(n.parts, [("New".to_string(), vec!["A link and code.".to_string(), "B [x]".into()])]);
        assert_eq!(newest("# Changelog\n"), None);
    }

    #[test]
    fn ours_has_something_to_tell() {
        let n = newest(include_str!("../../CHANGELOG.md")).unwrap();
        // Una versión pequeña trae una sola cosa.
        assert!(n.parts.iter().any(|p| p.1.iter().any(|item| item.len() > 20)));
    }
}
