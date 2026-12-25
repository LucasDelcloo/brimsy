//! El centro de notificaciones, con `UserNotificationListener`. Solo se lee si
//! el usuario ya dejó a las apps leerlo en la configuración de Windows: aquí
//! nunca se pide. Los textos no van al log ni a disco.

use notchi_core::panels::{lines, one_line, Note, Notes};
use windows::core::HSTRING;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{NotificationKinds, UserNotification};

pub struct Reader(Option<UserNotificationListener>);

impl Reader {
    pub fn open() -> Self {
        Reader(UserNotificationListener::Current().ok())
    }

    /// `None` si esta vez no se pudo: no es lo mismo que no haber ninguno.
    pub fn read(&self) -> Option<Notes> {
        let Some(l) = &self.0 else { return Some(Notes::NoAccess) };
        if l.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
            return Some(Notes::NoAccess);
        }
        let all = l.GetNotificationsAsync(NotificationKinds::Toast).ok()?.get().ok()?;
        let mut out: Vec<Note> = all.into_iter().filter_map(|n| note(&n)).collect();
        out.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
        Some(Notes::List(out))
    }

    /// De uno en uno: `ClearNotifications` falla en una app sin paquete, y se
    /// llevaría también los que llegaron después de leer.
    pub fn dismiss(&self, ids: &[u32]) -> Result<(), String> {
        let Some(l) = &self.0 else { return Ok(()) };
        let failed: Vec<_> = ids.iter().filter_map(|id| l.RemoveNotification(*id).err()).collect();
        match failed.first() {
            None => Ok(()),
            Some(e) => Err(format!(
                "{} of {} notifications stay ({:#010x})",
                failed.len(),
                ids.len(),
                e.code().0
            )),
        }
    }
}

/// Quita un aviso sin el panel abierto, en su hilo: contesta otro proceso.
pub fn dismiss_soon(id: u32) {
    let spawned = std::thread::Builder::new().name("notchi-note".into()).spawn(move || {
        let _com = crate::services::http::MtaGuard::new();
        if let Err(e) = Reader::open().dismiss(&[id]) {
            crate::pwarn!("notes: {e}");
        }
    });
    if let Err(e) = spawned {
        crate::pwarn!("notes: no thread to clear one ({e})");
    }
}

/// Cada dato por su cuenta: de una app que Windows no sabe describir se enseña
/// lo que haya.
fn note(n: &UserNotification) -> Option<Note> {
    let app = n.AppInfo().ok();
    let app_id = app
        .as_ref()
        .and_then(|a| a.AppUserModelId().ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    let name = app
        .and_then(|a| a.DisplayInfo().and_then(|d| d.DisplayName()).ok())
        .map(|s| s.to_string());
    let name = name
        .filter(|s| !s.trim().is_empty() && !is_reference(s))
        .unwrap_or_else(|| super::super::media::name_from_id(&app_id));
    let texts: Vec<String> = n
        .Notification()
        .and_then(|x| x.Visual())
        .and_then(|v| v.GetBinding(&HSTRING::from("ToastGeneric")))
        .and_then(|b| b.GetTextElements())
        .map(|l| l.into_iter().filter_map(|t| t.Text().ok()).map(|s| s.to_string()).collect())
        .unwrap_or_default();
    let mut texts = texts
        .iter()
        .filter(|s| !is_reference(s))
        .map(|s| one_line(s))
        .filter(|s| !s.is_empty());
    Some(Note {
        id: n.Id().ok()?,
        app_id,
        app: one_line(&name),
        title: texts.next().unwrap_or_default(),
        body: lines(texts),
        at: n.CreationTime().map(|t| unix(t.UniversalTime)).unwrap_or(0).max(0),
    })
}

/// Un texto que es una referencia a los de su app, no el texto.
fn is_reference(s: &str) -> bool {
    s.trim_start().to_ascii_lowercase().starts_with("ms-resource:")
}

/// De los pasos de 100 ns desde 1601 a segundos Unix.
fn unix(ticks: i64) -> i64 {
    ticks / 10_000_000 - 11_644_473_600
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_time_is_unix_time_later() {
        assert_eq!(unix(116_444_736_000_000_000), 0);
        assert_eq!(unix(116_444_736_000_000_000 + 25_000_000), 2);
    }

    #[test]
    fn a_reference_is_not_a_text() {
        assert!(is_reference("ms-resource:AppName"));
        assert!(!is_reference("Resources are low"));
    }
}
