/* app.js: the page of the observatory. Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
   Reads /api/state, /api/sky, /api/history and /api/stations of its own server. All text is set as text, never as HTML. */
(() => {
'use strict';
const $ = s => document.querySelector(s), has = v => v !== null && v !== undefined, num = (v, d = 1) => has(v) ? (+v).toFixed(d).replace('-', '\u2212') : '\u2013';
const GROUPS = { d2c: { c: '#34D399' }, sxm: { c: '#F59E0B' }, gps: { c: '#45C8DC' }, glo: { c: '#FF6F59' }, gal: { c: '#A78BFA' }, bds: { c: '#F472B6' }, iss: { c: '#F2F2F0' }, wx: { c: '#7DB2FF' }, com: { c: '#B8B08D' } };
let S = null, K = null, N = [], skew = 0, dome = null, band = '2400-2484', rows = [], rowsBand = '2400-2484', uiRev = null;
const now = () => Date.now() + skew, ago = t => { const s = Math.max(0, (now() - (typeof t === 'number' ? t * 1000 : Date.parse(t))) / 1000); return s < 90 ? `${s.toFixed(0)} s` : s < 5400 ? `${(s / 60).toFixed(0)} min` : `${(s / 3600).toFixed(0)} h`; };
const side = a => ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'][Math.round(a / 45) % 8];
const PLMN = { '234-10': 'O2 UK', '234-15': 'Vodafone UK', '234-20': 'Three UK', '234-30': 'EE', '310-260': 'T-Mobile US', '310-410': 'AT&T', '311-480': 'Verizon', '313-100': 'FirstNet', '440-55': 'KDDI au', '505-01': 'Telstra', '505-02': 'Optus', '505-03': 'Vodafone', '722-07': 'Movistar', '722-070': 'Movistar', '722-310': 'Claro', '722-34': 'Personal', '722-341': 'Personal', '724-02': 'TIM', '724-03': 'TIM', '724-04': 'TIM', '724-05': 'Claro', '724-06': 'Vivo', '724-10': 'Vivo', '724-11': 'Vivo', '724-21': 'Ligue', '724-23': 'Vivo', '724-32': 'Algar', '724-33': 'Algar', '724-34': 'Algar', '724-38': 'Claro', '724-39': 'Claro' }, nets = a => a?.map(p => PLMN[p] ? `${p} ${PLMN[p]}` : p).join(' ');

function el(tag, text, cls) { const e = document.createElement(tag); if (has(text)) e.textContent = text; if (cls) e.className = cls; return e; }
async function get(path) { const r = await fetch(path, { cache: 'no-store' }); if (!r.ok) throw new Error(r.status); return r.json(); }
async function order(path, body) { try { const r = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }); if (r.ok) await state(); } catch {} }
function detail(title, o) { const d = $('#detail'); d.querySelector('h2').textContent = title; d.querySelector('pre').textContent = typeof o === 'string' ? o : JSON.stringify(o, null, 2); d.showModal(); }
/* cols: [heading, value(row) -> text or [text, class], numeric]. A table is only touched when its text changed, so a selection survives */
function table(sel, cols, list, open, empty) {
  const t = $(sel), body = el('tbody'), hr = el('tr'); for (const [h, , n] of cols) hr.append(el('th', h, n ? 'n' : ''));
  for (const r of list) { const tr = el('tr'); for (const [, f, n] of cols) { const v = f(r), [s, c] = Array.isArray(v) ? v : [v, '']; const td = el('td', null, n ? 'n' : ''); td.append(el('span', s ?? '\u2013', c)); tr.append(td); } if (open) { tr.tabIndex = 0; tr.onclick = () => open(r); tr.onkeydown = e => { if (e.key === 'Enter') open(r); }; } body.append(tr); }
  if (!list.length) { const tr = el('tr', null, 'none'), td = el('td', empty); td.colSpan = cols.length; tr.append(td); body.append(tr); }
  const head = el('thead'); head.append(hr); if (t.textContent !== head.textContent + body.textContent) t.replaceChildren(head, body); else [...t.tBodies[0].rows].forEach((tr, i) => { if (open && list[i]) { tr.onclick = () => open(list[i]); tr.onkeydown = e => { if (e.key === 'Enter') open(list[i]); }; } });
}

/* ---- sky ---- */
function sky() {
  if (!K || !S) return; const box = $('#sky3d');
  if (!dome && box.clientWidth) {
    if (window.Sky3D?.supported()) dome = window.Sky3D.create(box, { mode: 'dome', site: { lat: S.site.lat, lon: S.site.lon }, groups: GROUPS, onSelect: c => c && craft(c) });
    else { box.replaceChildren(el('p', 'This browser has no WebGL2, so the 3D sky cannot be drawn. The list beside it has the same satellites.')); dome = { update() {}, setMode() {}, zoomPreset() {}, setStations() {}, lock() {} }; }
    dome.setStations(N);
  }
  dome?.update({ up: K.up, epochMs: K.epoch * 1000, nowMs: now(), catalogue: K.craft });
  const heard = K.up.filter(c => c.heard).length; $('#sky-cap').textContent = `${heard} heard, ${K.up.length - heard} predicted from orbital elements · ${num(S.site.lat, 1)}\u00B0, ${num(S.site.lon, 1)}\u00B0`; $('#up-cap').textContent = `above 5\u00B0`;
  table('#t-up', [['Satellite', c => [c.name, c.heard ? 'em' : '']], ['Up', c => `${num(c.el, 0)}\u00B0`, 1], ['Toward', c => side(c.az)], ['km', c => c.km.toLocaleString('en-US'), 1], ['Status', c => c.heard ? [{ decoded: 'heard, SIB1', carrier: c.g === 'd2c' ? 'number fits' : 'band heard' }[c.heard.tier], c.heard.tier === 'decoded' ? 'em' : 'am'] : 'predicted']], K.up, c => { dome?.lock(c.name); craft(c); }, 'Waiting for orbital elements');
}
function craft(c) { const k = K.craft[c.name]; detail(c.name, [`${num(c.el)}\u00B0 above the horizon toward ${side(c.az)} (${num(c.az, 0)}\u00B0)`, `${c.km.toLocaleString('en-US')} km away, ${c.alt.toLocaleString('en-US')} km high, ${num(c.v, 2)} km/s`, `Doppler without correction ${num(c.dop / 1000)} kHz`, k && `${k[4]}, operator ${k[3]}`, `orbital elements ${num(c.age_h, 0)} h old`, c.heard ? c.heard.note : 'not heard, position predicted'].filter(Boolean).join('\n')); }

/* ---- spectrum and waterfall ---- */
function sheet(id) { const c = $(id), d = Math.min(devicePixelRatio || 1, 2), w = c.clientWidth, h = c.clientHeight; if (c.width !== Math.round(w * d) || c.height !== Math.round(h * d)) { c.width = Math.round(w * d); c.height = Math.round(h * d); } const g = c.getContext('2d'); g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); return [g, w, h]; }
const RAMP = [[0, 0, 0], [6, 30, 44], [10, 90, 104], [28, 180, 140], [230, 220, 120], [255, 255, 245]], ramp = x => { const f = Math.min(.9999, Math.max(0, x)) * (RAMP.length - 1), i = Math.floor(f); return RAMP[i].map((v, k) => v + (RAMP[i + 1][k] - v) * (f - i)); };
function spectrum() {
  const b = S?.bands[band], [g, w, h] = sheet('#spectrum'), L = 44, B = h - 20; g.font = '11px ui-monospace, Menlo, monospace'; g.fillStyle = '#868683';
  if (!b || !b.avg_db?.length || b.avg_db.length < 2) { g.fillText('no sweep of this band yet', L, h / 2); sheet('#fall'); $('#spec-cap').textContent = ''; $('#spec-note').textContent = ''; return; }
  const n = b.avg_db.length, f = k => b.f0_mhz + k * b.step_mhz, lo = Math.floor((Math.min(...(b.ctl_db || []), ...b.avg_db) - 1) / 5) * 5, hi = Math.max(lo + 5, Math.ceil((Math.max(...b.peak_db) + 1) / 5) * 5), x = k => L + (w - L - 4) * k / (n - 1), y = v => 6 + (B - 6) * (hi - v) / (hi - lo);
  g.strokeStyle = '#14171C'; for (let v = lo; v <= hi; v += hi - lo > 40 ? 10 : 5) { g.beginPath(); g.moveTo(L, y(v)); g.lineTo(w, y(v)); g.stroke(); g.fillText(`${v} dB`, 0, y(v) + 4); }
  const span = f(n - 1) - f(0), step = [1, 2, 5, 10, 20, 50].find(s => span / s < w / 80) || 50; for (let q = Math.ceil(f(0) / step) * step; q <= f(n - 1); q += step) { const X = x((q - b.f0_mhz) / b.step_mhz); g.beginPath(); g.moveTo(X, 6); g.lineTo(X, B); g.stroke(); if (X < w - 30) g.fillText(q, Math.max(L, X - 13), h - 5); }
  const line = (d, c, z) => { g.strokeStyle = c; g.lineWidth = z; g.beginPath(); d.forEach((v, k) => k ? g.lineTo(x(k), y(v)) : g.moveTo(x(k), y(v))); g.stroke(); g.lineWidth = 1; };
  if (b.ctl_db) line(b.ctl_db, '#6B7280', 1); $('#ctl-key').textContent = b.ctl_db ? 'control: antenna switch released' : 'no control: this board has no antenna switch'; line(b.peak_db, '#1F6B4F', 1); g.beginPath(); b.avg_db.forEach((v, k) => k ? g.lineTo(x(k), y(v)) : g.moveTo(x(k), y(v))); g.lineTo(x(n - 1), B); g.lineTo(L, B); g.closePath(); g.fillStyle = '#34D39922'; g.fill(); line(b.avg_db, '#34D399', 1.6);
  g.fillStyle = '#FF6F59'; for (const q of b.lines) if (q.internal) g.fillRect(x((q.freq_mhz - b.f0_mhz) / b.step_mhz) - 1, B - 5, 2, 5);
  $('#spec-cap').textContent = `${b.name} · ${ago(b.ts_utc)} ago · gain ${b.gain}`; $('#spec-note').textContent = !b.lines.some(q => q.internal) ? '' : b.ctl_db ? '· red marks: lines made inside the receiver, there without the antenna too' : '· red marks: multiples of 8 MHz, taken for clock harmonics of the board';
  const [p, W, H] = sheet('#fall'), okRows = rowsBand === band ? rows.filter(r => Array.isArray(r[1]) && r[1].length === n) : [], all = okRows.flatMap(r => r[1]).sort((a, c) => a - c); if (!all.length) return; const z0 = all[Math.floor(all.length * .1)], z1 = Math.max(z0 + 8, all[Math.floor(all.length * .995)]), im = new ImageData(n, okRows.length);
  okRows.slice().reverse().forEach((r, i) => r[1].forEach((v, k) => { im.data.set([...ramp((v - z0) / (z1 - z0)), 255], (i * n + k) * 4); })); const c = document.createElement('canvas'); c.width = n; c.height = okRows.length; c.getContext('2d').putImageData(im, 0, 0); p.imageSmoothingEnabled = false; p.drawImage(c, L, 0, W - L - 4, Math.min(H, okRows.length * 9)); p.fillStyle = '#868683'; p.font = g.font; p.fillText('newest', 0, 10);
}
async function loadHistory(k) { try { const r = await get(`api/history?band=${encodeURIComponent(k)}`); if (band === k) { rows = r; rowsBand = k; } } catch {} }
async function pick(k) { band = k; rows = []; rowsBand = k; for (const b of $('#spec-band').children) b.setAttribute('aria-pressed', b.dataset.v === k); spectrum(); await loadHistory(k); spectrum(); }

/* ---- lists ---- */
function lists() {
  const D = S.sat_detection.slice().reverse(), dwell = S.sat_dwell.at(-1); $('#sat-mhz').textContent = S.sat_mhz; $('#p-sx').hidden = !S.choices.includes('2320-2345');
  $('#det-cap').textContent = dwell ? `${D.length} detections · last look ${ago(dwell.ts_utc)} ago, ${dwell.mode}${dwell.locked_hits ? `, ${dwell.locked_hits[0]} of ${dwell.locked_hits[1]} snapshots on SIB1` : ''}` : '';
  table('#t-det', [['Cell', r => `PCI ${r.pci}`], ['MIB', r => `${num(r.mib_sigma)}\u03C3`, 1], ['Doppler Hz', r => num(r.doppler_hz, 0), 1], ['Frame', r => r.frame_number, 1], ['Craft', r => !r.sib1 ? 'SIB1 not decoded' : r.match?.tier === 'doppler_consistent' ? [r.match.name, 'em'] : r.match?.name ? [`${r.match.name}?`, 'am'] : `none, cell number ${r.sib1.enb_id}`], ['Network', r => nets(r.sib1?.plmns)], ['Age', r => ago(r.ts_utc), 1]], D.slice(0, 60), r => detail(`Cell ${r.pci}`, r), 'Nothing decoded yet. A pass takes 3 to 4 minutes; the antenna needs a view of the sky.');
  const M = new Map(), sib = new Map(S.cell_sib1.map(c => [`${c.fc_mhz} ${c.pci}`, c])); for (const c of S.cell) M.set(`${c.tech} ${c.fc_mhz} ${c.pci}`, c); const C = [...M.values()].reverse(); $('#cell-cap').textContent = `${C.length} different`;
  table('#t-cell', [['MHz', c => num(c.fc_mhz, 2)], ['Type', c => c.tech], ['Cell', c => has(c.pci) ? `PCI ${c.pci}` : 'no ID'], ['SNR dB', c => num(c.snr_db), 1], ['Width', c => c.bw_mhz ? `${c.bw_mhz} MHz` : null], ['Network', c => { const q = sib.get(`${c.fc_mhz} ${c.pci}`); return q ? [nets(q.plmns), 'em'] : c.tier === 'MIB' ? 'MIB only' : 'sync only'; }], ['Age', c => ago(c.ts_utc), 1]], C.slice(0, 60), c => detail(`${c.tech} ${num(c.fc_mhz, 2)} MHz`, { ...c, sib1: sib.get(`${c.fc_mhz} ${c.pci}`) || null }), 'No cell found yet');
  const maker = new Map(); for (const r of S.ble) for (const [k, n] of r.companies) maker.set(k, (maker.get(k) || 0) + n); const P = S.ble.reduce((a, r) => a + r.crc_ok, 0);
  table('#t-ble', [['Maker number', r => r[0]], ['Packets', r => r[1], 1]], [...maker].sort((a, b) => b[1] - a[1]).slice(0, 30), null, P ? 'Packets without a maker number' : 'No packets yet');
  const x = S.bands['2320-2345'], box = $('#sx'); box.replaceChildren(...(x ? [...x.carriers.map(c => [c, false]), ...x.repeater_bands.map(c => [c, true])].map(([c, off]) => { const m = el('div', null, `meter${off ? ' off' : ''}`), t = el('div'), i = el('i'); i.style.width = `${Math.min(100, Math.max(0, c.excess_db / 10 * 100))}%`; t.append(i); const s = el('span', c.service); s.title = c.service; m.append(s, t, el('b', `${num(c.excess_db)} dB`)); return m; }).concat(x.control ? [] : [el('p', 'Without a control: the receiver itself could make such a hump, too.', 'cap')]) : [el('p', 'No sweep of this band yet', 'cap')]));
  $('#p-add').hidden = !S.addons.length; if (S.addons.length) table('#t-add', [['Source', r => r.source], ['MHz', r => has(r.freq_mhz) ? num(r.freq_mhz, 3) : null, 1], ['What', r => r.title], ['Detail', r => r.detail], ['Age', r => ago(r.ts_utc), 1]], S.addon.slice().reverse().slice(0, 60), r => detail(r.title, r), `Waiting for ${S.addons.join(', ')}`);
}
function receiver() {
  const H = S.health || {}, A = H.tx_audit, bad = H.state === 'stopped'; const m = $('#mode'); m.textContent = S.mode === 'demo' ? 'DEMO, SYNTHETIC SIGNALS' : 'LIVE'; m.className = `tag${S.mode === 'demo' ? ' demo' : ''}`; const rx = $('#rx'); rx.textContent = bad ? 'STOPPED BY TRANSMIT AUDIT' : 'RECEIVE ONLY'; rx.className = `tag ${bad ? 'bad' : 'rx'}`;
  const named = new Set(S.sat_detection.filter(r => r.match?.tier === 'doppler_consistent').map(r => r.match.name)).size, fit = S.sat_detection.filter(r => r.match?.agree).at(-1)?.match.agree; $('#figs').replaceChildren(...[['satellites named', named], ['cells', new Set(S.cell.map(c => `${c.fc_mhz}/${c.pci}`)).size], ['now', H.what || H.state || 'starting']].map(([k, v]) => { const s = el('span', `${k} `); s.append(el('b', v)); return s; }));
  const F = [['State', H.state || 'starting'], ['Listening to', H.what || '\u2013'], ...(S.region !== 'US' ? [['Band plan', { EU: 'EU, ITU Region 1', APAC: 'APAC, ITU Region 3', AU: 'AU, Australia' }[S.region]]] : []), ['Board', [H.chip, H.port].filter(Boolean).join(' on ') || '\u2013'], ...(H.antenna_switch === false ? [['Antenna', 'fixed, no switch, so no control']] : []), ['Chip temperature', has(H.die_temp_c) ? `${num(H.die_temp_c)} \u00B0C` : '\u2013'], ['Crystal error', has(H.clock_ppm) ? `${num(H.clock_ppm)} ppm, ${H.clock}` : 'not measured'], ...(fit ? [['Names that fit the sky', `${fit[0]} of ${fit[1]}`]] : []), ['Transmit audit', A ? `${A.after_boot_blocked} attempts since boot` : '\u2013'], ['Calibration at boot', A ? `${A.boot_cal_tones} tones by the vendor library` : '\u2013'], ['Reports to a network', S.sharing.on ? `${S.sharing.status}, place: ${S.sharing.precision}` : 'off']];
  const member = S.member_sharing;
  if (member) {
    F.push(['Public on ListenToSpace', member.state]);
    if (Number.isInteger(member.last_accepted_utc_slot)) F.push(['Last public report (window ending UTC)', new Date((member.last_accepted_utc_slot + 1) * 600000).toISOString().slice(0, 16).replace('T', ' ')]);
  }
  $('#facts').replaceChildren(...F.flatMap(([k, v]) => [el('dt', k), el('dd', v)])); const f = $('#focus'); if ([...f.options].map(o => o.value).join() !== S.choices.join()) f.replaceChildren(...S.choices.map(c => { const o = el('option', c === 'auto' ? 'all bands in turn' : `${c} MHz`); o.value = c; return o; })); if (document.activeElement !== f) f.value = S.focus; $('#pause').setAttribute('aria-pressed', S.paused); $('#pause').textContent = S.paused ? 'Resume' : 'Pause';
  const coolLim = has(H.max_die_c) ? String(+H.max_die_c).replace('-', '\u2212') : (H.chip === 'esp32s3' ? 68 : 65), coolMsg = `Paused to cool down: the chip is at ${has(H.die_temp_c) ? `${num(H.die_temp_c)} \u00B0C` : 'its limit'} and will listen again below ${coolLim} \u00B0C. Give the board some air or shade, or set MAX_DIE_C in .env.`;
  const n = $('#notice'), text = bad ? H.what : H.state === 'no board' ? `No receiver: ${H.what}` : H.state === 'cooling' ? coolMsg : S.mode === 'live' && !S.site.set ? 'LAT and LON are not set in .env, so the sky is drawn for 0\u00B0, 0\u00B0.' : ''; n.hidden = !text; n.textContent = text;
}
function network() {
  $('#net-cap').textContent = { off: 'no collector named. Contributing to ListenToSpace is separate, see the receiver panel', demo: 'invented stations' }[S.network] || S.network; $('#net-show').hidden = !N.length;
  table('#t-net', [['Station', q => q.name], ['Grid cell', q => `${num(q.lat, 2)}\u00B0, ${num(q.lon, 2)}\u00B0`], ['Cells', q => q.cells, 1], ['SIB1', q => q.sib1, 1], ['Best', q => `${num(q.best_sigma, 0)}\u03C3`, 1], ['Seen', q => ago(q.last_seen), 1]], N, q => detail(q.name, q), 'No stations');
}

async function state() {
  try { S = await get('api/state'); skew = S.now * 1000 - Date.now(); } catch { $('#mode').textContent = 'SERVER NOT REACHABLE'; $('#mode').className = 'tag bad'; return; }
  if (S.ui_rev && uiRev && S.ui_rev !== uiRev) { location.reload(); return; }
  if (S.ui_rev) uiRev = S.ui_rev;
  const B = $('#spec-band'), C = S.choices.filter(c => c.includes('-')); if ([...B.children].map(b => b.dataset.v).join() !== C.join()) { B.replaceChildren(); if (!C.includes(band)) { band = C[0]; rows = []; rowsBand = band; } for (const c of C) { const b = el('button', c); b.dataset.v = c; b.setAttribute('aria-pressed', c === band); b.onclick = () => pick(c); B.append(b); } }
  const t = S.bands[band]?.ts_utc; if (t && (rowsBand !== band || t !== rows.at(-1)?.[0])) await loadHistory(band); receiver(); lists(); spectrum(); network();
}
/* ---- photo frame and kiosk: what all of them show is set here ---- */
let F = null, seen = 0; const PLACES = [['kiosk', 'Full-screen page, for a tablet, a phone or a second monitor'], ['api/frame.png', 'Picture, for photo frames, e-ink and Home Assistant'], ['api/frame.bmp', 'The same as BMP, for small ESP32 displays']];
function frame() {
  for (const b of $('#fr-form').querySelectorAll('button')) { const k = b.dataset.k || b.parentNode.dataset.k; b.setAttribute('aria-pressed', b.dataset.k ? F[k] : String(F[k]) === b.dataset.v); }
  const p = $('#fr-pace'), t = $('#fr-title'); if (document.activeElement !== p) p.value = F.refresh_s; $('#fr-pace-o').textContent = `${p.value} s`; if (document.activeElement !== t) t.value = F.title; const [w, h] = F.preset.split('x'), i = $('#fr-img'); i.width = w; i.height = h; i.src = `api/frame.png?at=${Date.now()}`; seen = Date.now();
}
async function set(q) {
  const r = await fetch('api/kiosk/config', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(q) }).catch(() => null), a = r && await r.json().catch(() => ({}));
  if (r?.ok) { F = a; frame(); } $('#fr-note').textContent = r?.ok ? 'Saved. Kiosk screens follow within seconds, pictures at their next visit.' : `Not saved: ${a?.error || 'the server does not answer'}`;
}
/* the clipboard interface exists only on https and on localhost; in a home network the old way does it */
async function copy(text) { try { await navigator.clipboard.writeText(text); return true; } catch { const t = el('textarea', text); t.readOnly = true; t.style.cssText = 'position:fixed;top:0;opacity:0'; document.body.append(t); t.select(); t.setSelectionRange(0, text.length); let ok = false; try { ok = document.execCommand('copy'); } catch { /* not allowed: say so */ } t.remove(); return ok; } }
$('#frame').ontoggle = async () => { if ($('#frame').open) try { F = await get('api/kiosk/config'); frame(); } catch { $('#fr-note').textContent = 'The server does not answer'; } };
$('#fr-form').onsubmit = e => e.preventDefault(); $('#fr-form').onclick = e => { const b = e.target.closest('button'); if (!b || !F) return; const k = b.dataset.k || b.parentNode.dataset.k; set({ [k]: b.dataset.k ? !F[k] : k === 'rotate' ? +b.dataset.v : b.dataset.v }); };
$('#fr-pace').oninput = e => { $('#fr-pace-o').textContent = `${e.target.value} s`; }; $('#fr-pace').onchange = e => set({ refresh_s: +e.target.value }); $('#fr-title').onchange = e => e.target.checkValidity() ? set({ title: e.target.value.trim() }) : ($('#fr-note').textContent = `Title: ${e.target.title}`);
$('#fr-urls').append(...PLACES.map(([p, what]) => { const li = el('li'), u = new URL(p, location.href).href, b = el('button', 'Copy'); b.type = 'button'; b.setAttribute('aria-label', `Copy ${u}`); b.onclick = async () => { b.textContent = await copy(u) ? 'Copied' : 'Select it by hand'; setTimeout(() => { b.textContent = 'Copy'; }, 2000); }; li.append(el('code', u), el('span', what, 'cap'), b); return li; }));
if (/^(localhost|127\.|\[::1\])/.test(location.hostname)) $('#fr-urls').append(el('li', 'These addresses work only on this computer. To let a frame in your network reach them, start the server with --host 0.0.0.0 and open this page under the address of this computer.', 'cap'));

const every = (f, ms) => setInterval(() => document.hidden || f().catch(() => {}), ms), skyload = async () => { K = await get('api/sky'); sky(); }, stations = async () => { N = await get('api/stations'); dome?.setStations(N); if (S) network(); };
$('#sky-mode').onclick = e => { const v = e.target.dataset?.v; if (!v) return; for (const b of e.currentTarget.children) b.setAttribute('aria-pressed', b === e.target); dome?.setMode(v); }; $('#sky-zoom').onclick = e => e.target.dataset?.v && dome?.zoomPreset(e.target.dataset.v);
$('#net-show').onclick = () => { $('#sky-mode [data-v=globe]').click(); dome?.zoomPreset('meo'); $('#p-sky').scrollIntoView({ behavior: 'smooth' }); }; $('#focus').onchange = e => order('api/rx/focus', { band: e.target.value }); $('#pause').onclick = () => { if (S) order('api/rx/pause', { paused: !S.paused }); }; addEventListener('resize', () => S && spectrum()); setInterval(() => { $('#clock').textContent = new Date(now()).toISOString().slice(11, 19) + ' UTC'; }, 1000);
(async () => { await state(); await stations().catch(() => {}); await skyload().catch(() => {}); every(state, 3000); every(skyload, 15000); every(stations, 60000); every(async () => { if ($('#frame').open && F && Date.now() - seen > F.refresh_s * 1000) { F = await get('api/kiosk/config'); frame(); } }, 5000); setTimeout(() => skyload().catch(() => {}), 4000); })();
})();
