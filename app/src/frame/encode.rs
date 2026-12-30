use super::ink::Canvas;
fn pack(p: &[u8], w: usize, bits: u8) -> Vec<u8> {
    if bits == 0 {
        return p.to_vec();
    }
    let mut out = vec![];
    let per = 8 / bits;
    for row in p.chunks_exact(w * 3) {
        for chunk in row.chunks(3 * per as usize) {
            let mut value = 0;
            for (i, rgb) in chunk.as_chunks::<3>().0.iter().enumerate() {
                let index = if bits == 1 {
                    u8::from(rgb[1] >= 128)
                } else {
                    ((rgb[1] as u16 + 42) / 85) as u8
                };
                value |= index << (8 - (i as u8 + 1) * bits)
            }
            out.push(value)
        }
    }
    out
}
fn bmp(w: u32, h: u32, p: &[u8], depth: u8) -> Vec<u8> {
    let bits = match depth {
        0 => 24u16,
        1 => 1,
        _ => 8,
    };
    let stride = (bits as usize * w as usize).div_ceil(8);
    let pad = (4 - stride % 4) % 4;
    let len = (stride + pad) as u32 * h;
    let entries = if depth == 0 { 0 } else { 1u32 << depth };
    let at = 54 + 4 * entries;
    let mut b = b"BM".to_vec();
    for n in [
        at + len,
        0,
        at,
        40,
        w,
        h,
        1 + ((bits as u32) << 16),
        0,
        len,
        2835,
        2835,
        entries,
        0,
    ] {
        b.extend(n.to_le_bytes())
    }
    for i in 0..entries {
        let c = (255 * i / (entries - 1)) as u8;
        b.extend([c, c, c, 0])
    }
    for row in pack(p, w as usize, if depth == 2 { 8 } else { depth })
        .chunks_exact(stride)
        .rev()
    {
        if depth == 0 {
            for rgb in row.as_chunks::<3>().0 {
                b.extend([rgb[2], rgb[1], rgb[0]])
            }
        } else {
            b.extend(row)
        }
        b.resize(b.len() + pad, 0)
    }
    b
}
pub fn encode(c: Canvas, rotation: u64, is_bmp: bool) -> Result<Vec<u8>, String> {
    let (a, b) = (c.pixels.width(), c.pixels.height());
    let (w, h) = if matches!(rotation, 90 | 270) {
        (b, a)
    } else {
        (a, b)
    };
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for (i, p) in c.pixels.data().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as u32 % a, i as u32 / a);
        let (xx, yy) = match rotation {
            90 => (b - 1 - y, x),
            180 => (a - 1 - x, b - 1 - y),
            270 => (y, a - 1 - x),
            _ => (x, y),
        };
        let offset = ((yy * w + xx) * 3) as usize;
        rgb[offset..offset + 3].copy_from_slice(&p[..3])
    }
    if is_bmp {
        return Ok(bmp(w, h, &rgb, c.bits));
    }
    let mut bytes = vec![];
    {
        let mut enc = png::Encoder::new(&mut bytes, w, h);
        enc.set_color(if c.bits == 0 {
            png::ColorType::Rgb
        } else {
            png::ColorType::Grayscale
        });
        enc.set_depth(match c.bits {
            1 => png::BitDepth::One,
            2 => png::BitDepth::Two,
            _ => png::BitDepth::Eight,
        });
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&pack(&rgb, w as usize, c.bits))
            .map_err(|e| e.to_string())?
    }
    Ok(bytes)
}
