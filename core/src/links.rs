//! Las direcciones del proyecto, en un solo sitio: si el repositorio cambia de
//! nombre, se cambian aquí.

pub const REPO_URL: &str = "https://github.com/LucasDelcloo/brimsy";
pub const ISSUES_URL: &str = "https://github.com/LucasDelcloo/brimsy/issues";
pub const SITE_URL: &str = "https://lucasdelcloo.github.io/brimsy/";
/// El formulario de una idea.
pub const IDEA_URL: &str = "https://github.com/LucasDelcloo/brimsy/issues/new?template=idea.yml";
/// Lo que cambió en cada versión.
pub const CHANGELOG_URL: &str = "https://github.com/LucasDelcloo/brimsy/blob/main/CHANGELOG.md";
/// El programa del que viene Brimsy.
pub const UPSTREAM_URL: &str = "https://github.com/NiAlCa/notchi";

/// El formulario de un fallo (`.github/ISSUE_TEMPLATE/bug.yml`) con la versión
/// y el Windows ya puestos: se ven, y se cambian, antes de enviarlo.
pub fn bug_url(version: &str, build: Option<u32>, arch: &str) -> String {
    let arch = if arch == "aarch64" { "ARM64" } else { "x64" };
    let windows = build.map_or(String::new(), |b| format!("&windows=build%20{b}%2C%20{arch}"));
    format!("{ISSUES_URL}/new?template=bug.yml&version={version}{windows}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_live_in_the_repository() {
        assert!(ISSUES_URL.starts_with(REPO_URL));
        assert!(CHANGELOG_URL.starts_with(REPO_URL));
        assert!(IDEA_URL.starts_with(ISSUES_URL));
    }

    #[test]
    fn a_problem_brings_its_version() {
        let all = bug_url("1.2.3", Some(26100), "x86_64");
        assert!(all.ends_with("/issues/new?template=bug.yml&version=1.2.3&windows=build%2026100%2C%20x64"));
        assert!(bug_url("1.2.3", None, "aarch64").ends_with("&version=1.2.3"));
    }

    #[test]
    fn the_forms_are_in_the_repository() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/ISSUE_TEMPLATE");
        let bug = std::fs::read_to_string(dir.join("bug.yml")).unwrap();
        assert!(bug.contains("id: version") && bug.contains("id: windows"));
        assert!(dir.join("idea.yml").is_file());
    }
}
