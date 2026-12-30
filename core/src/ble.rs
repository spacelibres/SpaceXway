//! Receive-only LE broadcast statistics. No addresses leave the decoder.
use crate::capture::snapshots;
use num_complex::Complex32 as C;
use serde_json::{Value, json};
use std::f32::consts::{PI, TAU};

type Tally = Vec<(String, usize)>;
fn add(t: &mut Tally, v: &[u8]) {
    let id = format!("{:04X}", u16::from_le_bytes([v[0], v[1]]));
    if let Some(p) = t.iter_mut().find(|p| p.0 == id) {
        p.1 += 1
    } else if t.len() < 64 {
        t.push((id, 1))
    }
}
fn makers(mut v: &[u8], co: &mut Tally, sv: &mut Tally) {
    while v.len() >= 2 {
        let n = v[0] as usize;
        if n == 0 || n >= v.len() {
            break;
        }
        let data = &v[2..=n];
        match v[1] {
            255 if data.len() >= 2 => add(co, data),
            22 if data.len() >= 2 => add(sv, data),
            2 | 3 => {
                for q in data.as_chunks::<2>().0 {
                    add(sv, q)
                }
            }
            _ => {}
        }
        v = &v[n + 1..];
    }
}
fn packet(
    e: &[f32],
    start: usize,
    m: f32,
    wh: &[bool],
    co: &mut Tally,
    sv: &mut Tally,
) -> Option<(usize, usize)> {
    for b in start - 3..=start + 3 {
        if b + 256 >= e.len() {
            break;
        }
        let bit = |n: usize| u32::from((e[b + 16 * n] > m) ^ wh[n]);
        let byte = |at: usize| (0..8).fold(0u8, |v, i| v | ((bit(at + i) as u8) << i));
        let len = byte(8) as usize;
        let n = 16 + len * 8;
        if len < 6 || b + (n + 24) * 16 >= e.len() {
            continue;
        }
        let mut crc = 0x555555u32;
        for j in 0..n {
            let feedback = crc >> 23 ^ bit(j);
            crc = (crc << 1 & 0xffffff) ^ if feedback != 0 { 0x65b } else { 0 };
        }
        if (n..n + 24).fold(0, |v, i| v << 1 | bit(i)) != crc {
            continue;
        }
        let kind = (byte(0) & 15) as usize;
        if matches!(kind, 0 | 2 | 4 | 6) {
            let payload = (6..len).map(|i| byte(16 + 8 * i)).collect::<Vec<_>>();
            makers(&payload, co, sv);
        }
        return Some((kind, len));
    }
    None
}
pub fn decode(data: &[u8], lo: u16, ch: u8) -> Result<Value, String> {
    if !(37..=39).contains(&ch) {
        return Err("channel 37..39".into());
    }
    let frames = snapshots(data, lo, 400)?;
    let freq = [2402, 2426, 2480][(ch - 37) as usize];
    let delta = C::from_polar(1., -TAU * (freq as f32 - lo as f32) / 16.);
    let seq: Vec<f32> = (0..40)
        .map(|j| {
            if (0x8e89bed6aau64 >> j) & 1 == 1 {
                1.
            } else {
                -1.
            }
        })
        .collect();
    let st = seq.iter().sum::<f32>();
    let mut reg = 1u8 | (ch.reverse_bits() >> 1);
    let wh = (0..2100)
        .map(|_| {
            let x = reg >> 6 & 1;
            reg = (reg << 1) ^ (x * 17);
            x != 0
        })
        .collect::<Vec<_>>();
    let mut taps = (-16..=16)
        .map(|j| {
            let x = j as f32 * TAU * 0.7 / 16.;
            if j == 0 {
                1.
            } else {
                x.sin() / x * (0.54 + 0.46 * (PI * j as f32 / 17.).cos())
            }
        })
        .collect::<Vec<_>>();
    let sum = taps.iter().sum::<f32>();
    for t in &mut taps {
        *t /= sum;
    }
    let (mut sync, mut good, mut types, mut co, mut sv) = (0, 0, [0; 16], vec![], vec![]);
    for f in &frames {
        let mut z = f.signal(16380);
        let mut r = C::new(1., 0.);
        for (k, a) in z.iter_mut().enumerate() {
            *a *= r;
            r *= delta;
            if k % 256 == 0 {
                r /= r.norm()
            }
        }
        let mut y = vec![C::default(); z.len()];
        for (k, window) in z.windows(33).enumerate() {
            y[k + 16] = window.iter().zip(&taps).map(|(z, t)| z * t).sum();
        }
        let d = y
            .iter()
            .zip(&y[8..])
            .map(|(a, b)| (b * a.conj()).arg())
            .collect::<Vec<_>>();
        let mut e = vec![0.; d.len()];
        for k in 4..d.len() - 4 {
            e[k] = d[k - 4..k + 4].iter().sum::<f32>() / 8.;
        }
        let score = |k: usize| {
            let (mut c, mut m, mut q) = (0., 0., 0.);
            for j in 0..40 {
                let v = e[k + 16 * j];
                c += v * seq[j];
                m += v;
                q += v * v
            }
            m /= 40.;
            (
                (c - m * st) / (40. * ((q / 40. - m * m).max(0.) + 1e-9).sqrt()),
                m,
            )
        };
        let mut k = 0;
        while k + 896 < e.len() {
            let (mut best, mut m) = score(k);
            if best < 0.8 {
                k += 1;
                continue;
            }
            let mut at = k;
            for j in k + 1..(k + 16).min(e.len() - 896) {
                let (s, v) = score(j);
                if s > best {
                    best = s;
                    m = v;
                    at = j
                }
            }
            sync += 1;
            if let Some((tp, len)) = packet(&e, at + 640, m, &wh, &mut co, &mut sv) {
                good += 1;
                types[tp] += 1;
                k = at + 16 * (64 + 8 * len) + 1
            } else {
                k = at + 641
            }
        }
    }
    let mut counts = json!({});
    for (i, key) in [
        "ADV_IND",
        "ADV_DIRECT_IND",
        "ADV_NONCONN_IND",
        "SCAN_REQ",
        "SCAN_RSP",
        "CONNECT_IND",
        "ADV_SCAN_IND",
        "ADV_EXT_IND",
    ]
    .iter()
    .enumerate()
    {
        if types[i] > 0 {
            counts[key] = json!(types[i]);
        }
    }
    let last = frames.last().unwrap();
    Ok(
        json!({"mode":"ble","channel":ch,"rf_mhz":freq,"gain":last.gain,"snapshots":frames.len(),"listen_ms":(frames.len() as f64*16380./1600.).round_ties_even()/10.,"span_s":((last.cycles-frames[0].cycles) as f64/1.6e6).round_ties_even()/100.,"sync":sync,"crc_ok":good,"types":counts,"companies":co,"services":sv}),
    )
}
