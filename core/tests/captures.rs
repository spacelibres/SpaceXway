use obs_core::capture::frames;
#[test]
fn all_reference_captures_and_negative_controls() {
    for (name, lo, n) in [
        ("d2c_1997", 1997, 300),
        ("lte_2140", 2140, 110),
        ("lte_m", 2140, 120),
        ("ble_2404", 2404, 24),
        ("nr_2140", 2140, 40),
        ("sdars_2333", 2333, 80),
    ] {
        let mut b = std::fs::read(format!("../samples/{name}.bin")).unwrap();
        let data = frames(&b).unwrap();
        {
            assert_eq!(data.len(), n);
        }
        assert!(data.iter().all(|f| f.mhz == lo
            && f.samples == 16380
            && f.rate == 6
            && f.format == 4
            && f.iq.len() == 16380));
        assert!(data.windows(2).all(|w| w[1].cycles > w[0].cycles));
        b[65] ^= 1;
        assert!(frames(&b).is_err());
        b[65] ^= 1;
        assert!(frames(&b[..b.len() - 1]).is_err());
    }
}
