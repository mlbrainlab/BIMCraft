//! BIMCraft's own icon, drawn here at any size: a single arch on a rounded blueprint-blue
//! square. The left half is a drawing (thin white drafting lines with a small dimension), the
//! right half the finished thing (a solid, softly shaded form in warm sand).

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn step(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Distance from a point to a line piece.
fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * vx + (y - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    ((x - a.0 - vx * t).powi(2) + (y - a.1 - vy * t).powi(2)).sqrt()
}

// the arch, in parts of the icon's side (y goes down)
const MID: f32 = 0.5;
const OUTER: f32 = 0.29;
const INNER: f32 = 0.155;
const SPRING: f32 = 0.475;
const BASE: f32 = 0.765;

/// Distance from the middle line of the arch: across the legs below the springing, from the
/// centre of the half circles above it.
fn reach(x: f32, y: f32) -> f32 {
    if y < SPRING {
        ((x - MID).powi(2) + (y - SPRING).powi(2)).sqrt()
    } else {
        (x - MID).abs()
    }
}
fn in_opening(x: f32, y: f32) -> bool {
    y < BASE && reach(x, y) < INNER
}
fn in_arch(x: f32, y: f32) -> bool {
    y < BASE && (INNER..=OUTER).contains(&reach(x, y))
}

/// The colour at a point of the tile (0..1 both ways), for an icon `size` pixels wide.
fn colour(x: f32, y: f32, size: f32) -> Rgb {
    // the blueprint: lighter at the top left
    let mut c = mix([47.0, 116.0, 201.0], [16.0, 56.0, 124.0], (x * 0.35 + y * 0.85).min(1.0));
    if size >= 96.0 {
        // faint drawing grid
        let near = |v: f32| ((v / 0.0625).round() * 0.0625 - v).abs();
        if near(x) < 0.0012 || near(y) < 0.0012 {
            c = mix(c, [255.0; 3], 0.10);
        }
    }
    if x >= MID {
        // soft shadow the solid throws on the sheet, down and to the right
        let (sx, sy) = (x - 0.022, y - 0.026);
        let out = (reach(sx, sy) - OUTER).max(INNER - reach(sx, sy)).max(sy - BASE);
        c = mix(c, [6.0, 24.0, 62.0], 0.50 * (1.0 - step(-0.01, 0.06, out)));
        // the inside of the arch, going back to the left: in shade, darkest at the top
        if in_opening(x, y) {
            let (dx, dy) = (-0.078, 0.034);
            let back = (0..=24).any(|i| {
                let t = i as f32 / 24.0;
                !in_opening(x - dx * t, (y - dy * t).min(BASE - 1e-4))
            });
            if back {
                let turn = step(SPRING - INNER, SPRING + 0.10, y);
                c = mix([122.0, 82.0, 50.0], [176.0, 130.0, 84.0], turn);
            }
        }
        if in_arch(x, y) {
            let r = reach(x, y);
            // the front: warm sand, lit from the top left
            c = mix([246.0, 219.0, 174.0], [219.0, 174.0, 120.0], step(0.15, 1.15, (x - MID) * 1.5 + y * 0.75));
            // rounded edges: light on the outer edge where it faces up, shade where it faces right
            let up = if y < SPRING { (SPRING - y) / r.max(1e-3) } else { 0.0 };
            let edge = 1.0 - step(0.0, 0.030, OUTER - r);
            c = mix(c, if up > 0.5 { [255.0, 241.0, 214.0] } else { [184.0, 136.0, 86.0] }, edge * 0.75 * ((up - 0.5).abs() * 2.0));
            // a light line along the inner edge, where the front turns into the opening
            c = mix(c, [255.0, 238.0, 208.0], 0.55 * (1.0 - step(0.0, 0.014, r - INNER)));
            // the foot a little darker
            c = mix(c, [190.0, 142.0, 92.0], 0.45 * step(BASE - 0.12, BASE, y));
        }
    } else {
        // the drawing: lines never thinner than about a pixel
        let half = (0.0042f32).max(0.58 / size);
        let r = reach(x, y);
        let mut ink = 0.0f32;
        let on = |d: f32| if d < half { 1.0 } else { 0.0 };
        if y < BASE + half {
            ink = ink.max(on((r - OUTER).abs())).max(on((r - INNER).abs()));
        }
        // the foot of the leg
        ink = ink.max(on(seg(x, y, (MID - OUTER, BASE), (MID - INNER, BASE))));
        if size >= 40.0 {
            // springing line, dashed, from the leg to the middle
            if (y - SPRING).abs() < half * 0.7 && x > MID - OUTER && ((x - MID + 1.0) / 0.034).fract() < 0.62 {
                ink = ink.max(0.55);
            }
        }
        if size >= 24.0 {
            // the small dimension under the leg: a line with a slanted tick at both ends
            let (a, b, at) = (MID - OUTER, MID - INNER, 0.853);
            ink = ink.max(on(seg(x, y, (a - 0.022, at), (b + 0.022, at)) * 1.15));
            for end in [a, b] {
                ink = ink.max(on(seg(x, y, (end - 0.017, at + 0.017), (end + 0.017, at - 0.017)) * 0.95));
                if size >= 64.0 {
                    ink = ink.max(0.6 * on(seg(x, y, (end, BASE + 0.028), (end, at + 0.018)) * 1.6));
                }
            }
        }
        c = mix(c, [255.0; 3], ink * 0.96);
    }
    // the line where drawing and solid meet
    if size >= 64.0 && (x - MID).abs() < 0.0026 && y > 0.105 && y < 0.90 && ((y + 0.01) / 0.05).fract() < 0.66 && !in_arch(x, y) {
        c = mix(c, [255.0; 3], 0.55);
    }
    // a little light along the top of the tile
    mix(c, [255.0; 3], 0.10 * (1.0 - step(0.0, 0.30, y)))
}

/// The icon as red, green, blue and opacity, `n` pixels wide and high.
pub fn draw(n: usize) -> Vec<u8> {
    let size = n as f32;
    let fine = if n <= 64 { 8 } else if n <= 256 { 4 } else { 3 };
    let mut out = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            let (mut sum, mut hits) = ([0.0f32; 3], 0);
            for sy in 0..fine {
                for sx in 0..fine {
                    let x = (px as f32 + (sx as f32 + 0.5) / fine as f32) / size;
                    let y = (py as f32 + (sy as f32 + 0.5) / fine as f32) / size;
                    // the tile: a square with rounded corners
                    const ROUND: f32 = 0.22;
                    let (dx, dy) = (((x - 0.5).abs() - 0.5 + ROUND).max(0.0), ((y - 0.5).abs() - 0.5 + ROUND).max(0.0));
                    if (dx * dx + dy * dy).sqrt() > ROUND {
                        continue;
                    }
                    let c = colour(x, y, size);
                    for k in 0..3 {
                        sum[k] += c[k];
                    }
                    hits += 1;
                }
            }
            let each = 1.0 / (hits.max(1)) as f32;
            out.extend(sum.map(|s| (s * each).round().clamp(0.0, 255.0) as u8));
            out.push((hits as f32 * 255.0 / (fine * fine) as f32).round() as u8);
        }
    }
    out
}

fn png(n: usize) -> Option<Vec<u8>> {
    let picture = image::RgbaImage::from_raw(n as u32, n as u32, draw(n))?;
    let mut bytes = std::io::Cursor::new(vec![]);
    picture.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(bytes.into_inner())
}

/// Writes the icon files a build needs into a folder: a picture, the Windows icon and the
/// Mac icon (`bimcraft --write-icons <folder>`).
pub fn write_files(folder: &std::path::Path) -> std::io::Result<()> {
    let bad = || std::io::Error::new(std::io::ErrorKind::Other, "the icon could not be written as a picture");
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join("bimcraft.png"), png(1024).ok_or_else(bad)?)?;
    // Windows: a list of sizes, then the picture of each
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 128, 256];
    let pictures: Vec<Vec<u8>> = sizes.iter().map(|n| png(*n).ok_or_else(bad)).collect::<Result<_, _>>()?;
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (n, p) in sizes.iter().zip(&pictures) {
        let side = (*n % 256) as u8;
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    ico.extend(pictures.concat());
    std::fs::write(folder.join("bimcraft.ico"), ico)?;
    // Mac: each size under its four-letter name
    let mut body = vec![];
    for (name, n) in [(b"ic07", 128usize), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)] {
        let p = png(n).ok_or_else(bad)?;
        body.extend(name);
        body.extend((p.len() as u32 + 8).to_be_bytes());
        body.extend(p);
    }
    let mut icns = b"icns".to_vec();
    icns.extend((body.len() as u32 + 8).to_be_bytes());
    icns.extend(body);
    std::fs::write(folder.join("bimcraft.icns"), icns)
}
