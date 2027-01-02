# SpaceXway.com · Rust Space Observatory

[https://www.spacexway.com](https://www.spacexway.com)

[SpaceXway](https://github.com/spacelibres/SpaceXway) · [3D globe / 三维地球 / 地球儀](listen/README.md) · [GPL-3.0-only](LICENSE)

## C6 直连 · Direct Wi-Fi · 無線 LAN 直接接続

SpaceXway 0.0.18 与 [SLOS 0.0.80](https://github.com/spacelibres/SLOS/blob/main/boards/esp-wifi/DIRECT.md) 配套。C6 直接接入 2.4 GHz WPA2 网络，电脑和 C6 必须能在同一 IPv4 子网相互通信。S3 无需参与。请使用受信任的开发板、USB 和本地电脑。

- 编译 `cargo build --release --locked -p observatory -p obs-listen`。运行 `obs-listen --lang zh-CN`，打开 [本机接收站](http://127.0.0.1:8081/?lang=zh-CN#pair)。
- 在受控板上加载 SLOS direct 镜像后，用私有标准输入管道向 `observatory direct C6_PORT` 依次提供两行网络名和 WPA2 密码。不要把值写入命令行、日志、脚本或源码。USB 只用于引导、会话配置、地址和诊断。主机主动发起加密 UDP 轮询。仅在专用测试时选择 `direct-test` 固件和 `--trial` 参数。测试在第 64 块暂停主机轮询 6 秒，第 128 块延迟读取回包，第 256 块由 C6 断开并重新接入。
- 用本机用户目录下 .spacexway/station-salt-v1 的随机盐和板上地址生成稳定的设备别名。Windows 优先在 LOCALAPPDATA 下保存。换电脑、换用户、删除此文件或改变板级地址都会改变别名。别名用于本机区分设备，身份信任仍需可信 USB 配对。每次启动重新生成会话密钥。
- 原生 8080 接口提供单设备状态和最新 32 点。本机 8081 只转交状态计数，未收到有效响应超过 3 秒显示离线。网页不转发原始样本、网络名、地址或设备标识。公网模式和 Caddy 模板拦截 /api/slos。采样会话结束后 8080 关闭，8081 保留离线视图。未实现公网设备托管。
- 续传以进程和板卡均未重启为前提。缓存是有上限的 RAM，断电会丢失。仅在重连且数据补齐后接受成功结果。

**English** · The direct receiver pairs over trusted USB and reads live C6 ADC data through authenticated LAN polls. Open the local viewer on port 8081. The public site has no access to the local station.

**日本語** · 信頼できる USB で設定し、同じ LAN 内で C6 の ADC データを受信します。進捗はポート 8081 のローカル画面にのみ表示されます。

## SLOS 实机接收站 · Local receiver · 実機受信局

0.0.17 支持 [SLOS 0.0.79 的双板接收链路](https://github.com/spacelibres/SLOS/blob/main/boards/esp-wifi/STATION.md)。在本仓库运行 `cargo build --release --locked -p observatory`。从 SLOS 运行 `slos-pair station OBSERVATORY_EXE S3_PORT C6_PORT 8082`，用实际可执行文件路径和端口替换参数。启动器会把相同的随机凭据通过私有标准输入送给两端。它不写入开发板。无线镜像需按 SLOS 板级说明另行安装和恢复。

原生 `observatory station S3_PORT --port 8082` 只接收受信任的 S3 USB 网关。每次启动接受一个临时会话，核对序号、时间递增、双层 CRC、无缺口标记与 ADC12 范围后才确认入账。只保留最新块和累计计数。注册不含地理位置，别名 slos-c6 仅在当前进程内有效。

- `GET http://127.0.0.1:8082/api/stations` 在注册前返回空数组，注册后提供当前块数、样本数和注册次数。
- `GET http://127.0.0.1:8082/api/stations/slos-c6/latest` 返回最近 32 点，时间使用 C6 的启动时钟。数据可由本机进程读取，勿接入敏感信号。会话完成或进程退出后接口关闭。

**English** · The native station receives real D0 ADC blocks via a trusted S3 USB gateway. The live read-only API runs on loopback for one session. It is separate from the public site and the synthetic demo.

**日本語** · ネイティブ受信局は S3 の USB 経由で実測した D0 データを取得します。API は実行中のみローカルで利用できます。公開サイトやデモとは別の機能です。

```sh
cargo run --release --locked -p obs-listen -- --lang zh-CN
# http://127.0.0.1:8081/
```

[中文](#中文) · [English](#english) · [日本語](#日本語) · [CHANGELOG](CHANGELOG.md) · [NOTICE](NOTICE.md)

## 中文

本目录可以单独复制。Cargo 在此处管理 6 个包，编译与测试均不读取旧项目。默认本机演示重放 108 条合成记录，展示虚构星座，不采集真实射频信号，不上传数据。首次构建需要 Rust 2024 工具链和锁定依赖。已验证 Rust 1.99.1。

```sh
cargo run --release --locked -p observatory -- --demo --lang zh-CN
```

打开 [仪表盘](http://127.0.0.1:8080/) 或 [全屏展示](http://127.0.0.1:8080/kiosk)。演示中的暂停只改变接收控制状态，和原版一样，合成时钟继续推进。使用 `--port 8082` 更改端口。使用 `--lang en` 或 `--lang ja` 改变主界面语言。协议键、部分运行时提示和相框文字保留英文。

| 模块 | 职责 |
| --- | --- |
| [core](core/src/lib.rs) | FSB1 与校验、接收协议、LTE 和 NR 消息、BLE、NR 同步、卫星广播测量、SIB1 调度 |
| [satellite](satellite/src/lib.rs) | D2C LTE 同步、跟踪、MIB、控制信道与系统信息 |
| [ground](ground/src/lib.rs) | 地面 LTE 和 LTE-M 的检测、MIB 和 SIB1 |
| [nr](nr/src/lib.rs) | 5G NR 的 PBCH、Type0 PDCCH、PDSCH 和 SIB1 |
| [listen](listen/README.md) | 独立的 SpaceXway.com 地球仪。运行 `cargo run --release --locked -p obs-listen` 后打开 [8081](http://127.0.0.1:8081/)，默认读取官网公开数据，可加 `--offline` |
| [app](app/src/lib.rs) | 命令行、串口传输、本机 HTTP、演示、轨道、报表、图片与浏览器 WASM 接口 |
| [formal](formal/Observatory.lean) | Lean 4 和 Mathlib4 的 19 条算术性质 |
| [assets](assets/) · [samples](samples/) · [verify](verify/) | 自带网页、字体、参数表、测试数据和验证脚本 |

### 使用录制文件

以下命令从此目录运行。频率单位为 MHz，子载波间隔单位为 kHz。输入文件保留 FSB1 主机封装。命令成功输出 JSON，非法数据返回非零退出码。

```sh
cargo build --release --locked -p observatory
./target/release/observatory inspect samples/d2c_1997.bin
./target/release/observatory d2c samples/d2c_1997.bin 2.5 1992.5
./target/release/observatory plan samples/d2c_1997.bin 2.5 1992.5
./target/release/observatory lte samples/lte_2140.bin 2140 2.5
./target/release/observatory tower samples/lte_m.bin 2140 2.5
./target/release/observatory nr samples/nr_2140.bin 2140 2.5 15
./target/release/observatory nr-decode samples/nr_2140.bin 2141.05 15 2.5 123 124
./target/release/observatory ble samples/ble_2404.bin 2404 37
./target/release/observatory sdars samples/sdars_2333.bin 2.5
./target/release/observatory sdars samples/sdars_2333.bin 2.5 --control
./target/release/observatory lte-sib1 40400403000101092078203010828000000000000000
```

Windows 可将可执行文件写为 `target\release\observatory.exe`。原生 `capture PORT NEW_FILE LO COUNT` 仅供已装兼容固件的板卡单次定时接收，使用 921600 波特率、手动增益 75 和外置天线选项，写入前验证温度、启动计数、发射计数、结束标记和 CRC。输出必须是新文件。射频采集链路只做了模拟串口测试。[XIAO ESP32-S3 纯 Rust 板级诊断](hardware/xiao-s3/README.md) 已在实板验证，可用 `board-check COM5` 和 `board-wave COM5 new-samples.json` 检查硬件和读取 ADC 波形。浏览器接口处理文件，不控制物理串口。

### WASM 和复验

```sh
rustup target add wasm32-unknown-unknown
cargo fetch --locked
cargo install wasm-bindgen-cli --version 0.2.129 --locked
cargo build -p observatory --release --locked --lib --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/observatory_engine.wasm --target web --out-dir dist/web --out-name observatory
cargo run -p observatory --release --locked -- web --lang zh-CN
```

通过本地静态 HTTP 服务打开 `dist/web/`。服务器需支持 `application/wasm`。页面在浏览器中运行，无需启动原生演示服务。页面加载后可调用 `globalThis.observatory.analyze("ble 2404 37", bytes)`，其中 `bytes` 是 Uint8Array。导出的 `Demo` 以 UTC 秒为时钟，支持 `request(method, path, body, now)` 和 `picture(path, now)`。本机服务另提供 `/api/export/towers.json`、`/api/export/passes.csv` 及对应互换格式。

```sh
cargo test --workspace --release --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cd formal
lake update
lake exe cache get
lake env lean -DwarningAsError=true Observatory.lean
cd ..
```

首次准备 Lean 依赖需安装 elan。已有缓存后，可以在此目录运行 `bash verify/check.sh zh-CN` 或 PowerShell 的 `./verify/check.ps1 -Language zh-CN`。脚本检查 SHA-256、格式、Clippy、测试、原生、WASM、Node 对照及锁定的 Mathlib4 修订。已有本地包和编译产物时，PowerShell 可通过 `-Packages` 指向 Lake 的 packages 目录，并用 `-Lean` 指定 Lean 4.19.0 可执行文件。请在干净检出上检查发布校验和。普通源码开发可直接使用 Cargo。

### 已验证范围

- Windows x64 与独立的 Linux x64 容器运行发布测试。macOS Intel、Apple Silicon 和 ARMv7 Linux 做 Cargo 目标检查。WASM 在 Node 运行九组对照，并用 Chrome 检查主页面、星图、暂停和相框。
- D2C 参考样本中 PCI 211 的 `crs_z` 为 Windows 6683.3、WASM 6683.2。[对照脚本](verify/parity.cjs) 仅对该小区的这一浮点分数允许一个显示单位的舍入差，其余字段严格比较。三路 SIB1 字节一致。地面 LTE 的端到端正样本为 10 MHz 单端口 DCI 1A，NR 为 15 kHz 间隔。8 RB 和 SIB2/3 的正向验证在合成资源网格上完成。
- 证明覆盖帧长、边界、小区标识、时钟换算、时隙、调度相位和接收比例等整数关系。未证明浮点 DSP、实现与数学模型、硬件或整个系统等价。
- 当前覆盖主机解码和本机演示。原版固件、板载接收器、SDIO 驱动、完整连续实收与自动校准、定位工具链、外接设备、线上星历及共享网络仍有未移植部分。相框使用原字形和配色重新绘制，未逐像素比对。网页保留原版前端和 Three.js，计算通过 Rust 执行。

## English

[Seeed XIAO ESP32-S3 RAM diagnostics](hardware/xiao-s3/README.md) · Native USB, ADC, temperature and peripheral loopback. RF IQ is unavailable in this image.

[SpaceXway.com](listen/README.md) runs separately on port 8081. Use `cargo run --release --locked -p obs-listen` or add `-- --offline` for embedded orbits only.

This directory is a standalone Cargo workspace. Run `cargo run --release --locked -p observatory -- --demo --lang en` and open [the local dashboard](http://127.0.0.1:8080/). The demo uses synthetic records and invented satellites. The native capture command needs compatible firmware and has only been exercised with simulated serial input.

The commands above cover native recording analysis, browser builds and verification. After preparing Cargo, Node, wasm-bindgen 0.2.129 and the pinned Lean dependencies, run `bash verify/check.sh en` or `./verify/check.ps1 -Language en`. Serve `dist/web/` over HTTP for a browser-only demo. The native and WASM APIs share Rust decoders. The UI uses the upstream browser assets. See [verification scope](#已验证范围) and the [change log](CHANGELOG.md). Firmware, continuous hardware operation, positioning, federation and some display features still require work. The proofs cover integer arithmetic only.

## 日本語

[SpaceXway.com](listen/README.md) はポート 8081 で独立して実行します。`cargo run --release --locked -p obs-listen` に `-- --offline` を追加すると内蔵データだけを使います。

このディレクトリだけでビルドできます。`cargo run --release --locked -p observatory -- --demo --lang ja` を実行し、[観測画面](http://127.0.0.1:8080/) を開きます。デモは合成信号と架空の衛星を使用します。実機収録には対応ファームウェアが必要です。無線収録は模擬入力で検証しました。[XIAO ESP32-S3 の診断](hardware/xiao-s3/README.md) は実機で確認済みです。

上記のコマンドで録音データの解析、WASM ビルド、検証ができます。依存関係を準備した後、`bash verify/check.sh ja` または `./verify/check.ps1 -Language ja` を実行してください。`dist/web/` を HTTP で配信するとブラウザー単体で動作します。復号処理は共通の Rust 実装です。既存のブラウザー画面を再利用し、一部の文言は英語です。ファームウェア、実機の連続運転、測位、共有サービスなどは移植途中です。形式証明の対象は整数演算です。[変更履歴](CHANGELOG.md)
