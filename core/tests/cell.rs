use obs_core::cell::*;
#[test]
fn reference_vectors_and_all_prefixes() {
    let mut count = 0;
    for l in include_str!("../../samples/cell-vectors.txt").lines() {
        let fields = l.split('|').collect::<Vec<_>>();
        let b = hex(fields[2]).unwrap();
        let min = fields[3].parse::<usize>().unwrap();
        let nr = fields[0] == "NR";
        let parser = if nr { nr_sib1 } else { lte_sib1 };
        for n in 0..min {
            assert_eq!(parser(&b[..n]), Err(Error::Truncated), "{} {n}", fields[1]);
        }
        let q = parser(&b).unwrap();
        for n in min..=b.len() {
            assert_eq!(parser(&b[..n]).unwrap(), q);
        }
        let names = if nr {
            q["network"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["plmn"]["str"].as_str().unwrap())
                .collect::<Vec<_>>()
        } else {
            q["plmn"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["str"].as_str().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(names.join(" "), fields[4]);
        count += 1;
    }
    assert_eq!(count, 15)
}
#[test]
fn all_mib_fields() {
    for v in 0u32..16384 {
        for spare in [0, 511, 1022] {
            let data = (v << 10 | spare).to_be_bytes();
            let r = lte_mib(&data[1..], 2);
            if v >> 11 > 5 {
                assert_eq!(r, Err(Error::Format));
                continue;
            }
            let r = r.unwrap();
            assert_eq!(r["dl_bw_rb"], [6, 15, 25, 50, 75, 100][(v >> 11) as usize]);
            assert_eq!(r["phich_duration"], v >> 10 & 1);
            assert_eq!(r["phich_resource"], v >> 8 & 3);
            assert_eq!(r["sfn"], (v & 255) * 4);
            assert_eq!(r["spare"], spare);
        }
    }
    for ports in 0..=255 {
        assert_eq!(
            lte_mib(&[0x62, 0, 0], ports).is_ok(),
            matches!(ports, 1 | 2 | 4)
        )
    }
}
#[test]
fn release_13_extensions() {
    for (tail, status) in [
        ("c100", Ok(true)),
        ("e280", Ok(true)),
        ("d1a0", Ok(true)),
        ("c920", Ok(true)),
        ("c7d0", Ok(true)),
        ("fed7a0", Ok(true)),
        ("c160", Ok(false)),
        ("c101", Err(Error::Padding)),
        ("d9a5", Err(Error::Truncated)),
        ("e7ea", Err(Error::Truncated)),
    ] {
        let b = hex(&format!(
            "48400403000101092078213010828303c07004f71241{tail}"
        ))
        .unwrap();
        assert_eq!(lte_sib1(&b).map(|v| v["complete"] == true), status);
    }
    assert_eq!(lookup("001-01"), Some("Test network"));
    assert_eq!(lookup("001-001"), None);
}
