//! Replay the original synthetic event stream against a caller-supplied UTC clock.
use crate::sky::Sky;
#[cfg(target_arch = "wasm32")]
use crate::wasm_bindgen;
use chrono::{DateTime, SecondsFormat};
use serde_json::{Value, json};
const CHOICES: [&str; 9] = [
    "auto",
    "1992.5",
    "2400-2484",
    "1930-1990",
    "2110-2180",
    "2200-2290",
    "2320-2345",
    "2496-2690",
    "5745-5825",
];
const KEEP: [(&str, usize); 6] = [
    ("sat_detection", 300),
    ("sat_dwell", 200),
    ("cell", 200),
    ("cell_sib1", 100),
    ("ble", 60),
    ("addon", 200),
];
pub fn seconds(ts: &str) -> f64 {
    DateTime::parse_from_rfc3339(ts).map_or(0., |t| t.timestamp_millis() as f64 / 1e3)
}
fn stamp(t: f64) -> String {
    DateTime::from_timestamp_millis((t * 1000.).floor() as i64)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}
fn valid(t: f64) -> bool {
    (0.0..253402300000.).contains(&t)
}
fn push(v: &mut Value, x: Value, n: usize) {
    let q = v.as_array_mut().unwrap();
    if q.len() == n {
        q.remove(0);
    }
    q.push(x)
}
fn stations(start: f64) -> Value {
    let grid = |x: f64| (x * 2.).floor() / 2. + 0.25;
    json!([("London",51.51,-0.13,11),("Tokyo",35.68,139.69,14),("Sao Paulo",-23.55,-46.63,8),("Cairo",30.04,31.24,9),("Sydney",-33.87,151.21,12),("Berlin",52.52,13.4,7),("Mumbai",19.08,72.88,10)].iter().enumerate().map(|(i,&(name,lat,lon,k))|json!({"id":format!("{i:012x}"),"name":name,"lat":grid(lat),"lon":grid(lon),"last_seen":start-37.*i as f64,"hardware":["esp32-c6","demo"],"cells":k,"sib1":k/2,"best_sigma":20+3*k})).collect::<Vec<_>>())
}
pub fn config(cfg: &mut Value, patch: &Value) -> Result<(), String> {
    let obj = patch
        .as_object()
        .filter(|m| !m.is_empty())
        .ok_or("empty configuration")?;
    for (k, v) in obj {
        let ok = match k.as_str() {
            "view" => matches!(v.as_str(), Some("split" | "sky" | "radar" | "decodes")),
            "palette" => matches!(v.as_str(), Some("dark" | "eink")),
            "preset" => matches!(
                v.as_str(),
                Some("800x480" | "480x320" | "1024x600" | "1280x800")
            ),
            "rotate" => matches!(v.as_u64(), Some(0 | 90 | 180 | 270)),
            "refresh_s" => matches!(v.as_u64(), Some(5..=300)),
            "show_decodes" | "show_bands" => v.is_boolean(),
            "title" => v.as_str().is_some_and(|s| {
                s.len() <= 32
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || " .,:+#()/_-".contains(c))
            }),
            _ => false,
        };
        if !ok {
            return Err(format!("invalid {k}"));
        }
    }
    cfg.as_object_mut().unwrap().extend(obj.clone());
    Ok(())
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Demo {
    start: f64,
    span: f64,
    next: usize,
    cycle: f64,
    events: Vec<Value>,
    state: Value,
    history: Value,
    focus_until: f64,
    sky: Sky,
    survey: crate::survey::Survey,
    epoch: f64,
    settings: Value,
}
impl Demo {
    fn advance(&mut self, now: f64) {
        if now - self.cycle > 100. * self.span {
            self.cycle += (((now - self.cycle) / self.span).floor() - 100.) * self.span;
            self.next = 0;
        }
        loop {
            let r = &self.events[self.next];
            let t = self.cycle + r["at"].as_f64().unwrap();
            if t > now {
                break;
            }
            let mut r = r.clone();
            r.as_object_mut().unwrap().remove("at");
            r["ts_utc"] = json!(stamp(t));
            match r["type"].as_str().unwrap() {
                "health" => {
                    r["port"] = json!("synthetic");
                    self.state["health"]
                        .as_object_mut()
                        .unwrap()
                        .extend(r.as_object().unwrap().clone());
                }
                "band" => {
                    let b = r["band"].as_str().unwrap().to_owned();
                    if self.history[&b].is_null() {
                        self.history[&b] = json!([])
                    }
                    push(&mut self.history[&b], json!([r["ts_utc"], r["avg_db"]]), 60);
                    self.state["bands"][b] = r;
                }
                k => {
                    if let Some(&(key, max)) = KEEP.iter().find(|(name, _)| *name == k) {
                        if let Some(n) = r["sib1"]["enb_id"].as_u64() {
                            r["match"] = json!({"tier":"doppler_consistent","name":format!("DEMOSAT-{n}"),"norad":null,"enb":n,"el":60.0,"rate":0.0,"why":"synthetic, nothing was received"})
                        }
                        self.survey.add(&r, t);
                        push(&mut self.state[key], r, max)
                    }
                }
            }
            self.next += 1;
            if self.next == self.events.len() {
                self.next = 0;
                self.cycle += self.span
            }
        }
        self.state["now"] = json!(now);
        if now >= self.focus_until {
            self.state["focus"] = json!("auto")
        }
    }
    pub fn query(
        &mut self,
        method: &str,
        path: &str,
        body: &str,
        now: f64,
    ) -> Result<Value, String> {
        if !valid(now) || body.len() > 16384 {
            return Err("invalid request".into());
        }
        self.advance(now);
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let path = path.trim_start_matches('/');
        if method == "POST" {
            let q: Value = serde_json::from_str(body).map_err(|_| "invalid JSON")?;
            let single = q.as_object().is_some_and(|x| x.len() == 1);
            match path {
                "api/rx/focus"
                    if single && q["band"].as_str().is_some_and(|v| CHOICES.contains(&v)) =>
                {
                    self.state["focus"] = q["band"].clone();
                    self.focus_until = now + 600.
                }
                "api/rx/pause" if single && q["paused"].is_boolean() => {
                    self.state["paused"] = q["paused"].clone()
                }
                "api/kiosk/config" => {
                    config(&mut self.settings, &q)?;
                    return Ok(self.settings.clone());
                }
                _ => return Err("invalid order".into()),
            }
            return Ok(json!({"ok":true}));
        }
        if method != "GET" {
            return Err("method".into());
        }
        match path {
            "api/state" => Ok(self.state.clone()),
            "api/history" => Ok(query
                .split('&')
                .find_map(|p| p.strip_prefix("band="))
                .and_then(|b| self.history.get(b))
                .cloned()
                .unwrap_or(json!([]))),
            "api/stations" => Ok(stations(self.start)),
            "api/kiosk/config" => Ok(self.settings.clone()),
            "api/sky" => {
                if (now - self.epoch).abs() > 3600. {
                    self.epoch = now;
                }
                Ok(self.sky.view(self.epoch, now, &self.state))
            }
            _ => Err("not found".into()),
        }
    }
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Demo {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(start: f64) -> Result<Demo, String> {
        if !valid(start) {
            return Err("invalid epoch".into());
        }
        let events = include_str!("../../samples/demo_feed.jsonl")
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect::<Vec<Value>>();
        let span = events.last().unwrap()["at"].as_f64().unwrap() + 3.;
        let mut state = json!({"mode":"demo","ui_rev":crate::VERSION,"rx_only":true,"region":"US","sat_mhz":1992.5,"site":{"lat":51.51,"lon":-0.13,"set":true},"focus":"auto","paused":false,"choices":CHOICES,"addons":[],"sharing":{"on":false,"precision":"grid","status":"off"},"member_sharing":{"sharing":false,"state":"off","last_accepted_utc_slot":null},"network":"demo","health":{},"bands":{}});
        for (k, _) in KEEP {
            state[k] = json!([])
        }
        let mut s = Self {
            start,
            span,
            next: 0,
            cycle: start - span,
            events,
            state,
            history: json!({}),
            focus_until: 0.,
            sky: Sky::default(),
            survey: Default::default(),
            epoch: start,
            settings: json!({"view":"split","palette":"dark","refresh_s":30,"rotate":0,"preset":"800x480","show_bands":true,"show_decodes":true,"title":""}),
        };
        s.advance(start);
        Ok(s)
    }
    pub fn picture(&mut self, url: &str, now: f64) -> Result<Vec<u8>, String> {
        let sky = self.query("GET", "api/sky", "", now)?;
        crate::frame::render(self.settings.clone(), &self.state, &sky, url, now)
    }
    pub fn request(
        &mut self,
        method: &str,
        path: &str,
        body: &str,
        now: f64,
    ) -> Result<String, String> {
        if method == "GET"
            && let Some(name) = path
                .trim_start_matches('/')
                .split('?')
                .next()
                .unwrap()
                .strip_prefix("api/export/")
        {
            if !valid(now) {
                return Err("invalid epoch".into());
            }
            self.advance(now);
            return self.survey.export(name);
        }
        self.query(method, path, body, now).map(|v| v.to_string())
    }
}
