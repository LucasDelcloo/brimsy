//! Las direcciones del proyecto, en un solo sitio: si el repositorio cambia de
//! nombre, se cambian aquí.

pub const REPO_URL: &str = "https://github.com/LucasDelcloo/brimsy";
pub const ISSUES_URL: &str = "https://github.com/LucasDelcloo/brimsy/issues";
/// El programa del que viene Brimsy.
pub const UPSTREAM_URL: &str = "https://github.com/NiAlCa/notchi";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_live_in_the_repository() {
        assert!(ISSUES_URL.starts_with(REPO_URL));
    }
}
