//! Wideband reference signals, propagation-delay tracking and SIB1 reception.
use super::*;
#[derive(Clone)]
struct Pilot {
    h: [Vec<C>; 2],
    count: [f64; 2],
}
type Pilots = Vec<Vec<Pilot>>;
pub(super) struct Sub {
    pub i: usize,
    pub rv: usize,
    pub syms: [Vec<C>; 14],
}
pub(super) type Channel = Vec<Vec<Vec<C>>>;
fn demod(
    z: &[Vec<C>],
    us: &[f64],
    lo: u16,
    c: &Cell,
    opt: TowerOptions,
    all: bool,
) -> (Pilots, Vec<Sub>) {
    let n = c.rb() * 12;
    let mut pil = vec![
        vec![
            Pilot {
                h: std::array::from_fn(|_| vec![C::ZERO; n / 6]),
                count: [0.; 2]
            };
            z.len()
        ];
        c.ports
    ];
    let mut subs = vec![];
    let mut seen = 0;
    // At 16 MS/s a 3200-point FFT has exactly three bins per LTE subcarrier.
    let fft = FftPlanner::new().plan_fft_forward(3200);
    let mut row = vec![C::ZERO; 3200];
    let mut work = vec![C::ZERO; fft.get_inplace_scratch_len()];
    let w = -((c.fc - lo as f64) * 1e6 - c.ppm * c.fc) / 16e6;
    let mix: Vec<_> = (0..16380).map(|j| phase(w * j as f64)).collect();
    for (i, x) in z.iter().enumerate() {
        let t = us[i] / (1. + c.ppm * 1e-6);
        let m0 = ((t - c.fr) / 500.).floor() as i64;
        let mut sub = None;
        for m in m0 - 1..m0 + 4 {
            let ns = m.rem_euclid(20) as usize;
            let f = c.sfn(m.div_euclid(20));
            let sib = all && ns / 2 == 5 && (f & 1) == opt.odd as i64;
            for l in 0..7 {
                let u = c.fr + 500. * m as f64 + off(l) - t;
                let j = (u * 16. - 1e-6).ceil();
                let pilot = l == 0 || l == 4 || (l == 1 && c.ports == 4);
                if !(0. ..=15313.).contains(&j) || !(pilot || sib) {
                    continue;
                }
                let j = j as usize;
                row.fill(C::ZERO);
                for k in 0..1067 {
                    row[k] = x[j + k] * mix[j + k]
                }
                fft.process_with_scratch(&mut row, &mut work);
                let v: Vec<_> = (0..n)
                    .map(|k| {
                        let b = carrier(k, n);
                        row[(3 * b).rem_euclid(3200) as usize]
                            * phase(-b as f64 * 0.015 * (j as f64 / 16. - u))
                            / 1067f32.sqrt()
                    })
                    .collect();
                if pilot {
                    let rs = refs(c.id, ns, l, c.rb());
                    for (p, pilots) in pil.iter_mut().enumerate() {
                        if (p >= 2) != (l == 1) {
                            continue;
                        }
                        let q = if p < 2 { l / 4 } else { ns % 2 };
                        let o = comb(c.id, p, q);
                        for (a, r) in rs.iter().enumerate() {
                            pilots[i].h[q][a] += v[o + 6 * a] * r.conj()
                        }
                        pilots[i].count[q] += 1.;
                    }
                }
                if sib {
                    sub.get_or_insert_with(|| Sub {
                        i,
                        rv: (f.rem_euclid(8) / 2) as usize,
                        syms: Default::default(),
                    })
                    .syms[7 * (ns - 10) + l] = v
                }
            }
        }
        if let Some(s) = sub {
            if opt.half.is_none_or(|a| seen % 2 == a) {
                subs.push(s)
            }
            seen += 1;
        }
    }
    (pil, subs)
}
fn drift(pil: &Pilots, us: &[f64]) -> f64 {
    let mut power = vec![[0f32; 160]; us.len()];
    let mut mean = 0.;
    for g in 0..160 {
        let w: Vec<_> = (0..pil[0][0].h[0].len())
            .map(|k| phase(k as f64 * 0.09 * (g as f64 * 0.05 - 3.)))
            .collect();
        for port in pil.iter().take(2) {
            for (row, p) in power.iter_mut().zip(port) {
                for h in &p.h {
                    let e = h.iter().zip(&w).map(|(x, y)| x * y).sum::<C>().norm_sqr();
                    row[g] += e;
                    mean += e as f64
                }
            }
        }
    }
    mean /= (us.len() * 160) as f64;
    let (mut best, mut offset) = (-1., 0.);
    for d in -40..=40 {
        let mut q = [0.; 160];
        let delta = d as f64 * 0.01;
        for (&t, row) in us.iter().zip(&power) {
            let s = delta * (t - us.last().unwrap() / 2.) * 1e-6 / 0.05;
            for (g, a) in q.iter_mut().enumerate() {
                let x = g as f64 + s;
                *a += if (0. ..159.).contains(&x) {
                    let j = x as usize;
                    row[j] as f64 + x.fract() * (row[j + 1] - row[j]) as f64
                } else {
                    mean
                }
            }
        }
        let score = q.into_iter().fold(0f64, f64::max);
        if score > best {
            best = score;
            offset = delta
        }
    }
    offset
}
fn solve(gram: &[Vec<D>; 2], count: [f64; 2], pw: &[f64], b: &mut [D]) {
    let n = b.len();
    let mut a: Vec<_> = gram[0]
        .iter()
        .zip(&gram[1])
        .map(|(x, y)| x * count[0] + y * count[1])
        .collect();
    for i in 0..n {
        a[i * n + i].re += 1. / pw[i]
    }
    for i in 0..n {
        for j in i + 1..n {
            let q = a[n * j + i] / a[n * i + i];
            for k in i..n {
                let v = a[n * i + k] * q;
                a[n * j + k] -= v
            }
            b[j] -= q * b[i];
        }
    }
    for i in (0..n).rev() {
        for k in i + 1..n {
            b[i] -= a[n * i + k] * b[k]
        }
        b[i] /= a[n * i + i]
    }
}
fn unit(x: D) -> D {
    if x.norm() > 0. { x / x.norm() } else { D::ONE }
}
fn dot(x: &[D], y: &[D]) -> D {
    x.iter().zip(y).map(|(a, b)| a.conj() * b).sum()
}
/// Estimate delay taps, removing the independent snapshot phases before averaging.
fn channel(c: &Cell, pil: &Pilots, mem: f64) -> Channel {
    let n = c.rb() * 12;
    let len = pil[0].len();
    let step = 0.8e6 / (n as f64 * 15000.);
    let nt = (2.2 / step).ceil() as usize;
    let basis: Vec<Vec<_>> = (0..n)
        .map(|k| {
            (0..nt)
                .map(|t| phase(-carrier(k, n) as f64 * 0.015 * (t as f64 * step - 1.)))
                .collect()
        })
        .collect();
    let mut a = vec![vec![vec![D::ZERO; nt]; len]; c.ports];
    let mut gram = vec![[vec![D::ZERO; nt * nt], vec![D::ZERO; nt * nt]]; c.ports];
    for p in 0..c.ports {
        for q in 0..2 {
            for m in 0..n / 6 {
                let b = &basis[comb(c.id, p, q) + 6 * m];
                for t in 0..nt {
                    for v in 0..nt {
                        gram[p][q][t * nt + v] += wide(b[t].conj() * b[v])
                    }
                    for i in 0..len {
                        a[p][i][t] += wide(pil[p][i].h[q][m] * b[t].conj())
                    }
                }
            }
        }
    }
    let mut pw = vec![1. / 3.; nt];
    let mut ph = vec![D::ONE; len];
    let mut taps = a.clone();
    let weight = |i: usize, j: usize, span: f64| (-(i.abs_diff(j) as f64) / span).exp();
    for rnd in 0..4 {
        for p in 0..c.ports {
            for i in 0..len {
                taps[p][i].copy_from_slice(&a[p][i]);
                solve(&gram[p], pil[p][i].count, &pw, &mut taps[p][i])
            }
        }
        let mut corr = vec![vec![D::ZERO; len]; len];
        for i in 0..len {
            for j in 0..i {
                let v = (0..c.ports)
                    .map(|p| dot(&a[p][i], &taps[p][j]) + dot(&taps[p][i], &a[p][j]))
                    .sum::<D>()
                    / 2.;
                corr[i][j] = v * weight(i, j, mem.max(6.));
                corr[j][i] = corr[i][j].conj();
            }
        }
        if rnd == 0 {
            for i in 0..len {
                ph[i] = unit(
                    (0..i)
                        .map(|j| {
                            corr[i][j] * ph[j] * (weight(i, j, mem) / weight(i, j, mem.max(6.)))
                        })
                        .sum(),
                )
            }
        }
        for _ in 0..60 {
            ph = corr
                .iter()
                .map(|row| unit(row.iter().zip(&ph).map(|(x, y)| x * y).sum()))
                .collect()
        }
        let mut power = vec![0f64; nt];
        for p in 0..c.ports {
            for (i, t) in taps[p].iter_mut().enumerate() {
                let mut count = [0.; 2];
                t.fill(D::ZERO);
                for j in 0..len {
                    let w = weight(i, j, mem);
                    if w < 1e-6 {
                        continue;
                    }
                    for (x, y) in count.iter_mut().zip(pil[p][j].count) {
                        *x += w * y
                    }
                    for k in 0..nt {
                        t[k] += w * a[p][j][k] * ph[j]
                    }
                }
                solve(&gram[p], count, &pw, t);
                for k in 0..nt {
                    power[k] += t[k].norm_sqr() / (len * c.ports) as f64
                }
            }
        }
        for k in 0..nt {
            pw[k] = power[k].max(1e-5)
        }
        for i in 0..len {
            ph[i] = unit((0..c.ports).map(|p| dot(&a[p][i], &taps[p][i])).sum())
        }
    }
    taps.iter()
        .map(|port| {
            port.iter()
                .zip(&ph)
                .map(|(t, v)| {
                    let t: Vec<_> = t.iter().map(|x| narrow(x * v.conj())).collect();
                    basis
                        .iter()
                        .map(|b| b.iter().zip(&t).map(|(x, y)| x * y).sum())
                        .collect()
                })
                .collect()
        })
        .collect()
}
pub(super) fn receive(
    frames: &[Frame],
    us: &[f64],
    lo: u16,
    c: &mut Cell,
    opt: TowerOptions,
    attempts: &mut usize,
) -> Value {
    let mut out = json!({"fc_mhz":round(c.fc,10.),"pci":c.id,"ports":c.ports,"rb":c.rb(),"bw_mhz":BW[c.m.h>>3],"mib_sigma":round(c.m.s,10.),"mib_next":round(c.m.next,10.)});
    if c.rb() < 50 || c.m.h & 4 != 0 {
        out["sib1"] = json!(if c.m.h & 4 != 0 {
            "not supported: extended PHICH"
        } else {
            "not supported: bandwidth below 10 MHz"
        });
        return out;
    }
    let mut z = flatten(frames, true);
    if let Some(mut seed) = opt.shuffle {
        for i in (1..z.len()).rev() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            z.swap(i, (seed >> 8) as usize % (i + 1))
        }
    }
    let d = drift(&demod(&z, us, lo, c, opt, false).0, us);
    c.ppm += d;
    c.fr -= us.last().unwrap() * 0.5e-6 * d;
    let (pil, subs) = demod(&z, us, lo, c, opt, true);
    let counts: Vec<_> = subs
        .iter()
        .map(|s| s.syms.iter().filter(|r| !r.is_empty()).count())
        .collect();
    out["board_s"] = json!(round(frames[0].cycles as f64 / 160e6, 1e6));
    out["frame_clock_s"] = json!(round(c.sfn(0) as f64 * 0.01 - c.fr * 1e-6, 1e6));
    out["clock_ppm"] = json!(round(c.ppm, 100.));
    out["sib1_subframes_touched"] = json!(subs.len());
    out["complete"] = json!(counts.iter().filter(|&&n| n == 14).count());
    out["equivalent"] = json!(round(counts.iter().sum::<usize>() as f64 / 14., 10.));
    out["raw_hex"] = Value::Null;
    if subs.len() < 3 {
        return out;
    }
    let initial = *attempts;
    for mem in [4., 2., 8., 3.] {
        let h = channel(c, &pil, mem);
        if let Some(msg) = control::decode(c, &subs, &h, opt, attempts, &mut out) {
            if msg.len() < 7 || msg[0] >> 6 != 1 {
                out["sib1"] = json!("other message");
                break;
            }
            out["raw_hex"] = json!(msg.iter().map(|b| format!("{b:02x}")).collect::<String>());
            if let Ok(info) = obs_core::cell::lte_sib1(&msg) {
                out["plmns"] = json!(
                    info["plmn"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p["str"].clone())
                        .collect::<Vec<_>>()
                );
                out["tac"] = info["tac"].clone();
                out["enb_id"] = info["enb_id"].clone();
                out["cell_id_hex"] = json!(format!("0x{:07x}", info["cell_id"].as_u64().unwrap()));
            }
            break;
        }
    }
    out["crc_attempts"] = json!(*attempts - initial);
    out
}
