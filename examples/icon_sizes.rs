//! Shows the icon at its small sizes side by side, enlarged (for checking by eye):
//! `cargo run --release --example icon_sizes -- <file.png>`
#[allow(dead_code)]
#[path = "../src/icon.rs"]
mod icon;

fn main() {
    let to = std::env::args().nth(1).expect("a picture file to write");
    let mut sheet = image::RgbaImage::from_pixel(1100, 290, image::Rgba([235, 235, 235, 255]));
    let mut left = 10i64;
    for (n, times) in [(16usize, 10u32), (24, 8), (32, 7), (48, 5), (256, 1)] {
        let one = image::RgbaImage::from_raw(n as u32, n as u32, icon::draw(n)).expect("a picture");
        let big = image::imageops::resize(&one, n as u32 * times, n as u32 * times, image::imageops::FilterType::Nearest);
        image::imageops::overlay(&mut sheet, &big, left, 15);
        left += (n as u32 * times) as i64 + 14;
    }
    sheet.save(to).expect("saved");
}
