use observatory_engine::{Demo, analyze, assets};
use serde_json::json;
const T: f64 = 1750000000.;
#[test]
fn replay() {
    let mut d = Demo::new(T).unwrap();
    let s = d.query("GET", "/api/state", "", T).unwrap();
    assert_eq!(s["health"]["port"], "synthetic");
    assert_eq!(s["sat_detection"].as_array().unwrap().len(), 21);
    assert_eq!(s["cell"].as_array().unwrap().len(), 5);
    assert_eq!(s["ble"].as_array().unwrap().len(), 6);
    assert_eq!(s["member_sharing"]["sharing"], false);
    let v = d.query("GET", "/api/sky", "", T).unwrap();
    assert_eq!(v["up"].as_array().unwrap().len(), 14);
    assert_eq!(v["up"][0]["name"], "DEMOSAT-90007");
    assert_eq!(v["up"][0]["el"], 67.);
    assert_eq!(v["up"][0]["heard"]["tier"], "decoded");
    assert_eq!(
        d.query("GET", "/api/stations", "", T).unwrap()[0]["lat"],
        51.75
    );
    assert!(
        !d.query("GET", "/api/history?band=2320-2345", "", T)
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    d.query("POST", "/api/rx/focus", r#"{"band":"1992.5"}"#, T)
        .unwrap();
    assert_eq!(
        d.query("GET", "/api/state", "", T + 599.).unwrap()["focus"],
        "1992.5"
    );
    assert_eq!(
        d.query("GET", "/api/state", "", T + 600.).unwrap()["focus"],
        "auto"
    );
    let last = d.query("GET", "/api/state", "", T + 360000.).unwrap();
    assert_eq!(last["sat_detection"].as_array().unwrap().len(), 300);
    assert_eq!(last["ble"].as_array().unwrap().len(), 60);
}
#[test]
fn orders() {
    let mut d = Demo::new(T).unwrap();
    let cfg = "/api/kiosk/config";
    assert!(
        d.query("POST", "api/rx/pause", r#"{"paused":1}"#, T)
            .is_err()
    );
    assert!(
        d.query("POST", "api/rx/focus", r#"{"band":"unknown"}"#, T)
            .is_err()
    );
    assert!(
        d.query("POST", cfg, r#"{"rotate":90,"title":"<"}"#, T)
            .is_err()
    );
    assert_eq!(d.query("GET", cfg, "", T).unwrap()["rotate"], 0);
    assert_eq!(
        d.query("POST", cfg, r#"{"rotate":90}"#, T).unwrap()["rotate"],
        90
    );
    assert_eq!(
        d.query("POST", "api/rx/pause", r#"{"paused":true}"#, T)
            .unwrap(),
        json!({"ok":true})
    );
    assert_eq!(d.query("GET", "api/state", "", T).unwrap()["paused"], true);
    assert!(d.query("POST", "api/tx", "{}", T).is_err());
    assert!(Demo::new(f64::NAN).is_err());
    assert!(analyze("ble 2404 37", &[]).is_err());
}
#[test]
fn locales() {
    for (lang, sky, pause) in [
        ("zh-CN", "天空", "暂停"),
        ("en", "Sky", "Pause"),
        ("ja", "天空", "一時停止"),
    ] {
        for wasm in [true, false] {
            let h = assets::localized("/", lang, wasm).unwrap();
            assert!(h.contains(&format!("<h2>{sky}</h2>")));
            assert_eq!(h.contains("boot.js"), wasm);
            assert!(
                assets::localized("/app.js", lang, wasm)
                    .unwrap()
                    .contains(&format!("'{pause}'"))
            );
        }
    }
}
#[test]
fn exports() {
    let mut d = Demo::new(T).unwrap();
    let t: serde_json::Value =
        serde_json::from_str(&d.request("GET", "api/export/towers.json", "", T).unwrap()).unwrap();
    let tower = &t["towers"][1];
    assert_eq!(tower["network"], "Test network");
    assert_eq!(tower["decoded"], "SIB1");
    assert_eq!(tower["looks"], 3);
    let passes = d.request("GET", "api/export/passes.csv", "", T).unwrap();
    assert_eq!(passes.lines().count(), 3);
    assert!(passes.contains("DEMOSAT-90007,,doppler_consistent,1992.5,001-01,Test network,2,13,51.7,2025-06-15T15:00Z"),"{passes}");
}
