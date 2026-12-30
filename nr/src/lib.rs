//! Offline receive-only NR broadcast decoder. Port of decoders/nr,
//! Copyright (C) 2026 Keven Crick, GPL-3.0-only.
use num_complex::Complex64 as C;
use serde_json::{Value, json};
use std::f64::consts::TAU;
mod dsp;
mod fec;
mod pbch;
mod sib;
mod tables;
use dsp::*;
use pbch::Mib;
fn cis(turns: f64) -> C {
    C::from_polar(1., TAU * turns)
}
fn val(bits: &[u8]) -> usize {
    bits.iter().fold(0, |r, &x| r * 2 + x as usize)
}

/// Decode PBCH, SI-RNTI control and SIB1 for the requested PCIs at one carrier.
pub fn decode(data: &[u8], mhz: f64, scs: u16, pcis: &[u16], ppm: f64) -> Result<Value, String> {
    if ![15, 30].contains(&scs)
        || pcis.is_empty()
        || pcis.iter().any(|&p| p > 1007)
        || !ppm.is_finite()
        || ppm.abs() >= 1e6
        || !mhz.is_finite()
        || mhz <= 0.
    {
        return Err("invalid NR parameters".into());
    }
    let frames = obs_core::capture::frames(data)?;
    let lo = frames[0].mhz;
    let rate = frames[0].rate;
    let fs = match rate {
        0 => 80e6,
        1 => 40e6,
        6 => 16e6,
        _ => return Err("unsupported rate".into()),
    };
    if frames.iter().any(|f| {
        f.mhz != lo || f.rate != rate || f.format != 4 || f.samples != 16380 || f.iq.len() != 16380
    }) {
        return Err("unsupported frame format".into());
    }
    let times: Vec<_> = frames
        .iter()
        .map(|f| f.cycles as f64 / 160e6 / (1. + ppm * 1e-6))
        .collect();
    let fc = mhz * 1e6;
    let offset = fc * (1. - ppm * 1e-6) - lo as f64 * 1e6;
    if offset.abs() + 120000. * scs as f64 > fs / 2. {
        return Err("block outside recording".into());
    }
    let mut r = Radio {
        scs: scs as usize * 1000,
        fc,
        fs,
        offset,
        fft: rustfft::FftPlanner::new(),
    };
    let spectra = r.spectra(&frames);
    let mut rx = pbch::Receiver::default();
    let mut rows = vec![];
    let mut ids = pcis.to_vec();
    ids.sort_unstable();
    ids.dedup();
    for (z, &t) in spectra.iter().zip(&times) {
        let y = r.baseband(z, 512);
        for u in 0..3 {
            if !ids.iter().any(|&p| p % 3 == u) {
                continue;
            }
            for at in r.peaks(&y, u as usize) {
                let Some(g) = r.grid(&y, at) else { continue };
                for &p in ids.iter().filter(|&&p| p % 3 == u) {
                    if let Some(m) =
                        rx.read(&g, p as usize, r.scs, t + at as f64 / 512. / r.scs as f64)
                    {
                        rows.push(m);
                    }
                }
            }
        }
    }
    let mut cells = vec![];
    for &pci in pcis {
        let blocks: Vec<_> = rows.iter().filter(|m| m.pci == pci as usize).collect();
        let mut cell = json!({"pci":pci,"mib_blocks":blocks.len()});
        if let Some(&m) = blocks.iter().rev().max_by(|a, b| a.snr.total_cmp(&b.snr)) {
            cell["snr_db"] = json!(m.snr);
            cell["mib"] = m.details.clone();
            cell["sib1"] = sib::read(&mut r, &spectra, &times, &blocks, m)
                .unwrap_or_else(|e| json!({"hex":null,"note":format!("not read: {e}")}));
        }
        cells.push(cell);
    }
    Ok(
        json!({"mode":"nr_mib","lo_mhz":lo,"fc_mhz":mhz,"scs_khz":scs,"snapshots":frames.len(),"cells":cells}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../../samples/nr_2140.bin");
    #[test]
    fn recording() {
        let out = decode(SAMPLE, 2141.05, 15, &[123, 124], 2.5).unwrap();
        let cells = &out["cells"];
        assert_eq!(cells[0]["mib_blocks"], 20);
        let sib = &cells[0]["sib1"];
        assert_eq!(sib["control_messages"], 1);
        assert_eq!(sib["dci"]["first_rb"], 4);
        assert_eq!(sib["dci"]["rbs"], 24);
        assert_eq!(sib["tbs"], 552);
        // The sample transmitter encodes a 109-bit header, followed by zero padding.
        assert_eq!(
            sib["hex"],
            format!("4000082002010000010010920038{}", "00".repeat(55))
        );
        assert_eq!(sib["cells"][0]["plmn"], json!(["001-01"]));
        assert_eq!(sib["cells"][0]["cellIdentity"], 4242 * 4096 + 3);
        assert_eq!(cells[1]["mib_blocks"], 0);
    }
    #[test]
    fn negative_controls() {
        let out = decode(SAMPLE, 2141.05, 15, &[126], 2.5).unwrap();
        assert_eq!(out["cells"][0]["mib_blocks"], 0); // same PSS, wrong DMRS
        assert!(decode(&SAMPLE[..SAMPLE.len() - 1], 2141.05, 15, &[123], 2.5).is_err());
        assert!(decode(SAMPLE, 2150., 15, &[123], 2.5).is_err());
        assert!(decode(SAMPLE, 2141.05, 15, &[1008], 2.5).is_err());
        assert!(fec::polar(&[0.; 864], 56, false).is_none());
        assert!(fec::polar(&[0.; 432], 61, true).is_none());
        assert!(sib::cells(&[0x40, 0, 8, 0x20, 2, 1, 0, 0]).is_err());
    }
}
