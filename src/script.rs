//! Formulas.
use std::collections::BTreeMap;

/// Works out a formula with names for numbers; None when it cannot be read.
pub fn number(text: &str, names: &BTreeMap<String, f64>) -> Option<f64> {
    let c: Vec<char> = text.chars().collect();
    let mut i = 0;
    let x = either(&c, &mut i, names, 0)?;
    blank(&c, &mut i);
    (i == c.len() && x.is_finite()).then_some(x)
}
type Names = BTreeMap<String, f64>;
fn blank(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}
fn take(c: &[char], i: &mut usize, what: &str) -> bool {
    blank(c, i);
    let w: Vec<char> = what.chars().collect();
    if c[*i..].starts_with(&w) {
        *i += w.len();
        return true;
    }
    false
}
/// comparisons give 1 or 0
fn either(c: &[char], i: &mut usize, n: &Names, deep: usize) -> Option<f64> {
    if deep > 60 {
        return None;
    }
    let a = sum(c, i, n, deep)?;
    for (w, f) in [("<=", (|a, b| a <= b) as fn(f64, f64) -> bool), (">=", |a, b| a >= b), ("==", |a, b| (a - b).abs() < 1e-9), ("<>", |a, b| (a - b).abs() >= 1e-9), ("<", |a, b| a < b), (">", |a, b| a > b), ("=", |a, b| (a - b).abs() < 1e-9)] {
        if take(c, i, w) {
            let b = sum(c, i, n, deep)?;
            return Some(if f(a, b) { 1.0 } else { 0.0 });
        }
    }
    Some(a)
}
fn sum(c: &[char], i: &mut usize, n: &Names, deep: usize) -> Option<f64> {
    let mut a = product(c, i, n, deep)?;
    loop {
        if take(c, i, "+") {
            a += product(c, i, n, deep)?;
        } else if take(c, i, "-") {
            a -= product(c, i, n, deep)?;
        } else {
            return Some(a);
        }
    }
}
fn product(c: &[char], i: &mut usize, n: &Names, deep: usize) -> Option<f64> {
    let mut a = sign(c, i, n, deep)?;
    loop {
        if take(c, i, "*") {
            a *= sign(c, i, n, deep)?;
        } else if take(c, i, "/") {
            a /= sign(c, i, n, deep)?;
        } else {
            return Some(a);
        }
    }
}
fn sign(c: &[char], i: &mut usize, n: &Names, deep: usize) -> Option<f64> {
    if deep > 60 {
        return None;
    }
    if take(c, i, "-") {
        return Some(-sign(c, i, n, deep + 1)?);
    }
    let a = atom(c, i, n, deep)?;
    if take(c, i, "^") {
        return Some(a.powf(sign(c, i, n, deep + 1)?));
    }
    Some(a)
}
fn atom(c: &[char], i: &mut usize, n: &Names, deep: usize) -> Option<f64> {
    if take(c, i, "(") {
        let x = either(c, i, n, deep + 1)?;
        return take(c, i, ")").then_some(x);
    }
    let rest = &c[*i..];
    let first = *rest.first()?;
    if first.is_ascii_digit() || first == '.' {
        let s = *i;
        while *i < c.len() && (c[*i].is_ascii_digit() || c[*i] == '.') {
            *i += 1;
        }
        return c[s..*i].iter().collect::<String>().parse().ok();
    }
    // the longest known name that fits (names may hold spaces)
    let best = n.iter().filter(|(k, _)| {
        let w: Vec<char> = k.chars().collect();
        !w.is_empty() && rest.starts_with(&w) && !rest.get(w.len()).map(|x| x.is_alphanumeric() || *x == '_').unwrap_or(false)
    }).max_by_key(|(k, _)| k.len());
    if let Some((k, x)) = best {
        *i += k.chars().count();
        return Some(*x);
    }
    let s = *i;
    while *i < c.len() && (c[*i].is_alphanumeric() || c[*i] == '_') {
        *i += 1;
    }
    let name = c[s..*i].iter().collect::<String>().to_lowercase();
    if name == "pi" {
        return Some(std::f64::consts::PI);
    }
    if !take(c, i, "(") {
        return None;
    }
    let mut a = vec![either(c, i, n, deep + 1)?];
    while take(c, i, ",") {
        a.push(either(c, i, n, deep + 1)?);
    }
    if !take(c, i, ")") {
        return None;
    }
    Some(match (name.as_str(), a.as_slice()) {
        ("sqrt", [x]) => x.sqrt(),
        ("abs", [x]) => x.abs(),
        ("round", [x]) => x.round(),
        ("roundup", [x]) => x.ceil(),
        ("rounddown", [x]) => x.floor(),
        ("sin", [x]) => x.to_radians().sin(),
        ("cos", [x]) => x.to_radians().cos(),
        ("tan", [x]) => x.to_radians().tan(),
        ("min", v) => v.iter().copied().fold(f64::MAX, f64::min),
        ("max", v) => v.iter().copied().fold(f64::MIN, f64::max),
        ("if", [t, x, y]) => if *t != 0.0 { *x } else { *y },
        ("and", v) => if v.iter().all(|x| *x != 0.0) { 1.0 } else { 0.0 },
        ("or", v) => if v.iter().any(|x| *x != 0.0) { 1.0 } else { 0.0 },
        ("not", [x]) => if *x == 0.0 { 1.0 } else { 0.0 },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formulas() {
        let n: Names = [("Width".to_string(), 4.0), ("Wall Width".to_string(), 10.0)].into_iter().collect();
        assert_eq!(number("Wall Width / 2 + Width^2", &n), Some(21.0));
        assert_eq!(number("if(Width > 3, 1, 2) * -(2 - 5)", &n), Some(3.0));
        assert_eq!(number("max(1, 7, 3) + sqrt(9)", &n), Some(10.0));
        assert_eq!(number("Depth + 1", &n), None);
        assert_eq!(number("2 2", &n), None);
        assert_eq!(number("1/0", &n), None);
    }
}
