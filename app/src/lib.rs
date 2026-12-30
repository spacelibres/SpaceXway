#![forbid(unsafe_code)]
use obs_core::{ble, capture, cell, nr, sdars};
use serde_json::{Value, json};
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm_bindgen::prelude::wasm_bindgen;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
fn parse<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("invalid parameter {s}"))
}

/// Command excludes the file name. Input is the original framed binary capture.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn analyze(command: &str, data: &[u8]) -> Result<String, String> {
    let parts: Vec<_> = command.split_whitespace().collect();
    let hex = |text| cell::hex(text).map_err(|e| format!("{e:?}"));
    let result: Value = match parts.as_slice() {
        ["version"] => json!({"version":VERSION}),
        ["inspect"] => {
            let v = capture::frames(data)?;
            let h = &v[0];
            json!({"snapshots":v.len(),"lo_mhz":h.mhz,"samples":h.samples,"rate":h.rate,"format":h.format,"gain":h.gain,"first_utc":h.utc,"last_utc":v.last().unwrap().utc})
        }
        ["lte-mib", s, p] => cell::lte_mib(&hex(s)?, parse(p)?).map_err(|e| format!("{e:?}"))?,
        ["lte-sib1", s] => cell::lte_sib1(&hex(s)?).map_err(|e| format!("{e:?}"))?,
        ["nr-sib1", s] => cell::nr_sib1(&hex(s)?).map_err(|e| format!("{e:?}"))?,
        ["plmn", s] => json!(cell::lookup(s)),
        ["lte", lo, ppm] => obs_ground::decode(data, parse(lo)?, parse(ppm)?)?,
        ["tower", lo, ppm] => obs_ground::tower(data, parse(lo)?, parse(ppm)?)?,
        ["ble", lo, ch] => ble::decode(data, parse(lo)?, parse(ch)?)?,
        ["nr-decode", mhz, scs, ppm, ids @ ..] => {
            let pcis = ids
                .iter()
                .map(|s| parse(s))
                .collect::<Result<Vec<u16>, String>>()?;
            obs_nr::decode(data, parse(mhz)?, parse(scs)?, &pcis, parse(ppm)?)?
        }
        ["nr", lo, ppm, scs] => nr::decode(data, parse(lo)?, parse(ppm)?, parse(scs)?, 0)?,
        ["sdars", ppm] | ["sdars", ppm, "--control"] => {
            sdars::decode(data, parse(ppm)?, parts.len() == 3)?
        }
        ["plan", ppm, mhz] => {
            let (ppm, mhz) = (parse(ppm)?, parse(mhz)?);
            let r = obs_satellite::decode(data, ppm, mhz)?;
            let p = obs_core::schedule::plan(data, &r, ppm, mhz).ok_or("no schedule")?;
            json!({"pci":p.pci,"timing":p.timing,"snapshots":p.snapshots})
        }
        ["d2c", ppm] => obs_satellite::decode(data, parse(ppm)?, 1992.5)?,
        ["d2c", ppm, mhz] => obs_satellite::decode(data, parse(ppm)?, parse(mhz)?)?,
        _ => return Err("invalid command".into()),
    };
    Ok(result.to_string())
}
mod demo;
mod frame;
pub mod orbit;
mod sky;
mod survey;
pub use demo::Demo;
#[cfg(not(target_arch = "wasm32"))]
pub mod assets;
