//! Writing drawings and tables to files other programs read.
use crate::geom::*;
use crate::model::*;
use crate::render::*;
use crate::units::*;

fn unit_factor(u: UnitSys) -> f64 {
    match u {
        UnitSys::Metric => 304.8, // millimetres
        UnitSys::Imperial => 12.0, // inches
    }
}

fn segments(s: &Shape) -> Vec<(P2, P2)> {
    match s {
        Shape::Line(a, b) => vec![(*a, *b)],
        Shape::Poly(v) => (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).collect(),
        Shape::Open(v) => v.windows(2).map(|w| (w[0], w[1])).collect(),
        _ => vec![],
    }
}

pub fn dxf(prims: &[Prim], u: UnitSys) -> String {
    let k = unit_factor(u);
    let mut s = String::from("0\nSECTION\n2\nENTITIES\n");
    for p in prims {
        if p.pen == 0 && !matches!(p.shape, Shape::Text { .. }) {
            continue;
        }
        for (a, b) in segments(&p.shape) {
            s += &format!("0\nLINE\n8\n0\n10\n{:.4}\n20\n{:.4}\n11\n{:.4}\n21\n{:.4}\n", a.x * k, a.y * k, b.x * k, b.y * k);
        }
        match &p.shape {
            Shape::Circle(c, r) => s += &format!("0\nCIRCLE\n8\n0\n10\n{:.4}\n20\n{:.4}\n40\n{:.4}\n", c.x * k, c.y * k, r * k),
            Shape::Text { p: q, s: t, h, rot, .. } => s += &format!("0\nTEXT\n8\n0\n10\n{:.4}\n20\n{:.4}\n40\n{:.4}\n1\n{}\n50\n{:.3}\n", q.x * k, q.y * k, h * k, t, rot.to_degrees()),
            _ => {}
        }
    }
    s += "0\nENDSEC\n0\nEOF\n";
    s
}

pub fn svg(prims: &[Prim], u: UnitSys) -> String {
    let k = unit_factor(u);
    let Some((lo, hi)) = prims_bbox(prims) else { return String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"/>") };
    let (w, h) = ((hi.x - lo.x) * k, (hi.y - lo.y) * k);
    let tx = |p: P2| ((p.x - lo.x) * k, (hi.y - p.y) * k);
    let sw = (w.max(h) / 1500.0).max(0.01);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {:.2} {:.2}\">\n", w, h);
    for p in prims {
        let col = format!("rgb({},{},{})", p.color[0], p.color[1], p.color[2]);
        let stroke = if p.pen > 0 { format!("stroke=\"{}\" stroke-width=\"{:.3}\"", col, sw * (1.0 + p.pen as f64 * 0.4)) } else { "stroke=\"none\"".to_string() };
        let fill = p.fill.map(|f| format!("rgb({},{},{})", f[0], f[1], f[2])).unwrap_or_else(|| "none".into());
        match &p.shape {
            Shape::Line(a, b) => {
                let (a, b) = (tx(*a), tx(*b));
                s += &format!("<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" {}/>\n", a.0, a.1, b.0, b.1, stroke);
            }
            Shape::Poly(v) | Shape::Open(v) => {
                let pts: Vec<String> = v.iter().map(|q| tx(*q)).map(|q| format!("{:.2},{:.2}", q.0, q.1)).collect();
                let tag = if matches!(p.shape, Shape::Poly(_)) { "polygon" } else { "polyline" };
                s += &format!("<{} points=\"{}\" fill=\"{}\" {}/>\n", tag, pts.join(" "), fill, stroke);
            }
            Shape::Circle(c, r) => {
                let c = tx(*c);
                s += &format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\" {}/>\n", c.0, c.1, r * k, fill, stroke);
            }
            Shape::Image { .. } | Shape::Tex { .. } => {}
            Shape::Text { p: q, s: t, h, center, rot, .. } => {
                let q = tx(*q);
                let safe = t.replace('&', "&amp;").replace('<', "&lt;");
                s += &format!("<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{:.2}\" font-family=\"Instrument Sans,Inter,sans-serif\" text-anchor=\"{}\" transform=\"rotate({:.2} {:.2} {:.2})\">{}</text>\n", q.0, q.1 + if *center { h * k * 0.35 } else { h * k }, h * k, if *center { "middle" } else { "start" }, -rot.to_degrees(), q.0, q.1, safe);
            }
        }
    }
    s += "</svg>\n";
    s
}

/// 3D model as a Wavefront OBJ (metres for metric projects, feet otherwise).
pub fn obj(doc: &Doc) -> String {
    let k = if doc.units == UnitSys::Metric { 0.3048 } else { 1.0 };
    let mut s = String::from("# 3D model export\n");
    let mut n = 1;
    let mut last = 0;
    for f in all_faces(doc) {
        if f.id != last {
            last = f.id;
            let name = doc.get(f.id).map(|e| e.kind.label().replace(' ', "_")).unwrap_or_default();
            s += &format!("g {}_{}\n", name, f.id);
        }
        for p in &f.pts {
            s += &format!("v {:.5} {:.5} {:.5}\n", p[0] * k, p[2] * k, -p[1] * k);
        }
        let idx: Vec<String> = (0..f.pts.len()).map(|i| format!("{}", n + i)).collect();
        s += &format!("f {}\n", idx.join(" "));
        n += f.pts.len();
    }
    s
}

pub fn csv(head: &[String], rows: &[Vec<String>]) -> String {
    let q = |c: &String| format!("\"{}\"", c.replace('"', "\"\""));
    let mut s = head.iter().map(q).collect::<Vec<_>>().join(",") + "\n";
    for r in rows {
        s += &(r.iter().map(q).collect::<Vec<_>>().join(",") + "\n");
    }
    s
}

/// Reads the LINE entities of a DXF drawing; coordinates come back in feet.
pub fn import_dxf(text: &str, u: UnitSys) -> Vec<(P2, P2)> {
    let k = 1.0 / unit_factor(u);
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).collect();
    let mut out = vec![];
    let mut i = 0;
    while i + 1 < lines.len() {
        if lines[i] == "0" && lines[i + 1] == "LINE" {
            let mut v = [0.0f64; 4];
            i += 2;
            while i + 1 < lines.len() && lines[i] != "0" {
                let val = lines[i + 1].parse::<f64>().unwrap_or(0.0);
                match lines[i] {
                    "10" => v[0] = val,
                    "20" => v[1] = val,
                    "11" => v[2] = val,
                    "21" => v[3] = val,
                    _ => {}
                }
                i += 2;
            }
            out.push((p2(v[0] * k, v[1] * k), p2(v[2] * k, v[3] * k)));
        } else {
            i += 2;
        }
    }
    out
}
