//! Build the browser overview and a random-access pyramid of 256px JPEGs.
use image::{
    RgbImage,
    codecs::jpeg::JpegEncoder,
    imageops::{FilterType, resize},
};
use std::{
    fs,
    io::{BufWriter, Write},
};

fn jpeg(image: &RgbImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 94)
        .encode_image(image)
        .unwrap();
    bytes
}

fn main() {
    let source = std::env::args().nth(1).expect("ESA DR4 Cartesian PNG");
    let mut reader = image::ImageReader::open(source).unwrap();
    reader.no_limits();
    let mut im = reader.decode().unwrap().into_rgb8();
    assert_eq!(im.dimensions(), (16000, 8000));
    let mut levels = Vec::new();
    for z in (0..=5).rev() {
        let (w, h) = im.dimensions();
        eprintln!("LOD {z}: {w} x {h}");
        if z == 1 {
            fs::write("listen/sky/gaia-dr4.jpg", jpeg(&im)).unwrap();
        }
        let mut tiles = Vec::new();
        for y in (0..h).step_by(250) {
            for x in (0..w).step_by(250) {
                // The three-pixel apron samples adjacent sky, including across longitude zero.
                let tile = RgbImage::from_fn(256, 256, |i, j| {
                    *im.get_pixel((w + x + i - 3) % w, (y + j).saturating_sub(3).min(h - 1))
                });
                tiles.push(jpeg(&tile));
            }
        }
        levels.push(tiles);
        if z > 0 {
            im = resize(&im, w / 2, h / 2, FilterType::Triangle);
        }
    }
    let tiles: Vec<_> = levels.into_iter().rev().flatten().collect();
    assert_eq!(tiles.len(), 2730);
    let mut pack = BufWriter::new(fs::File::create("listen/sky/dr4-tiles.bin").unwrap());
    let mut offset = u32::try_from((tiles.len() + 1) * 4).unwrap();
    pack.write_all(&offset.to_le_bytes()).unwrap();
    for tile in &tiles {
        offset = offset
            .checked_add(u32::try_from(tile.len()).unwrap())
            .unwrap();
        pack.write_all(&offset.to_le_bytes()).unwrap();
    }
    for tile in tiles {
        pack.write_all(&tile).unwrap();
    }
    pack.flush().unwrap();
    eprintln!("{offset} bytes");
}
