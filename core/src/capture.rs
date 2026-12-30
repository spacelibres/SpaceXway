// FSB1 record transport, see docs/DECODERS.md
#[derive(Debug)]
pub struct Frame<'a> {
    pub cycles: u64,
    pub us: u64,
    pub utc: f64,
    pub mhz: u16,
    pub shift: u8,
    pub iq: &'a [u8],
    pub samples: u16,
    pub rate: u8,
    pub format: u8,
    pub seq: u32,
    pub duration: u32,
    pub slot: u32,
    pub gain: u8,
    pub dc_i: i16,
    pub dc_q: i16,
    pub clip: u32,
}
pub fn frames(mut data: &[u8]) -> Result<Vec<Frame<'_>>, String> {
    let mut out = Vec::new();
    while !data.is_empty() {
        if data.len() < 5 || data[0] != b'F' {
            return Err("record header".into());
        }
        let n = u32::from_le_bytes(data[1..5].try_into().unwrap()) as usize;
        if !(64..=70008).contains(&n) || n > data.len() - 5 {
            return Err("record length".into());
        }
        let utc = f64::from_le_bytes(data[5..13].try_into().unwrap());
        let f = &data[13..5 + n];
        let read32 = |p: usize| u32::from_le_bytes(f[p..p + 4].try_into().unwrap());
        let read16 = |p: usize| u16::from_le_bytes(f[p..p + 2].try_into().unwrap());
        let read64 = |p: usize| u64::from_le_bytes(f[p..p + 8].try_into().unwrap());
        if !utc.is_finite() || &f[..4] != b"FSB1" || read32(48) as usize != f.len() - 56 {
            return Err("FSB1 header".into());
        }
        if crc32fast::hash(&f[..f.len() - 4]) != read32(f.len() - 4) {
            return Err("CRC32".into());
        }
        out.push(Frame {
            utc,
            seq: read32(4),
            cycles: read64(8),
            us: read64(16),
            duration: read32(24),
            slot: read32(28),
            samples: read16(32),
            mhz: read16(34),
            rate: f[36],
            format: f[37],
            shift: f[38],
            gain: f[39],
            dc_i: read16(40) as i16,
            dc_q: read16(42) as i16,
            clip: read32(44),
            iq: &f[52..f.len() - 4],
        });
        data = &data[5 + n..];
    }
    if out.is_empty() {
        return Err("empty capture".into());
    }
    Ok(out)
}
pub fn snapshots(data: &[u8], lo: u16, limit: usize) -> Result<Vec<Frame<'_>>, String> {
    let mut v = frames(data)?;
    v.truncate(limit);
    if v.len() < 20
        || v.iter().any(|f| {
            f.mhz != lo || f.rate != 6 || f.format != 4 || f.samples != 16380 || f.iq.len() != 16380
        })
        || v.windows(2).any(|w| w[1].cycles <= w[0].cycles)
    {
        return Err("expected ordered 16 MS/s data at LO".into());
    }
    Ok(v)
}
impl Frame<'_> {
    pub fn signal(&self, n: usize) -> Vec<num_complex::Complex32> {
        use num_complex::Complex32 as C;
        let mut v = self
            .iq
            .iter()
            .take(n)
            .map(|q| C::new(((q & 15) ^ 8) as f32 - 8., 8. - ((q >> 4) ^ 8) as f32))
            .collect::<Vec<_>>();
        let mean = v.iter().sum::<C>() / v.len() as f32;
        for x in &mut v {
            *x -= mean
        }
        v
    }
}
