//! Convert equatorial line endpoints to the engine's right-handed unit sphere.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const FAINT: &[u8] = include_bytes!("../sky/dr4-faint.bin");
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn faint_catalogue() -> Vec<u8> {
    FAINT.to_vec()
}

const GAIA: &[u8] = include_bytes!("../sky/dr4.bin");
pub const GALAXY: &[u8] = include_bytes!("../sky/gaia-dr4.jpg");
const RGB: &[u8] = include_bytes!("../sky/dr4-rgb.bin");
const FAINT_RGB: &[u8] = include_bytes!("../sky/dr4-faint-rgb.bin");

// Keep the raw nine-byte catalogue API. WebGL receives the same astrometry
// and G magnitude with an RGB triple in place of the old one-byte colour.
fn lit(stars: &[u8], colours: &[u8]) -> Vec<u8> {
    assert_eq!(stars.len() % 9, 0);
    assert_eq!(stars.len() / 3, colours.len());
    let mut out = Vec::with_capacity(stars.len() / 9 * 11);
    for (s, c) in stars
        .as_chunks::<9>()
        .0
        .iter()
        .zip(colours.as_chunks::<3>().0)
    {
        out.extend_from_slice(&s[..8]);
        out.extend_from_slice(c);
    }
    out
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn light_catalogue() -> Vec<u8> {
    lit(FAINT, FAINT_RGB)
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn galaxy_texture() -> Vec<u8> {
    GALAXY.to_vec()
}

const FIGURES: &str = include_str!("../sky/constellations.lines.json");
const LABELS: &str = include_str!("../sky/constellations.json");

// Equal steps in right ascension and sin(declination) enclose equal solid
// angles. Rank only for display. Neither coordinate nor magnitude is changed.
const COLUMNS: usize = 96;
const ROWS: usize = 48;

fn sky_cell(row: &[u8]) -> usize {
    let fraction = |v: &[u8]| f64::from(u32::from_le_bytes([v[0], v[1], v[2], 0])) / 16_777_215.;
    let x = (fraction(row) * COLUMNS as f64) as usize % COLUMNS;
    let sin_dec = ((fraction(&row[3..]) - 0.5) * std::f64::consts::PI).sin();
    let y = ((sin_dec + 1.) * 0.5 * ROWS as f64) as usize;
    x + COLUMNS * y.min(ROWS - 1)
}

fn sky_order() -> Vec<u8> {
    let mut cells = vec![Vec::new(); COLUMNS * ROWS];
    for (index, row) in GAIA
        .as_chunks::<9>()
        .0
        .iter()
        .chain(FAINT.as_chunks::<9>().0.iter())
        .enumerate()
    {
        let g = i16::from_le_bytes([row[6], row[7]]);
        cells[sky_cell(row)].push((g, index));
    }
    let mut ranks = vec![0; (GAIA.len() + FAINT.len()) / 9];
    for cell in &mut cells {
        cell.sort_unstable();
        for (rank, &(_, index)) in cell.iter().enumerate() {
            ranks[index] = u8::try_from(rank).unwrap_or(u8::MAX);
        }
    }
    ranks
}

fn unit(point: &Value) -> [f32; 3] {
    let ra = point[0].as_f64().unwrap().to_radians();
    let dec = point[1].as_f64().unwrap().to_radians();
    let (s, c) = dec.sin_cos();
    [(c * ra.cos()) as f32, s as f32, (-c * ra.sin()) as f32]
}

fn figures() -> Value {
    let paths = serde_json::from_str::<Value>(FIGURES).unwrap();
    let labels = serde_json::from_str::<Value>(LABELS).unwrap();
    let pretty = include_str!("../sky/zh.txt").split_whitespace();
    let extra: Vec<_> = include_str!("../sky/names.tsv")
        .lines()
        .map(|line| {
            let (tag, names) = line.split_once('\t').unwrap();
            let fields: Vec<_> = names.split('\t').collect();
            assert_eq!(fields.len(), 89);
            (tag, fields)
        })
        .collect();
    let mut edges = Vec::new();
    let mut names = Vec::new();
    for ((shape, title), zh) in paths["features"]
        .as_array()
        .unwrap()
        .iter()
        .zip(labels["features"].as_array().unwrap())
        .zip(pretty)
    {
        assert_eq!(shape["id"], title["id"]);
        let mut points = Vec::new();
        for path in shape["geometry"]["coordinates"].as_array().unwrap() {
            for coord in path.as_array().unwrap() {
                let p = unit(coord);
                if !points.contains(&p) {
                    points.push(p);
                }
            }
            for pair in path.as_array().unwrap().windows(2) {
                edges.extend(unit(&pair[0]));
                edges.extend(unit(&pair[1]));
            }
        }
        let props = &title["properties"];
        let mut words = BTreeMap::from([("la", props["name"].as_str().unwrap())]);
        for &(lang, _) in crate::locale::LANGUAGES {
            let key = match lang {
                "cs" => "cz",
                "pt-BR" => "pt",
                other => other,
            };
            let value = if lang == "zh-CN" {
                Some(zh)
            } else {
                props[key].as_str()
            };
            if let Some(name) = value.filter(|s| !s.is_empty()) {
                words.insert(lang, name);
            }
        }
        for (tag, fields) in &extra {
            words.insert(*tag, fields[names.len()]);
        }
        let centre = unit(&title["geometry"]["coordinates"]);
        points.sort_by(|a, b| {
            let dist = |p: &[f32; 3]| {
                p.iter()
                    .zip(centre)
                    .map(|(x, y)| (x - y).powi(2))
                    .sum::<f32>()
            };
            dist(a).total_cmp(&dist(b))
        });
        names.push(json!([title["id"], centre, words, points]));
    }
    assert_eq!(names.len(), 89); // Serpens has two separate figures.
    json!({"edges": edges, "names": names})
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn globe_script() -> String {
    let mut src = include_str!("../site/app.js").to_owned();
    let from = src.find("const STAR_V = `").unwrap() + "const STAR_V = `".len();
    let to = from + src[from..].find('`').unwrap();
    src.replace_range(from..to, include_str!("../sky/star.vert"));
    let from = src.find("const STAR_F = `").unwrap() + "const STAR_F = `".len();
    let to = from + src[from..].find('`').unwrap();
    src.replace_range(from..to, include_str!("../sky/star.frag"));
    let first = src.find("/* the 9,096 stars").unwrap();
    let end = src.find("/* the dome:").unwrap();
    let layer = include_str!("../sky/render.js")
        .replace("__SKY_JSON__", &figures().to_string())
        .replace("__FAINT_COUNT__", &(FAINT.len() / 9).to_string())
        .replace("__ORDER__", &STANDARD.encode(sky_order()))
        .replace("__TILES__", include_str!("../sky/tiles.js"))
        .replace("__GALAXY_SHADER__", include_str!("../sky/galaxy.frag"))
        .replace("__GAIA__", &STANDARD.encode(lit(GAIA, RGB)));
    // A canvas size assignment clears the default buffer. The upstream adaptive
    // quality trial runs *after* drawing, so resizing there loses two frames.
    // Allocate offscreen targets as usual, then resize only at presentation.
    // The two zero-dt prewarm poses must never present or request sky tiles.
    let rest = src[end..]
        .replace("cv.width = w; cv.height = h;", "")
        .replace("pass(null, P.last,", r#"if (cv.width !== targets.w) cv.width = targets.w;
  if (cv.height !== targets.h) cv.height = targets.h;
  pass(null, P.last,"#)
        .replace("  finish();\n}", "  if (dt > 0) finish();\n}")
        .replace("P.star.set(F, { uSpin: -spin }); gl.bindVertexArray(stars.vao); gl.drawArrays(gl.POINTS, 0, stars.n);",
                 "if (dt > 0) figures.draw(spin,m,dt);");
    // In portrait leave enough sky above and below the globe. Keep the
    // ordinary zoom range when the user deliberately moves closer.
    let rest = rest
        .replace(
            "emit('frame', t, dt);",
            "emit('frame', t, dt); figures.layout();",
        )
        .replace(
            "START.z += .28; goal.z = START.z;",
            "START.z = log(max(4.3, 4.2 * H/W - 1)); goal.z = START.z;",
        )
        .replace("START.z + (W < 700 ? .28 : 0)", "START.z");
    format!(
        "/* SpaceXway.com Gaia DR4 adaptation · 2026-12-31 · GPL-3.0-only */\n{}{}\n{rest}",
        &src[..first],
        layer
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prewarm_and_quality_trials_cannot_clear_a_presented_frame() {
        let js = globe_script();
        assert!(!js.contains("cv.width = w;"));
        assert_eq!(js.matches("cv.width = ").count(), 1);
        assert_eq!(js.matches("cv.height = ").count(), 1);
        assert!(js.contains("cv.height = targets.h;\n  pass(null, P.last,"));
        assert!(js.contains("if (dt > 0) finish();"));
        assert!(js.contains("if (dt > 0) figures.draw(spin,m,dt);"));
    }

    #[test]
    fn photometry_keeps_positions_and_magnitudes() {
        for (stars, c) in [(GAIA, RGB), (FAINT, FAINT_RGB)] {
            let buffer = lit(stars, c);
            let mut red = 0;
            let mut blue = 0;
            for (a, b) in stars
                .as_chunks::<9>()
                .0
                .iter()
                .zip(buffer.as_chunks::<11>().0)
            {
                assert_eq!(&a[..8], &b[..8]);
                assert_eq!(b[8..].iter().max(), Some(&255));
                red += usize::from(b[8] > b[10]);
                blue += usize::from(b[8] < b[10]);
            }
            assert!(red > 1000 && blue > 1000);
        }
        assert!(GALAXY.starts_with(&[255, 216]) && GALAXY.ends_with(&[255, 217]));
    }
    #[test]
    fn density_ranks_are_local_and_ordered() {
        let ranks = sky_order();
        let mut cells = vec![Vec::new(); COLUMNS * ROWS];
        for (row, rank) in GAIA
            .as_chunks::<9>()
            .0
            .iter()
            .chain(FAINT.as_chunks::<9>().0.iter())
            .zip(ranks)
        {
            cells[sky_cell(row)].push((i16::from_le_bytes([row[6], row[7]]), rank));
        }
        for cell in &mut cells {
            cell.sort_unstable();
            assert!(cell.len() >= 24);
            assert_eq!(cell.iter().filter(|(_, rank)| *rank < 24).count(), 24);
            for (index, (_, rank)) in cell.iter().enumerate() {
                assert_eq!(usize::from(*rank), index.min(255));
            }
        }
        assert_eq!(sky_cell(&[255; 9]), COLUMNS * (ROWS - 1));
        assert_eq!(sky_cell(&[0; 9]), 0);
    }
    #[test]
    fn celestial_coverage() {
        assert_eq!(GAIA.len(), 104343 * 9);
        assert_eq!(FAINT.len(), 364318 * 9);
        assert_eq!((GAIA.len() + FAINT.len()) / 9, 468661);
        let mut faint_bins = [[0; 12]; 6];
        let mut bins = [[0; 12]; 6];
        let angle = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], 0]) as usize;
        for row in GAIA.as_chunks::<9>().0 {
            bins[angle(&row[3..]) * 6 / 16777216][angle(row) * 12 / 16777216] += 1;
            assert!(i16::from_le_bytes([row[6], row[7]]) <= 8500);
        }
        assert!(bins.iter().flatten().all(|n| *n > 0));
        for row in FAINT.as_chunks::<9>().0 {
            faint_bins[angle(&row[3..]) * 6 / 16777216][angle(row) * 12 / 16777216] += 1;
            assert!((8500..=10000).contains(&i16::from_le_bytes([row[6], row[7]])));
        }
        assert!(faint_bins.iter().flatten().all(|n| *n > 0));
        let sky = figures();
        let labels = sky["names"].as_array().unwrap();
        assert_eq!(
            labels
                .iter()
                .map(|n| n[0].as_str().unwrap())
                .collect::<std::collections::HashSet<_>>()
                .len(),
            88
        );
        assert!(
            labels
                .iter()
                .any(|n| n[0] == "Ori" && n[2]["zh-CN"] == "猎户座")
        );
        for &(tag, _) in crate::locale::LANGUAGES {
            assert!(
                labels
                    .iter()
                    .all(|n| n[2][tag].as_str().is_some_and(|s| !s.trim().is_empty())),
                "{tag}"
            );
        }
        let edges = sky["edges"].as_array().unwrap();
        assert!(edges.len() > 2000 && edges.len().is_multiple_of(6));
        for v in edges.as_chunks::<3>().0 {
            let sq: f64 = v.iter().map(|n| n.as_f64().unwrap().powi(2)).sum();
            assert!((sq - 1.).abs() < 1e-6);
        }
    }
}
