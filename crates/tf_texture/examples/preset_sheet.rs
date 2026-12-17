//! Bakes every preset and saves one picture of them side by side:
//! base colour on top, normal map, then height.
//!
//! cargo run --release -p tf_texture --example preset_sheet -- out.png [size]

use tf_texture::{NoSources, Preset, bake, presets};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "presets.png".into());
    let size: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(256);
    let list: Vec<Preset> = Preset::ALL
        .into_iter()
        .filter(|p| *p != Preset::Blank)
        .collect();
    let (w, h) = (size * list.len(), size * 3);
    let mut sheet = image::RgbaImage::new(w as u32, h as u32);
    for (i, p) in list.iter().enumerate() {
        let doc = presets::build(*p, p.label());
        let maps = bake(&doc.graph, size, &NoSources);
        for (row, (map, srgb)) in [
            (&maps.base_colour, true),
            (&maps.normal, false),
            (&maps.height, false),
        ]
        .into_iter()
        .enumerate()
        {
            let px = map.to_rgba8(srgb);
            for y in 0..size {
                for x in 0..size {
                    let k = (y * size + x) * 4;
                    sheet.put_pixel(
                        (i * size + x) as u32,
                        (row * size + y) as u32,
                        image::Rgba([px[k], px[k + 1], px[k + 2], 255]),
                    );
                }
            }
        }
    }
    sheet.save(&out).expect("save sheet");
    println!("Saved {out}");
}
