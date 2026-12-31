//! Display colour calibration for the SpaceXway Gaia DR4 layer.
//! See ../sky/README.md for the four input snapshots and their hashes.
use std::{collections::BTreeMap, env, fs};

type Pair = [f64; 2];
type Bucket = (i32, i32, i32);
#[derive(Default)]
struct Star {
    g: f64,
    position: [u32; 2],
    bp_rp: Option<f64>,
    bands: Option<Pair>,
    atmosphere: Option<Bucket>,
    chemistry: [Option<i32>; 3],
}
fn value(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let v: f64 = s.parse().expect("catalogue number");
    assert!(v.is_finite());
    Some(v)
}
fn bin(s: &str, lo: f64, hi: f64, scale: f64) -> Option<i32> {
    value(s)
        .filter(|x| (lo..=hi).contains(x))
        .map(|v| (v * scale).round() as i32)
}
fn table(path: &str, header: &str, mut process: impl FnMut(u64, &[&str])) {
    let csv = fs::read_to_string(path).unwrap();
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some(header));
    let mut fields = Vec::new();
    let count = header.split(',').count();
    for line in lines {
        fields.clear();
        fields.extend(line.split(','));
        assert_eq!(fields.len(), count);
        process(fields[0].parse().unwrap(), &fields[1..]);
    }
}
fn medians<K: Ord>(groups: BTreeMap<K, Vec<Pair>>, min: usize) -> BTreeMap<K, Pair> {
    groups
        .into_iter()
        .filter(|(_, v)| v.len() >= min)
        .map(|(k, mut v)| {
            let m = std::array::from_fn(|i| {
                let mid = v.len() / 2;
                v.select_nth_unstable_by(mid, |a, b| a[i].total_cmp(&b[i]))
                    .1[i]
            });
            (k, m)
        })
        .collect()
}
struct Calibration {
    continuum: BTreeMap<Bucket, Pair>,
    offsets: BTreeMap<(usize, i32), Pair>,
}
impl Calibration {
    fn fit(stars: &BTreeMap<u64, Star>) -> Self {
        let mut groups = BTreeMap::new();
        for s in stars.values() {
            if let (Some(k), Some(p)) = (s.atmosphere, s.bands) {
                groups.entry(k).or_insert_with(Vec::new).push(p);
            }
        }
        let continuum = medians(groups, 16);
        // Estimate residual colours relative to similar atmospheres. These
        // correlations are descriptive, not isolated emission line strengths.
        let mut chem = BTreeMap::new();
        for s in stars.values() {
            if let (Some(base), Some(p)) = (s.atmosphere.and_then(|k| continuum.get(&k)), s.bands) {
                for (i, b) in s.chemistry.iter().enumerate() {
                    if let Some(k) = b {
                        chem.entry((i, *k))
                            .or_insert_with(Vec::new)
                            .push([p[0] - base[0], p[1] - base[1]]);
                    }
                }
            }
        }
        Self {
            continuum,
            offsets: medians(chem, 50),
        }
    }
    fn predict(&self, s: &Star) -> Option<(Pair, bool)> {
        let mut color = *self.continuum.get(&s.atmosphere?)?;
        let mut delta = [0.; 2];
        let mut count = 0;
        for (i, x) in s.chemistry.iter().enumerate() {
            if let Some(d) = x.and_then(|k| self.offsets.get(&(i, k))) {
                for j in 0..2 {
                    delta[j] += d[j].clamp(-0.08, 0.08);
                }
                count += 1;
            }
        }
        if count > 0 {
            for j in 0..2 {
                color[j] += delta[j] / f64::from(count);
            }
        }
        Some((color, count > 0))
    }
}
// Treat the catalogue magnitudes as relative passband fluxes. Centre the
// display white balance on BP-G=0.27, G-RP=0.35. Compress extreme colours.
fn rgb([blue, red]: Pair) -> [u8; 3] {
    let r = 10f64.powf(0.7 * (red - 0.35));
    let b = 10f64.powf(-0.7 * (blue - 0.27));
    // Gaia G overlaps both bands. It is not a green filter. Limit its
    // contribution when a bright or blended source has inconsistent colours.
    let centre = (r * b).sqrt();
    let g = 1f64.clamp(centre * 0.92, centre * 1.04).min(r.max(b));
    let values = [r, g, b];
    let peak = values.into_iter().fold(0., f64::max);
    values.map(|v| ((0.045 + 0.955 * v / peak) * 255.).round() as u8)
}
fn main() {
    let paths: Vec<_> = env::args().skip(1).collect();
    assert_eq!(paths.len(), 4);
    let mut stars = BTreeMap::<u64, Star>::new();
    for path in &paths[..2] {
        table(path, "source_id,ra,dec,phot_g_mean_mag,bp_rp", |id, v| {
            let g = value(v[2]).unwrap();
            let position = [
                value(v[0]).unwrap() / 360.,
                (value(v[1]).unwrap() + 90.) / 180.,
            ]
            .map(|x| (x * 16_777_215.).round() as u32);
            let bp_rp = value(v[3]);
            if let Some(s) = stars.get(&id) {
                assert_eq!((s.position, s.g, s.bp_rp), (position, g, bp_rp));
            } else {
                stars.insert(
                    id,
                    Star {
                        g,
                        position,
                        bp_rp,
                        ..Default::default()
                    },
                );
            }
        });
    }
    assert_eq!(stars.len(), 468661);
    table(
        &paths[2],
        "source_id,phot_bp_mean_mag,phot_rp_mean_mag,teff,logg,mh",
        |id, v| {
            if let Some(s) = stars.get_mut(&id) {
                if let (Some(bp), Some(rp)) = (value(v[0]), value(v[1]))
                    && (-1.5..4.5).contains(&(bp - s.g))
                    && (-1.5..4.).contains(&(s.g - rp))
                {
                    s.bands = Some([bp - s.g, s.g - rp]);
                }
                if let (Some(t), Some(g), Some(m)) = (
                    bin(v[2], 2000., 60000., 0.01),
                    bin(v[3], -1., 6., 2.),
                    bin(v[4], -5., 1.5, 4.),
                ) {
                    s.atmosphere = Some((t, g, m));
                }
            }
        },
    );
    table(
        &paths[3],
        "source_id,mgfe_gspspec,cafe_gspspec,tife_gspspec",
        |id, v| {
            if let Some(s) = stars.get_mut(&id) {
                s.chemistry = std::array::from_fn(|i| bin(v[i], -2., 2., 10.));
            }
        },
    );
    let model = Calibration::fit(&stars);
    let (mut bands, mut atmosphere, mut elements, mut fallback, mut neutral) = (0, 0, 0, 0, 0);
    for (bright, path) in [(true, "dr4"), (false, "dr4-faint")] {
        let mut output = Vec::new();
        let source = fs::read(format!("listen/sky/{path}.bin")).unwrap();
        let mut raw = source.chunks_exact(9);
        for s in stars.values().filter(|s| (s.g < 8.5) == bright) {
            let row = raw.next().unwrap();
            for (i, angle) in s.position.iter().enumerate() {
                assert_eq!(row[3 * i..3 * i + 3], angle.to_le_bytes()[..3]);
            }
            assert_eq!(
                i16::from_le_bytes([row[6], row[7]]),
                (s.g * 1000.).round() as i16
            );
            let predicted = model.predict(s);
            if let Some((_, has_chem)) = predicted {
                atmosphere += 1;
                elements += usize::from(has_chem);
            }
            let color = if let Some(mut p) = s.bands {
                bands += 1;
                if let Some((typical, _)) = predicted {
                    for j in 0..2 {
                        p[j] += 0.2 * (typical[j] - p[j]).clamp(-0.18, 0.18);
                    }
                }
                p
            } else if let Some(c) = s.bp_rp {
                fallback += 1;
                [c * 0.44, c * 0.56]
            } else if let Some((p, _)) = predicted {
                p
            } else {
                neutral += 1;
                [0.27, 0.35]
            };
            output.extend(rgb(color));
        }
        assert!(raw.next().is_none());
        fs::write(format!("listen/sky/{path}-rgb.bin"), output).unwrap();
    }
    println!(
        "bands {bands}, atmosphere {atmosphere}, elements {elements}, BP-RP fallback {fallback}, neutral {neutral}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colour_order_and_white_point() {
        assert_eq!(rgb([0.27, 0.35]), [255; 3]);
        for n in -60..400 {
            let colour = f64::from(n) / 100.;
            let [r, g, b] = rgb([colour * 0.44, colour * 0.56]);
            assert!(g <= r.max(b));
            if colour < 0.6 {
                assert!(b > r);
            }
            if colour > 0.65 {
                assert!(r > b);
            }
        }
    }
    #[test]
    fn chemistry_requires_supported_groups() {
        let mut stars = BTreeMap::new();
        for id in 0..160 {
            stars.insert(
                id,
                Star {
                    bands: Some([if id < 55 { 0.3 } else { 0.27 }, 0.35]),
                    atmosphere: Some((55, 8, 0)),
                    chemistry: [Some(if id < 55 { 1 } else { 0 }), None, None],
                    ..Default::default()
                },
            );
        }
        let m = Calibration::fit(&stars);
        let mut s = Star {
            atmosphere: Some((55, 8, 0)),
            ..Default::default()
        };
        assert_eq!(m.predict(&s), Some(([0.27, 0.35], false)));
        s.chemistry[0] = Some(1);
        assert_eq!(m.predict(&s), Some(([0.3, 0.35], true)));
        s.atmosphere = None;
        assert!(m.predict(&s).is_none());
    }
}
