//! Offline DR4 import. Run from the workspace root, see listen/sky/README.md.
use std::{collections::HashSet, fs};

fn main() {
    let csv = fs::read_to_string(std::env::args().nth(1).expect("input CSV")).unwrap();
    let mut rows = csv.lines();
    assert_eq!(rows.next(), Some("source_id,ra,dec,phot_g_mean_mag,bp_rp"));
    let mut ids = HashSet::new();
    let mut zones = [0; 12];
    let mut stars = Vec::new();
    for line in rows {
        let mut cells = line.split(',');
        let id: u64 = cells.next().unwrap().parse().unwrap();
        assert!(ids.insert(id));
        let mut number = || cells.next().unwrap().parse::<f64>().unwrap();
        let (ra, dec, g) = (number(), number(), number());
        let bp = cells.next().unwrap();
        assert!(cells.next().is_none() && (0.0..360.0).contains(&ra));
        assert!((-90.0..=90.0).contains(&dec) && (-2.0..8.5).contains(&g));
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
    assert_eq!(ids.len(), 104343);
    assert!(zones.iter().all(|&n| n > 1000));
    stars.sort_unstable_by_key(|star| star.0);
    let mut packed = Vec::new();
    for (_, ra, dec, g, color) in stars {
        for fraction in [ra / 360., (dec + 90.) / 180.] {
            let q = (fraction * 16777215.).round() as u32;
            packed.extend_from_slice(&q.to_le_bytes()[..3]);
        }
        packed.extend_from_slice(&((g * 1000.).round() as i16).to_le_bytes());
        packed.push(color);
    }
    println!("{} unique sources. Declination counts {zones:?}", ids.len());
    fs::write("listen/sky/dr4.bin", packed).unwrap();
}
