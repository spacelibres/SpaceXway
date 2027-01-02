use listen_globe::{identity, locale, page, public_feed, station};
use std::sync::LazyLock;
static LIGHT: LazyLock<Vec<u8>> = LazyLock::new(listen_globe::celestial::light_catalogue);
static GLOBE: LazyLock<String> = LazyLock::new(listen_globe::celestial::globe_script);
static ICON: LazyLock<String> = LazyLock::new(identity::default_icon);
static WORKER: LazyLock<String> = LazyLock::new(identity::worker);
use std::{
    io::{Cursor, Read},
    sync::Arc,
    thread,
    time::Duration,
};
use tiny_http::{Header, Request, Response, Server};

const JSON: &str = "application/json; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const ADDRESS: &str = "127.0.0.1:8081";
const RECEIVER: &str = "http://127.0.0.1:8080/api/state";
const LIMIT: u64 = 2 * 1024 * 1024;

macro_rules! files {
    ($($name:literal => $mime:expr),* $(,)?) => {
        fn asset(path:&str)->Option<(&'static str,&'static [u8])> {
            match path {
                $(concat!("/",$name)=>Some(($mime,include_bytes!(concat!("../site/",$name)))),)*
                "/icon.svg"|"/favicon.ico"=>Some(("image/svg+xml",ICON.as_bytes())),
                "/sky-credits.txt"=>Some(("text/plain; charset=utf-8",concat!(include_str!("../sky/credits.txt"),"\n",include_str!("../../LICENSES/BSD-3-Clause-d3-celestial.txt")).as_bytes())),
                "/gaia-dr4.jpg"=>Some(("image/jpeg",listen_globe::celestial::GALAXY)),
                "/dr4-light.bin"=>Some(("application/octet-stream",LIGHT.as_slice())),
                "/dr4-faint.bin"=>Some(("application/octet-stream",listen_globe::celestial::FAINT)),
                "/app.js"=>Some((JS,GLOBE.as_bytes())),
                "/language.js"=>Some((JS,include_bytes!("../vi/language.js"))),
                "/sw.js"=>Some((JS,WORKER.as_bytes())),
                "/style.css"=>Some(("text/css; charset=utf-8",concat!(include_str!("../site/style.css"),"\n",include_str!("../vi/space.css")).as_bytes())),
                "/manifest.webmanifest"=>Some(("application/manifest+json",include_bytes!("../vi/manifest.webmanifest"))),
                "/LICENSE"=>Some(("text/plain; charset=utf-8",include_bytes!("../../LICENSE"))),
                _=>None,
            }
        }
    }
}
files!(
    "satellite.min.js"=>JS,"seed.js"=>JS,
    "marble.js"=>JS,"serial.js"=>JS,
    "NOTICES.txt"=>"text/plain; charset=utf-8",

    "esp32c6-space-observatory-v1.2.0-rx-only-merged.bin"=>"application/octet-stream",
    "esp32s3-space-observatory-v1.3.0-rx-only-merged.bin"=>"application/octet-stream",
);

struct Site {
    lang: String,
    agent: ureq::Agent,
    online: bool,
}

fn send(req: Request, code: u16, kind: &str, data: &[u8]) {
    let mut res = Response::new(
        tiny_http::StatusCode(code),
        vec![],
        Cursor::new(data),
        Some(data.len()),
        None,
    );
    for (name, value) in [
        ("Content-Type", kind),
        (
            "Cache-Control",
            if code == 200 && req.url().starts_with("/gaia/dr4-v1/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-store"
            },
        ),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'none'; script-src 'self'; worker-src 'self' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; font-src 'self' data:; connect-src 'self' blob: data:; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
    ] {
        res.add_header(Header::from_bytes(name, value).unwrap());
    }
    let _ = req.respond(res);
}

// Explicit projection prevents samples, identifiers or future receiver fields
// from crossing into the browser. This route is unavailable on public builds.
fn local_status(data: &[u8]) -> Option<Vec<u8>> {
    let stations: serde_json::Value = serde_json::from_slice(data).ok()?;
    let [s] = stations.as_array()?.as_slice() else {
        return None;
    };
    if s["transport"] != "wifi-direct" || s["rf_iq"] != false || s["source"] != "D0 ADC12" {
        return None;
    }
    let mut out = serde_json::json!({});
    for key in [
        "age_ms",
        "samples",
        "blocks",
        "heartbeats",
        "registrations",
        "backlog",
        "peak_backlog",
    ] {
        out[key] = s[key].as_u64()?.into();
    }
    let count = s["blocks"].as_u64()?;
    let done = s["complete"].as_bool()?;
    if count > 2048
        || s["samples"] != 32 * count
        || s["heartbeats"] == 0
        || s["peak_backlog"].as_u64()? > 33
        || s["backlog"].as_u64()? > s["peak_backlog"].as_u64()?
        || (done && count != 2048)
    {
        return None;
    }
    out["complete"] = done.into();
    out["online"] = (s["online"].as_bool()? && !done && s["age_ms"].as_u64()? < 3000).into();
    serde_json::to_vec(&out).ok()
}

impl Site {
    fn read_json(&self, url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        // Construct a fresh GET. Never forward browser headers, credentials or redirects.
        let res = self
            .agent
            .get(url)
            .set("Accept", "application/json")
            .call()?;
        if res.status() != 200 {
            return Err("unexpected upstream status".into());
        }
        let mut data = Vec::new();
        res.into_reader().take(LIMIT + 1).read_to_end(&mut data)?;
        if data.len() as u64 > LIMIT {
            return Err("feed too large".into());
        }
        serde_json::from_slice::<serde_json::Value>(&data)?;
        Ok(data)
    }
    fn handle(&self, req: Request) {
        let header = |name: &'static str| {
            req.headers()
                .iter()
                .find(|h| h.field.equiv(name))
                .map(|h| h.value.as_str())
                .unwrap_or("")
        };
        let path = req.url().to_owned();
        if header("Host") != ADDRESS
            || !matches!(header("Origin"), "" | "http://127.0.0.1:8081")
            || (path.starts_with("/api/")
                && !matches!(header("Sec-Fetch-Site"), "" | "same-origin"))
        {
            return send(req, 403, JSON, br#"{"error":"origin"}"#);
        }
        if !matches!(req.method().as_str(), "GET" | "HEAD") {
            return send(req, 405, JSON, br#"{"error":"read only"}"#);
        }
        let (route, query) = path.split_once('?').unwrap_or((&path, ""));
        let explicit = query
            .split('&')
            .find_map(|field| field.strip_prefix("lang="))
            .filter(|lang| locale::supported(lang));
        let lang = explicit.unwrap_or(&self.lang);
        match route {
            "/" | "/index.html" => {
                let mut html = page(lang);
                if explicit.is_some() {
                    html = html.replace(
                        "src=\"station.js\"",
                        &format!("src=\"station.js?lang={lang}\""),
                    );
                }
                return send(req, 200, "text/html; charset=utf-8", html.as_bytes());
            }
            "/station.js" => return send(req, 200, JS, station(lang, self.online).as_bytes()),

            _ => {}
        }
        if route.starts_with("/gaia/") {
            return match listen_globe::tiles::tile(route) {
                Some(jpeg) => send(req, 200, "image/jpeg", jpeg),
                None => send(req, 404, JSON, b"{}"),
            };
        }
        if let Some((kind, data)) = asset(route) {
            return send(req, 200, kind, data);
        }
        if path == "/api/slos" {
            if std::env::var_os("SPACEXWAY_PUBLIC").is_some() {
                return send(req, 404, JSON, br#"{"error":"local only"}"#);
            }
            let status = self
                .read_json("http://127.0.0.1:8080/api/stations")
                .ok()
                .and_then(|data| local_status(&data));
            return send(req, 200, JSON, status.as_deref().unwrap_or(b"null"));
        }
        let url = if path == "/api/state" {
            if std::env::var_os("SPACEXWAY_PUBLIC").is_some() {
                return send(req, 404, JSON, br#"{"error":"local only"}"#);
            }
            RECEIVER.to_owned()
        } else if self.online && public_feed(&path) {
            format!("https://listentospace.com{path}")
        } else {
            return send(req, 404, JSON, br#"{"error":"not found"}"#);
        };
        match self.read_json(&url) {
            Ok(data) => send(req, 200, JSON, &data),
            Err(err) => {
                eprintln!("Failed to read feed: {err}");
                send(req, 502, JSON, br#"{"error":"feed unavailable"}"#)
            }
        }
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    const USAGE: &str = "obs-listen [--offline] [--lang CODE] [--languages]";
    let mut args = std::env::args().skip(1);
    let mut lang = String::from("en");
    let mut online = true;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => lang = args.next().ok_or(USAGE)?,
            "--offline" => online = false,
            "--languages" => {
                for &(tag, _) in locale::LANGUAGES {
                    println!("{tag}\t{}", locale::label(tag, "Autonym"));
                }
                return Ok(());
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }
    if !locale::supported(&lang) {
        return Err(USAGE.into());
    }
    let site = Site {
        lang: lang.clone(),
        online,
        agent: ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .redirects(0)
            .timeout(Duration::from_secs(6))
            .build(),
    };
    let server = Arc::new(Server::http(ADDRESS)?);
    println!(
        "SpaceXway.com {} http://{ADDRESS}/ ({lang}, online={online})",
        env!("CARGO_PKG_VERSION")
    );
    thread::scope(|pool| {
        for _ in 0..8 {
            let s = server.clone();
            let site = &site;
            pool.spawn(move || {
                for req in s.incoming_requests() {
                    site.handle(req)
                }
            });
        }
    });
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_summary_hides_identifiers_and_expires() {
        use serde_json::json;
        let mut r = json!([{"transport":"wifi-direct","source":"D0 ADC12","rf_iq":false,
        "age_ms":3,"samples":64,"blocks":2,"heartbeats":4,"registrations":1,"backlog":0,"peak_backlog":1,
        "online":true,"complete":false,"id":"private","values":[23,41]}]);
        let summary = |r: &serde_json::Value| {
            local_status(r.to_string().as_bytes())
                .map(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).unwrap())
        };
        let x = summary(&r).unwrap();
        assert!(x.get("id").is_none() && x.get("values").is_none());
        assert_eq!(x["online"], true);
        r[0]["age_ms"] = json!(3000);
        assert_eq!(summary(&r).unwrap()["online"], false);
        r[0]["samples"] = json!(65);
        assert_eq!(summary(&r), None);
        assert_eq!(summary(&json!([])), None);
    }

    #[test]
    fn worker_cache_and_lazy_assets_exist() {
        let sw = std::str::from_utf8(asset("/sw.js").unwrap().1).unwrap();
        let raw = sw
            .split_once("const shell = ")
            .unwrap()
            .1
            .split_once(", cache =")
            .unwrap()
            .0;
        let paths: Vec<&str> = serde_json::from_str(raw).unwrap();
        assert!(!paths.is_empty());
        for path in paths.into_iter().chain(["/marble.js", "/serial.js"]) {
            assert!(
                matches!(path, "/" | "/index.html" | "/station.js")
                    || asset(path).is_some_and(|(_, b)| !b.is_empty()),
                "{path}"
            );
        }
        assert!(asset("/../Cargo.toml").is_none());
    }
}
