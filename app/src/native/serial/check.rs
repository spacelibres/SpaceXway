//! Native, bounded USB test. Never claim that the baseband ADC is an IQ source.
use super::{Link, R, connect};
use serde_json::{Value, json};
use std::io::{Read, Write};

fn number(line: &str, key: &str) -> R<u64> {
    line.strip_prefix(key)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("invalid {key} response"))
}

struct Wave {
    start: u64,
    duration: u64,
    crc: u32,
    samples: Vec<u16>,
}
fn read_wave<T: Read + Write>(link: &mut Link<T>) -> R<Wave> {
    let header = link.query("WAVE 1024")?;
    let ["WAVE", "1024", start, duration, crc] =
        header.split_ascii_whitespace().collect::<Vec<_>>()[..]
    else {
        return Err("WAVE header".into());
    };
    let start = start.parse().map_err(|_| "WAVE start")?;
    let duration = duration.parse().map_err(|_| "WAVE duration")?;
    if !(1..=510_000).contains(&duration) {
        return Err("WAVE duration".into());
    }
    let crc = u32::from_str_radix(crc, 16).map_err(|_| "WAVE CRC")?;
    let mut payload = [0_u8; 2048];
    link.take(&mut payload)?;
    if crc32fast::hash(&payload) != crc {
        return Err("WAVE CRC mismatch".into());
    }
    let samples: Vec<_> = payload
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    if samples.iter().any(|&x| x > 4095) {
        return Err("WAVE sample width".into());
    }
    Ok(Wave {
        start,
        duration,
        crc,
        samples,
    })
}

fn identify<T: Read + Write>(link: &mut Link<T>) -> R<String> {
    let ident = link.query("FSID")?;
    if !ident.starts_with("FSID chip=esp32s3 ")
        || !ident
            .split_ascii_whitespace()
            .any(|f| f.starts_with("fw=spacexway-"))
        || !ident.split_ascii_whitespace().any(|f| f == "rx_iq=0")
    {
        return Err("expected SpaceXway XIAO ESP32-S3 diagnostics".into());
    }
    Ok(ident)
}

pub fn save_wave(path: &str, file: &str) -> R<()> {
    if std::path::Path::new(file).exists() {
        return Err("output already exists".into());
    }
    let mut port = connect(path)?;
    let id = identify(&mut port)?;
    let wave = read_wave(&mut port)?;
    let json = json!({"id":id,"signal":"ADC1 GPIO1 raw u12","start_us":wave.start,
        "duration_us":wave.duration,"crc32":format!("{:08x}",wave.crc),"samples":wave.samples});
    super::write_new(file, json.to_string().as_bytes())
}

fn probe<T: Read + Write>(link: &mut Link<T>) -> R<Value> {
    let ident = identify(link)?;
    let start = number(&link.query("TIME")?, "TIME ")?;
    let thermal = link.query("TEMP")?;
    let ["TEMP", celsius, source] = thermal.split_whitespace().collect::<Vec<_>>()[..] else {
        return Err("TEMP format".into());
    };
    let celsius = celsius.parse::<f64>().map_err(|_| "TEMP number")?;
    if !(-10.0..=80.0).contains(&celsius) || !matches!(source, "efuse" | "uncalibrated") {
        return Err("TEMP range".into());
    }
    let button = number(&link.query("BOOT")?, "BOOT ")?;
    if button > 1 {
        return Err("BOOT value".into());
    }
    let adc = link.query("ADC 1024")?;
    let values = adc
        .strip_prefix("ADC ")
        .ok_or("ADC header")?
        .split_ascii_whitespace()
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "ADC data")?;
    let [1024, low, high, sum, elapsed] = values[..] else {
        return Err("ADC length".into());
    };
    if low > high
        || high > 4095
        || !(1024 * low..=1024 * high).contains(&sum)
        || !(1..=510_000).contains(&elapsed)
    {
        return Err("ADC range".into());
    }
    let before = link.query("HEALTH")?;
    let restore = if before.split_whitespace().any(|v| v == "led=0") {
        "LED 0"
    } else if before.split_whitespace().any(|v| v == "led=1") {
        "LED 1"
    } else {
        return Err("LED state".into());
    };
    let toggle = if restore == "LED 0" { "LED 1" } else { "LED 0" };
    let changed = link.query(toggle);
    let restored = link.query(restore)?;
    if changed? != toggle || restored != restore {
        return Err("LED latch".into());
    }
    let buses = link.query("BUSES")?;
    if buses != "BUSES uart=1 spi=1" {
        return Err(format!("pad loopback failed {buses}"));
    }
    if link.query("HEALTH")? != before {
        return Err("state changed after loopback".into());
    }
    let wave = read_wave(link)?;
    let end = number(&link.query("TIME")?, "TIME ")?;
    if end <= start
        || end - start < elapsed
        || wave.start < start
        || wave
            .start
            .checked_add(wave.duration)
            .is_none_or(|finish| finish > end)
    {
        return Err("clock discontinuity".into());
    }
    Ok(
        json!({"id":ident,"temperature_c":celsius,"calibration":source,
        "boot_pressed":button==1,"led_latch_restored":true,"elapsed_us":end-start,
        "adc_gpio1":{"samples":1024,"min":low,"max":high,"sum":sum,"duration_us":elapsed},
        "gpio21_loopback":{"uart":true,"spi":true},"wave":{"samples":wave.samples.len(),"crc32":format!("{:08x}",wave.crc),"duration_us":wave.duration},"rf_iq":false}),
    )
}

pub fn run(path: &str) -> R<()> {
    println!("{}", probe(&mut connect(path)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a bare XIAO ESP32-S3 running the RAM image on XIAO_S3_TEST_PORT"]
    fn bare_board_usb() {
        let path = std::env::var("XIAO_S3_TEST_PORT").unwrap();
        let mut link = connect(&path).unwrap();
        identify(&mut link).unwrap();
        for _ in 0..20 {
            probe(&mut link).unwrap();
        }
        // No breakout attached. A read at 0x77 must fail and leave USB responsive.
        assert_eq!(link.query("I2C 119").unwrap_err(), "ERR I2C");
        assert_eq!(link.query("ADC 4097").unwrap_err(), "ERR INVALID");
        assert_eq!(link.query("WAVE 1025").unwrap_err(), "ERR INVALID");
        assert_eq!(link.query("TXAUDIT").unwrap_err(), "ERR RF_UNAVAILABLE");
        assert_eq!(
            link.query("TB 1 16380 6 4 15").unwrap_err(),
            "ERR RF_UNAVAILABLE"
        );
        assert_eq!(link.query("SYNC 987654321").unwrap(), "SYNC 987654321");
        probe(&mut link).unwrap();
    }

    #[test]
    fn rejects_other_boards_before_driving_pins() {
        let mut link = Link(std::io::BufReader::new(super::super::tests::Fake::new(
            b"FSID chip=esp32c6\n",
        )));
        assert!(probe(&mut link).is_err());
    }
    #[test]
    fn rejects_corrupt_waveform() {
        let mut data = b"WAVE 1024 1 2000 00000000\n".to_vec();
        data.extend([0; 2048]);
        let mut link = Link(std::io::BufReader::new(super::super::tests::Fake::new(
            &data,
        )));
        assert!(matches!(read_wave(&mut link),Err(e) if e=="WAVE CRC mismatch"));
    }
    #[test]
    fn rejects_bad_samples() {
        let data=b"FSID chip=esp32s3 rx_iq=0 fw=spacexway-0.0.16\nTIME 90\nTEMP 38.3 efuse\nBOOT 0\nADC 1024 5 4096 7000 53000\n";
        let mut link = Link(std::io::BufReader::new(super::super::tests::Fake::new(
            data,
        )));
        assert_eq!(probe(&mut link).unwrap_err(), "ADC range");
    }
}
