#![no_std]
#![forbid(unsafe_code)]

//! The USB console is also built for the host and WASM. No heap and no
//! execution of truncated lines, even if USB packets split a command.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Sync(u32),
    Identify,
    Temperature,
    Clock,
    Button,
    Led(bool),
    Adc(u16),
    Health,
    Buses,
    I2cRead(u8),
    Spi(u8),
    UartRead,
    UartWrite(u8),
    Wave(u16),
    RadioUnavailable,
    Unknown,
    Invalid,
}

impl Command {
    fn parse(s: &str) -> Self {
        match s {
            "FSID" => Self::Identify,
            "TEMP" => Self::Temperature,
            "TIME" => Self::Clock,
            "BOOT" => Self::Button,
            "LED 1" => Self::Led(true),
            "LED 0" => Self::Led(false),
            "HEALTH" => Self::Health,
            "BUSES" => Self::Buses,
            "UART" => Self::UartRead,
            _ => {
                if let Some(n) = s.strip_prefix("SYNC ") {
                    return n.parse().map(Self::Sync).unwrap_or(Self::Invalid);
                }
                if let Some(n) = s.strip_prefix("ADC ") {
                    return match n.parse() {
                        Ok(n @ 1..=4096) => Self::Adc(n),
                        _ => Self::Invalid,
                    };
                }
                if let Some(n) = s.strip_prefix("WAVE ") {
                    return match n.parse() {
                        Ok(n @ 1..=1024) => Self::Wave(n),
                        _ => Self::Invalid,
                    };
                }
                if let Some(v) = s.strip_prefix("UART ") {
                    return v.parse().map(Self::UartWrite).unwrap_or(Self::Invalid);
                }
                if let Some(a) = s.strip_prefix("I2C ") {
                    return match a.parse() {
                        Ok(a @ 8..=119) => Self::I2cRead(a),
                        _ => Self::Invalid,
                    };
                }
                if let Some(b) = s.strip_prefix("SPI ") {
                    return b.parse().map(Self::Spi).unwrap_or(Self::Invalid);
                }
                match s.split_ascii_whitespace().next() {
                    Some("TXAUDIT" | "TB" | "FREQ" | "GAIN" | "ANT" | "BANDWIDTH" | "SY") => {
                        Self::RadioUnavailable
                    }
                    _ => Self::Unknown,
                }
            }
        }
    }
}

/// CRC-32/ISO-HDLC for the raw little-endian ADC payload.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 0 { 0 } else { 0xedb88320 };
        }
    }
    !crc
}

#[derive(Default)]
pub struct Console {
    buf: [u8; 32],
    used: usize,
    invalid: bool,
}
impl Console {
    pub fn push(&mut self, byte: u8) -> Option<Command> {
        if byte == b'\n' {
            let len = core::mem::take(&mut self.used);
            if core::mem::take(&mut self.invalid) {
                return Some(Command::Invalid);
            }
            if len == 0 {
                return None;
            }
            let line = core::str::from_utf8(&self.buf[..len]).ok()?;
            return Some(Command::parse(line.trim_end_matches('\r')));
        }
        if self.used == self.buf.len()
            || !(byte == b'\r' || byte == b' ' || byte.is_ascii_graphic())
        {
            self.invalid = true;
        } else {
            self.buf[self.used] = byte;
            self.used += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feed(c: &mut Console, bytes: &[u8]) -> Option<Command> {
        bytes.iter().filter_map(|&b| c.push(b)).last()
    }
    #[test]
    fn sync_across_packets() {
        let mut p = Console::default();
        assert_eq!(feed(&mut p, b"\nSYN"), None);
        assert_eq!(feed(&mut p, b"C 123\r\n"), Some(Command::Sync(123)));
    }
    #[test]
    fn invalid_lines_do_not_drive_gpio() {
        let mut p = Console::default();
        assert_eq!(feed(&mut p, &[b'X'; 65]), None);
        assert_eq!(feed(&mut p, b"LED 1\n"), Some(Command::Invalid));
        assert_eq!(feed(&mut p, b"LED\x00 1\n"), Some(Command::Invalid));
        assert_eq!(feed(&mut p, b"LED 0\n"), Some(Command::Led(false)));
    }
    #[test]
    fn buses_use_bounded_values() {
        let mut p = Console::default();
        for s in [
            b"I2C 0\n".as_slice(),
            b"I2C 120\n",
            b"SPI 256\n",
            b"I2C 8 9\n",
        ] {
            assert_eq!(feed(&mut p, s), Some(Command::Invalid));
        }
        assert_eq!(feed(&mut p, b"I2C 42\n"), Some(Command::I2cRead(42)));
        assert_eq!(feed(&mut p, b"SPI 255\n"), Some(Command::Spi(255)));
    }
    #[test]
    fn waveform_limits_and_crc() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        let mut p = Console::default();
        assert_eq!(feed(&mut p, b"WAVE 0\n"), Some(Command::Invalid));
        assert_eq!(feed(&mut p, b"WAVE 1024\n"), Some(Command::Wave(1024)));
        assert_eq!(feed(&mut p, b"WAVE 1025\n"), Some(Command::Invalid));
    }
    #[test]
    fn bounded_samples_and_no_radio() {
        let mut p = Console::default();
        assert_eq!(feed(&mut p, b"ADC 0\n"), Some(Command::Invalid));
        assert_eq!(feed(&mut p, b"ADC 4096\n"), Some(Command::Adc(4096)));
        assert_eq!(feed(&mut p, b"ADC 4097\n"), Some(Command::Invalid));
        assert_eq!(feed(&mut p, b"TXAUDIT\n"), Some(Command::RadioUnavailable));
        assert_eq!(
            feed(&mut p, b"TB 1 16380 6 4 15\n"),
            Some(Command::RadioUnavailable)
        );
    }
}
