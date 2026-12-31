//! El centro de notificaciones, con `UserNotificationListener`. Solo se lee si
//! el usuario ya dejó a las apps leerlo en la configuración de Windows: aquí
//! nunca se pide. Los textos no van al log ni a disco.
//!
//! De cada aviso hay que preguntar a Windows dato por dato, y con muchos tarda:
//! se hace una vez, cuando llega, y luego solo se mira cuáles siguen.

use std::sync::{Mutex, MutexGuard, PoisonError};

use notchi_core::panels::{lines, one_line, Note, Notes};
use windows::core::HSTRING;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{NotificationKinds, UserNotification};

/// Los de la última lectura y los que han llegado después, el más nuevo
/// primero. Mientras vigila la campana, que los suelta al parar.
static KNOWN: Mutex<Option<Vec<Note>>> = Mutex::new(None);

fn known() -> MutexGuard<'static, Option<Vec<Note>>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Lo que se sabe sin preguntar a Windows, para enseñarlo ya.
pub fn at_once() -> Option<Notes> {
    known().clone().map(Notes::List)
}

pub fn forget() {
    *known() = None;
}

/// Los avisos `now` (su número y su hora). Los de `known` ya están leídos; los
/// demás los lee `read`.
fn renew<T>(now: Vec<(T, Option<(u32, i64)>)>, known: &[Note], read: impl Fn(&T) -> Option<Note>) -> Vec<Note> {
    let there = |id, at| known.iter().find(|n| n.id == id && n.at == at).cloned();
    let mut out: Vec<Note> = now
        .iter()
        .filter_map(|(n, key)| key.and_then(|(id, at)| there(id, at)).or_else(|| read(n)))
        .collect();
    out.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
    out
}

pub struct Reader(Option<UserNotificationListener>);

impl Reader {
    pub fn open() -> Self {
        Reader(UserNotificationListener::Current().ok())
    }

    /// `None` si esta vez no se pudo: no es lo mismo que no haber ninguno.
    pub fn read(&self) -> Option<Notes> {
        let Some(l) = &self.0 else { return Some(Notes::NoAccess) };
        if l.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
            forget();
            return Some(Notes::NoAccess);
        }
        let all = l.GetNotificationsAsync(NotificationKinds::Toast).ok()?.get().ok()?;
        let all = all.into_iter().map(|n| {
            let key = n.Id().ok().map(|id| (id, at(&n)));
            (n, key)
        });
        // Sin el cerrojo puesto: leer uno puede tardar, y el notch lo mira al abrir.
        let before = known().clone().unwrap_or_default();
        let out = renew(all.collect(), &before, note);
        *known() = Some(out.clone());
        Some(Notes::List(out))
    }

    /// Uno solo, recién llegado: no espera a que Windows ponga al día su lista.
    pub fn one(&self, id: u32) -> Option<Note> {
        let new = note(&self.0.as_ref()?.GetNotification(id).ok()?)?;
        if let Some(all) = known().as_mut().filter(|all| all.iter().all(|n| n.id != id)) {
            all.insert(0, new.clone());
        }
        Some(new)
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
        at: at(n),
    })
}

fn at(n: &UserNotification) -> i64 {
    n.CreationTime().map(|t| unix(t.UniversalTime)).unwrap_or(0).max(0)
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
    fn only_the_new_ones_are_read() {
        let made = |id: u32, at| Note {
            id,
            at,
            title: format!("{id} at {at}"),
            ..Default::default()
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let read = |n: &(u32, i64)| {
            asked.borrow_mut().push(n.0);
            Some(made(n.0, n.1))
        };
        let now = |all: &[(u32, i64)]| all.iter().map(|n| (*n, Some(*n))).collect::<Vec<_>>();
        let first = renew(now(&[(1, 10), (2, 20), (3, 30)]), &[], read);
        assert_eq!(first.iter().map(|n| n.id).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(asked.take(), [1, 2, 3]);
        // Uno se fue, otro llegó y otro usa un número de antes.
        let then = renew(now(&[(2, 20), (3, 35), (4, 40)]), &first, read);
        assert_eq!(then, [made(4, 40), made(3, 35), made(2, 20)]);
        assert_eq!(asked.take(), [3, 4]);
        // Del que no dice cuál es no se supone nada.
        renew(vec![((2, 20), None)], &then, read);
        assert_eq!(asked.take(), [2]);
    }

    #[test]
    fn a_reference_is_not_a_text() {
        assert!(is_reference("ms-resource:AppName"));
        assert!(!is_reference("Resources are low"));
    }
}
