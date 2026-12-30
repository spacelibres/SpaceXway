//! SIB1/2/3. Per-snapshot CRS channel fitting, SI-RNTI DCI and PDSCH.
use super::*;

#[derive(Default)]
pub(super) struct Messages {
    pub s1: Option<String>,
    pub s2: Option<String>,
    pub s3: Option<String>,
    pub tbs: Option<usize>,
    pub start: Option<usize>,
    pub dci: bool,
}

type Grid = Vec<[C; 300]>;

#[derive(Clone, Copy, PartialEq)]
struct Alloc {
    start: usize,
    len: usize,
    cfi: usize,
    tbs: usize,
}

fn slot(sfn: usize, sf: usize, odd: bool) -> Option<usize> {
    match sf {
        5 if sfn % 2 == odd as usize => Some(sfn / 2 % 4),
        1 if sfn.is_multiple_of(32) => Some(4),
        6 if sfn.is_multiple_of(32) => Some(5),
        1 if sfn % 32 == 2 => Some(6),
        _ => None,
    }
}

fn solve(mut a: [[f64; 4]; 4], mut b: [D; 4], n: usize) -> [D; 4] {
    for i in 0..n {
        for j in i + 1..n {
            let q = a[j][i] / a[i][i];
            let pivot = a[i];
            for (v, &x) in a[j][i..n].iter_mut().zip(&pivot[i..n]) {
                *v -= q * x;
            }
            b[j] -= b[i] * q;
        }
    }
    for i in (0..n).rev() {
        for k in i + 1..n {
            b[i] -= b[k] * a[i][k];
        }
        b[i] /= a[i][i];
    }
    b
}

fn time(y: &Symbol) -> f64 {
    (y.u as f64 - 5e-4) * 1e3
}
fn gradient(g: usize) -> f64 {
    g as f64 * 0.1 - 3.
}
fn angular(w: usize) -> f64 {
    (w as f64 * 0.02 - 0.4) * TAU
}

// Find a common delay and Doppler over a two-second piece.
fn coarse(p: &Pilots, id: usize) -> (f64, f64) {
    let basis: [Vec<[C; 50]>; 2] = std::array::from_fn(|q| {
        let start = (id + 3 * q) % 6;
        (0..61)
            .map(|g| std::array::from_fn(|m| phase(-gradient(g) * (kc(6 * m + start) / 150.))))
            .collect()
    });
    let mut metric = vec![0.; 41 * 61];
    for rows in p.groups() {
        if rows.len() < 2 {
            continue;
        }
        let power = rows
            .iter()
            .flat_map(|r| r.values)
            .map(|v| v.norm_sqr())
            .sum::<f32>();
        if power <= 0. {
            continue;
        }
        let projection: Vec<[C; 61]> = rows
            .iter()
            .map(|r| {
                let b = &basis[(r.y.l == 4) as usize];
                std::array::from_fn(|g| r.values.iter().zip(&b[g]).map(|(x, y)| x * y).sum())
            })
            .collect();
        for (w, out) in metric.as_chunks_mut::<61>().0.iter_mut().enumerate() {
            let mut sum = [C::ZERO; 61];
            for (r, row) in rows.iter().zip(&projection) {
                let h = phase(-angular(w) * time(r.y));
                for (v, x) in sum.iter_mut().zip(row) {
                    *v += x * h;
                }
            }
            for (v, x) in out.iter_mut().zip(sum) {
                *v += x.norm_sqr() / power;
            }
        }
    }
    let i = argmax(&metric);
    (gradient(i % 61), angular(i / 61))
}

fn polynomial(c: [D; 4], k: f64) -> D {
    c[0] + k * (c[1] + k * (c[2] + k * c[3]))
}

struct Channel {
    g: f64,
    w: f64,
    coeff: [D; 4],
    scale: f64,
}
impl Channel {
    fn estimate(rows: &[Pilot], (mut g, mut w): (f64, f64)) -> Self {
        let obs: Vec<_> = rows
            .iter()
            .flat_map(|r| {
                r.values
                    .iter()
                    .enumerate()
                    .map(move |(m, &v)| (kc(m * 6 + r.start) / 150., time(r.y), wide(v)))
            })
            .collect();
        let n = obs.len() as f64;
        let mut values = vec![D::ZERO; obs.len()];
        let turn = |v: &mut [D], g: f64, w: f64| {
            let mut mean = D::ZERO;
            for (&(k, t, x), z) in obs.iter().zip(v) {
                *z = x * D::cis(-(g * k + w * t));
                mean += *z;
            }
            mean / n
        };
        let mut mean = turn(&mut values, g, w);
        let var = values.iter().map(|z| (z - mean).norm_sqr()).sum::<f64>();
        let snr = mean.norm_sqr() * n * n / var.max(1e-12);
        if snr > 40. {
            for _ in 0..5 {
                if mean.norm_sqr() <= 0. {
                    break;
                }
                let mut a = [[0.; 4]; 4];
                let mut b = [D::ZERO; 4];
                for (&(k, t, _), z) in obs.iter().zip(&values) {
                    let c = [1., k, t];
                    let phase = (z * mean.conj()).im / mean.norm_sqr();
                    for i in 0..3 {
                        for j in 0..3 {
                            a[i][j] += c[i] * c[j];
                        }
                        b[i].re += c[i] * phase;
                    }
                }
                let delta = solve(a, b, 3);
                g += delta[1].re.clamp(-0.3, 0.3);
                w += delta[2].re.clamp(-0.3, 0.3);
                mean = turn(&mut values, g, w);
            }
        }
        let order = if snr > 200. {
            4
        } else if snr > 60. {
            2
        } else {
            1
        };
        let mut a = [[0.; 4]; 4];
        let mut b = [D::ZERO; 4];
        for (&(k, _, _), z) in obs.iter().zip(&values) {
            let c = [1., k, k * k, k * k * k];
            for i in 0..order {
                for j in 0..order {
                    a[i][j] += c[i] * c[j];
                }
                b[i] += c[i] * z;
            }
        }
        let coeff = solve(a, b, order);
        let noise = obs
            .iter()
            .zip(&values)
            .map(|(&(k, _, _), z)| (z - polynomial(coeff, k)).norm_sqr())
            .sum::<f64>()
            / (n - order as f64);
        Self {
            g,
            w,
            coeff,
            scale: 2. * std::f64::consts::SQRT_2 / noise.max(1e-12),
        }
    }
    fn accumulate(&self, grid: &mut Grid, y: &Symbol) {
        let p = self.w * time(y);
        for (i, z) in grid[(y.ns % 2) * 7 + y.l].iter_mut().enumerate() {
            let k = kc(i) / 150.;
            let h = polynomial(self.coeff, k) * D::cis(self.g * k + p);
            *z = narrow(wide(*z) + wide(y.g[i]) * h.conj() * self.scale);
        }
    }
}

pub(super) fn receive(
    d: &Dwell,
    pieces: &[Piece],
    cell: usize,
    n0: i64,
    sfn: usize,
    ctl: Controls,
) -> Messages {
    let mut grids: Vec<Grid> = (0..7).map(|_| vec![[C::ZERO; 300]; 14]).collect();
    for p in pieces.iter().filter(|p| p.z > 5.) {
        let symbols = d.track(&p.sel, p.t, 9);
        let pilots = Pilots::new(&symbols, cell, d.mhz);
        let common = coarse(&pilots, cell);
        let mut chunks = symbols.chunk_by(|a, b| a.i == b.i);
        for rows in pilots.groups() {
            let Some(chunk) = chunks.find(|y| y[0].i == rows[0].y.i) else {
                break;
            };
            if rows.len() < 2 {
                continue;
            }
            let mut channel = None;
            for y in chunk {
                let frame = (sfn as i64 + y.frame(d, p.t) - n0).rem_euclid(1024) as usize;
                if let Some(i) = slot(frame, y.ns / 2, ctl.odd) {
                    channel
                        .get_or_insert_with(|| Channel::estimate(rows, common))
                        .accumulate(&mut grids[i], y);
                }
            }
        }
    }
    let id = (cell + ctl.id_offset % 504) % 504;
    messages(&grids, id, ctl.rnti)
}

const RV: [usize; 4] = [0, 2, 3, 1];
const P1: [(usize, usize, usize); 4] = [(0, 0, 5), (1, 2, 5), (2, 3, 5), (3, 1, 5)];
const P2: [(usize, usize, usize); 2] = [(4, 0, 1), (5, 0, 6)];
const P3: [(usize, usize, usize); 1] = [(6, 0, 1)];

fn messages(grids: &[Grid], id: usize, rnti: u16) -> Messages {
    let finish = |a: Alloc, s1: String, dci: bool| {
        let a2 = Alloc { tbs: 256, ..a };
        let s2 = block(grids, &P2[..1], id, rnti, a2)
            .or_else(|| block(grids, &P2[1..], id, rnti, a2))
            .or_else(|| block(grids, &P2, id, rnti, a2));
        let s3 = block(grids, &P3, id, rnti, Alloc { tbs: 72, ..a });
        Messages {
            s1: Some(s1),
            start: Some(a.start),
            tbs: Some(a.tbs),
            s2,
            s3,
            dci,
        }
    };
    for tbs in [176, 72, 256] {
        for start in (0..24).step_by(6) {
            let a = Alloc {
                start,
                len: 6,
                cfi: 3,
                tbs,
            };
            if let Some(s) = block(grids, &P1, id, rnti, a) {
                return finish(a, s, dci1a(grids, id, rnti, 3, Some(a)).is_some());
            }
        }
    }
    for cfi in (1..=3).rev() {
        if let Some(a) = dci1a(grids, id, rnti, cfi, None)
            && let Some(s) = block(grids, &P1, id, rnti, a)
        {
            return finish(a, s, true);
        }
    }
    Messages::default()
}

fn number(b: &[u8]) -> usize {
    b.iter().fold(0, |x, &v| x << 1 | v as usize)
}

fn block(
    grids: &[Grid],
    parts: &[(usize, usize, usize)],
    id: usize,
    rnti: u16,
    a: Alloc,
) -> Option<String> {
    let k = a.tbs + 24;
    let (f1, f2) = match k {
        96 => (11, 24),
        128 => (15, 32),
        144 => (17, 108),
        168 => (101, 84),
        200 => (13, 50),
        232 => (85, 58),
        248 => (33, 62),
        280 => (103, 210),
        352 => (21, 44),
        416 => (25, 52),
        _ => return None,
    };
    let d = k + 4;
    let rows = d.div_ceil(32);
    let n = rows * 32;
    let pad = n - d;
    let mut map = vec![None; 3 * n];
    for i in 0..n {
        let j = lte::PT[i / rows] + 32 * (i % rows);
        map[i] = j.checked_sub(pad);
        map[n + 2 * i] = map[i].map(|v| d + v);
        map[n + 2 * i + 1] = ((j + 1) % n).checked_sub(pad).map(|v| 2 * d + v);
    }
    let mut soft = vec![0.; 3 * d];
    for &(index, rv, sf) in parts {
        let mut at = rows * (24 * rv + 2);
        let bits = lte::gold(
            ((rnti as u32) << 14) | ((sf as u32) << 9) | id as u32,
            2 * 13 * 300,
        );
        let mut e = 0;
        for (s, row) in grids[index].iter().enumerate().skip(a.cfi) {
            for (c, &z) in row.iter().enumerate().skip(12 * a.start).take(12 * a.len) {
                if (s % 7 == 0 && c % 6 == id % 6)
                    || (s % 7 == 4 && c % 6 == (id + 3) % 6)
                    || (sf == 5 && matches!(s, 5 | 6) && (114..186).contains(&c))
                {
                    continue;
                }

                for v in [z.re, z.im] {
                    while map[at % (3 * n)].is_none() {
                        at += 1;
                    }
                    soft[map[at % (3 * n)].unwrap()] += 0.8 * if bits[e] != 0 { -v } else { v };
                    e += 1;
                    at += 1;
                }
            }
        }
    }
    if soft.iter().all(|&x| x == 0.) {
        return None;
    }
    let bits = lte::turbo(&soft, k, f1, f2, 12)?;
    Some(
        bits[..a.tbs]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|byte| format!("{:02x}", number(byte)))
            .collect(),
    )
}

// PCFICH, PHICH with Ng = 1/6 and REG interleaving, TS 36.211.
fn reg_order(id: usize, cfi: usize) -> Vec<(usize, usize)> {
    let mut used = [false; 50];
    for i in 0..4 {
        used[(id + i * 25 / 2) % 50] = true;
    }
    let free: Vec<_> = (0..50).filter(|&i| !used[i]).collect();
    for i in 0..3 {
        used[free[(id + i * free.len() / 3) % free.len()]] = true;
    }
    let mut ord = Vec::new();
    for c in 0..300 {
        for l in 0..cfi {
            if (l == 0 && c % 6 == 0 && !used[c / 6]) || (l != 0 && c % 4 == 0) {
                ord.push((l, c));
            }
        }
    }
    let n = ord.len();
    let z = lte::conv_order(n);
    let mut result = vec![(0, 0); n];
    for (i, pos) in ord.into_iter().enumerate() {
        result[z[(i + id) % n]] = pos;
    }
    result
}

fn dci1a(
    grids: &[Grid],
    id: usize,
    rnti: u16,
    cfi: usize,
    expected: Option<Alloc>,
) -> Option<Alloc> {
    let order = reg_order(id, cfi);
    let n = order.len();
    let sc = lte::gold((5 << 9) | id as u32, 8 * n);
    let ci = lte::conv_order(41);
    let mut data = Vec::new();
    for (v, rv) in RV.into_iter().enumerate() {
        let mut values = Vec::with_capacity(8 * n);
        for &(l, start) in &order {
            for (k, &z) in
                grids[v][l]
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(if l == 0 { 6 } else { 4 })
            {
                if l == 0 && k % 3 == id % 3 {
                    continue;
                }

                for x in [z.re, z.im] {
                    values.push(if sc[values.len()] == 0 { x } else { -x });
                }
            }
        }
        // Remove the coded RV difference before adding all four repetitions.
        let mut b = vec![0; 25];
        b[20] = (rv >> 1) as u8;
        b[21] = (rv & 1) as u8;
        let c = lte::crc(&b, 0x1021, 16);
        b.extend((0..16).rev().map(|i| ((c >> i) & 1) as u8));
        data.push((values, lte::encode(&b)));
    }
    const TBS: [[usize; 9]; 2] = [
        [32, 56, 72, 104, 120, 144, 176, 224, 256],
        [56, 88, 144, 176, 208, 224, 256, 328, 392],
    ];
    for level in [4, 8] {
        for c in (0..16).step_by(level) {
            if 9 * (c + level) > n {
                break;
            }
            let mut d = [0.; 123];
            for (values, sg) in &data {
                for i in 0..72 * level {
                    let j = 3 * ci[i % 41] + i % 123 / 41;
                    d[j] += values[72 * c + i] * sg[j];
                }
            }
            let b = lte::viterbi_tb(&d);
            if lte::crc(&b[..25], 0x1021, 16) ^ rnti as u32 != number(&b[25..]) as u32 {
                continue;
            }
            let riv = number(&b[2..11]);
            let mcs = number(&b[11..16]);
            if b[0] != 1 || b[1] != 0 || mcs > 8 || riv > 324 {
                continue;
            }
            let (mut start, mut len) = (riv % 25, riv / 25 + 1);
            if start + len > 25 {
                start = 24 - start;
                len = 27 - len;
            }
            let a = Alloc {
                start,
                len,
                cfi,
                tbs: TBS[b[23] as usize][mcs],
            };
            if expected.is_none_or(|e| e == a) {
                return Some(a);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
