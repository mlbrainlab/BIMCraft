//! Add-on to the reader in `rvt.rs`: the straight runs of building services in the original
//! program's project files (ducts, pipes, cable trays, conduits). Own code, written from
//! looking at the records of sample files. Lengths are in feet.

use crate::rvt::{Layout, Obj, Record};

/// One straight run. Positions are in the model's coordinates (x, y, z).
#[derive(Clone, Debug, Default)]
pub struct RvtRun {
    /// "duct", "pipe", "cable tray" or "conduit"
    pub kind: String,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub width: f64,
    pub height: f64,
    /// 0 for a rectangular run
    pub diameter: f64,
    /// id of the level it belongs to (-1 unknown)
    pub level_id: i64,
    /// what it carries, in plain words ("Supply Air", "Sanitary" ...; "" unknown)
    pub system: String,
}

#[derive(Default)]
pub struct Mep {
    pub runs: Vec<RvtRun>,
    /// plain words on what was left out
    pub notes: Vec<String>,
    found: Vec<(i64, RvtRun)>,
    classes: Option<[(u16, &'static str); 4]>,
    line: u16,
    curved: usize,
    unread: usize,
}

/// The original numbers what a run carries; these are the names of those numbers.
fn system_name(n: i64) -> &'static str {
    match n {
        1 => "Supply Air",
        2 => "Return Air",
        3 => "Exhaust Air",
        4 => "Other Air",
        7 => "Hydronic Supply",
        8 => "Hydronic Return",
        15 => "Condensate Drain",
        16 => "Sanitary",
        17 => "Vent",
        18 => "Storm",
        19 => "Domestic Hot Water",
        20 => "Domestic Cold Water",
        21 => "Recirculation",
        22 => "Other Pipe",
        23 | 24 | 25 | 26 => "Fire Protection",
        _ => "",
    }
}

impl Mep {
    pub fn new() -> Mep {
        Mep::default()
    }

    pub fn take(&mut self, layout: &Layout, rec: &Record) {
        if self.classes.is_none() {
            self.classes = Some([(layout.number("RbsDuctCurve"), "duct"), (layout.number("RbsPipeCurve"), "pipe"), (layout.number("CableTray"), "cable tray"), (layout.number("Conduit"), "conduit")]);
            self.line = layout.number("GLine");
        }
        let Some((_, kind)) = self.classes.as_ref().and_then(|c| c.iter().find(|c| c.0 != 0 && c.0 == rec.class)) else { return };
        let (objs, whole) = layout.graph(rec);
        let Some(e) = objs.first() else { return };
        if !whole || e.int("m_id") != Some(rec.id) {
            self.unread += 1;
            return;
        }
        if !e.own(false) {
            return;
        }
        // the run's centre line: a straight line given by a point, a direction and two distances along it
        let curve: Option<&Obj> = e.link("m_pCurveDriver").and_then(|i| objs.get(i)).and_then(|d| d.link("m_pCrv")).and_then(|i| objs.get(i));
        let Some(curve) = curve.filter(|c| c.class == self.line) else {
            self.curved += 1;
            return;
        };
        let (Some(t), Some(o), Some(d)) = (curve.nums("m_endParams", 2), curve.nums("m_origin", 3), curve.nums("m_dirVec", 3)) else {
            self.unread += 1;
            return;
        };
        let at = |t: f64| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        let (from, to) = (at(t[0]), at(t[1]));
        let len = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
        let (w, h) = (e.num("m_dWidthOrDiameter").unwrap_or(0.0), e.num("m_dHeight").unwrap_or(0.0));
        let sane = |v: f64| v.is_finite() && v.abs() < 1.0e6;
        // sizes from 1/8 inch to 20 ft, lengths up to a mile: anything else is not believed
        if !from.iter().chain(to.iter()).all(|v| sane(*v)) || !(len > 1e-4 && len < 5280.0) || !(w > 0.01 && w < 20.0) {
            self.unread += 1;
            return;
        }
        let h = if h > 0.01 && h < 20.0 { h } else { w };
        // round runs give their size with a diameter sign; pipes and conduits are always round
        let size_text = e.link("m_pDesignPropManager").and_then(|i| objs.get(i)).and_then(|p| p.text("m_sOverallSize")).unwrap_or("");
        let round = *kind == "pipe" || *kind == "conduit" || size_text.contains('ø') || size_text.contains('Ø');
        let system = objs.iter().filter_map(|o| o.int("m_eSystemType")).map(system_name).find(|s| !s.is_empty()).unwrap_or("");
        let run = RvtRun { kind: kind.to_string(), from, to, width: w, height: h, diameter: if round { w } else { 0.0 }, level_id: e.int("m_assocLevelId").unwrap_or(-1), system: system.to_string() };
        // a later copy of the same element replaces the earlier one
        match self.found.iter_mut().find(|f| f.0 == rec.id) {
            Some(f) => f.1 = run,
            None => self.found.push((rec.id, run)),
        }
    }

    pub fn finish(&mut self) {
        self.runs = self.found.drain(..).map(|f| f.1).collect();
        if self.curved > 0 {
            self.notes.push(format!("{} flexible or curved ducts and pipes were left out: only straight runs are read.", self.curved));
        }
        if self.unread > 0 {
            self.notes.push(format!("{} ducts and pipes are stored in a way this reader does not know and were left out.", self.unread));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn sample_ducts_and_pipes_are_read() {
        let hvac = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample HVAC.rvt");
        if hvac.exists() {
            let mut m = Mep::new();
            crate::rvt::read_with(hvac, &mut |l, r| m.take(l, r)).unwrap();
            m.finish();
            let ducts: Vec<&RvtRun> = m.runs.iter().filter(|r| r.kind == "duct").collect();
            assert!(ducts.len() > 500, "{} ducts", ducts.len());
            assert!(ducts.iter().any(|d| d.system == "Supply Air") && ducts.iter().any(|d| d.system == "Return Air"));
            assert!(ducts.iter().any(|d| d.diameter > 0.0) && ducts.iter().all(|d| d.width > 0.0));
        }
        let plumbing = Path::new(r"C:\ProgramData\Autodesk\Revit 2027\Samples\Snowdon Towers Sample Plumbing.rvt");
        if plumbing.exists() {
            let mut m = Mep::new();
            crate::rvt::read_with(plumbing, &mut |l, r| m.take(l, r)).unwrap();
            m.finish();
            assert!(m.runs.iter().filter(|r| r.kind == "pipe").count() > 100);
        }
    }
}
