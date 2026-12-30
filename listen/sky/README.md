# SpaceXway.com · Celestial background

The sphere contains **104,343 unique Gaia DR4 sources**. This is a magnitude-limited display sample from the [ESA archive](https://gea.esac.esa.int/archive/). The viewer works without a catalogue server. It uses the published ICRS positions and rotates by sidereal time. It does not propagate individual proper motions. Colours and brightness are illustrative. The sky uses a wider field than the Earth camera, so this is not an astrometric pointing instrument.

## Reproduce the catalogue

On 2026-12-30 UTC the Gaia TAP endpoint returned the following CSV query with MAXREC 200000.

```sql
SELECT source_id, ra, dec, phot_g_mean_mag, bp_rp
FROM gaiadr4.gaia_source
WHERE phot_g_mean_mag < 8.5 AND ra IS NOT NULL AND dec IS NOT NULL
```

From the workspace root, save the CSV as target/dr4.csv, then run

```sh
rustc --edition 2024 -O listen/tools/pack_gaia.rs -o target/pack_gaia
./target/pack_gaia target/dr4.csv
```

The raw response SHA-256 was `02db327f5514ae20c528c3169a01752c5e1659f42f3d2a3a4f4caf9a0253fcac`. TAP row order can vary. The importer rejects duplicate IDs and sorts by source ID before packing. Each nine-byte record holds two little-endian unsigned 24-bit fractions for RA/360 and (Dec+90)/180, G in signed millimagnitudes and an offset BP−RP colour index. 151 records lack colour and use a neutral value. Check the packed file against SHA256SUMS.

## Constellations and names

[Olaf Frohn’s D3-Celestial](https://github.com/ofrohn/d3-celestial/tree/7e720a3de062059d4c5400a379146a601d9010e0/data) supplies the paths and label anchors. Its 89 figures represent 88 constellations with two parts for Serpens. Additional translations use the same row order. Lines render before the planet, and labels are hidden for occulted centres and overlapping names. The Bright Star Catalogue supplies stars up to magnitude 3.5 where no bright Gaia neighbour is found within 0.08 degrees. See [credits](credits.txt) and [licence](../../LICENSES/BSD-3-Clause-d3-celestial.txt).

在三维地球的设置中调节星座连线或关闭星座名称。星空随恒星时旋转，二维地图不叠加星空。这里只使用 Gaia DR4 的亮星子集。

3D 地球の設定で星座線の明るさと星座名の表示を変更できます。背景には Gaia DR4 の明るい天体を使用しています。
