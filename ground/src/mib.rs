//! PBCH channel estimation and joint search of MIB, SFN and LTE-M fields.
use super::*;
pub(super) struct Mib {
    pub s: f64,
    pub next: f64,
    pub h: usize,
    pub sfn: usize,
    pub n0: i64,
    pub looks: usize,
    pub br: usize,
}
fn code(word: u32, mask: u16) -> Vec<f32> {
    coded(
        (0..24).rev().map(|i| ((word >> i) & 1) as u8).collect(),
        mask,
    )
}
fn channel(q: &[[C; 72]], id: usize, p: usize) -> [C; 72] {
    let (mut a, mut b, mut c) = (0., 0., 0.);
    let (mut s, mut t) = (D::ZERO, D::ZERO);
    let x = |k: usize| (k as f64 - 35.5) / 36.;
    for &l in if p < 2 { &[0, 4][..] } else { &[1][..] } {
        let o = comb(id, p, if p < 2 { l / 4 } else { 1 });
        for (m, r) in refs(id, 1, l, 6).iter().enumerate() {
            let k = o + 6 * m;
            let h = wide(q[l][k] * r.conj());
            a += 1.;
            b += x(k);
            c += x(k) * x(k);
            s += h;
            t += h * x(k)
        }
    }
    std::array::from_fn(|k| narrow((s * c - t * b + (t * a - s * b) * x(k)) / (a * c - b * b)))
}
pub(super) fn search(base: &sync::Base, id: usize, fr: f64, np: usize) -> Mib {
    let mut out = Mib {
        s: -9.,
        next: -9.,
        h: 0,
        sfn: 0,
        n0: 0,
        looks: 0,
        br: 0,
    };
    let rm: Vec<_> = (0..3)
        .flat_map(|p| interleave(40).into_iter().map(move |i| 3 * i + p))
        .collect();
    let sg = gold(id as u32, 1920);
    let mut energy = 0.;
    let mut looks = vec![];
    for (i, u, f) in base.each(fr + 500., 10000.) {
        let Some(q) = (0..5)
            .map(|l| base.sym(i, u + off(l)))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let h: Vec<_> = (0..np).map(|p| channel(&q, id, p)).collect();
        let mut v = vec![];
        for (l, row) in q[..4].iter().enumerate() {
            let mut ks = (0..72).filter(|k| l >= 2 || k % 3 != id % 3);
            while let (Some(k), Some(j)) = (ks.next(), ks.next()) {
                let (x, y) = if np == 1 {
                    (row[k] * h[0][k].conj(), row[j] * h[0][j].conj())
                } else {
                    let t = if np == 4 { v.len() / 4 % 2 } else { 0 };
                    let a = h[t][k].conj();
                    let b = h[np / 2 + t][k];
                    (
                        a * row[k] + b * row[j].conj(),
                        a * row[j] - b * row[k].conj(),
                    )
                };
                v.extend([x.re, x.im, y.re, y.im])
            }
        }
        energy += v.iter().map(|x| (x * x) as f64).sum::<f64>();
        if looks.is_empty() {
            out.n0 = f
        }
        let mut w = [[0f32; 120]; 4];
        for j in 0..4 {
            for k in 0..480 {
                w[j][rm[k % 120]] += v[k] * sign(sg[480 * j + k])
            }
        }
        looks.push((f - out.n0, w));
    }
    out.looks = looks.len();
    if energy <= 0. {
        return out;
    }
    let scale = energy.sqrt().recip() as f32;
    let mask = match np {
        1 => 0,
        2 => 0xffff,
        _ => 0x5555,
    };
    let headers: Vec<_> = (0..48).map(|h| code(h << 18, mask)).collect();
    let sf: Vec<_> = (0..256).map(|s| code(s << 10, 0)).collect();
    // Linearity maps each coded bit to a subset of the six Rel-13/15 bits.
    let mut bx = [0usize; 120];
    for j in 0..6 {
        for (k, x) in code(1 << (4 + j), 0).iter().enumerate() {
            if *x < 0. {
                bx[k] |= 1 << j
            }
        }
    }
    for s in 0..1024 {
        let mut a = [0f32; 120];
        for (df, w) in &looks {
            let f = (s as i64 + df).rem_euclid(1024) as usize;
            for k in 0..120 {
                a[k] += w[f % 4][k] * sf[f / 4][k]
            }
        }
        for (h, c) in headers.iter().enumerate() {
            let mut t = [0f32; 64];
            for k in 0..120 {
                t[bx[k]] += a[k] * c[k]
            }
            for g in [1, 2, 4, 8, 16, 32] {
                for block in t.chunks_exact_mut(2 * g) {
                    let (left, right) = block.split_at_mut(g);
                    for (x, y) in left.iter_mut().zip(right) {
                        (*x, *y) = (*x + *y, *x - *y)
                    }
                }
            }
            for (x, e) in t.iter().enumerate() {
                let z = (e * scale) as f64;
                if z > out.s {
                    out.next = out.s;
                    out.s = z;
                    out.h = h;
                    out.sfn = s;
                    out.br = x
                } else if z > out.next {
                    out.next = z
                }
            }
        }
    }
    out
}
