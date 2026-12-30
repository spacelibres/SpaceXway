//! TS 38.212 polar SCL and BG2 layered normalized min-sum.
// Port of polar_scl.c and pdsch.py, Copyright (C) 2026 Keven Crick, GPL-3.0-only.
use super::{tables::*, val};

pub fn crc(bits: impl Iterator<Item = u8>, width: u32, poly: usize) -> usize {
    let mut r = 0;
    for b in bits.chain(std::iter::repeat_n(0, width as usize)) {
        r = (r << 1) | b as usize;
        if r >> width != 0 {
            r ^= poly
        }
    }
    r
}

#[derive(Clone)]
struct Path {
    l: [f32; 1024],
    s: [u8; 512],
    u: [u8; 512],
    cost: f32,
}
impl Path {
    // A subtree of length h stores its messages starting at h.
    fn down(&mut self, i: usize) {
        let mut h = 512;
        if i > 0 {
            h = 1 << i.trailing_zeros();
            for k in 0..h {
                let x = self.l[2 * h + k];
                self.l[h + k] = self.l[3 * h + k] + if self.s[h + k] != 0 { -x } else { x };
            }
        }
        while h > 1 {
            h /= 2;
            for k in 0..h {
                let (x, y) = (self.l[2 * h + k], self.l[3 * h + k]);
                let a = x.abs().min(y.abs());
                self.l[h + k] = if (x < 0.) != (y < 0.) { -a } else { a };
            }
        }
    }
    fn decide(&mut self, i: usize, b: u8) {
        self.u[i] = b;
        self.cost += if b != 0 { self.l[1] } else { -self.l[1] }.max(0.);
        let mut tmp = [0; 512];
        tmp[0] = b;
        let mut h = 1;
        while i & h != 0 {
            for k in 0..h {
                tmp[h + k] = tmp[k];
                tmp[k] ^= self.s[h + k];
            }
            h *= 2;
        }
        if h < 512 {
            self.s[h..2 * h].copy_from_slice(&tmp[..h]);
        }
    }
}

// SI-RNTI masks the final 16 DCI CRC bits. PBCH has no mask or prefix.
pub fn polar(llr: &[f64], k: usize, dci: bool) -> Option<Vec<u8>> {
    let e = llr.len();
    if llr.iter().any(|x| !x.is_finite()) || llr.iter().filter(|&&x| x != 0.).count() < e / 2 {
        return None;
    }
    let sb = |i: usize| SUBBLOCK[i / 16] * 16 + i % 16;
    let mut skip = [false; 512];
    let offset = 512usize.saturating_sub(e);
    if e < 512 {
        if 16 * k > 7 * e {
            return None;
        }
        for i in 0..offset {
            skip[sb(i)] = true;
        }
        let n = if 4 * e >= 1536 {
            384 - e / 2
        } else {
            288 - e / 4
        };
        skip[..n].fill(true);
    }
    let mut info: Vec<_> = RELIABILITY
        .iter()
        .copied()
        .rev()
        .filter(|&i| i < 512 && !skip[i])
        .take(k)
        .collect();
    info.sort_unstable();
    let il: Vec<_> = INTERLEAVER
        .iter()
        .filter_map(|i| i.checked_sub(164 - k))
        .collect();
    let mut paths = vec![Path {
        l: [0.; 1024],
        s: [0; 512],
        u: [0; 512],
        cost: 0.,
    }];
    for (i, &x) in llr.iter().enumerate() {
        paths[0].l[512 + sb((i + offset) % 512)] += x as f32;
    }
    let limit = if dci { 16 } else { 8 };
    let mut next = Vec::with_capacity(limit);
    for i in 0..512 {
        for p in &mut paths {
            p.down(i)
        }
        if info.binary_search(&i).is_err() {
            for p in &mut paths {
                p.decide(i, 0);
            }
            continue;
        }
        let mut choices = Vec::with_capacity(paths.len() * 2);
        for (j, p) in paths.iter().enumerate() {
            choices.push((p.cost + (-p.l[1]).max(0.), j, 0));
            choices.push((p.cost + p.l[1].max(0.), j, 1));
        }
        choices.sort_by(|a, b| a.0.total_cmp(&b.0));
        next.clear();
        for (_, j, b) in choices.into_iter().take(limit) {
            next.push(paths[j].clone());
            next.last_mut()?.decide(i, b);
        }
        std::mem::swap(&mut paths, &mut next);
    }
    paths.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    for p in paths {
        let mut bits = vec![0; k];
        for (&i, &j) in info.iter().zip(&il) {
            bits[j] = p.u[i];
        }
        let (payload, check) = bits.split_at(k - 24);
        let prefix = std::iter::repeat_n(1, if dci { 24 } else { 0 });
        let r = crc(prefix.chain(payload.iter().copied()), 24, 0x1b2b117);
        if r ^ (if dci { 65535 } else { 0 }) == val(check) {
            return Some(payload.to_vec());
        }
    }
    None
}

fn lift(tbs: usize) -> (usize, usize) {
    let kb = match tbs + 16 {
        641.. => 10,
        561.. => 9,
        193.. => 8,
        _ => 6,
    };
    [2, 3, 5, 7, 9, 11, 13, 15]
        .into_iter()
        .enumerate()
        .map(|(i, mut z)| {
            while kb * z < tbs + 16 {
                z *= 2;
            }
            (z, i)
        })
        .min()
        .unwrap()
}
pub fn combine(total: &mut Vec<f64>, llr: &[f64], tbs: usize, rv: usize) {
    let (z, _) = lift(tbs);
    if total.len() != 52 * z {
        *total = vec![0.; 52 * z];
    }
    total[tbs + 16..10 * z].fill(1e4);
    let mut j = (2 + [0, 13, 25, 43][rv]) * z;
    for p in 0..2 {
        for &x in llr.iter().skip(p).step_by(2) {
            if (tbs + 16..10 * z).contains(&j) {
                j = 10 * z;
            }
            total[j] += x;
            j += 1;
            if j == 52 * z {
                j = 2 * z;
            }
        }
    }
}

// TS 38.212 table 5.3.2-3 as printed in NVIDIA Sionna (Apache-2.0).
pub fn ldpc(total: &[f64], tbs: usize) -> Option<Vec<u8>> {
    let (z, set) = lift(tbs);
    let mut rows = vec![vec![]; 42 * z];
    let mut row = 0usize;
    for line in include_str!("../../assets/5G_bg2.csv").lines().skip(2) {
        let mut fields = line.split(';');
        let Some(first) = fields.next() else { continue };
        if !first.is_empty() {
            row = first.parse().ok()?;
        }
        let Some(col) = fields.next().and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let shift = fields.nth(set)?.parse::<usize>().ok()?;
        for k in 0..z {
            rows[row * z + k].push((col * z + (k + shift) % z, 0.));
        }
    }
    let mut l = total.to_vec();
    for _ in 0..60 {
        for r in &mut rows {
            let (mut min, mut second, mut sign) = (f64::INFINITY, f64::INFINITY, 0.8);
            for &(idx, m) in r.iter() {
                let q = l[idx] - m;
                if q < 0. {
                    sign = -sign;
                }
                let a = q.abs();
                if a < min {
                    second = min;
                    min = a;
                } else {
                    second = second.min(a);
                }
            }
            for (idx, m) in r {
                let q = l[*idx] - *m;
                *m = if q < 0. { -sign } else { sign } * if q.abs() == min { second } else { min };
                l[*idx] = q + *m;
            }
        }
        if rows
            .iter()
            .all(|row| !row.iter().fold(false, |p, &(idx, _)| p ^ (l[idx] < 0.)))
        {
            let b: Vec<_> = l[..tbs + 16].iter().map(|&x| u8::from(x < 0.)).collect();
            let (data, check) = b.split_at(tbs);
            if data.contains(&1) && crc(data.iter().copied(), 16, 0x11021) == val(check) {
                return Some(
                    data.as_chunks::<8>()
                        .0
                        .iter()
                        .map(|v| val(v) as u8)
                        .collect(),
                );
            }
            return None;
        }
    }
    None
}
