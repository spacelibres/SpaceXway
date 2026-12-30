//! MIB correlation over all 144 headers and 1024 frame offsets.
use super::*;
pub(super) struct Pbch {
    n: i64,
    bits: [f32; 480],
}
pub(super) struct Broadcast {
    pub pb: Vec<Pbch>,
    pub sss: [f64; 336],
    pub pss: f64,
    pub pss_norm: f64,
    pub norm: f64,
}
impl Broadcast {
    pub fn new() -> Self {
        Self {
            pb: Vec::new(),
            sss: [0.; 336],
            pss: 0.,
            pss_norm: 0.,
            norm: 0.,
        }
    }
    pub fn add(&mut self, d: &Dwell, y: &[Symbol], p: &Pilots, id: usize, t: Track, noise: f64) {
        let mut chunks = y.chunk_by(|a, b| a.i == b.i);
        for rows in p.groups() {
            let Some(chunk) = chunks.find(|s| s[0].i == rows[0].y.i) else {
                break;
            };
            let h: C = rows.iter().flat_map(|r| r.values).sum::<C>() / (rows.len() * 50) as f32;
            let mut block = Pbch {
                n: 0,
                bits: [0.; 480],
            };
            let mut any = false;
            for sym in chunk {
                match sym.l {
                    5 => {
                        sym.sss(&d.ss[id % 3], h, &mut self.sss);
                        self.norm += (h.norm_sqr() * 31.) as f64 * noise;
                    }
                    6 => {
                        self.pss += (h.conj() * sym.pss(&d.roots[id % 3])).re as f64;
                        self.pss_norm += (h.norm_sqr() * 31.) as f64 * noise;
                    }
                    10..=13 => {
                        let l = sym.l - 10;
                        let mut pos = [0, 96, 192, 336][l];
                        for k in 0..72 {
                            if l < 2 && k % 3 == id % 3 {
                                continue;
                            }
                            let v = sym.g[114 + k] * h.conj() / noise as f32;
                            block.bits[pos] = v.re;
                            block.bits[pos + 1] = v.im;
                            pos += 2;
                        }
                        block.n = sym.frame(d, t);
                        any = true;
                    }
                    _ => {}
                }
            }
            if any {
                self.pb.push(block);
            }
        }
    }
    pub fn first(&self) -> i64 {
        self.pb.iter().map(|b| b.n).min().unwrap()
    }
}

fn encode(mib: usize, mask: u32) -> Vec<f32> {
    let mut bits: Vec<_> = (0..24).rev().map(|i| ((mib >> i) & 1) as u8).collect();
    let c = lte::crc(&bits, 0x1021, 16) ^ mask;
    bits.extend((0..16).rev().map(|i| ((c >> i) & 1) as u8));
    lte::encode(&bits)
}

pub(super) struct Mib {
    header: Vec<Vec<f32>>,
    mask: [usize; 120],
    order: Vec<usize>,
}
impl Mib {
    pub fn new() -> Self {
        let header = (0..144)
            .map(|h| {
                encode(
                    ((h / 24) << 21) | ((h / 3 % 8) << 18),
                    [0, 0xffff, 0x5555][h % 3],
                )
            })
            .collect();
        let mut mask = [0; 120];
        for j in 0..8 {
            for (k, sg) in encode(1 << (10 + j), 0).iter().enumerate() {
                if *sg < 0. {
                    mask[k] |= 1 << j;
                }
            }
        }
        let order = lte::conv_order(40);
        let order = (0..120).map(|j| 3 * order[j % 40] + j / 40).collect();
        Self {
            header,
            mask,
            order,
        }
    }

    pub fn decode(&self, id: usize, b: &Broadcast) -> (f64, f64, usize, usize) {
        let g = lte::gold(id as u32, 1920);
        let n0 = b.first();
        let mut scores = vec![0f32; 144 * 1024];
        let mut power = 0.;
        for pb in &b.pb {
            let d = ((pb.n - n0) % 1024) as usize;
            power += pb.bits.iter().map(|v| (v * v) as f64).sum::<f64>();
            for j in 0..4 {
                let mut w = [0.; 120];
                for (k, &v) in pb.bits.iter().enumerate() {
                    w[self.order[k % 120]] += if g[j * 480 + k] == 0 { v } else { -v };
                }
                // Each coded SFN bit is a parity of the 8 input bits. A Walsh
                // transform evaluates all 256 signed dot products together.
                for (h, row) in self.header.iter().enumerate() {
                    let mut a = [0f32; 256];
                    for k in 0..120 {
                        a[self.mask[k]] += row[k] * w[k];
                    }
                    for bit in 0..8 {
                        let len = 1 << bit;
                        for v in a.chunks_exact_mut(len * 2) {
                            let (left, right) = v.split_at_mut(len);
                            for (x, y) in left.iter_mut().zip(right) {
                                (*x, *y) = (*x + *y, *x - *y);
                            }
                        }
                    }
                    for (s, v) in a.iter().enumerate() {
                        scores[h * 1024 + ((s * 4 + j + 1024 - d) % 1024)] += v;
                    }
                }
            }
        }
        if power <= 0. {
            return (-9., -9., 0, 0);
        }
        let i = argmax(&scores);
        let best = scores[i];
        scores[i] = -9.;
        let runner = scores.into_iter().fold(-9., f32::max);
        (
            best as f64 / power.sqrt(),
            runner as f64 / power.sqrt(),
            i / 1024,
            i % 1024,
        )
    }
}
