//! TS 36.211 sync and scrambling, TS 36.212 channel coding.
//! Port of decoders/ltedec.c, Copyright (C) 2026 Keven Crick.
// SPDX-License-Identifier: GPL-3.0-only
use num_complex::Complex32;
use std::f64::consts::PI;

pub const PC: [usize; 32] = [
    1, 17, 9, 25, 5, 21, 13, 29, 3, 19, 11, 27, 7, 23, 15, 31, 0, 16, 8, 24, 4, 20, 12, 28, 2, 18,
    10, 26, 6, 22, 14, 30,
];
pub const PT: [usize; 32] = [
    0, 16, 8, 24, 4, 20, 12, 28, 2, 18, 10, 26, 6, 22, 14, 30, 1, 17, 9, 25, 5, 21, 13, 29, 3, 19,
    11, 27, 7, 23, 15, 31,
];

pub fn gold(seed: u32, n: usize) -> Vec<u8> {
    let (mut a, mut b) = (1u32, seed);
    (0..1600 + n)
        .map(|_| {
            let c = ((a ^ b) & 1) as u8;
            a = a >> 1 | (((a >> 3) ^ a) & 1) << 30;
            b = b >> 1 | (((b >> 3) ^ (b >> 2) ^ (b >> 1) ^ b) & 1) << 30;
            c
        })
        .skip(1600)
        .collect()
}

pub fn pss(root: usize) -> [Complex32; 62] {
    let u = [25., 29., 34.][root];
    std::array::from_fn(|i| {
        let n = (if i < 31 { i } else { i + 1 }) as f64;
        super::phase(-PI * u * n * (n + 1.) / 63.)
    })
}

pub fn sss(half: usize, nid1: usize, nid2: usize) -> [f32; 62] {
    let mut s = [0; 31];
    s[4] = 1;
    let (mut c, mut z) = (s, s);
    for i in 0..26 {
        s[i + 5] = s[i + 2] ^ s[i];
        c[i + 5] = c[i + 3] ^ c[i];
        z[i + 5] = z[i + 4] ^ z[i + 2] ^ z[i + 1] ^ z[i];
    }
    let qp = nid1 / 30;
    let q = (nid1 + qp * (qp + 1) / 2) / 30;
    let mp = nid1 + q * (q + 1) / 2;
    let (mut a, mut b) = (mp % 31, (mp % 31 + mp / 31 + 1) % 31);
    if half != 0 {
        std::mem::swap(&mut a, &mut b);
    }
    std::array::from_fn(|i| {
        let j = i / 2;
        let bit = if i % 2 == 0 {
            s[(j + a) % 31] ^ c[(j + nid2) % 31]
        } else {
            s[(j + b) % 31] ^ c[(j + nid2 + 3) % 31] ^ z[(j + a % 8) % 31]
        };
        1. - 2. * bit as f32
    })
}

pub fn crc(bits: &[u8], poly: u32, width: u32) -> u32 {
    assert!((1..=32).contains(&width));
    let mask = u32::MAX >> (32 - width);
    bits.iter().fold(0, |r, &v| {
        let tap = (r >> (width - 1)) ^ (v as u32);
        (r << 1 ^ if tap != 0 { poly } else { 0 }) & mask
    })
}

pub(crate) fn conv_order(n: usize) -> Vec<usize> {
    let rows = n.div_ceil(32);
    PC.into_iter()
        .flat_map(|c| (0..rows).filter_map(move |q| (q * 32 + c).checked_sub(rows * 32 - n)))
        .collect()
}

fn signs(r: usize) -> [f32; 3] {
    [0o133, 0o171, 0o165].map(|g| 1. - 2. * ((r & g).count_ones() & 1) as f32)
}

/// Tail-biting convolutional encoder in bit-major order, +1 denotes 0.
pub fn encode(bits: &[u8]) -> Vec<f32> {
    let n = bits.len();
    (0..n)
        .flat_map(|i| {
            let r = (0..7).fold(0, |r, q| (r << 1) | bits[(i + n - q % n) % n] as usize);
            signs(r)
        })
        .collect()
}

/// Three passes through the tail-biting trellis, read the middle one.
pub fn viterbi_tb(soft: &[f32]) -> Vec<u8> {
    let k = soft.len() / 3;
    let mut trace = vec![[0u8; 64]; 3 * k];
    let sg: [_; 128] = std::array::from_fn(signs);
    let mut metric = [0f32; 64];
    for (t, row) in trace.iter_mut().enumerate() {
        let ll = &soft[(t % k) * 3..];
        let score =
            |r: usize| metric[r & 63] + sg[r][0] * ll[0] + sg[r][1] * ll[1] + sg[r][2] * ll[2];
        let mut next = [0f32; 64];
        for s in 0..64 {
            let (a, b) = (score(s * 2), score(s * 2 + 1));
            next[s] = a.max(b);
            row[s] = (b > a) as u8;
        }
        let max = next.into_iter().fold(f32::NEG_INFINITY, f32::max);
        metric = next.map(|v| v - max);
    }
    let mut s = super::argmax(&metric);
    let mut out = vec![0; k];
    for (t, row) in trace.iter().enumerate().rev() {
        if (k..2 * k).contains(&t) {
            out[t - k] = (s >> 5) as u8;
        }
        s = (s << 1 | row[s] as usize) & 63;
    }
    out
}

const LOW: f32 = -1e20;
fn merge(a: f32, b: f32) -> f32 {
    if a <= LOW / 2. {
        return b;
    }
    let d = (a - b).abs();
    a.max(b) + if d > 8. { 0. } else { (-d).exp().ln_1p() }
}

// Log-MAP BCJR with a known start state and three termination bits.
fn bcjr(sys: &[f32], par: &[f32], out: &mut [f32], alpha: &mut [[f32; 8]]) {
    let k = out.len();
    let branches = |t: usize, s: usize| {
        let feedback = (s >> 1 ^ s) & 1;
        (0..2).filter_map(move |u| {
            let f = u ^ feedback;
            if t >= k && f != 0 {
                return None;
            }
            let p = f ^ (s >> 2) ^ (s & 1);
            let g = 0.5
                * ((if u == 0 { sys[t] } else { -sys[t] })
                    + (if p == 0 { par[t] } else { -par[t] }));
            Some((u, f << 2 | s >> 1, g))
        })
    };
    let mut beta = [LOW; 8];
    beta[0] = 0.;
    alpha[0] = beta;
    for t in 0..k + 3 {
        let mut next = [LOW; 8];
        for (s, &prior) in alpha[t].iter().enumerate() {
            for (_, n, g) in branches(t, s) {
                next[n] = merge(next[n], prior + g);
            }
        }
        let peak = next.into_iter().fold(LOW, f32::max);
        alpha[t + 1] = next.map(|v| (v - peak).max(LOW));
    }
    for t in (0..k + 3).rev() {
        let mut likelihood = [LOW; 2];
        let mut curr = [LOW; 8];
        for (s, v) in curr.iter_mut().enumerate() {
            for (u, n, g) in branches(t, s) {
                *v = merge(*v, beta[n] + g);
                likelihood[u] = merge(likelihood[u], beta[n] + g + alpha[t][s]);
            }
        }
        if t < k {
            out[t] = likelihood[0] - likelihood[1];
        }
        let peak = curr.into_iter().fold(LOW, f32::max);
        beta = curr.map(|v| v - peak);
    }
}

/// Three streams of K+4 soft values. Accept only nonzero CRC-24A-valid output.
pub fn turbo(d: &[f32], k: usize, f1: usize, f2: usize, iters: usize) -> Option<Vec<u8>> {
    if !(1..=6144).contains(&k) || d.len() != 3 * (k + 4) {
        return None;
    }
    let (d0, tail) = d.split_at(k + 4);
    let (d1, d2) = tail.split_at(k + 4);
    let perm: Vec<_> = (0..k)
        .map(|i| (f1 % k * i + (f2 % k * i % k) * i) % k)
        .collect();
    let mut s1 = vec![0.; k + 3];
    let mut s2 = vec![0.; k + 3];
    let mut p1 = d1[..k].to_vec();
    let mut p2 = d2[..k].to_vec();
    s1[k..].copy_from_slice(&[d0[k], d2[k], d1[k + 1]]);
    s2[k..].copy_from_slice(&[d0[k + 2], d2[k + 2], d1[k + 3]]);
    p1.extend([d1[k], d0[k + 1], d2[k + 1]]);
    p2.extend([d1[k + 2], d0[k + 3], d2[k + 3]]);
    let mut extrinsic = vec![0.; k];
    let mut out = vec![0; k];
    let mut ll = vec![0.; k];
    let mut alpha = vec![[0.; 8]; k + 4];
    for _ in 0..iters {
        for i in 0..k {
            s1[i] = d0[i] + extrinsic[i];
        }
        bcjr(&s1, &p1, &mut ll, &mut alpha);
        for (i, &p) in perm.iter().enumerate() {
            s2[i] = d0[p] + (ll[p] - s1[p]);
        }
        bcjr(&s2, &p2, &mut ll, &mut alpha);
        for (i, &p) in perm.iter().enumerate() {
            extrinsic[p] = ll[i] - s2[i];
            out[p] = (ll[i] < 0.) as u8;
        }
        if out.contains(&1) && crc(&out, 0x1864cfb, 24) == 0 {
            return Some(out);
        }
    }
    None
}
