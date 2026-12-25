//! General > Comportamiento: cómo se abre el notch, qué hacen el ratón y el
//! teclado, y lo que es del sistema. En tres grupos con su rótulo, para que no
//! sea una lista larga sin orden.

use super::*;
use notchi_core::i18n::{choice_index, from_choice, Lang};
use notchi_core::settings::{HoverClose, HoverOpen, RightClick};
use notchi_core::shortcuts::Action;
use notchi_core::step_aside::{Reach, Trigger};

/// Las dos listas de "Apartar el notch", una al lado de la otra. En una fila
/// estrecha van más juntas y con los botones del ratón en corto.
const ASIDE_W: f32 = 2.0 * SEGMENTED_W + 8.0;
const ASIDE_NARROW_W: f32 = 216.0;
const NARROW_ROW: f32 = 500.0;

pub(super) fn general(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    opening(ui, ctl, p, s);
    input(ui, ctl, p, s);
    system(ui, ctl, p, s);
}

fn opening(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Apertura", "Opening"));
    let more = [t!("«Al instante» no espera, y el notch crece más deprisa. Las demás esperan un momento, para que no se abra cuando el puntero solo pasa por arriba. Con «Solo clic», el puntero no lo abre.", "Instant does not wait, and the notch grows faster. The others wait a moment, so it does not open when the pointer only passes along the top. With Click only, the pointer never opens it.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 3], &more);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Abrir el notch", "Open the notch"),
        Some(t!("Al llegar el puntero", "As the pointer arrives")),
        SEGMENTED_W,
        ctl.c(),
    );
    const HOVER: [HoverOpen; 5] = [
        HoverOpen::Instant,
        HoverOpen::Fast,
        HoverOpen::Normal,
        HoverOpen::Slow,
        HoverOpen::ClickOnly,
    ];
    let at = HOVER.iter().position(|h| *h == s.hover).unwrap_or(2);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.hover"),
        slot,
        &[
            t!("Al instante", "Instant"),
            t!("Rápido", "Fast"),
            t!("Normal", "Normal"),
            t!("Lento", "Slow"),
            t!("Solo clic", "Click only"),
        ],
        at,
    ) {
        s.hover = HOVER[i];
    }
    let slot = row(
        ui,
        rows[1],
        None,
        t!("Cerrar el notch", "Close the notch"),
        Some(t!("Al irse el puntero", "When the pointer leaves it")),
        SEGMENTED_W,
        ctl.c(),
    );
    const CLOSE: [HoverClose; 4] = [HoverClose::Instant, HoverClose::Fast, HoverClose::Normal, HoverClose::Slow];
    let at = CLOSE.iter().position(|h| *h == s.hover_close).unwrap_or(2);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.hover_close"),
        slot,
        &[
            t!("Al instante", "Instant"),
            t!("Rápido", "Fast"),
            t!("Normal", "Normal"),
            t!("Lento", "Slow"),
        ],
        at,
    ) {
        s.hover_close = CLOSE[i];
    }
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.lift",
        None,
        t!("Elevar al pasar", "Lift on hover"),
        Some(t!("Crece un poco bajo el puntero", "Grows a little under the pointer")),
        &mut s.lift_on_hover,
    );
}

fn input(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Ratón y teclado", "Mouse and keys"));
    // Qué hace el clic derecho sobre el notch (D135).
    let more = [
        t!("Minimalista: el notch cerrado queda en una raya fina, y otro clic derecho lo devuelve. Otra pantalla: se va al monitor siguiente; con uno solo no hace nada.", "Minimal: the closed notch becomes a thin line, and another right-click brings it back. Next display: it moves to the next monitor; with only one it does nothing."),
    ];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
    let slot = row(
        ui,
        rows[0],
        None,
        t!("Clic derecho", "Right-click"),
        Some(t!("Al hacerlo sobre el notch", "What it does on the notch")),
        SEGMENTED_W,
        ctl.c(),
    );
    const CLICKS: [RightClick; 2] = [RightClick::Minimal, RightClick::NextMonitor];
    let at = CLICKS.iter().position(|c| *c == s.right_click).unwrap_or(0);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.right_click"),
        slot,
        &[t!("Minimalista", "Minimal"), t!("Otra pantalla", "Next display")],
        at,
    ) {
        s.right_click = CLICKS[i];
    }
    shortcuts::take_recorded(ctl, s);
    aside(ui, ctl, p, s, "general");
}

/// Lo que hay que saber de apartar el notch, para quien despliegue su fila.
fn aside_help() -> &'static str {
    t!(
        "Al mantener, los clics llegan a lo que hay debajo. Una tecla cuenta con el puntero junto al notch, y un botón lateral si se pulsa sobre él. Al soltar, vuelve en cuanto el puntero deja su sitio.",
        "While you hold, clicks reach what is underneath. A key counts while the pointer is near the notch, a side button when you press it on the notch. Once you let go, it returns as soon as the pointer leaves its place."
    )
}

fn lock_help() -> &'static str {
    t!(
        "Fijado, el notch se aparta solo en cuanto el puntero se acerca, y vuelve cuando se aleja. El botón se pulsa sobre el notch, y para soltarlo, en el mismo sitio; las teclas valen siempre. También está en el menú del icono de la bandeja. Al volver a arrancar queda suelto.",
        "Locked, the notch moves aside by itself as soon as the pointer comes close, and returns once it is gone. Press the button on the notch, and in the same place to unlock it; the keys work anywhere. It is in the menu of the tray icon too. After a restart it is unlocked."
    )
}

/// Apartar el notch: mientras se mantiene algo, o fijado. También sale en
/// Atajos; `place` separa los ids de los dos sitios.
pub(super) fn aside(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, place: &str) {
    p.header(ui, ctl, t!("Apartarlo", "Out of the way"));
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 4], &[aside_help(), lock_help()]);
    aside_hold(ui, ctl, rows[0], s, place);
    let slot = row(
        ui,
        rows[1],
        None,
        t!("Fijarlo apartado", "Lock it aside"),
        Some(t!(
            "Una vez para fijarlo, otra para soltarlo",
            "Press once to lock, again to unlock"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    const LOCKS: [Trigger; 3] = [Trigger::Off, Trigger::Back, Trigger::Forward];
    let at = LOCKS.iter().position(|t| *t == s.aside.lock_trigger()).unwrap_or(0);
    let names = [
        t!("Nada", "Off"),
        t!("Ratón: atrás", "Mouse back"),
        t!("Ratón: adelante", "Mouse forward"),
    ];
    if let Some(i) = dropdown(ui, ctl, wid(&format!("set.aside.lock.{place}")), slot, &names, at) {
        s.aside.set_lock(LOCKS[i]);
    }
    shortcuts::key_row(
        ui,
        ctl,
        rows[2],
        Action::Aside,
        place,
        None,
        t!("Fijarlo con el teclado", "Lock it with the keyboard"),
        Some(t!("Vale en cualquier sitio", "Works anywhere")),
        s,
    );
    // Sin nada que lo fije, la distancia no dice nada.
    ctl.enable(ui, s.aside.lock_button() != 0 || s.shortcuts.get(Action::Aside).is_some());
    let slot = row(
        ui,
        rows[3],
        None,
        t!("Se aparta desde", "Moves aside from"),
        Some(t!(
            "Lo cerca que llega el puntero, fijado",
            "How close the pointer gets while locked"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    let names = [
        t!("Al tocarlo", "On the notch"),
        t!("Cerca", "Close by"),
        t!("Normal", "Normal"),
        t!("Lejos", "Far away"),
    ];
    let at = Reach::ALL.iter().position(|r| *r == s.aside.reach).unwrap_or(2);
    if let Some(i) = dropdown(ui, ctl, wid(&format!("set.aside.reach.{place}")), slot, &names, at) {
        s.aside.reach = Reach::ALL[i];
    }
    ctl.enable(ui, true);
}

/// Con qué se aparta mientras se mantiene pulsado: dos a la vez.
fn aside_hold(ui: &mut Ui, ctl: &mut Ctl, r: Rect, s: &mut Settings, place: &str) {
    let narrow = r.w < NARROW_ROW;
    let labels = Trigger::ALL.map(|k| match k {
        Trigger::Off => t!("Nada", "Off"),
        Trigger::Shift => t!("Mayús", "Shift"),
        Trigger::Ctrl => "Ctrl",
        Trigger::Alt => "Alt",
        Trigger::Back if narrow => t!("Atrás", "Back"),
        Trigger::Forward if narrow => t!("Adelante", "Forward"),
        Trigger::Back => t!("Ratón: atrás", "Mouse back"),
        Trigger::Forward => t!("Ratón: adelante", "Mouse forward"),
    });
    let title = t!("Apartar el notch", "Move notch aside");
    let sub = t!("Mientras se mantiene", "While you hold");
    let slot = row(
        ui,
        r,
        None,
        title,
        Some(sub),
        if narrow { ASIDE_NARROW_W } else { ASIDE_W },
        ctl.c(),
    );
    let half = (slot.w - 8.0) / 2.0;
    for (x, key, second) in [(slot.x, "set.aside.first", false), (slot.right() - half, "set.aside.second", true)] {
        let now = if second { s.aside.second } else { s.aside.first };
        let at = Trigger::ALL.iter().position(|t| *t == now).unwrap_or(0);
        if let Some(i) = dropdown(
            ui,
            ctl,
            wid(&format!("{key}.{place}")),
            Rect::new(x, slot.y, half, slot.h),
            &labels,
            at,
        ) {
            s.aside.set_hold(second, Trigger::ALL[i]);
        }
    }
}

fn system(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.header(ui, ctl, t!("Sistema", "System"));
    let rows = p.card(ui, ctl, &[RowKind::TwoLine; 2]);
    switch_row(
        ui,
        ctl,
        rows[0],
        "set.autostart",
        None,
        t!("Iniciar con Windows", "Start with Windows"),
        Some(t!("Listo en cuanto inicia sesión", "Ready as soon as you sign in")),
        &mut s.autostart,
    );
    // El idioma de la interfaz (D147): "Sistema" sigue a Rusty Files o a
    // Windows; los nombres de los idiomas van en su propio idioma.
    let sub = t!(
        "Sistema: el de Rusty Files o el de Windows",
        "System: the one Rusty Files or Windows uses"
    );
    let slot = row(ui, rows[1], None, t!("Idioma", "Language"), Some(sub), SEGMENTED_W, ctl.c());
    let system = notchi_core::tf!("Sistema ({})", "System ({})", crate::language::system().native_name());
    let mut names = vec![system.as_str()];
    names.extend(Lang::ALL.map(Lang::native_name));
    let at = choice_index(s.language_chosen, s.language);
    if let Some(i) = dropdown(ui, ctl, wid("set.language"), slot, &names, at) {
        (s.language_chosen, s.language) = from_choice(i, s.language);
    }
}
