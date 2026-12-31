//! Native USB serial transport for one audited capture.
use obs_core::board::{self, Board};
use std::{
    fs::OpenOptions,
    io::{BufReader, Read, Write},
    time::Duration,
};
type R<T> = Result<T, String>;
struct Link<T>(BufReader<T>);
impl<T: Read + Write> Link<T> {
    fn send(&mut self, s: &str) -> R<()> {
        writeln!(self.0.get_mut(), "{s}").map_err(|e| e.to_string())
    }
    fn take(&mut self, b: &mut [u8]) -> R<()> {
        self.0.read_exact(b).map_err(|e| e.to_string())
    }
    fn line(&mut self) -> R<String> {
        let mut line = vec![];
        for _ in 0..4096 {
            let mut c = [0];
            self.take(&mut c)?;
            if c[0] == b'\n' {
                if line.is_empty() {
                    continue;
                }
                let line = String::from_utf8_lossy(&line).trim().to_string();
                if line.starts_with("ERR") {
                    return Err(line);
                }
                return Ok(line);
            }
            line.push(c[0])
        }
        Err("response too long".into())
    }
    fn query(&mut self, s: &str) -> R<String> {
        self.send(s)?;
        self.line()
    }
    fn capture(&mut self, lo: u16, n: usize, timing: [u32; 4]) -> R<Vec<u8>> {
        let id = self.query("FSID")?;
        if id.split_ascii_whitespace().any(|x| x == "rx_iq=0") {
            return Err("Board reports no RF IQ support. Use board-check for diagnostics.".into());
        }
        let b = Board::identify(&id, lo)?;
        let burst = b.burst(n, timing)?;
        let boot = board::audit(&self.query("TXAUDIT")?, None)?;
        let temp = self
            .query("TEMP")?
            .split_whitespace()
            .nth(1)
            .and_then(|v| v.parse::<f64>().ok())
            .ok_or("temperature")?;
        if !temp.is_finite() || temp >= b.max_temp {
            return Err("cooling".into());
        }
        for command in b.commands() {
            self.query(&command)?;
        }
        self.send(&burst)?;
        let mut data = Vec::new();
        let mut count = 0;
        loop {
            let mut first = [0];
            self.take(&mut first)?;
            if first[0] == b'\n' {
                board::finish(&self.line()?, n, count)?;
                break;
            }
            if first[0] != b'F' || count >= n {
                return Err("unexpected burst response".into());
            }
            let mut raw = vec![0u8; 52];
            raw[0] = first[0];
            self.take(&mut raw[1..])?;
            let len = u32::from_le_bytes(raw[48..52].try_into().unwrap()) as usize;
            if len != 16380 || &raw[..4] != b"FSB1" {
                return Err("invalid snapshot header".into());
            }
            raw.resize(len + 56, 0);
            self.take(&mut raw[52..])?;
            data.extend(b.wrap(&raw, super::time())?);
            count += 1;
        }
        board::audit(&self.query("TXAUDIT")?, Some(boot))?;
        Ok(data)
    }
}
pub mod check;
fn connect(path: &str) -> R<Link<Box<dyn serialport::SerialPort>>> {
    let mut port = serialport::new(path, 921600)
        .timeout(Duration::from_millis(1500))
        .dtr_on_open(false)
        .open()
        .map_err(|e| e.to_string())?;
    let _ = port.write_request_to_send(false);
    std::thread::sleep(Duration::from_millis(300));
    let mut p = Link(BufReader::new(port));
    let mut synced = false;
    for _ in 0..5 {
        let nonce = format!("SYNC {}", (super::time() * 1000.) as u64 % 1000000000);
        p.0.get_ref()
            .clear(serialport::ClearBuffer::Input)
            .map_err(|e| e.to_string())?;
        p.send(&format!("\n{nonce}"))?;
        for _ in 0..12 {
            match p.line() {
                Ok(s) if s.contains(&nonce) => {
                    synced = true;
                    break;
                }
                Err(_) => break,
                _ => (),
            }
        }
        if synced {
            break;
        }
    }
    if !synced {
        return Err("no response to SYNC".into());
    }
    p.0.get_mut()
        .set_timeout(Duration::from_secs(6))
        .map_err(|e| e.to_string())?;
    Ok(p)
}
pub fn record(path: &str, file: &str, lo: u16, n: usize) -> R<()> {
    if std::path::Path::new(file).exists() {
        return Err("output already exists".into());
    }
    let mut p = connect(path)?;
    let data = p.capture(lo, n, [800000, 0, 0, 197920])?;
    write_new(file, &data)?;
    println!("{}", observatory_engine::analyze("inspect", &data)?);
    Ok(())
}
fn write_new(file: &str, data: &[u8]) -> R<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(file).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(super) struct Fake {
        input: std::io::Cursor<Vec<u8>>,
        out: Vec<u8>,
    }
    impl Fake {
        pub(super) fn new(bytes: &[u8]) -> Self {
            Self {
                input: std::io::Cursor::new(bytes.to_vec()),
                out: vec![],
            }
        }
    }
    impl Read for Fake {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = b.len().min(51);
            self.input.read(&mut b[..n])
        }
    }
    impl Write for Fake {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.out.write(b)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn real_frame_fragmented() {
        let data = include_bytes!("../../../samples/ble_2404.bin");
        let audit = "TXAUDIT rx_only=1 boot_cal_tones=54 after_boot_blocked=0";
        let mut input =
            format!("FSID chip=esp32c6 cpu_mhz=160\n{audit}\nTEMP 40.0\nOK\nOK\nOK\nOK\nOK\n")
                .into_bytes();
        input.extend(&data[13..16449]);
        input.extend(format!("\nTBEND done sent=1 tones_after=0\n{audit}\n").as_bytes());
        let mut link = Link(BufReader::new(Fake {
            input: std::io::Cursor::new(input),
            out: vec![],
        }));
        let result = link.capture(2404, 1, [800000, 0, 0, 197920]).unwrap();
        assert_eq!(&result[13..], &data[13..16449]);
        assert_eq!(
            String::from_utf8(link.0.into_inner().out).unwrap(),
            "FSID\nTXAUDIT\nTEMP\nANT 1\nBANDWIDTH 14\nFREQ 2437\nGAIN MANUAL 75\nFREQ 2404\nTB 1 16380 6 4 15 800000 0 0 197920\nTXAUDIT\n"
        );
    }
}
