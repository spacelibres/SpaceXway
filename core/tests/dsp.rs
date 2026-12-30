use obs_core::ble;
use serde_json::json;
#[test]
fn advertising() {
    let b = std::fs::read("../samples/ble_2404.bin").unwrap();
    assert_eq!(
        ble::decode(&b, 2404, 37).unwrap(),
        json!({"mode":"ble","channel":37,"rf_mhz":2402,"gain":75,"snapshots":24,"listen_ms":24.6,"span_s":0.83,"sync":24,"crc_ok":24,"types":{"ADV_NONCONN_IND":24},"companies":[["FFFF",24]],"services":[["181A",24]]})
    );
    assert_eq!(ble::decode(&b, 2404, 38).unwrap()["crc_ok"], 0);
    assert!(ble::decode(&b, 2403, 37).is_err());
}
#[test]
fn nr_sync() {
    let b = std::fs::read("../samples/nr_2140.bin").unwrap();
    let q = obs_core::nr::decode(&b, 2140, 2.5, 15, 0).unwrap();
    assert_eq!(
        q,
        json!({"mode":"nr","lo_mhz":2140,"scs_khz":15,"snapshots":40,"span_s":0.77,"raster_points":30,"cells":[{"fc_mhz":2141.05,"scs_khz":15,"n_id2":0,"tier":"SSS","pss_share":0.946,"pss_looks":20,"snr_db":12.4,"sss_sigma":49.1,"sss_next":7.3,"sss_looks":20,"beams":1,"phase_us":195.3,"pci":123}]})
    );
    assert_eq!(
        obs_core::nr::decode(&b, 2140, 2.5, 15, 20).unwrap()["cells"],
        json!([])
    );
}
#[test]
fn sdars() {
    let data = std::fs::read("../samples/sdars_2333.bin").unwrap();
    let m = obs_core::sdars::decode(&data, 2.5, false).unwrap();
    let v = &m["carriers"];
    println!("{m}");
    assert_eq!(v.as_array().unwrap().len(), 3);
    for (i, (sym, fourth, mer)) in [
        (157.8, 904.0, Some(4.59)),
        (-3.2, 0.2, None),
        (93.2, 282.5, Some(4.27)),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(v[i]["found"], mer.is_some());
        assert_eq!(v[i]["mer_db"], json!(mer));
        assert_eq!(v[i]["z_symbol"], sym);
        assert_eq!(v[i]["z_fourth"], fourth);
    }
    assert!(
        obs_core::sdars::decode(&data, 2.5, true).unwrap()["carriers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|q| q["found"] == false)
    );
}
