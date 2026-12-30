//! Type0-PDCCH and PDSCH (TS 38.211, 38.213 §13, 38.214 §5.1).
// Port of type0.py and pdsch.py, Copyright (C) 2026 Keven Crick, GPL-3.0-only.
use super::*;
use tables::*;

struct Layout {
    rb: usize,
    ns: usize,
    first: usize,
    k0: i32,
    slot: usize,
    odd: usize,
}

fn layout(m: &Mib, scs: usize) -> Result<Layout, &'static str> {
    if m.spacing * 1000 != scs {
        return Err("mixed common/SSB subcarrier spacing not supported");
    }
    let table = if scs == 30000 { T134 } else { T131 };
    let &(rb, ns, off) = table.get(m.coreset).ok_or("reserved CORESET")?;
    // Table 13-11. The second field is twice M.
    let (o, twice, first) = [
        (0, 2, 0),
        (0, 1, 3),
        (2, 2, 0),
        (2, 1, 3),
        (5, 2, 0),
        (5, 1, 3),
        (7, 2, 0),
        (7, 1, 3),
        (0, 4, 0),
        (5, 4, 0),
        (0, 2, 1),
        (0, 2, 2),
        (2, 2, 1),
        (2, 2, 2),
        (5, 2, 1),
        (5, 2, 2),
    ][m.search];
    let first = if first == 3 { m.beam % 2 * ns } else { first };
    let factor = scs / 15000;
    let n = o * factor + m.beam * twice / 2;
    if !m.k.is_multiple_of(factor) {
        return Err("control region not aligned to subcarrier spacing");
    }
    Ok(Layout {
        rb,
        ns,
        first,
        k0: -((120 + m.k / factor + off * 12) as i32),
        slot: n % (10 * factor),
        odd: n / (10 * factor) % 2,
    })
}
fn frame_start(r: &Radio, blocks: &[&Mib]) -> f64 {
    let mut starts: Vec<_> = blocks
        .iter()
        .map(|m| {
            let l = [2, 8, 16, 22, 30, 36, 44, 50][m.beam];
            let delay = (l / 14) as f64 * 15. / r.scs as f64 + r.useful(l % 14);
            (m.t - delay - (m.sfn % 2) as f64 * 0.01).rem_euclid(0.02)
        })
        .collect();
    let origin = starts[0];
    for t in &mut starts {
        *t = (*t - origin + 0.01).rem_euclid(0.02) - 0.01;
    }
    origin + median(&mut starts)
}

struct Slot<'a> {
    y: &'a [C],
    t: f64,
    lay: &'a Layout,
    pci: usize,
    slot: usize,
}
impl Slot<'_> {
    fn refs(&self, l: usize, n: usize) -> Vec<C> {
        // Carry out the seed multiplication in u64 on 32-bit WASM.
        let seed =
            ((((14 * self.slot + l + 1) * (2 * self.pci + 1)) as u64) << 17) + 2 * self.pci as u64;
        qpsk((seed & 0x7fffffff) as usize, n)
    }

    fn control(&self, r: &mut Radio) -> Option<Option<Dci>> {
        let Layout {
            rb, ns, first, k0, ..
        } = *self.lay;
        let mut grid = vec![];
        for l in first..first + ns {
            let mut g = r.symbol(self.y, self.t, l, k0, 12 * rb)?;
            for (j, w) in self.refs(l, 3 * rb).iter().enumerate() {
                g[j * 4 + 1] *= w.conj();
            }
            grid.push(g);
        }
        let n = rb * ns / 6;
        let mut elements = vec![];
        for i in 0..n {
            let bundle = (i % 2 * (n / 2) + i / 2 + self.pci) % n;
            let mut freq = vec![];
            let mut p = vec![];
            let mut data = vec![];
            for reg in 6 * bundle..6 * bundle + 6 {
                let start = reg / ns * 12;
                let s = reg % ns;
                for (k, &x) in grid[s].iter().enumerate().skip(start).take(12) {
                    if k % 4 == 1 {
                        if x != C::ZERO {
                            freq.push(k % (12 * 6 / ns));
                            p.push(x);
                        }
                    } else {
                        data.push((s * 12 * rb + k, x));
                    }
                }
            }
            if p.len() >= 6 {
                let h = Wiener::new(&freq, 72 / ns, r.scs, 1., 1.).fit(&p);
                let (power, residual) = noise(&p, &freq, &h);
                let scale = 2. * 2f64.sqrt() / residual.max(0.1 * power);
                for (idx, x) in &mut data {
                    *x *= h[*idx % (72 / ns)].conj() * scale;
                }
            } else {
                for (_, x) in &mut data {
                    *x = C::ZERO;
                }
            }
            elements.push(data);
        }
        let sq = gold(self.pci, 108 * 16);
        let bits = (rb * (rb + 1) / 2).next_power_of_two().ilog2() as usize;
        for al in [4, 8, 16] {
            for group in elements.chunks_exact(al) {
                let mut data: Vec<_> = group.iter().flatten().copied().collect();
                data.sort_unstable_by_key(|x| x.0);
                let llr: Vec<_> = data
                    .into_iter()
                    .flat_map(|(_, x)| [x.re, x.im])
                    .zip(&sq)
                    .map(|(x, &b)| x * sign(b))
                    .collect();
                if let Some(b) = fec::polar(&llr, bits + 28 + 24, true) {
                    return Some(Some(Dci::new(&b, rb)));
                }
            }
        }
        Some(None)
    }

    fn demod(&self, r: &mut Radio, d: &Dci, a: &Allocation) -> Option<Vec<f64>> {
        let start = self.lay.k0 + (12 * d.first) as i32;
        let n = 12 * d.rbs;
        let mut p = vec![];
        let mut freq = vec![];
        let mut symbols = vec![];
        for &l in &a.dmrs {
            let Some(g) = r.symbol(self.y, self.t, l, start, n) else {
                continue;
            };
            let refs = self.refs(l, 6 * self.lay.rb);
            for k in (0..n).step_by(2) {
                if g[k] != C::ZERO {
                    p.push(g[k] * refs[6 * d.first + k / 2].conj());
                    freq.push(k);
                    symbols.push(l);
                }
            }
        }
        if p.len() < 24 {
            return None;
        }
        let w = Wiener::new(&freq, n, r.scs, 1.5, 2.);
        let mut best = (f64::NEG_INFINITY, 0., vec![], 0.);
        for step in -6..=6 {
            let f = step as f64 * 0.05;
            let y: Vec<_> = p
                .iter()
                .zip(&symbols)
                .map(|(&x, &l)| x * C::from_polar(1., -f * (l as f64 - 7.)))
                .collect();
            let h = w.fit(&y);
            let energy = freq.iter().map(|&k| h[k].norm_sqr()).sum();
            if energy > best.0 {
                let (power, residual) = noise(&y, &freq, &h);
                best = (energy, f, h, residual.max(0.1 * power));
            }
        }
        let (_, f, h, nv) = best;
        let mut llr = vec![];
        for &l in &a.data {
            if let Some(g) = r.symbol(self.y, self.t, l, start, n) {
                let scale = C::from_polar(2. * 2f64.sqrt() / nv, -f * (l as f64 - 7.));
                for (x, c) in g.iter().zip(&h) {
                    let z = x * scale * c.conj();
                    llr.extend([z.re, z.im]);
                }
            } else {
                llr.resize(llr.len() + 2 * n, 0.);
            }
        }
        let mask = gold((65535 << 15) + self.pci, llr.len());
        for (x, b) in llr.iter_mut().zip(mask) {
            *x *= sign(b);
        }
        Some(llr)
    }
}

fn noise(p: &[C], freq: &[usize], h: &[C]) -> (f64, f64) {
    let power = p.iter().map(C::norm_sqr).sum::<f64>() / p.len() as f64;
    let residual = p
        .iter()
        .zip(freq)
        .map(|(&x, &k)| (x - h[k]).norm_sqr())
        .sum::<f64>()
        / p.len() as f64;
    (power, residual)
}

struct Dci {
    first: usize,
    rbs: usize,
    time: usize,
    mcs: usize,
    rv: usize,
    interleaved: bool,
    details: Value,
}
impl Dci {
    fn new(bits: &[u8], rb: usize) -> Self {
        let (field, b) = bits.split_at(bits.len() - 28);
        let riv = val(field);
        let mut first = riv % rb;
        let mut rbs = riv / rb + 1;
        if first + rbs > rb {
            rbs = rb + 2 - rbs;
            first = rb - 1 - first;
        }
        let time = val(&b[..4]);
        let mcs = val(&b[5..10]);
        let rv = val(&b[10..12]);
        let details = json!({"riv":riv,"first_rb":first,"rbs":rbs,"time":time,"interleaved":b[4],"mcs":mcs,"rv":rv,"si":b[12],"reserved":val(&b[13..])});
        Self {
            first,
            rbs,
            time,
            mcs,
            rv,
            interleaved: b[4] != 0,
            details,
        }
    }
    fn alloc(&self, pos: usize, rb: usize) -> Result<Allocation, &'static str> {
        if self.interleaved {
            return Err("interleaved VRB-to-PRB not supported");
        }
        if self.time >= 5 || self.mcs >= MCS.len() || self.rbs == 0 || self.first + self.rbs > rb {
            return Err("unsupported PDSCH allocation");
        }
        let end = [14, 12, 11, 9, 7][self.time];
        let mut dmrs = vec![pos];
        match end {
            14 => dmrs.extend([7, 11]),
            11 | 12 => dmrs.extend([6, 9]),
            9 => dmrs.push(7),
            _ => {}
        }
        let data: Vec<_> = (pos..end).filter(|l| !dmrs.contains(l)).collect();
        let n = (12 * data.len()).min(156) * self.rbs * MCS[self.mcs] / 512;
        let q = n.ilog2().saturating_sub(6).max(3);
        let n = (n >> q << q).max(24);
        let tbs = *TBS
            .iter()
            .find(|&&t| t >= n)
            .ok_or("unsupported transport block size")?;
        Ok(Allocation { dmrs, data, tbs })
    }
}
struct Allocation {
    dmrs: Vec<usize>,
    data: Vec<usize>,
    tbs: usize,
}

pub(super) fn cells(bytes: &[u8]) -> Result<Vec<Value>, &'static str> {
    let decoded = obs_core::cell::nr_sib1(bytes).map_err(|_| "invalid SIB1 header")?;
    let mut out: Vec<Value> = vec![];
    for entry in decoded["network"].as_array().ok_or("no PLMN")? {
        let optional = |flag: &str, key: &str| {
            if entry[flag] == true {
                entry[key].clone()
            } else {
                Value::Null
            }
        };
        let mut cell = json!({"trackingAreaCode":optional("has_tac","tac"),"ranac":optional("has_ranac","ranac"),"cellIdentity":entry["nr_cell_id"],"cellReservedForOperatorUse":entry["plmn"]["reserved"]});
        let id = entry["plmn"]["str"].clone();
        if let Some(last) = out.last_mut().filter(|x| {
            [
                "trackingAreaCode",
                "ranac",
                "cellIdentity",
                "cellReservedForOperatorUse",
            ]
            .iter()
            .all(|&k| x[k] == cell[k])
        }) {
            last["plmn"].as_array_mut().unwrap().push(id);
        } else {
            cell["plmn"] = json!([id]);
            out.push(cell);
        }
    }
    if decoded["extension_present"] == true
        && let Some(last) = out.last_mut()
    {
        last["extension_present"] = json!(true);
    }
    Ok(out)
}

pub fn read(
    r: &mut Radio,
    spectra: &[Vec<C>],
    times: &[f64],
    blocks: &[&Mib],
    m: &Mib,
) -> Result<Value, &'static str> {
    let lay = layout(m, r.scs)?;
    let origin = frame_start(r, blocks) + lay.odd as f64 * 0.01;
    let per = 10 * (r.scs / 15000);
    let (mut looks, mut seen) = (0, 0);
    let mut last = None;
    let mut total = vec![];
    let mut tbs = 0;
    for (z, &time) in spectra.iter().zip(times) {
        let mut signal = None;
        for s in lay.slot..=lay.slot + 1 {
            let t =
                (origin + s as f64 * 15. / r.scs as f64 - time + 0.002).rem_euclid(0.02) - 0.002;
            if t > 16000. / r.fs || t < -0.001 {
                continue;
            }
            let y = signal.get_or_insert_with(|| r.baseband(z, 1024));
            let slot = Slot {
                y,
                t,
                lay: &lay,
                pci: m.pci,
                slot: s % per,
            };
            let Some(hit) = slot.control(r) else { continue };
            looks += 1;
            let Some(d) = hit else { continue };
            seen += 1;
            last = Some(d.details.clone());
            let a = d.alloc(m.pos, lay.rb)?;
            let Some(llr) = slot.demod(r, &d, &a) else {
                continue;
            };
            if tbs != a.tbs {
                total.clear();
                tbs = a.tbs;
            }
            fec::combine(&mut total, &llr, tbs, d.rv);
            if let Some(bytes) = fec::ldpc(&total, tbs) {
                let hex: String = bytes.iter().map(|x| format!("{x:02x}")).collect();
                let cells = cells(&bytes)?;
                return Ok(
                    json!({"looks":looks,"control_messages":seen,"dci":last,"tbs":tbs,"hex":hex,"cells":cells}),
                );
            }
        }
    }
    Ok(json!({"looks":looks,"control_messages":seen,"dci":last,"hex":null}))
}
