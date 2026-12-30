# SpaceXway.com · Local globe

[English UI](http://127.0.0.1:8081/) · [中文界面](http://127.0.0.1:8081/?lang=zh-CN) · [日本語 UI](http://127.0.0.1:8081/?lang=ja) · [Original](https://listentospace.com/) · [Credits](site/NOTICES.txt)

```sh
# From the Cargo workspace root
cargo run --locked --release -p obs-listen
# For an offline globe, stop the first instance and run
cargo run --locked --release -p obs-listen -- --offline --lang zh-CN
# Optional receiver in a second terminal
cargo run --locked --release -p observatory -- --demo --lang zh-CN
```

## 中文

打开上方链接即可使用。点顶栏的彩色圆形图标或进入设置，可切换六套 VI 配色。浏览器会记住选择，恢复默认值会回到电光蓝。顶栏地球图标可切换 23 种语言并保存选择，切换时会重新加载页面。链接中的语言参数优先。卫星详情、站点、问答、共享提示和安装摘要会随语言切换。设备名、机器命令、原始许可和部分专名保留原文。需启用 WebGL2。点击「连接」后再点击窗口内的连接按钮即可查看本机模拟频谱。请勿公开转发本机端口。

默认模式通过本机 Rust 服务向官网请求公开数据，官网可见请求 IP 和时间。使用 `--offline` 仅显示内置轨道与图像，星历不会自动更新。接收机数据走独立的本机只读接口，不会自动共享。「创建接收站」提供两个终端的 Cargo 命令。「连接」只在本机页面读取模拟频谱。拖动标题或顶部短横条可移动窗口，双击可复位。此版本没有重建生产环境的数据采集、上报或管理服务。

## English

Select one of 23 languages from the globe button. Changing language reloads the page, retaining the theme. Explicit language links take precedence over the saved selection. Use the color button in the header or Settings to select one of six VI themes. The choice is stored locally. Reset returns to electric blue. Use WebGL2. Choose **Connect**, then confirm in the dialog to read the local demo spectrum. Keep both ports on loopback. The public service can see the IP and time of feed requests. Launch with `--offline` to use only the embedded orbit and imagery snapshot. Use **Set up station** for the two Cargo commands. Only the loopback viewer can read the demo spectrum. Drag a window by its title or grip. Double-click to reset. No production collection, publishing or administration service is included.

## 日本語

地球アイコンから 23 言語を選択できます。切り替え時は配色を保ったまま再読み込みします。上部のカラーボタンか設定画面で 6 種類の配色を選べます。選択はブラウザーに保存され、リセットするとブルーに戻ります。WebGL2 が必要です。「接続」を選び、ダイアログで接続するとローカルのデモ信号を表示します。ポートを外部に公開しないでください。通常は公式サイトが公開データの要求元 IP と時刻を確認できます。`--offline` では内蔵の軌道と画像を利用します。衛星の詳細、質問と回答、局、プライバシーと設定の案内も切り替わります。固有名詞、コマンド、原文のライセンスは維持します。受信局の投稿や本番サーバーの管理機能は含みません。

[Gaia DR4 · 468,661](sky/README.md) · [Setup / 创建接收站 / 受信局を作成](https://www.spacexway.com/#join) · [Local pairing / 本机连接 / ローカル接続](http://127.0.0.1:8081/#pair)

## Languages · 语言 · 言語

[English](http://127.0.0.1:8081/?lang=en) · [简体中文](http://127.0.0.1:8081/?lang=zh-CN) · [日本語](http://127.0.0.1:8081/?lang=ja) · [한국어](http://127.0.0.1:8081/?lang=ko) · [Español](http://127.0.0.1:8081/?lang=es) · [Français](http://127.0.0.1:8081/?lang=fr) · [Deutsch](http://127.0.0.1:8081/?lang=de) · [Italiano](http://127.0.0.1:8081/?lang=it) · [Português (Brasil)](http://127.0.0.1:8081/?lang=pt-BR) · [Nederlands](http://127.0.0.1:8081/?lang=nl) · [Русский](http://127.0.0.1:8081/?lang=ru) · [Polski](http://127.0.0.1:8081/?lang=pl) · [Українська](http://127.0.0.1:8081/?lang=uk) · [Türkçe](http://127.0.0.1:8081/?lang=tr) · [العربية](http://127.0.0.1:8081/?lang=ar) · [हिन्दी](http://127.0.0.1:8081/?lang=hi) · [Bahasa Indonesia](http://127.0.0.1:8081/?lang=id) · [Tiếng Việt](http://127.0.0.1:8081/?lang=vi) · [ไทย](http://127.0.0.1:8081/?lang=th) · [Svenska](http://127.0.0.1:8081/?lang=sv) · [Čeština](http://127.0.0.1:8081/?lang=cs) · [Română](http://127.0.0.1:8081/?lang=ro) · [Ελληνικά](http://127.0.0.1:8081/?lang=el)

Use `obs-listen --languages` to list accepted codes and `obs-listen --lang fr` to set a server default. Each UTF-8 file in [i18n](i18n) contains 194 entries in the same order. Keep one key and value per line. The Rust renderer applies the [globe](vi/globe.tsv) and [station](vi/station.tsv) presentation overlays against the pinned snapshot, then expands catalogue fields in the [panels](vi/panels.html), [questions and credits](vi/about.html) and live labels. Changing a source fragment or losing a field fails tests. Preserve protocol names, equipment identifiers, commands, licence originals and proper names without a localized form. The upstream installation and sharing commands refer to the original project. The local Rust viewer does not run them.

## Source and boundaries

- [Keven Crick's program](https://listentospace.com/NOTICES.txt), copyright 2026, [GPL-3.0-only](../LICENSE). Retrieved 2026-12-30. Each file under [site](site) has the same path relative to [the original site](https://listentospace.com/). [SHA256SUMS](../SHA256SUMS) pins all 15 files. Preserve credits and the separate licences in [NOTICES.txt](site/NOTICES.txt). [Firmware source and instructions](https://github.com/Keven-Crick/esp32-space-observatory/tree/v1.3.0/firmware). No hardware flashing was tested.
- The [receiver repository at a28dc0d](https://github.com/Keven-Crick/esp32-space-observatory/tree/a28dc0d9cfde70514ba54e1baf299f96fbfa4093) has its own dashboard and a separate collector. The site snapshot here came directly from the author's published files.
- The original WebGL renderer, satellite.js, visual assets, styles and browser interactions remain in their original formats. The Rust [identity module](src/identity.rs) applies the SpaceXway.com name, master icon, [palette tokens](vi/palette-tokens.json) and [style layer](vi/space.css) without editing the upstream snapshot. The native service also adapts station.js for pairing, language and optional feeds. Both color selectors use the same WebGL and local settings callbacks. The install manifest uses the default blue icon. The tab icon follows the current theme. Explicit language links also change the station.js URL. The original renderer selects its built-in fallback for worker decoding on port 8081.
- [Native service](src/native.rs) accepts GET and HEAD on 127.0.0.1:8081. Receiver pairing reads only 127.0.0.1:8080/api/state. Public feeds use HTTPS to listentospace.com/api/v1, with fixed names and validated pagination, no forwarded cookies, coordinates, request bodies or arbitrary destinations. Public reports can expire. The server does not persist them. The pinned snapshot retains the original firmware files for parity checks. The Rust setup flow uses Cargo and does not flash a board.
- [Shared Rust library](src/lib.rs) builds natively and for wasm32-unknown-unknown. The verification scripts produce browser and Node bindings for page, station and public_feed and execute the Node checks. Native HTTP and TLS run outside WASM. [Mathlib verification](../formal/Observatory.lean) covers the integer time interval for public reports. It does not prove rendering equivalence, orbital precision or network behavior.
