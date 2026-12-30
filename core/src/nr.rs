//! NR raster search and PSS/SSS correlation, following decoders/nr_sync.c.
use crate::capture::snapshots;
use num_complex::Complex32 as C;
use rustfft::FftPlanner;
use serde_json::{Value, json};
use std::f64::consts::TAU;
const NF: usize = 16000;
fn cis(cycles: f64) -> C {
    let (s, c) = (TAU * cycles).sin_cos();
    C::new(c as f32, s as f32)
}
fn wrap(x: f64) -> f64 {
    x - 20000. * (x / 20000. + 0.5).floor()
}
fn round(x: f64, d: f64) -> f64 {
    (x * d).round_ties_even() / d
}
fn seq(seed: &[i8], lag: usize) -> [f32; 127] {
    let mut a = [0i8; 127];
    a[..seed.len()].copy_from_slice(seed);
    for i in 0..120 {
        a[i + 7] = a[i + lag] ^ a[i]
    }
    a.map(|v| (1 - 2 * v) as f32)
}
#[derive(Clone, Copy)]
struct Hit {
    q: f32,
    u: usize,
    ph: f64,
}
struct Grid {
    m: usize,
    k: usize,
    scs: f64,
    sym: f64,
    ps: [[f32; 127]; 3],
    a: [f32; 127],
    b: [f32; 127],
}
impl Grid {
    fn carriers(&self, z: &[C], t: f64, res: f64) -> Vec<C> {
        let start = (t * self.m as f64 / 1000.).round_ties_even() as usize;
        (0..127)
            .map(|n| {
                let step = cis(-((n as f64 - 64.) * self.scs + res) / self.m as f64);
                let mut r = C::new(1., 0.);
                let mut sum = C::default();
                for x in &z[start..start + self.k] {
                    sum += x * r;
                    r *= step
                }
                sum
            })
            .collect()
    }
    fn sss(
        &self,
        signals: &[Vec<C>],
        times: &[f64],
        h: Hit,
        fc: f64,
        res: f64,
    ) -> (Option<usize>, f64, f64, usize) {
        let mut scores = [0f64; 336];
        let mut var = 0.;
        let mut looks = 0;
        let step = 1000. / self.m as f64;
        for (z, &time) in signals.iter().zip(times) {
            let d = wrap(h.ph - time);
            if d < 1. || d + 2. * self.sym + self.k as f64 * step > 998. {
                continue;
            }
            let t = (d / step).round_ties_even() * step + 2. * self.sym;
            let skew = (t / step).round_ties_even() * step - t;
            let mut p = self.carriers(z, d, res);
            let mut s = self.carriers(z, t, res);
            let phase = |n: usize, j: f64| cis((n as f64 - 64.) * self.scs * 0.001 * j);
            let tau = (-20..=20)
                .map(|q| q as f64 * 0.1)
                .max_by(|a, b| {
                    let energy = |j| {
                        (0..=115)
                            .step_by(3)
                            .map(|i| {
                                (i..i + 12)
                                    .map(|n| p[n] * self.ps[h.u][n] * phase(n, j))
                                    .sum::<C>()
                                    .norm_sqr() as f64
                            })
                            .sum::<f64>()
                    };
                    energy(*a).total_cmp(&energy(*b))
                })
                .unwrap();
            let turn = cis((2. * self.sym * fc).fract() - res * 0.001 * (2. * self.sym + skew));
            let (mut ep, mut ew) = (0., 0.);
            for n in 0..127 {
                p[n] *= phase(n, tau);
                s[n] *= phase(n, tau - skew) * turn;
                ep += p[n].norm_sqr() as f64;
                ew += s[n].norm_sqr() as f64;
            }
            let g = 127. / (ep * ew + 1e-30).sqrt();
            for (n, x) in s.iter().enumerate() {
                let chan = (n.saturating_sub(4)..=(n + 4).min(126))
                    .map(|j| p[j] * self.ps[h.u][j])
                    .sum::<C>();
                let w = ((chan.conj() * x).re as f64 * g) as f32;
                var += (w * w) as f64;
                for (q, score) in scores.iter_mut().enumerate() {
                    *score += (w
                        * self.a[(n + 15 * (q / 112) + 5 * h.u) % 127]
                        * self.b[(n + q % 112) % 127]) as f64
                }
            }
            looks += 1;
        }
        let (mut best, mut next, mut id) = (-99., -99., 0);
        for (q, score) in scores.into_iter().enumerate() {
            let x = if var > 0. { score / var.sqrt() } else { 0. };
            if x > best {
                next = best;
                best = x;
                id = 3 * q + h.u
            } else if x > next {
                next = x
            }
        }
        (
            (best >= 6. && best >= 1.45 * next).then_some(id),
            best,
            next,
            looks,
        )
    }
    fn look(
        &self,
        fft: &mut FftPlanner<f32>,
        spectra: &[Vec<C>],
        times: &[f64],
        fc: f64,
        fk: f64,
        cells: &mut Vec<Value>,
    ) {
        let c = fk.round_ties_even() as i32;
        let res = fk - c as f64;
        let m = self.m;
        let fwd = fft.plan_fft_forward(m);
        let inv = fft.plan_fft_inverse(m);
        let mut filters = vec![];
        let mut es = 0.;
        for seq in &self.ps {
            let mut t = vec![C::default(); m];
            for (j, v) in t.iter_mut().take(self.k).enumerate() {
                *v = seq
                    .iter()
                    .enumerate()
                    .map(|(n, val)| {
                        cis(((n as f64 - 64.) * self.scs + res) * j as f64 / m as f64) * val
                    })
                    .sum();
            }
            es = t.iter().map(C::norm_sqr).sum::<f32>();
            fwd.process(&mut t);
            filters.push(t)
        }
        let mut hits = vec![];
        let mut signals = vec![];
        for (x, &time) in spectra.iter().zip(times) {
            let mut g = vec![C::default(); m];
            let scs = self.scs as i32;
            for j in -64 * scs - scs / 2..=63 * scs + scs / 2 {
                g[j.rem_euclid(m as i32) as usize] = x[(c + j).rem_euclid(NF as i32) as usize]
            }
            let mut z = g.clone();
            inv.process(&mut z);
            let mut e = vec![0.; m + 1];
            for j in 0..m {
                e[j + 1] = e[j] + z[j].norm_sqr()
            }
            let low = 0.3 * e[m] * self.k as f32 / m as f32;
            for (u, w) in filters.iter().enumerate() {
                let mut y = g
                    .iter()
                    .zip(w)
                    .map(|(a, b)| a * b.conj())
                    .collect::<Vec<_>>();
                inv.process(&mut y);
                let (mut best, mut at) = (0., 0);
                for j in 0..=m - self.k {
                    let q = y[j].norm_sqr() / ((e[j + self.k] - e[j]).max(low) * es);
                    if q > best {
                        best = q;
                        at = j
                    }
                }
                if best > 0.12 && hits.len() < 256 {
                    hits.push(Hit {
                        q: best,
                        u,
                        ph: (time + at as f64 * 1000. / m as f64) % 20000.,
                    })
                }
            }
            signals.push(z);
        }
        hits.sort_by(|a, b| b.q.total_cmp(&a.q));
        let mut used = [false; 256];
        let base = cells.len();
        for (a, mut h) in hits.iter().copied().enumerate() {
            if used[a] {
                continue;
            }
            let (mut n, mut total, mut delta) = (0, 0., 0.);
            for (b, x) in hits.iter().enumerate().skip(a) {
                let d = wrap(x.ph - h.ph);
                if !used[b] && x.u == h.u && d.abs() < 2.5 {
                    used[b] = true;
                    n += 1;
                    delta += x.q as f64 * d;
                    total += x.q as f64
                }
            }
            if n < 2 || total < 0.3 || cells.len() >= 24 {
                continue;
            }
            h.ph = (h.ph + delta / total + 20000.) % 20000.;
            let (pci, best, next, looks) = self.sss(&signals, times, h, fc, res);
            if pci.is_none() && (n < 3 || (n as f64) < 0.4 * looks as f64) {
                continue;
            }
            let q = (h.q as f64).clamp(1e-6, 1. - 1e-6);
            let v = json!({"fc_mhz":round(fc,100.),"scs_khz":self.scs as i32,"n_id2":h.u,"tier":if pci.is_some(){"SSS"}else{"PSS"},"pss_share":round(q,1000.),"pss_looks":n,"snr_db":round(10.*(q/(1.-q)).log10(),10.),"sss_sigma":round(best,10.),"sss_next":round(next,10.),"sss_looks":looks,"beams":1,"phase_us":round(h.ph,10.),"pci":pci});
            let dup = cells[base..].iter_mut().find(|o| {
                o["n_id2"] == h.u && (o["pci"] == v["pci"] || pci.is_none() || o["pci"].is_null())
            });
            if let Some(old) = dup {
                if old["pci"] == v["pci"] {
                    old["beams"] = json!(old["beams"].as_u64().unwrap() + 1)
                } else if old["pci"].is_null() {
                    *old = v
                }
            } else {
                cells.push(v)
            }
        }
    }
}
pub fn decode(data: &[u8], lo: u16, ppm: f64, scs: u16, control: usize) -> Result<Value, String> {
    if !matches!(scs, 15 | 30) || !ppm.is_finite() || ppm.abs() > 500. {
        return Err("invalid SCS or ppm".into());
    }
    let frames = snapshots(data, lo, 600)?;
    let mut fft = FftPlanner::new();
    let transform = fft.plan_fft_forward(NF);
    let mut spectra = vec![];
    let mut times = vec![];
    let mut power = vec![0f64; NF];
    let scale = 1. + ppm * 1e-6;
    for f in &frames {
        let mut x = f.signal(NF);
        transform.process(&mut x);
        for (k, v) in x.iter().enumerate() {
            power[k] += v.norm_sqr() as f64
        }
        times.push((f.cycles - frames[0].cycles) as f64 / 160. / scale);
        spectra.push(x)
    }
    for i in (0..NF).step_by(20) {
        let mut t = (0..121)
            .map(|j| power[(i + NF + j - 60) % NF] as f32)
            .collect::<Vec<_>>();
        let med = *t.select_nth_unstable_by(60, f32::total_cmp).1;
        for k in i..i + 20 {
            let g = if med <= 0. || power[k] > 6. * med as f64 {
                0.
            } else {
                1. / (med / frames.len() as f32).sqrt()
            };
            for x in &mut spectra {
                x[k] *= g
            }
        }
    }
    let x = seq(&[0, 1, 1, 0, 1, 1, 1], 4);
    let m = if scs == 15 { 2560 } else { 5120 };
    let grid = Grid {
        m,
        k: m / scs as usize,
        scs: scs as f64,
        sym: 1000. / scs as f64 * (1. + 144. / 2048.),
        ps: std::array::from_fn(|u| std::array::from_fn(|n| x[(n + 43 * u + control % 127) % 127])),
        a: seq(&[1], 4),
        b: seq(&[1], 1),
    };
    let mut points = 0;
    let mut cells = vec![];
    let l = lo as f64;
    for n in ((l - 8.) / 1.2) as i32..((l + 8.) / 1.2).ceil() as i32 {
        for m in [1, 3, 5] {
            if scs == 30 && m != 3 {
                continue;
            }
            let fc = n as f64 * 1.2 + m as f64 * 0.05;
            if (fc - l).abs() <= 7. - 0.064 * scs as f64 {
                grid.look(
                    &mut fft,
                    &spectra,
                    &times,
                    fc,
                    (fc / scale - l) * 1000.,
                    &mut cells,
                );
                points += 1;
            }
        }
    }
    Ok(
        json!({"mode":"nr","lo_mhz":lo,"scs_khz":scs,"snapshots":frames.len(),"span_s":round(times.last().unwrap()*1e-6,100.),"raster_points":points,"cells":cells}),
    )
}
