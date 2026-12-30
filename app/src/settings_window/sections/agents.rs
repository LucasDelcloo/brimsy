//! Los ayudantes de IA: a cuáles se conecta Brimsy, de qué avisan y cómo los
//! acompaña la mascota.

use super::super::controls::link_button;
use super::*;
use notchi_core::settings_layout::{ROW_GAP, ROW_H, ROW_H2};

/// Lo que se elige de un ayudante conectado: su mascota y sus sesiones.
fn more_of(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings, h: notchi_core::agent_hooks::Helper) {
    use notchi_core::seats::SessionNames::{self, *};
    let mut kinds = vec![RowKind::TwoLine];
    let mut more = vec![t!("El nombre es el de la carpeta. Si dos sesiones comparten carpeta, son las primeras palabras de su título, o un número. Sale en la página y en los avisos.", "The name is the folder's. When two sessions share a folder, it is the first words of their title, or a number. It shows on the page and in notices.")];
    if s.mascot {
        kinds = vec![RowKind::TwoLine; 3];
        more = vec!["", "", more[0]];
    }
    let rows = p.card_told(ui, ctl, &kinds, &more);
    if let [mine, figures, _] = rows.as_slice() {
        const LOOK_W: f32 = 48.0;
        const BUTTON_W: f32 = 116.0;
        let title = t!("Su mascota", "Its mascot");
        let sub = t!("Cuál es, su color y su nombre", "Which one, its color and its name");
        let slot = row(ui, *mine, None, title, Some(sub), LOOK_W + 12.0 + BUTTON_W, ctl.c());
        let mine = s.mascot_look(Some(h.into()));
        let r = Rect::new(slot.right() - BUTTON_W - 12.0 - LOOK_W, slot.center().y - 15.0, LOOK_W, 30.0);
        // Sin fondo negro: sobre los ajustes claros, con tinta oscura, como en
        // el notch claro.
        use notchi_core::look;
        let ink = if ctl.c().window.r > 0.5 { look::LIGHT } else { look::CLASSIC };
        let before = ui.c.swap_look(ink);
        crate::mascot::draw_look(ui, r, notchi_core::mascot::Pose::awake(), mine.kind, mine.tint);
        ui.c.swap_look(before);
        let button = Rect::new(slot.right() - BUTTON_W, slot.y, BUTTON_W, slot.h);
        let id = wid_n("set.agents.mascot", h as u64);
        if link_button(ui, ctl, id, button, t!("Personalizar", "Personalize")) {
            super::mascots::choose_for(h.into());
            ctl.go = Some(super::super::Section::Mascot);
        }
        let title = t!("Otra figura para cada sesión", "A different figure for each session");
        let sub = t!("El color sigue siendo el del ayudante", "The colour stays the helper's");
        let on = &mut s.agent_sessions.figures;
        switch_row(ui, ctl, *figures, "set.agents.figures", None, title, Some(sub), on);
    }
    let names = &mut s.agent_sessions.names;
    let slot = row(
        ui,
        rows[rows.len() - 1],
        None,
        t!("Nombres de las sesiones", "Session names"),
        Some(match names {
            Auto => t!("Con varias del mismo ayudante", "With several of the same helper"),
            Always => t!("También con una sola", "With just one as well"),
            Never => t!("Solo el ayudante", "Only the helper"),
        }),
        SEGMENTED_W,
        ctl.c(),
    );
    const NAMES: [SessionNames; 3] = [Auto, Always, Never];
    let at = NAMES.iter().position(|v| v == names).unwrap_or(0);
    let labels = [t!("Automático", "Automatic"), t!("Siempre", "Always"), t!("Nunca", "Never")];
    if let Some(i) = segmented(ui, ctl, wid("set.agents.names"), slot, &labels, at) {
        *names = NAMES[i];
    }
    p.note(
        ui,
        ctl,
        t!(
            "Lo de las sesiones vale para todos sus ayudantes.",
            "What you choose for sessions counts for all your helpers."
        ),
    );
    // La nota no se pega al ayudante siguiente.
    p.y += 8.0;
}

/// Conectar los ayudantes de IA: Claude Code y los demás que haya en este PC.
fn agent_links(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::agent_hooks::Helper;
    let found = crate::agent_link::found();
    let shown = |h: &Helper| *h == Helper::Claude || found.get(*h) || s.agent_links.get(*h);
    let shown: Vec<Helper> = Helper::ALL.into_iter().filter(shown).collect();
    // Estos no lanzan un hook nuevo hasta que se aprueba allí.
    let approve = |h: Helper, on: bool| {
        let how = match h {
            Helper::Codex => t!("Apruébelo una vez en Codex, con /hooks", "Approve it once in Codex, with /hooks"),
            Helper::Hermes => t!(
                "Abra Hermes una vez en un terminal y acéptelo",
                "Open Hermes once in a terminal and accept it"
            ),
            _ => return None,
        };
        on.then_some(how)
    };
    let ids: Vec<_> = shown.iter().map(|h| wid_n("set.agents.more", *h as u64)).collect();
    for (i, (h, id)) in shown.into_iter().zip(ids.iter().copied()).enumerate() {
        // Seguidas, como las filas de una tarjeta.
        if i > 0 {
            p.y -= CARD_GAP - ROW_GAP;
        }
        let sub = approve(h, s.agent_links.get(h));
        let head = p.free_card(ui, ctl, if sub.is_some() { ROW_H2 } else { ROW_H });
        let open = ctl.fold_switch(ui, id, &ids, head, h.name(), sub, s.agent_links.at(h));
        if s.agent_links.get(h) {
            p.under(ui, ctl, (id, head, open), INDENT, |ui, ctl, p| more_of(ui, ctl, p, s, h));
        }
    }
    p.note(
        ui,
        ctl,
        t!(
            "Añade unas líneas a los ajustes de cada uno, y las quita al apagarlo. Brimsy solo usa la clase de paso y el nombre de la carpeta; el resto lo descarta.",
            "Adds a few lines to the settings of each one, and removes them when you turn it off. Brimsy only uses the kind of step and the folder's name, and drops the rest."
        ),
    );
}

/// Con varios trabajando a la vez: todos, el último, o uno por delante.
fn agents_at_once(
    ui: &mut Ui,
    ctl: &mut Ctl,
    r: Rect,
    several: &mut notchi_core::settings::Several,
    links: &notchi_core::agent_hooks::Links,
    tools: &[notchi_core::settings::CustomHelper],
) {
    use notchi_core::agent::Who;
    use notchi_core::agent_hooks::Helper;
    use notchi_core::settings::{CustomHelper, Several};
    let first = |h: &Helper| links.get(*h) || *several == Several::First(*h);
    let firsts = Helper::ALL.into_iter().filter(first).map(Several::First);
    let tool = |c: &CustomHelper| match c.who() {
        Who::Own(key) => (c.on || *several == Several::FirstOwn(key)).then_some(Several::FirstOwn(key)),
        Who::Built(_) => None,
    };
    let own = tools.iter().filter_map(tool);
    let choices: Vec<Several> = [Several::Together, Several::Latest].into_iter().chain(firsts).chain(own).collect();
    let labels: Vec<String> = choices
        .iter()
        .map(|c| match c {
            Several::Together => t!("Uno al lado del otro", "Side by side").to_string(),
            Several::Latest => t!("Solo el último", "Only the latest").to_string(),
            Several::First(h) => notchi_core::tf!("Primero {}", "{} first", h.name()),
            Several::FirstOwn(key) => {
                let name = tools
                    .iter()
                    .find(|c| c.who() == Who::Own(*key))
                    .map_or("", CustomHelper::shown_name);
                notchi_core::tf!("Primero {}", "{} first", name)
            }
        })
        .collect();
    let sub = match several {
        Several::Together => t!("Una mascota por cada uno, hasta tres", "A mascot for each, up to three"),
        Several::Latest => t!("El último al que le pidió algo", "The one you last asked something"),
        Several::First(_) | Several::FirstOwn(_) => {
            t!("Los demás, cuando ese no trabaja", "The others only while it isn't working")
        }
    };
    let slot = row(
        ui,
        r,
        None,
        t!("Varios a la vez", "Several at once"),
        Some(sub),
        SEGMENTED_W,
        ctl.c(),
    );
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let at = choices.iter().position(|c| c == several).unwrap_or(0);
    if let Some(i) = dropdown(ui, ctl, wid("set.agents.several"), slot, &labels, at) {
        *several = choices[i];
    }
}

/// A qué ayudantes se conecta.
pub(super) fn agents(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    p.note(
        ui,
        ctl,
        t!(
            "Conecte uno y el notch enseña lo que hace, con una mascota que lo imita, y avisa cuando acaba o le necesita.",
            "Connect one and the notch shows what it is doing, with a mascot acting it out, and tells you when it is done or needs you."
        ),
    );
    agent_links(ui, ctl, p, s);
    super::own_tools::own_tools(ui, ctl, p, s);
}

/// Si hay alguno del que hablar.
fn any_on(s: &Settings) -> bool {
    s.agent_links.any() || s.custom_helpers.iter().any(|c| c.on)
}

/// Lo que se dice mientras no hay ninguno conectado.
fn none_yet(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel) {
    let text = t!(
        "Conecte antes un ayudante, arriba en Conexiones.",
        "Connect a helper first, above under Connections."
    );
    p.note(ui, ctl, text);
}

/// La página Agentes del notch: si está, y qué enseña de cada uno.
pub(super) fn agent_page(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::agent_hooks::Helper;
    let more = [t!("Cada ayudante conectado tiene su sitio, con su propia mascota haciendo lo que él hace. Con varios, un clic en uno lo enseña entero.", "Every connected helper has its place, with its own mascot doing what it does. With several, click one to see all of it.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
    let sub = t!(
        "Sus ayudantes, lo que hacen y lo que gastan",
        "Your helpers, what they do and what they use"
    );
    let title = t!("Mostrar la página", "Show the page");
    // La última página encendida no se apaga.
    let mut on = s.pages.agents;
    switch_row(ui, ctl, rows[0], "set.agentpage.on", None, title, Some(sub), &mut on);
    if on || crate::pages::enabled_pages(&s.pages).len() > 1 {
        s.pages.agents = on;
    }
    if !any_on(s) {
        none_yet(ui, ctl, p);
        return;
    }
    ctl.enable(ui, s.pages.agents);
    p.header(ui, ctl, t!("De cada uno", "For each one"));
    let more = [
        t!("Lo que ocupa la conversación y lo que cabe antes de que el ayudante la resuma. Cerca del final puede olvidar detalles del principio.", "How much the conversation takes up, and what fits before the helper sums it up. Close to the end it may forget details from the start."),
        t!("Cuánto lleva gastado de lo que su plan deja usar, y cuándo vuelve a cero.", "How much of what your plan allows is used, and when it starts again."),
        t!("Los tokens nuevos de hoy y de las últimas cinco horas. No cuenta lo que se relee de la caché, que apenas gasta.", "The new tokens of today and of the last five hours. What is read again from the cache is not counted, as it hardly costs anything."),
    ];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 3], &more);
    let a = &mut s.agent_page;
    let title = t!("Contexto", "Context");
    let sub = t!("Lo llena que está la conversación", "How full the conversation is");
    switch_row(ui, ctl, rows[0], "set.agentpage.context", None, title, Some(sub), &mut a.context);
    let title = t!("Límites de uso", "Usage limits");
    let sub = t!("De cinco horas y de la semana", "For five hours and for the week");
    switch_row(ui, ctl, rows[1], "set.agentpage.limits", None, title, Some(sub), &mut a.limits);
    let title = t!("Tokens", "Tokens");
    let sub = t!("Hoy y en las últimas cinco horas", "Today and in the last five hours");
    switch_row(ui, ctl, rows[2], "set.agentpage.tokens", None, title, Some(sub), &mut a.tokens);
    p.note(
        ui,
        ctl,
        t!(
            "Las cifras salen de lo que Claude Code y Codex guardan en este PC. Brimsy lo mira con la página abierta, y al acabar una respuesta si avisa de que está casi lleno. No lee lo que se escribió y no envía nada. De los demás enseña lo que hacen. Con varias sesiones en la misma carpeta mira también cómo se llaman, para distinguirlas.",
            "The figures come from what Claude Code and Codex keep on this PC. Brimsy looks while the page is open, and after an answer if it warns you when one is nearly full. It does not use what was written, and sends nothing. For the others it shows what they are doing. With several sessions in the same folder it also looks up their names, to tell them apart."
        ),
    );
    if s.agent_links.get(Helper::Claude) {
        // El aviso de que un límite se acaba también lo usa, sin la página.
        ctl.enable(ui, (s.pages.agents || s.agents.full) && s.agent_page.limits);
        p.header(ui, ctl, "Claude Code");
        let more = [t!("Sus límites los sabe Anthropic, no este PC. Al encenderlo, Brimsy lanza la orden /usage de Claude Code cada cinco minutos, solo con la página abierta. No gasta tokens, y Brimsy no ve su sesión. Cuentan todo lo que hace con su cuenta, también en la app de escritorio. Hace falta Claude Code para la terminal, con la sesión iniciada (claude auth login), y un plan Pro o Max.", "Anthropic knows your limits, not this PC. When you turn this on, Brimsy runs Claude Code's own /usage command every five minutes, only while the page is open. It uses no tokens, and Brimsy does not see your sign-in. They count everything you do with your account, in the desktop app too. It needs Claude Code for the terminal, signed in (claude auth login), and a Pro or Max plan.")];
        let rows = p.card_told(ui, ctl, &[RowKind::TwoLine], &more);
        let title = t!("Leer sus límites", "Read its limits");
        let sub = t!("Pregunta a Claude Code con /usage", "Asks Claude Code with /usage");
        switch_row(
            ui,
            ctl,
            rows[0],
            "set.agentpage.claude",
            None,
            title,
            Some(sub),
            &mut s.claude_limits,
        );
    }
    ctl.enable(ui, true);
}

/// De qué avisan, y la mascota que los imita.
pub(super) fn agent_notices(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    use notchi_core::settings::DONE_AFTER_MAX;
    let any = any_on(s);
    if !any {
        none_yet(ui, ctl, p);
    }
    // De los demás no hay cifras que mirar.
    let counted = crate::services::agent_usage::READABLE.iter().any(|h| s.agent_links.get(*h));
    let a = &mut s.agents;
    let mut kinds = Vec::new();
    let mut more = Vec::new();
    if any {
        kinds.push(RowKind::TwoLine);
        if a.done {
            kinds.push(RowKind::TwoLine);
        }
        kinds.push(RowKind::TwoLine);
        if counted {
            more = vec![""; kinds.len()];
            more.push(t!("Avisa una vez cuando la conversación pasa del 85 %, y cuando un límite de su plan pasa del 90 %. Para saberlo, Brimsy mira las cifras que Claude Code y Codex guardan en este PC cada vez que acaban de contestar. No usa lo que se escribió ni envía nada. Los límites de Claude Code, solo con «Leer sus límites» encendido.", "Tells you once when the conversation passes 85%, and when a limit of your plan passes 90%. To know, Brimsy looks at the figures Claude Code and Codex keep on this PC each time they finish an answer. It does not use what was written and sends nothing. Claude Code's limits count only with Read its limits on."));
            kinds.push(RowKind::TwoLine);
        }
        kinds.push(RowKind::TwoLine);
        if s.mascot {
            kinds.extend([RowKind::TwoLine; 2]);
            more.resize(kinds.len() - 1, "");
            more.push(t!("Pulse la mascota para ir a lo que imita. En la app de Claude y en la de Codex se abre esa misma conversación; con las demás, y en un terminal, su ventana pasa delante.", "Click the mascot to go to the work it acts out. In the Claude app and the Codex app that very conversation opens; with the others, and in a terminal, their window comes to the front."));
            if a.show.stays() {
                kinds.push(RowKind::TwoLine);
            }
        }
    }
    let rows = p.card_told(ui, ctl, &kinds, &more);
    if !rows.is_empty() {
        let mut rest = rows.iter();
        let mut next = || *rest.next().unwrap_or(&rows[0]);
        let timed = a.done;
        let title = t!("Avisar cuando acabe", "Tell me when it is done");
        let sub = t!("Con su respuesta lista para leer", "Its answer is ready to read");
        switch_row(ui, ctl, next(), "set.agents.done", None, title, Some(sub), &mut a.done);
        if timed {
            let label = match a.done_after_s {
                0 => t!("Siempre", "Always").to_string(),
                n if n % 60 == 0 => format!("{} min", n / 60),
                n => format!("{n} s"),
            };
            let title = t!("Solo si tardó al menos", "Only if it took at least");
            let sub = t!("Lo que acaba antes no avisa", "Anything quicker stays silent");
            let range = (0, DONE_AFTER_MAX, 30);
            stepper_row(
                ui,
                ctl,
                next(),
                "set.agents.after",
                title,
                Some(sub),
                &mut a.done_after_s,
                range,
                &label,
            );
        }
        let title = t!("Avisar cuando me necesite", "Tell me when it needs me");
        let sub = t!(
            "Si espera un permiso o una respuesta",
            "When it waits for a permission or an answer"
        );
        switch_row(ui, ctl, next(), "set.agents.waits", None, title, Some(sub), &mut a.waits);
        if counted {
            let title = t!("Avisar si está casi lleno", "Nearly full");
            let sub = t!(
                "Su conversación, o un límite de su plan",
                "Its conversation, or a limit of your plan"
            );
            switch_row(ui, ctl, next(), "set.agents.full", None, title, Some(sub), &mut a.full);
        }
        let title = t!("Con un sonido", "With a sound");
        let sub = t!("El que eligió en Avisos", "The one you chose under Notifications");
        switch_row(ui, ctl, next(), "set.agents.sound", None, title, Some(sub), &mut a.sound);
        if s.mascot {
            use notchi_core::settings::AgentShow::{self, *};
            let title = t!("No decirlo dos veces", "Don't say it twice");
            let sub = t!(
                "Si tiene su mascota, avisa ella y no su app",
                "With a mascot of its own, that tells you and not its app"
            );
            switch_row(ui, ctl, next(), "set.agents.once", None, title, Some(sub), &mut a.once);
            let stays = a.show.stays();
            let slot = row(
                ui,
                next(),
                None,
                t!("La mascota lo imita", "The mascot plays along"),
                Some(match a.show {
                    Never => t!("Sigue a lo suyo", "It minds its own business"),
                    Glances => t!("Un vistazo cuando cambia de tarea", "A glimpse when the work changes"),
                    Always => t!("En vez del reloj, mientras trabaja", "Instead of the clock, while it works"),
                    AlwaysButMusic => t!("Con una canción, solo un vistazo", "While a song plays, just a glimpse"),
                }),
                SEGMENTED_W,
                ctl.c(),
            );
            const SHOW: [AgentShow; 4] = [Never, Glances, Always, AlwaysButMusic];
            let at = SHOW.iter().position(|v| *v == a.show).unwrap_or(1);
            let labels = [
                t!("Nunca", "Never"),
                t!("A ratos", "At times"),
                t!("Siempre", "Always"),
                t!("Siempre, salvo con música", "Always, less with music"),
            ];
            if let Some(i) = segmented(ui, ctl, wid("set.agents.show"), slot, &labels, at) {
                a.show = SHOW[i];
            }
            if stays {
                agents_at_once(ui, ctl, next(), &mut a.several, &s.agent_links, &s.custom_helpers);
            }
        }
    }
}
