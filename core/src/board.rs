//! Receive-only protocol. No raw user-supplied command forwarding.
// Based on observatory/receiver.py, Copyright (C) 2026 Keven Crick. GPL-3.0-only
fn attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let mut values = line
        .split_ascii_whitespace()
        .filter_map(|q| q.split_once('='))
        .filter(|(k, _)| *k == name);
    let value = values.next()?.1;
    values.next().is_none().then_some(value)
}
pub fn audit(reply: &str, boot: Option<u32>) -> Result<u32, String> {
    let n = attr(reply, "boot_cal_tones")
        .and_then(|v| v.parse::<u32>().ok())
        .ok_or("missing audit")?;
    if !reply.starts_with("TXAUDIT ")
        || attr(reply, "rx_only") != Some("1")
        || attr(reply, "after_boot_blocked") != Some("0")
        || boot.is_some_and(|x| x != n)
    {
        return Err("receive-only audit failed".into());
    }
    Ok(n)
}
pub struct Board {
    pub cpu: u32,
    pub switch: bool,
    pub max_temp: f64,
    lo: u16,
}
impl Board {
    pub fn identify(line: &str, lo: u16) -> Result<Self, String> {
        let chip = attr(line, "chip").ok_or("missing chip")?;
        let (min, max, temp) = match chip {
            "esp32c6" => (1777, 2929, 65.),
            "esp32s3" => (1830, 2799, 68.),
            "esp32" => (1784, 2910, 65.),
            _ => return Err("unsupported chip".into()),
        };
        let cpu = attr(line, "cpu_mhz")
            .unwrap_or("160")
            .parse()
            .map_err(|_| "invalid clock")?;
        if !line.starts_with("FSID ") || !(min..=max).contains(&lo) || !matches!(cpu, 160 | 240) {
            return Err("unsupported tuning or clock".into());
        }
        Ok(Self {
            cpu,
            switch: attr(line, "has_rf_switch").map_or(chip == "esp32c6", |v| v == "1"),
            max_temp: temp,
            lo,
        })
    }
    pub fn commands(&self) -> Vec<String> {
        let mut q = vec![];
        if self.switch {
            q.push("ANT 1".into())
        }
        q.extend([
            "BANDWIDTH 14".into(),
            "FREQ 2437".into(),
            "GAIN MANUAL 75".into(),
            format!("FREQ {}", self.lo),
        ]);
        if self.lo < 1842 {
            q.push(format!("SY {} 1", self.lo as u32 * 1200))
        }
        q
    }
    pub fn burst(&self, count: usize, timing: [u32; 4]) -> Result<String, String> {
        let [int, frac, phi, w] = timing.map(u64::from);
        if !(1..=450).contains(&count)
            || !(800000..=6500000).contains(&int)
            || frac >= 65536
            || phi >= int
            || w >= int
        {
            return Err("invalid burst timing".into());
        }
        let hz = self.cpu as u64;
        let ticks = ((int << 16) + frac) * hz / 160;
        Ok(format!(
            "TB {count} 16380 6 4 15 {} {} {} {}",
            ticks >> 16,
            ticks & 65535,
            phi * hz / 160,
            w * hz / 160
        ))
    }
    pub fn wrap(&self, raw: &[u8], utc: f64) -> Result<Vec<u8>, String> {
        let size = raw.len();
        if !(56..=70000).contains(&size) || !utc.is_finite() {
            return Err("invalid snapshot".into());
        }
        let mut v = vec![b'F'];
        v.extend((size as u32 + 8).to_le_bytes());
        v.extend(utc.to_le_bytes());
        v.extend(raw);
        let f = crate::capture::frames(&v)?.remove(0);
        if f.mhz != self.lo
            || f.rate != 6
            || f.format != 4
            || f.samples != 16380
            || f.iq.len() != 16380
        {
            return Err("unexpected capture mode".into());
        }
        if self.cpu != 160 {
            let c = (f.cycles as u128 * 160 + (self.cpu / 2) as u128) / self.cpu as u128;
            let d = (f.duration as u64 * 160 / self.cpu as u64) as u32;
            v[21..29].copy_from_slice(&(c as u64).to_le_bytes());
            v[37..41].copy_from_slice(&d.to_le_bytes());
            let n = v.len() - 4;
            let crc = crc32fast::hash(&v[13..n]);
            v[n..].copy_from_slice(&crc.to_le_bytes())
        }
        Ok(v)
    }
}
pub fn finish(reply: &str, count: usize, received: usize) -> Result<(), String> {
    if !reply.starts_with("TBEND done ")
        || attr(reply, "tones_after") != Some("0")
        || attr(reply, "sent").and_then(|v| v.parse::<usize>().ok()) != Some(received)
        || received > count
        || received * 5 < count * 4
    {
        return Err("burst incomplete or audit failed".into());
    }
    Ok(())
}
#[test]
fn protocol() {
    let b = Board::identify("FSID chip=esp32s3 cpu_mhz=240 has_rf_switch=0", 2140).unwrap();
    assert_eq!(
        b.burst(110, [800000, 0, 0, 197920]).unwrap(),
        "TB 110 16380 6 4 15 1200000 0 0 296880"
    );
    let v = include_bytes!("../../samples/lte_2140.bin");
    let old = crate::capture::frames(v).unwrap().remove(1);
    let w = b.wrap(&v[16449 + 13..16449 * 2], 1.).unwrap();
    let f = crate::capture::frames(&w).unwrap().remove(0);
    assert_eq!(f.cycles, (old.cycles * 160 + 120) / 240);
    assert_eq!(f.duration, old.duration * 160 / 240);
    assert_eq!(f.iq, old.iq);
    let a = "TXAUDIT rx_only=1 boot_cal_tones=54 after_boot_blocked=0 slots=1";
    assert_eq!(audit(a, None), Ok(54));
    assert!(audit(a, Some(55)).is_err());
    assert!(audit(&a.replace("blocked=0", "blocked=1"), None).is_err());
    assert!(audit(&a.replace("only=1", "only=0"), None).is_err());
    assert!(finish("TBEND done sent=100 tones_after=1", 100, 100).is_err());
    assert!(finish("TBEND hot sent=100 tones_after=0", 100, 100).is_err());
    assert!(finish("TBEND done sent=100 tones_after=0", 100, 100).is_ok());
}
