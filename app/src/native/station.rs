//! Live, local SLOS receiver. No demo stations, geolocation or RF IQ claims.
use super::{JSON, send, time};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiny_http::Server;

pub(super) mod direct;
type Checked<T> = Result<T, &'static str>;
const LIMIT: u32 = 1024;
const PERIOD_NS: u32 = 10_000_000;
const BYTES: usize = 188;

#[derive(Default, Clone)]
struct Station {
    lan: Option<direct::Heartbeat>,
    session: Option<u32>,
    registrations: u32,
    blocks: u32,
    last_us: u64,
    last_seen: f64,
    latest: [u16; 32],
}
fn word(b: &[u8], start: usize) -> u32 {
    u32::from_le_bytes(b[start..start + 4].try_into().unwrap())
}
fn wide(b: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(b[start..start + 8].try_into().unwrap())
}
fn decode<const N: usize>(s: &str) -> Checked<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return Err("record length");
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| "record digit")?;
    }
    Ok(out)
}
impl Station {
    fn limit(&self) -> u32 {
        if self.lan.is_some() {
            direct::BLOCKS
        } else {
            LIMIT
        }
    }
    fn register(&mut self, b: [u8; 12]) -> Checked<()> {
        let id = word(&b, 4);
        let cursor = word(&b, 8);
        if &b[..4] != b"SX79"
            || id == 0
            || self.session.is_some_and(|s| s != id)
            || cursor >= self.limit()
            || (cursor != self.blocks && cursor + 1 != self.blocks)
            || self.registrations >= 5
        {
            return Err("invalid registration");
        }
        self.session = Some(id);
        self.registrations += 1;
        self.last_seen = time();
        Ok(())
    }
    fn upload(&mut self, b: [u8; BYTES]) -> Checked<()> {
        let block = &b[16..184];
        let us = wide(block, 16);
        if self.blocks >= self.limit()
            || &b[..4] != b"SLW1"
            || Some(word(&b, 4)) != self.session
            || word(&b, 8) != self.blocks
            || b[12..16] != [0; 4]
            || crc32fast::hash(&b[..184]) != word(&b, 184)
            || &block[..4] != b"SLB2"
            || word(block, 4) != 1
            || wide(block, 8) != u64::from(self.blocks) * 32 + 1
            || us <= self.last_us
            || word(block, 24) != PERIOD_NS
            || block[28..36] != [0; 8]
            || crc32fast::hash(&block[..164]) != word(block, 164)
        {
            return Err("invalid telemetry");
        }
        let mut values = [0u16; 32];
        for (i, v) in values.iter_mut().enumerate() {
            let adc = word(block, 36 + i * 4);
            if adc > 4095 {
                return Err("ADC range");
            }
            *v = adc as u16;
        }
        self.latest = values;
        self.last_us = us;
        self.blocks += 1;
        self.last_seen = time();
        Ok(())
    }
    fn snapshot(&self, path: &str) -> Option<Value> {
        match path {
            "/api/stations" if self.session.is_none() => Some(json!([])),
            "/api/stations" if self.lan.is_some() => self.lan.as_ref().map(|h| h.status(self)),
            "/api/stations" => Some(
                json!([{"id":"slos-c6","name":"SpaceXway SLOS","hardware":["esp32-c6","esp32-s3"],
       "last_seen":self.last_seen,"source":"D0 ADC12","rf_iq":false,"blocks":self.blocks,
       "samples":self.blocks*32,"registrations":self.registrations,"complete":self.blocks==LIMIT}]),
            ),
            "/api/stations/slos-c6/latest" if self.blocks > 0 => {
                Some(json!({"first":(self.blocks-1)*32+1,
       "start_us":self.last_us,"period_ns":PERIOD_NS,"format":"adc12","values":self.latest}))
            }
            _ => None,
        }
    }
}
type Shared = Arc<Mutex<Station>>;
fn serve(server: Server, port: u16, state: Shared) {
    let host = format!("127.0.0.1:{port}");
    for q in server.incoming_requests() {
        let header = |key: &'static str| {
            q.headers()
                .iter()
                .find(|h| h.field.equiv(key))
                .map(|h| h.value.as_str())
                .unwrap_or("")
        };
        let (code, value) = if header("Host") != host
            || (!header("Origin").is_empty() && header("Origin") != format!("http://{host}"))
            || !matches!(header("Sec-Fetch-Site"), "" | "same-origin" | "none")
        {
            (403, json!({"error":"origin"}))
        } else if q.method().as_str() != "GET" {
            (405, json!({"error":"GET only"}))
        } else if let Some(v) = state.lock().unwrap().snapshot(q.url()) {
            (200, v)
        } else {
            (404, json!({"error":"no sample or route"}))
        };
        send(q, code, JSON, value.to_string());
    }
}
fn line(r: &mut impl BufRead) -> Checked<String> {
    let mut text = String::new();
    r.take(400)
        .read_line(&mut text)
        .map_err(|_| "serial read")?;
    if !text.ends_with('\n') {
        return Err("missing or oversized record");
    }
    Ok(text.trim_end().to_owned())
}
fn bridge(path: &str, shared: &Shared) -> Checked<()> {
    let mut config = [0u8; 52];
    config[..2].copy_from_slice(&[18, 32]);
    let mut input = io::stdin().lock();
    if input.is_terminal() {
        return Err("private input pipe required");
    }
    for dst in [2..20, 20..52] {
        let s = line(&mut input)?;
        if s.len() != dst.len() || !s.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("invalid configuration");
        }
        config[dst].copy_from_slice(s.as_bytes());
    }
    let port = serialport::new(path, 115200)
        .timeout(Duration::from_secs(5))
        .open()
        .map_err(|_| "AP port")?;
    let mut link = BufReader::new(port);
    let start = Instant::now();
    while line(&mut link)? != "WAIT AP79" {
        if start.elapsed() > Duration::from_secs(10) {
            return Err("AP handshake");
        }
    }
    link.get_mut()
        .write_all(b"AP79?")
        .map_err(|_| "AP handshake")?;
    while line(&mut link)? != "READY AP79" {
        if start.elapsed() > Duration::from_secs(15) {
            return Err("AP ready");
        }
    }
    link.get_mut()
        .write_all(&config)
        .map_err(|_| "AP configure")?;
    config.fill(0);
    link.get_mut()
        .set_timeout(Duration::from_secs(100))
        .map_err(|_| "AP timeout")?;
    let mut up = false;
    let mut finished = false;
    for _ in 0..1040 {
        let msg = line(&mut link)?;
        if let Some(code) = msg.strip_prefix("FAIL ") {
            eprintln!(
                "AP79 failure {}",
                code.parse::<u8>().map_err(|_| "invalid AP error")?
            );
            return Err("AP failed");
        }
        if !up && msg == "AP UP 6" {
            up = true;
            println!("AP UP 6");
        } else if !up {
            return Err("AP startup");
        } else if finished {
            if msg != "END AP79" {
                return Err("incomplete station");
            }
            println!("END AP79");
            return Ok(());
        } else if let Some(s) = msg.strip_prefix("REG ") {
            let mut state = shared.lock().unwrap();
            state.register(decode(s)?)?;
            println!("REGISTER {}", state.blocks);
            drop(state);
            link.get_mut().write_all(b"+").map_err(|_| "register ACK")?;
        } else if let Some(s) = msg.strip_prefix("DATA ") {
            shared.lock().unwrap().upload(decode(s)?)?;
            link.get_mut().write_all(b"+").map_err(|_| "sample ACK")?;
        } else if let ["STORED", "1024", regs, retries] =
            msg.split_ascii_whitespace().collect::<Vec<_>>().as_slice()
        {
            let state = shared.lock().unwrap();
            if state.blocks != LIMIT || regs.parse::<u32>() != Ok(state.registrations) {
                return Err("station counters");
            }
            println!(
                "STORED {} {} {}",
                state.blocks,
                state.registrations,
                retries.parse::<u32>().map_err(|_| "retry count")?
            );
            finished = true;
        } else {
            return Err("unexpected station record");
        }
        io::stdout().flush().map_err(|_| "station console")?;
    }
    Err("incomplete transfer")
}
pub(super) fn run(path: &str, port: u16) -> Result<(), String> {
    let server = Server::http(("127.0.0.1", port)).map_err(|_| "loopback bind")?;
    let port = server
        .server_addr()
        .to_ip()
        .ok_or("loopback address")?
        .port();
    let state = Shared::default();
    let copy = state.clone();
    std::thread::spawn(move || serve(server, port, copy));
    println!("SPACEXWAY {port}");
    io::stdout().flush().map_err(|_| "station console")?;
    bridge(path, &state).map_err(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hello(id: u32, next: u32) -> [u8; 12] {
        let mut data = [0; 12];
        data[..4].copy_from_slice(b"SX79");
        data[4..8].copy_from_slice(&id.to_le_bytes());
        data[8..].copy_from_slice(&next.to_le_bytes());
        data
    }
    pub(super) fn seal(b: &mut [u8; BYTES]) {
        let inner = crc32fast::hash(&b[16..180]);
        b[180..184].copy_from_slice(&inner.to_le_bytes());
        let outer = crc32fast::hash(&b[..184]);
        b[184..].copy_from_slice(&outer.to_le_bytes());
    }
    pub(super) fn packet(seq: u32) -> [u8; BYTES] {
        let mut data = [0; BYTES];
        data[..4].copy_from_slice(b"SLW1");
        data[16..20].copy_from_slice(b"SLB2");
        for (offset, v) in [
            (4, 7u32),
            (8, seq),
            (20, 1),
            (24, seq * 32 + 1),
            (32, 100 + seq * 320000),
            (40, PERIOD_NS),
            (52, 4095),
        ] {
            data[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
        }
        seal(&mut data);
        data
    }
    #[test]
    fn no_virtual_station_or_duplicate_commit() {
        let mut s = Station::default();
        assert_eq!(s.snapshot("/api/stations"), Some(json!([])));
        assert!(s.snapshot("/api/stations/slos-c6/latest").is_none());
        assert!(s.upload(packet(0)).is_err());
        assert!(s.register(hello(7, 1)).is_err());
        s.register(hello(7, 0)).unwrap();
        s.upload(packet(0)).unwrap();
        assert!(s.register(hello(8, 1)).is_err());
        s.register(hello(7, 0)).unwrap();
        assert!(s.upload(packet(0)).is_err());
        assert!(s.upload(packet(2)).is_err());
        for n in 1..LIMIT {
            s.upload(packet(n)).unwrap();
        }
        assert!(s.upload(packet(LIMIT)).is_err());
        let x = s.snapshot("/api/stations").unwrap();
        assert_eq!(x[0]["samples"], 32768);
        assert_eq!(x[0]["registrations"], 2);
        assert_eq!(x[0]["rf_iq"], false);
        let v = s.snapshot("/api/stations/slos-c6/latest").unwrap();
        assert_eq!(v["first"], 32737);
        assert_eq!(v["values"][0], 4095);
    }
    #[test]
    fn reject_bad_crcs_wrong_direction_gaps_iq_and_out_of_range() {
        let mut s = Station::default();
        s.register(hello(7, 0)).unwrap();
        for index in [0, 4, 8, 12, 16, 20, 24, 40, 44, 48, 53, 180, 184] {
            let mut b = packet(0);
            b[index] ^= 0x80;
            if index < 180 {
                seal(&mut b)
            }
            if index == 180 {
                let outer = crc32fast::hash(&b[..184]);
                b[184..].copy_from_slice(&outer.to_le_bytes());
            }
            assert!(s.upload(b).is_err());
        }
        assert_eq!(s.blocks, 0);
        assert!(decode::<12>("00").is_err());
        assert!(line(&mut &b"no newline"[..]).is_err());
    }
    #[test]
    fn local_api_rejects_foreign_origins_and_writes() {
        let server = Server::http(("127.0.0.1", 0)).unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        std::thread::spawn(move || serve(server, addr.port(), Shared::default()));
        for (verb, origin, status) in [
            ("GET", "", "200 OK"),
            ("GET", "Origin: https://example.org\r\n", "403"),
            ("POST", "", "405"),
        ] {
            let mut c = std::net::TcpStream::connect(addr).unwrap();
            c.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
            write!(c,"{verb} /api/stations HTTP/1.1\r\nHost: {addr}\r\n{origin}Content-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            let mut response = String::new();
            c.read_to_string(&mut response).unwrap();
            assert!(response.lines().next().unwrap().contains(status));
        }
    }
}
