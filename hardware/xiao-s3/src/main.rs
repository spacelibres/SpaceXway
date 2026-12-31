#![no_std]
#![no_main]
#![forbid(unsafe_code)]

mod buses;
use core::fmt::Write;
// Provides the Xtensa linker fragments only. No flash bootloader is installed.
esp_bootloader_esp_idf::esp_app_desc!();
use esp_hal::{
    analog::adc::{Adc, AdcConfig, Attenuation},
    clock::{self, CpuClock},
    gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull},
    time::Instant,
    tsens::{Config as TempConfig, MeasurementRange, TemperatureSensor},
    usb::usb_serial_jtag::{Config, UsbSerialJtag},
};
use esp_hal::{i2c::master as i2c, spi::master as spi, uart};
use xiao_s3::{Command, Console};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

fn micros() -> u64 {
    Instant::now().duration_since_epoch().as_micros()
}

#[esp_hal::main]
fn main() -> ! {
    let mut p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let mut usb = UsbSerialJtag::new(p.USB_DEVICE, p.GPIO20, p.GPIO19, Config::default()).unwrap();
    let mut led = Output::new(p.GPIO21.reborrow(), Level::High, OutputConfig::default());
    let boot = Input::new(p.GPIO0, InputConfig::default().with_pull(Pull::Up));
    let mut sensor = TemperatureSensor::new(
        p.TSENS,
        TempConfig::default().with_range(MeasurementRange::Minus10To80C),
    )
    .unwrap();
    let mut config = AdcConfig::new();
    let mut d0 = config.enable_pin(p.GPIO1, Attenuation::_11dB);
    let mut adc = Adc::new(p.ADC1, config).unwrap();
    let mut input = [0; 64];
    let mut console = Console::default();
    loop {
        let Ok(n) = usb.read(&mut input) else {
            continue;
        };
        for &byte in &input[..n] {
            let Some(cmd) = console.push(byte) else {
                continue;
            };
            let _ = match cmd {
                Command::Sync(n) => writeln!(usb, "SYNC {n}"),
                Command::Identify => writeln!(
                    usb,
                    "FSID chip=esp32s3 cpu_mhz={} xtal_mhz={} rev={} has_rf_switch=0 rx_iq=0 fw=spacexway-{}",
                    clock::cpu_clock().as_mhz(),
                    clock::xtal_clock().as_mhz(),
                    esp_hal::efuse::chip_revision().combined(),
                    env!("CARGO_PKG_VERSION")
                ),
                Command::Clock => writeln!(usb, "TIME {}", micros()),
                Command::Temperature => {
                    let t = sensor.get_temperature();
                    let (deg, source) = match t.to_celsius() {
                        Some(c) => (c, "efuse"),
                        None => (t.to_uncalibrated_celsius(), "uncalibrated"),
                    };
                    writeln!(usb, "TEMP {:.2} {}", deg, source)
                }
                Command::Button => writeln!(usb, "BOOT {}", u8::from(boot.is_low())),
                Command::Led(on) => {
                    if on {
                        led.set_low()
                    } else {
                        led.set_high()
                    }
                    writeln!(usb, "LED {}", u8::from(led.is_set_low()))
                }
                Command::Adc(count) | Command::Wave(count) => {
                    let mut wave = [0u8; 2048];
                    let raw = matches!(cmd, Command::Wave(_));
                    let (mut low, mut high, mut sum) = (u16::MAX, 0, 0_u32);
                    let start = micros();
                    let mut done = 0;
                    while done < count && micros().wrapping_sub(start) < 500_000 {
                        if let Ok(sample) = adc.read_oneshot(&mut d0) {
                            low = low.min(sample);
                            high = high.max(sample);
                            sum += u32::from(sample);
                            if raw {
                                let k = usize::from(done) * 2;
                                wave[k..k + 2].copy_from_slice(&sample.to_le_bytes());
                            }
                            done += 1;
                        }
                    }
                    if done != count {
                        writeln!(usb, "ERR ADC_TIMEOUT")
                    } else if raw {
                        let bytes = &wave[..usize::from(count) * 2];
                        let elapsed = micros() - start;
                        let crc = xiao_s3::crc32(bytes);
                        if writeln!(usb, "WAVE {count} {start} {elapsed} {crc:08x}").is_ok() {
                            let mut tail = bytes;
                            while !tail.is_empty() {
                                match usb.write(tail) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => tail = &tail[n..],
                                }
                            }
                            let _ = usb.flush();
                        }
                        Ok(())
                    } else {
                        writeln!(usb, "ADC {done} {low} {high} {sum} {}", micros() - start)
                    }
                }
                Command::Buses => {
                    let restore = if led.is_set_low() {
                        Level::Low
                    } else {
                        Level::High
                    };
                    drop(led);
                    let (uart, spi) = buses::loopback(
                        p.GPIO21.reborrow(),
                        p.UART1.reborrow(),
                        p.SPI2.reborrow(),
                        restore,
                    );
                    led = Output::new(p.GPIO21.reborrow(), restore, OutputConfig::default());
                    writeln!(usb, "BUSES uart={} spi={}", u8::from(uart), u8::from(spi))
                }
                Command::I2cRead(addr) => {
                    let mut data = [0];
                    let ok =
                        i2c::I2c::new(p.I2C0.reborrow(), i2c::Config::default()).is_ok_and(|i| {
                            i.with_sda(p.GPIO5.reborrow())
                                .with_scl(p.GPIO6.reborrow())
                                .read(addr, &mut data)
                                .is_ok()
                        });
                    if ok {
                        writeln!(usb, "I2C {}", data[0])
                    } else {
                        writeln!(usb, "ERR I2C")
                    }
                }
                Command::Spi(value) => {
                    let mut data = [value];
                    let ok =
                        spi::Spi::new(p.SPI2.reborrow(), spi::Config::default()).is_ok_and(|spi| {
                            spi.with_sck(p.GPIO7.reborrow())
                                .with_miso(p.GPIO8.reborrow())
                                .with_mosi(p.GPIO9.reborrow())
                                .transfer(&mut data)
                                .is_ok()
                        });
                    if ok {
                        writeln!(usb, "SPI {}", data[0])
                    } else {
                        writeln!(usb, "ERR SPI")
                    }
                }
                Command::UartWrite(byte) => {
                    let ok = uart::UartTx::new(p.UART1.reborrow(), uart::Config::default())
                        .is_ok_and(|tx| {
                            let mut port = tx.with_tx(p.GPIO43.reborrow());
                            matches!(port.write(&[byte]), Ok(1)) && port.flush().is_ok()
                        });
                    if ok {
                        writeln!(usb, "UART {byte}")
                    } else {
                        writeln!(usb, "ERR UART_TX")
                    }
                }
                Command::UartRead => {
                    let mut buf = [0];
                    let start = micros();
                    let ok = uart::UartRx::new(p.UART1.reborrow(), uart::Config::default())
                        .is_ok_and(|rx| {
                            let mut port = rx.with_rx(p.GPIO44.reborrow());
                            while micros().wrapping_sub(start) < 100_000 {
                                if port.read_ready() {
                                    return matches!(port.read_buffered(&mut buf), Ok(1));
                                }
                            }
                            false
                        });
                    if ok {
                        writeln!(usb, "UART {}", buf[0])
                    } else {
                        writeln!(usb, "ERR UART_TIMEOUT")
                    }
                }
                Command::Health => writeln!(
                    usb,
                    "HEALTH usb=1 led={} boot={} radio=off",
                    u8::from(led.is_set_low()),
                    u8::from(boot.is_low())
                ),
                Command::RadioUnavailable => writeln!(usb, "ERR RF_UNAVAILABLE"),
                Command::Invalid => writeln!(usb, "ERR INVALID"),
                Command::Unknown => writeln!(usb, "ERR COMMAND"),
            };
        }
    }
}
