//! Photo-frame export, preserving the original palette, units and Inter outlines.
// Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
mod encode;
mod ink;
use ink::*;
use serde_json::{Value, json};
fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.) as f32
}
fn dome(c: &mut Canvas, up: &[Value], cx: f32, cy: f32, r: f32, u: f32) {
    let at = |a: f32, e: f32| {
        let (s, cos) = a.to_radians().sin_cos();
        let d = r * (90. - e) / 90.;
        (cx + d * s, cy - d * cos)
    };
    let thin = (1.1 * u).max(1.);
    if c.bits == 0 {
        for i in 0..16 {
            let f = i as f32 / 15.;
            let col = ((1. + 3. * f).round() as u32) << 16
                | ((6. + 17. * f).round() as u32) << 8
                | (9. + 20. * f).round() as u32;
            c.disc(cx, cy, r * (1. - i as f32 / 16.), col, 0.)
        }
    }
    for a in (0..360).step_by(10) {
        if a % 90 != 0 {
            c.line(
                &[
                    at(a as f32, 0.),
                    at(a as f32, if a % 30 == 0 { 4. } else { 2. }),
                ],
                GRID,
                thin,
            )
        }
    }
    for f in [1. / 3., 2. / 3.] {
        c.disc(cx, cy, r * f, GRID, thin)
    }
    for a in [0., 90.] {
        c.line(&[at(a, 0.), at(a + 180., 0.)], GRID, thin)
    }
    c.disc(cx, cy, r, 0x287884, thin * 1.6);
    let z = (14. * u).max(10.);
    for (a, t) in [(0., "N"), (90., "E"), (180., "S"), (270., "W")] {
        let (x, y) = at(a, -68. * z / r);
        c.text((x - z * 0.35, y + z * 0.37), t, z, FG, true, 2. * z)
    }
    for q in up.iter().rev() {
        let (x, y) = at(number(&q["az"]), number(&q["el"]));
        let tier = q["heard"]["tier"].as_str();
        let color = match tier {
            Some("decoded") => EM,
            Some("carrier") => AM,
            _ => DIM,
        };
        if q["g"] == "d2c" {
            for past in [true, false] {
                let pts = q["trk"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| {
                        if past {
                            number(&p[0]) <= 0.
                        } else {
                            number(&p[0]) >= 0.
                        }
                    })
                    .map(|p| at(number(&p[1]), number(&p[2]).max(0.)))
                    .collect::<Vec<_>>();
                c.line(
                    &pts,
                    if tier.is_some() {
                        color
                    } else if past {
                        DIM
                    } else {
                        GRID
                    },
                    if tier.is_some() { 2. * u } else { thin },
                )
            }
        }
        let d = (4.8 * u).max(2.5);
        c.disc(x, y, d, color, if tier.is_some() { 0. } else { thin });
        if tier == Some("decoded") {
            c.disc(x, y, d * 1.8, color, thin)
        }
        if tier.is_some() {
            let size = (13. * u).max(9.);
            let t = q["name"].as_str().unwrap();
            let xx = if x > cx { x - 9. * size } else { x + d * 2. };
            c.text((xx, y - 1.6 * d), t, size, color, true, 9. * size)
        }
    }
}
fn rows(state: &Value, sky: &Value, overhead: bool) -> Vec<(String, String, u32)> {
    let mut list = vec![];
    if overhead {
        for q in sky["up"].as_array().unwrap() {
            list.push((
                q["name"].as_str().unwrap().to_owned(),
                format!("{:.0}°  {} km", number(&q["el"]), q["km"]),
                if q["heard"].is_null() { DIM } else { EM },
            ))
        }
    } else {
        for q in state["sat_detection"].as_array().unwrap().iter().rev() {
            if let Some(n) = q["match"]["name"].as_str()
                && !list.iter().any(|(s, _, _)| s == n)
            {
                list.push((
                    n.into(),
                    format!("SIB1  {:.0}σ", number(&q["mib_sigma"])),
                    EM,
                ))
            }
        }
        for q in state["cell"].as_array().unwrap().iter().rev() {
            let name = format!("{}  {} MHz", q["tech"].as_str().unwrap(), q["fc_mhz"]);
            if !list.iter().any(|(s, _, _)| s == &name) {
                let sib = state["cell_sib1"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|x| x["pci"] == q["pci"] && x["fc_mhz"] == q["fc_mhz"]);
                list.push((name, if sib { "SIB1" } else { "sync" }.into(), CY))
            }
        }
        let packets: u64 = state["ble"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|q| q["crc_ok"].as_u64())
            .sum();
        if packets > 0 {
            list.push(("Bluetooth LE".into(), format!("{packets} pkt"), EM))
        }
    }
    list
}
pub fn render(
    mut cfg: Value,
    state: &Value,
    sky: &Value,
    url: &str,
    now: f64,
) -> Result<Vec<u8>, String> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let mut size = [None; 2];
    let mut bits = 2;
    for (i, pair) in query.split('&').enumerate() {
        if i >= 20 {
            return Err("too many options".into());
        }
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let int = || value.parse::<i32>().map_err(|_| "integer");
        match key {
            "w" => size[0] = Some(int()?.clamp(240, 1920) as u32),
            "h" => size[1] = Some(int()?.clamp(160, 1080) as u32),
            "rotate" => crate::demo::config(&mut cfg, &json!({"rotate":int()?}))?,
            "view" | "palette" | "preset" => crate::demo::config(&mut cfg, &json!({(key):value}))?,
            "bits" => {
                bits = match int()? {
                    1 => 1,
                    2 => 2,
                    _ => return Err("bits".into()),
                }
            }
            _ => {}
        }
    }
    if cfg["palette"] != "eink" {
        bits = 0
    }
    let rot = cfg["rotate"].as_u64().unwrap();
    let (w, h) = cfg["preset"].as_str().unwrap().split_once('x').unwrap();
    let (mut w, mut h) = (
        size[0].unwrap_or_else(|| w.parse().unwrap()),
        size[1].unwrap_or_else(|| h.parse().unwrap()),
    );
    if rot == 90 || rot == 270 {
        std::mem::swap(&mut w, &mut h)
    }
    let mut c = Canvas::new(w, h, bits);
    let (w, h) = (w as f32, h as f32);
    let wide = w >= h * 1.15;
    let u = if wide {
        (w / 800.).min(h / 480.)
    } else {
        (w / 480.).min(h / 800.)
    };
    let pad = (16. * u).max(8.);
    let top = (46. * u).max(30.);
    let end = h - (28. * u).max(20.);
    let title = cfg["title"].as_str().unwrap();
    let heading = if !title.is_empty() {
        title
    } else if w < 400. {
        "Observatory"
    } else {
        "ESP32 Space Observatory"
    };
    let z = (16. * u).max(10.);
    let clock = chrono::DateTime::from_timestamp(now as i64, 0)
        .unwrap()
        .format(if bits == 0 {
            "%H:%M:%S UTC"
        } else {
            "%H:%M UTC"
        })
        .to_string();
    let status = if state["paused"] == true {
        "PAUSED"
    } else {
        "RX ONLY"
    };
    let tags = format!("DEMO   {status}   {clock}");
    let pos = w - pad - z * 15.7;
    c.text(
        (pad, top * 0.66),
        heading,
        (19. * u).max(11.),
        FG,
        true,
        pos - 2. * pad,
    );
    c.text((pos, top * 0.66), &tags, z, EM, true, w - pos);
    for y in [top - 1., end] {
        c.line(&[(0., y), (w, y)], GRID, 1.)
    }
    c.text(
        (pad, end + (h - end) * 0.7),
        state["health"]["what"].as_str().unwrap_or("idle"),
        z * 0.8,
        DIM,
        false,
        w * 0.55,
    );
    c.text(
        (w - pad - 7. * z, end + (h - end) * 0.7),
        "synthetic signals",
        z * 0.8,
        AM,
        false,
        7. * z,
    );
    let up = sky["up"].as_array().unwrap();
    let view = cfg["view"].as_str().unwrap();
    let (mut x, mut y) = (pad, top + pad);
    if view != "decodes" {
        let d = (if wide { w * 0.53 } else { w }).min(if wide {
            end - top
        } else {
            (end - top) * 0.55
        });
        let r = d / 2. - (19. * u).max(14.);
        let cx = if wide { pad * 0.4 + d / 2. } else { w / 2. };
        dome(
            &mut c,
            up,
            cx,
            if wide { (top + end) / 2. } else { top + d / 2. },
            r,
            u,
        );
        if wide { x = pad * 1.2 + d } else { y += d }
    }
    let room = w - pad - x;
    let n = up.iter().filter(|q| !q["heard"].is_null()).count();
    c.text(
        (x, y + z),
        &format!("{} overhead    {n} heard", up.len()),
        z * 1.2,
        FG,
        true,
        room,
    );
    y += 2.65 * z;
    let overhead = matches!(view, "sky" | "radar") || cfg["show_decodes"] == false;
    c.text(
        (x, y),
        if overhead {
            "Overhead"
        } else {
            "Recent decodes"
        },
        z,
        CY,
        true,
        room,
    );
    y += z * 0.65;
    let bands = cfg["show_bands"] == true && u > 0.5 && !overhead;
    let bottom = end - if bands { 5. * z } else { 0. };
    for (label, detail, color) in rows(state, sky, overhead) {
        if y + 2. * z > bottom {
            break;
        }
        c.line(&[(x, y), (w - pad, y)], GRID, 1.);
        c.text((x, y + 1.45 * z), &label, z, color, true, room * 0.62);
        c.text(
            (x + room * 0.64, y + 1.45 * z),
            &detail,
            z * 0.9,
            FG,
            false,
            room * 0.36,
        );
        y += 2.6 * z;
    }
    if bands {
        let bands = state["bands"].as_object().unwrap();
        let col = room / bands.len().max(1) as f32;
        for (i, (name, row)) in bands.iter().enumerate() {
            let data = row["avg_db"].as_array().unwrap();
            let xx = x + i as f32 * col;
            let lo = data.iter().map(number).fold(f32::INFINITY, f32::min);
            let hi = data.iter().map(number).fold(f32::NEG_INFINITY, f32::max);
            let pts = data
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    (
                        xx + (col - 4.) * j as f32 / data.len() as f32,
                        end - 2. * z - 2.5 * z * (number(v) - lo) / (hi - lo).max(1.),
                    )
                })
                .collect::<Vec<_>>();
            c.line(&pts, CY, 1.);
            c.text((xx, end - 0.6 * z), name, z * 0.66, DIM, false, col - 1.);
        }
    }
    encode::encode(c, rot, path.ends_with(".bmp"))
}
