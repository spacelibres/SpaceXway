//! Receiver front end and pilot interpolation (TS 38.211).
use super::*;
use obs_core::capture::Frame;
use rustfft::FftPlanner;

const N: usize = 16000;
pub struct Radio {
    pub scs: usize,
    pub fc: f64,
    pub offset: f64,
    pub fs: f64,
    pub fft: FftPlanner<f64>,
}
pub fn median(x: &mut [f64]) -> f64 {
    x.sort_unstable_by(f64::total_cmp);
    (x[x.len() / 2] + x[(x.len() - 1) / 2]) * 0.5
}
impl Radio {
    pub fn spectra(&mut self, frames: &[Frame]) -> Vec<Vec<C>> {
        let fft = self.fft.plan_fft_forward(N);
        let mut p = vec![0.; N];
        let mut z: Vec<_> = frames
            .iter()
            .map(|f| {
                let mut v: Vec<_> = f
                    .signal(N)
                    .into_iter()
                    .map(|x| C::new(x.re as f64, x.im as f64))
                    .collect();
                fft.process(&mut v);
                for (a, x) in p.iter_mut().zip(&v) {
                    *a += x.norm_sqr() / frames.len() as f64;
                }
                v
            })
            .collect();
        let w = (60000. * N as f64 / self.fs).round() as usize;
        for j in (0..N).step_by(8) {
            let mut window: Vec<_> = (N + j - w..=N + j + w).map(|i| p[i % N]).collect();
            let s = median(&mut window);
            for k in j..j + 8 {
                let scale = if s <= 0. || p[k] > 6. * s {
                    0.
                } else {
                    1. / s.sqrt()
                };
                for v in &mut z {
                    v[k] *= scale;
                }
            }
        }
        z
    }

    pub fn baseband(&mut self, z: &[C], size: usize) -> Vec<C> {
        let r = self.fs / N as f64;
        let rate = (self.scs * size) as f64;
        let m = (rate / r).round_ties_even() as i32;
        let c = (self.offset / r).round_ties_even() as i32;
        let mut y = vec![C::ZERO; m as usize];
        for k in -(m / 2)..m / 2 {
            let ok = if size == 512 {
                (k as f64 * r).abs() <= 121. * self.scs as f64 && (-8000..8000).contains(&(c + k))
            } else {
                (-7600..7600).contains(&(c + k))
            };
            if ok {
                y[k.rem_euclid(m) as usize] = z[(c + k).rem_euclid(N as i32) as usize];
            }
        }
        self.fft.plan_fft_inverse(y.len()).process(&mut y);
        let slope = (c as f64 * r - self.offset) / rate;
        for (i, x) in y.iter_mut().enumerate() {
            *x *= cis(slope * i as f64) / (m as f64).sqrt();
        }
        y
    }
    pub fn peaks(&mut self, y: &[C], u: usize) -> Vec<usize> {
        let m = y.len();
        let mut r = vec![C::ZERO; m];
        let seq = sequence([0, 1, 1, 0, 1, 1, 1], 4);
        for n in 0..127 {
            r[(n + 448) % 512].re = seq[(n + 43 * u) % 127];
        }
        self.fft.plan_fft_inverse(512).process(&mut r[..512]);
        let fft = self.fft.plan_fft_forward(m);
        fft.process(&mut r);
        let mut z = y.to_vec();
        fft.process(&mut z);
        for (i, x) in z.iter_mut().enumerate() {
            let k = if i >= m / 2 {
                i as f64 - m as f64
            } else {
                i as f64
            } * 512.
                / m as f64;
            if !(-64.5..=63.5).contains(&k) {
                *x = C::ZERO;
            }
            r[i] = *x * r[i].conj();
        }
        let inv = self.fft.plan_fft_inverse(m);
        inv.process(&mut z);
        inv.process(&mut r);
        let mut energy = vec![0.; m + 1];
        for i in 0..m {
            energy[i + 1] = energy[i] + z[i].norm_sqr();
        }
        let mut peaks = vec![];
        if energy[m] <= 0. {
            return peaks;
        }
        let floor = 0.3 * energy[m] * 512. / m as f64;
        let mut score: Vec<_> = (0..=m - 512)
            .map(|i| r[i].norm_sqr() / ((energy[i + 512] - energy[i]).max(floor) * 512. * 127.))
            .collect();
        for _ in 0..3 {
            let (at, &best) = score
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            if best < 0.05 {
                break;
            }
            peaks.push(at);
            score[at.saturating_sub(20)..(at + 21).min(m - 511)].fill(0.);
        }
        peaks
    }

    pub fn grid(&mut self, y: &[C], at: usize) -> Option<Vec<Vec<C>>> {
        let fft = self.fft.plan_fft_forward(512);
        let mut out = vec![];
        for l in 0..4 {
            let start = at.checked_sub(6)? + l * 548;
            let mut v = y.get(start..start + 512)?.to_vec();
            fft.process(&mut v);
            let turn = self.fc * 548. / 512. / self.scs as f64 * l as f64;
            out.push(
                (-120i32..120)
                    .map(|k| {
                        v[k.rem_euclid(512) as usize] * cis(k as f64 * 6. / 512. + turn)
                            / 512f64.sqrt()
                    })
                    .collect(),
            );
        }
        Some(out)
    }

    pub fn useful(&self, l: usize) -> f64 {
        let scs = self.scs as f64;
        (if l >= 7 && self.scs == 15000 {
            32.
        } else {
            16.
        }) / 30.72e6
            + 144. / 30.72e6 * 15000. / scs
            + l as f64 * 548. / 512. / scs
    }
    pub fn symbol(&mut self, y: &[C], t0: f64, l: usize, first: i32, n: usize) -> Option<Vec<C>> {
        let u = self.useful(l);
        let t = t0 + u;
        let rate = (1024 * self.scs) as f64;
        let a = ((t - 2e-6) * rate).ceil();
        if a < 0. || a + 1024. > y.len() as f64 {
            return None;
        }
        let mut v = y[a as usize..a as usize + 1024].to_vec();
        self.fft.plan_fft_forward(1024).process(&mut v);
        let d = t * rate - a;
        Some(
            (first..first + n as i32)
                .map(|k| {
                    if k.abs() >= 512
                        || (k as f64 * self.scs as f64 + self.offset).abs() > 0.475 * self.fs
                    {
                        C::ZERO
                    } else {
                        v[k.rem_euclid(1024) as usize] * cis(k as f64 * d / 1024. + self.fc * u)
                            / 32.
                    }
                })
                .collect(),
        )
    }
}

pub fn sequence(seed: [u8; 7], tap: usize) -> [f64; 127] {
    let mut x = [0u8; 127];
    x[..7].copy_from_slice(&seed);
    for i in 0..120 {
        x[i + 7] = x[i] ^ x[i + tap];
    }
    x.map(sign)
}

pub fn gold(seed: usize, n: usize) -> Vec<u8> {
    let (mut x, mut y) = (1u32, seed as u32 & 0x7fff_ffff);
    let mut v = Vec::with_capacity(n);
    for i in 0..1600 + n {
        if i >= 1600 {
            v.push(((x ^ y) & 1) as u8);
        }
        x = (x >> 1) | (((x ^ (x >> 3)) & 1) << 30);
        y = (y >> 1) | (((y ^ (y >> 1) ^ (y >> 2) ^ (y >> 3)) & 1) << 30);
    }
    v
}
pub fn qpsk(seed: usize, n: usize) -> Vec<C> {
    gold(seed, 2 * n)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|x| C::new(sign(x[0]), sign(x[1])) / 2f64.sqrt())
        .collect()
}
pub fn sign(bit: u8) -> f64 {
    1. - 2. * bit as f64
}

// Factor R + noise*I once, then solve for each candidate phase drift.
// Repeated pilots at one frequency have the same covariance row, so
// average them first and divide their noise variance by multiplicity.
pub struct Wiener {
    keys: Vec<usize>,
    counts: Vec<f64>,
    map: Vec<usize>,
    lower: Vec<Vec<f64>>,
    cov: Vec<f64>,
}
impl Wiener {
    pub fn new(freq: &[usize], width: usize, scs: usize, us: f64, noise: f64) -> Self {
        let mut keys = freq.to_vec();
        keys.sort_unstable();
        keys.dedup();
        let mut counts = vec![0.; keys.len()];
        let map = freq
            .iter()
            .map(|k| {
                let i = keys.binary_search(k).unwrap();
                counts[i] += 1.;
                i
            })
            .collect();
        let cov: Vec<_> = (0..width)
            .map(|k| {
                let x = TAU * us * 1e-6 * scs as f64 * k as f64;
                if k == 0 { 1. } else { x.sin() / x }
            })
            .collect();
        let mut lower = vec![vec![0.; keys.len()]; keys.len()];
        for (i, &ki) in keys.iter().enumerate() {
            for (j, &kj) in keys[..=i].iter().enumerate() {
                let sum: f64 = lower[i][..j]
                    .iter()
                    .zip(&lower[j])
                    .map(|(a, b)| a * b)
                    .sum();
                let x = cov[ki.abs_diff(kj)] - sum;
                lower[i][j] = if i == j {
                    (x + noise / counts[i]).sqrt()
                } else {
                    x / lower[j][j]
                };
            }
        }
        Self {
            keys,
            counts,
            map,
            lower,
            cov,
        }
    }
    pub fn fit(&self, pilots: &[C]) -> Vec<C> {
        let mut v = vec![C::ZERO; self.keys.len()];
        for (&j, &x) in self.map.iter().zip(pilots) {
            v[j] += x;
        }
        for (i, row) in self.lower.iter().enumerate() {
            let sum: C = v[..i].iter().zip(row).map(|(&x, &a)| x * a).sum();
            v[i] = (v[i] / self.counts[i] - sum) / row[i];
        }
        for i in (0..v.len()).rev() {
            v[i] /= self.lower[i][i];
            let x = v[i];
            for (p, &a) in v[..i].iter_mut().zip(&self.lower[i]) {
                *p -= x * a;
            }
        }
        (0..self.cov.len())
            .map(|k| {
                self.keys
                    .iter()
                    .zip(&v)
                    .map(|(&j, &x)| x * self.cov[k.abs_diff(j)])
                    .sum()
            })
            .collect()
    }
}
