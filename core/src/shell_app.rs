//! Las apps de la carpeta "Aplicaciones" de Windows (las de la Tienda
//! también, D131): no tienen ruta de archivo, se abren con
//! `shell:AppsFolder\<id>`. El Shelf las guarda así cuando se arrastran desde
//! el menú Inicio.

/// Lo que va delante del id de una app de la carpeta "Aplicaciones".
pub const APPS_FOLDER: &str = "shell:AppsFolder\\";

/// Si `path` es una app de la carpeta "Aplicaciones" (`shell:AppsFolder\id`).
pub fn is_shell_app(path: &str) -> bool {
    path.len() > APPS_FOLDER.len() && path.get(..APPS_FOLDER.len()).is_some_and(|p| p.eq_ignore_ascii_case(APPS_FOLDER))
}

/// Con qué se pide el icono de la app `id`, y con qué se abre; nada si no se
/// sabe cuál es. Algunos programas dan como id la ruta de su `.exe`.
pub fn key(id: &str) -> String {
    match id {
        "" => String::new(),
        id if id.get(1..3) == Some(":\\") => id.to_string(),
        id => format!("{APPS_FOLDER}{id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_of_an_app_is_asked_by_its_folder_and_id() {
        assert_eq!(key("Chrome"), r"shell:AppsFolder\Chrome");
        assert_eq!(key(""), "");
        assert_eq!(key(r"C:\Music\player.exe"), r"C:\Music\player.exe");
    }

    #[test]
    fn only_a_shell_apps_folder_path_with_an_id_is_a_shell_app() {
        assert!(is_shell_app(r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        assert!(is_shell_app(r"SHELL:appsfolder\x"));
        assert!(!is_shell_app(r"shell:AppsFolder\"));
        assert!(!is_shell_app(r"C:\x.exe"));
    }
}
