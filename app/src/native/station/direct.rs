//! Direct C6 receiver. Credentials and per-boot keys cross trusted USB only.
//! Host-initiated UDP needs no listening service on the LAN.
use super::*;
use chacha20poly1305::{AeadInPlace, ChaCha20Poly1305, KeyInit, Nonce};
use std::{
    fs,
    net::{Ipv4Addr, UdpSocket},
    sync::mpsc,
    thread,
};

pub(super) const BLOCKS: u32 = 2048;
const LOST: Duration = Duration::from_secs(3);

#[derive(Clone)]
pub(super) struct Heartbeat {
    id: [u8; 16],
    seen: Instant,
    epoch: u32,
    polls: u32,
    peak: u32,
    queued: u32,
    complete: bool,
}
impl Heartbeat {
    pub(super) fn status(&self, s: &Station) -> Value {
        let ms = self.seen.elapsed();
        json!([{"id":format!("c6-{:08x}",word(&self.id,0)),"source":"D0 ADC12","hardware":["esp32-c6"],
         "transport":"wifi-direct","rf_iq":false,"online":!self.complete && ms<LOST,
         "age_ms":ms.as_millis(),"last_seen":s.last_seen,"heartbeats":self.polls,"blocks":s.blocks,
         "samples":s.blocks*32,"registrations":s.registrations,"backlog":self.queued,
         "peak_backlog":self.peak,"complete":self.complete}])
    }
}
fn accept(s: &mut Station, b: &[u8; 220]) -> Checked<()> {
    let id: [u8; 16] = b[..16].try_into().unwrap();
    let (cursor, produced, epoch, kind) = (word(b, 16), word(b, 20), word(b, 24), word(b, 28));
    if cursor != s.blocks
        || produced > BLOCKS
        || produced < cursor
        || produced - cursor > 33
        || !(1..=5).contains(&epoch)
        || kind > 2
        || (kind == 2) != (cursor == BLOCKS)
        || (kind == 1 && produced == cursor)
        || (kind != 1 && b[32..].iter().any(|v| *v != 0))
    {
        return Err("invalid progress");
    }
    let mut draft = s.clone();
    let mut beat = draft.lan.clone().unwrap_or(Heartbeat {
        id,
        seen: Instant::now(),
        epoch: 0,
        polls: 0,
        peak: 0,
        queued: 0,
        complete: false,
    });
    if beat.id != id || epoch < beat.epoch || beat.complete {
        return Err("identity or epoch mismatch");
    }
    if epoch != beat.epoch {
        beat.epoch = epoch;
        draft.lan = Some(beat.clone());
        let mut reg = *b"SX79........";
        reg[4..8].copy_from_slice(&word(&id, 0).max(1).to_le_bytes());
        reg[8..].copy_from_slice(&cursor.to_le_bytes());
        draft.register(reg)?;
    }
    if kind == 1 {
        draft.upload(b[32..].try_into().unwrap())?
    }
    beat.polls += 1;
    beat.seen = Instant::now();
    beat.queued = produced - draft.blocks;
    beat.peak = beat.peak.max(produced - cursor);
    beat.complete = kind == 2;
    draft.lan = Some(beat);
    draft.last_seen = time();
    *s = draft;
    Ok(())
}

fn nonce(label: &[u8; 4], seq: u64) -> Nonce {
    let mut value = Nonce::default();
    value[..4].copy_from_slice(label);
    value[4..].copy_from_slice(&seq.to_le_bytes());
    value
}
fn request(cipher: &ChaCha20Poly1305, seq: u64, blocks: u32) -> [u8; 28] {
    let mut out = [0; 28];
    out[..8].copy_from_slice(&seq.to_le_bytes());
    out[8..12].copy_from_slice(&blocks.to_le_bytes());
    let tag = cipher
        .encrypt_in_place_detached(&nonce(b"REQ8", seq), b"SLOS80", &mut out[8..12])
        .unwrap();
    out[12..].copy_from_slice(&tag);
    out
}
fn open(cipher: &ChaCha20Poly1305, seq: u64, data: &[u8]) -> Option<[u8; 220]> {
    if data.len() != 244 || wide(data, 0) != seq {
        return None;
    }
    let mut body: [u8; 220] = data[8..228].try_into().ok()?;
    cipher
        .decrypt_in_place_detached(
            &nonce(b"RSP8", seq),
            b"SLOS80",
            &mut body,
            (&data[228..]).into(),
        )
        .ok()?;
    Some(body)
}
fn local_salt() -> Checked<[u8; 16]> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .ok_or("profile")?;
    let dir = std::path::PathBuf::from(dir).join(".spacexway");
    fs::create_dir_all(&dir).map_err(|_| "profile directory")?;
    let path = dir.join("station-salt-v1");
    if !path.try_exists().map_err(|_| "station salt")? {
        let mut seed = [0; 16];
        getrandom::getrandom(&mut seed).map_err(|_| "system randomness")?;
        let mut f = fs::File::create_new(&path).map_err(|_| "create station salt")?;
        f.write_all(&seed)
            .and_then(|()| f.sync_all())
            .map_err(|_| "write station salt")?;
    }
    fs::read(path)
        .map_err(|_| "read station salt")?
        .try_into()
        .map_err(|_| "station salt length")
}
type Link = BufReader<Box<dyn serialport::SerialPort>>;
fn credential(r: &mut impl BufRead) -> Checked<Vec<u8>> {
    let mut value = Vec::new();
    r.take(66)
        .read_until(b'\n', &mut value)
        .map_err(|_| "configuration pipe")?;
    if value.pop() != Some(b'\n') {
        return Err("configuration line");
    }
    if value.last() == Some(&b'\r') {
        value.pop();
    }
    Ok(value)
}
fn provision(path: &str) -> Checked<(Link, ChaCha20Poly1305)> {
    let mut input = io::stdin().lock();
    if input.is_terminal() {
        return Err("private input pipe required");
    }
    let mut name = credential(&mut input)?;
    let mut key = credential(&mut input)?;
    if std::str::from_utf8(&name).is_err()
        || !(1..=32).contains(&name.len())
        || !(8..=63).contains(&key.len())
        || !key.iter().all(|b| (32..=126).contains(b))
    {
        return Err("invalid WPA2 configuration");
    }
    let mut material = [0; 48];
    getrandom::getrandom(&mut material[..32]).map_err(|_| "system randomness")?;
    material[32..].copy_from_slice(&local_salt()?);
    let cipher = ChaCha20Poly1305::new((&material[..32]).into());
    let mut link = BufReader::new(
        serialport::new(path, 115200)
            .timeout(Duration::from_secs(6))
            .open()
            .map_err(|_| "C6 port")?,
    );
    let start = Instant::now();
    while line(&mut link)? != "WAIT ST80" {
        if start.elapsed() > Duration::from_secs(12) {
            return Err("C6 startup");
        }
    }
    link.get_mut().write_all(b"ST80?").map_err(|_| "probe")?;
    while line(&mut link)? != "READY ST80" {
        if start.elapsed() > Duration::from_secs(18) {
            return Err("C6 handshake");
        }
    }
    let tx = link.get_mut();
    tx.write_all(&[name.len() as u8, key.len() as u8])
        .and_then(|_| tx.write_all(&name))
        .and_then(|_| tx.write_all(&key))
        .map_err(|_| "configure")?;
    name.fill(0);
    key.fill(0);
    if line(&mut link)? != "KEY80" {
        return Err("session handshake");
    }
    link.get_mut().write_all(&material).map_err(|_| "session")?;
    material.fill(0);
    link.get_mut()
        .set_timeout(Duration::from_secs(800))
        .map_err(|_| "serial timeout")?;
    Ok((link, cipher))
}

fn monitor(mut link: Link, tx: mpsc::Sender<Ipv4Addr>) -> Checked<()> {
    let mut edges = false;
    let mut timer = false;
    let mut complete = false;
    for _ in 0..48 {
        let msg = line(&mut link)?;
        let parts: Vec<_> = msg.split_ascii_whitespace().collect();
        let n = |x: &str| x.parse::<u32>().map_err(|_| "invalid board receipt");
        match parts.as_slice() {
            ["SCAN", c, _, r] => {
                println!("SCAN {} {}", n(c)?, r.parse::<i8>().map_err(|_| "signal")?)
            }
            ["WPA2", c, "1"] => println!("WPA2 {}", n(c)?),
            ["DHCP", "4", _, "1"] => println!("DHCP 4"),
            ["LAN", a] => {
                let ip = a.parse::<Ipv4Addr>().map_err(|_| "address")?;
                if !ip.is_private() {
                    return Err("private LAN required");
                }
                tx.send(ip).map_err(|_| "station closed")?;
            }
            ["OFFLINE", cursor, code] => println!("OFFLINE {} {}", n(cursor)?, n(code)?),
            ["DIRECT", "2048", epoch, peak, injected] if timer && !complete => {
                complete = true;
                println!("DIRECT 2048 {} {} {}", n(epoch)?, n(peak)?, n(injected)?)
            }
            ["EDGES", shortest, longest, span] => {
                let (lo, hi, span) = (n(shortest)?, n(longest)?, n(span)?);
                println!("EDGES {lo} {hi} {span}");
                let expected = (BLOCKS * 32 - 1) * 10_000;
                edges = lo >= 9500
                    && lo <= hi
                    && hi <= 10500
                    && span.abs_diff(expected) <= 500 + expected / 10_000;
            }
            ["TIMER", samples, peak, slow] => {
                timer = edges && n(samples)? == BLOCKS * 32;
                println!("TIMER {} {} {}", n(samples)?, n(peak)?, n(slow)?)
            }
            ["END", "ST80"] if complete => return Ok(()),
            ["FAIL", code] => {
                println!("FAIL {}", n(code)?);
                return Err("C6 direct failure");
            }
            _ => return Err("invalid C6 status"),
        }
        io::stdout().flush().map_err(|_| "console")?;
    }
    Err("no board end")
}

// Drain stale datagrams without issuing a new poll. A response arriving
// just after a timeout must not push every subsequent poll one packet behind.
fn current(
    sock: &UdpSocket,
    cipher: &ChaCha20Poly1305,
    seq: u64,
    rejected: &mut u32,
) -> Checked<Option<[u8; 220]>> {
    let cutoff = Instant::now() + Duration::from_millis(320);
    let mut bytes = [0; 512];
    while let Some(left) = cutoff.checked_duration_since(Instant::now()) {
        if left.is_zero() {
            break;
        }
        sock.set_read_timeout(Some(left))
            .map_err(|_| "receive deadline")?;
        match sock.recv(&mut bytes) {
            Ok(n) => {
                if let Some(packet) = open(cipher, seq, &bytes[..n]) {
                    return Ok(Some(packet));
                } else {
                    *rejected = rejected.saturating_add(1)
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    Ok(None)
}

fn receive(path: &str, trial: bool, state: Shared) -> Checked<()> {
    let (link, cipher) = provision(path)?;
    let (tx, leases) = mpsc::channel();
    let board = thread::spawn(move || monitor(link, tx));
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| "datagram socket")?;
    let bind = |ip| sock.connect((ip, 7980)).map_err(|_| "private peer");
    bind(
        leases
            .recv_timeout(Duration::from_secs(110))
            .map_err(|_| "no private lease")?,
    )?;
    let start = Instant::now();
    let mut paused = false;
    let mut deferred = false;
    let mut rejected = 0;
    let mut timeouts = 0u32;
    let mut prior = 0;
    let mut reported = 0;
    let mut deadline = Instant::now();
    let mut finished = false;
    for seq in 1..u64::MAX {
        if board.is_finished()
            || start.elapsed() > Duration::from_secs(780)
            || deadline.elapsed() > Duration::from_secs(35)
        {
            break;
        }
        while let Ok(ip) = leases.try_recv() {
            bind(ip)?;
        }
        let next = state.lock().unwrap().blocks;
        if trial && next == 64 && !paused {
            paused = true;
            println!("PAUSE 64");
            thread::sleep(Duration::from_secs(6));
        }
        let poll = request(&cipher, seq, next);
        if sock.send(&poll).is_err() {
            thread::sleep(Duration::from_millis(120));
            continue;
        }
        if trial && next == 128 && !deferred {
            deferred = true;
            println!("DEFER 128");
            thread::sleep(Duration::from_millis(360));
            continue;
        }
        let Some(body) = current(&sock, &cipher, seq, &mut rejected)? else {
            timeouts += 1;
            thread::sleep(Duration::from_millis(30));
            continue;
        };
        let mut s = state.lock().unwrap();
        accept(&mut s, &body)?;
        deadline = Instant::now();
        let h = s.lan.as_ref().unwrap();
        if prior != h.epoch {
            println!("REGISTER {} {}", next, h.epoch);
            prior = h.epoch;
        }
        if s.blocks >= reported + 128 || h.complete {
            reported = s.blocks;
            println!(
                "LIVE {} {} {} {}",
                s.blocks,
                h.polls,
                h.peak,
                start.elapsed().as_millis()
            );
        }
        let queued = h.queued;
        if h.complete {
            finished = true;
            break;
        }
        drop(s);
        thread::sleep(Duration::from_millis(if queued > 0 { 10 } else { 90 }));
    }
    println!("POLL {rejected} {timeouts}");
    if !finished && !board.is_finished() {
        return Err("no authenticated progress before deadline");
    }
    board.join().map_err(|_| "monitor stopped")??;
    if !finished {
        return Err("missing completion");
    }
    println!("END ST80");
    Ok(())
}
pub(crate) fn run(path: &str, trial: bool) -> Result<(), String> {
    let api = Server::http(("127.0.0.1", 8080)).map_err(|_| "local receiver port busy")?;
    let state = Shared::default();
    let copy = state.clone();
    thread::spawn(move || serve(api, 8080, copy));
    receive(path, trial, state).map_err(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_preserves_significant_spaces() {
        assert_eq!(credential(&mut &b" abc  \r\n"[..]).unwrap(), b" abc  ");
        assert!(credential(&mut &b"partial"[..]).is_err());
    }
    #[test]
    fn authentic_reply_bound_to_request() {
        let cipher = ChaCha20Poly1305::new((&[5u8; 32]).into());
        let req = request(&cipher, 3, 12);
        let mut cursor: [u8; 4] = req[8..12].try_into().unwrap();
        cipher
            .decrypt_in_place_detached(
                &nonce(b"REQ8", 3),
                b"SLOS80",
                &mut cursor,
                (&req[12..]).into(),
            )
            .unwrap();
        assert_eq!(u32::from_le_bytes(cursor), 12);
        let mut response = [0u8; 244];
        response[..8].copy_from_slice(&3u64.to_le_bytes());
        let tag = cipher
            .encrypt_in_place_detached(&nonce(b"RSP8", 3), b"SLOS80", &mut response[8..228])
            .unwrap();
        response[228..].copy_from_slice(&tag);
        assert_eq!(open(&cipher, 3, &response), Some([0u8; 220]));
        assert!(open(&cipher, 4, &response).is_none());
        assert!(open(&cipher, 3, &response[..243]).is_none());
        response[51] ^= 1;
        assert!(open(&cipher, 3, &response).is_none());
    }
    #[test]
    fn stable_alias_across_resume_heartbeat_expiry_and_reboot() {
        let mut state = Station::default();
        let mut beat = [0u8; 220];
        beat[0] = 7;
        beat[24] = 1;
        accept(&mut state, &beat).unwrap();
        let old = state.snapshot("/api/stations").unwrap();
        assert_eq!(old[0]["online"], true);
        state.lan.as_mut().unwrap().seen -= LOST;
        assert_eq!(state.snapshot("/api/stations").unwrap()[0]["online"], false);
        beat[24] = 2;
        accept(&mut state, &beat).unwrap();
        assert_eq!(state.registrations, 2);
        let mut fresh = Station::default();
        accept(&mut fresh, &beat).unwrap();
        assert_eq!(
            fresh.snapshot("/api/stations").unwrap()[0]["id"],
            old[0]["id"]
        );
        beat[24] = 1;
        assert!(accept(&mut state, &beat).is_err());
        beat[24] = 3;
        beat[15] = 2;
        assert!(accept(&mut state, &beat).is_err());
        beat[15] = 0;
        beat[28] = 1;
        beat[20] = 1;
        assert!(accept(&mut state, &beat).is_err());
        assert_eq!(state.registrations, 2);
        assert_eq!(state.lan.unwrap().polls, 2);
    }
    #[test]
    fn drain_late_datagram_before_matching_response() {
        let host = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let device = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        host.connect(device.local_addr().unwrap()).unwrap();
        let cipher = ChaCha20Poly1305::new((&[3u8; 32]).into());
        for seq in [9u64, 10] {
            let mut msg = [0u8; 244];
            msg[..8].copy_from_slice(&seq.to_le_bytes());
            msg[8] = seq as u8;
            let tag = cipher
                .encrypt_in_place_detached(&nonce(b"RSP8", seq), b"SLOS80", &mut msg[8..228])
                .unwrap();
            msg[228..].copy_from_slice(&tag);
            device.send_to(&msg, host.local_addr().unwrap()).unwrap();
        }
        let mut rejected = 0;
        let response = current(&host, &cipher, 10, &mut rejected).unwrap().unwrap();
        assert_eq!((response[0], rejected), (10, 1));
    }

    // The synthetic fixture is deliberately separate from the hardware receipts.
    #[test]
    fn full_window_rejects_duplicates_and_gaps_before_commit() {
        use super::super::tests::{packet, seal};
        let mut station = Station::default();
        let mut body = [0u8; 220];
        body[0] = 7;
        body[28] = 1;
        for i in 0..BLOCKS {
            body[16..20].copy_from_slice(&i.to_le_bytes());
            body[20..24].copy_from_slice(&(i + 1).to_le_bytes());
            body[24] = if i >= 256 { 2 } else { 1 };
            let mut block = packet(i);
            if i == 256 || i == 1130 {
                for offset in [44, 48] {
                    block[offset] = 1;
                    seal(&mut block);
                    body[32..].copy_from_slice(&block);
                    assert!(accept(&mut station, &body).is_err());
                    assert_eq!(station.blocks, i);
                    assert_eq!(station.lan.as_ref().unwrap().polls, i);
                    block[offset] = 0;
                }
                seal(&mut block);
            }
            body[32..].copy_from_slice(&block);
            accept(&mut station, &body).unwrap();
            assert!(accept(&mut station, &body).is_err());
        }
        assert_eq!(station.blocks, BLOCKS);
        assert_eq!(station.registrations, 2);
        assert!(!station.lan.as_ref().unwrap().complete);
        body[16..20].copy_from_slice(&BLOCKS.to_le_bytes());
        body[28] = 2;
        body[32..].fill(0);
        accept(&mut station, &body).unwrap();
        assert!(accept(&mut station, &body).is_err());
        let summary = station.snapshot("/api/stations").unwrap();
        assert_eq!(summary[0]["complete"], true);
        assert_eq!(summary[0]["samples"], 65536);
        assert_eq!(summary[0]["heartbeats"], BLOCKS + 1);
    }
    #[test]
    fn heartbeat_boundaries() {
        for (next, produced, kind, ok) in [
            (0, 34, 0, false),
            (0, 33, 0, true),
            (0, 1, 2, false),
            (1, 1, 0, false),
            (0, 0, 1, false),
        ] {
            let mut state = Station::default();
            let mut beat = [0u8; 220];
            beat[0] = 1;
            beat[16] = next;
            beat[20] = produced;
            beat[24] = 1;
            beat[28] = kind;
            assert_eq!(accept(&mut state, &beat).is_ok(), ok);
        }
    }
}
