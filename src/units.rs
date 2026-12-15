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
