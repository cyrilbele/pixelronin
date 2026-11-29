use pixelronin_kit::assets::{convert, Layer};

fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut data = Vec::new();
    {
        let mut e = png::Encoder::new(&mut data, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(rgba).unwrap();
    }
    data
}

#[test]
fn alpha_dimensions_and_palette_errors_point_at_the_source_pixel() {
    assert!(convert(b"no png", Layer::Sprite, true).is_err());
    let mut pixels = vec![0; 256 * 4];
    pixels[4 * 60 + 3] = 128;
    assert!(convert(&png(16, 16, &pixels), Layer::Sprite, true)
        .err()
        .unwrap()
        .to_string()
        .contains("(12, 3)"));
    assert!(convert(&png(8, 8, &[0; 256]), Layer::Sprite, true).is_err());
    for i in 0..16 {
        pixels[i * 4] = i as u8 * 8;
        pixels[i * 4 + 3] = 255;
    }
    pixels[4 * 60 + 3] = 0;
    let bytes = png(16, 16, &pixels);
    assert!(convert(&bytes, Layer::Sprite, true)
        .err()
        .unwrap()
        .to_string()
        .contains("(15, 0)"));
    let a = convert(&bytes, Layer::Sprite, false).unwrap();
    assert!(a.info.quantized);
    assert_eq!(a.info.source_colors, 16);
    assert!(a.info.visible_colors <= 15);
    assert_eq!(
        a.first,
        convert(&bytes, Layer::Sprite, false).unwrap().first
    );
}

#[test]
fn sprite_planes_recreate_every_source_pixel_including_flip_and_transparency() {
    let mut rgba = vec![0; 32 * 16 * 4];
    let index = |x: usize, y: usize| {
        if (x + 2 * y).is_multiple_of(5) {
            0
        } else {
            1 + (x + y * 3) % 15
        }
    };
    for y in 0..16 {
        for x in 0..32 {
            let n = index(if x < 16 { x } else { 31 - x }, y);
            let pos = (y * 32 + x) * 4;
            rgba[pos] = n as u8 * 8;
            rgba[pos + 3] = if n > 0 { 255 } else { 0 };
        }
    }
    let atlas = convert(&png(32, 16, &rgba), Layer::Sprite, true).unwrap();
    assert_eq!(atlas.tiles, [1, 1]);
    assert_eq!(atlas.flips, [0, 1]);
    assert_eq!(atlas.info.packed_tiles, 2);
    assert_eq!(atlas.palette[0], 0);
    for y in 0..16 {
        for x in 0..16 {
            let q = usize::from(x < 8) * 2 + usize::from(y >= 8);
            let p = 64 + 16 * q + 2 * (y % 8);
            let bits = [
                atlas.first[p],
                atlas.first[p + 1],
                atlas.second[p],
                atlas.second[p + 1],
            ];
            let unpacked = bits
                .iter()
                .enumerate()
                .map(|(i, b)| usize::from((b >> (x % 8)) & 1) << i)
                .sum::<usize>();
            assert_eq!(unpacked, index(x, y), "pixel {x},{y}");
        }
    }
}

#[test]
fn fix_layout_preserves_mirrors_as_distinct_tiles_and_packs_nibbles() {
    let mut rgba = vec![0; 16 * 8 * 4];
    for y in 0..8 {
        for x in 0..16 {
            if x == y || x == 15 - y {
                let p = (y * 16 + x) * 4;
                rgba[p..p + 4].copy_from_slice(&[248, 0, 0, 255]);
            }
        }
    }
    let a = convert(&png(16, 8, &rgba), Layer::Fix, true).unwrap();
    assert_eq!(a.tiles, [1, 2]);
    assert_eq!(a.flips, [0, 0]);
    assert!(a.second.is_empty());
    assert_eq!(a.palette[1], 0x4f00);
    for x in 0..8 {
        for y in 0..8 {
            let pair = [2, 3, 0, 1][x / 2];
            let pixel = (a.first[32 + pair * 8 + y] >> (4 * (x % 2))) & 15;
            assert_eq!(pixel, u8::from(x == y));
        }
    }
    assert_eq!(
        convert(&png(8, 8, &[0; 256]), Layer::Fix, true)
            .unwrap()
            .info
            .visible_colors,
        0
    );
}
