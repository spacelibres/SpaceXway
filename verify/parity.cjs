// Compare actual WASM execution against the same native release binary.
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const {execFileSync} = require('node:child_process');
const api = require('../dist/nodejs/observatory.js');
const binary = process.platform === 'win32' ? 'target/release/observatory.exe' : 'target/release/observatory';
const cases = [['ble 2404 37','ble_2404'], ['nr 2140 2.5 15','nr_2140'], ['nr-decode 2141.05 15 2.5 123 124','nr_2140'], ['plan 2.5 1992.5','d2c_1997'], ['sdars 2.5','sdars_2333'], ['d2c 2.5','d2c_1997'], ['lte 2140 2.5','lte_2140'], ['tower 2140 2.5','lte_2140'], ['tower 2140 2.5','lte_m']];
for (const [cmd,name] of cases) {
  const path = 'samples/' + name + '.bin';
  const [op,...args] = cmd.split(' ');
  const native = JSON.parse(execFileSync(binary,[op,path,...args]));
  const wasm = JSON.parse(api.analyze(cmd,readFileSync(path)));
  if (op === 'd2c') {
    for (const [i,c] of wasm.cells.entries()) {
      const z = native.cells[i].crs_z;
      if (c.crs_z !== z) console.log('crs_z', c.pci, c.crs_z, z);
      assert.ok(Math.abs(c.crs_z - z) < (c.pci === 211 ? 0.10000001 : 1e-10));
      delete c.crs_z;
      delete native.cells[i].crs_z;
    }
  }
  assert.deepEqual(wasm, native);
  console.log('PASS',cmd);
}
const t = 1750000000;
const demo = new api.Demo(t);
assert.equal(JSON.parse(demo.request('GET','api/sky','',t)).up.length,14);
assert.equal(JSON.parse(demo.request('GET','api/state','',t)).sat_detection.length,21);
assert.throws(() => api.analyze('d2c 2.5',new Uint8Array(8)));
assert.equal(demo.picture('api/frame.png',t)[0],137);
assert.equal(demo.picture('api/frame.bmp',t)[0],66);
assert.ok(demo.request('GET','api/export/towers.csv','',t).includes('Test network'));
demo.free();
console.log('PASS demo, orbit and invalid capture');

const globe = require('../dist/nodejs/listen_globe.js');
assert.ok(globe.page('en').includes('<title>SpaceXway.com</title>'));
const skyScript = globe.globe_script();
new (require('node:vm').Script)(skyScript);
assert.equal(globe.faint_catalogue().length,364318*9);
assert.equal(globe.light_catalogue().length,364318*11);
assert.equal(globe.gaia_tile_index(5,63,31),2729);
assert.equal(globe.gaia_tile_index(5,64,31),undefined);
assert.ok(Buffer.from(globe.galaxy_texture()).equals(readFileSync('listen/sky/gaia-dr4.jpg')));
assert.ok(skyScript.includes('textureLod(uGalaxy') && skyScript.includes('textureLod(uTiles'));
assert.ok(skyScript.includes('texelFetch(uPages') && skyScript.includes('/gaia/dr4-v1/'));
assert.ok(!skyScript.includes('__GALAXY_SHADER__') && !skyScript.includes('__TILES__'));
assert.ok(skyScript.includes('field.put(chunk,ready*8,size*8)'));
assert.ok(skyScript.includes('if (dt > 0) finish();') && skyScript.includes('uSkyPrimary'));
assert.ok(skyScript.includes('uTwinkle') && skyScript.includes('floatBitsToUint(p.x)'));
const orders = Buffer.from(skyScript.match(/const skyOrder=atob\('([^']+)'\)/)[1],'base64');
assert.equal(orders.length,468661);
assert.equal(orders.filter(n=>n<24).length,96*48*24);
assert.ok(skyScript.includes('in float aOrder;') && skyScript.includes('nearLine('));
assert.ok(skyScript.includes('figures.draw(spin,m,dt)') && skyScript.includes('猎户座'));
assert.ok(!skyScript.includes('const rnd = () => (r = r * 16807'));
assert.equal(readFileSync('listen/sky/dr4.bin').length, 104343 * 9);
const tags = require('node:fs').readdirSync('listen/i18n').filter(f=>f.endsWith('.txt'));
assert.equal(tags.length,23);
const cityRows = readFileSync('listen/vi/places.tsv','utf8').trim().split(/\r?\n/).slice(1).map(row=>row.split('\t')[0]);
const seedPlaces = JSON.parse(readFileSync('listen/site/seed.js','utf8').match(/"places":(\[\[.*?\]\])/)[1]);
assert.deepEqual(cityRows, [...seedPlaces.map(place=>place[0]), 'Virginia']);
assert.deepEqual([0,21,50].map(i=>cityRows[i]), ['Tokyo','Sydney','Berlin']);
for (const file of tags) {
  const lang = file.slice(0,-4);
  const strings = Object.fromEntries(readFileSync('listen/i18n/' + file,'utf8').trim().split(/\r?\n/).map(line=>line.split('=')));
  const label = strings.Connect;
  const html = globe.page(lang);
  for (const key of ['sx_how','sx_mine','sx_explain','sx_share','sx_public','sx_risk','sx_terminals','sx_rights','sx_adapt']) {
    assert.ok(html.includes(strings[key]), lang + ' ' + key);
  }
  assert.ok(html.includes('github.com/spacelibres/SpaceXway') && html.includes('© 2026 Keven Crick'));
  assert.ok(globe.page(lang).includes('<html lang="' + lang + '"'));
  assert.ok(globe.page(lang).includes('dir="auto" selected>' + strings.Autonym + '<'));
  assert.ok(globe.page(lang).includes('>' + label + '<'));
  for (const live of [true, false]) {
    const script = globe.station(lang, live);
    for (const key of ['sx_incl','sx_elements','sx_signal','sx_explain','sx_scan','sx_hit','sx_skyzoom','sx_move']) {
      assert.ok(script.includes(strings[key]), lang + ' ' + key);
    }
    assert.ok(script.includes("sum('detections')"));
    assert.ok(script.includes('d.show();') && !script.includes('d.showModal();'));
    new (require('node:vm').Script)(script); // Parse without executing browser code.
    assert.ok(script.includes(strings['Color theme']) && script.includes(strings['Orbit trails']));
    assert.equal((script.match(/"planetOnDark":/g) || []).length, 6);
    assert.ok(script.includes('companion = ' + !live + ','));
    assert.ok(script.includes("fetch('/api/state'"));
  }
}
assert.equal(globe.public_feed('/api/v1/tles.json'), true);
assert.equal(globe.public_feed('/api/v1/tles.json?grid=AA00'), false);
const images = [...readFileSync('listen/site/seed.js','utf8').matchAll(/"name":"(esp32[a-z0-9.-]+\.bin)","hash":"([a-f0-9]{64})"/g)];
assert.equal(images.length, 2);
for (const [, name, hash] of images) {
  assert.equal(require('node:crypto').createHash('sha256').update(readFileSync('listen/site/' + name)).digest('hex'), hash);
}
console.log('PASS SpaceXway.com WASM, localized scripts, feed paths and firmware hashes');
