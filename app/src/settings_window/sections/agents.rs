//! Los ayudantes de IA: a cuáles se conecta Brimsy, de qué avisan y cómo los
//! acompaña la mascota.

use super::*;

/// Conectar los ayudantes de IA: Claude Code y los demás que haya en este PC.
fn agent_links(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, links: &mut notchi_core::agent_hooks::Links) {
    use notchi_core::agent_hooks::Helper;
    let found = crate::agent_link::found();
    let shown = |h: &Helper| *h == Helper::Claude || found.get(*h) || links.get(*h);
    let shown: Vec<Helper> = Helper::ALL.into_iter().filter(shown).collect();
    // Estos no lanzan un hook nuevo hasta que se aprueba allí.
    let approve = |h: Helper| {
        let how = match h {
            Helper::Codex => t!("Apruébelo una vez en Codex, con /hooks", "Approve it once in Codex, with /hooks"),
            Helper::Hermes => t!(
                "Abra Hermes una vez en un terminal y acéptelo",
                "Open Hermes once in a terminal and accept it"
            ),
            _ => return None,
        };
        links.get(h).then_some(how)
    };
    let kinds: Vec<RowKind> = shown
        .iter()
        .map(|h| if approve(*h).is_some() { RowKind::TwoLine } else { RowKind::Plain })
        .collect();
    let subs: Vec<Option<&str>> = shown.iter().map(|h| approve(*h)).collect();
    let rows = p.card(ui, ctl, &kinds);
    for ((h, r), sub) in shown.into_iter().zip(rows).zip(subs) {
        let key = format!("set.agents.{}", h.id());
        switch_row(ui, ctl, r, &key, None, h.name(), sub, links.at(h));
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
    agent_links(ui, ctl, p, &mut s.agent_links);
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
            "Las cifras salen de lo que Claude Code y Codex guardan en este PC. Brimsy lo mira solo con la página abierta, no lee lo que se escribió y no envía nada. De los demás enseña lo que hacen.",
            "The figures come from what Claude Code and Codex keep on this PC. Brimsy looks only while the page is open, does not use what was written, and sends nothing. For the others it shows what they are doing."
        ),
    );
    if s.agent_links.get(Helper::Claude) {
        ctl.enable(ui, s.pages.agents && s.agent_page.limits);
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
    let a = &mut s.agents;
    let mut kinds = Vec::new();
    if any {
        kinds.push(RowKind::TwoLine);
        if a.done {
            kinds.push(RowKind::TwoLine);
        }
        kinds.extend([RowKind::TwoLine; 2]);
        if s.mascot {
            kinds.push(RowKind::TwoLine);
            if a.show == notchi_core::settings::AgentShow::Always {
                kinds.push(RowKind::TwoLine);
            }
        }
    }
    let rows = p.card(ui, ctl, &kinds);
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
        let title = t!("Con un sonido", "With a sound");
        let sub = t!("El que eligió en Avisos", "The one you chose under Notifications");
        switch_row(ui, ctl, next(), "set.agents.sound", None, title, Some(sub), &mut a.sound);
        if s.mascot {
            use notchi_core::settings::AgentShow::{self, *};
            let always = a.show == Always;
            let slot = row(
                ui,
                next(),
                None,
                t!("La mascota lo imita", "The mascot plays along"),
                Some(match a.show {
                    Never => t!("Sigue a lo suyo", "It minds its own business"),
                    Glances => t!("Un vistazo cuando cambia de tarea", "A glimpse when the work changes"),
                    Always => t!("En vez del reloj, mientras trabaja", "Instead of the clock, while it works"),
                }),
                SEGMENTED_W,
                ctl.c(),
            );
            const SHOW: [AgentShow; 3] = [Never, Glances, Always];
            let at = SHOW.iter().position(|v| *v == a.show).unwrap_or(1);
            let labels = [t!("Nunca", "Never"), t!("A ratos", "At times"), t!("Siempre", "Always")];
            if let Some(i) = segmented(ui, ctl, wid("set.agents.show"), slot, &labels, at) {
                a.show = SHOW[i];
            }
            if always {
                agents_at_once(ui, ctl, next(), &mut a.several, &s.agent_links, &s.custom_helpers);
            }
        }
    }
}
