//! Terrestrial LTE broadcast receiver. Port of lte_cells.h, c6_band_det.c and
//! tower_sib1.c by Keven Crick, Copyright (C) 2026.
// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
mod control;
mod mib;
mod sync;
mod tower;
use num_complex::{Complex32 as C, Complex64 as D};
use obs_core::capture::{Frame, snapshots};
use obs_satellite::lte::{PC, PT, crc, encode, gold, pss, sss, turbo};
use rustfft::{Fft, FftPlanner};
use serde_json::{Value, json};
use std::{f64::consts::TAU, sync::Arc};

const RB: [usize; 6] = [6, 15, 25, 50, 75, 100];
const BW: [f64; 6] = [1.4, 3., 5., 10., 15., 20.];
fn phase(cycles: f64) -> C {
    let (im, re) = (TAU * cycles).sin_cos();
    C::new(re as f32, im as f32)
}
fn round(x: f64, n: f64) -> f64 {
    (x * n).round_ties_even() / n
}
fn carrier(k: usize, n: usize) -> isize {
    k as isize - (n / 2) as isize + (k >= n / 2) as isize
}
fn off(l: usize) -> f64 {
    if l == 0 {
        160. / 30.72
    } else {
        (2352 + 2192 * (l - 1)) as f64 / 30.72
    }
}
fn sign(bit: u8) -> f32 {
    1. - 2. * bit as f32
}
fn refs(id: usize, ns: usize, l: usize, rb: usize) -> Vec<C> {
    let bits = gold(
        (1024 * (7 * (ns + 1) + l + 1) * (2 * id + 1) + 2 * id + 1) as u32,
        440,
    );
    bits[220 - 2 * rb..220 + 2 * rb]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| C::new(sign(b[0]), sign(b[1])) * std::f32::consts::FRAC_1_SQRT_2)
        .collect()
}
fn comb(id: usize, p: usize, q: usize) -> usize {
    (id + 3 * ((p + q) % 2)) % 6
}
fn interleave(n: usize) -> Vec<usize> {
    let rows = n.div_ceil(32);
    PC.into_iter()
        .flat_map(|c| (0..rows).filter_map(move |q| (q * 32 + c).checked_sub(32 * rows - n)))
        .collect()
}
fn coded(mut bits: Vec<u8>, mask: u16) -> Vec<f32> {
    let check = crc(&bits, 0x1021, 16) ^ mask as u32;
    bits.extend((0..16).rev().map(|i| ((check >> i) & 1) as u8));
    encode(&bits)
}
/// Median whiten in 20-bin groups and reject persistent narrow lines.
fn flatten(frames: &[Frame], wide: bool) -> Vec<Vec<C>> {
    let n = if wide { 16380 } else { 16000 };
    let mut planner = FftPlanner::new();
    let f = planner.plan_fft_forward(n);
    let mut power = vec![0f64; n];
    let mut spectra: Vec<_> = frames
        .iter()
        .map(|frame| {
            let mut x = frame.signal(16380);
            x.truncate(n);
            f.process(&mut x);
            for (p, z) in power.iter_mut().zip(&x) {
                *p += (z.norm_sqr() / frames.len() as f32) as f64;
            }
            x
        })
        .collect();
    let mut weights = vec![0.; n];
    for k in (0..n).step_by(20) {
        let mut group: [_; 121] = std::array::from_fn(|j| power[(k + j + n - 60) % n] as f32);
        let median = *group.select_nth_unstable_by(60, f32::total_cmp).1;
        for j in k..k + 20 {
            if median > 0. && power[j] <= 4. * median as f64 {
                weights[j] = (median * if wide { n as f32 } else { 1. }).sqrt().recip()
            }
        }
    }
    let b = planner.plan_fft_inverse(n);
    for row in &mut spectra {
        for (x, w) in row.iter_mut().zip(&weights) {
            *x *= *w
        }
        if wide {
            b.process(row)
        }
    }
    spectra
}
struct Cell {
    fc: f64,
    id: usize,
    ppm: f64,
    fr: f64,
    ports: usize,
    m: mib::Mib,
    ok: bool,
    summary: Value,
}
impl Cell {
    fn rb(&self) -> usize {
        RB[self.m.h >> 3]
    }
    fn sfn(&self, f: i64) -> i64 {
        self.m.sfn as i64 + f - self.m.n0
    }
}
/// Optional negative controls applied after cell acquisition.
#[derive(Clone, Copy, Debug)]
pub struct TowerOptions {
    pub rnti: u16,
    pub id_offset: usize,
    pub odd: bool,
    pub shuffle: Option<u32>,
    pub half: Option<usize>,
}
impl Default for TowerOptions {
    fn default() -> Self {
        Self {
            rnti: 0xffff,
            id_offset: 0,
            odd: false,
            shuffle: None,
            half: None,
        }
    }
}
pub fn decode(data: &[u8], lo: u16, ppm: f64) -> Result<Value, String> {
    run(data, lo, ppm, None)
}
pub fn tower(data: &[u8], lo: u16, ppm: f64) -> Result<Value, String> {
    tower_with(data, lo, ppm, TowerOptions::default())
}
pub fn tower_with(data: &[u8], lo: u16, ppm: f64, options: TowerOptions) -> Result<Value, String> {
    run(data, lo, ppm, Some(options))
}
fn run(data: &[u8], lo: u16, ppm: f64, opts: Option<TowerOptions>) -> Result<Value, String> {
    if !ppm.is_finite() || ppm.abs() > 10000. {
        return Err("invalid clock ppm".into());
    }
    let frames = snapshots(data, lo, 400)?;
    let board = frames[0].cycles as f64 / 160.;
    let us: Vec<_> = frames
        .iter()
        .map(|x| x.cycles as f64 / 160. - board)
        .collect();
    let (mut out, cells) = sync::scan(&frames, &us, lo, ppm);
    let mut attempts = 0;
    let mut reports = vec![];
    for mut c in cells {
        if let Some(options) = opts {
            if c.ok {
                reports.push(tower::receive(
                    &frames,
                    &us,
                    lo,
                    &mut c,
                    options,
                    &mut attempts,
                ))
            }
        } else {
            reports.push(c.summary)
        }
    }
    out["cells"] = json!(reports);
    if opts.is_some() {
        out["mode"] = json!("tower_sib1");
        out["crc_attempts"] = json!(attempts)
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn check_sync(data: &[u8], br: usize) {
        let frames = snapshots(data, 2140, 400).unwrap();
        let us: Vec<_> = frames
            .iter()
            .map(|x| (x.cycles - frames[0].cycles) as f64 / 160.)
            .collect();
        let (report, cells) = sync::scan(&frames, &us, 2140, 2.5);
        assert_eq!(cells.len(), 1, "{report}");
        let c = &cells[0];
        println!("{}", c.summary);
        assert_eq!(
            (c.fc, c.id, c.rb(), c.ports, c.ok, c.m.br),
            (2142., 150, 50, 1, true, br)
        );
    }
    #[test]
    fn terrestrial_sync() {
        check_sync(include_bytes!("../../samples/lte_2140.bin"), 0)
    }
}
fn wide(x: C) -> D {
    D::new(x.re as f64, x.im as f64)
}
fn narrow(x: D) -> C {
    C::new(x.re as f32, x.im as f32)
}

#[cfg(test)]
mod broadcast_tests {
    use super::*;
    fn validate(data: &[u8], extended: bool) {
        let report = tower(data, 2140, 2.5).unwrap();
        println!("{report}");
        assert_eq!(report["cells"].as_array().unwrap().len(), 1);
        let c = &report["cells"][0];
        assert_eq!(c["raw_hex"], "40400403000101092078203010828000000000000000");
        assert_eq!(c["tbs"], 176);
        assert_eq!(c["plmns"], json!(["001-01"]));
        assert_eq!(c["tac"], 1);
        assert_eq!(c["enb_id"], 4242);
        assert_eq!(c["cell_id_hex"], "0x0109207");
        let controls = [
            TowerOptions {
                rnti: 0xfffe,
                ..Default::default()
            },
            TowerOptions {
                shuffle: Some(3),
                ..Default::default()
            },
            TowerOptions {
                id_offset: 1,
                ..Default::default()
            },
            TowerOptions {
                odd: true,
                ..Default::default()
            },
        ];
        for opt in controls.into_iter().take(if extended { 4 } else { 2 }) {
            let r = tower_with(data, 2140, 2.5, opt).unwrap();
            println!("{opt:?} {r}");
            assert_eq!(r["cells"].as_array().unwrap().len(), 1);
            assert!(r["cells"][0]["raw_hex"].is_null());
        }
    }
    #[test]
    fn tower_broadcast() {
        validate(include_bytes!("../../samples/lte_2140.bin"), false)
    }
    #[test]
    fn lte_m() {
        let d = include_bytes!("../../samples/lte_m.bin");
        super::tests::check_sync(d, 27);
        validate(d, true)
    }
}
