//! Que no se cuele un texto sin traducir (D147). Recorre el código y falla si
//! encuentra un literal con letras propias del español fuera de `t!`, `tf!` y
//! `Text::new` (de los comentarios y de los tests no), o si a la tabla de un
//! idioma le falta, le sobra o le cambia los huecos a alguno de esos textos.

use notchi_core::i18n::{self, Lang};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Literales que no son texto de la interfaz: palabras que se buscan en lo
/// que da Windows, no que se enseñan.
const ALLOWED: &[(&str, &str)] = &[("services/bluetooth.rs", "ratón")];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// El código sin los tests: lo que hay antes del primer módulo de tests.
fn without_tests(src: &str) -> &str {
    let at = src
        .match_indices("#[cfg(test)]")
        .find(|(i, m)| src[i + m.len()..].trim_start().starts_with("mod "));
    at.map_or(src, |(i, _)| &src[..i])
}

/// Los literales de texto que quedan fuera de comentarios y de las llamadas
/// que traducen, con su línea.
fn bare_literals(src: &str) -> Vec<(usize, String)> {
    let b: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    // Profundidad de paréntesis dentro de una llamada que traduce (0: fuera).
    let mut inside = 0usize;
    let starts_call = |i: usize| -> Option<usize> {
        for pat in ["t!(", "tf!(", "Text::new("] {
            let p: Vec<char> = pat.chars().collect();
            if b[i..].starts_with(&p) {
                let before = if i == 0 { ' ' } else { b[i - 1] };
                if !before.is_alphanumeric() && before != '_' {
                    return Some(p.len());
                }
            }
        }
        None
    };
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                if b[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
        } else if c == '\'' && b.get(i + 2) == Some(&'\'') {
            // Un carácter suelto como '(' o '"'.
            i += 3;
        } else if c == '\'' && b.get(i + 1) == Some(&'\\') {
            while i < b.len() && !(b[i] == '\'' && i > 0 && b[i - 1] != '\\') {
                i += 1;
            }
            i += 1;
        } else if c == 'r' && (b.get(i + 1) == Some(&'"') || b.get(i + 1) == Some(&'#')) && (i == 0 || !b[i - 1].is_alphanumeric()) {
            // r"..." o r#"..."#.
            let mut j = i + 1;
            let mut hashes = 0;
            while b.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if b.get(j) != Some(&'"') {
                i += 1;
                continue;
            }
            let start = j + 1;
            let mut k = start;
            loop {
                if k >= b.len() {
                    break;
                }
                if b[k] == '"' && (0..hashes).all(|h| b.get(k + 1 + h) == Some(&'#')) {
                    break;
                }
                k += 1;
            }
            let s: String = b[start..k.min(b.len())].iter().collect();
            if inside == 0 {
                out.push((line, s.clone()));
            }
            line += s.matches('\n').count();
            i = k + 1 + hashes;
        } else if c == '"' {
            let mut k = i + 1;
            while k < b.len() && b[k] != '"' {
                if b[k] == '\\' {
                    k += 1;
                }
                k += 1;
            }
            let s: String = b[i + 1..k.min(b.len())].iter().collect();
            if inside == 0 {
                out.push((line, s.clone()));
            }
            line += s.matches('\n').count();
            i = k + 1;
        } else if inside == 0 {
            if let Some(n) = starts_call(i) {
                inside = 1;
                i += n;
            } else {
                i += 1;
            }
        } else {
            if c == '(' {
                inside += 1;
            } else if c == ')' {
                inside -= 1;
            }
            i += 1;
        }
    }
    out
}

fn looks_spanish(s: &str) -> bool {
    s.chars().any(|c| "áéíóúñÁÉÍÓÚÑ¿¡".contains(c))
}

#[test]
fn every_spanish_text_has_its_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut bad = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        if rel == "i18n_guard.rs" {
            continue;
        }
        let src = std::fs::read_to_string(f).unwrap();
        for (line, s) in bare_literals(without_tests(&src)) {
            let allowed = ALLOWED.iter().any(|(file, word)| rel == *file && s == *word);
            if looks_spanish(&s) && !allowed {
                bad.push(format!("{rel}:{line}: \"{s}\""));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "textos sin su inglés (use t!, tf! o Text::new):\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_guard_sees_through_comments_and_calls() {
    let src = "// \"comentario\"\nlet a = t!(\"Sí\", \"Yes\");\nlet b = Text::new(\n    \"Atrás\",\n    \"Back\",\n);\nlet c = tf!(\"{n} más\", \"{n} more\", n = f(1));\nlet d = \"sólo\";\nlet e = '(';\nlet f = \"ok\";";
    let found: Vec<(usize, String)> = bare_literals(src).into_iter().filter(|(_, s)| looks_spanish(s)).collect();
    assert_eq!(found, vec![(8, "sólo".to_string())]);
}

/// El literal que empieza en `src` (tras espacios), ya sin escapes, y lo que
/// queda detrás. `None` si ahí no hay un literal.
fn literal(src: &str) -> Option<(String, &str)> {
    let mut chars = src.trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some((out, chars.as_str())),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => {
                    let (hex, rest) = chars.as_str().strip_prefix('{')?.split_once('}')?;
                    out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
                    chars = rest.chars();
                }
                // Una barra al final de la línea se come el salto y la sangría.
                '\r' | '\n' => chars = chars.as_str().trim_start().chars(),
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
}

/// El código sin comentarios, para que un ejemplo en un `///` no cuente.
fn without_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => {
                out.push(c);
                out.extend(chars.next());
                continue;
            }
            '\'' if !quoted && chars.peek() == Some(&'"') => {
                out.push(c);
                out.extend(chars.next());
                continue;
            }
            '"' => quoted = !quoted,
            '/' if !quoted && chars.peek() == Some(&'/') => {
                while chars.next_if(|c| *c != '\n').is_some() {}
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// Un texto del código: la pareja y si es un formato (`tf!`).
struct Pair {
    es: String,
    en: String,
    format: bool,
    file: String,
}

/// Las parejas de `t!`, `tf!` y `Text::new` escritas con dos literales.
fn pairs(src: &str, file: &str) -> Vec<Pair> {
    let src = without_comments(without_tests(src));
    let mut out = Vec::new();
    for call in ["t!(", "tf!(", "Text::new("] {
        for (i, _) in src.match_indices(call) {
            if src[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let Some((es, rest)) = literal(&src[i + call.len()..]) else {
                continue;
            };
            let Some((en, _)) = rest.trim_start().strip_prefix(',').and_then(literal) else {
                continue;
            };
            out.push(Pair {
                es,
                en,
                format: call == "tf!(",
                file: file.to_string(),
            });
        }
    }
    out
}

/// Los huecos de un texto, ordenados: (argumento, formato). `None` si alguno
/// lleva nombre (`{n}`), que un texto de tabla no puede ver.
fn holes(s: &str) -> Option<Vec<(usize, String)>> {
    let mut out = Vec::new();
    let mut next = 0;
    let s = s.replace("{{", "").replace("}}", "");
    for part in s.split('{').skip(1) {
        let (inner, _) = part.split_once('}')?;
        let (which, spec) = inner.split_once(':').unwrap_or((inner, ""));
        let at = if which.is_empty() {
            next += 1;
            next - 1
        } else {
            which.parse().ok()?
        };
        out.push((at, spec.to_string()));
    }
    out.sort();
    out.dedup();
    Some(out)
}

/// Todas las parejas de la app y de la lógica, una vez cada una.
fn all_pairs() -> Vec<Pair> {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let core = app.join("../../core/src");
    let mut out = Vec::new();
    for root in [app, core] {
        let mut files = Vec::new();
        rust_files(&root, &mut files);
        files.sort();
        for f in files {
            let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            // Los que definen las macros y este llevan ejemplos, no textos.
            if rel == "i18n.rs" || rel == "i18n_guard.rs" || rel.starts_with("lang/") {
                continue;
            }
            out.extend(pairs(&std::fs::read_to_string(f).unwrap(), &rel));
        }
    }
    let mut seen = HashSet::new();
    out.retain(|p| seen.insert((p.es.clone(), p.en.clone())));
    out
}

#[test]
fn every_table_has_every_text() {
    let used = all_pairs();
    assert!(used.len() > 100, "el guardián no encuentra los textos: {}", used.len());
    let mut report = String::new();
    for p in used.iter().filter(|p| p.format) {
        if holes(&p.es).is_none() || holes(&p.es) != holes(&p.en) {
            report += &format!("{}: tf! con huecos con nombre o distintos: {:?} / {:?}\n", p.file, p.es, p.en);
        }
    }
    for lang in Lang::TABLED {
        let table = i18n::table(lang);
        let mut have = HashSet::new();
        for (es, en, to) in table {
            if !have.insert((*es, *en)) {
                report += &format!("{lang:?}, repetida: ({es:?}, {en:?})\n");
            }
            if !used.iter().any(|p| p.es == *es && p.en == *en) {
                report += &format!("{lang:?}, sobra (ya no está en el código): ({es:?}, {en:?}, {to:?}),\n");
            }
        }
        for p in &used {
            match table.iter().find(|(es, en, _)| p.es == *es && p.en == *en) {
                Some((_, _, to)) if holes(to) != holes(&p.en) => {
                    report += &format!("{lang:?}, huecos distintos: ({es:?}, {en:?}, {to:?}),\n", es = p.es, en = p.en);
                }
                Some(_) => {}
                None => {
                    report += &format!(
                        "{lang:?}, falta ({file}): ({es:?}, {en:?}, \"\"),\n",
                        file = p.file,
                        es = p.es,
                        en = p.en
                    );
                }
            }
        }
    }
    assert!(report.is_empty(), "core/src/lang no cuadra con el código:\n{report}");
}

#[test]
fn the_guard_reads_pairs_as_the_compiler_does() {
    let src = "/// t!(\"no\", \"no\")\nlet a = t!(\"Sí\", \"Yes\");\nlet b = Text::new(\n    \"Atrás \\\"x\\\"\",\n    \"Back\",\n);\nlet c = tf!(\"{} más\", \"{0} more\", n);\nlet d = t!(es, en);\n#[cfg(test)]\nmod tests { t!(\"no\", \"no\") }";
    let mut got: Vec<(String, String, bool)> = pairs(src, "x").into_iter().map(|p| (p.es, p.en, p.format)).collect();
    got.sort();
    let want = [("Atrás \"x\"", "Back", false), ("Sí", "Yes", false), ("{} más", "{0} more", true)];
    assert_eq!(got, want.map(|(a, b, f)| (a.to_string(), b.to_string(), f)));
    assert_eq!(holes("{} y {:02}"), holes("{0} and {1:02}"));
    assert_eq!(holes("{n}"), None);
}
