//! Row-major offsets in the DR4 pyramid. Static WASM hosts can extract the
//! same JPEGs from the pack without embedding it in the WebAssembly module.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn gaia_tile_index(z: u32, x: u32, y: u32) -> Option<u32> {
    if z > 5 {
        return None;
    }
    let rows = 1 << z;
    (x < 2 * rows && y < rows).then(|| 2 * (rows * rows - 1) / 3 + 2 * rows * y + x)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn tile(path: &str) -> Option<&'static [u8]> {
    let mut parts = path
        .strip_prefix("/gaia/dr4-v1/")?
        .strip_suffix(".jpg")?
        .split('/');
    let mut next = || {
        let s = parts.next()?;
        if s.len() > 2 || s.starts_with('+') || (s.len() > 1 && s.starts_with('0')) {
            return None;
        }
        s.parse::<u32>().ok()
    };
    let index = gaia_tile_index(next()?, next()?, next()?)? as usize;
    if parts.next().is_some() {
        return None;
    }
    let data = include_bytes!("../sky/dr4-tiles.bin");
    let entry = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    data.get(entry(index)..entry(index + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pyramid_is_dense_and_every_tile_is_a_256_square() {
        let mut i = 0;
        for z in 0..=5 {
            for y in 0..1 << z {
                for x in 0..2 << z {
                    assert_eq!(gaia_tile_index(z, x, y), Some(i));
                    let jpeg = tile(&format!("/gaia/dr4-v1/{z}/{x}/{y}.jpg")).unwrap();
                    assert!(jpeg.starts_with(&[255, 216]) && jpeg.ends_with(&[255, 217]));
                    let frame = jpeg.windows(2).position(|s| s == [255, 192]).unwrap();
                    assert_eq!(jpeg[frame + 4..frame + 9], [8, 1, 0, 1, 0]);
                    i += 1;
                }
            }
        }
        assert_eq!(i, 2730);
    }

    #[test]
    fn reject_aliases_and_out_of_range_tiles() {
        for bad in [
            "5/64/0",
            "5/0/32",
            "6/0/0",
            "0/0/0/1",
            "+1/0/0",
            "0/00/0",
            "../0/0",
            "0//0",
            "4294967295/0/0",
        ] {
            assert!(tile(&format!("/gaia/dr4-v1/{bad}.jpg")).is_none());
        }
        assert_eq!(gaia_tile_index(u32::MAX, 0, 0), None);
        assert_eq!(gaia_tile_index(5, u32::MAX, u32::MAX), None);
    }
}
