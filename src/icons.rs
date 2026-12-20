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
        self.p.rect(Rect::from_min_max(self.at(a.0, a.1), self.at(b.0, b.1)), 0.0, fill, s, egui::StrokeKind::Middle);
    }
    fn round(&self, a: (f32, f32), b: (f32, f32), k: f32, fill: Color32, s: Stroke) {
        self.p.rect(Rect::from_min_max(self.at(a.0, a.1), self.at(b.0, b.1)), self.size(k), fill, s, egui::StrokeKind::Middle);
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
    /// A small chain link at the lower right: the thing is linked, not copied in.
    fn chain(&self, col: Color32) {
        let st = Stroke::new(1.6, col);
        self.round((0.5, 0.72), (0.78, 0.9), 0.08, Color32::TRANSPARENT, st);
        self.round((0.7, 0.72), (0.98, 0.9), 0.08, Color32::TRANSPARENT, st);
    }
    /// An arrow coming in at the lower right: the thing is brought into the project.
    fn arrow_in(&self, col: Color32) {
        self.line((0.8, 0.5), (0.8, 0.84), Stroke::new(2.0, col));
        self.shape(&[(0.8, 0.98), (0.66, 0.78), (0.94, 0.78)], col, Stroke::NONE);
    }
    /// An arrow going out at the upper right.
    fn arrow_out(&self, col: Color32) {
        self.line((0.56, 0.44), (0.84, 0.16), Stroke::new(2.0, col));
        self.shape(&[(0.96, 0.04), (0.68, 0.12), (0.88, 0.32)], col, Stroke::NONE);
    }
    fn eye(&self, c: (f32, f32), k: f32, ink: Color32, iris: Color32) {
        let st = Stroke::new(1.2, ink);
        self.arc((c.0, c.1 + k), k * 1.25, -2.5, -0.64, st);
        self.arc((c.0, c.1 - k), k * 1.25, 0.64, 2.5, st);
        self.circle(c, k * 0.42, iris, Stroke::NONE);
    }
    fn tick(&self, c: (f32, f32), k: f32, col: Color32) {
        self.path(&[(c.0 - k, c.1), (c.0 - k * 0.3, c.1 + k * 0.7), (c.0 + k, c.1 - k * 0.7)], Stroke::new(2.0, col));
    }
    fn person(&self, c: (f32, f32), k: f32, fill: Color32, s: Stroke) {
        self.circle((c.0, c.1 - k * 0.55), k * 0.3, fill, s);
        self.shape(&[(c.0 - k * 0.55, c.1 + k * 0.75), (c.0 - k * 0.4, c.1 - k * 0.1), (c.0 + k * 0.4, c.1 - k * 0.1), (c.0 + k * 0.55, c.1 + k * 0.75)], fill, s);
    }
    fn clock(&self, c: (f32, f32), k: f32, fill: Color32, s: Stroke, hand: Stroke) {
        self.circle(c, k, fill, s);
        self.line(c, (c.0, c.1 - k * 0.65), hand);
        self.line(c, (c.0 + k * 0.5, c.1), hand);
    }
    fn pencil(&self, col: Color32, ink: Color32) {
        self.shape(&[(0.62, 0.62), (0.86, 0.38), (0.98, 0.5), (0.74, 0.74)], col, Stroke::new(1.0, ink));
        self.shape(&[(0.62, 0.62), (0.74, 0.74), (0.56, 0.8)], ink, Stroke::NONE);
    }
    /// A block seen from above at a slant: top, front and side.
    fn block(&self, a: (f32, f32), b: (f32, f32), d: f32, top: Color32, front: Color32, side: Color32, s: Stroke) {
        self.shape(&[(a.0, a.1), (a.0 + d, a.1 - d), (b.0 + d, a.1 - d), (b.0, a.1)], top, s);
        self.rect(a, b, front, s);
        self.shape(&[(b.0, a.1), (b.0 + d, a.1 - d), (b.0 + d, b.1 - d), (b.0, b.1)], side, s);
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
            pen.shape(&[(0.08, 0.86), (0.4, 0.44), (0.92, 0.86)], leaf, Stroke::NONE);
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
        // ---- Concrete ----
        "rebar" => {
            pen.line((0.1, 0.86), (0.9, 0.14), Stroke::new(2.6, red));
            for k in 1..6 {
                let t = k as f32 / 6.0;
                let (x, y) = (0.1 + 0.8 * t, 0.86 - 0.72 * t);
                pen.line((x - 0.06, y - 0.06), (x + 0.06, y + 0.06), Stroke::new(1.0, red));
            }
        }
        "path_rebar" => {
            pen.path(&[(0.06, 0.8), (0.4, 0.5), (0.94, 0.5)], sb);
            for x in [0.18, 0.32, 0.5, 0.66, 0.82] {
                let y = if x < 0.4 { 0.8 - (x - 0.06) * 0.88 } else { 0.5 };
                pen.line((x, y - 0.3), (x, y), Stroke::new(1.8, red));
            }
        }
        "area_rebar" | "fabric_area" => {
            if id == "area_rebar" {
                pen.rect((0.08, 0.1), (0.92, 0.9), grey, s);
            } else {
                pen.dashed(&[(0.08, 0.1), (0.92, 0.1), (0.92, 0.9), (0.08, 0.9), (0.08, 0.1)], Stroke::new(1.2, ink));
            }
            let n = if id == "area_rebar" { 4 } else { 6 };
            let st = Stroke::new(if id == "area_rebar" { 1.6 } else { 1.0 }, red);
            for k in 1..n {
                let t = 0.08 + 0.84 * k as f32 / n as f32;
                pen.line((t, 0.14), (t, 0.86), st);
                pen.line((0.12, 0.1 + 0.8 * k as f32 / n as f32), (0.88, 0.1 + 0.8 * k as f32 / n as f32), st);
            }
        }
        "fabric_sheet" => {
            pen.plane(paper, s);
            for t in [0.25, 0.5, 0.75] {
                pen.line((0.03 + 0.67 * t, 0.74), (0.3 + 0.67 * t, 0.3), Stroke::new(1.0, red));
            }
            for t in [0.41, 0.52, 0.63] {
                let f = (0.74 - t) / 0.44;
                pen.line((0.03 + 0.27 * f, t), (0.7 + 0.27 * f, t), Stroke::new(1.0, red));
            }
        }
        "rebar_cover" | "cover_settings" => {
            pen.rect((0.06, 0.1), (if id == "rebar_cover" { 0.94 } else { 0.7 }, if id == "rebar_cover" { 0.9 } else { 0.66 }), grey, s);
            if id == "rebar_cover" {
                pen.dashed(&[(0.2, 0.24), (0.8, 0.24), (0.8, 0.76), (0.2, 0.76), (0.2, 0.24)], Stroke::new(1.6, red));
            } else {
                pen.dashed(&[(0.16, 0.2), (0.6, 0.2), (0.6, 0.56), (0.16, 0.56), (0.16, 0.2)], Stroke::new(1.4, red));
                pen.cog((0.72, 0.72), 0.2, paper, s);
            }
        }
        "rebar_settings" => {
            pen.line((0.06, 0.5), (0.6, 0.06), Stroke::new(2.6, red));
            pen.cog((0.64, 0.66), 0.24, paper, s);
        }
        "precast_split" => {
            pen.rect((0.06, 0.24), (0.94, 0.76), grey, s);
            pen.path(&[(0.5, 0.14), (0.44, 0.38), (0.56, 0.62), (0.5, 0.86)], Stroke::new(2.0, blue));
        }
        "precast_mount" => {
            pen.rect((0.06, 0.46), (0.94, 0.86), grey, s);
            pen.arc((0.5, 0.32), 0.14, PI, TAU, Stroke::new(2.0, orange));
            pen.line((0.36, 0.32), (0.36, 0.46), Stroke::new(2.0, orange));
            pen.line((0.64, 0.32), (0.64, 0.46), Stroke::new(2.0, orange));
        }
        "precast_shop" => {
            pen.sheet(paper, s);
            pen.rect((0.28, 0.4), (0.72, 0.62), grey, thin);
            pen.line((0.28, 0.76), (0.72, 0.76), Stroke::new(1.0, blue));
        }
        // ---- Steel ----
        "steel_plate" => pen.shape(&[(0.06, 0.74), (0.3, 0.3), (0.94, 0.3), (0.7, 0.74)], grey, Stroke::new(1.6, ink)),
        "steel_bolts" => {
            pen.rect((0.06, 0.2), (0.62, 0.6), grey, s);
            pen.rect((0.38, 0.42), (0.94, 0.82), pale, s);
            for (x, y) in [(0.46, 0.5), (0.54, 0.5)] {
                pen.circle((x, y), 0.05, ink, Stroke::NONE);
            }
            pen.circle((0.5, 0.5), 0.13, Color32::TRANSPARENT, Stroke::new(1.2, blue));
        }
        "steel_welds" => {
            pen.rect((0.06, 0.18), (0.48, 0.82), grey, s);
            pen.rect((0.48, 0.62), (0.94, 0.82), grey, s);
            pen.shape(&[(0.48, 0.62), (0.48, 0.44), (0.66, 0.62)], red, Stroke::NONE);
        }
        "corner_cut" => pen.shape(&[(0.1, 0.1), (0.62, 0.1), (0.9, 0.38), (0.9, 0.9), (0.1, 0.9)], grey, s),
        "shorten" => {
            pen.rect((0.06, 0.38), (0.62, 0.62), grey, s);
            pen.dashed(&[(0.62, 0.38), (0.94, 0.38), (0.94, 0.62), (0.62, 0.62)], thin);
            pen.line((0.92, 0.5), (0.72, 0.5), sb);
            pen.shape(&[(0.66, 0.5), (0.76, 0.42), (0.76, 0.58)], blue, Stroke::NONE);
        }
        "contour_cut" => {
            pen.rect((0.1, 0.1), (0.9, 0.9), grey, s);
            pen.circle((0.9, 0.9), 0.36, paper, Stroke::NONE);
            pen.arc((0.9, 0.9), 0.36, PI, 1.5 * PI, Stroke::new(1.8, blue));
        }
        "cope" => {
            pen.rect((0.06, 0.62), (0.94, 0.9), grey, s);
            pen.shape(&[(0.06, 0.24), (0.56, 0.24), (0.56, 0.62), (0.06, 0.62)], pale, thin);
            pen.path(&[(0.56, 0.24), (0.94, 0.24), (0.94, 0.62)], s);
            pen.path(&[(0.56, 0.24), (0.56, 0.44), (0.66, 0.44)], Stroke::new(1.6, blue));
        }
        "miter" => {
            pen.shape(&[(0.06, 0.6), (0.62, 0.6), (0.82, 0.8), (0.06, 0.8)], grey, s);
            pen.shape(&[(0.62, 0.6), (0.62, 0.06), (0.82, 0.06), (0.82, 0.8)], grey, s);
            pen.line((0.62, 0.6), (0.82, 0.8), Stroke::new(1.6, blue));
        }
        "cut_through" => {
            pen.rect((0.34, 0.04), (0.66, 0.96), grey, s);
            pen.rect((0.04, 0.4), (0.96, 0.6), pale, s);
            pen.dashed(&[(0.34, 0.4), (0.34, 0.6)], Stroke::new(1.4, blue));
            pen.dashed(&[(0.66, 0.4), (0.66, 0.6)], Stroke::new(1.4, blue));
        }
        "cut_by" => {
            pen.rect((0.06, 0.3), (0.7, 0.9), grey, s);
            pen.circle((0.7, 0.3), 0.26, paper, sb);
        }
        // ---- Insert ----
        "link_model" | "link_ifc" | "coord_model" => {
            pen.block((0.08, 0.36), (0.6, 0.86), 0.2, pale, paper, grey, s);
            if id == "link_ifc" {
                pen.text((0.34, 0.62), "IFC", 0.22, blue);
            }
            if id == "coord_model" {
                pen.eye((0.76, 0.78), 0.14, ink, blue);
            } else {
                pen.chain(blue);
            }
        }
        "link_cad" | "import_cad" => {
            pen.sheet(paper, s);
            pen.path(&[(0.28, 0.66), (0.28, 0.36), (0.56, 0.36)], Stroke::new(1.2, blue));
            pen.circle((0.48, 0.56), 0.1, Color32::TRANSPARENT, Stroke::new(1.2, blue));
            if id == "link_cad" { pen.chain(blue) } else { pen.arrow_in(green) }
        }
        "link_topo" => {
            pen.shape(&[(0.04, 0.84), (0.04, 0.56), (0.36, 0.26), (0.8, 0.4), (0.8, 0.84)], leaf, s);
            pen.chain(blue);
        }
        "link_dwf" => {
            pen.sheet(paper, s);
            pen.arc((0.42, 0.5), 0.16, 0.0, TAU, Stroke::new(1.4, red));
            pen.chain(blue);
        }
        "decal" => {
            pen.plane(paper, s);
            pen.shape(&[(0.3, 0.64), (0.42, 0.42), (0.66, 0.42), (0.56, 0.64)], pale, sb);
            pen.circle((0.56, 0.5), 0.04, pick(0xFAE68C, 0xC8A834), Stroke::NONE);
        }
        "point_cloud" => {
            for k in 0..22 {
                let t = k as f32 * 2.399;
                let (x, y) = (0.5 + 0.4 * (k as f32 / 22.0).sqrt() * t.cos(), 0.5 + 0.4 * (k as f32 / 22.0).sqrt() * t.sin());
                pen.circle((x, y), 0.035, if k % 3 == 0 { blue } else { ink }, Stroke::NONE);
            }
        }
        "link_pdf" | "import_pdf" => {
            pen.sheet(paper, s);
            pen.text((0.46, 0.56), "PDF", 0.24, red);
            if id == "link_pdf" { pen.chain(blue) } else { pen.arrow_in(green) }
        }
        "link_image" | "import_image" => {
            pen.rect((0.06, 0.14), (0.78, 0.74), pale, s);
            pen.shape(&[(0.06, 0.74), (0.32, 0.4), (0.78, 0.74)], leaf, Stroke::NONE);
            pen.rect((0.06, 0.14), (0.78, 0.74), Color32::TRANSPARENT, s);
            if id == "link_image" { pen.chain(blue) } else { pen.arrow_in(green) }
        }
        "import_gbxml" | "export_gbxml" => {
            pen.block((0.06, 0.4), (0.58, 0.9), 0.18, pale, paper, grey, s);
            pen.text((0.32, 0.65), "xml", 0.2, blue);
            if id == "import_gbxml" { pen.arrow_in(green) } else { pen.arrow_out(green) }
        }
        "load_component" => {
            pen.rect((0.1, 0.12), (0.22, 0.5), sand, s);
            pen.rect((0.1, 0.42), (0.5, 0.5), sand, s);
            pen.line((0.14, 0.5), (0.14, 0.66), s);
            pen.line((0.46, 0.5), (0.46, 0.66), s);
            pen.path(&[(0.06, 0.74), (0.06, 0.94), (0.94, 0.94), (0.94, 0.74)], s);
            pen.arrow_in(green);
        }
        "load_group" => {
            pen.dashed(&[(0.06, 0.1), (0.62, 0.1), (0.62, 0.62), (0.06, 0.62), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.14, 0.2), (0.34, 0.4), sand, s);
            pen.circle((0.46, 0.48), 0.08, pale, s);
            pen.arrow_in(green);
        }
        "insert_views" => {
            pen.rect((0.06, 0.06), (0.5, 0.56), paper, thin);
            pen.rect((0.16, 0.18), (0.6, 0.68), paper, s);
            pen.rect((0.24, 0.3), (0.5, 0.5), pale, Stroke::NONE);
            pen.arrow_in(green);
        }
        // ---- Massing & Site ----
        "show_mass" => {
            pen.block((0.08, 0.36), (0.6, 0.9), 0.22, pick(0xE6DCF5, 0x6A5C86), pick(0xD2C3EB, 0x5A4C76), pick(0xBDAADD, 0x4C4066), s);
            pen.eye((0.78, 0.2), 0.14, ink, blue);
        }
        "mass_inplace" | "place_mass" => {
            pen.block((0.08, 0.36), (0.6, 0.9), 0.22, pick(0xE6DCF5, 0x6A5C86), pick(0xD2C3EB, 0x5A4C76), pick(0xBDAADD, 0x4C4066), s);
            if id == "mass_inplace" { pen.pencil(sand, ink) } else { pen.arrow_in(green) }
        }
        "convert_sketch" => {
            pen.path(&[(0.06, 0.9), (0.2, 0.5), (0.44, 0.62), (0.3, 0.9)], Stroke::new(1.2, blue));
            pen.block((0.5, 0.44), (0.8, 0.9), 0.14, pale, paper, grey, s);
        }
        "glass_face" => return crate::ui::icon_drawn(p, r, "glass_roof"),
        "roof_face" => return crate::ui::icon_drawn(p, r, "roof"),
        "wall_face" => return crate::ui::icon_drawn(p, r, "wall"),
        "mass_floors" => return crate::ui::icon_drawn(p, r, "floor"),
        "ground_face" => return crate::ui::icon_drawn(p, r, "toposolid"),
        "site_component" => {
            pen.rect((0.44, 0.62), (0.56, 0.94), sand, s);
            pen.circle((0.5, 0.4), 0.3, leaf, Stroke::new(1.3, green));
        }
        "parking" => {
            for x in [0.1, 0.4, 0.7] {
                pen.line((x, 0.1), (x, 0.9), Stroke::new(1.6, ink));
            }
            pen.line((0.1, 0.9), (0.7, 0.9), Stroke::new(1.6, ink));
            pen.text((0.25, 0.5), "P", 0.36, blue);
            pen.rect((0.48, 0.28), (0.62, 0.72), pale, thin);
        }
        "property_line" => {
            let st = Stroke::new(1.8, red);
            pen.dashed(&[(0.08, 0.86), (0.14, 0.16), (0.9, 0.26), (0.84, 0.84), (0.08, 0.86)], st);
        }
        "label_contours" => {
            for (y, k) in [(0.3, 0.1f32), (0.5, 0.14), (0.7, 0.18)] {
                pen.wave(0.04, 0.96, y, k * 0.4, 1.0, Stroke::new(1.2, if y == 0.5 { ink } else { grey }));
            }
            pen.rect((0.38, 0.42), (0.62, 0.58), paper, Stroke::new(1.0, blue));
        }
        "graded" => {
            pen.shape(&[(0.04, 0.9), (0.04, 0.5), (0.3, 0.3), (0.96, 0.4), (0.96, 0.9)], leaf, s);
            pen.shape(&[(0.3, 0.9), (0.3, 0.56), (0.72, 0.56), (0.72, 0.9)], sand, sb);
        }
        // ---- Analyze ----
        "ana_member" => {
            pen.line((0.12, 0.82), (0.88, 0.18), Stroke::new(1.8, orange));
            pen.circle((0.12, 0.82), 0.08, paper, Stroke::new(1.4, orange));
            pen.circle((0.88, 0.18), 0.08, paper, Stroke::new(1.4, orange));
        }
        "ana_panel" => {
            pen.shape(&[(0.04, 0.76), (0.3, 0.26), (0.96, 0.26), (0.7, 0.76)], pick(0xF8E2C2, 0x7A5A2A), Stroke::new(1.6, orange));
            for c in [(0.04, 0.76), (0.3, 0.26), (0.96, 0.26), (0.7, 0.76)] {
                pen.dot(c, orange);
            }
        }
        "ana_link" => {
            pen.circle((0.2, 0.7), 0.1, paper, Stroke::new(1.4, orange));
            pen.circle((0.8, 0.3), 0.1, paper, Stroke::new(1.4, orange));
            pen.dashed(&[(0.28, 0.64), (0.72, 0.36)], Stroke::new(1.8, blue));
        }
        "support" => {
            pen.shape(&[(0.5, 0.18), (0.78, 0.66), (0.22, 0.66)], pale, sb);
            pen.line((0.1, 0.72), (0.9, 0.72), s);
            for k in 0..5 {
                let x = 0.16 + k as f32 * 0.17;
                pen.line((x, 0.72), (x - 0.1, 0.9), thin);
            }
        }
        "load_point" => {
            pen.rect((0.06, 0.74), (0.94, 0.88), grey, s);
            for x in [0.2, 0.5, 0.8] {
                pen.line((x, 0.1), (x, 0.56), Stroke::new(1.6, red));
                pen.shape(&[(x, 0.7), (x - 0.08, 0.54), (x + 0.08, 0.54)], red, Stroke::NONE);
            }
        }
        "ana_auto" => {
            pen.line((0.08, 0.86), (0.6, 0.34), Stroke::new(1.8, orange));
            pen.dot((0.08, 0.86), orange);
            pen.dot((0.6, 0.34), orange);
            pen.cog((0.74, 0.28), 0.18, paper, s);
        }
        "space" | "space_sep" => {
            let violet = pick(0xE6DCF5, 0x5A4C76);
            pen.rect((0.1, 0.14), (0.9, 0.86), violet, s);
            let st = Stroke::new(1.6, pick(0x8C46B4, 0xC08CE6));
            if id == "space" {
                pen.line((0.1, 0.14), (0.9, 0.86), st);
                pen.line((0.1, 0.86), (0.9, 0.14), st);
            } else {
                pen.line((0.5, 0.14), (0.5, 0.86), st);
            }
        }
        "space_naming" => {
            pen.label(pick(0xE6DCF5, 0x5A4C76), s);
            pen.text((0.62, 0.5), "Aa", 0.3, blue);
        }
        "zone" => {
            let violet = pick(0xE6DCF5, 0x5A4C76);
            pen.rect((0.1, 0.14), (0.5, 0.86), violet, s);
            pen.rect((0.5, 0.14), (0.9, 0.5), violet, s);
            pen.dashed(&[(0.06, 0.1), (0.94, 0.1), (0.94, 0.9), (0.06, 0.9), (0.06, 0.1)], Stroke::new(1.4, blue));
        }
        "heating_cooling" => {
            pen.round((0.4, 0.06), (0.6, 0.7), 0.1, paper, s);
            pen.circle((0.5, 0.78), 0.16, red, s);
            pen.line((0.5, 0.3), (0.5, 0.72), Stroke::new(3.0, red));
            pen.text((0.84, 0.3), "*", 0.4, blue);
        }
        "panel_schedules" => {
            pen.rect((0.06, 0.1), (0.34, 0.9), grey, s);
            pen.rect((0.42, 0.1), (0.94, 0.9), paper, s);
            for y in [0.3, 0.5, 0.7] {
                pen.line((0.42, y), (0.94, y), thin);
            }
            pen.line((0.66, 0.1), (0.66, 0.9), thin);
        }
        "pressure_loss" => {
            pen.rect((0.04, 0.56), (0.96, 0.84), pale, s);
            pen.circle((0.5, 0.36), 0.24, paper, s);
            pen.line((0.5, 0.36), (0.64, 0.22), Stroke::new(1.6, red));
            pen.line((0.5, 0.6), (0.5, 0.56), s);
        }
        "loads_report" => {
            pen.sheet(paper, s);
            for x in [0.34, 0.5, 0.66] {
                pen.line((x, 0.4), (x, 0.66), Stroke::new(1.4, red));
                pen.shape(&[(x, 0.74), (x - 0.06, 0.62), (x + 0.06, 0.62)], red, Stroke::NONE);
            }
        }
        "check_ducts" | "check_pipes" | "check_circuits" => {
            match id {
                "check_ducts" => pen.rect((0.04, 0.18), (0.7, 0.44), pale, s),
                "check_pipes" => pen.line((0.04, 0.3), (0.7, 0.3), Stroke::new(4.0, green)),
                _ => pen.arc((0.38, 0.5), 0.32, PI, TAU, Stroke::new(1.8, orange)),
            }
            pen.tick((0.66, 0.7), 0.24, green);
        }
        "open_ends" => {
            pen.line((0.04, 0.5), (0.6, 0.5), Stroke::new(4.0, green));
            pen.circle((0.72, 0.5), 0.18, Color32::TRANSPARENT, Stroke::new(2.0, red));
        }
        "system_browser" | "model_browser" => {
            pen.path(&[(0.14, 0.12), (0.14, 0.82)], thin);
            for (k, y) in [0.16f32, 0.38, 0.6, 0.82].iter().enumerate() {
                let x = if k == 0 { 0.08 } else { 0.24 };
                pen.line((0.14, *y), (x + 0.06, *y), thin);
                pen.rect((x + 0.06, y - 0.07), (x + 0.2, y + 0.07), if k == 0 { pale } else { paper }, s);
                pen.line((x + 0.28, *y), (0.94, *y), s);
            }
        }
        "solar_study" | "sun_settings" => {
            let sun = pick(0xFAE68C, 0xC8A834);
            pen.dashed(&[(0.06, 0.86), (0.2, 0.46), (0.5, 0.26), (0.8, 0.46), (0.94, 0.86)], Stroke::new(1.0, orange));
            pen.circle((0.5, 0.3), 0.16, sun, Stroke::new(1.2, orange));
            if id == "sun_settings" {
                pen.cog((0.76, 0.74), 0.17, paper, s);
            } else {
                pen.line((0.04, 0.9), (0.96, 0.9), s);
            }
        }
        "daylight" => {
            pen.rect((0.06, 0.1), (0.46, 0.6), pale, s);
            pen.line((0.26, 0.1), (0.26, 0.6), thin);
            for (a, b) in [((0.46, 0.2), (0.94, 0.7)), ((0.46, 0.4), (0.84, 0.9)), ((0.46, 0.6), (0.64, 0.9))] {
                pen.line(a, b, Stroke::new(1.4, orange));
            }
        }
        "wind_estimate" | "wind_simulation" => {
            pen.rect((0.58, 0.36), (0.88, 0.9), paper, s);
            for (y, x1) in [(0.24, 0.94), (0.48, 0.54), (0.7, 0.54)] {
                pen.wave(0.04, x1, y, 0.04, 1.0, Stroke::new(1.4, blue));
            }
            if id == "wind_simulation" {
                pen.arc((0.94, 0.24), 0.06, -PI / 2.0, PI, Stroke::new(1.4, blue));
            }
        }
        "micro_climate" => {
            pen.circle((0.3, 0.3), 0.18, pick(0xFAE68C, 0xC8A834), Stroke::new(1.0, orange));
            pen.rect((0.62, 0.62), (0.7, 0.94), sand, s);
            pen.circle((0.66, 0.48), 0.22, leaf, Stroke::new(1.2, green));
        }
        "display_styles" => {
            let cols = [pick(0x2E6FD6, 0x5A9AF0), pick(0x3EB4B0, 0x5CCBC6), pick(0x8CCB4C, 0xA4DC6C), pick(0xF2C43A, 0xF6D46A), pick(0xE2582E, 0xF07850)];
            for (k, c) in cols.iter().enumerate() {
                let y = 0.08 + k as f32 * 0.17;
                pen.rect((0.1, y), (0.34, y + 0.17), *c, Stroke::NONE);
                pen.line((0.44, y + 0.085), (0.9, y + 0.085), thin);
            }
            pen.rect((0.1, 0.08), (0.34, 0.93), Color32::TRANSPARENT, s);
        }
        "energy_model" | "energy_settings" | "systems_analysis" => {
            let bolt = [(0.56, 0.04), (0.3, 0.52), (0.48, 0.52), (0.38, 0.96), (0.7, 0.4), (0.52, 0.4)];
            match id {
                "energy_model" => {
                    pen.block((0.06, 0.44), (0.5, 0.92), 0.16, pale, paper, grey, s);
                    pen.shape(&[(0.8, 0.06), (0.62, 0.42), (0.86, 0.42)], pick(0xF2C43A, 0xF6D46A), Stroke::NONE);
                    pen.shape(&[(0.66, 0.38), (0.9, 0.38), (0.72, 0.74)], pick(0xF2C43A, 0xF6D46A), Stroke::NONE);
                }
                "energy_settings" => {
                    pen.shape(&bolt[..3], pick(0xF2C43A, 0xF6D46A), Stroke::NONE);
                    pen.shape(&[(0.48, 0.4), (0.7, 0.4), (0.38, 0.96)], pick(0xF2C43A, 0xF6D46A), Stroke::NONE);
                    pen.cog((0.72, 0.72), 0.18, paper, s);
                }
                _ => {
                    for (k, h) in [0.4f32, 0.62, 0.3, 0.78].iter().enumerate() {
                        let x = 0.08 + k as f32 * 0.22;
                        pen.rect((x, 0.92 - h), (x + 0.16, 0.92), if k == 3 { blue } else { pale }, s);
                    }
                }
            }
        }
        "carbon" => {
            pen.circle((0.34, 0.56), 0.22, pale, Stroke::NONE);
            pen.circle((0.58, 0.44), 0.28, pale, Stroke::NONE);
            pen.circle((0.76, 0.62), 0.18, pale, Stroke::NONE);
            pen.rect((0.22, 0.56), (0.86, 0.8), pale, Stroke::NONE);
            pen.text((0.54, 0.62), "CO2", 0.24, ink);
        }
        "travel" | "multiple_paths" | "reveal_obstacles" | "route_analysis" => {
            if id == "reveal_obstacles" {
                pen.rect((0.38, 0.3), (0.62, 0.7), grey, s);
                pen.dashed(&[(0.08, 0.5), (0.3, 0.5), (0.3, 0.2), (0.7, 0.2), (0.7, 0.5), (0.92, 0.5)], Stroke::new(1.6, green));
            } else {
                pen.dashed(&[(0.1, 0.86), (0.1, 0.5), (0.6, 0.5), (0.6, 0.16), (0.9, 0.16)], Stroke::new(1.8, green));
                if id == "multiple_paths" {
                    pen.dashed(&[(0.4, 0.9), (0.4, 0.5)], Stroke::new(1.8, green));
                    pen.dot((0.4, 0.9), blue);
                }
                pen.dot((0.1, 0.86), blue);
                pen.shape(&[(0.9, 0.06), (0.9, 0.3), (0.98, 0.18)], red, Stroke::NONE);
                if id == "route_analysis" {
                    pen.cog((0.76, 0.74), 0.17, paper, s);
                }
            }
        }
        "one_way" => {
            pen.rect((0.06, 0.06), (0.16, 0.94), grey, s);
            pen.arc((0.16, 0.06), 0.62, 0.0, PI / 2.0, Stroke::new(1.0, ink));
            pen.line((0.4, 0.74), (0.86, 0.74), Stroke::new(2.0, green));
            pen.shape(&[(0.96, 0.74), (0.82, 0.64), (0.82, 0.84)], green, Stroke::NONE);
        }
        "people_content" => pen.person((0.5, 0.5), 0.44, pale, s),
        "spatial_grid" => {
            let cols = [pick(0x8CCB4C, 0x6CA43C), pick(0xF2C43A, 0xC8A02A), pick(0xE2582E, 0xC04020)];
            for gy in 0..3 {
                for gx in 0..3 {
                    let (x, y) = (0.08 + gx as f32 * 0.28, 0.08 + gy as f32 * 0.28);
                    pen.rect((x, y), (x + 0.28, y + 0.28), cols[(gx + gy) / 2], thin);
                }
            }
        }
        // ---- Collaborate ----
        "edit_requests" => {
            pen.person((0.3, 0.56), 0.36, pale, s);
            pen.round((0.52, 0.08), (0.96, 0.44), 0.08, paper, sb);
            pen.text((0.74, 0.26), "?", 0.3, blue);
        }
        "worksharing" => {
            // two people around one shared model
            pen.block((0.34, 0.14), (0.62, 0.4), 0.1, pale, paper, grey, s);
            pen.person((0.24, 0.66), 0.32, sand, s);
            pen.person((0.76, 0.66), 0.32, leaf, s);
        }
        "worksets" | "gray_worksets" => {
            let fills = if id == "worksets" { [pale, sand, leaf] } else { [grey, grey, pale] };
            for (k, f) in fills.iter().enumerate() {
                let y = 0.62 - k as f32 * 0.22;
                pen.shape(&[(0.06, y + 0.16), (0.3, y), (0.94, y), (0.7, y + 0.16)], *f, s);
            }
        }
        "sync" | "reload_latest" => {
            pen.block((0.3, 0.4), (0.62, 0.74), 0.12, pale, paper, grey, s);
            pen.arc((0.5, 0.5), 0.44, -2.8, -0.6, sb);
            pen.shape(&[(0.9, 0.3), (0.78, 0.18), (0.76, 0.36)], blue, Stroke::NONE);
            if id == "sync" {
                pen.arc((0.5, 0.5), 0.44, 0.34, 2.54, sb);
                pen.shape(&[(0.1, 0.7), (0.22, 0.82), (0.24, 0.64)], blue, Stroke::NONE);
            }
        }
        "relinquish" => {
            pen.block((0.06, 0.46), (0.46, 0.9), 0.14, pale, paper, grey, s);
            pen.arrow_out(green);
        }
        "ws_monitor" => {
            pen.rect((0.06, 0.1), (0.94, 0.7), paper, s);
            pen.line((0.5, 0.7), (0.5, 0.86), s);
            pen.line((0.3, 0.88), (0.7, 0.88), Stroke::new(1.8, ink));
            pen.person((0.34, 0.42), 0.2, pale, thin);
            pen.person((0.64, 0.42), 0.2, sand, thin);
        }
        "history" => pen.clock((0.5, 0.5), 0.4, paper, s, sb),
        "restore_backup" => {
            pen.clock((0.56, 0.5), 0.34, paper, s, Stroke::new(1.4, ink));
            pen.arc((0.56, 0.5), 0.44, 2.4, 4.4, sb);
            pen.shape(&[(0.04, 0.42), (0.14, 0.6), (0.24, 0.4)], blue, Stroke::NONE);
        }
        "publish_settings" => {
            pen.sheet(paper, s);
            pen.cog((0.7, 0.7), 0.2, pale, s);
        }
        "scenarios" => {
            pen.rows(&[leaf, paper, paper], s);
            pen.circle((0.82, 0.2), 0.12, leaf, Stroke::new(1.2, green));
        }
        "copy_monitor" | "coord_settings" => {
            for y in [0.3, 0.6] {
                pen.line((0.06, y), (0.66, y), sb);
                pen.circle((0.76, y), 0.08, paper, s);
            }
            if id == "copy_monitor" {
                pen.eye((0.5, 0.84), 0.12, ink, blue);
            } else {
                pen.cog((0.72, 0.8), 0.15, paper, s);
            }
        }
        "coord_review" => {
            pen.rows(&[paper, paper, paper], s);
            pen.tick((0.2, 0.42), 0.08, green);
            pen.eye((0.76, 0.84), 0.12, ink, blue);
        }
        "reconcile" => {
            pen.chain(blue);
            pen.block((0.06, 0.34), (0.46, 0.7), 0.12, pale, paper, grey, s);
            pen.tick((0.74, 0.34), 0.16, green);
        }
        "interference" => {
            pen.rect((0.08, 0.08), (0.62, 0.62), pale, s);
            pen.rect((0.38, 0.38), (0.92, 0.92), sand, s);
            pen.rect((0.38, 0.38), (0.62, 0.62), pick(0xF2A0A0, 0xA04848), Stroke::new(1.4, red));
        }
        "issues" => {
            pen.line((0.22, 0.06), (0.22, 0.94), Stroke::new(1.8, ink));
            pen.shape(&[(0.22, 0.08), (0.86, 0.26), (0.22, 0.46)], red, Stroke::NONE);
        }
        "shared_views" => {
            pen.eye((0.36, 0.5), 0.22, ink, blue);
            pen.arrow_out(green);
        }
        // ---- Add-Ins ----
        "external_tools" => {
            pen.round((0.2, 0.36), (0.8, 0.9), 0.08, paper, s);
            pen.rect((0.32, 0.12), (0.42, 0.36), grey, s);
            pen.rect((0.58, 0.12), (0.68, 0.36), grey, s);
        }
        "helper" => {
            for x in [0.06, 0.32] {
                pen.rect((x, 0.1), (x + 0.22, 0.32), pale, thin);
            }
            pen.circle((0.56, 0.6), 0.22, Color32::TRANSPARENT, Stroke::new(1.8, ink));
            pen.line((0.72, 0.76), (0.94, 0.96), Stroke::new(2.6, ink));
        }
        "open_viewer" => {
            pen.block((0.06, 0.4), (0.52, 0.9), 0.18, pale, paper, grey, s);
            pen.eye((0.78, 0.26), 0.15, ink, blue);
        }
        "transmit" => {
            pen.block((0.06, 0.46), (0.5, 0.9), 0.14, sand, sand, sand, s);
            pen.line((0.06, 0.6), (0.5, 0.6), thin);
            pen.arrow_out(green);
        }
        "batch_print" => {
            pen.rect((0.26, 0.06), (0.74, 0.34), paper, s);
            pen.round((0.06, 0.34), (0.94, 0.72), 0.06, grey, s);
            pen.rect((0.26, 0.6), (0.74, 0.94), paper, s);
            pen.line((0.34, 0.74), (0.66, 0.74), thin);
            pen.line((0.34, 0.84), (0.6, 0.84), thin);
        }
        "host_finish" => {
            pen.plane(sand, s);
            pen.rect((0.56, 0.06), (0.9, 0.22), pale, s);
            pen.line((0.72, 0.22), (0.72, 0.4), Stroke::new(1.8, ink));
        }
        "anno_cleanup" | "align_notes" => {
            if id == "align_notes" {
                pen.line((0.14, 0.04), (0.14, 0.96), Stroke::new(1.2, blue));
                for y in [0.14, 0.42, 0.7] {
                    pen.rect((0.14, y), (0.74, y + 0.18), paper, s);
                }
            } else {
                for (x, y) in [(0.06, 0.1), (0.4, 0.4), (0.2, 0.7)] {
                    pen.rect((x, y), (x + 0.5, y + 0.18), paper, s);
                }
                pen.line((0.6, 0.2), (0.86, 0.2), sb);
                pen.shape(&[(0.96, 0.2), (0.84, 0.12), (0.84, 0.28)], blue, Stroke::NONE);
            }
        }
        // ---- Modify ----
        "type_props" => {
            pen.rect((0.06, 0.06), (0.62, 0.62), pale, s);
            pen.rect((0.2, 0.2), (0.76, 0.76), paper, s);
            pen.cog((0.72, 0.72), 0.2, pale, s);
        }
        "toggle_props" => {
            pen.round((0.12, 0.06), (0.88, 0.94), 0.06, paper, s);
            pen.rect((0.12, 0.06), (0.88, 0.22), pale, s);
            for y in [0.38, 0.56, 0.74] {
                pen.line((0.2, y), (0.44, y), thin);
                pen.rect((0.52, y - 0.06), (0.8, y + 0.06), pale, thin);
            }
        }
        "match_type" => {
            pen.rect((0.06, 0.6), (0.36, 0.9), sand, s);
            pen.rect((0.64, 0.6), (0.94, 0.9), sand, s);
            pen.rect((0.42, 0.08), (0.58, 0.36), grey, s);
            pen.shape(&[(0.38, 0.36), (0.62, 0.36), (0.56, 0.5), (0.44, 0.5)], blue, Stroke::NONE);
        }
        "cut_geom" | "join_geom" => {
            pen.rect((0.06, 0.4), (0.62, 0.9), grey, s);
            if id == "cut_geom" {
                pen.circle((0.62, 0.4), 0.28, paper, sb);
            } else {
                pen.rect((0.42, 0.1), (0.94, 0.62), grey, s);
                pen.rect((0.43, 0.41), (0.61, 0.61), grey, Stroke::NONE);
            }
        }
        "split_face" => {
            pen.plane(pale, s);
            pen.line((0.3, 0.74), (0.6, 0.3), Stroke::new(1.8, blue));
        }
        "wall_joins" => {
            pen.rect((0.06, 0.06), (0.32, 0.94), sand, s);
            pen.rect((0.32, 0.68), (0.94, 0.94), sand, s);
            pen.line((0.06, 0.94), (0.32, 0.68), Stroke::new(1.4, blue));
        }
        "beam_joins" => {
            pen.rect((0.06, 0.36), (0.94, 0.56), grey, s);
            pen.rect((0.4, 0.06), (0.6, 0.94), grey, s);
            pen.circle((0.5, 0.46), 0.08, blue, Stroke::NONE);
        }
        "join_roof" => {
            pen.rect((0.5, 0.36), (0.66, 0.94), sand, s);
            pen.shape(&[(0.04, 0.6), (0.56, 0.1), (0.66, 0.2), (0.14, 0.7)], pick(0xBE6E5A, 0xA65B48), s);
        }
        "paint" => {
            pen.shape(&[(0.2, 0.3), (0.62, 0.3), (0.56, 0.86), (0.26, 0.86)], paper, s);
            pen.shape(&[(0.62, 0.36), (0.9, 0.56), (0.84, 0.78), (0.66, 0.58)], blue, Stroke::NONE);
            pen.arc((0.41, 0.3), 0.21, PI, TAU, s);
        }
        "linework" => {
            pen.line((0.06, 0.7), (0.66, 0.7), Stroke::new(3.0, ink));
            pen.line((0.06, 0.42), (0.66, 0.42), Stroke::new(1.0, blue));
            pen.pencil(sand, ink);
        }
        "demolish" => {
            pen.rect((0.06, 0.6), (0.6, 0.94), sand, s);
            pen.line((0.4, 0.44), (0.86, 0.08), Stroke::new(2.4, ink));
            pen.shape(&[(0.66, 0.06), (0.98, 0.3), (0.9, 0.4), (0.58, 0.16)], grey, s);
        }
        "mirror_pick" => {
            pen.line((0.5, 0.05), (0.5, 0.95), Stroke::new(1.4, blue));
            pen.dot((0.5, 0.5), blue);
            pen.shape(&[(0.42, 0.25), (0.42, 0.75), (0.08, 0.75)], grey, s);
            pen.shape(&[(0.58, 0.25), (0.58, 0.75), (0.92, 0.75)], pale, sb);
        }
        "split_gap" => {
            pen.rect((0.04, 0.36), (0.4, 0.64), sand, s);
            pen.rect((0.6, 0.36), (0.96, 0.64), sand, s);
            pen.line((0.44, 0.5), (0.56, 0.5), sb);
            pen.line((0.44, 0.38), (0.44, 0.62), thin);
            pen.line((0.56, 0.38), (0.56, 0.62), thin);
        }
        "scale" => {
            pen.rect((0.06, 0.6), (0.34, 0.92), paper, s);
            pen.dashed(&[(0.06, 0.92), (0.06, 0.2), (0.78, 0.2), (0.78, 0.92), (0.06, 0.92)], Stroke::new(1.2, blue));
            pen.line((0.34, 0.6), (0.7, 0.28), sb);
        }
        "trim_one" | "trim_many" => {
            pen.line((0.8, 0.06), (0.8, 0.94), Stroke::new(1.6, blue));
            let ys: &[f32] = if id == "trim_one" { &[0.5] } else { &[0.26, 0.5, 0.74] };
            for y in ys {
                pen.line((0.06, *y), (0.8, *y), s);
            }
        }
        "hide_elem" | "isolate" => {
            pen.eye((0.5, 0.5), 0.3, ink, if id == "isolate" { blue } else { grey });
            if id == "hide_elem" {
                pen.line((0.12, 0.88), (0.88, 0.12), Stroke::new(1.8, red));
            } else {
                pen.dashed(&[(0.06, 0.06), (0.94, 0.06), (0.94, 0.94), (0.06, 0.94), (0.06, 0.06)], Stroke::new(1.2, blue));
            }
        }
        "override" => {
            pen.rect((0.06, 0.3), (0.56, 0.86), pick(0xF2B8B0, 0xA65B48), Stroke::new(2.4, red));
            pen.pencil(sand, ink);
        }
        "measure_along" => {
            pen.arc((0.5, 0.96), 0.44, -2.8, -0.34, Stroke::new(1.8, ink));
            for k in 0..6 {
                let a = -2.8 + k as f32 * 0.49;
                pen.line((0.5 + 0.44 * a.cos(), 0.96 + 0.44 * a.sin()), (0.5 + 0.34 * a.cos(), 0.96 + 0.34 * a.sin()), Stroke::new(1.0, blue));
            }
        }
        "assembly" => {
            pen.path(&[(0.14, 0.06), (0.06, 0.06), (0.06, 0.94), (0.14, 0.94)], sb);
            pen.path(&[(0.86, 0.06), (0.94, 0.06), (0.94, 0.94), (0.86, 0.94)], sb);
            pen.rect((0.2, 0.16), (0.8, 0.36), grey, s);
            pen.rect((0.42, 0.36), (0.58, 0.84), grey, s);
        }
        "parts" => {
            for (k, f) in [sand, grey, pale].iter().enumerate() {
                let x = 0.08 + k as f32 * 0.29;
                pen.rect((x, 0.14), (x + 0.26, 0.86), *f, s);
            }
        }
        "create_similar" => {
            pen.rect((0.06, 0.14), (0.46, 0.54), sand, s);
            pen.line((0.72, 0.5), (0.72, 0.94), Stroke::new(2.2, green));
            pen.line((0.5, 0.72), (0.94, 0.72), Stroke::new(2.2, green));
        }
        // ---- the row under the drawing ----
        "vb_detail" => {
            for (y, w) in [(0.24, 1.0f32), (0.5, 2.0), (0.76, 3.2)] {
                pen.line((0.1, y), (0.9, y), Stroke::new(w, ink));
            }
        }
        "vb_style" => {
            pen.shape(&[(0.1, 0.34), (0.5, 0.14), (0.9, 0.34), (0.5, 0.54)], pale, s);
            pen.shape(&[(0.1, 0.34), (0.5, 0.54), (0.5, 0.92), (0.1, 0.72)], paper, s);
            pen.shape(&[(0.5, 0.54), (0.9, 0.34), (0.9, 0.72), (0.5, 0.92)], grey, s);
        }
        "vb_sun" => {
            let sun = pick(0xFAE68C, 0xC8A834);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                pen.line((0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin()), (0.5 + 0.46 * a.cos(), 0.5 + 0.46 * a.sin()), Stroke::new(1.3, orange));
            }
            pen.circle((0.5, 0.5), 0.22, sun, Stroke::new(1.0, orange));
        }
        "vb_hide" => {
            // glasses
            let st = Stroke::new(1.5, ink);
            pen.circle((0.26, 0.56), 0.18, pale, st);
            pen.circle((0.74, 0.56), 0.18, pale, st);
            pen.arc((0.5, 0.56), 0.08, PI, TAU, st);
            pen.line((0.08, 0.5), (0.02, 0.34), st);
            pen.line((0.92, 0.5), (0.98, 0.34), st);
        }
        "vb_reveal" => {
            pen.circle((0.5, 0.4), 0.3, pick(0xF2A8E8, 0xC060B8), Stroke::new(1.2, ink));
            pen.rect((0.38, 0.7), (0.62, 0.9), grey, thin);
            pen.line((0.38, 0.8), (0.62, 0.8), thin);
        }
        "vb_zoom" => {
            pen.circle((0.42, 0.42), 0.3, Color32::TRANSPARENT, Stroke::new(1.6, ink));
            pen.line((0.64, 0.64), (0.94, 0.94), Stroke::new(2.4, ink));
            pen.rect((0.3, 0.3), (0.54, 0.54), Color32::TRANSPARENT, Stroke::new(1.0, blue));
        }
        // ---- the status bar ----
        "sb_filter" => {
            pen.shape(&[(0.06, 0.12), (0.94, 0.12), (0.58, 0.52), (0.42, 0.52)], pale, s);
            pen.shape(&[(0.42, 0.52), (0.58, 0.52), (0.58, 0.88), (0.42, 0.98)], pale, s);
        }
        "sb_pinned" | "sb_pinned_off" => {
            // a pin with the pointer beside it; struck through while pinned things cannot be picked
            pen.line((0.3, 0.12), (0.3, 0.6), Stroke::new(1.6, ink));
            pen.round((0.12, 0.08), (0.48, 0.3), 0.06, pale, s);
            pen.shape(&[(0.5, 0.42), (0.94, 0.62), (0.74, 0.7), (0.66, 0.92)], paper, s);
            if id == "sb_pinned_off" {
                pen.line((0.06, 0.94), (0.94, 0.06), Stroke::new(2.0, red));
            }
        }
        // ---- the assistant's own row ----
        "as_talk" => {
            pen.round((0.06, 0.12), (0.94, 0.7), 0.14, paper, s);
            pen.shape(&[(0.24, 0.68), (0.46, 0.68), (0.22, 0.92)], paper, s);
            pen.rect((0.25, 0.66), (0.45, 0.72), paper, Stroke::NONE);
            for x in [0.3, 0.5, 0.7] {
                pen.dot((x, 0.41), ink);
            }
        }
        "as_setup" => pen.cog((0.5, 0.5), 0.4, paper, s),
        "nb_wheel" => {
            pen.circle((0.5, 0.5), 0.44, pale, s);
            pen.circle((0.5, 0.5), 0.16, paper, s);
            for (a, b) in [((0.5, 0.06), (0.5, 0.34)), ((0.5, 0.66), (0.5, 0.94)), ((0.06, 0.5), (0.34, 0.5)), ((0.66, 0.5), (0.94, 0.5))] {
                pen.line(a, b, thin);
            }
        }
        // ---- the order of the Properties pane's rows ----
        "pp_grouped" => {
            for y in [0.12, 0.56] {
                pen.rect((0.06, y), (0.94, y + 0.14), blue, Stroke::NONE);
                pen.line((0.2, y + 0.26), (0.94, y + 0.26), thin);
            }
            pen.line((0.2, 0.92), (0.94, 0.92), thin);
        }
        "pp_az" | "pp_za" => {
            let (a, b) = if id == "pp_az" { ("A", "Z") } else { ("Z", "A") };
            pen.text((0.3, 0.24), a, 0.36, ink);
            pen.text((0.3, 0.74), b, 0.36, ink);
            pen.line((0.74, 0.1), (0.74, 0.8), Stroke::new(1.6, blue));
            pen.shape(&[(0.74, 0.96), (0.6, 0.76), (0.88, 0.76)], blue, Stroke::NONE);
        }
        "rb_fold" | "rb_unfold" => {
            pen.round((0.06, 0.18), (0.94, 0.82), 0.12, paper, s);
            let (a, b) = if id == "rb_fold" { (0.6, 0.4) } else { (0.4, 0.6) };
            pen.path(&[(0.3, a), (0.5, b), (0.7, a)], Stroke::new(1.6, blue));
        }
        "switch_windows" => {
            pen.rect((0.06, 0.1), (0.66, 0.6), paper, s);
            pen.rect((0.06, 0.1), (0.66, 0.2), pale, thin);
            pen.rect((0.34, 0.4), (0.94, 0.9), paper, s);
            pen.rect((0.34, 0.4), (0.94, 0.5), blue, thin);
        }
        "tab_views" => {
            pen.rect((0.06, 0.24), (0.94, 0.92), paper, s);
            for (k, f) in [blue, pale, pale].iter().enumerate() {
                let x = 0.06 + k as f32 * 0.24;
                pen.rect((x, 0.08), (x + 0.22, 0.24), *f, thin);
            }
        }
        "opt_add" => {
            pen.dashed(&[(0.06, 0.1), (0.7, 0.1), (0.7, 0.66), (0.06, 0.66), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.18, 0.24), (0.46, 0.52), sand, s);
            pen.line((0.78, 0.6), (0.78, 0.96), Stroke::new(2.2, green));
            pen.line((0.6, 0.78), (0.96, 0.78), Stroke::new(2.2, green));
        }
        "opt_pick" => {
            pen.dashed(&[(0.06, 0.1), (0.7, 0.1), (0.7, 0.66), (0.06, 0.66), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.18, 0.24), (0.46, 0.52), sand, s);
            pen.shape(&[(0.5, 0.42), (0.94, 0.62), (0.74, 0.7), (0.66, 0.92)], paper, s);
        }
        "sel_save" | "sel_load" => {
            pen.dashed(&[(0.06, 0.1), (0.66, 0.1), (0.66, 0.62), (0.06, 0.62), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.16, 0.22), (0.36, 0.42), sand, thin);
            pen.circle((0.48, 0.44), 0.08, pale, thin);
            if id == "sel_save" {
                pen.rect((0.56, 0.56), (0.94, 0.94), blue, s);
                pen.rect((0.64, 0.56), (0.86, 0.7), paper, Stroke::NONE);
            } else {
                pen.arrow_in(green);
            }
        }
        "active_ws" => {
            for (k, f) in [pale, blue, pale].iter().enumerate() {
                let y = 0.62 - k as f32 * 0.22;
                pen.shape(&[(0.06, y + 0.16), (0.3, y), (0.94, y), (0.7, y + 0.16)], *f, s);
            }
        }
        "active_opt" => {
            pen.dashed(&[(0.06, 0.1), (0.94, 0.1), (0.94, 0.9), (0.06, 0.9), (0.06, 0.1)], Stroke::new(1.1, blue));
            pen.rect((0.24, 0.3), (0.56, 0.7), sand, s);
            pen.tick((0.74, 0.5), 0.14, green);
        }
        "isolate_anno" => {
            pen.rect((0.06, 0.06), (0.94, 0.94), paper, thin);
            pen.dashed(&[(0.14, 0.7), (0.86, 0.7)], Stroke::new(1.0, pale));
            pen.rect((0.22, 0.2), (0.6, 0.46), Color32::TRANSPARENT, Stroke::new(1.4, blue));
            pen.line((0.6, 0.46), (0.76, 0.62), Stroke::new(1.2, blue));
            pen.circle((0.78, 0.64), 0.05, blue, Stroke::NONE);
        }
        "area_reo_sym" | "path_reo_sym" | "fabric_sym" => {
            let red = Color32::from_rgb(190, 80, 60);
            if id == "fabric_sym" {
                for k in 0..4 {
                    let t = 0.14 + k as f32 * 0.16;
                    pen.line((t, 0.1), (t, 0.62), Stroke::new(1.0, red));
                    pen.line((0.06, t), (0.66, t), Stroke::new(1.0, red));
                }
            } else {
                for k in 0..4 {
                    let t = 0.14 + k as f32 * 0.16;
                    pen.line((t, 0.1), (t, 0.62), Stroke::new(1.6, red));
                }
                if id == "path_reo_sym" {
                    pen.line((0.06, 0.66), (0.66, 0.66), Stroke::new(1.2, blue));
                }
            }
            pen.line((0.5, 0.5), (0.72, 0.78), Stroke::new(1.1, blue));
            pen.rect((0.6, 0.72), (0.96, 0.94), paper, thin);
        }
        "beam_sys_sym" => {
            for k in 0..4 {
                let t = 0.12 + k as f32 * 0.16;
                pen.line((t, 0.08), (t, 0.6), Stroke::new(2.0, pale));
            }
            pen.line((0.06, 0.34), (0.66, 0.34), Stroke::new(1.0, blue));
            pen.line((0.5, 0.5), (0.72, 0.78), Stroke::new(1.1, blue));
            pen.rect((0.6, 0.72), (0.96, 0.94), paper, thin);
        }
        "activate_view" | "deactivate_view" => {
            pen.rect((0.06, 0.1), (0.94, 0.9), paper, s);
            pen.rect((0.18, 0.22), (0.62, 0.62), if id == "deactivate_view" { paper } else { pale }, Stroke::new(1.3, blue));
            pen.line((0.68, 0.74), (0.88, 0.74), thin);
            pen.line((0.68, 0.82), (0.82, 0.82), thin);
        }
        "zone_sketch" => {
            let violet = pick(0xE6DCF5, 0x5A4C76);
            pen.rect((0.14, 0.2), (0.5, 0.8), violet, s);
            pen.rect((0.5, 0.2), (0.86, 0.5), violet, s);
            pen.line((0.06, 0.9), (0.06, 0.1), Stroke::new(1.6, blue));
            pen.line((0.06, 0.1), (0.94, 0.1), Stroke::new(1.6, blue));
            pen.line((0.94, 0.1), (0.94, 0.6), Stroke::new(1.6, blue));
            pen.pencil(sand, ink);
        }
        "cope_skewed" => {
            // (two convex pieces, then the outline)
            pen.shape(&[(0.06, 0.4), (0.94, 0.4), (0.94, 0.62), (0.06, 0.62)], pale, Stroke::NONE);
            pen.shape(&[(0.4, 0.4), (0.62, 0.2), (0.94, 0.2), (0.94, 0.4)], pale, Stroke::NONE);
            for (p, q) in [((0.06, 0.4), (0.4, 0.4)), ((0.62, 0.2), (0.94, 0.2)), ((0.94, 0.2), (0.94, 0.62)), ((0.94, 0.62), (0.06, 0.62)), ((0.06, 0.62), (0.06, 0.4))] {
                pen.line(p, q, s);
            }
            pen.line((0.4, 0.4), (0.62, 0.2), Stroke::new(1.6, red));
            pen.dashed(&[(0.06, 0.2), (0.62, 0.2)], Stroke::new(1.0, blue));
        }
        "activate_controls" => {
            pen.line((0.14, 0.3), (0.86, 0.3), Stroke::new(1.4, red));
            pen.line((0.14, 0.18), (0.14, 0.42), Stroke::new(1.2, red));
            pen.line((0.86, 0.18), (0.86, 0.42), Stroke::new(1.2, red));
            pen.line((0.5, 0.42), (0.5, 0.9), Stroke::new(1.4, blue));
            pen.circle((0.5, 0.9), 0.06, paper, Stroke::new(1.2, blue));
            pen.circle((0.5, 0.42), 0.06, paper, Stroke::new(1.2, blue));
        }
        "panel_templates" => {
            pen.rect((0.1, 0.06), (0.9, 0.94), paper, s);
            for k in 0..4 {
                let y = 0.26 + k as f32 * 0.17;
                pen.line((0.18, y), (0.82, y), thin);
            }
            pen.line((0.5, 0.18), (0.5, 0.86), thin);
            pen.rect((0.1, 0.06), (0.9, 0.2), blue, thin);
        }
        "duct_stiffener" => {
            pen.rect((0.06, 0.34), (0.94, 0.66), pale, s);
            for x in [0.28, 0.5, 0.72] {
                pen.rect((x - 0.04, 0.24), (x + 0.04, 0.76), blue, thin);
            }
        }
        "carbon_view" => {
            let leaf = pick(0x5AA05A, 0x7CC47C);
            pen.rect((0.06, 0.1), (0.94, 0.9), paper, s);
            for (k, hgt) in [0.5f32, 0.3, 0.16].iter().enumerate() {
                let x = 0.2 + k as f32 * 0.24;
                pen.rect((x, 0.8 - hgt), (x + 0.14, 0.8), leaf, thin);
            }
        }
        "results_explorer" => {
            pen.line((0.06, 0.4), (0.94, 0.4), Stroke::new(2.0, pale));
            let curve: Vec<(f32, f32)> = (0..=10).map(|k| { let t = k as f32 / 10.0; (0.06 + t * 0.88, 0.4 + (t * std::f32::consts::PI).sin() * 0.4) }).collect();
            for w in curve.windows(2) {
                pen.line(w[0], w[1], Stroke::new(1.4, blue));
            }
            pen.circle((0.72, 0.22), 0.12, paper, Stroke::new(1.3, ink));
            pen.line((0.8, 0.3), (0.94, 0.12), Stroke::new(1.6, ink));
        }
        _ => return false,
    }
    true
}
