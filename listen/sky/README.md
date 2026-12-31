# SpaceXway.com · Celestial background

The sphere contains **468,661 unique Gaia DR4 sources**. This is a magnitude-limited display sample from the [ESA archive](https://gea.esac.esa.int/archive/). The viewer works without a catalogue server. It uses the published ICRS positions and rotates by sidereal time. It does not propagate individual proper motions. Colours and brightness are illustrative. The sky uses a wider field than the Earth camera, so this is not an astrometric pointing instrument.

## Reproduce the catalogue

On 2026-12-30 UTC the Gaia TAP endpoint returned the following CSV query with MAXREC 200000.

```sql
SELECT source_id, ra, dec, phot_g_mean_mag, bp_rp
FROM gaiadr4.gaia_source
WHERE phot_g_mean_mag < 8.5 AND ra IS NOT NULL AND dec IS NOT NULL
```

Save this response as `target/dr4.csv`. Repeat the same query with `phot_g_mean_mag < 10` and MAXREC 900000, saving the result as `target/sky11.csv`. Run from the workspace root

```sh
rustc --edition 2024 -O listen/tools/pack_gaia.rs -o target/pack_gaia
./target/pack_gaia target/dr4.csv target/sky11.csv
```

The raw response SHA-256 was `02db327f5514ae20c528c3169a01752c5e1659f42f3d2a3a4f4caf9a0253fcac`. The second response SHA-256 was `8e48334013ef8ba2674d2a31b60e32971b48f25a043d28cdb4e00132131fa045`. The second response had 466,945 rows including 102,627 matches, omitting 1,716 original bright sources. TAP row order and coverage can vary. This sample is the union of those snapshots. The importer rejects conflicting records and sorts by unique source ID. The first 104,343 bright sources (G < 8.5) load with the viewer. The other 364,318 use the extended layer loaded in the background. Each nine-byte record holds two little-endian unsigned 24-bit fractions for RA/360 and (Dec+90)/180, G in signed millimagnitudes and an offset BP−RP colour index. 602 records in these original snapshots lack BP−RP. Check the packed file against SHA256SUMS.

## Stellar light and diffuse sky

The viewer uses the original G magnitude and coordinates, plus three display colour bytes in eleven-byte records. The extended viewer layer is served as `dr4-light.bin`. The raw nine-byte catalogues remain unchanged. The display brightness is proportional to a compressed power of G-band flux with a soft highlight limit. Halo radius increases with flux. The Settings sliders for the Milky Way and individual stars work independently.

Rebuild the colour tables using the two original snapshots above and the following ESA TAP results (CSV, MAXREC 900000). The importer matches 64-bit source IDs and verifies both coordinates and magnitude against every packed row.

```sql
SELECT source_id,phot_bp_mean_mag,phot_rp_mean_mag,teff,logg,mh
FROM gaiadr4.gaia_source
WHERE phot_g_mean_mag < 10 AND ra IS NOT NULL AND dec IS NOT NULL

SELECT a.source_id,c.mgfe_gspspec,c.cafe_gspspec,c.tife_gspspec
FROM gaiadr4.gaia_source AS a JOIN gaiadr4.ap_chem AS c ON a.source_id=c.source_id
WHERE a.phot_g_mean_mag < 10
```

The respective CSV checksums were `1bc721c38867ec0607e291a1bab31379c47b5f458ff59ea420cc32d2aedf14dd` and `b5ed9efcd4eb3e8d52e46d9be39b9f3af796e4dd888ba109662a1fc8dabd2a8d`. Re-running the archive queries can change coverage and order.

```sh
rustc --edition 2024 -O listen/tools/stellar_light.rs -o target/light
./target/light target/dr4.csv target/sky11.csv target/properties13.csv target/chem13.csv
```

- 461,890 sources use both measured passband differences BP−G and G−RP. Another 6,169 use the older BP−RP alone. Five use similar stars and 597 remain neutral.
- The [atmospheric model](https://gea.esac.esa.int/archive/documentation/GDR4/Gaia_archive/chap_datamodel/sec_dm_main_source_catalogue/ssec_dm_gaia_source.html) groups stars by temperature (100 K), surface gravity (0.5 dex) and metallicity (0.25 dex). 438,109 have comparison groups of at least 16 stars. For 285,079 of these, [Mg/Fe, Ca/Fe or Ti/Fe](https://gea.esac.esa.int/archive/documentation/GDR4/Gaia_archive/chap_datamodel/sec_dm_astrophysical_parameters/ssec_dm_ap_chem.html) contribute median colour residuals in 0.1 dex bins with at least 50 entries. The adjustment to measured colours is capped at 0.036 mag per channel. A correlation in these observations does not identify an element as the cause of a visible hue.
- The display uses a chosen white point, enhanced colour contrast and a broad-band green estimate bounded by the red and blue channels. These colours illustrate stellar diversity. They cannot be used as calibrated spectra.

The diffuse layer uses [ESA/Gaia/DPAC's Cartesian DR4 sky](https://www.esa.int/media/about-us/directorates/science/gaia/the-milky-way-in-full-colour-from-gaia-s-data-release-4) with acknowledgements to Sandro Moreira, Andre Moitinho and GAVS. The [source PNG](https://media.esa.int/global/public/common/image/2026/11/gaia-dr4-rgb-cartesian-16000x8000.png) has SHA-256 `4fda12e280f5a547aeaef352da0512539ee6c32cf89e1b687effb18077d85a4c`. The map, including resizing, JPEG encoding and display adjustments by SpaceXway.com, is distributed under [CC BY-SA 3.0 IGO](https://creativecommons.org/licenses/by-sa/3.0/igo/). See [credits](credits.txt). The shader transforms each camera ray from the rotating frame through ICRS to Galactic longitude and latitude. The survey includes light from the resolved stars too, so the additive layers are for visualisation only.

```sh
cargo run --locked --manifest-path listen/tools/texture/Cargo.toml --target-dir target/texture --release -- target/esa14.png
```

The Rust tool produces a 1000 × 500 overview and 2,730 JPEG tiles in `dr4-tiles.bin`. Each level doubles both axes from 2 × 1 through 64 × 32 tiles. The 250 × 250 interior preserves the source pixel grid at level 5. The three-pixel apron wraps longitude and clamps latitude for bilinear sampling. Each 256 × 256 tile is served at `/gaia/dr4-v1/{z}/{x}/{y}.jpg` with immutable HTTP caching. Change the URL version if tile bytes change.

Static WASM hosts can use `gaia_tile_index(z,x,y)` to read two consecutive little-endian u32 offsets from byte 4 × index in the pack. Serve the JPEG between the offsets (end exclusive) at the same URL. The overview remains usable offline. A WebGL array holds up to 72 pages on coarse pointers and 128 on desktop, with four requests in flight. The sky magnification changes with inverse camera range to the power 0.43, then applies the independent sky zoom control. This is a visual depth cue, not a physical simulation of stellar parallax.

在设置中分别调节银河缩放、银河背景和恒星亮度。星色以实测光度为主，部分恒星结合温度、表面重力、金属丰度及镁、钙、钛相对铁丰度的统计关系进行微调。星图仅供可视化。

設定で星空のズーム、天の川と星の明るさを個別に調整できます。測光に基づく星色には、一部の星で温度、表面重力、金属量、マグネシウム、カルシウム、チタンの鉄に対する存在量に応じた統計的な補正を施しています。観賞用の表示です。

## Presentation and star light

The two prewarm camera poses render offscreen. During a resolution change the renderer keeps the last visible frame until it can resize and composite the new frame in the same callback. The Gaia layer brightens from black over 2.8 seconds of animation time. A late overview texture fades independently, without lowering the brightness of resident tiles. Faint-star batches fade in as a single field once uploaded.

The primary and auxiliary theme colours tint the diffuse sky in Galactic coordinates. Individual star colours retain their catalogue ratios. Each visible star uses its original direction to select phases and rates for two smooth brightness oscillations. They use elapsed display time and are independent of simulation speed. The maximum modulation ranges from ±13% on bright stars to ±24% on faint stars. These variations are a display effect, not Gaia variability measurements. The system reduced-motion setting disables twinkling and skips the sky brightness ramp.

星空从黑色渐亮，底色随主题变化。恒星闪烁是显示效果，不代表 Gaia 实测变光。系统开启“减少动态效果”后停止闪烁。

星空は暗闇から徐々に明るくなり、背景色はテーマに合わせて変わります。星の瞬きは演出であり、Gaia の変光観測ではありません。端末の視差効果を減らす設定で瞬きを無効にできます。

## Display density

Rust orders the sample by G magnitude within 96 × 48 equal-solid-angle bins in right ascension and sin(declination). The shader gradually fades the dimmer ranks in crowded fields. Its target of 24–70 per cell at desktop home zoom compensates for perspective near the edges of the screen. The rank budget then scales by 0.45–2 depending on magnification and screen width. Bright stars are exempt. This is a visual density adjustment, so displayed counts and brightness should not be used for photometry. Original coordinates and both catalogue files are unchanged.

## Constellations and names

[Olaf Frohn’s D3-Celestial](https://github.com/ofrohn/d3-celestial/tree/7e720a3de062059d4c5400a379146a601d9010e0/data) supplies the paths and label anchors. Its 89 figures represent 88 constellations with two parts for Serpens. Additional translations use the same row order. Lines render before the planet, and names avoid Earth, active labels and controls. When the centre is crowded the viewer tries other visible points on the same figure. The Bright Star Catalogue supplies stars up to magnitude 3.5 where no bright Gaia neighbour is found within 0.08 degrees. See [credits](credits.txt) and [licence](../../LICENSES/BSD-3-Clause-d3-celestial.txt).

在三维地球的设置中调节星座连线或关闭星座名称。星空随恒星时旋转，二维地图不叠加星空。Gaia DR4 样本共 468,661 颗，设置中可独立开关暗星。

3D 地球の設定で星座線の明るさと星座名の表示を変更できます。Gaia DR4 の 468,661 天体を使用し、暗い星は個別に表示を切り替えられます。
