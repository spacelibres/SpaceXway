//! Offline DR4 import. Run from the workspace root, see listen/sky/README.md.
use std::{collections::HashMap, fs};

fn main() {
    let files: Vec<_> = std::env::args()
        .skip(1)
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();
    assert_eq!(
        files.len(),
        2,
        "expected the bright and extended TAP snapshots"
    );
    let mut ids = HashMap::new();
    let mut zones = [0; 12];
    let mut stars = Vec::new();
    for csv in &files {
        let mut rows = csv.lines();
        assert_eq!(rows.next(), Some("source_id,ra,dec,phot_g_mean_mag,bp_rp"));
        for line in rows {
            let mut cells = line.split(',');
            let id: u64 = cells.next().unwrap().parse().unwrap();
            if let Some(prev) = ids.insert(id, line) {
                assert_eq!(prev, line, "conflicting records for Gaia source {id}");
                continue;
            }
            let mut number = || cells.next().unwrap().parse::<f64>().unwrap();
            let (ra, dec, g) = (number(), number(), number());
            let bp = cells.next().unwrap();
            assert!(cells.next().is_none() && (0.0..360.0).contains(&ra));
            assert!((-90.0..=90.0).contains(&dec) && (-2.0..10.0).contains(&g));
            zones[(((dec + 90.) / 15.) as usize).min(11)] += 1;
            let color = if bp.is_empty() {
                255
            } else {
                let value: f64 = bp.parse().unwrap();
                assert!(value.is_finite());
                ((value + 0.6) * 50.).round().clamp(0., 254.) as u8
            };
            stars.push((id, ra, dec, g, color));
        }
    }
    assert_eq!(ids.len(), 468661);
    assert!(zones.iter().all(|&n| n > 1000));
    stars.sort_unstable_by_key(|star| star.0);
    let (mut bright, mut faint) = (Vec::new(), Vec::new());
    for (_, ra, dec, g, color) in stars {
        let packed = if g < 8.5 { &mut bright } else { &mut faint };
        for fraction in [ra / 360., (dec + 90.) / 180.] {
            let q = (fraction * 16777215.).round() as u32;
            packed.extend_from_slice(&q.to_le_bytes()[..3]);
        }
        packed.extend_from_slice(&((g * 1000.).round() as i16).to_le_bytes());
        packed.push(color);
    }
    println!("{} unique sources. Declination counts {zones:?}", ids.len());
    assert_eq!(bright.len(), 104343 * 9);
    println!(
        "{} missing colours",
        bright
            .as_chunks::<9>()
            .0
            .iter()
            .chain(faint.as_chunks::<9>().0)
            .filter(|r| r[8] == 255)
            .count()
    );
    fs::write("listen/sky/dr4.bin", bright).unwrap();
    fs::write("listen/sky/dr4-faint.bin", faint).unwrap();
}
