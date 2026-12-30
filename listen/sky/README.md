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

The raw response SHA-256 was `02db327f5514ae20c528c3169a01752c5e1659f42f3d2a3a4f4caf9a0253fcac`. The second response SHA-256 was `8e48334013ef8ba2674d2a31b60e32971b48f25a043d28cdb4e00132131fa045`. The second response had 466,945 rows including 102,627 matches, omitting 1,716 original bright sources. TAP row order and coverage can vary. This sample is the union of those snapshots. The importer rejects conflicting records and sorts by unique source ID. The first 104,343 bright sources (G < 8.5) load with the viewer. The other 364,318 are loaded from dr4-faint.bin in the background. Each nine-byte record holds two little-endian unsigned 24-bit fractions for RA/360 and (Dec+90)/180, G in signed millimagnitudes and an offset BP−RP colour index. 602 records lack colour and use a neutral value. Check the packed file against SHA256SUMS.

## Display density

Rust orders the sample by G magnitude within 96 × 48 equal-solid-angle bins in right ascension and sin(declination). The shader gradually fades the dimmer ranks in crowded fields. Its target of 24–70 per cell compensates for perspective near the edges of the screen. Bright stars are exempt. This is a visual density adjustment, so displayed counts and brightness should not be used for photometry. Original coordinates and both catalogue files are unchanged.

## Constellations and names

[Olaf Frohn’s D3-Celestial](https://github.com/ofrohn/d3-celestial/tree/7e720a3de062059d4c5400a379146a601d9010e0/data) supplies the paths and label anchors. Its 89 figures represent 88 constellations with two parts for Serpens. Additional translations use the same row order. Lines render before the planet, and names avoid Earth, active labels and controls. When the centre is crowded the viewer tries other visible points on the same figure. The Bright Star Catalogue supplies stars up to magnitude 3.5 where no bright Gaia neighbour is found within 0.08 degrees. See [credits](credits.txt) and [licence](../../LICENSES/BSD-3-Clause-d3-celestial.txt).

在三维地球的设置中调节星座连线或关闭星座名称。星空随恒星时旋转，二维地图不叠加星空。Gaia DR4 样本共 468,661 颗，设置中可独立开关暗星。

3D 地球の設定で星座線の明るさと星座名の表示を変更できます。Gaia DR4 の 468,661 天体を使用し、暗い星は個別に表示を切り替えられます。
