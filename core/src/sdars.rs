//! QPSK carrier measurements only. Port of decoders/siriusxm/sdars.py.
// Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
use num_complex::Complex64 as C;
use rustfft::FftPlanner;
use serde_json::{Value, json};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, LN_2, TAU};
const PLAN: [(f64, f64, f64, &str); 6] = [
    (2322.293, 3758400., 0.10, "Sirius TDM 1"),
    (2330.207, 3758400., 0.10, "Sirius TDM 2"),
    (2333.465, 1640000., 0.15, "XM 1A"),
    (2335.305, 1640000., 0.15, "XM 2A"),
    (2342.205, 1640000., 0.15, "XM 2B"),
    (2344.045, 1640000., 0.15, "XM 1B"),
];
fn rot(t: f64) -> C {
    C::from_polar(1., -TAU * t)
}
fn freq(i: usize, n: usize) -> f64 {
    if i < n.div_ceil(2) {
        i as f64
    } else {
        i as f64 - n as f64
    }
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    (v[v.len() / 2] + v[(v.len() - 1) / 2]) / 2.
}
fn energy(v: &[C]) -> Vec<f64> {
    let m = v.iter().map(C::norm_sqr).sum::<f64>() / v.len() as f64;
    v.iter().map(|x| x.norm_sqr() - m).collect()
}
fn line(y: &[f64], f: f64) -> C {
    let r = rot(f);
    let mut p = C::new(1., 0.);
    y.iter()
        .map(|v| {
            let z = p * v;
            p *= r;
            z
        })
        .sum()
}
fn mer(s: &[Vec<C>], off: f64, rate: f64) -> Option<f64> {
    let (mut a, mut e) = (0., 0.);
    for row in s {
        let n = row.len() as f64;
        let j = |i: usize| (i as f64 - n / 2.) / rate;
        let rms = (row.iter().map(C::norm_sqr).sum::<f64>() / n).sqrt();
        if rms == 0. {
            continue;
        }
        let v: Vec<_> = row
            .iter()
            .enumerate()
            .map(|(i, x)| x * rot(off * j(i)) / rms)
            .collect();
        let mut best = (0., C::default());
        for d in -12..=12 {
            let hz = d as f64 * 25.;
            let x: C = v
                .iter()
                .enumerate()
                .map(|(i, x)| x.powu(4) * rot(4. * hz * j(i)))
                .sum();
            if x.norm_sqr() > best.1.norm_sqr() {
                best = (hz, x)
            }
        }
        let gain = v
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let q = x * rot(best.0 * j(i)) * C::from_polar(1., -best.1.arg() / 4. - FRAC_PI_4);
                (q.re.abs() + q.im.abs()) * FRAC_1_SQRT_2
            })
            .sum::<f64>()
            / n;
        a += gain * gain;
        e += 1. - gain * gain;
    }
    (e > 0. && a > 0.).then(|| (1000. * (a / e).log10()).round() / 100.)
}
fn measure(rows: &[Vec<C>], fs: f64, off: f64, r: f64, b: f64) -> Value {
    const N: usize = 32768;
    let n = rows[0].len();
    let nf = n as f64;
    let sh = (off * nf / fs).round_ties_even() as i64;
    let m = (2. * r * nf / fs).ceil() as usize * 2;
    let fz = fs * m as f64 / nf;
    let k = (((m - 1) as f64 * r / fz) as usize).saturating_sub(4);
    let mut fft = FftPlanner::new();
    let (a, h) = (fft.plan_fft_inverse(n), fft.plan_fft_inverse(m));
    let mut power = [0.; 49];
    let mut symbols = vec![];
    for row in rows {
        let mut y: Vec<_> = row
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                if (freq(i, n) * fs / nf - off).abs() <= r * (1. + b) * 0.55 {
                    x
                } else {
                    C::default()
                }
            })
            .collect();
        a.process(&mut y);
        let y = energy(&y);
        for (i, p) in power.iter_mut().enumerate() {
            if i == 24 || i.abs_diff(24) >= 4 {
                *p += line(&y, r / fs + (i as f64 - 24.) / (nf - 1.)).norm_sqr()
            }
        }
        let mut z: Vec<_> = (0..m)
            .map(|i| {
                let j = freq(i, m);
                let alpha = ((j * fs / nf / r).abs() - (1. - b) / 2.) / b;
                row[((j as i64 + sh).rem_euclid(n as i64)) as usize]
                    * (FRAC_PI_2 * alpha.clamp(0., 1.)).cos()
            })
            .collect();
        h.process(&mut z);
        for (i, x) in z.iter_mut().enumerate() {
            *x *= rot((off - sh as f64 * fs / nf) * i as f64 / fz)
        }
        let phi = (-line(&energy(&z), r / fz).arg() / TAU).rem_euclid(1.);
        symbols.push(
            (0..k)
                .map(|i| {
                    let t = (i as f64 + 2. + phi) * fz / r;
                    let u = t as usize;
                    z[u] + (z[u + 1] - z[u]) * t.fract()
                })
                .collect::<Vec<_>>(),
        );
    }
    let scale = (rows.len() as f64).sqrt();
    let side = median([&power[..21], &power[28..]].concat()) / LN_2;
    let zs = if side > 0. {
        (power[24] / side - 1.) * scale
    } else {
        0.
    };
    let mut p = vec![0.; N];
    let fft = fft.plan_fft_forward(N);
    if k > 0 {
        let med = median(symbols.iter().flatten().map(|z| z.norm()).collect());
        if med > 0. {
            for row in &symbols {
                let mut q = vec![C::default(); N];
                for (z, &x) in q.iter_mut().zip(row) {
                    *z = (x / med.max(x.norm() / 1.5)).powu(4)
                }
                fft.process(&mut q);
                for (u, x) in p.iter_mut().zip(q) {
                    *u += x.norm_sqr()
                }
            }
        }
    }
    let i = (0..N).max_by(|&i, &j| p[i].total_cmp(&p[j])).unwrap();
    let peak = p[i];
    let mid = median(p);
    let z4 = if mid > 0. {
        (peak / mid * LN_2 - 1.) * scale
    } else {
        0.
    };
    let hz = freq(i, N) * r / (4. * N as f64);
    json!({"z_symbol":(zs*10.).round()/10.,"z_fourth":(z4*10.).round()/10.,"mer_db":if z4>10.{mer(&symbols,hz,r)}else{None},"offset_hz":(z4>10.).then(||hz.round() as i64),"found":zs>20.&&z4>10.})
}
pub fn decode(data: &[u8], ppm: f64, control: bool) -> Result<Value, String> {
    let frames = crate::capture::frames(data)?;
    let head = &frames[0];
    let lo = head.mhz;
    let n = head.iq.len();
    let fs = match head.rate {
        0 => 80e6,
        1 => 40e6,
        6 => 16e6,
        _ => return Err("rate".into()),
    };
    if !ppm.is_finite()
        || ppm.abs() > 1000.
        || n < 32
        || frames.iter().any(|x| {
            x.shift > 15 || x.iq.len() != n || x.mhz != lo || x.rate != head.rate || x.format != 4
        })
    {
        return Err("inconsistent SDARS capture".into());
    }
    let fft = FftPlanner::new().plan_fft_forward(n);
    let mut p = vec![0.; n];
    let mut rows = vec![];
    for f in &frames {
        let mut v: Vec<_> = f
            .signal(n)
            .into_iter()
            .map(|x| C::new(x.re as f64, x.im as f64) * (1 << f.shift) as f64)
            .collect();
        fft.process(&mut v);
        for (i, x) in v.iter().enumerate() {
            p[i] += x.norm_sqr()
        }
        rows.push(v)
    }
    let mut seed = 1u64;
    for i in (0..n).step_by(30) {
        let thresh = 5.
            * median(
                (-150..=150)
                    .map(|j| p[(i as i64 + j).rem_euclid(n as i64) as usize])
                    .collect(),
            );
        for row in &mut rows {
            for j in i..n.min(i + 30) {
                if p[j] > thresh {
                    row[j] = C::default()
                } else if control {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    row[j] = row[j].norm() * rot(seed as f64 / u64::MAX as f64)
                }
            }
        }
    }
    let mut carriers = vec![];
    let adj = 1. - ppm * 1e-6;
    for (fc, r, b, name) in PLAN {
        if (fc - lo as f64).abs() * 1e6 + r * (1. + b) / 2. < fs * 0.4625 {
            let mut c = measure(&rows, fs, (fc * adj - lo as f64) * 1e6, r * adj, b);
            c["mhz"] = json!(fc);
            c["rate"] = json!(r);
            c["name"] = json!(name);
            carriers.push(c)
        }
    }
    Ok(
        json!({"mode":"sdars","lo_mhz":lo,"snapshots":rows.len(),"control":control,"carriers":carriers}),
    )
}
