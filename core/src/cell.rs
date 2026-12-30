//! Rust port of lib/esp32_cell_reader.c (Keven Crick, GPL-3.0-only).
//! Input is a broadcast message after CRC validation. Errors never return partial data.
use serde::Serialize;
use serde_json::{Value, json};
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize)]
pub enum Error {
    Argument,
    Truncated,
    Format,
    Padding,
    Overflow,
}
type R<T> = Result<T, Error>;
#[derive(Clone)]
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    end: usize,
}
impl<'a> Bits<'a> {
    fn new(data: &'a [u8], max: usize) -> R<Self> {
        if data.len() > max {
            return Err(Error::Overflow);
        }
        Ok(Self {
            data,
            at: 0,
            end: data.len() * 8,
        })
    }
    fn skip(&mut self, n: usize) -> R<()> {
        if n > self.end - self.at {
            return Err(Error::Truncated);
        }
        self.at += n;
        Ok(())
    }
    fn take(&mut self, n: usize) -> R<u32> {
        let a = self.at;
        self.skip(n)?;
        Ok((a..self.at).fold(0, |x, i| {
            x << 1 | u32::from((self.data[i / 8] >> (7 - i % 8)) & 1)
        }))
    }
    fn bit(&mut self) -> R<bool> {
        Ok(self.take(1)? != 0)
    }
    fn bounded(&mut self, n: usize, max: u32) -> R<u32> {
        let v = self.take(n)?;
        if v > max { Err(Error::Format) } else { Ok(v) }
    }
    fn octets(&mut self) -> R<usize> {
        let n = if !self.bit()? {
            7
        } else if !self.bit()? {
            14
        } else {
            return Err(Error::Format);
        };
        Ok(8 * self.take(n)? as usize)
    }
    fn digits(&mut self, n: usize) -> R<u16> {
        let mut x = 0;
        for _ in 0..n {
            x = x * 10 + self.bounded(4, 9)? as u16
        }
        Ok(x)
    }
    fn plmn(&mut self, previous: Option<u16>) -> R<Plmn> {
        let mcc = if self.bit()? {
            self.digits(3)?
        } else {
            previous.ok_or(Error::Format)?
        };
        let mnc_digits = 2 + self.take(1)? as usize;
        let mnc = self.digits(mnc_digits)?;
        Ok(Plmn {
            mcc,
            mnc,
            mnc_digits,
            reserved: false,
            str: format!("{mcc:03}-{mnc:0mnc_digits$}"),
        })
    }
    fn ce(&mut self) -> R<()> {
        let qual = self.bit()?;
        self.bounded(6, 48)?;
        if qual {
            self.skip(5)?;
        }
        Ok(())
    }
    fn reduced(&mut self) -> R<()> {
        let (list, down, up) = (self.bit()?, self.bit()?, self.bit()?);
        self.skip(1)?;
        let tags = self.bit()?;
        self.skip(5)?;
        if list {
            for _ in 0..=self.take(5)? {
                self.skip(4)?;
                self.bounded(4, 9)?;
            }
        }
        if down {
            let n = if self.bit()? { 40 } else { 10 };
            self.skip(n)?;
        }
        if up {
            self.skip(10)?;
        }
        self.skip(3)?;
        if tags {
            let n = self.take(5)? as usize + 1;
            self.skip(2 * n)?;
        }
        Ok(())
    }
    fn extensions(&mut self, tdd: bool, band: &mut u32) -> R<bool> {
        let (late, more) = (self.bit()?, self.bit()?);
        if late {
            let n = self.octets()?;
            let mut sub = self.clone();
            self.skip(n)?;
            if *band == 0 {
                sub.end = self.at;
                let (multi, v9) = (sub.bit()?, sub.bit()?);
                if multi {
                    let n = sub.take(3)? as usize + 1;
                    sub.skip(6 * n)?;
                }
                if v9 {
                    let named = sub.bit()?;
                    sub.skip(2)?;
                    if named {
                        *band = 65 + sub.bounded(8, 191)?;
                    }
                }
            }
        }
        if !more {
            return Ok(true);
        }
        self.skip(1)?;
        let (selection, more) = (self.bit()?, self.bit()?);
        if selection {
            let n = if self.bit()? { 8 } else { 5 };
            self.skip(n)?;
        }
        if !more {
            return Ok(true);
        }
        let (config, selection, more) = (self.bit()?, self.bit()?, self.bit()?);
        if config && !tdd {
            return Err(Error::Format);
        }
        self.skip(config as usize + 5 * selection as usize)?;
        if !more {
            return Ok(true);
        }
        let selection = self.bit()?;
        self.skip(1)?;
        let more = self.bit()?;
        self.skip(1 + selection as usize * 5)?;
        if !more {
            return Ok(true);
        }
        let hyper = self.bit()?;
        self.skip(1)?;
        let (ce, br, more) = (self.bit()?, self.bit()?, self.bit()?);
        if hyper {
            self.skip(10)?;
        }
        if ce {
            self.ce()?;
        }
        if br {
            self.reduced()?;
        }
        if !more {
            return Ok(true);
        }
        let (hop, more) = (self.bit()?, self.bit()?);
        if hop {
            let mut n = 0;
            for len in [1, 3, 3, 4] {
                if self.bit()? {
                    n += len
                }
            }
            self.skip(n)?;
        }
        if !more {
            return Ok(true);
        }
        let (ce, more) = (self.bit()?, self.bit()?);
        if ce {
            self.ce()?;
        }
        if !more {
            return Ok(true);
        }
        let (delta, more) = (self.bit()?, self.bit()?);
        if delta {
            self.skip(3)?;
        }
        Ok(!more)
    }
}
#[derive(Serialize, Debug)]
pub struct Plmn {
    pub mcc: u16,
    pub mnc: u16,
    pub mnc_digits: usize,
    pub reserved: bool,
    pub str: String,
}
pub fn lte_sib1(data: &[u8]) -> R<Value> {
    let mut b = Bits::new(data, 372)?;
    if b.take(2)? != 1 {
        return Err(Error::Format);
    }
    let (p_max, tdd, extension, csg) = (b.bit()?, b.bit()?, b.bit()?, b.bit()?);
    let count = b.take(3)? + 1;
    if count > 6 {
        return Err(Error::Overflow);
    }
    let mut plmn = Vec::<Plmn>::new();
    for _ in 0..count {
        let mut p = b.plmn(plmn.last().map(|q| q.mcc))?;
        p.reserved = !b.bit()?;
        plmn.push(p);
    }
    let tac = b.take(16)?;
    let cell = b.take(28)?;
    let (barred, reselection) = (!b.bit()?, !b.bit()?);
    b.skip(if csg { 28 } else { 1 })?;
    let offset = b.bit()?;
    let q = 2 * (b.bounded(6, 48)? as i32 - 70);
    b.skip(offset as usize * 3 + p_max as usize * 6)?;
    let indicator = b.take(6)? + 1;
    let mut band = indicator % 64;
    for _ in 0..=b.take(5)? {
        b.bounded(3, 6)?;
        for _ in 0..b.take(5)? {
            let n = if !b.bit()? {
                4
            } else if !b.bit()? {
                6
            } else {
                b.octets()?
            };
            b.skip(n)?;
        }
    }
    if tdd {
        b.bounded(3, 6)?;
        b.bounded(4, 8)?;
    }
    b.bounded(3, 6)?;
    b.skip(5)?;
    let complete = !extension || b.extensions(tdd, &mut band)?;
    if !complete {
        b.skip(2)?;
    } else {
        while b.at < b.end {
            if b.bit()? {
                return Err(Error::Padding);
            }
        }
    }
    Ok(
        json!({"n_plmn":count,"plmn":plmn,"tac":tac,"cell_id":cell,"enb_id":cell>>8,"sector_id":cell&255,"cell_barred":barred,"intra_freq_reselection":reselection,"q_rx_lev_min":q,"freq_band_indicator":indicator,"band":band,"complete":complete}),
    )
}
pub fn lte_mib(data: &[u8], ports: u8) -> R<Value> {
    let mut b = Bits::new(data, 3)?;
    if !matches!(ports, 1 | 2 | 4) {
        return Err(Error::Argument);
    }
    let i = b.bounded(3, 5)? as usize;
    let duration = b.take(1)?;
    let resource = b.take(2)?;
    let sfn = b.take(8)? << 2;
    let spare = b.take(10)?;
    Ok(
        json!({"dl_bw_rb":([6,15,25,50,75,100][i]),"bw_mhz":([1.4,3.,5.,10.,15.,20.][i]),"phich_duration":duration,"phich_resource":resource,"sfn":sfn,"spare":spare,"tx_ports":ports}),
    )
}
pub fn nr_sib1(data: &[u8]) -> R<Value> {
    let mut b = Bits::new(data, 372)?;
    if b.take(2)? != 1 {
        return Err(Error::Format);
    }
    let selection = b.bit()?;
    b.skip(10)?;
    if selection {
        let (offset, sul, qual, qo) = (b.bit()?, b.bit()?, b.bit()?, b.bit()?);
        b.bounded(6, 48)?;
        if offset {
            b.skip(3)?;
        }
        if sul {
            b.bounded(6, 48)?;
        }
        b.skip(qual as usize * 5 + qo as usize * 3)?;
    }
    b.skip(1)?;
    let barred = b.bit()?;
    let mut extension = false;
    let mut before = None;
    let mut networks = vec![];
    let entries = b.take(4)? + 1;
    for idx in 0..entries {
        let (newer, has_tac, has_ranac) = (b.bit()?, b.bit()?, b.bit()?);
        let count = b.take(4)? as usize + 1;
        if networks.len() + count > 12 {
            return Err(Error::Overflow);
        }
        let mut ids = vec![];
        for _ in 0..count {
            let p = b.plmn(before)?;
            before = Some(p.mcc);
            ids.push(p)
        }
        let tac = if has_tac { b.take(24)? } else { 0 };
        let ranac = if has_ranac { b.take(8)? } else { 0 };
        let cell = (u64::from(b.take(4)?) << 32) | u64::from(b.take(32)?);
        let reserved = !b.bit()?;
        for mut p in ids {
            p.reserved = reserved;
            networks.push(json!({"plmn":p,"nr_cell_id":cell,"tac":tac,"ranac":ranac,"has_tac":has_tac,"has_ranac":has_ranac}));
        }
        extension |= newer;
        if newer && idx + 1 < entries {
            if b.bit()? {
                return Err(Error::Format);
            }
            let mut n = 0;
            for _ in 0..=b.take(6)? {
                n += b.take(1)?;
            }
            for _ in 0..n {
                let len = b.octets()?;
                b.skip(len)?;
            }
        }
    }
    Ok(
        json!({"cell_barred":barred,"n_networks":networks.len(),"network":networks,"extension_present":extension,"bits_read":b.at}),
    )
}
pub fn hex(s: &str) -> R<Vec<u8>> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return Err(Error::Format);
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| Error::Format))
        .collect()
}
pub fn lookup(code: &str) -> Option<&'static str> {
    Some(match code {
        "001-01" => "Test network",
        "234-02" => "O2 UK (Direct to Cell code)",
        "234-10" => "O2 UK",
        "234-15" => "Vodafone UK",
        "234-20" => "Three UK",
        "234-30" => "EE",
        "234-42" => "O2 UK (Direct to Cell code)",
        "310-260" => "T-Mobile US",
        "310-410" => "AT&T",
        "310-830" => "T-Mobile US (Direct to Cell code)",
        "311-480" => "Verizon",
        "312-190" => "T-Mobile US (Direct to Cell code)",
        "313-100" => "FirstNet (AT&T)",
        "440-55" => "KDDI au",
        "505-01" => "Telstra",
        "505-02" => "Optus",
        "505-03" => "Vodafone Australia",
        "505-11" => "Telstra (Direct to Cell code)",
        "722-07" => "Movistar Argentina",
        "722-070" => "Movistar Argentina",
        "722-310" => "Claro Argentina",
        "722-34" => "Personal Argentina",
        "722-341" => "Personal Argentina",
        "724-02" => "TIM Brazil",
        "724-03" => "TIM Brazil",
        "724-04" => "TIM Brazil",
        "724-05" => "Claro Brazil",
        "724-06" => "Vivo Brazil",
        "724-10" => "Vivo Brazil",
        "724-11" => "Vivo Brazil",
        "724-21" => "Ligue Telecom",
        "724-23" => "Vivo Brazil",
        "724-32" => "Algar Telecom",
        "724-33" => "Algar Telecom",
        "724-34" => "Algar Telecom",
        "724-38" => "Claro Brazil",
        "724-39" => "Claro Brazil",
        _ => return None,
    })
}
