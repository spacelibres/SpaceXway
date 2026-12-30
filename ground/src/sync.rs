//! LTE raster scan and synchronisation.
use super::*;
const M: usize = 1920;
struct Scan<'a> {
    us: &'a [f64],
    x: Vec<Vec<C>>,
    inv: Arc<dyn Fft<f32>>,
    fwd: Arc<dyn Fft<f32>>,
}
impl Scan<'_> {
    fn band(&self, bin: isize) -> Vec<Vec<C>> {
        self.x
            .iter()
            .map(|x| {
                let mut y = vec![C::ZERO; M];
                for (k, z) in y.iter_mut().enumerate() {
                    let f = bin + k as isize - if k >= M / 2 { M as isize } else { 0 };
                    *z = x[f.rem_euclid(16000) as usize]
                }
                y
            })
            .collect()
    }
    /// Fold PSS correlation energy at half-microsecond resolution over 5 ms.
    fn fold(&self, y: &[Vec<C>], w: &[C], ppm: f64) -> (f64, f64) {
        let mut a = vec![0f32; 10000];
        let mut count = vec![0u32; 10000];
        let mut t = vec![C::ZERO; M];
        let mut scratch = vec![C::ZERO; self.inv.get_inplace_scratch_len()];
        let (mut m, mut v) = (0., 0.);
        for (&u, row) in self.us.iter().zip(y) {
            for ((z, r), s) in t.iter_mut().zip(row).zip(w) {
                *z = r * s
            }
            self.inv.process_with_scratch(&mut t, &mut scratch);
            let u = (u / (1. + ppm * 1e-6)) % 5000.;
            for (j, z) in t[..M - 128].iter().enumerate() {
                let e = z.norm_sqr();
                let q = ((u + j as f64 / 1.92) * 2.) as usize % 10000;
                a[q] += e;
                count[q] += 1;
                m += e as f64;
                v += (e as f64).powi(2)
            }
        }
        let n = (y.len() * (M - 128)) as f64;
        m /= n;
        let sd = (v / n - m * m).sqrt();
        let mut best = (-9., 0.);
        for (i, (&p, &c)) in a.iter().zip(&count).enumerate() {
            if c != 0 {
                let z = (p as f64 - m * c as f64) / (sd * (c as f64).sqrt());
                if z > best.0 {
                    best = (z, i as f64 * 0.5 + 0.25)
                }
            }
        }
        best
    }
    fn identify(&self, lo: u16, fc: f64, r: usize, ppm0: f64, w: &[C]) -> Option<Cell> {
        let mut z = self.band(((fc - lo as f64) * 1000.).round() as isize);
        for v in &mut z {
            self.inv.process(v);
            for x in v {
                *x /= 16000f32.sqrt()
            }
        }
        let (mut p, mut ppm, mut ph) = (-9., ppm0, 0.);
        let shift = |ppm: f64| {
            (0..M)
                .map(|k| phase(ppm * fc * k as f64 / 1.92e6))
                .collect::<Vec<_>>()
        };
        for q in -6..=6 {
            let trial = ppm0 + 0.1 * q as f64;
            let rot = shift(trial);
            let mut y = z.clone();
            for row in &mut y {
                for (s, h) in row.iter_mut().zip(&rot) {
                    *s *= *h
                }
                self.fwd.process(row)
            }
            let (e, h) = self.fold(&y, w, trial);
            if e > p {
                (p, ppm, ph) = (e, trial, h)
            }
        }
        let rot = shift(ppm);
        for row in &mut z {
            for (s, h) in row.iter_mut().zip(&rot) {
                *s *= *h
            }
        }
        let base = Base {
            z,
            t: self.us.iter().map(|x| x / (1. + ppm * 1e-6)).collect(),
            fft: FftPlanner::new().plan_fft_forward(128),
        };
        let root = pss(r);
        let corr = |g: &[C; 72]| {
            root.iter()
                .zip(&g[5..])
                .map(|(a, b)| a.conj() * b)
                .sum::<C>()
        };
        let (mut peak, mut delta) = (-1., 0.);
        for d in -15..=15 {
            let dt = 0.1 * d as f64;
            let e = base
                .each(ph + dt, 5000.)
                .filter_map(|(i, u, _)| base.sym(i, u))
                .map(|g| corr(&g).norm_sqr() as f64)
                .sum::<f64>();
            if e > peak {
                (peak, delta) = (e, dt)
            }
        }
        ph += delta;
        let mut soft = [[0f64; 62]; 2];
        let mut v = 0.;
        for (i, u, count) in base.each(ph, 5000.) {
            let (Some(g), Some(s)) = (base.sym(i, u), base.sym(i, u - off(6) + off(5))) else {
                continue;
            };
            let h = corr(&g).conj() / 62.;
            for k in 0..62 {
                let a = (h * s[k + 5]).re;
                soft[(count & 1) as usize][k] += a as f64;
                v += (a * a) as f64
            }
        }
        if v <= 0. {
            return None;
        }
        let (mut best, mut next, mut id, mut fr) = (-99., -99., 0, 0.);
        for hf in 0..2 {
            for n in 0..168 {
                let mut e = 0.;
                for (a, row) in soft.iter().enumerate() {
                    for (b, c) in row.iter().zip(sss(a ^ hf, n, r)) {
                        e += b * c as f64
                    }
                }
                let q = e / v.sqrt();
                if q > best {
                    next = best;
                    best = q;
                    id = 3 * n + r;
                    fr = ph - off(6) + 5000. * hf as f64
                } else if q > next {
                    next = q
                }
            }
        }
        if best < 1.3 * next {
            return None;
        }
        let crs: [_; 4] = std::array::from_fn(|i| base.crs(id, fr, i));
        let wrong = (1..=3)
            .map(|i| base.crs((id + 7 * i) % 504, fr, 0).0)
            .fold(0f64, f64::max);
        let sync =
            best >= 6. && best >= 1.35 * next && crs[0].0 >= 6. && crs[0].0 >= 3. * wrong.max(1.);
        let mut ports = 1;
        let mut m = mib::search(&base, id, fr, 1);
        for np in [2, 4] {
            let trial = mib::search(&base, id, fr, np);
            if trial.s > m.s {
                m = trial;
                ports = np
            }
        }
        let other = mib::search(&base, (id + 3) % 504, fr, ports).s;
        let ok = m.s >= 8. && m.s >= 1.4 * other.max(m.next);
        if !ok && !sync {
            return None;
        }
        let summary = json!({"fc_mhz":round(fc,10.),"pci":id,"tier":if ok{"MIB"}else{"SYNC"},"pss_sigma":round(p,10.),"sss_sigma":round(best,10.),"sss_next":round(next,10.),"crs_z":crs.map(|x|round(x.0,10.)),"crs_wrong_id":round(wrong,10.),"snr_db":round(crs[0].1,10.),"mib_sigma":round(m.s,10.),"mib_next":round(m.next,10.),"mib_wrong_id":round(other,10.),"looks":m.looks,"clock_ppm":round(ppm,10.),"ports":ok.then_some(ports),"rb":ok.then_some(RB[m.h>>3]),"bw_mhz":ok.then_some(BW[m.h>>3]),"frame_number":ok.then_some(m.sfn)});
        Some(Cell {
            fc,
            id,
            ppm,
            fr,
            ports,
            m,
            ok,
            summary,
        })
    }
}
pub(super) struct Base {
    t: Vec<f64>,
    z: Vec<Vec<C>>,
    fft: Arc<dyn Fft<f32>>,
}
impl Base {
    pub(super) fn each(
        &self,
        off: f64,
        period: f64,
    ) -> impl Iterator<Item = (usize, f64, i64)> + '_ {
        self.t.iter().enumerate().filter_map(move |(i, &t)| {
            let u = (off - t).rem_euclid(period);
            (u < 1000.).then(|| (i, u, ((t + u - off) / period).round() as i64))
        })
    }
    pub(super) fn sym(&self, i: usize, u: f64) -> Option<[C; 72]> {
        let j = (u * 1.92 - 1e-6).ceil();
        if !(0. ..=(M - 128) as f64).contains(&j) {
            return None;
        }
        let mut b = [C::ZERO; 128];
        b.copy_from_slice(&self.z[i][j as usize..j as usize + 128]);
        self.fft.process(&mut b);
        Some(std::array::from_fn(|k| {
            let f = carrier(k, 72);
            b[f.rem_euclid(128) as usize] * phase(-f as f64 * 0.015 * (j / 1.92 - u))
                / 128f32.sqrt()
        }))
    }
    fn crs(&self, id: usize, fr: f64, p: usize) -> (f64, f64) {
        let (mut e, mut n, mut c) = (0., 0., 0f64);
        for ns in 0..20 {
            for &l in if p < 2 { &[0, 4][..] } else { &[1][..] } {
                let pilot = refs(id, ns, l, 6);
                let o = comb(id, p, if p < 2 { l / 4 } else { ns % 2 });
                for (i, u, _) in self.each(fr + 500. * ns as f64 + off(l), 10000.) {
                    if let Some(g) = self.sym(i, u) {
                        let mut h = C::ZERO;
                        let mut q = 0.;
                        for m in 0..12 {
                            let x = g[6 * m + o];
                            h += x * pilot[m].conj();
                            q += x.norm_sqr()
                        }
                        e += (h.norm_sqr() / 12.) as f64;
                        n += (q / 12.) as f64;
                        c += 1.;
                    }
                }
            }
        }
        if n <= 0. {
            return (0., -99.);
        }
        let a = (e - n) / 11. / c;
        let b = n / c - a;
        (
            (e / n - 1.) * c.sqrt(),
            if a > 0. && b > 0. {
                10. * (a / b).log10()
            } else {
                -99.
            },
        )
    }
}
pub(super) fn scan(frames: &[Frame], us: &[f64], lo: u16, ppm: f64) -> (Value, Vec<Cell>) {
    let mut planner = FftPlanner::new();
    let scan = Scan {
        us,
        x: flatten(frames, false),
        inv: planner.plan_fft_inverse(M),
        fwd: planner.plan_fft_forward(M),
    };
    let weights: [_; 3] = std::array::from_fn(|r| {
        let mut a = vec![C::ZERO; M];
        for (i, x) in pss(r).iter().enumerate() {
            a[carrier(i, 62).rem_euclid(128) as usize] = *x / 128.
        }
        planner.plan_fft_inverse(128).process(&mut a[..128]);
        scan.fwd.process(&mut a);
        for b in &mut a {
            *b = b.conj()
        }
        a
    });
    let mut all = vec![];
    for q in -69..=69 {
        let fc = lo as f64 + 0.1 * q as f64;
        let y = scan.band((100. * q as f64 - ppm * fc * 1e-3).round_ties_even() as isize);
        for (r, w) in weights.iter().enumerate() {
            all.push((scan.fold(&y, w, ppm).0, fc, r))
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used: Vec<(usize, f64)> = vec![];
    let mut found = vec![];
    for &(z, fc, r) in &all {
        if z < 9. || used.len() >= 8 {
            break;
        }
        if used
            .iter()
            .any(|&(root, f)| r == root && (fc - f).abs() < 0.55)
        {
            continue;
        }
        used.push((r, fc));
        if let Some(c) = scan.identify(lo, fc, r, ppm, &weights[r]) {
            found.push(c)
        }
    }
    let top: Vec<_> = all
        .iter()
        .take(5)
        .map(|x| [round(x.1, 10.), round(x.0, 10.)])
        .collect();
    (
        json!({"mode":"lte","lo_mhz":lo,"gain":frames.last().unwrap().gain,"snapshots":frames.len(),"span_s":round(us.last().unwrap()*1e-6,100.),"pss_median":round(all[all.len()/2].0,10.),"pss_top":top,"candidates":used.len()}),
        found,
    )
}
