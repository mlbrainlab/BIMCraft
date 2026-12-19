//! More of BIMCraft's own button pictures, drawn from simple shapes (no picture of the original
//! is copied). `ui::icon` draws the first ones and asks here for the rest.

use crate::ui::pick;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{PI, TAU};

/// A pen over the square a picture is drawn in: places are given from 0 to 1 across and down.
struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
}
impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        egui::pos2(self.r.left() + x * self.r.width(), self.r.top() + y * self.r.height())
    }
    fn pts(&self, pts: &[(f32, f32)]) -> Vec<Pos2> {
        pts.iter().map(|t| self.at(t.0, t.1)).collect()
    }
    fn size(&self, k: f32) -> f32 {
        k * self.r.width()
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), s: Stroke) {
        self.p.line_segment([self.at(a.0, a.1), self.at(b.0, b.1)], s);
    }
    fn path(&self, pts: &[(f32, f32)], s: Stroke) {
        self.p.add(Shape::line(self.pts(pts), s));
    }
    fn dashed(&self, pts: &[(f32, f32)], s: Stroke) {
        let d = self.size(0.12);
        self.p.extend(Shape::dashed_line(&self.pts(pts), s, d, d * 0.6));
    }
    fn shape(&self, pts: &[(f32, f32)], fill: Color32, s: Stroke) {
        self.p.add(Shape::convex_polygon(self.pts(pts), fill, s));
    }
    fn rect(&self, a: (f32, f32), b: (f32, f32), fill: Color32, s: Stroke) {
        self.p.rect(Rect::from_min_max(self.at(a.0, a.1), self.at(b.0, b.1)), 0.0, fill, s);
    }
    fn round(&self, a: (f32, f32), b: (f32, f32), k: f32, fill: Color32, s: Stroke) {
        self.p.rect(Rect::from_min_max(self.at(a.0, a.1), self.at(b.0, b.1)), self.size(k), fill, s);
    }
    fn circle(&self, c: (f32, f32), k: f32, fill: Color32, s: Stroke) {
        self.p.circle(self.at(c.0, c.1), self.size(k), fill, s);
    }
    fn dot(&self, c: (f32, f32), fill: Color32) {
        self.p.circle_filled(self.at(c.0, c.1), self.size(0.06).max(1.5), fill);
    }
    fn arc(&self, c: (f32, f32), k: f32, a0: f32, a1: f32, s: Stroke) {
        let c = self.at(c.0, c.1);
        let rad = self.size(k);
        self.p.add(Shape::line((0..=20).map(|i| a0 + (a1 - a0) * i as f32 / 20.0).map(|a| egui::pos2(c.x + rad * a.cos(), c.y + rad * a.sin())).collect(), s));
    }
    /// A wavy line from left to right at height y.
    fn wave(&self, x0: f32, x1: f32, y: f32, amp: f32, turns: f32, s: Stroke) {
        let pts: Vec<(f32, f32)> = (0..=32).map(|i| i as f32 / 32.0).map(|t| (x0 + (x1 - x0) * t, y + amp * (t * turns * TAU).sin())).collect();
        self.path(&pts, s);
    }
    fn text(&self, c: (f32, f32), t: &str, k: f32, col: Color32) {
        self.p.text(self.at(c.0, c.1), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(self.size(k)), col);
    }
    /// A cog, for settings.
    fn cog(&self, c: (f32, f32), k: f32, fill: Color32, s: Stroke) {
        for n in 0..8 {
            let a = n as f32 * TAU / 8.0;
            self.line((c.0 + k * 0.7 * a.cos(), c.1 + k * 0.7 * a.sin()), (c.0 + k * 1.15 * a.cos(), c.1 + k * 1.15 * a.sin()), Stroke::new(self.size(0.07).max(2.0), s.color));
        }
        self.circle(c, k * 0.85, fill, s);
        self.circle(c, k * 0.32, Color32::TRANSPARENT, s);
    }
    /// A sheet of paper with a folded corner.
    fn sheet(&self, fill: Color32, s: Stroke) {
        self.shape(&[(0.18, 0.06), (0.62, 0.06), (0.82, 0.26), (0.82, 0.94), (0.18, 0.94)], fill, s);
        self.path(&[(0.62, 0.06), (0.62, 0.26), (0.82, 0.26)], s);
    }
    /// A label with a pointed end, as tags are drawn.
    fn label(&self, fill: Color32, s: Stroke) {
        self.shape(&[(0.06, 0.5), (0.32, 0.22), (0.94, 0.22), (0.94, 0.78), (0.32, 0.78)], fill, s);
    }
    /// Rows of a list: a small square and a line each.
    fn rows(&self, fills: &[Color32], s: Stroke) {
        let n = fills.len() as f32;
        for (k, f) in fills.iter().enumerate() {
            let y = 0.18 + (k as f32 + 0.5) * 0.7 / n;
            self.rect((0.1, y - 0.08), (0.3, y + 0.08), *f, s);
            self.line((0.4, y), (0.9, y), s);
        }
    }
    /// A plane seen at a slant, as work planes and slabs are drawn.
    fn plane(&self, fill: Color32, s: Stroke) {
        self.shape(&[(0.03, 0.74), (0.3, 0.3), (0.97, 0.3), (0.7, 0.74)], fill, s);
    }
}

/// Draws the picture of a button; false when there is none here.
pub fn draw(p: &Painter, r: Rect, id: &str) -> bool {
    let ink = pick(0x464646, 0xDDE3EA);
    let blue = pick(0x2878BE, 0x6BBDF2);
    let pale = pick(0xCDE1F0, 0x4C7492);
    let sand = pick(0xE4D0A5, 0x94794A);
    let grey = pick(0xAAAAAC, 0x7C8899);
    let paper = pick(0xFFFFFF, 0x55617A);
    let green = pick(0x46AA78, 0x5CC48F);
    let leaf = pick(0xB9DCA0, 0x5F8A45);
    let orange = pick(0xD79B3C, 0xE8B35A);
    let red = pick(0xC83C32, 0xF07070);
    let s = Stroke::new(1.3, ink);
    let thin = Stroke::new(1.0, ink);
    let sb = Stroke::new(1.6, blue);
    let pen = Pen { p, r };
    match id {
        // ---- Architecture ----
        "component" => {
            // a chair from the side: back, seat and legs
            pen.rect((0.2, 0.1), (0.34, 0.62), sand, s);
            pen.rect((0.2, 0.5), (0.8, 0.62), sand, s);
            pen.line((0.26, 0.62), (0.26, 0.92), Stroke::new(1.6, ink));
            pen.line((0.74, 0.62), (0.74, 0.92), Stroke::new(1.6, ink));
        }
        "glass_roof" => {
            // a sloping face covered with glass panels
            pen.shape(&[(0.06, 0.88), (0.3, 0.12), (0.94, 0.12), (0.7, 0.88)], pale, s);
            for t in [0.36, 0.64] {
                pen.line((0.06 + 0.64 * t, 0.88), (0.3 + 0.64 * t, 0.12), sb);
            }
            pen.line((0.18, 0.5), (0.82, 0.5), sb);
        }
        "curtain_grid" => {
            pen.rect((0.1, 0.08), (0.9, 0.92), pale, s);
            pen.line((0.1, 0.5), (0.9, 0.5), thin);
            pen.dashed(&[(0.5, 0.08), (0.5, 0.92)], Stroke::new(1.8, blue));
        }
        "mullion" => {
            pen.rect((0.1, 0.08), (0.9, 0.92), pale, s);
            pen.rect((0.44, 0.08), (0.56, 0.92), grey, s);
            pen.rect((0.1, 0.44), (0.9, 0.56), grey, s);
        }
        "model_line" => {
            pen.line((0.12, 0.82), (0.88, 0.18), Stroke::new(1.8, ink));
            for c in [(0.12, 0.82), (0.88, 0.18)] {
                pen.rect((c.0 - 0.07, c.1 - 0.07), (c.0 + 0.07, c.1 + 0.07), paper, sb);
            }
        }
        "group" => {
            // two things held together in a dashed outline
            pen.dashed(&[(0.06, 0.1), (0.94, 0.1), (0.94, 0.9), (0.06, 0.9), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.18, 0.24), (0.48, 0.54), sand, s);
            pen.circle((0.66, 0.64), 0.16, pale, s);
        }
        "area" | "area_line" => {
            pen.rect((0.1, 0.14), (0.9, 0.86), if id == "area" { leaf } else { paper }, s);
            if id == "area" {
                pen.line((0.1, 0.14), (0.9, 0.86), Stroke::new(1.2, green));
                pen.line((0.1, 0.86), (0.9, 0.14), Stroke::new(1.2, green));
            } else {
                pen.path(&[(0.1, 0.86), (0.1, 0.14), (0.9, 0.14)], Stroke::new(2.4, green));
            }
        }
        "area_tag" => {
            pen.shape(&[(0.06, 0.5), (0.32, 0.22), (0.94, 0.22), (0.94, 0.78), (0.32, 0.78)], leaf, s);
            pen.circle((0.34, 0.5), 0.07, paper, Stroke::new(1.3, green));
        }
        "open_face" | "open_vertical" => {
            pen.plane(grey, s);
            pen.shape(&[(0.34, 0.62), (0.44, 0.42), (0.66, 0.42), (0.56, 0.62)], paper, s);
            if id == "open_vertical" {
                pen.line((0.5, 0.04), (0.5, 0.96), sb);
                pen.shape(&[(0.5, 0.98), (0.42, 0.84), (0.58, 0.84)], blue, Stroke::NONE);
            }
        }
        "open_wall" => {
            pen.rect((0.06, 0.16), (0.94, 0.84), sand, s);
            pen.rect((0.32, 0.34), (0.68, 0.84), paper, s);
        }
        "open_dormer" => {
            pen.shape(&[(0.03, 0.82), (0.5, 0.14), (0.97, 0.82)], pick(0xBE6E5A, 0xA65B48), s);
            pen.shape(&[(0.38, 0.82), (0.38, 0.52), (0.62, 0.52), (0.62, 0.82)], paper, sb);
        }
        "set_plane" | "show_plane" => {
            pen.plane(pale, s);
            let st = if id == "set_plane" { sb } else { Stroke::new(1.0, blue) };
            for t in [0.33, 0.66] {
                pen.line((0.03 + 0.67 * t, 0.74), (0.3 + 0.67 * t, 0.3), st);
            }
            pen.line((0.17, 0.52), (0.83, 0.52), st);
            if id == "show_plane" {
                pen.circle((0.82, 0.2), 0.13, paper, s);
                pen.dot((0.82, 0.2), blue);
            }
        }
        "ref_plane" => {
            pen.dashed(&[(0.1, 0.9), (0.9, 0.1)], Stroke::new(1.8, green));
            pen.dot((0.1, 0.9), green);
            pen.dot((0.9, 0.1), green);
        }
        "plane_viewer" => {
            pen.round((0.06, 0.1), (0.94, 0.9), 0.06, paper, s);
            pen.rect((0.06, 0.1), (0.94, 0.26), pale, s);
            pen.shape(&[(0.16, 0.8), (0.3, 0.4), (0.84, 0.4), (0.7, 0.8)], pale, sb);
        }
        // ---- Structure ----
        "truss" => {
            let st = Stroke::new(1.5, ink);
            pen.path(&[(0.04, 0.8), (0.5, 0.2), (0.96, 0.8), (0.04, 0.8)], st);
            for (a, b) in [((0.27, 0.5), (0.27, 0.8)), ((0.5, 0.2), (0.5, 0.8)), ((0.73, 0.5), (0.73, 0.8)), ((0.27, 0.5), (0.5, 0.8)), ((0.73, 0.5), (0.5, 0.8))] {
                pen.line(a, b, Stroke::new(1.1, blue));
            }
        }
        "beam_system" => {
            pen.rect((0.06, 0.1), (0.94, 0.9), paper, Stroke::new(1.0, grey));
            for x in [0.24, 0.5, 0.76] {
                pen.rect((x - 0.05, 0.1), (x + 0.05, 0.9), grey, thin);
            }
        }
        "connection" => {
            // a column and a beam joined by a plate with bolts
            pen.rect((0.1, 0.04), (0.32, 0.96), grey, s);
            pen.rect((0.32, 0.38), (0.96, 0.6), grey, s);
            pen.rect((0.3, 0.26), (0.56, 0.72), pale, sb);
            for y in [0.36, 0.5, 0.62] {
                pen.dot((0.44, y), ink);
            }
        }
        // ---- Systems: ducts ----
        "duct_placeholder" => pen.dashed(&[(0.05, 0.5), (0.95, 0.5)], Stroke::new(2.4, blue)),
        "duct_fit" => {
            // an elbow
            pen.rect((0.06, 0.36), (0.6, 0.64), pale, s);
            pen.rect((0.36, 0.36), (0.64, 0.94), pale, s);
            pen.rect((0.37, 0.37), (0.63, 0.63), pale, Stroke::NONE);
            pen.path(&[(0.06, 0.36), (0.64, 0.36), (0.64, 0.94)], s);
        }
        "duct_acc" => {
            // a damper in a duct
            pen.rect((0.04, 0.34), (0.96, 0.66), pale, s);
            pen.circle((0.5, 0.5), 0.2, paper, s);
            pen.line((0.38, 0.62), (0.62, 0.38), Stroke::new(1.6, ink));
        }
        "convert_flex" => {
            pen.rect((0.04, 0.38), (0.42, 0.62), pale, s);
            pen.wave(0.42, 0.96, 0.5, 0.1, 2.0, Stroke::new(2.0, blue));
        }
        "flex_duct" => {
            pen.wave(0.04, 0.96, 0.4, 0.1, 2.0, Stroke::new(1.2, ink));
            pen.wave(0.04, 0.96, 0.6, 0.1, 2.0, Stroke::new(1.2, ink));
            for x in [0.2, 0.4, 0.6, 0.8] {
                let y = 0.1 * (x * 2.0 * TAU / 0.92 - 0.04).sin();
                pen.line((x, 0.4 + y), (x, 0.6 + y), Stroke::new(1.0, blue));
            }
        }
        "air_terminal" => {
            pen.rect((0.08, 0.08), (0.92, 0.92), paper, s);
            pen.rect((0.24, 0.24), (0.76, 0.76), pale, Stroke::new(1.0, blue));
            pen.rect((0.4, 0.4), (0.6, 0.6), paper, Stroke::new(1.0, blue));
            pen.line((0.08, 0.08), (0.92, 0.92), thin);
            pen.line((0.08, 0.92), (0.92, 0.08), thin);
        }
        "fabrication" => {
            // a duct piece with its joints
            pen.rect((0.1, 0.32), (0.9, 0.68), pale, s);
            for x in [0.1, 0.9] {
                pen.rect((x - 0.05, 0.24), (x + 0.05, 0.76), grey, s);
            }
            pen.line((0.3, 0.5), (0.7, 0.5), Stroke::new(1.0, blue));
        }
        "multi_route" => {
            pen.path(&[(0.1, 0.84), (0.1, 0.3), (0.56, 0.3), (0.56, 0.7), (0.9, 0.7), (0.9, 0.16)], sb);
            for c in [(0.1, 0.84), (0.56, 0.3), (0.9, 0.16)] {
                pen.circle(c, 0.07, paper, s);
            }
        }
        "schematic" => {
            // a diagram: a tank, a pipe with a valve, and a pump
            pen.round((0.04, 0.2), (0.3, 0.8), 0.1, paper, s);
            pen.line((0.3, 0.5), (0.72, 0.5), Stroke::new(1.6, green));
            pen.shape(&[(0.42, 0.38), (0.51, 0.5), (0.42, 0.62)], paper, thin);
            pen.shape(&[(0.6, 0.38), (0.51, 0.5), (0.6, 0.62)], paper, thin);
            pen.circle((0.83, 0.5), 0.12, paper, s);
        }
        "mech_equipment" => {
            pen.rect((0.06, 0.16), (0.94, 0.84), grey, s);
            pen.circle((0.36, 0.5), 0.22, paper, s);
            for k in 0..3 {
                let a = k as f32 * TAU / 3.0;
                pen.line((0.36, 0.5), (0.36 + 0.18 * a.cos(), 0.5 + 0.18 * a.sin()), sb);
            }
            for y in [0.32, 0.5, 0.68] {
                pen.line((0.68, y), (0.86, y), thin);
            }
        }
        "dev_control" => {
            pen.round((0.16, 0.08), (0.84, 0.92), 0.1, paper, s);
            pen.circle((0.5, 0.44), 0.2, pale, sb);
            pen.line((0.5, 0.44), (0.62, 0.32), Stroke::new(1.4, ink));
            pen.line((0.3, 0.78), (0.7, 0.78), thin);
        }
        // ---- Systems: pipes ----
        "pipe_placeholder" => pen.dashed(&[(0.05, 0.5), (0.95, 0.5)], Stroke::new(2.4, green)),
        "parallel_runs" => {
            for y in [0.26, 0.5, 0.74] {
                pen.line((0.06, y), (0.94, y), Stroke::new(2.6, if y == 0.26 { green } else { leaf }));
            }
        }
        "flex_pipe" => pen.wave(0.05, 0.95, 0.5, 0.14, 2.0, Stroke::new(2.6, green)),
        "plumbing_equipment" => {
            // a water heater
            pen.round((0.24, 0.06), (0.76, 0.94), 0.2, paper, s);
            pen.line((0.24, 0.3), (0.76, 0.3), thin);
            pen.line((0.4, 0.06), (0.4, 0.0), Stroke::new(2.0, green));
            pen.line((0.6, 0.06), (0.6, 0.0), Stroke::new(2.0, red));
            pen.circle((0.5, 0.66), 0.1, pale, thin);
        }
        "plumbing_fixture" => {
            // a basin with its tap
            pen.p.add(Shape::convex_polygon(
                (0..=16).map(|i| PI * i as f32 / 16.0).map(|a| pen.at(0.5 + 0.42 * a.cos(), 0.48 + 0.4 * a.sin())).collect(),
                paper,
                s,
            ));
            pen.line((0.08, 0.48), (0.92, 0.48), s);
            pen.path(&[(0.5, 0.48), (0.5, 0.16), (0.66, 0.16), (0.66, 0.26)], Stroke::new(1.6, blue));
        }
        "sprinkler" => {
            pen.line((0.5, 0.04), (0.5, 0.34), Stroke::new(2.4, red));
            pen.rect((0.38, 0.34), (0.62, 0.46), grey, s);
            for x in [-0.36f32, -0.18, 0.0, 0.18, 0.36] {
                pen.line((0.5 + x * 0.25, 0.52), (0.5 + x, 0.92), Stroke::new(1.0, blue));
            }
        }
        // ---- Systems: electrical ----
        "wire" => {
            pen.arc((0.5, 0.92), 0.4, PI, TAU, Stroke::new(1.6, orange));
            pen.circle((0.1, 0.92), 0.06, paper, s);
            pen.circle((0.9, 0.92), 0.06, paper, s);
        }
        "elec_equipment" => {
            // a panel with rows of breakers
            pen.rect((0.18, 0.04), (0.82, 0.96), grey, s);
            for k in 0..4 {
                let y = 0.18 + k as f32 * 0.2;
                pen.rect((0.28, y), (0.46, y + 0.1), paper, thin);
                pen.rect((0.54, y), (0.72, y + 0.1), paper, thin);
            }
        }
        "dev_fire" => {
            // a device on the wall: an outlet
            pen.round((0.14, 0.14), (0.86, 0.86), 0.12, paper, s);
            pen.rect((0.33, 0.3), (0.39, 0.52), ink, Stroke::NONE);
            pen.rect((0.61, 0.3), (0.67, 0.52), ink, Stroke::NONE);
            pen.arc((0.5, 0.74), 0.07, PI, TAU, Stroke::new(1.4, ink));
        }
        "light_fixture" => {
            pen.circle((0.5, 0.44), 0.24, pick(0xFAE68C, 0xC8A834), s);
            pen.rect((0.4, 0.66), (0.6, 0.82), grey, s);
            for k in 0..5 {
                let a = PI + k as f32 * PI / 4.0;
                pen.line((0.5 + 0.32 * a.cos(), 0.44 + 0.32 * a.sin()), (0.5 + 0.44 * a.cos(), 0.44 + 0.44 * a.sin()), Stroke::new(1.2, orange));
            }
        }
        // ---- Annotate ----
        "dim_radial" => {
            pen.arc((0.2, 0.8), 0.66, -PI / 2.0, 0.0, s);
            pen.dot((0.2, 0.8), ink);
            pen.line((0.2, 0.8), (0.67, 0.33), sb);
            pen.shape(&[(0.67, 0.33), (0.52, 0.4), (0.6, 0.48)], blue, Stroke::NONE);
        }
        "dim_diameter" => {
            pen.circle((0.5, 0.5), 0.38, Color32::TRANSPARENT, s);
            pen.line((0.23, 0.77), (0.77, 0.23), sb);
            pen.shape(&[(0.77, 0.23), (0.62, 0.3), (0.7, 0.38)], blue, Stroke::NONE);
            pen.shape(&[(0.23, 0.77), (0.38, 0.7), (0.3, 0.62)], blue, Stroke::NONE);
        }
        "dim_arc" => {
            pen.arc((0.5, 0.95), 0.5, -2.6, -0.54, s);
            pen.arc((0.5, 0.95), 0.72, -2.5, -0.64, sb);
            for a in [-2.5f32, -0.64] {
                pen.line((0.5 + 0.48 * a.cos(), 0.95 + 0.48 * a.sin()), (0.5 + 0.8 * a.cos(), 0.95 + 0.8 * a.sin()), thin);
            }
        }
        "spot_elev" => {
            pen.line((0.04, 0.8), (0.96, 0.8), s);
            pen.shape(&[(0.3, 0.8), (0.18, 0.6), (0.42, 0.6)], paper, sb);
            pen.line((0.3, 0.6), (0.3, 0.3), thin);
            pen.line((0.3, 0.3), (0.9, 0.3), Stroke::new(2.0, blue));
        }
        "spot_coord" => {
            pen.line((0.1, 0.78), (0.34, 0.78), thin);
            pen.line((0.22, 0.66), (0.22, 0.9), thin);
            pen.circle((0.22, 0.78), 0.06, Color32::TRANSPARENT, sb);
            pen.line((0.22, 0.78), (0.5, 0.36), thin);
            pen.line((0.5, 0.26), (0.92, 0.26), Stroke::new(2.0, blue));
            pen.line((0.5, 0.44), (0.92, 0.44), Stroke::new(2.0, blue));
        }
        "spot_slope" => {
            pen.line((0.06, 0.86), (0.94, 0.34), s);
            pen.line((0.24, 0.56), (0.76, 0.25), sb);
            pen.shape(&[(0.8, 0.22), (0.66, 0.24), (0.72, 0.34)], blue, Stroke::NONE);
            pen.path(&[(0.62, 0.86), (0.94, 0.86), (0.94, 0.66)], thin);
        }
        "detail_line" => {
            pen.line((0.1, 0.86), (0.9, 0.14), Stroke::new(2.2, ink));
            pen.dot((0.1, 0.86), blue);
            pen.dot((0.9, 0.14), blue);
        }
        "filled_region" => {
            pen.shape(&[(0.08, 0.86), (0.2, 0.14), (0.92, 0.3), (0.8, 0.86)], pale, s);
            for k in 0..5 {
                let x = 0.18 + k as f32 * 0.14;
                pen.line((x, 0.82), (x + 0.2, 0.26), Stroke::new(1.0, blue));
            }
        }
        "detail_item" => {
            // the outline of a steel section, drawn flat
            pen.rect((0.14, 0.1), (0.86, 0.24), grey, s);
            pen.rect((0.14, 0.76), (0.86, 0.9), grey, s);
            pen.rect((0.43, 0.24), (0.57, 0.76), grey, s);
        }
        "rev_cloud" => {
            let st = Stroke::new(1.4, red);
            for k in 0..4 {
                let x = 0.2 + k as f32 * 0.2;
                pen.arc((x, 0.2), 0.1, PI, TAU, st);
                pen.arc((x, 0.8), 0.1, 0.0, PI, st);
            }
            for y in [0.4, 0.6] {
                pen.arc((0.1, y), 0.1, PI / 2.0, 1.5 * PI, st);
                pen.arc((0.9, y), 0.1, -PI / 2.0, PI / 2.0, st);
            }
        }
        "detail_group" => {
            pen.dashed(&[(0.06, 0.1), (0.94, 0.1), (0.94, 0.9), (0.06, 0.9), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.line((0.2, 0.3), (0.8, 0.3), s);
            pen.line((0.2, 0.5), (0.66, 0.5), s);
            pen.line((0.2, 0.7), (0.8, 0.7), s);
        }
        "insulation" => {
            pen.line((0.04, 0.2), (0.96, 0.2), s);
            pen.line((0.04, 0.8), (0.96, 0.8), s);
            pen.wave(0.04, 0.96, 0.5, 0.26, 3.0, Stroke::new(1.2, blue));
        }
        "check_spelling" => {
            pen.text((0.4, 0.4), "abc", 0.5, ink);
            pen.path(&[(0.5, 0.74), (0.64, 0.88), (0.94, 0.56)], Stroke::new(2.0, green));
        }
        "find_replace" => {
            pen.circle((0.4, 0.4), 0.26, pale, s);
            pen.line((0.6, 0.6), (0.9, 0.9), Stroke::new(2.6, ink));
        }
        "beam_note" => {
            pen.rect((0.04, 0.56), (0.96, 0.72), grey, s);
            for x in [0.12, 0.88] {
                pen.line((x, 0.56), (x, 0.36), thin);
                pen.rect((x - 0.1, 0.18), (x + 0.1, 0.36), paper, sb);
            }
        }
        "material_tag" => {
            pen.rect((0.06, 0.6), (0.94, 0.9), sand, s);
            for k in 0..5 {
                let x = 0.1 + k as f32 * 0.18;
                pen.line((x, 0.9), (x + 0.12, 0.6), thin);
            }
            pen.line((0.3, 0.74), (0.5, 0.3), thin);
            pen.line((0.5, 0.3), (0.94, 0.3), Stroke::new(2.0, blue));
        }
        "space_tag" => {
            pen.label(pale, s);
            pen.rect((0.28, 0.42), (0.42, 0.58), paper, sb);
        }
        "view_ref" => {
            pen.round((0.08, 0.26), (0.92, 0.74), 0.24, paper, s);
            pen.line((0.24, 0.5), (0.76, 0.5), sb);
            pen.shape(&[(0.8, 0.5), (0.66, 0.4), (0.66, 0.6)], blue, Stroke::NONE);
        }
        "treads" => {
            pen.path(&[(0.06, 0.92), (0.06, 0.7), (0.36, 0.7), (0.36, 0.48), (0.66, 0.48), (0.66, 0.26), (0.94, 0.26)], Stroke::new(1.6, ink));
            for (x, y, t) in [(0.21, 0.82, "1"), (0.51, 0.6, "2"), (0.8, 0.38, "3")] {
                pen.text((x, y), t, 0.24, blue);
            }
        }
        "multi_rebar" => {
            for x in [0.16, 0.36, 0.56] {
                pen.circle((x, 0.78), 0.07, red, Stroke::NONE);
                pen.line((x, 0.72), (0.76, 0.3), thin);
            }
            pen.line((0.76, 0.3), (0.96, 0.3), Stroke::new(2.0, blue));
        }
        "keynote_elem" => {
            pen.rect((0.06, 0.6), (0.4, 0.9), sand, s);
            pen.line((0.3, 0.66), (0.56, 0.36), thin);
            pen.rect((0.52, 0.1), (0.94, 0.4), paper, sb);
            pen.text((0.73, 0.25), "1", 0.26, blue);
        }
        "legend_ducts" | "legend_pipes" | "legend_fill" => {
            let fills = match id {
                "legend_ducts" => [pale, blue, pick(0x9CC3E6, 0x3A5D7A)],
                "legend_pipes" => [leaf, green, pick(0x7CBF9A, 0x2F6B4C)],
                _ => [sand, leaf, pick(0xF2B8B0, 0xA65B48)],
            };
            pen.rows(&fills, s);
        }
        "symbol" => {
            pen.circle((0.5, 0.56), 0.34, paper, s);
            pen.shape(&[(0.5, 0.06), (0.62, 0.56), (0.38, 0.56)], blue, Stroke::NONE);
        }
        "span_dir" => {
            pen.line((0.08, 0.5), (0.92, 0.5), s);
            pen.shape(&[(0.06, 0.5), (0.24, 0.34), (0.24, 0.5)], blue, Stroke::NONE);
            pen.shape(&[(0.94, 0.5), (0.76, 0.66), (0.76, 0.5)], blue, Stroke::NONE);
            pen.line((0.5, 0.2), (0.5, 0.8), thin);
        }
        "stair_path" => {
            pen.rect((0.2, 0.06), (0.8, 0.94), paper, thin);
            for k in 1..6 {
                let y = 0.06 + k as f32 * 0.147;
                pen.line((0.2, y), (0.8, y), thin);
            }
            pen.line((0.5, 0.86), (0.5, 0.18), sb);
            pen.shape(&[(0.5, 0.08), (0.4, 0.24), (0.6, 0.24)], blue, Stroke::NONE);
        }
        "bending" => pen.path(&[(0.1, 0.24), (0.1, 0.8), (0.9, 0.8), (0.9, 0.24), (0.72, 0.24)], Stroke::new(2.4, red)),
        // ---- View ----
        "templates" => {
            pen.rect((0.3, 0.06), (0.9, 0.7), paper, thin);
            pen.rect((0.2, 0.16), (0.8, 0.8), paper, thin);
            pen.rect((0.1, 0.26), (0.7, 0.9), paper, s);
            pen.rect((0.2, 0.38), (0.6, 0.64), pale, sb);
        }
        "filters" => {
            // a funnel: its cone and its spout
            pen.shape(&[(0.08, 0.12), (0.92, 0.12), (0.58, 0.52), (0.42, 0.52)], pale, sb);
            pen.shape(&[(0.42, 0.52), (0.58, 0.52), (0.58, 0.9), (0.42, 0.8)], pale, sb);
        }
        "show_hidden" | "unshow_hidden" => {
            pen.dashed(&[(0.06, 0.3), (0.94, 0.3)], Stroke::new(1.4, blue));
            pen.rect((0.24, 0.12), (0.62, 0.9), sand, s);
            if id == "unshow_hidden" {
                pen.line((0.66, 0.56), (0.94, 0.84), Stroke::new(2.0, red));
                pen.line((0.66, 0.84), (0.94, 0.56), Stroke::new(2.0, red));
            }
        }
        "cut_profile" => {
            pen.rect((0.1, 0.3), (0.9, 0.7), grey, s);
            pen.path(&[(0.3, 0.3), (0.3, 0.12), (0.7, 0.12), (0.7, 0.3)], Stroke::new(1.8, blue));
        }
        "render" => {
            pen.shape(&[(0.12, 0.5), (0.44, 0.34), (0.76, 0.5), (0.44, 0.66)], pale, s);
            pen.shape(&[(0.12, 0.5), (0.44, 0.66), (0.44, 0.94), (0.12, 0.78)], paper, s);
            pen.shape(&[(0.44, 0.66), (0.76, 0.5), (0.76, 0.78), (0.44, 0.94)], grey, s);
            pen.circle((0.8, 0.18), 0.12, pick(0xFAE68C, 0xC8A834), Stroke::new(1.0, orange));
        }
        "callout" => {
            pen.dashed(&[(0.06, 0.1), (0.6, 0.1), (0.6, 0.56), (0.06, 0.56), (0.06, 0.1)], Stroke::new(1.3, blue));
            pen.line((0.6, 0.56), (0.74, 0.7), thin);
            pen.circle((0.8, 0.78), 0.14, paper, s);
        }
        "new_elevation" => {
            pen.circle((0.44, 0.5), 0.24, paper, s);
            pen.shape(&[(0.94, 0.5), (0.6, 0.24), (0.6, 0.76)], blue, Stroke::NONE);
        }
        "scope_box" => {
            let st = Stroke::new(1.2, green);
            pen.dashed(&[(0.08, 0.36), (0.6, 0.36), (0.6, 0.9), (0.08, 0.9), (0.08, 0.36)], st);
            pen.dashed(&[(0.08, 0.36), (0.36, 0.1), (0.92, 0.1), (0.6, 0.36)], st);
            pen.dashed(&[(0.92, 0.1), (0.92, 0.64), (0.6, 0.9)], st);
        }
        "title_block" => {
            pen.rect((0.06, 0.14), (0.94, 0.86), paper, s);
            pen.rect((0.66, 0.14), (0.94, 0.86), pale, s);
            for y in [0.4, 0.62] {
                pen.line((0.66, y), (0.94, y), thin);
            }
        }
        "revisions" => {
            pen.rows(&[paper, paper, paper], s);
            pen.shape(&[(0.72, 0.04), (0.94, 0.4), (0.5, 0.4)], paper, Stroke::new(1.4, red));
        }
        "guide_grid" => {
            pen.rect((0.06, 0.06), (0.94, 0.94), paper, s);
            for k in 1..4 {
                let t = 0.06 + k as f32 * 0.22;
                pen.dashed(&[(t, 0.06), (t, 0.94)], Stroke::new(1.0, blue));
                pen.dashed(&[(0.06, t), (0.94, t)], Stroke::new(1.0, blue));
            }
        }
        "matchline" => {
            pen.rect((0.06, 0.14), (0.94, 0.86), paper, thin);
            pen.dashed(&[(0.5, 0.04), (0.5, 0.96)], Stroke::new(2.4, pick(0x8C46B4, 0xC08CE6)));
        }
        "tile_views" => {
            for (a, b) in [((0.06, 0.08), (0.48, 0.48)), ((0.52, 0.08), (0.94, 0.48)), ((0.06, 0.52), (0.48, 0.92)), ((0.52, 0.52), (0.94, 0.92))] {
                pen.rect(a, b, paper, s);
                pen.rect(a, (b.0, a.1 + 0.1), pale, thin);
            }
        }
        "toggle_browser" => {
            pen.round((0.06, 0.1), (0.94, 0.9), 0.05, paper, s);
            pen.rect((0.06, 0.1), (0.94, 0.24), pale, s);
            pen.rect((0.06, 0.24), (0.34, 0.9), pale, sb);
        }
        "canvas_theme" => {
            pen.rect((0.08, 0.08), (0.92, 0.92), pick(0xFFFFFF, 0xDDE3EA), s);
            pen.shape(&[(0.92, 0.08), (0.92, 0.92), (0.08, 0.92)], pick(0x2B3340, 0x1A1F27), Stroke::NONE);
            pen.rect((0.08, 0.08), (0.92, 0.92), Color32::TRANSPARENT, s);
        }
        // ---- Manage ----
        "materials" => {
            pen.circle((0.5, 0.5), 0.4, sand, s);
            pen.circle((0.36, 0.36), 0.1, pick(0xFFF6E2, 0xC4AA78), Stroke::NONE);
        }
        "object_styles" => {
            for (y, w) in [(0.22, 0.8f32), (0.42, 1.6), (0.62, 2.4), (0.82, 3.4)] {
                pen.line((0.08, y), (0.92, y), Stroke::new(w, ink));
            }
        }
        "snaps" => {
            pen.line((0.5, 0.06), (0.5, 0.94), thin);
            pen.line((0.06, 0.5), (0.94, 0.5), thin);
            pen.rect((0.36, 0.36), (0.64, 0.64), Color32::TRANSPARENT, Stroke::new(1.8, orange));
        }
        "project_info" => {
            pen.circle((0.5, 0.5), 0.42, pale, sb);
            pen.text((0.5, 0.52), "i", 0.6, blue);
        }
        "project_params" | "shared_params" | "global_params" => {
            pen.rows(&[pale, paper, paper], s);
            match id {
                "shared_params" => {
                    pen.circle((0.8, 0.2), 0.14, paper, sb);
                    pen.line((0.72, 0.2), (0.88, 0.2), Stroke::new(1.2, blue));
                }
                "global_params" => {
                    pen.circle((0.8, 0.2), 0.15, pale, sb);
                    pen.line((0.65, 0.2), (0.95, 0.2), Stroke::new(1.0, blue));
                    pen.line((0.8, 0.05), (0.8, 0.35), Stroke::new(1.0, blue));
                }
                _ => {}
            }
        }
        "transfer_standards" => {
            pen.rect((0.04, 0.1), (0.4, 0.62), paper, s);
            pen.rect((0.6, 0.38), (0.96, 0.9), pale, s);
            pen.line((0.32, 0.78), (0.6, 0.78), sb);
            pen.shape(&[(0.62, 0.78), (0.5, 0.7), (0.5, 0.86)], blue, Stroke::NONE);
        }
        "purge" => {
            pen.shape(&[(0.22, 0.28), (0.78, 0.28), (0.7, 0.94), (0.3, 0.94)], paper, s);
            pen.line((0.12, 0.22), (0.88, 0.22), Stroke::new(1.8, ink));
            pen.rect((0.4, 0.1), (0.6, 0.22), Color32::TRANSPARENT, s);
            for x in [0.4, 0.5, 0.6] {
                pen.line((x, 0.4), (x, 0.82), thin);
            }
        }
        "project_units" => {
            pen.rect((0.04, 0.34), (0.96, 0.66), sand, s);
            for k in 1..8 {
                let x = 0.04 + k as f32 * 0.115;
                pen.line((x, 0.34), (x, if k % 2 == 0 { 0.54 } else { 0.46 }), thin);
            }
        }
        "numbering" => {
            for (k, t) in ["1", "2", "3"].iter().enumerate() {
                let x = 0.08 + k as f32 * 0.3;
                pen.rect((x, 0.3), (x + 0.24, 0.7), paper, s);
                pen.text((x + 0.12, 0.5), t, 0.3, blue);
            }
        }
        "struct_settings" => {
            pen.rect((0.04, 0.12), (0.7, 0.3), grey, s);
            pen.cog((0.64, 0.64), 0.24, paper, s);
        }
        "mech_settings" => {
            pen.rect((0.04, 0.1), (0.7, 0.32), pale, s);
            pen.cog((0.64, 0.64), 0.24, paper, s);
        }
        "line_styles" => {
            for (y, w) in [(0.16, 0.8f32), (0.32, 1.6), (0.48, 2.6)] {
                pen.line((0.06, y), (0.6, y), Stroke::new(w, ink));
            }
            pen.cog((0.66, 0.68), 0.22, paper, s);
        }
        "location" => {
            pen.circle((0.5, 0.56), 0.36, pale, s);
            pen.arc((0.5, 0.56), 0.36, 0.0, PI, Stroke::new(1.0, blue));
            pen.line((0.14, 0.56), (0.86, 0.56), Stroke::new(1.0, blue));
            pen.shape(&[(0.5, 0.5), (0.38, 0.26), (0.5, 0.08), (0.62, 0.26)], red, Stroke::NONE);
        }
        "coordinates" => {
            pen.line((0.16, 0.86), (0.16, 0.1), Stroke::new(1.8, green));
            pen.line((0.16, 0.86), (0.92, 0.86), Stroke::new(1.8, red));
            pen.shape(&[(0.16, 0.04), (0.08, 0.18), (0.24, 0.18)], green, Stroke::NONE);
            pen.shape(&[(0.98, 0.86), (0.84, 0.78), (0.84, 0.94)], red, Stroke::NONE);
            pen.dot((0.6, 0.4), blue);
        }
        "position" => {
            pen.circle((0.5, 0.5), 0.4, paper, s);
            pen.shape(&[(0.5, 0.12), (0.62, 0.5), (0.38, 0.5)], red, Stroke::NONE);
            pen.shape(&[(0.5, 0.88), (0.62, 0.5), (0.38, 0.5)], grey, Stroke::NONE);
        }
        "design_options" => {
            pen.line((0.5, 0.92), (0.5, 0.56), s);
            pen.path(&[(0.5, 0.56), (0.2, 0.32)], s);
            pen.path(&[(0.5, 0.56), (0.8, 0.32)], s);
            pen.rect((0.06, 0.08), (0.34, 0.32), sand, s);
            pen.circle((0.8, 0.2), 0.14, pale, sb);
        }
        "gen_study" | "gen_outcomes" => {
            if id == "gen_study" {
                for (k, f) in [pale, sand, leaf, pale].iter().enumerate() {
                    let (x, y) = (0.08 + (k % 2) as f32 * 0.44, 0.08 + (k / 2) as f32 * 0.44);
                    pen.rect((x, y + 0.1 * (k % 3) as f32), (x + 0.4, y + 0.4), *f, s);
                }
            } else {
                pen.path(&[(0.08, 0.06), (0.08, 0.92), (0.94, 0.92)], s);
                for (x, y) in [(0.24, 0.7), (0.34, 0.5), (0.48, 0.62), (0.58, 0.34), (0.72, 0.42), (0.84, 0.2)] {
                    pen.dot((x, y), blue);
                }
            }
        }
        "manage_links" => {
            pen.round((0.06, 0.34), (0.54, 0.66), 0.16, Color32::TRANSPARENT, Stroke::new(2.0, ink));
            pen.round((0.46, 0.34), (0.94, 0.66), 0.16, Color32::TRANSPARENT, Stroke::new(2.0, blue));
        }
        "decal_types" => {
            pen.rect((0.08, 0.14), (0.92, 0.86), pale, s);
            pen.shape(&[(0.08, 0.86), (0.4, 0.44), (0.6, 0.7), (0.92, 0.86)], leaf, Stroke::NONE);
            pen.circle((0.72, 0.34), 0.09, pick(0xFAE68C, 0xC8A834), Stroke::NONE);
            pen.rect((0.08, 0.14), (0.92, 0.86), Color32::TRANSPARENT, s);
        }
        "start_view" => {
            pen.sheet(paper, s);
            pen.shape(&[(0.4, 0.44), (0.68, 0.6), (0.4, 0.76)], green, Stroke::NONE);
        }
        "phases" => {
            for (k, f) in [grey, sand, pale].iter().enumerate() {
                let x = 0.06 + k as f32 * 0.3;
                pen.rect((x, 0.32), (x + 0.28, 0.68), *f, s);
            }
            pen.line((0.06, 0.84), (0.94, 0.84), sb);
            pen.shape(&[(0.98, 0.84), (0.86, 0.76), (0.86, 0.92)], blue, Stroke::NONE);
        }
        "sel_sets" => {
            pen.dashed(&[(0.06, 0.08), (0.8, 0.08), (0.8, 0.66), (0.06, 0.66), (0.06, 0.08)], Stroke::new(1.2, blue));
            pen.rect((0.16, 0.2), (0.4, 0.44), sand, s);
            pen.shape(&[(0.54, 0.4), (0.54, 0.96), (0.68, 0.82), (0.92, 0.8)], paper, s);
        }
        "select_by_id" | "ids_of_selection" => {
            pen.rect((0.06, 0.2), (0.7, 0.66), paper, s);
            pen.text((0.38, 0.43), if id == "select_by_id" { "ID" } else { "#" }, 0.34, blue);
            pen.shape(&[(0.6, 0.46), (0.6, 0.96), (0.72, 0.84), (0.94, 0.82)], paper, s);
        }
        "macro_manager" | "macro_security" => {
            pen.sheet(paper, s);
            pen.text((0.48, 0.58), "{ }", 0.36, blue);
            if id == "macro_security" {
                pen.shape(&[(0.62, 0.5), (0.96, 0.5), (0.96, 0.74), (0.79, 0.96), (0.62, 0.74)], pale, sb);
            }
        }
        "ai_assistant" | "assistant" => {
            pen.round((0.06, 0.12), (0.84, 0.7), 0.14, pale, s);
            pen.shape(&[(0.2, 0.7), (0.4, 0.7), (0.18, 0.9)], pale, s);
            pen.line((0.2, 0.7), (0.4, 0.7), Stroke::new(1.6, pale));
            // sparkles: two thin diamonds crossed
            for (x, y, k) in [(0.82, 0.22, 0.14f32), (0.4, 0.42, 0.1)] {
                pen.shape(&[(x, y - k), (x + k * 0.25, y), (x, y + k), (x - k * 0.25, y)], blue, Stroke::NONE);
                pen.shape(&[(x - k, y), (x, y - k * 0.25), (x + k, y), (x, y + k * 0.25)], blue, Stroke::NONE);
            }
        }
        "visual_prog" | "script_player" => {
            pen.rect((0.04, 0.14), (0.36, 0.44), pale, s);
            pen.rect((0.04, 0.58), (0.36, 0.88), pale, s);
            pen.rect((0.6, 0.34), (0.96, 0.7), if id == "script_player" { leaf } else { sand }, s);
            pen.path(&[(0.36, 0.29), (0.48, 0.29), (0.48, 0.44), (0.6, 0.44)], sb);
            pen.path(&[(0.36, 0.73), (0.48, 0.73), (0.48, 0.6), (0.6, 0.6)], sb);
            if id == "script_player" {
                pen.shape(&[(0.72, 0.42), (0.86, 0.52), (0.72, 0.62)], green, Stroke::NONE);
            }
        }
        _ => return false,
    }
    true
}
