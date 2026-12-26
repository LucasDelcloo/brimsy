//! Los hooks de un ayudante que los guarda en YAML (Hermes Agent, en su
//! `config.yaml`). Ese archivo lo escribe el usuario, con sus comentarios: no se
//! lee y se vuelve a escribir entero, solo se ponen y se quitan las líneas de
//! Brimsy dentro de `hooks:`. Lo que no se entiende no se toca.

use std::ops::Range;

/// Una orden de Brimsy: en qué momento, y qué lanza.
pub type Ours = (String, String);

/// `hooks:` y lo de dentro, por números de línea.
struct Block {
    /// La línea de `hooks:`.
    top: usize,
    /// Detrás de su última línea con algo.
    end: usize,
    /// Lo que van metidos sus momentos.
    indent: usize,
    events: Vec<Event>,
}

struct Event {
    name: String,
    line: usize,
    /// Lo que van metidas sus entradas.
    indent: usize,
    items: Vec<Range<usize>>,
    /// Detrás de su última línea con algo.
    end: usize,
    /// Vacío (`[]`, `null` o nada), y no una lista de las de una línea.
    open: bool,
}

/// Vacía o solo un comentario.
fn idle(line: &str) -> bool {
    let t = line.trim_start();
    t.is_empty() || t.starts_with('#')
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Lo de una línea sin el comentario del final.
fn bare(value: &str) -> &str {
    let t = value.trim();
    if t.starts_with('#') {
        return "";
    }
    t.find(" #").map_or(t, |i| t[..i].trim_end())
}

/// La clave y lo que lleva detrás, si la línea es `clave: …`.
fn key(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start_matches(' ');
    let (k, rest) = t.split_once(':')?;
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let k = k.trim_end();
    let quoted = |q: char| k.strip_prefix(q).and_then(|k| k.strip_suffix(q));
    Some((quoted('"').or_else(|| quoted('\'')).unwrap_or(k), rest))
}

fn is_item(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    t == "-" || t.starts_with("- ")
}

/// Detrás de la última línea de `r` que dice algo.
fn last(lines: &[String], r: Range<usize>) -> usize {
    r.clone().rev().find(|i| !idle(&lines[*i])).map_or(r.start, |i| i + 1)
}

/// `Err` si no se entiende; `Ok(None)` si no hay `hooks:`.
fn block(lines: &[String]) -> Result<Option<Block>, ()> {
    let said: Vec<usize> = (0..lines.len()).filter(|i| !idle(&lines[*i])).collect();
    let mark = |i: &usize| lines[*i].starts_with("---") || lines[*i].starts_with("...");
    // Un solo documento, y de los de una clave por línea.
    // Con tabuladores delante no es YAML.
    if said.iter().any(|i| lines[*i].starts_with('\t'))
        || said.iter().skip(1).any(mark)
        || said.first().is_some_and(|i| lines[*i].starts_with(['{', '[', '%']))
    {
        return Err(());
    }
    let tops: Vec<usize> = said
        .iter()
        .copied()
        .filter(|i| indent(&lines[*i]) == 0 && key(&lines[*i]).is_some_and(|(k, _)| k == "hooks"))
        .collect();
    let top = match tops[..] {
        [] => return Ok(None),
        [top] => top,
        _ => return Err(()),
    };
    if !matches!(bare(key(&lines[top]).ok_or(())?.1), "" | "{}" | "null" | "~") {
        return Err(());
    }
    let until = said
        .iter()
        .copied()
        .find(|i| *i > top && indent(&lines[*i]) == 0)
        .unwrap_or(lines.len());
    let inside: Vec<usize> = said.iter().copied().filter(|i| (top + 1..until).contains(i)).collect();
    if inside.iter().any(|i| lines[*i].trim_start_matches(' ').starts_with('\t')) {
        return Err(());
    }
    let mut out = Block {
        top,
        end: inside.last().map_or(top, |i| *i) + 1,
        indent: inside.first().map_or(2, |i| indent(&lines[*i])),
        events: Vec::new(),
    };
    let mut starts = Vec::new();
    for &i in &inside {
        let line = &lines[i];
        match indent(line) {
            n if n < out.indent => return Err(()),
            // Una lista puede ir a la altura de su clave.
            n if n == out.indent && !is_item(line) => starts.push(i),
            _ if starts.is_empty() => return Err(()),
            _ => {}
        }
    }
    for (n, &line) in starts.iter().enumerate() {
        let (name, rest) = key(&lines[line]).ok_or(())?;
        let next = starts.get(n + 1).copied().unwrap_or(out.end);
        let first = inside.iter().copied().find(|i| (line + 1..next).contains(i));
        let mut e = Event {
            name: name.to_string(),
            line,
            indent: first.map_or(out.indent + 2, |i| indent(&lines[i])),
            items: Vec::new(),
            end: last(lines, line..next),
            open: matches!(bare(rest), "" | "[]" | "null" | "~") && first.is_none_or(|i| is_item(&lines[i])),
        };
        if e.open {
            let items: Vec<usize> = inside
                .iter()
                .copied()
                .filter(|i| (line + 1..next).contains(i) && indent(&lines[*i]) == e.indent && is_item(&lines[*i]))
                .collect();
            for (n, &from) in items.iter().enumerate() {
                let to = items.get(n + 1).copied().unwrap_or(next);
                e.items.push(from..last(lines, from..to));
            }
        }
        out.events.push(e);
    }
    Ok(Some(out))
}

/// Lo que lleva `command:` en una entrada. Puede seguir en más líneas: quien
/// vuelve a escribir el archivo parte las largas.
fn command(lines: &[String], item: &Range<usize>) -> Option<String> {
    let first = &lines[item.start];
    let dash = indent(first);
    let own = first[dash + 1..].trim_start_matches(' ');
    let deep = first.len() - own.len();
    let mut rows: Vec<(usize, &str)> = vec![(deep, own)];
    rows.extend(
        lines[item.start + 1..item.end]
            .iter()
            .map(|l| (indent(l), l.trim_start_matches(' '))),
    );
    let at = rows
        .iter()
        .position(|(n, l)| *n == deep && key(l).is_some_and(|(k, _)| k == "command"))?;
    let mut text = key(rows[at].1)?.1.trim().to_string();
    // `>-`: lo de debajo, junto y sin comillas.
    let folded = matches!(text.as_str(), ">" | ">-" | ">+");
    if folded {
        text.clear();
    }
    for (_, more) in rows[at + 1..].iter().take_while(|(n, l)| *n > deep && !l.is_empty()) {
        // Entre comillas dobles, una barra al final junta las dos líneas.
        let joined = text.starts_with('"') && text.ends_with('\\') && !text.ends_with("\\\\");
        if joined {
            text.pop();
        } else {
            text.push(' ');
        }
        text.push_str(more.trim());
    }
    if folded {
        return Some(text.trim().to_string());
    }
    unquoted(&text)
}

/// Un valor YAML sin sus comillas.
fn unquoted(text: &str) -> Option<String> {
    if let Some(t) = text.strip_prefix('\'') {
        let mut out = String::new();
        let mut c = t.chars().peekable();
        while let Some(x) = c.next() {
            match x {
                '\'' if c.peek() == Some(&'\'') => out.extend(c.next()),
                '\'' => return Some(out),
                _ => out.push(x),
            }
        }
        return None;
    }
    if let Some(t) = text.strip_prefix('"') {
        let mut out = String::new();
        let mut c = t.chars();
        while let Some(x) = c.next() {
            match x {
                '"' => return Some(out),
                '\\' => {
                    let code = |n: usize, c: &mut std::str::Chars| {
                        let hex: String = c.by_ref().take(n).collect();
                        u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                    };
                    out.push(match c.next()? {
                        'x' => code(2, &mut c)?,
                        'u' => code(4, &mut c)?,
                        'U' => code(8, &mut c)?,
                        same @ ('\\' | '"' | '/' | ' ') => same,
                        _ => return None,
                    });
                }
                _ => out.push(x),
            }
        }
        return None;
    }
    (!text.starts_with(['|', '>', '&', '*', '!', '{', '['])).then(|| bare(text).to_string())
}

fn split(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// Las órdenes de Brimsy que hay, según `exe_of` las reconoce.
pub fn ours(text: &str, exe_of: impl Fn(&str) -> Option<String>) -> Vec<Ours> {
    let lines = split(text);
    let Ok(Some(b)) = block(&lines) else { return Vec::new() };
    let mut out = Vec::new();
    for e in &b.events {
        for item in &e.items {
            if let Some(exe) = command(&lines, item).and_then(|c| exe_of(&c)) {
                out.push((e.name.clone(), exe));
            }
        }
    }
    out
}

/// `text` sin las entradas de Brimsy y, si hay `add` (los momentos y la orden),
/// con ellas otra vez. `None` si no se entiende.
pub fn rewrite(text: &str, exe_of: impl Fn(&str) -> Option<String>, add: Option<(&[&str], &str)>) -> Option<String> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines = split(text);
    if let Some(b) = block(&lines).ok()? {
        let mut gone: Vec<Range<usize>> = Vec::new();
        let mut left = b.events.len();
        for e in &b.events {
            let mine: Vec<_> = e
                .items
                .iter()
                .filter(|i| command(&lines, i).is_some_and(|c| exe_of(&c).is_some()))
                .cloned()
                .collect();
            if !mine.is_empty() && mine.len() == e.items.len() {
                left -= 1;
                gone.push(e.line..e.line + 1);
            }
            gone.extend(mine);
        }
        if left == 0 && !gone.is_empty() {
            gone.insert(0, b.top..b.top + 1);
        }
        for r in gone.into_iter().rev() {
            lines.drain(r);
        }
    }
    if let Some((events, line)) = add {
        let entry = |pad: usize| {
            let p = " ".repeat(pad);
            [format!("{p}- command: '{}'", line.replace('\'', "''")), format!("{p}  timeout: 10")]
        };
        if block(&lines).ok()?.is_none() {
            lines.push("hooks:".into());
        }
        for name in events {
            // Las líneas se mueven con cada uno: se mira otra vez.
            let b = block(&lines).ok()??;
            match b.events.iter().find(|e| e.name == *name) {
                Some(e) if !e.open => return None,
                Some(e) => {
                    if e.items.is_empty() {
                        lines[e.line] = format!("{}{name}:", " ".repeat(b.indent));
                    }
                    lines.splice(e.end..e.end, entry(e.indent));
                }
                None => {
                    if b.events.is_empty() {
                        lines[b.top] = "hooks:".into();
                    }
                    let mut new = vec![format!("{}{name}:", " ".repeat(b.indent))];
                    new.extend(entry(b.indent + 2));
                    lines.splice(b.end..b.end, new);
                }
            }
        }
    }
    let mut out = lines.join(eol);
    if !out.is_empty() && (add.is_some() || text.ends_with('\n')) {
        out.push_str(eol);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS: [&str; 2] = ["pre_llm_call", "on_session_end"];
    const RUN: &str = r#""C:\a b\brimsy.exe" --helper hermes"#;

    fn exe(c: &str) -> Option<String> {
        Some(c.strip_suffix(" --helper hermes")?.trim_matches('"').to_string())
    }
    fn on(text: &str) -> Option<String> {
        rewrite(text, exe, Some((&EVENTS, RUN)))
    }
    fn both(text: &str) {
        let with = on(text).unwrap();
        let on_it = ours(&with, exe);
        assert_eq!(on_it.len(), EVENTS.len(), "{with}");
        for e in EVENTS {
            assert!(on_it.contains(&(e.to_string(), r"C:\a b\brimsy.exe".to_string())), "{with}");
        }
        assert_eq!(on(&with).as_deref(), Some(with.as_str()), "dos veces es lo mismo que una");
        assert_eq!(rewrite(&with, exe, None).as_deref(), Some(text), "{with}");
    }

    #[test]
    fn without_hooks_they_go_at_the_end() {
        let text = "# my settings\nmodel:\n  default: x # the good one\n\n# hooks:\n#   pre_llm_call:\n";
        both(text);
        assert_eq!(
            on(text).unwrap(),
            format!(
                "{text}hooks:\n  pre_llm_call:\n    - command: '{RUN}'\n      timeout: 10\n  on_session_end:\n    - command: '{RUN}'\n      timeout: 10\n"
            )
        );
        both(&text.replace('\n', "\r\n"));
        both("");
    }

    #[test]
    fn beside_the_users_own() {
        // Como en su documentación, y como los deja un programa que lo escribe entero.
        both("a: 1\nhooks:\n  pre_tool_call:\n    - matcher: \"terminal\"\n      command: \"~/x.sh\"\n      timeout: 10\n  # mine\n  pre_llm_call:\n    - command: ~/y.sh\n\n# next\nz:\n- 1\n");
        both("hooks:\n  pre_llm_call:\n  - command: y\n    timeout: 3\n  outbound:\n  - url: https://x\nz: 2\n");
        both("hooks:\n    on_session_end:\n        - command: >-\n            one\n            two\n          timeout: 3\n");
    }

    #[test]
    fn an_empty_one_is_filled() {
        for text in [
            "hooks: {}\nb: 2\n",
            "hooks:\nb: 2\n",
            "hooks:\n  pre_llm_call: []\nb: 2\n",
            "hooks: null # none\n",
        ] {
            let with = on(text).unwrap();
            assert_eq!(ours(&with, exe).len(), 2, "{with}");
            assert!(!with.contains("[]") && !with.contains("{}") && !with.contains("null"), "{with}");
        }
    }

    #[test]
    fn after_another_program_wrote_the_file_again() {
        // Sin comillas, y partido donde le pareció.
        let long = "hooks:\n  pre_llm_call:\n  - command: C:\\Users\\me\\AppData\\Local\\rustyfiles-addons\\brimsy\\brimsy-start.exe\n      --helper hermes\n    timeout: 10\n";
        assert_eq!(
            ours(long, exe)[0].1,
            r"C:\Users\me\AppData\Local\rustyfiles-addons\brimsy\brimsy-start.exe"
        );
        assert_eq!(rewrite(long, exe, None).as_deref(), Some(""));
        let escaped = "hooks:\n  pre_llm_call:\n  - timeout: 10\n    command: \"C:\\\\Users\\\\Ana Mar\\xEDa\\\\brimsy.exe\\\n      \\ --helper hermes\"\n";
        assert_eq!(ours(escaped, exe)[0].1, r"C:\Users\Ana María\brimsy.exe");
        let folded = "hooks:\n  pre_llm_call:\n  - command: >-\n      \"C:\\a b\\brimsy.exe\"\n      --helper hermes\n    timeout: 10\n";
        assert_eq!(ours(folded, exe)[0].1, r"C:\a b\brimsy.exe");
        let folded = "hooks:\n  pre_llm_call:\n  - command: '\"C:\\a b\\brimsy.exe\"\n      --helper hermes'\n";
        assert_eq!(ours(folded, exe)[0].1, r"C:\a b\brimsy.exe");
    }

    #[test]
    fn what_is_not_understood_is_not_touched() {
        for text in [
            "{hooks: {}}\n",
            "hooks: {pre_llm_call: [{command: x}]}\n",
            "hooks: *shared\n",
            "hooks:\n  pre_llm_call: [{command: x}]\n",
            "hooks:\n  pre_llm_call:\n    command: x\n",
            "hooks:\n\tpre_llm_call:\n",
            "hooks:\n  a:\nhooks:\n  b:\n",
            "a: 1\n---\nb: 2\n",
            "hooks:\n    a:\n  b:\n",
        ] {
            assert_eq!(on(text), None, "{text}");
        }
        // Lo que no es de Brimsy puede ir como quiera.
        both("hooks:\n  output_spill: {max: 3}\n  pre_tool_call: [{command: x}]\n");
    }
}
