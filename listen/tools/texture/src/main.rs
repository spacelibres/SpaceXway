//! Convert the licensed Cartesian survey to a WebGL texture. No generated stars.
use image::{
    codecs::jpeg::JpegEncoder,
    imageops::{FilterType, resize},
};
fn main() {
    let source = std::env::args().nth(1).expect("ESA DR4 Cartesian PNG");
    let im = image::open(source).unwrap().into_rgb8();
    assert_eq!(im.dimensions(), (8000, 4000));
    let scaled = resize(&im, 4096, 2048, FilterType::Lanczos3);
    let file = std::fs::File::create("listen/sky/gaia-dr4.jpg").unwrap();
    JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 93)
        .encode_image(&scaled)
        .unwrap();
}
