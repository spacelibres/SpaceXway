# Changelog

## Rust 0.0.18 · 2027-01-02

- 中文 · 新增 SLOS 0.0.80 的 C6 家庭局域网直连接收模式。接收端在本机注册设备并复核心跳与断点续传。地球页面支持 23 种语言的采样、待传块和连接状态，公网模式关闭设备接口。
- EN · Added a local C6 Wi-Fi receiver, heartbeat expiry, registration continuity and a 23-language status panel. The local globe receives a restricted summary only. The public service rejects this route.
- 日本語 · C6 の無線 LAN 直接接続、登録の継続、応答監視を追加しました。ローカル地球画面では 23 言語で進捗を確認できます。公開モードでは端末 API を無効にします。

## Rust 0.0.17 · 2027-01-02

- 中文 · 原生 station 命令通过 S3 接入 SLOS 0.0.79 的 C6 实机。注册、重连和 ADC12 上传使用独立的本机接口。演示站点和公网服务保持原样。
- EN · Added a local SLOS station with session resumption, ordered ADC12 commits and read-only loopback endpoints. Demo stations stay separate.
- 日本語 · SLOS 実機用のローカル受信局を追加しました。再接続と ADC12 データの順序を検証し、デモ表示と分離しています。

## Rust 0.0.16 · 2026-12-31

- EN · Add XIAO ESP32-S3 RAM diagnostics and native board-check and board-wave commands. Reject IQ capture on boards reporting no radio capture capability.
- 中文 · 新增 XIAO ESP32-S3 RAM 诊断固件和原生 board-check 和 board-wave 命令。对于声明不支持射频 IQ 的设备，拒绝采集。
- 日本語 · XIAO ESP32-S3 用 RAM 診断と board-check、board-wave を追加。無線 IQ 取得に非対応の機器では記録を拒否。

## Rust 0.0.15 · 2026-12-31

- EN · Prevent blank frames during adaptive resizing and prewarm. Fade in the Gaia sky with six palette tints and individual stellar scintillation.
- 中文 · 修复自适应分辨率调整和预热时的闪屏。银河从黑色渐亮，天空跟随六套主题平滑变色，恒星独立闪烁。
- 日本語 · 解像度調整と描画準備中のちらつきを修正。夜空が暗闇から徐々に明るくなり、6 色のテーマと星ごとの瞬きに対応。

## Rust 0.0.14 · 2026-12-31

- EN · Stream 2,730 Gaia DR4 tiles up to 16K. Add differential sky zoom, smaller depth-scaled names and floating windows. Fix the GPU upload offset for faint stars.
- 中文 · 新增 2730 张 Gaia DR4 分级瓦片，最高 16K。地球与银河差速缩放，缩小星座名并随景深变化，支持浮窗拖动与位置记忆。修正暗星分批上传时的显存偏移。
- 日本語 · Gaia DR4 の 16K 画像を 2,730 枚のタイルで配信。地球と星空のズームに奥行きを加え、星座名の縮小と浮動ウィンドウの位置保存に対応。暗い星の転送時のオフセットも修正。

## Rust 0.0.13 · 2026-12-31

- EN · Align the ESA DR4 Galactic sky with point sources and derive stellar colours from photometry and atmospheric data. Add two independent brightness controls in all 23 languages.
- 中文 · 加入 ESA Gaia DR4 全天彩色银河背景，按逐星测光和大气参数计算星色及光晕，23 种语言可独立调节银河与恒星亮度。
- 日本語 · ESA Gaia DR4 の全天カラー画像を星と重ね、測光と大気パラメータから星色を計算。23 言語で天の川と星の明るさを個別に調整可能。

## Rust 0.0.12 · 2026-12-31

- EN · Balance star density by solid angle and perspective. Reduce constellation contrast, scale and overlap with line segments.
- 中文 · 按等立体角和透视平衡星空密度，缩小星座名，调暗连线，文字避让线段并随视角淡化。
- 日本語 · 等立体角と遠近感に応じて星の密度を調整。星座名を小さくし、星座線を淡くして文字との間隔を確保。

## Rust 0.0.11 · 2026-12-31

- EN · Expand Gaia DR4 to 468,661 stars. Enlarge constellation names and avoid satellite tags. Add draggable panels and use Rust source downloads, Cargo demo setup and loopback-only pairing in 23 languages.
- 中文 · Gaia DR4 星空扩至 468,661 颗。放大星座名并避让卫星标签，支持窗口拖动，下载、创建演示接收站和本机只读连接改用 Rust 流程，覆盖 23 种语言。
- 日本語 · Gaia DR4 を 468,661 天体に拡張。星座名を拡大して衛星ラベルとの重なりを回避。ウィンドウ移動に対応し、Rust ソースの取得、デモ局の作成とローカル接続を 23 言語で案内。

## Rust 0.0.10 · 2026-12-31

- EN · Render Gaia DR4 and all 88 constellations, with subtle adjustable lines and names. Add the canonical site and a verified GitHub push webhook.
- 中文 · 引入 Gaia DR4 与 88 星座、低亮度可调连线和星座名。设置正式域名及带验签的 GitHub 推送钩子。
- 日本語 · Gaia DR4、全88星座と明るさを調節できる星座線・星座名を追加。正式ドメインと署名検証付きの GitHub Webhook に対応。

## Rust 0.0.9 · 2026-12-31

- EN · Localize the globe, receiver, station comparisons, setup, privacy and SpaceXway questions and credits in 23 languages. Keep upstream licences separate.
- 中文 · 为 23 种语言补齐地球、接收机、站点对比、安装与隐私提示，以 SpaceXway 的口吻重写问答并分列版权和上游许可。
- 日本語 · 地球画面、受信機、局の比較、設定、プライバシーと SpaceXway の質問・回答を23言語に対応し、原作と改変の権利表示を分けました。

## Rust 0.0.8 · 2026-12-30

- EN · Add 23 local UI catalogues, a language selector, Arabic RTL layout and native/WASM coverage for all languages.
- 中文 · 新增 23 种本地界面语言、语言选择器、阿拉伯语从右向左布局及全语言原生与 WASM 验证。
- 日本語 · 23 言語の UI 辞書、言語選択、アラビア語の右から左への表示、全言語のネイティブと WASM テストを追加。

## Rust 0.0.7 · 2026-12-30

- EN · Brand the local globe as SpaceXway.com and add six persistent spacelibre VI themes for the interface, orbit paths, spectrum and icon.
- 中文 · 本地地球仪更名为 SpaceXway.com，新增六套可记忆的 spacelibre VI 配色，联动界面、轨迹、频谱与图标。
- 日本語 · 地球儀を SpaceXway.com に変更。画面、軌道、スペクトル、アイコンに連動する 6 種類の spacelibre VI テーマと自動保存を追加。

## Rust 0.0.6 · 2026-12-30

- EN · Add the GPL Listen to Space globe with a Rust loopback service, read-only feeds, local receiver pairing and an offline mode.
- 中文 · 新增 GPL 版 Listen to Space 地球仪与 Rust 本地服务，支持只读公开数据、接收机连接和离线模式。
- 日本語 · GPL 版 Listen to Space 地球儀と Rust ローカルサービスを追加。公開データの読み取り、受信機への接続とオフライン表示に対応。

## Rust 0.0.5 · 2026-12-30

- EN · Verify source packages against the Git tree using LF, localize kiosk labels and tighten native/WASM comparisons.
- 中文 · 统一 LF 换行并按 Git 树校验独立源码包，补全全屏页标签，收紧 WASM 数值对照。
- 日本語 · LF に統一し Git ツリーで配布物を照合。全画面表示の翻訳と WASM 比較を改善。

## Rust 0.0.4 · 2026-12-30

- EN · Isolate the Rust workspace with its own assets, fixtures and proofs. Decode 5G PBCH, DCI and SIB1. Render PNG and BMP frames.
- 中文 · 独立 Rust 工作区与资源、测试数据、证明。增加 5G PBCH、DCI 和 SIB1 解码以及 PNG、BMP 相框输出。
- 日本語 · Rust と原版を分離し、素材とテストデータ、証明を同梱。5G PBCH・DCI・SIB1 復号と PNG・BMP 出力を追加。

## Rust 0.0.3 · 2026-12-30

- EN · Add RX-only USB captures, clock normalization, SIB1 timing, proof checks and JSON/CSV survey exports.
- 中文 · 增加仅接收串口采集、时钟归一化、SIB1 定时、形式化检查及 JSON 与 CSV 导出。
- 日本語 · 受信専用 USB 収録、時刻補正、SIB1 の同期、形式検証と JSON・CSV 出力を追加。

## Rust 0.0.2 · 2026-12-30

- EN · Add terrestrial LTE, shared native and WebAssembly interfaces, synthetic replay, orbit projection, localized dashboard and CLI.
- 中文 · 增加地面 LTE、原生与 WebAssembly 共用接口、合成回放、轨道投影、多语言仪表盘和命令行。
- 日本語 · 地上 LTE、ネイティブと WebAssembly の共通 API、模擬再生、軌道計算、多言語画面と CLI を追加。

## Rust 0.0.1 · 2026-12-30

- EN · Port cell readers, BLE advertising, 5G sync, SDARS measurements and D2C LTE decoding with sample and negative tests.
- 中文 · 移植小区消息、蓝牙广播、5G 同步、卫星广播测量及 D2C LTE 解码，增加样本和反例测试。
- 日本語 · セル情報、BLE、5G 同期、衛星ラジオ測定と D2C LTE の復号を移植し、標本と陰性対照を追加。

## Rust 0.0.0 · 2026-12-30

- EN · Start the Rust workspace at reference a446286. Pin Lean and mathlib4.
- 中文 · 以 a446286 为对照建立 Rust 工作区，锁定 Lean 和 mathlib4。
- 日本語 · a446286 を基準に Rust ワークスペースを作成。Lean と mathlib4 を固定。
