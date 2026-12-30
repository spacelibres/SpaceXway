//! DCI 1A/1C likelihood search, resource mapping and turbo combining.
use super::*;
use tower::{Channel, Sub};
const T2: &[usize] = &[
    32, 56, 72, 104, 120, 144, 176, 224, 256, 296, 328, 376, 440, 488, 552, 600, 632, 696, 776,
    840, 904, 1000, 1064,
];
const T3: &[usize] = &[
    56, 88, 144, 176, 208, 224, 256, 328, 392, 456, 504, 584, 680, 744, 840, 904, 968, 1064,
];
const TC: &[usize] = &[
    40, 56, 72, 120, 136, 144, 176, 208, 224, 256, 280, 296, 328, 336, 392, 488, 552, 600, 632,
    696, 776, 840, 904, 1000,
];
const QPP: &[[usize; 3]] = &[
    [80, 11, 20],
    [96, 11, 24],
    [128, 15, 32],
    [144, 17, 108],
    [160, 21, 120],
    [168, 101, 84],
    [200, 13, 50],
    [232, 85, 58],
    [248, 33, 62],
    [280, 103, 210],
    [304, 37, 76],
    [320, 21, 120],
    [352, 21, 44],
    [360, 133, 90],
    [400, 151, 40],
    [416, 25, 52],
    [464, 247, 58],
    [480, 89, 180],
    [512, 31, 64],
    [528, 17, 66],
    [576, 65, 96],
    [608, 37, 76],
    [624, 41, 234],
    [656, 185, 82],
    [704, 155, 44],
    [720, 79, 120],
    [768, 217, 48],
    [800, 17, 80],
    [864, 17, 48],
    [928, 15, 58],
    [992, 65, 124],
    [1024, 31, 64],
    [1088, 171, 204],
];
const RV: [usize; 4] = [0, 2, 3, 1];
fn pair(y: &[C], h: &Channel, i: usize, k: usize, j: usize, alt: usize) -> [f32; 4] {
    if y.is_empty() {
        return [0.; 4];
    }
    let (x, z) = if h.len() == 1 {
        (y[k] * h[0][i][k].conj(), y[j] * h[0][i][j].conj())
    } else {
        let t = if h.len() == 4 { alt } else { 0 };
        let ch = |p: usize| (h[p][i][k] + h[p][i][j]) * 0.5;
        let a = ch(t).conj();
        let b = ch(h.len() / 2 + t);
        (a * y[k] + b * y[j].conj(), a * y[j] - b * y[k].conj())
    };
    [x.re, x.im, z.re, z.im].map(|a| a * 2. * std::f32::consts::SQRT_2)
}
fn regs(c: &Cell, cfi: usize) -> Vec<(usize, usize)> {
    let rb = c.rb();
    let mut used = vec![false; 2 * rb];
    for i in 0..4 {
        used[(c.id + i * rb / 2) % (2 * rb)] = true
    }
    let free: Vec<_> = (0..2 * rb).filter(|&i| !used[i]).collect();
    for a in 0..([1, 3, 6, 12][c.m.h & 3] * rb).div_ceil(48) {
        for i in 0..3 {
            used[free[(c.id + a + i * free.len() / 3) % free.len()]] = true
        }
    }
    let mut ord = vec![];
    for k in 0..12 * rb {
        for l in 0..cfi {
            if k % if l == 0 || (l == 1 && c.ports == 4) {
                6
            } else {
                4
            } == 0
                && (l != 0 || !used[k / 6])
            {
                ord.push((l, k))
            }
        }
    }
    let n = ord.len();
    let mut out = vec![(0, 0); n];
    let z = interleave(n);
    for (i, x) in ord.into_iter().enumerate() {
        out[z[(i + c.id) % n]] = x
    }
    out.truncate((n / 9 * 9).min(144));
    out
}
fn pdcch(c: &Cell, s: &Sub, h: &Channel, of: &[(usize, usize)], sc: &[u8]) -> Option<Vec<f32>> {
    let mut a = vec![0.; 1152];
    let mut any = false;
    for (q, &(l, k)) in of.iter().enumerate() {
        let y = &s.syms[l];
        if y.is_empty() {
            continue;
        }
        any = true;
        let six = l == 0 || (l == 1 && c.ports == 4);
        let mut ks = (k..).filter(|b| !six || b % 3 != c.id % 3);
        for j in 0..2 {
            let pos = 8 * q + 4 * j;
            let x = pair(y, h, s.i, ks.next().unwrap(), ks.next().unwrap(), j);
            for b in 0..4 {
                a[pos + b] = x[b] * sign(sc[pos + b])
            }
        }
    }
    any.then_some(a)
}
fn put(b: &mut [u8], at: usize, n: usize, v: usize) {
    for i in 0..n {
        b[at + i] = ((v >> (n - 1 - i)) & 1) as u8
    }
}
fn bits(n: usize) -> usize {
    (usize::BITS - (n - 1).leading_zeros()) as usize
}
fn riv(l: usize, s: usize, n: usize) -> usize {
    if l - 1 <= n / 2 {
        n * (l - 1) + s
    } else {
        n * (n - l + 1) + n - 1 - s
    }
}
fn gap(rb: usize, g: usize) -> usize {
    match (rb, g) {
        (50, 0) => 27,
        (75, 0) => 32,
        (_, 0) => 48,
        (50, _) => 9,
        _ => 16,
    }
}
fn distributed(rb: usize, g: usize, start: usize, len: usize) -> [Vec<usize>; 2] {
    let gap = gap(rb, g);
    let p = if rb == 50 { 3 } else { 4 };
    let n = if g == 1 {
        2 * gap
    } else {
        2 * gap.min(rb - gap)
    };
    let rows = n.div_ceil(4 * p) * p;
    let z = 4 * rows - n;
    std::array::from_fn(|slot| {
        let mut v = vec![];
        for b in start..start + len {
            let t = b % n;
            let e = if z > 0 && t >= n - z {
                2 * rows * (t % 2) + t / 2 - rows + if t % 2 == 1 { 0 } else { z / 2 }
            } else {
                rows * (t % 4) + t / 4 - if t % 4 >= 2 { z / 2 } else { 0 }
            };
            let w = (e + slot * n / 2) % n;
            v.push(w + if w >= n / 2 { gap - n / 2 } else { 0 } + b / n * n);
        }
        v.sort_unstable();
        v
    })
}
struct Allocation {
    prb: [Vec<usize>; 2],
    word: Vec<f32>,
}
struct Format {
    compact: bool,
    nb: usize,
    r: usize,
    alloc: Vec<Allocation>,
    order: Vec<usize>,
}
impl Format {
    fn new(rb: usize, compact: bool) -> Self {
        let mut alloc = vec![];
        let p = if rb == 50 { 3 } else { 4 };
        let n = if compact {
            gap(rb, 0).min(rb - gap(rb, 0)) / 2
        } else {
            rb
        };
        let r = bits(n * (n + 1) / 2);
        let nb = if compact {
            6 + r
        } else {
            15 + r + usize::from([12, 14, 16, 20, 24, 26, 32, 40, 44, 56].contains(&(15 + r)))
        };
        for g in 0..=usize::from(compact) {
            let n = if g == 0 {
                n
            } else {
                rb / (2 * gap(rb, g)) * 2 * gap(rb, g) / 4
            };
            for s in (0..n).step_by(if compact { 1 } else { p }) {
                for l in if compact { 1..=4 } else { 2..=9 } {
                    if s + l > n {
                        break;
                    }
                    let mut b = vec![0; nb];
                    b[0] = if compact { g as u8 } else { 1 };
                    put(&mut b, if compact { 1 } else { 2 }, r, riv(l, s, n));
                    let prb = if compact {
                        distributed(rb, g, 4 * s, 4 * l)
                    } else {
                        std::array::from_fn(|_| (s..s + l).collect())
                    };
                    alloc.push(Allocation {
                        prb,
                        word: coded(b, 0),
                    })
                }
            }
        }
        let order = (0..3)
            .flat_map(|j| interleave(nb + 16).into_iter().map(move |i| 3 * i + j))
            .collect();
        Self {
            compact,
            nb,
            r,
            alloc,
            order,
        }
    }
    fn unmatch(&self, a: &[f32], len: usize, cce: usize) -> Vec<f32> {
        let mut d = vec![0.; self.order.len()];
        for (&e, &i) in a[cce * 72..(cce + len) * 72]
            .iter()
            .zip(self.order.iter().cycle())
        {
            d[i] += e
        }
        d
    }
    fn scores(&self, d: &[f32], rv: usize, mcs: usize, tp: usize, rnti: u16) -> Vec<f64> {
        let mut b = vec![0; self.nb];
        if self.compact {
            put(&mut b, self.nb - 5, 5, mcs)
        } else {
            put(&mut b, 2 + self.r, 5, mcs);
            put(&mut b, 11 + self.r, 2, RV[rv]);
            b[14 + self.r] = tp as u8
        }
        let mut code = coded(b, rnti);
        for (x, y) in code.iter_mut().zip(d) {
            *x *= *y
        }
        self.alloc
            .iter()
            .map(|a| a.word.iter().zip(&code).map(|(x, y)| x * y).sum::<f32>() as f64 * 0.5)
            .collect()
    }
}
fn logsum(a: &[f64]) -> f64 {
    let m = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    m + a.iter().map(|x| (x - m).exp()).sum::<f64>().ln()
}
#[derive(Default)]
struct Hyp {
    cfi: usize,
    compact: bool,
    tbs: usize,
    score: f64,
    lp: Vec<Vec<f64>>,
    on: Vec<bool>,
}
fn search(
    c: &Cell,
    subs: &[Sub],
    h: &Channel,
    opt: TowerOptions,
    formats: &[Format; 2],
    id: usize,
) -> Hyp {
    let mut best = Hyp {
        score: -1.,
        ..Default::default()
    };
    let sc = gold((5 << 9 | id) as u32, 1152);
    for cfi in 1..=3 {
        let of = regs(c, cfi);
        let a: Vec<_> = subs.iter().map(|s| pdcch(c, s, h, &of, &sc)).collect();
        for fmt in formats {
            for len in [4, 8] {
                for cce in (0..16).step_by(len) {
                    let e = a
                        .iter()
                        .flatten()
                        .flat_map(|x| &x[72 * cce..72 * (cce + len)])
                        .map(|x| (x * x) as f64)
                        .sum::<f64>();
                    if e <= 0. {
                        continue;
                    }
                    let ds: Vec<_> = a
                        .iter()
                        .map(|v| v.as_ref().map(|x| fmt.unmatch(x, len, cce)))
                        .collect();
                    for tp in 0..=usize::from(!fmt.compact) {
                        let table = if fmt.compact {
                            TC
                        } else if tp == 1 {
                            T3
                        } else {
                            T2
                        };
                        for (mcs, &tbs) in table.iter().enumerate() {
                            if !QPP.iter().any(|q| q[0] == tbs + 24) {
                                continue;
                            }
                            let mut score = 0.;
                            let mut lp = vec![];
                            for (d, s) in ds.iter().zip(subs) {
                                if let Some(d) = d {
                                    let v = fmt.scores(d, s.rv, mcs, tp, opt.rnti);
                                    score += logsum(&v) - (v.len() as f64).ln();
                                    lp.push(v)
                                } else {
                                    lp.push(vec![0.; fmt.alloc.len()])
                                }
                            }
                            score /= e.sqrt() * 0.5;
                            if score > best.score {
                                best = Hyp {
                                    score,
                                    cfi,
                                    compact: fmt.compact,
                                    tbs,
                                    lp,
                                    on: a.iter().map(Option::is_some).collect(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    best
}
/// Rate de-matching map for each redundancy version, eliding dummy bits.
fn order(d: usize, rv: usize) -> Vec<usize> {
    let rows = d.div_ceil(32);
    let n = rows * 32;
    let pad = n - d;
    let mut w = vec![None; 3 * n];
    for k in 0..n {
        let i = PT[k / rows] + 32 * (k % rows);
        let j = (i + 1) % n;
        w[k] = i.checked_sub(pad);
        w[n + 2 * k] = i.checked_sub(pad).map(|x| x + d);
        w[n + 2 * k + 1] = j.checked_sub(pad).map(|x| x + 2 * d)
    }
    w.rotate_left(rows * (24 * RV[rv] + 2));
    w.into_iter().flatten().collect()
}
struct Data<'a> {
    c: &'a Cell,
    h: &'a Channel,
    cfi: usize,
    orders: [Vec<usize>; 4],
    sc: Vec<u8>,
}
impl Data<'_> {
    fn block(&self, s: &Sub, a: &Allocation) -> Vec<f32> {
        let c = self.c;
        let map = &self.orders[s.rv];
        let mut d = vec![0.; map.len()];
        let mut e = 0;
        for sym in self.cfi..14 {
            let l = sym % 7;
            let pilot = l == 0 || l == 4 || (l == 1 && c.ports == 4);
            let mut hold = None;
            for &b in &a.prb[sym / 7] {
                for k in 12 * b..12 * b + 12 {
                    if pilot
                        && if c.ports > 1 {
                            k % 3 == c.id % 3
                        } else {
                            k % 6 == (c.id + if l == 4 { 3 } else { 0 }) % 6
                        }
                    {
                        continue;
                    }
                    if (sym == 5 || sym == 6) && (c.rb() * 6 - 36..c.rb() * 6 + 36).contains(&k) {
                        continue;
                    }
                    if let Some(j) = hold.take() {
                        let x = pair(&s.syms[sym], self.h, s.i, j, k, e / 4 % 2);
                        for v in x {
                            d[map[e % map.len()]] += sign(self.sc[e]) * v;
                            e += 1
                        }
                    } else {
                        hold = Some(k)
                    }
                }
            }
        }
        d
    }
}
fn argmax(v: &[f64]) -> usize {
    (1..v.len()).fold(0, |a, b| if v[b] > v[a] { b } else { a })
}
fn prior(subs: &[Sub], hyp: &mut Hyp, alloc: &[Allocation]) {
    // A fixed redundancy version normally retains the same allocation length.
    for rv in 0..4 {
        let mut scores = [f64::NEG_INFINITY; 17];
        for (len, x) in scores.iter_mut().enumerate().skip(1) {
            for (i, s) in subs.iter().enumerate() {
                if s.rv != rv || !hyp.on[i] {
                    continue;
                }
                let group: Vec<_> = alloc
                    .iter()
                    .zip(&hyp.lp[i])
                    .filter_map(|(a, &v)| (a.prb[0].len() == len).then_some(v))
                    .collect();
                if group.is_empty() {
                    break;
                }
                if !x.is_finite() {
                    *x = 0.
                }
                *x += logsum(&group)
            }
        }
        let best = scores[argmax(&scores)];
        if !best.is_finite() {
            continue;
        }
        for (i, s) in subs.iter().enumerate() {
            if s.rv == rv {
                for (a, v) in alloc.iter().zip(&mut hyp.lp[i]) {
                    *v += (scores[a.prb[0].len()] - best).max(-40.)
                }
            }
        }
    }
}
fn lcosh(x: f64) -> f64 {
    x.abs() + (-2. * x.abs()).exp().ln_1p() - std::f64::consts::LN_2
}
pub(super) fn decode(
    c: &Cell,
    subs: &[Sub],
    h: &Channel,
    opt: TowerOptions,
    attempts: &mut usize,
    out: &mut Value,
) -> Option<Vec<u8>> {
    let id = (c.id + opt.id_offset % 504) % 504;
    let formats = [Format::new(c.rb(), false), Format::new(c.rb(), true)];
    let mut hyp = search(c, subs, h, opt, &formats, id);
    out["control_symbols"] = json!(hyp.cfi);
    out["dci"] = json!(if hyp.compact { "1C" } else { "1A" });
    out["dci_sigma"] = json!(round(hyp.score, 10.));
    out["tbs"] = json!(hyp.tbs);
    out["coherence_sigma"] = json!(0.);
    let k = hyp.tbs + 24;
    let &[_, f1, f2] = QPP.iter().find(|q| q[0] == k)?;
    let alloc = &formats[usize::from(hyp.compact)].alloc;
    prior(subs, &mut hyp, alloc);
    let data = Data {
        c,
        h,
        cfi: hyp.cfi,
        orders: std::array::from_fn(|rv| order(k + 4, rv)),
        sc: gold((opt.rnti as u32) << 14 | 5 << 9 | id as u32, 9600),
    };
    let mut pick: Vec<_> = hyp.lp.iter().map(|v| argmax(v)).collect();
    let mut selected: Vec<_> = subs
        .iter()
        .zip(&pick)
        .map(|(s, &p)| data.block(s, &alloc[p]))
        .collect();
    let n = 3 * (k + 4);
    // Keep only selected blocks between sweeps to bound memory on long captures.
    for _ in 0..12 {
        let mut change = false;
        for (i, s) in subs.iter().enumerate() {
            let mut r = vec![0f64; n];
            for (j, row) in selected.iter().enumerate() {
                if i != j && hyp.on[j] {
                    for (v, x) in r.iter_mut().zip(row) {
                        *v += *x as f64
                    }
                }
            }
            let mut best = f64::NEG_INFINITY;
            let mut bp = 0;
            for (p, a) in alloc.iter().enumerate() {
                let block = data.block(s, a);
                let mut score = hyp.lp[i][p];
                for (&x, &y) in block.iter().zip(&r) {
                    if x != 0. {
                        let v = x as f64;
                        score += lcosh((v + y) * 0.5) - lcosh(v * 0.5) - lcosh(y * 0.5)
                    }
                }
                if score > best {
                    best = score;
                    bp = p;
                    selected[i] = block
                }
            }
            change |= bp != pick[i] || !hyp.on[i];
            pick[i] = bp;
            hyp.on[i] = true;
        }
        let (mut num, mut den) = (0., 0.);
        let mut total = vec![0f64; n];
        for (i, t) in total.iter_mut().enumerate() {
            let (mut s2, mut s4) = (0., 0.);
            for row in &selected {
                let x = row[i] as f64;
                *t += x;
                s2 += x * x;
                s4 += x.powi(4)
            }
            num += (*t * *t - s2) / 2.;
            den += (s2 * s2 - s4) / 2.;
        }
        out["coherence_sigma"] = json!(round(num / (den + 1e-9).sqrt(), 10.));
        for scale in [0.5f32, 0.7, 1.] {
            let soft: Vec<_> = total.iter().map(|x| *x as f32 * scale).collect();
            *attempts += 1;
            if let Some(bits) = turbo(&soft, k, f1, f2, 12) {
                return Some(
                    bits[..k - 24]
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|b| b.iter().fold(0, |x, y| (x << 1) | y))
                        .collect(),
                );
            }
        }
        if !change {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resource_bounds() {
        for rb in [50, 75, 100] {
            for compact in [false, true] {
                let f = Format::new(rb, compact);
                for a in f.alloc {
                    for slot in a.prb {
                        assert!(slot.iter().all(|&b| b < rb));
                        assert!(slot.windows(2).all(|w| w[0] < w[1]))
                    }
                }
            }
        }
        for &[k, _, _] in QPP {
            for rv in 0..4 {
                let mut v = order(k + 4, rv);
                v.sort_unstable();
                assert!(v.into_iter().eq(0..3 * (k + 4)))
            }
        }
    }
}
