//! Command-driven expansion buses. The loop tests use the LED pad only,
//! so a self-test never clocks a sensor or drives the exposed UART pins.
use esp_hal::{
    gpio::{Flex, Level, Output, OutputConfig},
    peripherals::{GPIO21, SPI2, UART1},
    spi::master::{Config as SpiConfig, Spi},
    uart::{Config as UartConfig, Uart},
};

pub fn loopback(
    mut pin: GPIO21<'_>,
    uart: UART1<'_>,
    spi: SPI2<'_>,
    restore: Level,
) -> (bool, bool) {
    let serial = (|| {
        let (rx, tx) = Flex::new(pin.reborrow()).split();
        let mut driver = Uart::new(uart, UartConfig::default())
            .ok()?
            .with_tx(tx)
            .with_rx(rx);
        let mut buf = [0; 16];
        driver.read_buffered(&mut buf).ok()?;
        let pattern = [0x55, 0xa6, 0x03, 0xfc];
        if driver.write(&pattern).ok()? != pattern.len() {
            return None;
        }
        driver.flush().ok()?;
        let start = super::micros();
        let mut done = 0;
        while done < pattern.len() && super::micros().wrapping_sub(start) < 20_000 {
            done += driver.read_buffered(&mut buf[done..]).ok()?;
        }
        Some(buf[..done] == pattern)
    })()
    .unwrap_or(false);
    let sync = (|| {
        let (miso, mosi) = Flex::new(pin.reborrow()).split();
        let mut driver = Spi::new(spi, SpiConfig::default())
            .ok()?
            .with_mosi(mosi)
            .with_miso(miso);
        // A disconnected input defaults to a constant, never this pattern.
        let mut data = [0x5a, 0xa5, 0x0f, 0xf0];
        let expected = data;
        driver.transfer(&mut data).ok()?;
        Some(data == expected)
    })()
    .unwrap_or(false);
    let _light = Output::new(pin, restore, OutputConfig::default());
    (serial, sync)
}
