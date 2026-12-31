# SpaceXway · Seeed Studio XIAO ESP32-S3

[中文](#中文) · [English](#english) · [日本語](#日本語) · [Seeed pinout](https://wiki.seeedstudio.com/xiao_esp32s3_getting_started/) · [esp-hal](https://github.com/esp-rs/esp-hal)

## 中文

本目录是独立的 Rust 裸机工程。通过 USB Serial/JTAG 将程序载入片内 RAM。断电或复位后恢复原 Flash 程序。使用原生 USB 数据线。只在确认型号和端口后运行，下载过程会暂时中断原程序。不要去掉 `--ram`。

`board-check` 读取芯片信息、时钟、温度、BOOT 键状态、GPIO1 的 12 位 ADC 及波形 CRC。自检短暂改变 LED，利用同一焊盘进行 UART 和 SPI 回环并恢复 LED 锁存状态。GPIO1 悬空时的采样不能用于电压校准。扩展总线需要对应外设才能验收。这里没有启用无线电，不提供射频 IQ、卫星或蜂窝接收。

## English

Build the host at repository root. Use the [Espressif Rust toolchain](https://github.com/esp-rs/espup) with the ESP32-S3 target and linker on PATH. Tested with Xtensa Rust 1.100.0.0, xtensa-esp-elf 16.2.0_20261109 and espflash 4.7.0. The target directory below assumes the default Cargo layout. On Unix substitute the actual USB serial port, e.g. /dev/ttyACM0, and omit .exe.

```sh
cargo build --release --locked -p observatory --bin observatory
cd hardware/xiao-s3
cargo +esp build --release --locked
espflash board-info --no-stub --port COM5
espflash flash --ram --no-stub --chip esp32s3 --port COM5 target/xtensa-esp32s3-none-elf/release/xiao-s3
cd ../..
target/release/observatory.exe board-check COM5
target/release/observatory.exe board-wave COM5 new-samples.json
```

The download reboots the selected device. Keep `--ram` to leave flash intact. The new console persists only until reset or power loss. The ELF is for RAM loading only. The linker places vectors, code and constants in SRAM and aligns code to four bytes for the ROM download protocol. The Rust esp-bootloader-esp-idf crate supplies linker fragments and metadata. No second-stage bootloader, ESP-IDF C application, radio library or prebuilt receiver firmware is loaded. The chip's built-in ROM and platform USB driver are still used.

### USB protocol

Use 921600 8N1 over native USB (GPIO20 D+, GPIO19 D−). Send ASCII terminated with LF. The command buffer holds up to 32 bytes excluding LF. Overflow and invalid bytes discard the entire line. Numeric arguments are decimal.

| Request | Response or effect |
|---|---|
| SYNC n, FSID, TIME | Echo a u32 nonce, report capabilities, or return monotonic microseconds |
| BOOT, LED 0, LED 1, HEALTH | GPIO0 input, active-low GPIO21, status |
| TEMP | Die temperature in °C, with calibration source |
| ADC n | 1–4096 conversions on D0 (GPIO1), returning count, minimum, maximum, sum and elapsed microseconds |
| WAVE n | 1–1024 conversions on D0. A line with count, start time, elapsed microseconds and CRC-32/ISO-HDLC (hex) followed by n little-endian u16 readings |
| BUSES | UART1 and SPI2 pad loopback on GPIO21. No external bus transaction |
| UART, UART n | Wait up to 100 ms for one byte on D7 (GPIO44), or send one byte on D6 (GPIO43). Default 115200 8N1 |
| I2C a | Read one byte on D4/D5 (GPIO5 SDA, GPIO6 SCL) from one 7-bit address 8–119 |
| SPI n | Transfer one byte using D8/D9/D10 (GPIO7 SCK, GPIO8 MISO, GPIO9 MOSI). Chip select is external |
| TXAUDIT, FREQ, GAIN, SY, TB, ANT, BANDWIDTH | ERR RF_UNAVAILABLE |

Expansion commands are opt-in. Check attached peripherals before using them. The ordinary board check leaves these headers idle except for ADC input. `board-wave` checks the payload length, ADC range and CRC before creating a new JSON file. The samples are single-channel uncalibrated ADC codes. The duration covers the conversion loop. Sample spacing can vary.

### Verification

Run protocol tests and the WASM library build from repository root. Physical I/O runs only on Xtensa. The native host checks do not require the cross compiler.

```sh
cargo test --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib
cargo build --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib --target wasm32-unknown-unknown
```

For the separate live test, connect a bare board without accessories and load the RAM image first. In PowerShell run the following from repository root. This deliberately tests a failed I²C read at address 0x77, command rejection and recovery.

```powershell
$env:XIAO_S3_TEST_PORT='COM5'
cargo test --locked --release -p observatory --bin observatory bare_board_usb -- --ignored
```

On 2026-12-31 an ESP32-S3 rev 0.2 with 8 MiB flash ran 20 consecutive host checks. Each included 1,024 summary conversions, 1,024 raw conversions with CRC, LED latch restoration and both loopbacks. Raw acquisition took 33,499–33,555 µs per block. The 8 MiB readbacks before and after testing had identical SHA-256 hashes. External bus interoperability, physical button presses, optical LED brightness and calibrated input voltages were not tested.

The original receiver starts with the vendor PHY calibration library. [esp-radio](https://docs.espressif.com/projects/rust/esp-radio/1.0.0-rc.0/esp32s3/esp_radio/index.html) also relies on vendor binary blobs. This firmware does not substitute ADC samples for RF. It reports `rx_iq=0` and the host rejects RF capture before tuning or writing a recording. The legacy compatible capture path remains available for other firmware.

## 日本語

USB 経由で RAM に読み込む Rust 診断用ファームウェアです。リセットまたは電源を切ると元の Flash プログラムに戻ります。書き込み時に `--ram` を省略しないでください。温度、時計、ボタン状態、LED、ADC、UART と SPI のループバックを検査します。単一チャンネル ADC の測定値を無線 IQ として扱いません。無線受信と外部デバイスの動作確認は対象外です。
