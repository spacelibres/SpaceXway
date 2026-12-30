use obs_satellite::{Controls, decode, decode_with};
use serde_json::Value;

fn sample() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../samples/d2c_1997.bin"
    ))
    .unwrap()
}
fn cell(v: &Value, pci: usize) -> &Value {
    v["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["pci"] == pci)
        .unwrap()
}

// Reference fields from c6_live_det on the checked-in synthetic recording.
// Include the generator's independent measurement tolerances from check_decoders.py.
#[test]
fn satellite_dwell() {
    let data = sample();
    let a = decode(&data, 2.5, 1992.5).unwrap();
    let schedule = obs_core::schedule::plan(&data, &a, 2.5, 1992.5).unwrap();
    assert_eq!(schedule.pci, 211);
    assert_eq!(schedule.timing, [6400014, 10268, 1312334, 0]);
    let [t, frac, phi, _] = schedule.timing.map(u64::from);
    assert_eq!(
        schedule.hits((300..500).map(|k| k * t + ((k * frac) >> 16) + phi)),
        [200, 0, 200]
    );
    assert_eq!(a["snapshots"], 300);
    assert_eq!(a["usable"], 300);
    assert_eq!(a["carrier_db"], 1.731);
    assert_eq!(a["blanked_bins"], 475);
    assert_eq!(a["cells"].as_array().unwrap().len(), 3);
    let off = decode(&data, 1.5, 1992.5).unwrap();
    assert_eq!(off["cells"].as_array().unwrap().len(), 3);
    // Match the original receiver's score, control, and timing fields.
    // Leave room for FFT roundoff across instruction sets.
    for (pci, time, metrics) in [
        (87, 0.22, [6524.9, 3.4, 93.0, 90.7, 87.0, 40.6, 8.4]),
        (211, 0.26, [6683.3, 32.0, 115.7, 114.2, 98.6, 46.3, 7.9]),
        (340, 0.58, [2113.2, -0.8, 72.5, 72.6, 80.4, 38.0, 6.8]),
    ] {
        let c = cell(&a, pci);
        assert_eq!(c["utc_of_frame"], 1893456000.0 + time);
        assert_eq!(c["utc_of_doppler"], 1893456005.428);
        assert!(c["on"].is_null() && c["off"].is_null());
        for (key, expected) in [
            "crs_z",
            "crs_other_ids",
            "pss_sigma",
            "sss_sigma",
            "mib_sigma",
            "mib_runner",
            "mib_wrong_id",
        ]
        .into_iter()
        .zip(metrics)
        {
            assert!(
                (c[key].as_f64().unwrap() - expected).abs() < 0.21,
                "PCI {pci}, {key} = {}",
                c[key]
            );
        }
    }
    for (pci, sib1, start, sfn, pbch, dop, drift, tau) in [
        (
            87,
            "40400403000215f97028218010828000000000000000",
            12,
            122,
            33,
            -820.,
            6.,
            6840.,
        ),
        (
            211,
            "40400403000115f97018218010828000000000000000",
            6,
            126,
            33,
            640.,
            -9.,
            3210.,
        ),
        (
            340,
            "40400403000115faf018218010828000000000000000",
            0,
            158,
            32,
            1210.,
            12.,
            9170.,
        ),
    ] {
        let c = cell(&a, pci);
        let wrong = cell(&off, pci);
        assert_eq!(c["sib1_hex"], sib1);
        assert_eq!(c["sib1_rb_start"], start);
        assert_eq!(c["sib1_tbs"], 176);
        assert_eq!(c["dci_1a_confirmed"], true);
        assert_eq!(c["rb"], 25);
        assert_eq!(c["ports"], 1);
        assert_eq!(c["frame_number"], sfn);
        assert_eq!(c["pbch"], pbch);
        assert_eq!(c["sss_rank"], 1);
        assert!(c["sib2_hex"].is_null() && c["sib3_hex"].is_null());
        let f = c["doppler_hz"].as_f64().unwrap();
        let dt = c["utc_of_doppler"].as_f64().unwrap() - 1893456005.;
        assert!((f - dop - drift * dt).abs() <= 10.);
        assert!((c["drift_hz_s"].as_f64().unwrap() - drift).abs() <= 10.);
        assert!((wrong["drift_hz_s"].as_f64().unwrap() - drift).abs() <= 10.);
        assert!((wrong["doppler_hz"].as_f64().unwrap() - f + 1992.5).abs() <= 20.);
        assert!((c["delay_us"].as_f64().unwrap() - tau).abs() < 0.5);
    }
}

#[test]
fn negative_controls() {
    let mut data = sample();
    for c in [
        Controls {
            rnti: 0xfffe,
            ..Default::default()
        },
        Controls {
            id_offset: 1,
            ..Default::default()
        },
        Controls {
            odd: true,
            ..Default::default()
        },
    ] {
        let v = decode_with(&data, 2.5, 1992.5, c).unwrap();
        let cells = v["cells"].as_array().unwrap();
        assert_eq!(cells.len(), 3);
        assert!(
            cells
                .iter()
                .all(|x| x["sib1_hex"].is_null() && x["dci_1a_confirmed"] == false)
        );
    }
    // Jitter snapshot start cycles across a full LTE radio frame. Refresh CRC
    // so the receiver reaches its detector instead of failing in the reader.
    let mut seed = 1u32;
    for record in data.as_chunks_mut::<16449>().0 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let cycles = u64::from_le_bytes(record[21..29].try_into().unwrap());
        record[21..29].copy_from_slice(&(cycles + u64::from(seed % 1600000)).to_le_bytes());
        let crc = crc32fast::hash(&record[13..16445]);
        record[16445..].copy_from_slice(&crc.to_le_bytes());
    }
    assert_eq!(
        decode(&data, 2.5, 1992.5).unwrap()["cells"],
        serde_json::json!([])
    );
}

#[test]
fn reject_invalid_input() {
    assert!(decode(&[], 2.5, 1992.5).is_err());
    assert!(decode(&[], 2.5, 1500.).is_err());
    assert!(decode(&[], f64::NAN, 1992.5).is_err());
    let data = sample();
    assert!(decode(&data[..59 * 16449], 2.5, 1992.5).is_err());
    assert!(decode(&data, 2.5, 1855.).is_err());
}
