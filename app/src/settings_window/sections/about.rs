//! Acerca de: el programa y su versión, ayuda, las carpetas y los créditos.

use super::*;
use crate::gfx::{Image, ImageData};
use notchi_core::links::{bug_url, CHANGELOG_URL, IDEA_URL, REPO_URL, SITE_URL, UPSTREAM_URL};

/// Alto de la tarjeta del programa y lado del icono (dp).
const HERO_H: f32 = 88.0;
const HERO_ICON: f32 = 48.0;
/// El icono se pide al doble, para que no se vea borroso al 200 %.
const ICON_PX: i32 = 96;
/// Lo que ocupa la versión a la derecha.
const VERSION_W: f32 = 100.0;

pub(super) fn about(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    hero(ui, ctl, p);
    updates::updates(ui, ctl, p, s);
}

/// La visita guiada, dónde se encuentra el proyecto, las carpetas y los
/// créditos.
pub(super) fn help(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) {
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    let title = t!("Visita guiada", "Take the tour");
    let sub = t!(
        "Practique lo básico en el notch, en dos minutos",
        "Practise the basics in the notch, in two minutes"
    );
    // Sigue en el notch, no fuera.
    let end = Icon::ChevronRight;
    if link_row(ui, ctl, wid("set.about.tour"), rows[0], Icon::Face, title, Some(sub), end) {
        crate::app::tour::ask();
    }
    let title = t!("Página web", "Website");
    if open_row(
        ui,
        ctl,
        rows[1],
        "set.about.web",
        Icon::Globe,
        title,
        "lucasdelcloo.github.io/brimsy",
    ) {
        open_web(SITE_URL);
    }

    p.header(ui, ctl, "GitHub");
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 4]);
    let title = t!("Dele una estrella", "Give it a star");
    let sub = t!("Así otros encuentran Brimsy", "It helps others find Brimsy");
    if open_row(ui, ctl, rows[0], "set.about.star", Icon::Star, title, sub) {
        open_web(REPO_URL);
    }
    let title = t!("Informar de un problema", "Report a problem");
    let sub = t!(
        "Su versión y su Windows ya van puestos; lo ve todo antes de enviarlo",
        "Your version and Windows are filled in, you see it all before you send it"
    );
    if open_row(ui, ctl, rows[1], "set.about.issue", Icon::Report, title, sub) {
        let build = crate::window::windows_build();
        open_web(bug_url(env!("CARGO_PKG_VERSION"), build, std::env::consts::ARCH));
    }
    let title = t!("Proponer una idea", "Suggest something");
    let sub = t!("Lo que echa en falta, o iría mejor", "What you miss, or what could be better");
    if open_row(ui, ctl, rows[2], "set.about.idea", Icon::Sparkle, title, sub) {
        open_web(IDEA_URL);
    }
    let title = t!("Notas de las versiones", "Release notes");
    let sub = t!("Lo de cada versión, en inglés, en GitHub", "Every version, on GitHub");
    if open_row(ui, ctl, rows[3], "set.about.notes", Icon::Notes, title, sub) {
        open_web(CHANGELOG_URL);
    }

    p.header(ui, ctl, t!("Archivos", "Files"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    let title = t!("Carpeta de datos", "Data folder");
    let sub = t!("Sus ajustes y lo que guarda", "Your settings and saved data");
    if open_row(ui, ctl, rows[0], "set.about.data", Icon::Folder, title, sub) {
        crate::shell::open(&crate::paths::data_dir().to_string_lossy());
    }
    let title = t!("Carpeta de registros", "Logs folder");
    let sub = t!("Para buscar la causa de un fallo", "For finding out what went wrong");
    if open_row(ui, ctl, rows[1], "set.about.log", Icon::Terminal, title, sub) {
        crate::shell::open(&crate::paths::cache_dir().to_string_lossy());
    }

    p.header(ui, ctl, t!("Créditos", "Credits"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 3]);
    let title = t!("Basado en Notchi", "Built on Notchi");
    let sub = t!("De NiAlCa, con licencia MIT", "By NiAlCa, MIT license");
    if open_row(ui, ctl, rows[0], "set.about.upstream", Icon::Heart, title, sub) {
        open_web(UPSTREAM_URL);
    }
    let title = t!("Licencia", "License");
    let sub = t!("Brimsy es libre, bajo MIT", "Brimsy is free under MIT");
    if open_row(ui, ctl, rows[1], "set.about.licenses", Icon::Scales, title, sub) {
        open_file("LICENSE.txt", "LICENSE");
    }
    let title = t!("Licencias de terceros", "Third-party licenses");
    let sub = t!("Las bibliotecas que lleva dentro", "The libraries inside Brimsy");
    if open_row(ui, ctl, rows[2], "set.about.third_party", Icon::Zip, title, sub) {
        open_file("THIRD-PARTY-LICENSES.txt", "THIRD-PARTY-LICENSES.txt");
    }
}

/// El icono, el nombre y la versión, sin nada que pulsar.
fn hero(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) {
    let c = ctl.c();
    let r = p.free_card(ui, ctl, HERO_H);
    let version = notchi_core::tf!("Versión {}", "Version {}", env!("CARGO_PKG_VERSION"));
    let about = t!("Un notch vivo para Windows", "A live notch for Windows");
    crate::settings_window::search::note("Brimsy", Some(&version), r);
    let mut x = r.x + 20.0;
    if let Some(img) = program_icon() {
        ui.c.image(&img, Rect::new(x, r.center().y - HERO_ICON / 2.0, HERO_ICON, HERO_ICON), 0.0);
        x += HERO_ICON + 16.0;
    }
    let right = Rect::new(r.right() - 18.0 - VERSION_W, r.y, VERSION_W, r.h);
    let w = (right.x - x - 8.0).max(40.0);
    let name = TextStyle::new(20.0).weight(Weight::Semibold).color(c.text);
    ui.c.text("Brimsy", Rect::new(x, r.center().y - 23.0, w, 28.0), &name);
    let small = TextStyle::new(12.0).color(c.text2);
    ui.c.text(about, Rect::new(x, r.center().y + 7.0, w, 18.0), &small);
    value_text(ui, right, &version, c);
}

/// Una fila que abre algo fuera de Brimsy; si se pulsó.
fn open_row(ui: &mut Ui, ctl: &mut Ctl, r: Rect, key: &str, icon: Icon, title: &str, sub: &str) -> bool {
    link_row(ui, ctl, wid(key), r, icon, title, Some(sub), Icon::Open)
}

/// El icono del exe (recurso 1), dibujado una vez en una imagen.
fn program_icon() -> Option<Image> {
    thread_local! {
        static ICON: Option<Image> = load_icon();
    }
    ICON.with(Clone::clone)
}

fn load_icon() -> Option<Image> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, LoadImageW, DI_NORMAL, HICON, IMAGE_ICON, LR_DEFAULTCOLOR};
    unsafe {
        let exe = GetModuleHandleW(None).ok()?;
        let icon = LoadImageW(exe, PCWSTR(1 as _), IMAGE_ICON, ICON_PX, ICON_PX, LR_DEFAULTCOLOR).ok()?;
        let icon = HICON(icon.0);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = ICON_PX;
        // Negativo: las filas de arriba abajo, como las quiere `ImageData`.
        info.bmiHeader.biHeight = -ICON_PX;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let pixels = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .ok()
            .and_then(|bmp| {
                let old = SelectObject(dc, bmp);
                // Sobre ceros (transparente), lo que queda ya va premultiplicado.
                let drawn = DrawIconEx(dc, 0, 0, icon, ICON_PX, ICON_PX, 0, None, DI_NORMAL).is_ok();
                let n = (ICON_PX * ICON_PX * 4) as usize;
                let pixels = (drawn && !bits.is_null()).then(|| std::slice::from_raw_parts(bits as *const u8, n).to_vec());
                SelectObject(dc, old);
                let _ = DeleteObject(bmp);
                pixels
            });
        let _ = DeleteDC(dc);
        let _ = DestroyIcon(icon);
        Some(ImageData::new(ICON_PX as u32, ICON_PX as u32, pixels?))
    }
}

/// Abre una dirección del proyecto en el navegador. `shell::open` solo acepta
/// rutas, a propósito; aquí las direcciones son las de `links`.
pub(super) fn open_web(url: impl Into<String>) {
    let url = url.into();
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // En su hilo: el navegador puede tardar en arrancar.
    let spawned = std::thread::Builder::new().name("notchi-web".into()).spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let r = ShellExecuteW(None, w!("open"), &HSTRING::from(url.as_str()), None, None, SW_SHOWNORMAL);
        if (r.0 as isize) <= 32 {
            crate::pwarn!("about: open failed ({})", r.0 as isize);
        }
        if com {
            CoUninitialize();
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("about: open thread failed to start: {e}");
    }
}

/// Un texto que acompaña al programa: junto al exe (instalador y complemento)
/// o en la raíz del repositorio.
fn open_file(by_exe: &str, in_repo: &str) {
    if let Some(path) = shipped(by_exe, in_repo) {
        crate::shell::open(&path.to_string_lossy());
    }
}

fn shipped(by_exe: &str, in_repo: &str) -> Option<std::path::PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(by_exe)));
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(|d| d.join(in_repo));
    [beside, repo].into_iter().flatten().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_license_texts_are_found_in_the_repository() {
        assert!(shipped("LICENSE.txt", "LICENSE").is_some());
        assert!(shipped("THIRD-PARTY-LICENSES.txt", "THIRD-PARTY-LICENSES.txt").is_some());
    }
}
