//! Synthetic catalogue and sky projection. All names are invented.
use crate::orbit::{Orbit, look};
use serde_json::{Value, json};
use std::collections::BTreeMap;
fn rounded(x: f64) -> f64 {
    (10. * x).round_ties_even() / 10.
}
fn demo_orbit(i: usize, start: f64) -> Orbit {
    let day = (start / 86400.).floor();
    let epoch = (day + ((start.floor() / 86400. - day) * 1e8).round() / 1e8) * 86400.;
    let deg = |x: f64| (x.rem_euclid(360.) * 1e4).round() / 1e4;
    if i >= 672 {
        let g = 280.46061837 + 360.98564736629 * (start / 86400. + 2440587.5 - 2451545.);
        Orbit::new(
            epoch,
            [0.05, 0., 0., deg(g + [-20., 15., 120., -95.][i - 672])],
            0.0001,
            1.00273791,
            0.,
        )
        .unwrap()
    } else {
        let shell = (i / 336) as f64;
        let p = ((i / 12) % 28) as f64;
        let q = (i % 12) as f64;
        Orbit::new(
            epoch,
            [
                43. + 10. * shell,
                deg(360. / 28. * p + 5. * shell),
                90.,
                deg(30. * q + 360. / 336. * 5. * p),
            ],
            0.0002,
            15.69615921 + 0.01 * shell,
            0.0007,
        )
        .unwrap()
    }
}
#[derive(Default)]
pub struct Sky {
    names: BTreeMap<String, String>,
}
impl Sky {
    pub fn view(&mut self, start: f64, now: f64, state: &Value) -> Value {
        let mut up = vec![];
        let mut cards = json!({});
        for i in 0..676 {
            let o = demo_orbit(i, start);
            let low = i < 672;
            let project = |t| {
                let (r, v) = o.rv(t)?;
                Some(look(
                    r,
                    v,
                    t,
                    [51.51, -0.13, 0.],
                    if low { 1992.5 } else { 2332.5 },
                ))
            };
            let Some([el, az, km, dop, alt, speed]) = project(now) else {
                continue;
            };
            if el < 5. {
                continue;
            }
            let mut trk = vec![];
            let (first, last, step) = if low { (-6, 40, 20) } else { (-2, 5, 900) };
            for j in first..=last {
                let dt = j * step;
                if let Some([e, a, ..]) = project(now + dt as f64)
                    && (e >= 0. || j > 0)
                {
                    trk.push(json!([dt, rounded(a), rounded(e)]));
                    if e < 0. {
                        break;
                    }
                }
            }
            let (name, g, id) = if low {
                (format!("DEMOSAT-{}", 90001 + i), "d2c", 90001 + i)
            } else {
                (format!("DEMOGEO-{}", i - 671), "sxm", 99001 + i - 672)
            };
            cards[&name] = json!([
                g,
                id,
                "2030-001A",
                "nobody",
                "invented for the demo",
                if low {
                    43. + 10. * (i / 336) as f64
                } else {
                    0.1
                },
                o.height.round() as i32,
                rounded(o.period)
            ]);
            up.push(json!({"name":name,"g":g,"el":rounded(el),"az":rounded(az),"km":km.round()as i64,"alt":alt.round()as i64,"v":(speed*100.).round()/100.,"dop":dop.round()as i64,"trk":trk,"age_h":rounded((now-o.epoch)/3600.),"heard":null}));
        }
        let mut heard = json!({});
        let mut order = vec![];
        for r in state["sat_detection"].as_array().unwrap() {
            if let Some(name) = r["match"]["name"].as_str() {
                let ts = r["ts_utc"].as_str().unwrap();
                if !(0.0..600.).contains(&(now - crate::demo::seconds(ts))) {
                    continue;
                }
                if heard[name].is_null() {
                    order.push(name);
                }
                heard[name] = json!({"tier":"decoded","utc":ts,"note":format!("SIB1 of cell {} decoded at {} UTC, when it stood 60° up: synthetic, nothing was received",r["pci"],&ts[11..19])});
            }
        }
        self.names.retain(|k, _| !heard[k].is_null());
        for n in order {
            if self.names.get(n).is_some_and(|k| {
                up.iter()
                    .any(|q| q["name"] == *k && q["el"].as_f64().unwrap() >= 30.)
            }) {
                continue;
            }
            let mut highest = 0.;
            let mut pick = None;
            for c in &up {
                let name = c["name"].as_str().unwrap();
                let e = c["el"].as_f64().unwrap();
                if c["g"] == "d2c"
                    && heard[name].is_null()
                    && !self.names.values().any(|s| s == name)
                    && e > highest
                {
                    highest = e;
                    pick = Some(name)
                }
            }
            if let Some(name) = pick {
                self.names.insert(n.into(), name.into());
            } else {
                self.names.remove(n);
            }
        }
        let sx = &state["bands"]["2320-2345"];
        let radio = sx["control"] == true
            && now - crate::demo::seconds(sx["ts_utc"].as_str().unwrap_or("")) < 900.
            && sx["carriers"].as_array().is_some_and(|v| {
                v.iter()
                    .any(|q| q["excess_db"].as_f64().unwrap_or_default() >= 0.6)
            });
        let mut craft = json!({});
        for c in &mut up {
            let old = c["name"].as_str().unwrap();
            let name = self
                .names
                .iter()
                .find_map(|(k, v)| {
                    if k == old {
                        Some(v.as_str())
                    } else if v == old {
                        Some(k.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or(old)
                .to_owned();
            craft[&name] = cards[old].clone();
            c["name"] = json!(name);
            c["heard"] = if c["g"] == "sxm" && radio {
                json!({"tier":"carrier","note":"a carrier of this band is received, which satellite sent it is not known"})
            } else {
                heard[&name].clone()
            };
        }
        let rank = |q: &Value| match q["heard"]["tier"].as_str() {
            Some("decoded") => 0,
            Some("carrier") => 1,
            _ => 2,
        };
        up.sort_by(|a, b| {
            rank(a).cmp(&rank(b)).then_with(|| {
                b["el"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&a["el"].as_f64().unwrap())
            })
        });
        json!({"epoch":now,"up":up,"groups":[{"id":"d2c","name":"Starlink Direct to Cell"},{"id":"sxm","name":"Invented geostationary"}],"craft":craft})
    }
}
#[test]
fn reference_projection() {
    let o = demo_orbit(387, 1750000000.);
    let t = 1750000360.;
    let (r, v) = o.rv(t).unwrap();
    for (a, b) in r
        .into_iter()
        .chain(v)
        .chain(look(r, v, t, [51.51, -0.13, 0.], 1992.5))
        .zip([
            -238.30406579460566,
            -5553.956071762283,
            -3811.633619835976,
            5.731546253606447,
            2.7263780385561565,
            -4.337185849232787,
            -71.38906381971262,
            79.2167534557111,
            12461.508315279794,
            -14784.091639872971,
            369.30917144779596,
            7.68732338054908,
        ])
    {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }
}
