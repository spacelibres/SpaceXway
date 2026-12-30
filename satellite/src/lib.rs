//! LTE FDD satellite broadcast receiver for 16 MS/s FSB1 captures.
//! Port of decoders/c6_live_det.c, Copyright (C) 2026 Keven Crick.
// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]

mod front;
pub mod lte;
mod mib;
mod sib;

use num_complex::{Complex32 as C, Complex64 as D};
use rustfft::Fft;
use serde_json::{Value, json};
use std::{
    f64::consts::{PI, TAU},
    sync::Arc,
};

const FB: f64 = 7.68e6;
const LB: usize = 7862;

fn pct(v: &mut [f32], q: f64) -> f32 {
    let k = (q * (v.len() - 1) as f64 + 0.5) as usize;
    *v.select_nth_unstable_by(k, f32::total_cmp).1
}
fn argmax<T: PartialOrd>(v: &[T]) -> usize {
    (1..v.len()).fold(0, |b, i| if v[i] > v[b] { i } else { b })
}
fn wide(z: C) -> D {
    D::new(z.re as f64, z.im as f64)
}
fn narrow(z: D) -> C {
    C::new(z.re as f32, z.im as f32)
}
fn phase(w: f64) -> C {
    narrow(D::cis(w))
}
fn round(v: f64, scale: f64) -> f64 {
    (v * scale).round_ties_even() / scale
}
fn wrap(v: f64) -> f64 {
    (v + 2500.).rem_euclid(5000.) - 2500.
}
fn kc(i: usize) -> f64 {
    i as f64 - if i < 150 { 150. } else { 149. }
}
fn off(l: usize) -> f64 {
    (160 + 2192 * l) as f64 / 30.72e6
}

#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub rnti: u16,
    pub id_offset: usize,
    pub odd: bool,
    pub sib_min: f64,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            rnti: 0xffff,
            id_offset: 0,
            odd: false,
            sib_min: 15.,
        }
    }
}

struct Snap {
    t: f64,
    x: f64,
    base: Vec<[i16; 2]>,
    power: [Vec<u16>; 3],
}
struct Dwell {
    mhz: f64,
    res: f64,
    h0: f64,
    snaps: Vec<Snap>,
    summary: Value,
    roots: [[C; 62]; 3],
    ss: [Vec<[f32; 62]>; 3],
    fft: Arc<dyn Fft<f32>>,
}
struct Candidate {
    z: f32,
    root: usize,
    f: f64,
    ph: f64,
}

#[derive(Clone, Copy, Default)]
struct Track {
    f: f64,
    a: f64,
    tau: f64,
    tm: f64,
}
impl Track {
    fn delay(self, d: f64, mhz: f64) -> f64 {
        self.tau - (self.f * d + 0.5 * self.a * d * d) / mhz
    }
    fn at(self, t: f64, mhz: f64) -> Self {
        let d = t - self.tm;
        Self {
            f: self.f + self.a * d,
            tau: self.delay(d, mhz),
            tm: t,
            ..self
        }
    }
}
struct Symbol {
    i: usize,
    ns: usize,
    l: usize,
    dx: f32,
    u: f32,
    g: [C; 300],
}
impl Symbol {
    fn pss(&self, root: &[C; 62]) -> C {
        self.g[119..181]
            .iter()
            .zip(root)
            .map(|(&v, r)| v * r.conj())
            .sum()
    }
    fn sss(&self, table: &[[f32; 62]], h: C, q: &mut [f64; 336]) {
        let w: [f32; 62] = std::array::from_fn(|i| (h.conj() * self.g[119 + i]).re);
        for (i, v) in q.iter_mut().enumerate() {
            let row = &table[if self.ns == 10 { (i + 168) % 336 } else { i }];
            *v += row.iter().zip(&w).map(|(a, b)| a * b).sum::<f32>() as f64;
        }
    }
    fn frame(&self, d: &Dwell, t: Track) -> i64 {
        let s = &d.snaps[self.i];
        let delay = t.delay(s.x - t.tm, d.mhz) * 1e-6;
        ((s.t + self.u as f64 - self.ns as f64 * 5e-4 - off(self.l % 10) - delay) / 0.01)
            .round_ties_even() as i64
    }
}

impl Dwell {
    fn select(&self, lo: f64, hi: f64) -> Vec<usize> {
        self.snaps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (!s.base.is_empty() && s.x >= lo && s.x < hi).then_some(i))
            .collect()
    }

    fn demod(&self, s: &Snap, j: usize, u: f64, f: f64) -> [C; 300] {
        let w = -TAU * (self.res + f) / FB;
        let (mut r, step) = (phase(w * j as f64), phase(w));
        let mut b = [C::ZERO; 512];
        for (v, &[i, q]) in b.iter_mut().zip(&s.base[j..]) {
            *v = C::new(i as f32, q as f32) * r;
            r *= step;
        }
        self.fft.process(&mut b);
        let e = -TAU * 15e3 * (j as f64 / FB - u);
        let scale = 1. / (256. * 512f32.sqrt());
        std::array::from_fn(|i| {
            let k = kc(i);
            b[(k as i32 + 512) as usize % 512] * phase(e * k) * scale
        })
    }

    // Flags select CRS, PSS+SSS, PBCH and data subframes, respectively.
    fn track(&self, sel: &[usize], t: Track, want: u8) -> Vec<Symbol> {
        let mut symbols = Vec::with_capacity(sel.len() * 4);
        for &i in sel {
            let s = &self.snaps[i];
            let dx = s.x - t.tm;
            let mut start = (t.delay(dx, self.mhz) * 1e-6 - s.t) % 0.01;
            if start > 0. {
                start -= 0.01;
            }
            if start <= -0.01 {
                start += 0.01;
            }
            for q in 0..60 {
                let ns = q % 20;
                let b = start + q as f64 * 5e-4;
                if !(-6e-4..=1.1e-3).contains(&b) {
                    continue;
                }
                for l in 0..11 {
                    let selected = if l < 7 {
                        (want & 1 != 0 && matches!(l, 0 | 4))
                            || (want & 2 != 0 && ns % 10 == 0 && l >= 5)
                            || (want & 8 != 0 && matches!(ns / 2, 1 | 5 | 6))
                    } else {
                        want & 4 != 0 && ns == 1
                    };
                    if !selected {
                        continue;
                    }
                    let u = b + off(l % 7);
                    let j = (u * FB - 1e-6).ceil() as usize;
                    if u < 0. || j + 512 > LB {
                        continue;
                    }
                    symbols.push(Symbol {
                        i,
                        ns,
                        l: if l < 7 { l } else { l + 3 },
                        dx: dx as f32,
                        u: u as f32,
                        g: self.demod(s, j, u, t.f + t.a * dx),
                    });
                }
            }
        }
        symbols
    }

    fn identify(&self, sel: &[usize], c: &Candidate, tc: f64) -> (f64, usize, Track) {
        let mut best = -1.;
        let mut t = Track {
            f: c.f,
            a: 0.,
            tau: 0.,
            tm: tc,
        };
        let root = &self.roots[c.root];
        for k in -4..=4 {
            let tau = c.ph + 0.125 * k as f64 - off(6) * 1e6;
            let y = self.track(sel, Track { tau, ..t }, 2);
            let energy = y
                .iter()
                .filter(|s| s.l == 6)
                .map(|s| s.pss(root).norm_sqr() as f64)
                .sum();
            if energy > best {
                best = energy;
                t.tau = tau;
            }
        }
        let y = self.track(sel, t, 2);
        let mut q = [0.; 336];
        let mut v = 0.;
        for pair in y.windows(2) {
            if pair[0].l != 5 || pair[1].l != 6 || pair[0].i != pair[1].i {
                continue;
            }
            let h = pair[1].pss(root) / 62.;
            pair[0].sss(&self.ss[c.root], h, &mut q);
            v += (h.norm_sqr() * 31.) as f64;
        }
        let b = argmax(&q);
        t.tau = (t.tau + (b / 168) as f64 * 5e3 + 1e4) % 1e4;
        (
            if v > 0. { q[b] / v.sqrt() } else { 0. },
            3 * (b % 168) + c.root,
            t,
        )
    }
}

struct Pilot<'a> {
    y: &'a Symbol,
    start: usize,
    values: [C; 50],
}
struct Pilots<'a> {
    rows: Vec<Pilot<'a>>,
    mhz: f64,
}
impl<'a> Pilots<'a> {
    fn new(y: &'a [Symbol], id: usize, mhz: f64) -> Self {
        let cr: Vec<[C; 50]> = (0..40)
            .map(|i| {
                let seed = 1024 * (7 * (i / 2 + 1) + 4 * (i % 2) + 1) * (2 * id + 1) + 2 * id + 1;
                let bits = lte::gold(seed as u32, 270);
                let sign = |k: usize| 1. - 2. * bits[170 + k] as f32;
                std::array::from_fn(|m| {
                    C::new(sign(m * 2), -sign(m * 2 + 1)) * std::f32::consts::FRAC_1_SQRT_2
                })
            })
            .collect();
        let rows = y
            .iter()
            .filter(|s| matches!(s.l, 0 | 4))
            .map(|s| {
                let q = (s.l == 4) as usize;
                let start = (id + 3 * q) % 6;
                let values = std::array::from_fn(|m| s.g[m * 6 + start] * cr[2 * s.ns + q][m]);
                Pilot {
                    y: s,
                    start,
                    values,
                }
            })
            .collect();
        Self { rows, mhz }
    }
    fn groups(&self) -> impl Iterator<Item = &[Pilot<'a>]> {
        self.rows.chunk_by(|a, b| a.y.i == b.y.i)
    }
    fn amplitudes(&self, [df, da, dt]: [f64; 3]) -> impl Iterator<Item = (usize, C)> {
        self.groups().map(move |rows| {
            let dx = rows[0].y.dx as f64;
            let d = dt - (df * dx + 0.5 * da * dx * dx) / self.mhz;
            let st = (TAU * 15e3 * 1e-6 * d) as f32;
            let step = C::cis(st * 6.);
            let mut total = C::ZERO;
            for r in rows {
                let mut amp = C::ZERO;
                for (j, chunk) in r.values.as_chunks::<25>().0.iter().enumerate() {
                    let mut w = C::cis(st * kc(r.start + j * 150) as f32);
                    for &v in chunk {
                        amp += v * w;
                        w *= step;
                    }
                }
                let phase = ((df + da * dx) * (r.y.u as f64 + 33.3e-6)) as f32;
                total += amp * C::cis(-std::f32::consts::TAU * phase);
            }
            (rows[0].y.i, total / ((50 * rows.len()) as f32).sqrt())
        })
    }
    fn power(&self, g: [f64; 3]) -> (f64, f64) {
        self.amplitudes(g)
            .fold((0., 0.), |(p, n), (_, v)| (p + v.norm_sqr() as f64, n + 1.))
    }
    fn z(&self, g: [f64; 3], noise: f64) -> f64 {
        let (p, n) = self.power(g);
        if n > 0. && noise > 0. {
            (p / noise - n) / n.sqrt()
        } else {
            -9.
        }
    }
}

// Reproducible stream of negative-control PCI choices, scoped to a single dwell.
struct Other(u32);
impl Other {
    fn next(&mut self, id: usize) -> usize {
        loop {
            self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = ((self.0 >> 8) % 504) as usize;
            if v != id {
                return v;
            }
        }
    }
}

struct Fit {
    t: Track,
    z: f64,
    other: f64,
    noise: f64,
}
struct Piece {
    t: Track,
    z: f64,
    sel: Vec<usize>,
}
impl Dwell {
    fn fit(&self, sel: &[usize], id: usize, t: Track, rng: &mut Other) -> Option<Fit> {
        let y = self.track(sel, t, 1);
        if y.len() < 40 {
            return None;
        }
        let mut controls = [0.; 8];
        for v in &mut controls {
            let (p, n) = Pilots::new(&y, rng.next(id), self.mhz).power([0.; 3]);
            *v = (p / n) as f32;
        }
        let noise = pct(&mut controls, 0.5) as f64;
        let pilots = Pilots::new(&y, id, self.mhz);
        let mut z = -9.;
        let mut g = [0.; 3];
        for i in -3..=3 {
            for k in -8..=8 {
                let h = [80. * i as f64, 0., 0.08 * k as f64];
                let b = pilots.z(h, noise);
                if b > z {
                    g = h;
                    z = b;
                }
            }
        }
        if z < 6. {
            return None;
        }
        let start = g;
        for i in -3..=3 {
            for k in -4..=4 {
                let h = [start[0], 20. * i as f64, start[2] + 0.08 * k as f64];
                let b = pilots.z(h, noise);
                if b > z {
                    g = h;
                    z = b;
                }
            }
        }
        for step in [[40., 20., 0.08], [20., 10., 0.04], [10., 5., 0.02]] {
            for _ in 0..8 {
                let mut next = g;
                for j in 0..3 {
                    for sign in [1., -1.] {
                        let mut h = g;
                        h[j] += sign * step[j];
                        let b = pilots.z(h, noise);
                        if b > z {
                            next = h;
                            z = b;
                        }
                    }
                }
                if next == g {
                    break;
                }
                g = next;
            }
        }
        let other = (0..4)
            .map(|_| Pilots::new(&y, rng.next(id), self.mhz).z(g, noise))
            .fold(-9., f64::max);
        if z < 8. || z < 2. * other {
            return None;
        }
        Some(Fit {
            t: Track {
                f: t.f + g[0],
                a: g[1],
                tau: t.tau + g[2],
                ..t
            },
            z,
            other,
            noise,
        })
    }

    fn follow(&self, fit: &Fit, id: usize) -> Vec<Piece> {
        let count = (((self.snaps.last().unwrap().x + 1.) / 2.) as usize).min(64);
        let mut pieces: Vec<_> = (0..count)
            .map(|i| {
                let tm = 2. * i as f64 + 1.;
                Piece {
                    sel: self.select(tm - 1., tm + 1.),
                    z: 0.,
                    t: Track { tm, ..fit.t },
                }
            })
            .collect();
        let center = (fit.t.tm / 2.) as i32;
        for dir in [1, -1] {
            let mut t = fit.t;
            let mut k = if dir > 0 { center } else { center - 1 };
            while let Some(p) = pieces.get_mut(k as usize) {
                k += dir;
                let tm = p.t.tm;
                if (tm - t.tm).abs() > 9. {
                    break;
                }
                if p.sel.len() < 15 {
                    continue;
                }
                let predicted = t.at(tm, self.mhz);
                let y = self.track(&p.sel, predicted, 1);
                let pilots = Pilots::new(&y, id, self.mhz);
                p.z = -9.;
                for i in -2..=2 {
                    for j in -6..=6 {
                        let (df, dt) = (60. * i as f64, 0.08 * j as f64);
                        let z = pilots.z([df, 0., dt], fit.noise);
                        if z > p.z {
                            p.z = z;
                            p.t = Track {
                                f: predicted.f + df,
                                tau: predicted.tau + dt,
                                ..predicted
                            };
                        }
                    }
                }
                if p.z > 5. {
                    t = Track {
                        f: (p.t.f + predicted.f) * 0.5,
                        ..p.t
                    };
                }
            }
        }
        pieces
    }

    fn interval(&self, amps: &[f64]) -> (Option<f64>, Option<f64>) {
        let mut cs = vec![0.];
        let mut indices = Vec::new();
        for (i, &v) in amps.iter().enumerate() {
            if v > -1. {
                indices.push(i);
                cs.push(cs.last().unwrap() + v);
            }
        }
        let m = indices.len();
        let (mut best, mut start, mut end) = (-9., 0, m);
        for i in (0..m).step_by(2) {
            for j in (i + 12..=m).step_by(2) {
                let q = (cs[j] - cs[i]) / ((j - i) as f64).sqrt();
                if q > best {
                    best = q;
                    start = i;
                    end = j;
                }
            }
        }
        if m - end < 2 {
            end = m;
        }
        if end > start {
            let level = (cs[end] - cs[start]) / (end - start) as f64;
            let score = |k: usize| cs[k] - 0.5 * level * k as f64;
            start = (start.saturating_sub(20)..=(start + 20).min(end - 1))
                .min_by(|&i, &j| score(i).total_cmp(&score(j)))
                .unwrap();
            end = (end.saturating_sub(20).max(start + 1)..=(end + 20).min(m))
                .min_by(|&i, &j| score(j).total_cmp(&score(i)))
                .unwrap();
        }
        let utc = |k: usize| round(self.h0 + self.snaps[indices[k]].x, 1e3);
        (
            (start > 8 && start < m).then(|| utc(start)),
            (end > 0 && end + 8 < m).then(|| utc(end - 1)),
        )
    }

    fn confirm(
        &self,
        id: usize,
        fit: &Fit,
        rng: &mut Other,
        mib: &mib::Mib,
        ctl: Controls,
    ) -> Option<Value> {
        let pieces = self.follow(fit, id);
        let mut last = fit.t;
        let mut best = 0.;
        for p in &pieces {
            if p.z > best {
                best = p.z;
                last = p.t;
            }
        }
        if best <= 5. {
            return None;
        }
        let mut b = mib::Broadcast::new();
        let mut amps = vec![-1.; self.snaps.len()];
        for p in &pieces {
            let good = p.z > 5.;
            let t = if good {
                last = p.t;
                p.t
            } else {
                last.at(p.t.tm, self.mhz)
            };
            let y = self.track(&p.sel, t, if good { 7 } else { 1 });
            let pilots = Pilots::new(&y, id, self.mhz);
            for (i, v) in pilots.amplitudes([0.; 3]) {
                amps[i] = v.norm_sqr() as f64 / fit.noise - 1.;
            }
            if good {
                b.add(self, &y, &pilots, id, t, fit.noise);
            }
        }
        if b.pb.is_empty() || b.norm <= 0. || b.pss_norm <= 0. {
            return None;
        }
        let rank = 1 + b.sss.iter().filter(|&&v| v > b.sss[id / 3]).count();
        let (sigma, runner, header, sfn) = mib.decode(id, &b);
        let wrong = (0..3)
            .map(|_| mib.decode(rng.next(id), &b).0)
            .fold(-9., f64::max);
        if sigma < 8. || sigma <= 1.4 * runner.max(wrong) || rank != 1 {
            return None;
        }
        let (on, off) = self.interval(&amps);
        let n0 = b.first();
        let sib = if sigma >= ctl.sib_min {
            sib::receive(self, &pieces, id, n0, sfn, ctl)
        } else {
            Default::default()
        };
        Some(json!({
            "pci":id,"crs_z":round(fit.z,10.),"crs_other_ids":round(fit.other,10.),
            "pss_sigma":round(b.pss/b.pss_norm.sqrt(),10.),"sss_sigma":round(b.sss[id/3]/b.norm.sqrt(),10.),
            "sss_rank":rank,"mib_sigma":round(sigma,10.),"mib_runner":round(runner,10.),"mib_wrong_id":round(wrong,10.),
            "rb":([6,15,25,50,75,100][header/24]),"ports":([1,2,4][header%3]),"frame_number":sfn,
            "doppler_hz":fit.t.f.round_ties_even() as i64,"drift_hz_s":fit.t.a.round_ties_even() as i64,
            "delay_us":round(fit.t.tau,100.),"utc_of_frame":round(self.h0+n0 as f64*0.01-self.snaps[0].t,1e3),
            "utc_of_doppler":round(self.h0+fit.t.tm,1e3),"on":on,"off":off,"pbch":b.pb.len(),
            "sib1_hex":sib.s1,"sib1_rb_start":sib.start,"sib1_tbs":sib.tbs,"dci_1a_confirmed":sib.dci,
            "sib2_hex":sib.s2,"sib3_hex":sib.s3
        }))
    }
}

/// Decode public satellite broadcasts. Frequency and oscillator correction are MHz and ppm.
pub fn decode(data: &[u8], ppm: f64, mhz: f64) -> Result<Value, String> {
    decode_with(data, ppm, mhz, Controls::default())
}
pub fn decode_with(data: &[u8], ppm: f64, mhz: f64, ctl: Controls) -> Result<Value, String> {
    if !(mhz > 1700. && mhz < 3000.) {
        return Err("MHz: 1700 to 3000".into());
    }
    if !ppm.is_finite() || ppm <= -1e6 || !ctl.sib_min.is_finite() {
        return Err("invalid correction or SIB threshold".into());
    }
    let mut dwell = Dwell::load(data, ppm, mhz)?;
    let mib = mib::Mib::new();
    let mut rng = Other(1);
    let mut done: Vec<(usize, Track)> = Vec::new();
    let mut cells = Vec::new();
    let span = dwell.snaps.last().unwrap().x;
    let nw = if span < 11. {
        1
    } else {
        (span / 8.1).round_ties_even() as usize
    };
    let width = span / nw as f64 + 1e-6;
    // Skip empty windows for captures containing large gaps.
    let mut windows: Vec<_> = dwell
        .snaps
        .iter()
        .filter(|s| s.x >= 0.)
        .map(|s| (s.x / width) as usize)
        .filter(|&i| i < nw)
        .collect();
    windows.sort_unstable();
    windows.dedup();
    for w in windows {
        let tc = (w as f64 + 0.5) * width;
        let sel = dwell.select(w as f64 * width, (w + 1) as f64 * width);
        if sel.len() < 40 {
            continue;
        }
        for c in dwell.candidates(&sel, tc) {
            let (sg, id, t) = dwell.identify(&sel, &c, tc);
            if sg < 4.5
                || done
                    .iter()
                    .any(|&(v, h)| v == id || (h.tm == tc && wrap(h.tau - t.tau).abs() < 3.))
            {
                continue;
            }
            if let Some(fit) = dwell.fit(&sel, id, t, &mut rng)
                && let Some(cell) = dwell.confirm(id, &fit, &mut rng, &mib, ctl)
            {
                if done.len() < 64 {
                    done.push((id, fit.t));
                }
                cells.push(cell);
            }
        }
    }
    dwell.summary["cells"] = Value::Array(cells);
    Ok(dwell.summary)
}
