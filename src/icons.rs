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
        _ => return false,
    }
    true
}
