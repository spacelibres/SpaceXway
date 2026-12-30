//! Burst blanking, spectral whitening, decimation and matched filters.
use super::*;
use obs_core::capture::Frame;

const NF: usize = 20000;
const NS: usize = 16380;
const NB: usize = 9600;
const NP: usize = 2560;
const LP: usize = 1956;
const BP: usize = 10240;

fn unpack(frame: &Frame, z: &mut [C]) -> Vec<f32> {
    let mut hist = [[0; 16]; 2];
    for &v in frame.iq {
        hist[0][((v & 15) ^ 8) as usize] += 1;
        hist[1][((v >> 4) ^ 8) as usize] += 1;
    }
    let [a, b] = hist.map(|h| {
        let mut sum = 0;
        h.iter()
            .position(|v| {
                sum += v;
                sum * 2 >= NS
            })
            .unwrap() as f32
    });
    let gain = (1 << frame.shift) as f32;
    for (&v, y) in frame.iq.iter().zip(z.iter_mut()) {
        *y = C::new(((v & 15) ^ 8) as f32 - a, b - ((v >> 4) ^ 8) as f32) * gain;
    }
    z[..NS]
        .as_chunks::<64>()
        .0
        .iter()
        .map(|chunk| chunk.iter().map(C::norm_sqr).sum::<f32>() / 64.)
        .collect()
}

fn whiten(
    frame: &Frame,
    z: &mut [C],
    lim: f32,
    fft: &dyn Fft<f32>,
    mut raw: Option<&mut [f64]>,
) -> bool {
    let power = unpack(frame, z);
    let mut sum = C::ZERO;
    let mut n = 0;
    let mut good = [false; NS / 64];
    for (i, chunk) in z[..NS].chunks_mut(64).enumerate() {
        let k = i.min(power.len() - 1);
        good[k] = power[k.saturating_sub(1)..(k + 2).min(power.len())]
            .iter()
            .all(|&p| p <= lim);
        if good[k] {
            n += chunk.len();
            for &v in chunk.iter() {
                sum += v;
            }
        }
    }
    if n * 2 < NS {
        return false;
    }
    let mean = sum / n as f32;
    for (i, v) in z[..NS].iter_mut().enumerate() {
        *v = if good[(i / 64).min(good.len() - 1)] {
            *v - mean
        } else {
            C::ZERO
        };
    }
    z[NS..].fill(C::ZERO);
    fft.process(z);
    for (i, chunk) in z.as_chunks_mut::<100>().0.iter_mut().enumerate() {
        let mut p: [f32; 100] = std::array::from_fn(|k| chunk[k].norm_sqr());
        if let Some(raw) = raw.as_mut() {
            for (k, &v) in p.iter().enumerate() {
                raw[100 * i + k] += (v / n as f32) as f64;
            }
        }
        let h = 1. / (pct(&mut p, 0.5) / std::f32::consts::LN_2 + 1e-9).sqrt();
        for v in chunk {
            *v *= h;
            let r = v.norm();
            if r > 3.5 {
                *v *= 3.5 / r;
            }
        }
    }
    true
}

fn matched_filter(root: &[C; 62]) -> Vec<C> {
    let mut energy = 0.;
    let mut taps: Vec<_> = (-625..=625)
        .map(|b| {
            let mut sum = D::ZERO;
            for (i, v) in root.iter().enumerate() {
                let w = PI * (kc(i + 119) * 15e3 - b as f64 * 800.) / 15e3;
                sum += wide(*v)
                    * if w.abs() < 1e-9 {
                        D::ONE
                    } else {
                        D::cis(w) * (w.sin() / w)
                    };
            }
            energy += sum.norm_sqr();
            narrow(sum.conj())
        })
        .collect();
    for v in &mut taps {
        *v = narrow(wide(*v) / energy.sqrt());
    }
    taps
}

impl Dwell {
    pub(super) fn load(data: &[u8], ppm: f64, mhz: f64) -> Result<Self, String> {
        let lo = (mhz + 4.5).floor();
        let frames: Vec<_> = obs_core::capture::frames(data)?
            .into_iter()
            .filter(|f| {
                f.mhz as f64 == lo
                    && f.samples as usize == NS
                    && f.iq.len() == NS
                    && f.format == 4
                    && f.rate == 6
                    && f.shift < 16
                    && f.iq[..2048].iter().any(|&v| v != f.iq[0])
            })
            .take(1000)
            .collect();
        if frames.len() < 60 {
            return Err("fewer than 60 snapshots".into());
        }
        let ratio = 1. + ppm * 1e-6;
        let freq = mhz * 1e6 / ratio - lo * 1e6;
        let center = (freq / 800.).round_ties_even();
        let k0 = center.rem_euclid(NF as f64) as usize;
        let mut planner = rustfft::FftPlanner::new();
        let fft = planner.plan_fft_forward(NF);
        let base = planner.plan_fft_inverse(NB);
        let corr = planner.plan_fft_inverse(NP);
        let mut z = vec![C::ZERO; NF];
        let mut levels: Vec<_> = frames
            .iter()
            .map(|f| pct(&mut unpack(f, &mut z), 0.2))
            .collect();
        let lim = 2.5 * pct(&mut levels, 0.25);
        let mut m = vec![0f32; NF];
        let mut raw = vec![0f64; NF];
        let mut usable = 0;
        let mut valid = Vec::new();
        for frame in &frames {
            let ok = whiten(frame, &mut z, lim, fft.as_ref(), Some(&mut raw));
            valid.push(ok);
            if ok {
                usable += 1;
                for (p, v) in m.iter_mut().zip(&z) {
                    *p += v.norm_sqr();
                }
            }
        }
        if usable < 40 {
            return Err("too few clean snapshots".into());
        }
        for p in &mut m {
            *p /= usable as f32;
        }
        let md = pct(&mut m.clone(), 0.5);
        let mut dev: Vec<_> = m.iter().map(|&p| (p - md).abs()).collect();
        let threshold = md + 6. * 1.4826 * pct(&mut dev, 0.5);
        let mut bad = vec![false; NF];
        for (k, &p) in m.iter().enumerate() {
            if p > threshold {
                for j in 0..5 {
                    bad[(k + NF + j - 2) % NF] = true;
                }
            }
        }
        let (mut a, mut c, mut na, mut nc) = (0., 0., 0, 0);
        for k in 0..NF {
            if bad[k] {
                continue;
            }
            let fr = lo + ((k + NF / 2) % NF) as f64 * 8e-4 - 8.;
            if (mhz - 2.25..=mhz + 2.25).contains(&fr) {
                a += raw[k];
                na += 1;
            }
            if (lo + 2.0..=lo + 6.0).contains(&fr) {
                c += raw[k];
                nc += 1;
            }
        }
        let carrier = if a > 0. && c > 0. {
            10. * (a / na as f64 / (c / nc as f64)).log10()
        } else {
            0.
        };
        let roots = std::array::from_fn(lte::pss);
        let taps = roots.each_ref().map(matched_filter);
        let mut y = vec![C::ZERO; NB];
        let mut v = vec![C::ZERO; NP];
        let mut snaps = Vec::new();
        let time = |f: &Frame| f.cycles as f64 / 160e6 / ratio;
        let mut offsets = Vec::new();
        for (frame, ok) in frames.iter().zip(valid) {
            let t = time(frame);
            let x = t - time(&frames[0]);
            offsets.push((frame.utc - frames[0].utc - x) as f32);
            let mut s = Snap {
                t,
                x,
                base: Vec::new(),
                power: Default::default(),
            };
            if ok {
                whiten(frame, &mut z, lim, fft.as_ref(), None);
                for (sample, &blank) in z.iter_mut().zip(&bad) {
                    if blank {
                        *sample = C::ZERO;
                    }
                }
                for j in 0..NB {
                    y[(j + NB / 2) % NB] = z[(k0 + NF + j - NB / 2) % NF];
                }
                base.process(&mut y);
                let gain = 256. / (NF as f32).sqrt();
                let scale = |x: f32| (x * gain).clamp(-32000., 32000.) as i16;
                s.base = y[..LB].iter().map(|q| [scale(q.re), scale(q.im)]).collect();
                for (p, filter) in s.power.iter_mut().zip(&taps) {
                    v.fill(C::ZERO);
                    for (j, w) in filter.iter().enumerate() {
                        v[(NP + j - 625) % NP] = z[(k0 + NF + j - 625) % NF] * w;
                    }
                    corr.process(&mut v);
                    *p = v[..LP]
                        .iter()
                        .map(|q| (q.norm_sqr() * 256.) as u16)
                        .collect();
                }
            }
            snaps.push(s);
        }
        let h0 = frames[0].utc + pct(&mut offsets, 0.02) as f64 - 0.045;
        let summary = json!({"snapshots":snaps.len(),"usable":usable,"carrier_db":round(carrier,1e3),
            "span_s":round(snaps.last().unwrap().x,100.),"blanked_bins":bad.iter().filter(|&&b|b).count(),
            "ppm":round(ppm,1e3),"esp_us0":frames[0].us as f64*1e-6,"utc0":round(h0,1e3)});
        Ok(Self {
            mhz,
            res: freq - center * 800.,
            h0,
            snaps,
            roots,
            summary,
            fft: planner.plan_fft_forward(512),
            ss: std::array::from_fn(|r| (0..336).map(|k| lte::sss(k / 168, k % 168, r)).collect()),
        })
    }

    pub(super) fn candidates(&self, sel: &[usize], tc: f64) -> Vec<Candidate> {
        let mut all = Vec::new();
        let mut sums = vec![0f32; BP];
        let mut counts = vec![0f32; BP];
        for root in 0..3 {
            let (mut mean, mut square) = (0., 0.);
            for &i in sel {
                for &p in &self.snaps[i].power[root] {
                    mean += p as f64;
                    square += f64::from(p).powi(2);
                }
            }
            let n = (sel.len() * LP) as f64;
            mean /= n;
            let var = square / n - mean * mean;
            if var <= 0. {
                continue;
            }
            let sd = var.sqrt() as f32;
            let mut found = Vec::new();
            for fi in -15..=15 {
                let f = 400. * fi as f64;
                sums.fill(0.);
                counts.fill(0.);
                for &i in sel {
                    let s = &self.snaps[i];
                    let ph = (s.t + f / (self.mhz * 1e6) * (s.x - tc)).rem_euclid(5e-3);
                    let off = (ph / 5e-3 * BP as f64).round() as usize % BP;
                    for (j, &p) in s.power[root].iter().enumerate() {
                        let k = (off + j) % BP;
                        sums[k] += p as f32;
                        counts[k] += 1.;
                    }
                }
                for (v, &c) in sums.iter_mut().zip(&counts) {
                    *v = if c > 0. {
                        (*v - mean as f32 * c) / (sd * c.sqrt())
                    } else {
                        -9.
                    };
                }
                for _ in 0..8 {
                    let b = argmax(&sums);
                    if sums[b] < 5.5 {
                        break;
                    }
                    found.push(Candidate {
                        z: sums[b],
                        root,
                        f,
                        ph: b as f64 * 5e3 / BP as f64,
                    });
                    for j in 0..19 {
                        sums[(b + j + BP - 9) % BP] = -9.;
                    }
                }
            }
            found.sort_by(|a, b| b.z.total_cmp(&a.z));
            let start = all.len();
            for c in found {
                if all[start..]
                    .iter()
                    .all(|p: &Candidate| wrap(p.ph - c.ph).abs() >= 4.)
                {
                    all.push(c);
                }
                if all.len() - start >= 6 {
                    break;
                }
            }
        }
        all.sort_by(|a, b| b.z.total_cmp(&a.z));
        all
    }
}
