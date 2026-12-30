/* kiosk.js: the observatory on a wall. Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
   Looks and pace come from /api/kiosk/config and are changed on the main page; this page asks for them every few seconds, so a change shows at once on every screen.
   Nothing here writes to the server. The place of the antenna is not shown. All text is set as text, never as HTML. */
(() => {
'use strict';
const $ = s => document.querySelector(s), B = document.body, stage = $('#stage'), RAD = Math.PI / 180, SIDES = ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'];
let C = null, S = null, K = null, skew = 0, last = 0, fails = 0, shift = [0, 0], U = 1, was = '';
const now = () => Date.now() + skew, el = (tag, text, cls) => { const e = document.createElement(tag); if (text !== undefined) e.textContent = text; if (cls) e.className = cls; return e; };
const age = t => { const s = Math.max(0, (now() - Date.parse(t)) / 1000); return s < 90 ? `${s.toFixed(0)} s` : s < 5400 ? `${(s / 60).toFixed(0)} min` : `${(s / 3600).toFixed(0)} h`; };
async function get(p) { const r = await fetch(p, { cache: 'no-store', signal: AbortSignal.timeout?.(10000) }); if (!r.ok) throw new Error(r.status); return r.json(); }

/* ---- the stage: turned, inside the safe area, and moved by up to 2 px every 3 minutes so that no OLED pixel shows a line for ever ---- */
function place() {
  const turn = C?.rotate || 0, flip = turn % 180 !== 0, w = flip ? innerHeight : innerWidth, h = flip ? innerWidth : innerHeight, wide = w >= h * 1.15; U = wide ? Math.min(w / 800, h / 480) : Math.min(w / 480, h / 800);
  B.style.setProperty('--u', `${U}px`); B.className = `${wide ? 'wide' : 'tall'} ${C?.view || 'split'}${C?.palette === 'eink' ? ' eink' : ''}${B.classList.contains('awake') ? ' awake' : ''}`;
  Object.assign(stage.style, { width: `${w}px`, height: `${h}px`, transform: `translate(-50%, -50%) translate(${shift[0]}px, ${shift[1]}px) rotate(${turn}deg)` });
}
const PATH = [[0, 0], [1, 1], [2, 0], [1, -1], [0, -2], [-1, -1], [-2, 0], [-1, 1], [0, 2]]; let step = 0;
setInterval(() => { shift = PATH[++step % PATH.length]; place(); }, 180000);

function sheet(c) { const d = Math.min(devicePixelRatio || 1, 3), w = c.clientWidth, h = c.clientHeight, W = Math.round(w * d), H = Math.round(h * d); if (c.width !== W || c.height !== H) { c.width = W; c.height = H; } const g = c.getContext('2d'); g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, w, h); return [g, w, h]; }
const ink = n => getComputedStyle(B).getPropertyValue(n).trim();

/* ---- the sky ---- */
function dome() {
  const c = $('#dome canvas'); if (!c.clientWidth) return; const [g, w, h] = sheet(c), e = C.palette === 'eink', z = 14 * U, m = z * 1.45, R = Math.min(w, h) / 2 - m, X = w / 2, Y = h / 2, em = ink('--em'), am = ink('--am'), dim = ink('--dim'), fg = ink('--fg'), grid = e ? '#AAA' : '#183E4A';
  const at = (az, up, f = 1) => [X + f * R * (90 - up) / 90 * Math.sin(az * RAD), Y - f * R * (90 - up) / 90 * Math.cos(az * RAD)], ring = (r, col, lw) => { g.beginPath(); g.arc(X, Y, r, 0, 7); g.strokeStyle = col; g.lineWidth = lw; g.stroke(); }, line = (P, col, lw, a = 1) => { g.globalAlpha = a; g.strokeStyle = col; g.lineWidth = lw; g.beginPath(); P.forEach((p, i) => i ? g.lineTo(...p) : g.moveTo(...p)); g.stroke(); g.globalAlpha = 1; };
  g.lineJoin = g.lineCap = 'round'; const font = (s, b) => { g.font = `${b ? 700 : 500} ${s}px Inter, -apple-system, "Segoe UI", Roboto, system-ui, sans-serif`; };
  if (!e) { const f = g.createRadialGradient(X, Y, 0, X, Y, R); f.addColorStop(0, '#04171D'); f.addColorStop(1, '#010609'); g.fillStyle = f; g.beginPath(); g.arc(X, Y, R, 0, 7); g.fill(); }
  for (let a = 0; a < 360; a += 10) if (a % 90) line([at(a, 0), at(a, 0, a % 30 ? .978 : .955)], grid, U * 1.1);
  ring(R / 3, grid, U); ring(R * 2 / 3, grid, U); line([at(0, 0), at(180, 0)], grid, U); line([at(90, 0), at(270, 0)], grid, U); ring(R, e ? '#000' : '#287884', 1.8 * U);
  font(z, 1); g.textAlign = 'center'; g.textBaseline = 'middle'; ['N', 'E', 'S', 'W'].forEach((t, i) => { g.fillStyle = i ? dim : fg; g.fillText(t, ...at(i * 90, 0, 1 + m * .56 / R)); });
  if (!K?.up.length) { font(13 * U); g.fillStyle = dim; g.fillText('waiting for orbital elements', X, Y + R * .3); return; }
  const tier = q => q.heard?.tier, rank = q => ({ decoded: 2, carrier: 1 }[tier(q)] || 0), up = K.up.slice().sort((a, b) => rank(a) - rank(b) || a.el - b.el), r = Math.max(3, 5.2 * U), t0 = (now() / 1000 - K.epoch);
  /* where it is at this moment, between two samples of its track */
  const live = q => { const T = q.trk, i = T.findIndex(p => p[0] > t0); if (i < 1) return [q.az, q.el]; const [a, b] = [T[i - 1], T[i]], f = (t0 - a[0]) / (b[0] - a[0]), d = ((b[1] - a[1] + 540) % 360) - 180; return [a[1] + d * f, Math.max(0, a[2] + (b[2] - a[2]) * f)]; }, pos = new Map(up.map(q => [q, at(...live(q))]));
  for (const q of [...up.filter(q => tier(q) === 'decoded'), ...up.filter(q => q.g === 'd2c' && !q.heard).slice(-10)]) for (const past of [1, 0]) { const P = q.trk.filter(p => past ? p[0] < t0 : p[0] > t0).map(p => at(p[1], Math.max(0, p[2]))); past ? P.push(pos.get(q)) : P.unshift(pos.get(q)); if (q.heard) line(P, em, (past ? 2.2 : 1.6) * U, past || e ? 1 : .55); else line(P, dim, U, past ? .75 : .28); }
  for (const q of up) { const [x, y] = pos.get(q), k = tier(q), dot = (s, a, col) => { g.globalAlpha = a; g.fillStyle = col; g.beginPath(); g.arc(x, y, s, 0, 7); g.fill(); g.globalAlpha = 1; }, circ = (s, col, lw) => { g.beginPath(); g.arc(x, y, s, 0, 7); g.strokeStyle = col; g.lineWidth = lw; g.stroke(); };
    if (k === 'decoded') { if (!e) { dot(r * 2.6, .1, em); dot(r * 1.9, .18, em); } circ(r * 1.6, em, r * .28); dot(r, 1, em); } else if (k) dot(r, 1, am); else { dot(r * .5, 1, e ? '#FFF' : '#000'); circ(r * .55, dim, U); } }
  /* names: heard ones may cover predicted ones, the others cover nothing */
  const s = 13 * U, H = s * .74, busy = [], small = [], hit = (b, L) => b[0] < 1 || b[2] > w - 1 || b[1] < 0 || b[3] > h || L.some(o => b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3]); g.textAlign = 'left'; g.textBaseline = 'alphabetic';
  for (const q of up) { const [x, y] = pos.get(q), a = r * (tier(q) === 'decoded' ? 1.9 : 1.1); (q.heard ? busy : small).push([x - a, y - a, x + a, y + a]); } for (const a of [0, 90, 180, 270]) { const [x, y] = at(a, 0, 1 + m * .56 / R); busy.push([x - m / 2, y - m / 2, x + m / 2, y + m / 2]); }
  for (const q of up.slice().reverse().slice(0, 6 + up.filter(q => q.heard).length)) { const end = q.name.split('-').pop().slice(0, 10), short = end.length > 2 ? end : q.name, [x, y] = pos.get(q), d = r * 1.9 + 3, o = d; font(s, tier(q) === 'decoded');
    name: for (const t of q.heard ? [q.name, short] : [R > 190 * U ? q.name : short]) { const W = g.measureText(t).width; for (const [bx, by] of [[x + d, y + H / 2], [x - d - W, y + H / 2], [x - W / 2, y - d], [x - W / 2, y + d + H], [x + o, y - o], [x + o, y + o + H], [x - o - W, y - o], [x - o - W, y + o + H]]) { const b = [bx - 2, by - H - 2, bx + W + 2, by + 3]; if (hit(b, q.heard ? busy : [...busy, ...small])) continue; busy.push(b); g.fillStyle = e ? '#FFF' : '#020B0FCC'; g.fillRect(b[0], b[1], b[2] - b[0], b[3] - b[1]); g.fillStyle = { decoded: em, carrier: am }[tier(q)] || dim; g.fillText(t, bx, by); break name; } } }
}

/* ---- lists, as many rows as fit ---- */
function rows(sel, L, empty) {
  const box = $(`${sel} .rows`), hr = parseFloat(getComputedStyle(B).getPropertyValue('--u')) * (C.view === 'decodes' ? 58 : 48), n = Math.max(1, Math.floor(box.clientHeight / hr));
  box.replaceChildren(...(L.length ? L.slice(0, n).map(([k, a, b, c, d]) => { const r = el('div', undefined, 'row'), l = el('div'), v = el('div'); l.append(el('b', a), el('small', b)); v.append(el('b', c), el('small', d)); r.append(el('i', undefined, `dot ${k || ''}`), l, v); return r; }) : [el('p', empty, 'none')]));
}
function decodes() {
  const M = new Map(), sib = new Set(S.cell_sib1.map(c => `${c.fc_mhz} ${c.pci}`)), add = (k, order, t, r) => M.set(k, [now() - Date.parse(t) > 6e5, order, -Date.parse(t), r(age(t) + ' ago')]);
  for (const r of S.sat_detection) { const n = r.match?.tier === 'doppler_consistent' && r.match.name; add(n ? `s${n}` : `m${r.pci}`, n ? 0 : 4, r.ts_utc, a => ['decoded', n || `LTE cell ${r.pci}`, `${r.sib1 ? 'SIB1' : 'MIB'} decoded \u00B7 ${r.fc_mhz ?? 1992.5} MHz`, `${r.mib_sigma.toFixed(0)}\u03C3`, a]); }
  for (const r of S.cell) { const s = sib.has(`${r.fc_mhz} ${r.pci}`), m = r.tier === 'MIB'; add(`c${r.tech} ${r.fc_mhz} ${r.pci}`, 2, r.ts_utc, a => [s || m ? 'decoded' : 'carrier', `${r.tech} tower`, `${s ? 'SIB1 decoded' : m ? 'MIB decoded' : 'sync only'} \u00B7 ${r.fc_mhz.toFixed(1)} MHz`, r.snr_db == null ? '' : `${r.snr_db.toFixed(0)} dB`, a]); }
  const P = S.ble.filter(r => r.crc_ok); if (P.length) add('b', 3, P.at(-1).ts_utc, a => ['decoded', 'Bluetooth LE', `advertising \u00B7 channel ${P.at(-1).channel}`, `${P.reduce((n, r) => n + r.crc_ok, 0)} pkt`, a]);
  for (const signal of [true, false]) { const r = S.addon.filter(r => r.value && !!r.tier === signal).at(-1); if (r) add(`x${signal}`, 1, r.ts_utc, a => [r.tier, r.title, `${{ decoded: 'decoded', carrier: 'received' }[r.tier] || 'measured'} \u00B7 ${r.source}`, r.value, a]); }
  $('#f0').textContent = [...M.keys()].filter(k => k[0] === 's').length; $('#f2').textContent = [...M.keys()].filter(k => k[0] === 'c').length; return [...M.values()].sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]).map(v => v[3]);
}
function bands() {
  const c = $('#bands canvas'); if (!c.clientWidth) return; const [g, w, h] = sheet(c), L = Object.entries(S.bands).sort(([a], [b]) => a < b ? -1 : 1), gap = 9 * U, W = (w - gap * (L.length - 1)) / L.length, l = 11.5 * U, G = h - l * 1.7, e = C.palette === 'eink', em = ink('--em'), dim = ink('--dim'); g.font = `500 ${l}px Inter, -apple-system, "Segoe UI", Roboto, sans-serif`; g.fillStyle = dim; if (!L.length) return g.fillText('no sweep yet', 0, l * 2);
  L.forEach(([k, b], i) => { const ctl = b.ctl_db || b.avg_db, x = i * (W + gap), lo = Math.min(...ctl, ...b.avg_db) - 1, hi = Math.max(...b.avg_db, lo + 13), n = Math.max(8, Math.min(Math.floor(W / 2), b.avg_db.length)), top = (V, j) => Math.max(...V.slice(Math.floor(V.length * j / n), Math.max(Math.floor(V.length * j / n) + 1, Math.floor(V.length * (j + 1) / n))));
    for (let j = 0; j < n; j++) { const a = top(b.avg_db, j), z = top(ctl, j), H = v => Math.max(1, (v - lo) / (hi - lo) * G), up = a - z > 1.5; g.fillStyle = up ? em : ink('--line'); g.fillRect(x + W * j / n, G - H(a), W / n + (W / n > 5 ? -1 : .3), H(a)); if (up && !e) { g.fillStyle = '#165C46'; g.fillRect(x + W * j / n, G - H(Math.min(a, z)), W / n + (W / n > 5 ? -1 : .3), H(Math.min(a, z))); } }
    g.fillStyle = dim; g.fillRect(x, G, W, Math.max(1, U)); const t = k.replace('-', '\u2013'); g.fillText(g.measureText(t).width <= W + gap - 3 ? t : k.split('-')[0], x, G + l * 1.35); });
}

const clock = () => { $('time').textContent = new Date(now()).toISOString().slice(11, 19) + ' UTC'; };
function draw() {
  if (!C) return; place(); clock(); const radar = C.view === 'radar'; if (!S || !K) { $('h1').textContent = C.title || 'ESP32 Space Observatory'; return; }
  $('#over').hidden = !(C.view === 'sky' || radar || (C.view === 'split' && !C.show_decodes)); $('#dec').hidden = C.view === 'decodes' ? false : radar || !C.show_decodes; $('#bands').hidden = !C.show_bands || radar || (C.view === 'sky' && B.classList.contains('tall'));
  const H = S.health || {}, bad = H.state === 'stopped', demo = S.mode === 'demo', off = fails > 2; $('#rx').textContent = off ? 'SERVER NOT REACHABLE' : bad ? 'STOPPED' : 'RX ONLY'; $('#rx').className = `tag${bad || off ? ' bad' : ''}`; $('#demo').hidden = $('#syn').hidden = !demo; $('#held').hidden = !S.paused || bad;
  const fixed = { 'no board': 'no receiver connected', stopped: 'stopped by the transmit audit', paused: 'paused', cooling: 'pausing to cool down' }[H.state]; $('#now').textContent = fixed || `Now: ${H.what || H.state || 'starting'}`;
  for (const t of C.title ? [C.title] : ['ESP32 Space Observatory', 'Space Observatory', 'Observatory']) { $('h1').textContent = t; if ($('h1').scrollWidth <= $('h1').clientWidth) break; }
  const D = decodes(); $('#f1').textContent = K.up.length; if (!$('#dec').hidden) rows('#dec', D, 'Nothing decoded yet');
  if (!$('#over').hidden) rows('#over', K.up.map(q => [q.heard?.tier, q.name, { decoded: 'heard and decoded', carrier: 'its band is heard' }[q.heard?.tier] || 'predicted from its orbit', `${q.el.toFixed(0)}\u00B0 ${SIDES[Math.round(q.az / 45) % 8]}`, `${q.km.toLocaleString('en-US')} km`]), 'Waiting for orbital elements');
  if (!$('#bands').hidden) bands(); dome();
}
async function load() { last = Date.now(); try { [S, K] = await Promise.all([get('api/state'), get('api/sky')]); skew = S.now * 1000 - Date.now(); fails = 0; } catch { fails++; } draw(); }
async function tick() {
  try { const c = await get('api/kiosk/config'), t = JSON.stringify(c); if (t !== was) { was = t; C = c; draw(); } if (fails) last = 0; } catch { if (++fails === 3) draw(); }
  if (C && Date.now() - last >= C.refresh_s * 1000 - 500) await load(); setTimeout(tick, 5000);
}
setInterval(clock, 1000); setInterval(() => S && K && !document.hidden && C.palette !== 'eink' && dome(), 5000);
addEventListener('resize', draw); new ResizeObserver(() => C && K && dome()).observe($('#dome'));

/* ---- tap: full screen. Awake: the wake lock exists only on https and on localhost, so say what to do elsewhere ---- */
let lock = null; const canLock = 'wakeLock' in navigator; async function awake() { if (canLock && !document.hidden && (!lock || lock.released)) try { lock = await navigator.wakeLock.request('screen'); } catch { lock = null; } }
document.addEventListener('visibilitychange', () => { if (!document.hidden) { awake(); if (C) load(); } }); awake();
let quiet = 0; function say(t, ms) { const h = $('#hint'); h.textContent = t; h.hidden = false; B.classList.add('awake'); clearTimeout(quiet); quiet = setTimeout(() => { h.hidden = true; B.classList.remove('awake'); }, ms); }
document.addEventListener('pointermove', e => { if (e.pointerType === 'mouse') { B.classList.add('awake'); clearTimeout(quiet); quiet = setTimeout(() => { B.classList.remove('awake'); $('#hint').hidden = true; }, 3000); } });
document.addEventListener('click', async () => {
  await awake(); const full = document.fullscreenElement || document.webkitFullscreenElement, app = matchMedia('(display-mode: standalone)').matches || navigator.standalone, go = document.documentElement.requestFullscreen || document.documentElement.webkitRequestFullscreen;
  if (full) (document.exitFullscreen || document.webkitExitFullscreen).call(document); else if (go && !app) try { await go.call(document.documentElement, { navigationUI: 'hide' }); } catch { /* refused: the page stays as it is */ }
  say(`${!go && !app ? 'For full screen: Share, then Add to Home Screen. ' : ''}${lock && !lock.released ? 'This screen stays awake.' : 'This browser cannot keep the screen awake here. Set the display of this device to never sleep.'} Layout, colours and pace are set on the main page, under Photo frame.`, 6000);
});
tick();
})();
