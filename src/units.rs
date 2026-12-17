//! Display units. Everything is stored in feet; this formats and parses what the person sees.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum UnitSys {
    Metric,
    Imperial,
}
/// One millimetre in feet.
pub const MM: f64 = 1.0 / 304.8;

pub fn mm(v: f64) -> f64 {
    v * MM
}
pub fn fmt_len(ft: f64, u: UnitSys) -> String {
    match u {
        UnitSys::Metric => {
            let v = ft / MM;
            if (v - v.round()).abs() < 0.05 {
                format!("{}", v.round() as i64)
            } else {
                format!("{:.1}", v)
            }
        }
        UnitSys::Imperial => {
            let neg = ft < 0.0;
            let total16 = (ft.abs() * 12.0 * 16.0).round() as i64;
            let feet = total16 / (12 * 16);
            let rem = total16 % (12 * 16);
            let inch = rem / 16;
            let mut num = rem % 16;
            let mut den = 16;
            while num > 0 && num % 2 == 0 {
                num /= 2;
                den /= 2;
            }
            let frac = if num > 0 { format!(" {}/{}", num, den) } else { String::new() };
            format!("{}{}' - {}{}\"", if neg { "-" } else { "" }, feet, inch, frac)
        }
    }
}
/// The customary size in inches next to one in millimetres: 200 mm is 8", 900 mm is 3 feet.
pub fn inches_for(v: f64) -> f64 {
    let (x, step) = match v.abs() {
        a if a < 7.0 => (v, 1.0 / 32.0),
        a if a < 25.0 => (v, 0.125),
        a if a < 150.0 => (v, 0.5),
        a if a < 600.0 => (v, 1.0),
        a if a < 1200.0 => (v, 2.0),
        _ => (v, 6.0),
    };
    let n = (x / 25.4 / step).round();
    (if n == 0.0 && v != 0.0 { v.signum() } else { n }) * step
}
/// That size as it stands in a name: 8", 5 1/2", 3'-0".
fn inch_words(x: f64) -> String {
    let (feet, rest) = if x >= 24.0 { ((x / 12.0).floor(), x % 12.0) } else { (0.0, x) };
    let whole = rest.floor();
    let (mut n, mut d) = (((rest - whole) * 32.0).round() as i64, 32);
    while n > 0 && n % 2 == 0 {
        (n, d) = (n / 2, d / 2);
    }
    let inch = match (whole as i64, n) {
        (w, 0) => format!("{w}\""),
        (0, n) => format!("{n}/{d}\""),
        (w, n) => format!("{w} {n}/{d}\""),
    };
    if feet > 0.0 { format!("{feet}'-{inch}") } else { inch }
}
/// The name of a type with its sizes in feet and inches: "Single Door 900 x 2100" becomes
/// "Single Door 3'-0" x 7'-0"". Numbers that are not sizes stay.
pub fn name_in_feet(name: &str) -> String {
    let words: Vec<&str> = name.split(' ').collect();
    let number = |w: &str| w.trim_end_matches(',').parse::<f64>().ok();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < words.len() {
        // one number, or several with an x between them
        let mut end = i;
        let mut list = vec![];
        while let Some(x) = words.get(end).and_then(|w| number(w)) {
            list.push(x);
            end += 1;
            if words.get(end) == Some(&"x") && words.get(end + 1).is_some_and(|w| number(w).is_some()) { end += 1 } else { break }
        }
        if list.is_empty() {
            out.push(words[i].to_string());
            i += 1;
            continue;
        }
        let unit = words.get(end).map(|w| w.trim_end_matches(','));
        let (size, with_unit) = match unit {
            Some("mm") => (1.0, true),
            Some("m") => (1000.0, true),
            _ => (if list.iter().all(|x| *x >= 50.0) { 1.0 } else { 0.0 }, false),
        };
        if size == 0.0 {
            out.extend(words[i..end].iter().map(|w| w.to_string()));
            i = end;
            continue;
        }
        let last = if with_unit { words[end] } else { words[end - 1] };
        let comma = if last.ends_with(',') { "," } else { "" };
        out.push(list.iter().map(|x| inch_words(inches_for(x * size))).collect::<Vec<_>>().join(" x ") + comma);
        i = end + with_unit as usize;
    }
    out.join(" ")
}
pub fn parse_len(s: &str, u: UnitSys) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    match u {
        UnitSys::Metric => {
            let t = s.trim_end_matches("mm").trim();
            if let Some(m) = t.strip_suffix('m') {
                return m.trim().parse::<f64>().ok().map(|v| v * 1000.0 * MM);
            }
            t.parse::<f64>().ok().map(|v| v * MM)
        }
        UnitSys::Imperial => {
            let neg = s.starts_with('-');
            let s = s.trim_start_matches('-');
            let (fpart, ipart) = match s.find('\'') {
                Some(i) => (&s[..i], &s[i + 1..]),
                None => {
                    if s.contains('"') {
                        ("0", s)
                    } else {
                        (s, "")
                    }
                }
            };
            let feet = fpart.trim().parse::<f64>().ok()?;
            let mut inches = 0.0;
            for tok in ipart.replace(['"', '-'], " ").split_whitespace() {
                if let Some((n, d)) = tok.split_once('/') {
                    inches += n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
                } else {
                    inches += tok.parse::<f64>().ok()?;
                }
            }
            let v = feet + inches / 12.0;
            Some(if neg { -v } else { v })
        }
    }
}
pub fn fmt_area(sqft: f64, u: UnitSys) -> String {
    match u {
        UnitSys::Metric => format!("{:.2} m²", sqft * 0.09290304),
        UnitSys::Imperial => format!("{:.2} SF", sqft),
    }
}
/// An area rounded to a step given in the unit shown: 1 for whole units, 0.01 for two
/// decimals, 10 for tens.
pub fn fmt_area_step(sqft: f64, u: UnitSys, step: f64) -> String {
    let decimals = if step < 1.0 { (-step.log10()).round().clamp(0.0, 6.0) as usize } else { 0 };
    let round = |v: f64| if step >= 1.0 { (v / step).round() * step } else { v };
    match u {
        UnitSys::Metric => format!("{:.*} m²", decimals, round(sqft * 0.09290304)),
        UnitSys::Imperial => format!("{:.*} SF", decimals, round(sqft)),
    }
}
pub fn fmt_vol(cuft: f64, u: UnitSys) -> String {
    match u {
        UnitSys::Metric => format!("{:.2} m³", cuft * 0.028316846592),
        UnitSys::Imperial => format!("{:.2} CF", cuft),
    }
}
