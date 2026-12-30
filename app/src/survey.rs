//! Aggregation of heard towers and passes, following observatory/survey.py.
// Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
use chrono::DateTime;
use serde_json::{Value, json};
use std::collections::BTreeSet;
const TOWER: &str = "tech,freq_mhz,band,pci,decoded,plmns,network,bandwidth_mhz,best_snr_db,looks,first_seen_utc,last_seen_utc";
const PASS: &str = "satellite,norad,proof,freq_mhz,plmns,network,cells,decodes,best_mib_sigma,first_heard_utc,last_heard_utc";
#[derive(Default)]
pub struct Survey {
    towers: Vec<Row>,
    passes: Vec<Row>,
}
struct Row {
    start: f64,
    end: f64,
    fields: Value,
    cells: BTreeSet<u64>,
}
fn slot(t: f64) -> String {
    DateTime::from_timestamp((t as i64).div_euclid(600) * 600, 0)
        .unwrap()
        .format("%Y-%m-%dT%H:%MZ")
        .to_string()
}
fn best(v: &mut Value, x: &Value) {
    if let Some(y) = x.as_f64().filter(|y| *y > v.as_f64().unwrap_or(-99.)) {
        *v = json!(y)
    }
}
fn field(v: &Value) -> String {
    let mut s = match v {
        Value::Array(xs) => xs
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        Value::String(s) => s.clone(),
        Value::Null => return String::new(),
        _ => return v.to_string(),
    };
    if s.starts_with(['=', '+', '-', '@', '\r', '\n', '\t']) {
        s.insert(0, '\'')
    }
    if s.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}
fn update(rows: &mut Vec<Row>, i: Option<usize>, time: f64, init: Value) -> &mut Row {
    let mut row = i.map(|i| rows.remove(i)).unwrap_or(Row {
        start: time,
        end: time,
        fields: init,
        cells: BTreeSet::new(),
    });
    row.start = row.start.min(time);
    row.end = row.end.max(time);
    rows.push(row);
    if rows.len() > 2000 {
        rows.remove(0);
    }
    rows.last_mut().unwrap()
}
impl Survey {
    pub fn add(&mut self, r: &Value, t: f64) {
        match r["type"].as_str() {
            Some("cell" | "cell_sib1") => {
                let named = r["type"] == "cell_sib1";
                let tech = r["tech"].as_str().unwrap_or("LTE");
                let Some(f) = r["fc_mhz"].as_f64() else {
                    return;
                };
                if tech == "LTE" && (f - 1992.5).abs() < 0.5 {
                    return;
                }
                let i = self.towers.iter().position(|q| {
                    q.fields["tech"] == tech
                        && q.fields["freq_mhz"] == f
                        && q.fields["pci"] == r["pci"]
                });
                let v=&mut update(&mut self.towers,i,t,json!({"tech":tech,"freq_mhz":f,"pci":r["pci"],"decoded":"sync","looks":0,"plmns":[]})).fields;
                if named {
                    v["decoded"] = json!("SIB1");
                    v["plmns"] = r["plmns"].clone();
                    v["cell_id_hex"] = r["cell_id_hex"].clone();
                } else {
                    if v["decoded"] == "sync" && r["tier"] == "MIB" {
                        v["decoded"] = json!("MIB")
                    }
                    v["looks"] = json!(v["looks"].as_u64().unwrap() + 1);
                    v["band"] = r["band"].clone();
                    if !r["bw_mhz"].is_null() {
                        v["bandwidth_mhz"] = r["bw_mhz"].clone()
                    }
                    best(&mut v["best_snr_db"], &r["snr_db"]);
                }
            }
            Some("sat_detection") => {
                let m = &r["match"];
                let Some(n) = m["name"].as_str() else { return };
                let i = self.passes.iter().rposition(|q| {
                    q.fields["satellite"] == n && t > q.start - 600. && t < q.end + 600.
                });
                let row = update(
                    &mut self.passes,
                    i,
                    t,
                    json!({"satellite":n,"norad":m["norad"],"proof":"pass_time_consistent","freq_mhz":r["fc_mhz"].as_f64().unwrap_or(1992.5),"plmns":[],"decodes":0}),
                );
                if let Some(pci) = r["pci"].as_u64() {
                    row.cells.insert(pci);
                }
                let v = &mut row.fields;
                v["cells"] = json!(row.cells.len());
                v["decodes"] = json!(v["decodes"].as_u64().unwrap() + 1);
                if m["tier"] == "doppler_consistent" {
                    v["proof"] = m["tier"].clone()
                }
                if r["sib1"]["plmns"].as_array().is_some_and(|a| !a.is_empty()) {
                    v["plmns"] = r["sib1"]["plmns"].clone()
                }
                best(&mut v["best_mib_sigma"], &r["mib_sigma"]);
            }
            _ => {}
        }
    }
    pub fn export(&self, name: &str) -> Result<String, String> {
        let (kind, fmt) = name.split_once('.').ok_or("missing format")?;
        let (rows, header) = match kind {
            "passes" => (&self.passes, PASS),
            "towers" => (&self.towers, TOWER),
            _ => return Err("unknown table".into()),
        };
        let columns: Vec<_> = header.split(',').collect();
        let mut ordered: Vec<_> = rows.iter().collect();
        if kind == "passes" {
            ordered.sort_by(|a, b| {
                a.start.total_cmp(&b.start).then_with(|| {
                    a.fields["satellite"]
                        .as_str()
                        .cmp(&b.fields["satellite"].as_str())
                })
            })
        } else {
            ordered.sort_by(|a, b| {
                let (a, b) = (&a.fields, &b.fields);
                a["tech"]
                    .as_str()
                    .cmp(&b["tech"].as_str())
                    .then_with(|| {
                        a["freq_mhz"]
                            .as_f64()
                            .unwrap()
                            .total_cmp(&b["freq_mhz"].as_f64().unwrap())
                    })
                    .then_with(|| a["pci"].as_i64().cmp(&b["pci"].as_i64()))
            })
        }
        let mut output = vec![];
        for row in ordered {
            let mut v = json!({});
            for k in &columns {
                v[*k] = row.fields[*k].clone()
            }
            let mut names = vec![];
            if let Some(plmns) = v["plmns"].as_array() {
                for p in plmns {
                    if let Some(s) = p.as_str().and_then(obs_core::cell::lookup)
                        && !names.contains(&s)
                    {
                        names.push(s)
                    }
                }
            }
            if !names.is_empty() {
                v["network"] = json!(names.join(" / "))
            }
            v[columns[columns.len() - 2]] = json!(slot(row.start));
            v[columns[columns.len() - 1]] = json!(slot(row.end));
            output.push(v);
        }
        match fmt {
            "json" => Ok(format!("{}\n", json!({"mode":"demo",(kind):output}))),
            "csv" => {
                let mut s = format!("{header}\r\n");
                for v in output {
                    s.push_str(
                        &columns
                            .iter()
                            .map(|k| field(&v[*k]))
                            .collect::<Vec<_>>()
                            .join(","),
                    );
                    s.push_str("\r\n")
                }
                Ok(s)
            }
            _ => Err("unknown format".into()),
        }
    }
}
#[test]
fn csv() {
    assert_eq!(field(&json!("=sum(a,b)")), "\"'=sum(a,b)\"");
    assert_eq!(field(&json!(-42)), "-42");
    assert_eq!(slot(1750000000.), "2025-06-15T15:00Z");
}
