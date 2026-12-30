//! WGS-72 near-Earth model and TEME look angles ported from sgp4_passes.py.
// Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
use std::f64::consts::TAU;
const RE: f64 = 6378.135;
const MU: f64 = 398600.8;
const J2: f64 = 0.001082616;
const J3J2: f64 = -0.00000253881 / J2;
const J4: f64 = -0.00000165597;
pub struct Orbit {
    pub epoch: f64,
    pub period: f64,
    pub height: f64,
    i: f64,
    node: f64,
    e: f64,
    w: f64,
    m: f64,
    n: f64,
    bs: f64,
    a0: f64,
    x3: f64,
    x1: f64,
    x7: f64,
    eta: f64,
    c1: f64,
    c4: f64,
    c5: f64,
    md: f64,
    wd: f64,
    od: f64,
    wc: f64,
    mc: f64,
    oc: f64,
    lc: f64,
    ay: f64,
    dm: f64,
    simp: bool,
    d2: f64,
    d3: f64,
    d4: f64,
    t3: f64,
    t4: f64,
    t5: f64,
}
fn ke() -> f64 {
    60. / (RE.powi(3) / MU).sqrt()
}
impl Orbit {
    /// UTC seconds, angular elements in degrees, mean motion in revolutions per day.
    pub fn new(epoch: f64, angles: [f64; 4], ec: f64, rev: f64, bs: f64) -> Option<Self> {
        if !(0.0..1.).contains(&ec)
            || rev <= 0.
            || ![epoch, rev, bs]
                .iter()
                .chain(&angles)
                .all(|x| x.is_finite())
        {
            return None;
        }
        let [i, node, w, m] = angles.map(f64::to_radians);
        let n = rev * TAU / 1440.;
        let (si, c) = i.sin_cos();
        let c2 = c * c;
        let om = 1. - ec * ec;
        let rt = om.sqrt();
        let ak = (ke() / n).powf(2. / 3.);
        let d1 = 0.75 * J2 * (3. * c2 - 1.) / (rt * om);
        let d = d1 / ak.powi(2);
        let ad = ak * (1. - d * d - d * (1. / 3. + 134. * d * d / 81.));
        let n = n / (1. + d1 / ad.powi(2));
        let a0 = (ke() / n).powf(2. / 3.);
        let p2 = (a0 * om).powi(2);
        let x3 = 3. * c2 - 1.;
        let x1 = 1. - c2;
        let x7 = 7. * c2 - 1.;
        let rp = a0 * (1. - ec);
        let per = (rp - 1.) * RE;
        let h = (per - 78.).clamp(20., 78.);
        let sf = h / RE + 1.;
        let q4 = ((120. - h) / RE).powi(4);
        let ts = 1. / (a0 - sf);
        let eta = a0 * ec * ts;
        let e2 = eta * eta;
        let ee = ec * eta;
        let ps = (1. - e2).abs();
        let cf = q4 * ts.powi(4);
        let cf1 = cf / ps.powf(3.5);
        let c1 = bs
            * cf1
            * n
            * (a0 * (1. + 1.5 * e2 + ee * (4. + e2))
                + 0.375 * J2 * ts / ps * x3 * (8. + 3. * e2 * (8. + e2)));
        let cc3 = if ec > 1e-4 {
            -2. * cf * ts * J3J2 * n * si / ec
        } else {
            0.
        };
        let c4 = 2.
            * n
            * cf1
            * a0
            * om
            * (eta * (2. + 0.5 * e2) + ec * (0.5 + 2. * e2)
                - J2 * ts / (a0 * ps)
                    * (-3. * x3 * (1. - 2. * ee + e2 * (1.5 - 0.5 * ee))
                        + 0.75 * x1 * (2. * e2 - ee * (1. + e2)) * (2. * w).cos()));
        let c5 = 2. * cf1 * a0 * om * (1. + 2.75 * (e2 + ee) + ee * e2);
        let c04 = c2 * c2;
        let t1 = 1.5 * J2 / p2 * n;
        let t2 = 0.5 * t1 * J2 / p2;
        let t3 = -0.46875 * J4 / p2 / p2 * n;
        let md = n + 0.5 * t1 * rt * x3 + 0.0625 * t2 * rt * (13. - 78. * c2 + 137. * c04);
        let wd = -0.5 * t1 * (1. - 5. * c2)
            + 0.0625 * t2 * (7. - 114. * c2 + 395. * c04)
            + t3 * (3. - 36. * c2 + 49. * c04);
        let xh = -t1 * c;
        let od = xh + (0.5 * t2 * (4. - 19. * c2) + 2. * t3 * (3. - 7. * c2)) * c;
        let wc = bs * cc3 * w.cos();
        let mc = if ec > 1e-4 {
            -2. / 3. * cf * bs / ee
        } else {
            0.
        };
        let oc = 3.5 * om * xh * c1;
        let lc = -0.25 * J3J2 * si * (3. + 5. * c) / (1. + c).max(1.5e-12);
        let ay = -0.5 * J3J2 * si;
        let dm = (1. + eta * m.cos()).powi(3);
        let simp = rp < 220. / RE + 1.;
        let c12 = c1 * c1;
        let d2 = 4. * a0 * ts * c12;
        let t = d2 * ts * c1 / 3.;
        let d3 = (17. * a0 + sf) * t;
        let d4 = 0.5 * t * a0 * ts * (221. * a0 + 31. * sf) * c1;
        let t3 = d2 + 2. * c12;
        let t4 = 0.25 * (3. * d3 + c1 * (12. * d2 + 10. * c12));
        let t5 = 0.2 * (3. * d4 + 12. * c1 * d3 + 6. * d2 * d2 + 15. * c12 * (2. * d2 + c12));
        Some(Self {
            epoch,
            period: TAU / n,
            height: (a0 - 1.) * RE,
            i,
            node,
            e: ec,
            w,
            m,
            n,
            bs,
            a0,
            x3,
            x1,
            x7,
            eta,
            c1,
            c4,
            c5,
            md,
            wd,
            od,
            wc,
            mc,
            oc,
            lc,
            ay,
            dm,
            simp,
            d2,
            d3,
            d4,
            t3,
            t4,
            t5,
        })
    }
    pub fn rv(&self, time: f64) -> Option<([f64; 3], [f64; 3])> {
        let t = (time - self.epoch) / 60.;
        let mut m = self.m + self.md * t;
        let mut w = self.w + self.wd * t;
        let t2 = t * t;
        let mut node = self.node + self.od * t + self.oc * t2;
        let mut ta = 1. - self.c1 * t;
        let mut te = self.bs * self.c4 * t;
        let mut tl = 1.5 * self.c1 * t2;
        if !self.simp {
            let dw = self.wc * t + self.mc * ((1. + self.eta * m.cos()).powi(3) - self.dm);
            m += dw;
            w -= dw;
            let t3 = t * t2;
            let t4 = t * t3;
            ta -= self.d2 * t2 + self.d3 * t3 + self.d4 * t4;
            te += self.bs * self.c5 * (m.sin() - self.m.sin());
            tl += self.t3 * t3 + t4 * (self.t4 + t * self.t5)
        }
        let am = self.a0 * ta * ta;
        let n = ke() / am.powf(1.5);
        let e = (self.e - te).max(1e-6);
        if ta <= 0. || e >= 1. {
            return None;
        }
        m += self.n * tl;
        let ax = e * w.cos();
        let k = 1. / (am * (1. - e * e));
        let ay = e * w.sin() + k * self.ay;
        let u = (m + w + node + k * self.lc * ax - node).rem_euclid(TAU);
        let mut an = u;
        for _ in 0..10 {
            let (se, ce) = an.sin_cos();
            let den = 1. - ce * ax - se * ay;
            if den.abs() < 1e-12 {
                break;
            }
            let d = ((u - ay * ce + ax * se - an) / den).clamp(-0.95, 0.95);
            an += d;
            if d.abs() < 1e-12 {
                break;
            }
        }
        let (se, ce) = an.sin_cos();
        let ec = ax * ce + ay * se;
        let es = ax * se - ay * ce;
        let el2 = ax * ax + ay * ay;
        let pl = am * (1. - el2);
        let r = am * (1. - ec);
        if pl <= 0. || r <= 0. || !pl.is_finite() {
            return None;
        }
        let rd = am.sqrt() * es / r;
        let rv = pl.sqrt() / r;
        let b = (1. - el2).sqrt();
        let q = es / (1. + b);
        let su = am / r * (se - ay - ax * q);
        let cu = am / r * (ce - ax + ay * q);
        let s2 = 2. * su * cu;
        let c2 = 1. - 2. * su * su;
        let t1 = 0.5 * J2 / pl;
        let t2 = t1 / pl;
        let rk = r * (1. - 1.5 * t2 * b * self.x3) + 0.5 * t1 * self.x1 * c2;
        let u = su.atan2(cu) - 0.25 * t2 * self.x7 * s2;
        node += 1.5 * t2 * self.i.cos() * s2;
        let i = self.i + 1.5 * t2 * self.i.cos() * self.i.sin() * c2;
        let dr = rd - n * t1 * self.x1 * s2 / ke();
        let df = rv + n * t1 * (self.x1 * c2 + 1.5 * self.x3) / ke();
        let (so, co) = node.sin_cos();
        let (si, ci) = i.sin_cos();
        let (su, cu) = u.sin_cos();
        let a = [-so * ci * su + co * cu, co * ci * su + so * cu, si * su];
        let b = [-so * ci * cu - co * su, co * ci * cu - so * su, si * cu];
        Some((
            a.map(|x| rk * x * RE),
            std::array::from_fn(|j| (dr * a[j] + df * b[j]) * RE * ke() / 60.),
        ))
    }
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn look(r: [f64; 3], v: [f64; 3], t: f64, site: [f64; 3], mhz: f64) -> [f64; 6] {
    let time = (t / 86400. + 2440587.5 - 2451545.) / 36525.;
    let th = ((67310.54841 + (876600. * 3600. + 8640184.812866) * time + 0.093104 * time * time)
        .rem_euclid(86400.)
        / 240.)
        .to_radians();
    let (s, c) = th.sin_cos();
    let x = [c * r[0] + s * r[1], -s * r[0] + c * r[1], r[2]];
    let vel = [
        c * v[0] + s * v[1] + 7.292115e-5 * x[1],
        -s * v[0] + c * v[1] - 7.292115e-5 * x[0],
        v[2],
    ];
    let (sa, ca) = site[0].to_radians().sin_cos();
    let (so, co) = site[1].to_radians().sin_cos();
    let h = site[2];
    let f = 1. / 298.257223563;
    let e2 = f * (2. - f);
    let n = 6378.137 / (1. - e2 * sa * sa).sqrt();
    let d = [
        x[0] - (n + h) * ca * co,
        x[1] - (n + h) * ca * so,
        x[2] - (n * (1. - e2) + h) * sa,
    ];
    let range = dot(d, d).sqrt();
    let az = dot(d, [-so, co, 0.])
        .atan2(dot(d, [-sa * co, -sa * so, ca]))
        .to_degrees()
        .rem_euclid(360.);
    let el = (dot(d, [ca * co, ca * so, sa]) / range)
        .clamp(-1., 1.)
        .asin()
        .to_degrees();
    [
        el,
        az,
        range,
        -dot(d, vel) / range / 299792.458 * mhz * 1e6,
        dot(r, r).sqrt() - 6371.,
        dot(v, v).sqrt(),
    ]
}
