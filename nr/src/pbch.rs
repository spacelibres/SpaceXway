//! Synchronization block, PBCH and MIB (TS 38.211 §7, TS 38.212 §7.1).
use super::*;
use std::collections::HashMap;
pub struct Mib {
    pub pci: usize,
    pub beam: usize,
    pub sfn: usize,
    pub spacing: usize,
    pub k: usize,
    pub pos: usize,
    pub coreset: usize,
    pub search: usize,
    pub snr: f64,
    pub t: f64,
    pub details: Value,
}

fn parse(mut word: Vec<u8>, pci: usize, beam: usize, snr: f64, t: f64) -> Mib {
    const POS: [usize; 32] = [
        1, 16, 23, 18, 17, 8, 30, 4, 9, 11, 12, 13, 14, 15, 19, 20, 21, 22, 25, 26, 27, 28, 29, 31,
        10, 6, 24, 7, 0, 5, 3, 2,
    ];
    let mut j = 29 * (2 * word[6] + word[24]) as usize;
    let mask = gold(pci, 116);
    for (i, x) in word.iter_mut().enumerate() {
        if ![6, 24, 0].contains(&i) {
            *x ^= mask[j];
            j += 1;
        }
    }
    let p = POS.map(|i| word[i]);
    let sfn = val(&p[1..7]) * 16 + val(&p[24..28]);
    let spacing = if p[7] == 1 { 30 } else { 15 };
    let k = p[29] as usize * 16 + val(&p[8..12]);
    let pos = 2 + p[12] as usize;
    let coreset = val(&p[13..17]);
    let search = val(&p[17..21]);
    let details = json!({"sfn":sfn,"i_SSB":beam,"subCarrierSpacingCommon_khz":spacing,"k_ssb":k,"dmrs_TypeA_Position":pos,"controlResourceSetZero":coreset,"searchSpaceZero":search,"cellBarred":p[21]==0,"mib_hex":format!("{:06x}",val(&p[..24]))});
    Mib {
        pci,
        beam,
        sfn,
        spacing,
        k,
        pos,
        coreset,
        search,
        snr,
        t,
        details,
    }
}

#[derive(Default)]
pub struct Receiver {
    filters: HashMap<(usize, usize), Wiener>,
}
impl Receiver {
    pub fn read(&mut self, g: &[Vec<C>], pci: usize, scs: usize, t: f64) -> Option<Mib> {
        let mut pilot = vec![];
        let mut data = vec![];
        for (l, row) in g.iter().enumerate().skip(1) {
            for (k, &x) in row.iter().enumerate() {
                if l == 2 && (48..192).contains(&k) {
                    continue;
                }
                if k % 4 == pci % 4 {
                    pilot.push((l, k, x));
                } else {
                    data.push((l, k, x));
                }
            }
        }
        let mut freq: Vec<_> = pilot.iter().map(|x| x.1).collect();
        freq.extend(56..183);
        let mut seed = [0; 7];
        seed[0] = 1;
        let a = sequence(seed, 4);
        let b = sequence(seed, 1);
        let q = pci / 3;
        let sss: Vec<_> = (0..127)
            .map(|n| {
                g[2][56 + n]
                    * a[(n + 15 * (q / 112) + 5 * (pci % 3)) % 127]
                    * b[(n + q % 112) % 127]
            })
            .collect();
        let references = |i: usize| {
            let seed = (((i + 1) * (pci / 4 + 1)) << 11) + ((i + 1) << 6) + pci % 4;
            let mut p: Vec<_> = pilot
                .iter()
                .zip(qpsk(seed, 144))
                .map(|(x, w)| x.2 * w.conj())
                .collect();
            p.extend_from_slice(&sss);
            p
        };
        let power = references(0).iter().map(C::norm_sqr).sum::<f64>() / 271.;
        if power <= 0. {
            return None;
        }
        let estimate = |w: &Wiener, p: &[C]| {
            let mut best = (f64::NEG_INFINITY, 0., vec![]);
            for step in -3..=3 {
                let f = step as f64 * 0.07;
                let mut y = p.to_vec();
                for (v, &(l, _, _)) in y.iter_mut().zip(&pilot) {
                    *v *= C::from_polar(1., -f * (l as f64 - 2.));
                }
                let h = w.fit(&y);
                let energy = h.iter().map(C::norm_sqr).sum::<f64>();
                if energy > best.0 {
                    best = (energy, f, h);
                }
            }
            best
        };
        let mut beam = 0;
        let mut max = f64::NEG_INFINITY;
        for width in [10, 4, 15] {
            let w = self
                .filters
                .entry((pci % 4, width))
                .or_insert_with(|| Wiener::new(&freq, 240, scs, width as f64 / 10., 2.));
            if width == 10 {
                for i in 0..8 {
                    let score = estimate(w, &references(i)).0;
                    if score > max {
                        max = score;
                        beam = i;
                    }
                }

                continue;
            }
            let p = references(beam);
            let (_, f, h) = estimate(w, &p);
            let channel = |l: usize, k: usize| h[k] * C::from_polar(1., f * (l as f64 - 2.));
            let nv = (pilot
                .iter()
                .zip(&p)
                .map(|(&(l, k, _), &x)| (x - channel(l, k)).norm_sqr())
                .sum::<f64>()
                / 144.)
                .max(0.1 * power);
            let idx = beam % if scs == 30000 { 8 } else { 4 };
            let mask = gold(pci, 864 * (idx + 1));
            let llr: Vec<_> = data
                .iter()
                .flat_map(|&(l, k, x)| {
                    let z = x * channel(l, k).conj() * 2. * 2f64.sqrt() / nv;
                    [z.re, z.im]
                })
                .zip(&mask[idx * 864..])
                .map(|(x, &bit)| x * sign(bit))
                .collect();
            if let Some(bits) = fec::polar(&llr, 56, false) {
                let snr = (100. * ((power - nv) / nv).max(1e-3).log10()).round_ties_even() / 10.;
                return Some(parse(bits, pci, idx, snr, t));
            }
        }
        None
    }
}
