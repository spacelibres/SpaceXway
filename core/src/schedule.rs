//! Place RX snapshots on subframe 5 of even LTE frames. Based on sched_sib1.py.
// Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
use serde_json::Value;
const SNAP: f64 = 7862. / 7.68e6;
const FFT: f64 = 2048. / 30.72e6;
fn offset(j: i64) -> f64 {
    let sym = j % 7;
    (if sym == 0 {
        160
    } else {
        2352 + 2192 * (sym - 1)
    }) as f64
        / 30.72e6
        + (j / 7) as f64 * 0.0005
}
#[derive(Debug)]
pub struct Plan {
    pub pci: u16,
    pub timing: [u32; 4],
    pub snapshots: usize,
    sfn: i64,
    n: i64,
    delay: f64,
    hz: f64,
    drift: f64,
    reference: f64,
    mhz: f64,
    clock: f64,
}
impl Plan {
    fn shift(&self, t: f64) -> f64 {
        let d = t - self.reference;
        self.delay - (self.hz * d + 0.5 * self.drift * d * d) / self.mhz * 1e-6
    }
    fn start(&self, n: i64) -> f64 {
        let t = n as f64 * 0.01;
        t + self.shift(t)
    }
    fn number(&self, n: i64) -> i64 {
        (self.sfn + n - self.n).rem_euclid(1024)
    }
    fn frame(&self, t: f64) -> i64 {
        ((t - self.shift(t)) / 0.01).floor() as i64
    }
    pub fn hits(&self, cycles: impl IntoIterator<Item = u64>) -> [usize; 3] {
        let mut count = [0; 3];
        for c in cycles {
            let t = c as f64 / self.clock;
            let n = self.frame(t);
            let n = n + self.number(n) % 2;
            let k = (3..14)
                .filter(|&j| (0.0..=SNAP - FFT).contains(&(self.start(n) + 0.005 + offset(j) - t)))
                .count();
            if k == 11 {
                count[0] += 1
            } else if k != 0 {
                count[1] += 1
            }
            count[2] += 1;
        }
        count
    }
}
pub fn plan(data: &[u8], result: &Value, ppm: f64, mhz: f64) -> Option<Plan> {
    if !(-500.0..=500.).contains(&ppm) || !(1700.0..=3000.).contains(&mhz) {
        return None;
    }
    let v = crate::capture::frames(data).ok()?;
    if v.len() < 60 || v.windows(2).any(|q| q[0].cycles >= q[1].cycles) {
        return None;
    }
    let g = 160e6 * (1. + ppm * 1e-6);
    let t0 = v[0].cycles as f64 / g;
    let end = v.last()?.cycles as f64 / g;
    let span = end - t0;
    let nw = if span < 11. {
        1.
    } else {
        (span / 8.1).round_ties_even()
    };
    let cells = result["cells"].as_array()?;
    let available = |q: &Value| {
        q["frame_number"].is_i64() && q["delay_us"].is_number() && q["utc_of_frame"].is_number()
    };
    let live = cells.iter().any(|q| available(q) && q["off"].is_null());
    let q = cells
        .iter()
        .rev()
        .filter(|q| available(q) && (!live || q["off"].is_null()))
        .max_by(|a, b| {
            a["sib1_hex"]
                .is_null()
                .cmp(&b["sib1_hex"].is_null())
                .then_with(|| {
                    a["mib_sigma"]
                        .as_f64()
                        .unwrap_or(0.)
                        .total_cmp(&b["mib_sigma"].as_f64().unwrap_or(0.))
                })
        })?;
    let mut p = Plan {
        pci: q["pci"].as_u64()?.try_into().ok()?,
        snapshots: v.len(),
        timing: [0; 4],
        sfn: q["frame_number"].as_i64()?,
        n: ((q["utc_of_frame"].as_f64()? - result["utc0"].as_f64()? + t0) * 100.).round_ties_even()
            as i64,
        delay: q["delay_us"].as_f64()? * 1e-6,
        hz: q["doppler_hz"].as_f64()?,
        drift: q["drift_hz_s"].as_f64()?,
        reference: t0 + span / nw / 2.,
        mhz,
        clock: g,
    };
    if !(0..1024).contains(&p.sfn)
        || p.n.unsigned_abs() > 1 << 48
        || p.delay.abs() > 1.
        || p.hz.abs() > 1e6
        || p.drift.abs() > 1e5
        || span > 86400.
    {
        return None;
    }
    let lead = (SNAP - (offset(13) + FFT - offset(0))) / 2. - offset(0);
    let after = end + 1.2;
    let n = p.frame(after);
    let n = (n..n + 8).find(|&n| p.number(n) % 2 == 0 && p.start(n) + 0.005 - lead >= after)?;
    let cycles = ((p.start(n) + 0.005 - lead) * g).round_ties_even() as u128;
    let rate = 1. - (p.hz + p.drift * (n as f64 * 0.01 - p.reference)) / mhz * 1e-6;
    let t = (0.04 * rate * g * 65536.).round_ties_even() as u128;
    let whole = t >> 16;
    if !(6387200..=6412800).contains(&whole) {
        return None;
    }
    let k = (cycles << 16) / t;
    let phi = (cycles - ((k * t) >> 16)) % whole;
    p.timing = [whole as u32, (t & 65535) as u32, phi as u32, 0];
    Some(p)
}
