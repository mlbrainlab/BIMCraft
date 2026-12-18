//! Walls that lean. A wall's "Angle From Vertical" (degrees) tips it over about its bottom
//! line: a positive angle to its outer side (the left of its direction, the right when it is
//! flipped), a negative one to its inner side. Doors and windows lean with their wall.
use crate::geom::*;
use crate::model::*;
use crate::render::{solid_faces, Face, Solid};

/// The name of the value on a wall.
pub const ANGLE: &str = "Angle From Vertical";
/// The steepest lean a wall takes, in degrees (BIMCraft's own limit: beyond it a wall is a floor).
pub const MOST: f64 = 80.0;

impl Doc {
    /// How far sideways a leaning wall (or what it carries) moves for each unit of height,
    /// and the height its lean starts from.
    pub fn lean(&self, e: &Element) -> Option<(P2, f64)> {
        let w = match e.kind {
            Kind::Wall | Kind::CurtainWall => e,
            Kind::Door | Kind::Window => self.get(e.host?)?,
            _ => return None,
        };
        if !matches!(w.kind, Kind::Wall | Kind::CurtainWall) || w.pts.len() < 2 || w.props.is_empty() {
            return None;
        }
        let a = w.num(ANGLE, 0.0).clamp(-MOST, MOST);
        if a.abs() < 1e-3 || w.pts[0].dist(w.pts[1]) < 1e-9 {
            return None;
        }
        let out = (w.pts[1] - w.pts[0]).norm().perp() * if w.flip { -1.0 } else { 1.0 };
        Some((out * a.to_radians().tan(), self.z_range(w).0))
    }
    /// How far a leaning wall (or what it carries) stands from its bottom line at a height.
    pub fn lean_at(&self, e: &Element, z: f64) -> P2 {
        match self.lean(e) {
            Some((k, base)) => {
                let top = match e.kind {
                    Kind::Wall | Kind::CurtainWall => self.z_range(e).1,
                    _ => e.host.and_then(|h| self.get(h)).map(|w| self.z_range(w).1).unwrap_or(z),
                };
                k * (z.min(top) - base).max(0.0)
            }
            None => p2(0.0, 0.0),
        }
    }
}

/// The angle (degrees, to the outer side) of a wall that moves `by` sideways for each unit of height.
pub fn angle_of(a: P2, b: P2, flip: bool, by: P2) -> f64 {
    let out = (b - a).norm().perp() * if flip { -1.0 } else { 1.0 };
    by.dot(out).atan().to_degrees()
}

/// An upright shape tipped over: every point moves sideways by its height above `base`.
pub fn tipped(by: P2, base: f64, solids: &[Solid], mut faces: Vec<Face>) -> Vec<Face> {
    if faces.is_empty() {
        solids.iter().for_each(|s| solid_faces(s, &mut faces));
    }
    let tip = |p: &mut [f64; 3]| {
        let h = p[2] - base;
        *p = [p[0] + by.x * h, p[1] + by.y * h, p[2]];
    };
    for f in &mut faces {
        f.pts.iter_mut().for_each(tip);
        if let Some(l) = &mut f.edges {
            for (a, b) in l.iter_mut() {
                tip(a);
                tip(b);
            }
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only for looking at: with BIMCRAFT_LOOK naming a folder, writes a project there with
    /// leaning walls, a curved grid line and a section through them.
    #[test]
    fn look_at_leaning_walls() {
        let Ok(folder) = std::env::var("BIMCRAFT_LOOK") else { return };
        let mut d = Doc::sample();
        let walls: Vec<Id> = d.elems.iter().filter(|e| e.kind == Kind::Wall && e.pts.len() >= 2).map(|e| e.id).collect();
        for (i, id) in walls.iter().enumerate().take(4) {
            d.get_mut(*id).unwrap().set_prop(ANGLE, [12, -8, 20, 15][i]);
        }
        let (lo, hi) = crate::render::model_bbox(&d);
        let id = d.new_id();
        d.grids.push(Grid { id, name: "R".into(), file_id: 0, a: p2(lo.x - 4.0, lo.y - 2.0), b: p2(hi.x + 4.0, lo.y - 2.0), mid: Some(p2((lo.x + hi.x) * 0.5, lo.y - 12.0)), words: vec![] });
        std::fs::write(std::path::Path::new(&folder).join("leaning.bimcraft"), serde_json::to_string(&d).unwrap()).unwrap();
    }

    #[test]
    fn a_curved_grid_line_is_an_arc_through_three_points() {
        let g = Grid { id: 1, name: "A".into(), file_id: 0, a: p2(10.0, 0.0), b: p2(-10.0, 0.0), mid: Some(p2(0.0, 10.0)), words: vec![] };
        let path = g.path();
        assert!(path.len() > 30 && path[0] == g.a && path[path.len() - 1] == g.b);
        assert!(path.iter().all(|p| (p.len() - 10.0).abs() < 1e-9 && p.y > -1e-9));
        assert!((g.radius().unwrap() - 10.0).abs() < 1e-9 && (g.length() - std::f64::consts::PI * 10.0).abs() < 0.01);
        // the other way round, and the long way round
        let other = Grid { mid: Some(p2(0.0, -10.0)), ..g.clone() };
        assert!(other.path().iter().all(|p| p.y < 1e-9));
        let long = Grid { b: p2(0.0, 10.0), mid: Some(p2(0.0, -10.0)), ..g.clone() };
        assert!((long.length() - std::f64::consts::PI * 15.0).abs() < 0.02);
        // three points in a line, or none between: straight
        assert_eq!(Grid { mid: Some(p2(0.0, 0.0)), ..g.clone() }.path().len(), 2);
        assert!(Grid { mid: None, ..g.clone() }.radius().is_none());
        // it is drawn in a plan as one bent line with its bubble past its end, and not in elevations
        let mut d = Doc::sample();
        let id = d.new_id();
        d.grids.push(Grid { id, ..g.clone() });
        let plan = d.views.iter().find(|v| v.kind == ViewKind::Plan).unwrap().clone();
        let prims = crate::render::view_prims(&d, &plan, &crate::render::Hide::default());
        assert!(prims.iter().any(|p| p.id == id && matches!(&p.shape, crate::render::Shape::Open(l) if l.len() > 30)));
        assert!(prims.iter().any(|p| p.id == id && matches!(&p.shape, crate::render::Shape::Circle(c, _) if c.x < -9.9 && c.y < 0.0)));
        let side = d.views.iter().find(|v| v.kind == ViewKind::Elevation).unwrap().clone();
        assert!(crate::render::view_prims(&d, &side, &crate::render::Hide::default()).iter().all(|p| p.id != id));
        // saved and opened again, it is the same line
        let again: Doc = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(again.grids.last(), d.grids.last());
        // one read from a file of the original: the round surface of this sample's curved wall
        let (ends, mid) = crate::rvt::round_line(&[1.685, 0.0, 3.413, 1.667], &[-99.688, 10.343, 59.833], &[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0], &[0.0, 0.0, 1.0], 6.0208).unwrap();
        let c = p2(-99.688, 10.343);
        let read = Grid { a: p2(ends[0], ends[1]), b: p2(ends[2], ends[3]), mid: Some(p2(mid[0], mid[1])), ..g.clone() };
        assert!((read.radius().unwrap() - 6.0208).abs() < 1e-6 && read.path().iter().all(|p| (p.dist(c) - 6.0208).abs() < 1e-6));
        assert!((read.length() - 6.0208 * (3.413 - 1.685)).abs() < 0.01 && ((read.a - c).angle() - 1.685).abs() < 1e-9);
        // a surface that is not upright, or a whole circle, is no grid line
        assert!(crate::rvt::round_line(&[0.0, 0.0, 1.0, 1.0], &[0.0; 3], &[1.0, 0.0, 0.0], &[0.0, 0.0, 1.0], &[0.0, 1.0, 0.0], 5.0).is_none());
        assert!(crate::rvt::round_line(&[0.0, 0.0, 7.0, 1.0], &[0.0; 3], &[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0], &[0.0, 0.0, 1.0], 5.0).is_none());
    }

    #[test]
    fn a_leaning_wall_tips_over_about_its_bottom_line() {
        let mut d = Doc::sample();
        let wall = d.elems.iter().find(|e| e.kind == Kind::Wall && e.pts.len() >= 2).unwrap().clone();
        let upright = crate::render::elem_geometry(&d, &wall).1;
        assert!(d.lean(&wall).is_none());
        d.get_mut(wall.id).unwrap().set_prop(ANGLE, 45);
        let w = d.get(wall.id).unwrap().clone();
        let (by, base) = d.lean(&w).unwrap();
        assert!((by.len() - 1.0).abs() < 1e-9 && (base - d.z_range(&w).0).abs() < 1e-9);
        let (solids, leaning) = crate::render::elem_geometry(&d, &w);
        assert!(solids.is_empty() && leaning.len() == upright.len());
        // the bottom stays, the top moves as far sideways as the wall is high
        let (z0, z1) = d.z_range(&w);
        let out = (w.pts[1] - w.pts[0]).norm().perp() * if w.flip { -1.0 } else { 1.0 };
        let side = |f: &[Face], z: f64| f.iter().flat_map(|f| f.pts.iter()).filter(|p| (p[2] - z).abs() < 1e-6).map(|p| (p2(p[0], p[1]) - w.pts[0]).dot(out)).fold(f64::MIN, f64::max);
        assert!((side(&leaning, z0) - side(&upright, z0)).abs() < 1e-6);
        assert!((side(&leaning, z1) - side(&upright, z1) - (z1 - z0)).abs() < 1e-6);
        // a door in it leans with it, and the wall's angle reads back
        if let Some(door) = d.elems.iter().find(|e| e.host == Some(w.id)) {
            assert!(d.lean(door).is_some());
        }
        assert!((angle_of(w.pts[0], w.pts[1], w.flip, by) - 45.0).abs() < 1e-9);
        // sections cut it as a leaning piece, plans where their cut meets it
        assert!(d.lean_at(&w, z0 + 1.0).dist(out) < 1e-9 && d.lean_at(&w, z0 - 5.0).len() < 1e-12 && (d.lean_at(&w, z1 + 9.0).len() - (z1 - z0)).abs() < 1e-9);
        // a section across it cuts a slanted piece: its top edge stands off its bottom edge
        let mid = w.pts[0].lerp(w.pts[1], 0.5);
        let mut mark = d.make(Kind::SectionMark, w.level, None);
        mark.pts = vec![mid - out * 30.0, mid + out * 30.0];
        mark.d = 50.0;
        let mark_id = mark.id;
        d.elems.push(mark);
        let mut v = d.views.iter().find(|v| v.kind.is_plan()).unwrap().clone();
        (v.id, v.kind, v.src) = (d.new_id(), ViewKind::Section, Some(mark_id));
        let cut: Vec<Vec<P2>> = crate::render::view_prims(&d, &v, &crate::render::Hide::default()).into_iter().filter(|p| p.id == w.id && p.pen == 5).filter_map(|p| if let crate::render::Shape::Poly(q) = p.shape { Some(q) } else { None }).collect();
        assert!(cut.iter().any(|q| q.len() == 4 && ((q[3].x - q[0].x).abs() - (q[3].y - q[0].y).abs()).abs() < 1e-6 && (q[3].y - q[0].y).abs() > 1.0), "{cut:?}");
        // a steeper lean than the limit is held at the limit
        d.get_mut(wall.id).unwrap().set_prop(ANGLE, 89);
        assert!((d.lean(d.get(wall.id).unwrap()).unwrap().0.len() - MOST.to_radians().tan()).abs() < 1e-9);
    }
}
