//! La calculadora del buscador de Inicio: si lo escrito es una cuenta, su
//! resultado. Un analizador pequeño, de lo que menos une a lo que más:
//! `+ −`, `* /`, el signo, `^` (de derecha a izquierda) y `%`.
//!
//! Como en cualquier calculadora de mesa, "100 + 10 %" suma el 10 % de 100.

/// Más largo no es una cuenta que alguien escriba ahí.
const MAX_CHARS: usize = 100;
/// Paréntesis, signos y potencias unos dentro de otros.
const MAX_DEPTH: usize = 32;
/// A partir de aquí un número con decimales ya no guarda todas las unidades, y
/// el resultado llevaría cifras inventadas.
const MAX_VALUE: f64 = 9_007_199_254_740_992.0;
/// Y por debajo de aquí solo queda ruido.
const MIN_VALUE: f64 = 1e-15;
/// Las cifras que se enseñan detrás de la coma, y las que son de fiar en total.
const DECIMALS: i32 = 10;
const DIGITS: i32 = 15;

/// El resultado de `text`, con los decimales del idioma activo. `None` si no
/// es una cuenta (tampoco un número solo), o si no tiene un resultado que
/// enseñar: entre cero, demasiado grande…
pub fn answer(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).take(MAX_CHARS + 1).collect();
    // "1 2" no es doce.
    if chars.len() > MAX_CHARS || has_loose_numbers(text) {
        return None;
    }
    let mut p = Parser {
        chars: &chars,
        at: 0,
        depth: 0,
        sums: 0,
    };
    let v = p.sum()?;
    (p.at == chars.len() && p.sums > 0).then(|| show(v)).flatten()
}

/// Dos números con solo un espacio en medio.
fn has_loose_numbers(text: &str) -> bool {
    let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',');
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).any(|w| w[0].ends_with(number) && w[1].starts_with(number))
}

/// Un valor, y si es un tanto por ciento suelto ("10 %").
#[derive(Clone, Copy)]
struct Value {
    n: f64,
    percent: bool,
}

struct Parser<'a> {
    chars: &'a [char],
    at: usize,
    depth: usize,
    /// Las operaciones hechas entre dos números.
    sums: usize,
}

impl Parser<'_> {
    fn take(&mut self, any: &[char]) -> Option<char> {
        let c = *self.chars.get(self.at).filter(|c| any.contains(c))?;
        self.at += 1;
        Some(c)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut left = self.product()?.n;
        while let Some(op) = self.take(&['+', '-', '−']) {
            let right = self.product()?;
            let by = if right.percent { left * right.n } else { right.n };
            left = self.done(near_zero(left, if op == '+' { by } else { -by }))?;
        }
        Some(left)
    }

    fn product(&mut self) -> Option<Value> {
        let mut left = self.signed()?;
        while let Some(op) = self.take(&['*', '×', '/', '÷']) {
            let right = self.signed()?.n;
            let n = match op {
                '*' | '×' => left.n * right,
                _ if right == 0.0 => return None,
                _ => left.n / right,
            };
            left = Value {
                n: self.done(n)?,
                percent: false,
            };
        }
        Some(left)
    }

    /// El signo une menos que la potencia: -2^2 es -4.
    fn signed(&mut self) -> Option<Value> {
        self.deeper(|p| match p.take(&['+', '-', '−']) {
            Some('+') => p.signed(),
            Some(_) => p.signed().map(|v| Value { n: -v.n, ..v }),
            None => p.power(),
        })
    }

    fn power(&mut self) -> Option<Value> {
        let base = self.percent()?;
        if self.take(&['^']).is_none() {
            return Some(base);
        }
        let to = self.signed()?.n;
        // 0^-1 es dividir entre cero, y sale infinito.
        let n = self.done(base.n.powf(to))?;
        Some(Value { n, percent: false })
    }

    fn percent(&mut self) -> Option<Value> {
        let mut v = Value {
            n: self.atom()?,
            percent: false,
        };
        while self.take(&['%']).is_some() {
            v = Value {
                n: v.n / 100.0,
                percent: true,
            };
        }
        Some(v)
    }

    fn atom(&mut self) -> Option<f64> {
        if self.take(&['(']).is_some() {
            let v = self.deeper(Self::sum)?;
            return self.take(&[')']).map(|_| v);
        }
        let mut number = String::new();
        while let Some(c) = self.take(&['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '.', ',']) {
            number.push(c);
        }
        // En inglés "1,000" es mil; en los demás idiomas, uno.
        let number = match crate::i18n::point() == "." && has_thousands(&number) {
            true => number.replace(',', ""),
            false => number.replace(',', "."),
        };
        // Con dos comas, o solo una coma, no es un número.
        number.parse().ok()
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth == MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let v = f(self);
        self.depth -= 1;
        v
    }

    fn done(&mut self, n: f64) -> Option<f64> {
        self.sums += 1;
        n.is_finite().then_some(n)
    }
}

/// Si sus comas separan miles: "1,000" o "12,345,678.9", no "0,125" ni una
/// detrás del punto, "1,000.5,2".
fn has_thousands(number: &str) -> bool {
    let (whole, decimals) = number.split_once('.').unwrap_or((number, ""));
    if decimals.contains(',') {
        return false;
    }
    let mut groups = whole.split(',');
    let first = groups.next().unwrap_or_default();
    let mut rest = groups.peekable();
    (1..=3).contains(&first.len()) && !first.starts_with('0') && rest.peek().is_some() && rest.all(|g| g.len() == 3)
}

/// `a + b`, sin lo que queda de redondear: 0,1 + 0,2 − 0,3 es cero.
fn near_zero(a: f64, b: f64) -> f64 {
    let sum = a + b;
    // Los enteros se restan sin redondear: ahí todo lo que queda es de verdad.
    let whole = a.fract() == 0.0 && b.fract() == 0.0;
    if !whole && sum.abs() < a.abs().max(b.abs()) * 1e-15 {
        0.0
    } else {
        sum
    }
}

fn show(n: f64) -> Option<String> {
    if n == 0.0 {
        return Some("0".into());
    }
    let size = n.abs();
    if !(MIN_VALUE..=MAX_VALUE).contains(&size) {
        return None;
    }
    // Las cifras delante de la coma; en 0,00012 son -3, y no gastan decimales.
    let whole = size.log10().floor() as i32 + 1;
    let decimals = if whole > 0 {
        DECIMALS.min(DIGITS - whole).max(0)
    } else {
        DECIMALS - whole
    };
    let text = format!("{n:.*}", decimals as usize);
    let text = match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.'),
        false => &text,
    };
    Some(text.replace('.', crate::i18n::point()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{scoped, Lang};

    /// En inglés, para leerlos con punto.
    fn en(text: &str) -> Option<String> {
        let _en = scoped(Lang::En);
        answer(text)
    }

    #[track_caller]
    fn is(text: &str, want: &str) {
        assert_eq!(en(text).as_deref(), Some(want), "{text}");
    }

    #[test]
    fn everyday_sums() {
        is("12*7,5", "90");
        is("12*7.5", "90");
        is("(3+4)/2", "3.5");
        is("2^10", "1024");
        is("80*15%", "12");
        is(" 1 + 2 ", "3");
        is("6×7", "42");
        is("9÷4", "2.25");
        is("5−8", "-3");
        is(".5+,5", "1");
        is("5.*2", "10");
    }

    #[test]
    fn what_binds_first() {
        is("2+3*4", "14");
        is("(2+3)*4", "20");
        is("10-3-2", "5");
        is("100/10/5", "2");
        is("2^3^2", "512");
        is("-2^2", "-4");
        is("(-2)^2", "4");
        is("2^-1", "0.5");
        is("2*-3", "-6");
        is("2--3", "5");
        is("-3+5", "2");
        is("2*(3+(4-1))^2", "72");
    }

    #[test]
    fn a_percentage_of_what_comes_before() {
        is("100+10%", "110");
        is("80-25%", "60");
        is("50%*50%", "0.25");
        is("200/50%", "400");
        is("100+10%*50", "105");
        is("100+(10%)", "100.1");
    }

    #[test]
    fn no_noise_in_the_decimals() {
        is("0.1+0.2", "0.3");
        is("0.1+0.2-0.3", "0");
        is("1.1*1.1", "1.21");
        is("4.35*100", "435");
        is("1/3", "0.3333333333");
        is("2/3", "0.6666666667");
        is("10/3", "3.3333333333");
        is("1/3*3", "1");
        is("1/3*3-1", "0");
        is("0*-5", "0");
        is("0-0", "0");
        is("-1/3", "-0.3333333333");
        is("0.00001*0.00001", "0.0000000001");
        is("1/8000", "0.000125");
        is("999999.99*3", "2999999.97");
        is("0.9999999999999*1", "1");
    }

    #[test]
    fn big_ones_keep_every_digit_or_do_not_show() {
        is("99999999*9999999", "999999890000001");
        is("2^53", "9007199254740992");
        assert_eq!(en("2^53*2"), None);
        assert_eq!(en("9^999"), None);
        assert_eq!(en("9^999/9^999"), None);
        assert_eq!(en("10^-20*1"), None);
    }

    #[test]
    fn no_answer_to_give() {
        for text in ["1/0", "5/(3-3)", "0/0", "0^-1", "1/(1/0)", "(-8)^(1/3)", "(0-1)^0.5"] {
            assert_eq!(en(text), None, "{text}");
        }
    }

    #[test]
    fn what_is_not_a_sum() {
        let not = [
            "", " ", "12", "7,5", "-5", "(5)", "50%", "7-Zip", "7zip", "c++", "12*", "*3", "(3+4", "3+4)", "()", "1..2+3", "1,2,3+1",
            ",+1", "1 2+3", "2(3)", "a+b", "10%3", "2**3", "=1+1", "1e5+1", "½+1", "inf+1", "nan+1", "٣+٤",
        ];
        for text in not {
            assert_eq!(en(text), None, "{text}");
        }
    }

    #[test]
    fn long_and_deep_ones_stop() {
        let deep = |n: usize| format!("{}1+1{}", "(".repeat(n), ")".repeat(n));
        is(&deep(10), "2");
        for n in [40, 49, 5_000, 1_000_000] {
            assert_eq!(en(&deep(n)), None, "{n}");
        }
        assert_eq!(en(&format!("1+{}1", "-".repeat(90))), None);
        assert_eq!(en(&format!("{}1", "2^".repeat(45))), None);
        assert_eq!(en(&"1+".repeat(200_000)), None);
        is(&format!("{}1", "1+".repeat(49)), "50");
    }

    #[test]
    fn whole_numbers_keep_their_last_units() {
        is("1000000000000001-1000000000000000", "1");
        is("9007199254740992-9007199254740984", "8");
        is("0.1+0.2-0.3", "0");
    }

    #[test]
    fn a_comma_groups_thousands_in_english_only() {
        is("1,000+500", "1500");
        assert_eq!(answer("1,000.5,2+1"), None);
        is("1,234,567.5*2", "2469135");
        is("0,125*8", "1");
        is("1,5*2", "3");
        let _nl = scoped(Lang::Nl);
        assert_eq!(answer("1,000+500").as_deref(), Some("501"));
        assert_eq!(answer("2,125*4").as_deref(), Some("8,5"));
    }

    #[test]
    fn the_decimal_sign_is_that_of_the_language() {
        for (l, want) in [
            (Lang::En, "2.5"),
            (Lang::Es, "2,5"),
            (Lang::Nl, "2,5"),
            (Lang::De, "2,5"),
            (Lang::Fr, "2,5"),
            (Lang::Zh, "2.5"),
        ] {
            let _l = scoped(l);
            assert_eq!(answer("5/2").as_deref(), Some(want));
        }
    }
}
