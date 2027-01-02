use observatory_engine::{Demo, VERSION, analyze, assets};
use serde_json::json;
use std::{
    fs,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Request, Response, Server};
mod serial;
mod station;
fn time() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}
fn send(q: Request, code: u16, kind: &str, body: impl Into<Vec<u8>>) {
    let mut r = Response::from_data(body.into()).with_status_code(code);
    for (k, v) in [
        ("Content-Type", kind),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        (
            "Content-Security-Policy",
            "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data: blob:; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
    ] {
        r.add_header(Header::from_bytes(k, v).unwrap())
    }
    let _ = q.respond(r);
}
const JSON: &str = "application/json; charset=utf-8";
fn handle(mut q: Request, lang: &str, demo: &mut Demo, port: u16) {
    let header = |k: &'static str| {
        q.headers()
            .iter()
            .find(|h| h.field.equiv(k))
            .map(|h| h.value.as_str())
            .unwrap_or("")
    };
    let host = header("Host");
    let method = q.method().as_str().to_owned();
    let url = q.url().to_owned();
    let path = url.split('?').next().unwrap();
    if (host != format!("127.0.0.1:{port}")
        && host != format!("localhost:{port}")
        && !(port == 80 && matches!(host, "localhost" | "127.0.0.1")))
        || (!header("Origin").is_empty() && header("Origin") != format!("http://{host}"))
        || !matches!(header("Sec-Fetch-Site"), "" | "same-origin" | "none")
    {
        return send(q, 403, JSON, r#"{"error":"origin"}"#);
    }
    if method == "GET" && matches!(path, "/api/frame.png" | "/api/frame.bmp") {
        return match demo.picture(&url, time()) {
            Ok(bytes) => send(
                q,
                200,
                if path.ends_with(".bmp") {
                    "image/bmp"
                } else {
                    "image/png"
                },
                bytes,
            ),
            Err(e) => send(q, 400, JSON, json!({"error":e}).to_string()),
        };
    }
    if method == "GET"
        && let Some(s) = assets::localized(path, lang, false)
    {
        let mime = match path.rsplit('.').next().unwrap() {
            "js" => "text/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "svg" => "image/svg+xml",
            "webmanifest" => "application/manifest+json",
            _ => "text/html; charset=utf-8",
        };
        return send(q, 200, mime, s);
    }
    let mut body = String::new();
    if method == "POST"
        && (!header("Content-Type")
            .split(';')
            .next()
            .unwrap()
            .eq_ignore_ascii_case("application/json")
            || q.body_length().unwrap_or(16385) > 16384
            || q.as_reader().take(16385).read_to_string(&mut body).is_err())
    {
        return send(q, 400, JSON, r#"{"error":"JSON body required"}"#);
    }
    match demo.request(&method, &url, &body, time()) {
        Ok(s) => send(
            q,
            200,
            if path.ends_with(".csv") {
                "text/csv; charset=utf-8"
            } else {
                JSON
            },
            s,
        ),
        Err(e) => send(
            q,
            if e == "not found" { 404 } else { 400 },
            JSON,
            json!({"error":e}).to_string(),
        ),
    }
}
fn serve(lang: &str, port: u16) -> Result<(), String> {
    let server = Server::http(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let mut demo = Demo::new(time())?;
    println!("ESP32 Space Observatory {VERSION} · DEMO · http://127.0.0.1:{port}/");
    for q in server.incoming_requests() {
        handle(q, lang, &mut demo, port)
    }
    Ok(())
}
fn web(lang: &str) -> std::io::Result<()> {
    let root = Path::new("dist/web");
    fs::create_dir_all(root)?;
    for &(path, _) in assets::FILES {
        let name = match path {
            "/" => "index.html",
            "/kiosk" => "kiosk.html",
            s => &s[1..],
        };
        fs::write(
            root.join(name),
            assets::localized(path, lang, true).unwrap(),
        )?;
    }
    fs::write(root.join("boot.js"), include_str!("boot.js"))
}
pub fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut lang = "en".to_owned();
    if let Some(i) = args.iter().position(|q| q == "--lang") {
        if args.len() <= i + 1 {
            return Err("en | zh-CN | ja".into());
        }
        args.remove(i);
        lang = args.remove(i)
    }
    let title = match lang.as_str() {
        "zh-CN" => "空间观测站 · 仅接收 · 合成信号演示",
        "ja" => "宇宙観測所 · 受信専用 · 合成信号デモ",
        "en" => "Space Observatory · receive only · synthetic demo",
        _ => return Err("en | zh-CN | ja".into()),
    };
    let cmd = args.first().map(String::as_str).unwrap_or("--help");
    match cmd {
        "--version" | "version" => println!("{VERSION}"),
        "--help" | "-h" => println!(
            "{title} {VERSION}\nobservatory --demo [--port 8080] [--lang en|zh-CN|ja]\nweb [--lang en|zh-CN|ja]\ndirect C6_PORT [--trial]\nstation S3_PORT --port HTTP_PORT\nboard-check PORT\nboard-wave PORT NEW_JSON\ncapture PORT NEW_FILE LO COUNT\ninspect FILE | lte FILE LO PPM | tower FILE LO PPM | ble FILE LO CH | nr FILE LO PPM SCS | nr-decode FILE MHz SCS PPM PCI... | sdars FILE PPM [--control] | d2c FILE PPM [MHz] | plan FILE PPM MHz\nlte-mib HEX PORTS | lte-sib1 HEX | nr-sib1 HEX | plmn CODE"
        ),
        "--demo" => {
            let port = match &args[1..] {
                [] => 8080,
                [p, n] if p == "--port" => {
                    n.parse::<u16>().ok().filter(|n| *n > 0).ok_or("port")?
                }
                _ => return Err("--demo [--port 8080]".into()),
            };
            serve(&lang, port)?
        }
        "direct" => match &args[1..] {
            [dev] => station::direct::run(dev, false)?,
            [dev, mode] if mode == "--trial" => station::direct::run(dev, true)?,
            _ => return Err("direct C6_PORT [--trial]".into()),
        },
        "station" => {
            let [_, device, flag, port] = &args[..] else {
                return Err("station S3_PORT --port HTTP_PORT".into());
            };
            if flag != "--port" {
                return Err("--port required".into());
            }
            station::run(device, port.parse().map_err(|_| "port")?)?
        }
        "board-wave" => {
            let [_, port, file] = &args[..] else {
                return Err("board-wave PORT NEW_JSON".into());
            };
            serial::check::save_wave(port, file)?
        }
        "board-check" => {
            let [_, port] = &args[..] else {
                return Err("board-check PORT".into());
            };
            serial::check::run(port)?
        }
        "capture" => {
            let [_, port, path, lo, count] = args.as_slice() else {
                return Err("capture PORT NEW_FILE LO COUNT".into());
            };
            serial::record(
                port,
                path,
                lo.parse().map_err(|_| "LO")?,
                count.parse().map_err(|_| "COUNT")?,
            )?
        }
        "web" => web(&lang).map_err(|e| e.to_string())?,
        _ => {
            let data = if matches!(
                cmd,
                "inspect" | "nr-decode" | "ble" | "nr" | "plan" | "d2c" | "sdars" | "lte" | "tower"
            ) {
                if args.len() < 2 {
                    return Err("FILE".into());
                }
                fs::read(args.remove(1)).map_err(|e| e.to_string())?
            } else {
                vec![]
            };
            println!("{}", analyze(&args.join(" "), &data)?)
        }
    }
    Ok(())
}
#[test]
fn loopback() {
    use std::io::Write;
    let server = Server::http(("127.0.0.1", 0)).unwrap();
    let addr = server.server_addr().to_ip().unwrap();
    let worker = std::thread::spawn(move || {
        let mut d = Demo::new(1750000000.).unwrap();
        for q in server.incoming_requests().take(6) {
            handle(q, "zh-CN", &mut d, addr.port())
        }
    });
    let call = |method: &str, path: &str, body: &str, origin: &str| {
        let mut socket = std::net::TcpStream::connect(addr).unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        write!(socket,"{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{origin}Connection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        response
    };
    assert!(call("GET", "/", "", "").contains("空间观测站"));
    assert!(call("GET", "/api/sky", "", "").contains("DEMOSAT-"));
    assert!(call("POST", "/api/rx/pause", r#"{"paused":true}"#, "").contains("200 OK"));
    assert!(call("GET", "/api/state", "", "").contains("\"paused\":true"));
    assert!(
        call(
            "POST",
            "/api/rx/pause",
            r#"{"paused":false}"#,
            "Origin: https://example.org\r\n"
        )
        .contains("403 Forbidden")
    );
    assert!(call("GET", "/unknown", "", "").contains("404 Not Found"));
    worker.join().unwrap();
}
