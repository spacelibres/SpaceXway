/* station.js: everything over the picture. Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
   Your exact place stays in memory in this tab. Only a chosen coarse grid or previous opt-in mode can persist in this tab across reloads, until the place is cleared. */
(() => {
'use strict';
const L = window.LTS, SEED = window.SEED, $ = id => document.getElementById(id), { PI, sin, cos, abs, min, max, round, floor, ceil, exp, log, sqrt, hypot } = Math, D = PI / 180, root = document.documentElement, body = document.body;
for (const [family, data, weight] of [['D-DIN', SEED.fonts.din, '400'], ['D-DIN', SEED.fonts.dinBold, '700'], ['Geist Mono', SEED.fonts.mono, '400 600']]) { const s = atob(data), a = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) a[i] = s.charCodeAt(i); const f = new FontFace(family, a.buffer, { weight }); document.fonts.add(f); f.load().catch(() => {}); }
if (!L) return;
const REPO = 'https://github.com/Keven-Crick/esp32-space-observatory', file = location.protocol === 'file:', companion = location.origin === 'http://127.0.0.1:8081', clamp = (x, a, b) => min(b, max(a, x)), lerp = (a, b, f) => a + (b - a) * f, set = (el, v) => { if (el.textContent !== v) el.textContent = v; }, el = (tag, text, cls) => { const e = document.createElement(tag); if (text !== undefined) e.textContent = text; if (cls) e.className = cls; return e; }, shape = (tag, a) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in a) e.setAttribute(k, a[k]); return e; }, svg = id => { const s = shape('svg', { 'aria-hidden': 'true' }); s.append(shape('use', { href: '#' + id })); return s; };

/* ---------- settings: kept in this browser ---------- */
const DEFAULTS = { paint: 'space', size: 1, labels: 'smart', trail: 1, reach: 1, clouds: 1, lamps: 1, air: 1, spin: true, units: 'km', zone: 'utc', mask: 10, region: 'US' }, KEY = 'listentospace', S = { ...DEFAULTS }, AREAS = ['US', 'EU', 'APAC', 'AU'];
try { const v = JSON.parse(localStorage.getItem(KEY) || '{}'); for (const k in DEFAULTS) if (typeof v[k] === typeof DEFAULTS[k]) S[k] = v[k]; if (!AREAS.includes(S.region)) S.region = DEFAULTS.region; } catch { /* private mode: the settings last until the page closes */ }
const ENGINE = new Set(['paint', 'size', 'trail', 'reach', 'clouds', 'lamps', 'air', 'spin', 'mask']), heard = [];
function choose(k, v, quiet) { S[k] = v; if (ENGINE.has(k)) L.set(k, v); if (k === 'paint') root.dataset.paint = v; if (!quiet) { try { const d = {}; for (const q in S) if (S[q] !== DEFAULTS[q]) d[q] = S[q]; localStorage.setItem(KEY, JSON.stringify(d)); } catch { /* as above */ } heard.forEach(f => f(k)); } }

/* ---------- words and numbers ---------- */
const num = (v, d = 0) => (abs(v) < .5 * 10 ** -d ? 0 : v).toLocaleString('en-US', { maximumFractionDigits: d, minimumFractionDigits: d }).replace('-', '\u2212'), MI = .621371, dist = (v, d = 0) => S.units === 'mi' ? `${num(v * MI, d)} mi` : `${num(v, d)} km`, rate = v => S.units === 'mi' ? `${(v * MI).toFixed(2)} mi/s` : `${v.toFixed(2)} km/s`;
const side = a => ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'][round(a / PI * 4) % 8], geoText = (la, lo) => `${abs(la / D).toFixed(1)}\u00B0${la < 0 ? 'S' : 'N'} ${abs(lo / D).toFixed(1)}\u00B0${lo < 0 ? 'W' : 'E'}`, orbit = h => h < 2000 ? 'LEO' : h < 34000 ? 'MEO' : 'GEO';
const short = ms => { const m = round(max(0, ms) / 6e4); return m < 1 ? 'under 1m' : m < 60 ? `${m}m` : `${floor(m / 60)}h ${m % 60}m`; }, mmss = ms => { const s = max(0, round(ms / 1000)); return `${floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };

/* ---------- layers ---------- */
const LAYERS = [['ground', 'Network', 'ground', 'ground'], ['starlink', 'Starlink D2C', 'starlink', 'starlink'], ['geo', 'SiriusXM GEO', 'geo', 'geo'], ['wx', 'ISS & Weather', 'wx', 'stations'], ['cubesat', 'CubeSats', 'cubesat', 'cubesat']], pills = {};
for (const [k, name, icon] of LAYERS) { const b = el('button', undefined, 'pill'); b.append(svg('g-' + icon), el('span', name)); b.onclick = () => { const v = !L.layers[k]; L.setLayer(k, v); if (k === 'geo' && v && L.range < 9 && !L.layers.sky && !L.map && !L.follow) L.home('geo'); }; $('layers').append(pills[k] = b); }
{ const b = el('button', undefined, 'pill me'); b.id = 'b-sky'; b.append(svg('g-sky'), el('span', 'Choose a place')); b.setAttribute('aria-controls', 'sky'); b.onclick = () => { const v = !L.layers.sky || $('sky').hidden; L.setLayer('sky', v); panel('sky', v); if (v && L.site) L.home('sky'); }; $('layers').append(pills.sky = b); const f = el('button', undefined, 'pill seek'); f.id = 'b-find'; f.title = 'Find a satellite ( / )'; f.setAttribute('aria-label', 'Find a satellite'); f.append(svg('i-find')); f.onclick = () => find(); $('layers').append(f); }
const tint = () => { for (const [k, , , c] of LAYERS) pills[k].style.setProperty('--c', L.paints[c]); }, showLayers = () => { for (const k in pills) pills[k].setAttribute('aria-pressed', !!L.layers[k]); set(pills.sky.lastElementChild, L.site ? 'My Sky Cone' : 'Choose a place'); for (const b of $('proj').children) b.setAttribute('aria-pressed', (b.dataset.v === '2') === L.map); if (!L.layers.sky && !$('sky').hidden) panel('sky', false); };
$('proj').onclick = e => { const v = e.target.dataset?.v; if (v) L.setMap(v === '2'); }; L.on('paint', tint);

/* ---------- panels and dialogs ---------- */
function room() { const small = innerWidth < 700, low = innerHeight < 560, a = !$('sky').hidden, b = !$('card').hidden || !$('set').hidden, open = body.classList.contains('open') ? low ? 190 : small ? 268 : 248 : 54; body.classList.toggle('has-panel', a || b); body.classList.toggle('has-card', !$('card').hidden); body.classList.toggle('has-set', !$('set').hidden); body.classList.toggle('has-focus', !$('focus').hidden); if (body.classList.contains('cinema')) L.shift(0, 0, 0); else if (small) { const h = a || b ? min(innerHeight * .46, 408) : 0, bar = inBar(); L.shift(bar && -26, (open + h - 104 - bar + (bar && $('time').offsetHeight + 28)) / 2, open); } else { const bar = inBar(), side = bar && beside(); L.shift(((a ? 330 : 0) - (b ? 316 : side ? 386 : 0)) / 2 * (innerWidth < 1100 && !low ? .7 : 1), (open - 60 + (innerWidth >= 1240 ? bar : side ? -52 : bar && upright() ? $('time').offsetHeight - 8 - bar : -bar)) / 2, open); } }
/* the height that the station in focus takes from the picture, 0 without one. On a phone the picture also moves aside for the zoom buttons */
const inBar = () => { const h = $('focus').offsetHeight; return h && h + 14; }, beside = () => innerHeight < 560 && innerWidth >= 700 && innerWidth < 1240, upright = () => innerWidth < 700 || innerWidth < 1240 && innerHeight > innerWidth * .8;   /* where it stands: beside the globe on a phone held sideways, between the header and the clock on an upright phone or tablet */
const tight = () => innerWidth < 700 || innerHeight < 560;
function panel(id, v) { $(id).hidden = !v; if (v && id !== 'sky') $(id === 'set' ? 'card' : 'set').hidden = true; if (v && tight()) { for (const k of ['sky', 'card', 'set']) if (k !== id) $(k).hidden = true; if (open) dock(false); } room(); }
for (const b of document.querySelectorAll('[data-close]')) b.onclick = () => { const k = b.dataset.close; if (k === 'card') { closeReceipt(); L.select(null); } else if (k === 'sky') { L.setPick(false); if (!L.site) L.setLayer('sky', false); else asking(false); panel('sky', false); } else if (k === 'set') { panel('set', false); if (L.selected || rxOpen) panel('card', true); } else $(k).close(); };
for (const d of document.querySelectorAll('dialog')) d.addEventListener('scroll', () => d.classList.toggle('down', d.scrollTop > 6), { passive: true });
for (const d of document.querySelectorAll('dialog')) d.onclick = e => { if (e.target === d) { const r = d.getBoundingClientRect(); if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close(); } };
/* over: on top of the dialog that asked for it, which is there again afterwards */
const show = (id, over) => { const d = $(id); if (!over) for (const o of document.querySelectorAll('dialog[open]')) if (o !== d) o.close(); if (!d.open) { d.showModal(); d.scrollTop = 0; d.classList.remove('down'); } };
$('b-get').onclick = () => { show('get'); need('serial.js').catch(() => {}); }; $('b-about').onclick = () => show('about'); $('brand').onclick = e => { e.preventDefault(); show('about'); }; $('b-pair').onclick = $('get-pair').onclick = () => show('pair'); $('b-set').onclick = () => panel('set', $('set').hidden);
/* a command block: one element per command, which wraps between words but not after the dot of ". file". textContent stays exactly what a terminal needs */
const code = (box, lines) => box.replaceChildren(...lines.map((l, i) => { const e = el('span', undefined, 'ln'); e.append(...l.match(/\. \S+|\S+| +/g).map(w => w.trim() ? el('span', w, w.length > 55 ? 'long' : '') : w)); if (i < lines.length - 1) e.append('\n'); return e; }));
for (const p of document.querySelectorAll('#join pre')) code(p, [p.textContent]);
/* one press copies a command. Where the page may not use the clipboard, the text is left selected and the button names the keys */
for (const b of document.querySelectorAll('[data-copy]')) {
  const icon = svg('i-copy'), word = el('span', 'Copy'), said = el('span', '', 'sr'); let timer = 0; said.setAttribute('role', 'status'); b.replaceChildren(icon, word); b.after(said);
  const label = (id, text, spoken = '') => { icon.firstChild.setAttribute('href', '#' + id); set(word, text); set(said, spoken); b.classList.toggle('done', id === 'i-done'); };
  b.onclick = async () => {
    const from = $(b.dataset.copy), s = getSelection(); let ok = true;
    try { await navigator.clipboard.writeText(from.textContent); } catch { const exact = v => { v.clipboardData.setData('text/plain', from.textContent); v.preventDefault(); }; s.selectAllChildren(from); document.addEventListener('copy', exact); try { ok = document.execCommand('copy'); } catch { ok = false; } document.removeEventListener('copy', exact); if (ok) s.removeAllRanges(); }
    const keys = matchMedia('(pointer: coarse)').matches ? 'Selected' : /Mac/.test(navigator.platform) ? '\u2318C' : 'Ctrl+C'; ok ? label('i-done', 'Copied', 'Copied') : label('i-copy', keys, 'The command is selected, copy it now');
    clearTimeout(timer); timer = setTimeout(label, ok ? 1600 : 6000, 'i-copy', 'Copy');
  };
}
function cinema(v = !body.classList.contains('cinema')) { body.classList.toggle('cinema', v); room(); }
$('set-cinema').onclick = () => { panel('set', false); cinema(true); }; $('set-full').onclick = () => document.fullscreenElement ? document.exitFullscreen() : root.requestFullscreen?.().catch(() => {}); if (!root.requestFullscreen) $('set-full').hidden = true;
addEventListener('keydown', e => { if (e.metaKey || e.ctrlKey || e.altKey || /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName) || document.querySelector('dialog[open]')) return; const k = e.key.toLowerCase(); if (k === 'h') cinema(); else if (k === '/') { e.preventDefault(); find(); } else if (k === '?') show('about'); else if (e.key === 'Escape') { if (body.classList.contains('cinema')) cinema(false); else if (!$('set').hidden) panel('set', false); } });
$('space').addEventListener('pointerup', () => { if (body.classList.contains('cinema') && L.follow === null && tight()) cinema(false); });
/* addresses such as listentospace.com/#iss. What follows the # never reaches a server */
const PAGES = { stations: () => openIndividuals(null, 'cards'), compare: () => openIndividuals(null, 'compare'), privacy: () => show('privacy', true), join: () => show('join'), about: () => show('about'), get: () => $('b-get').click(), download: () => $('b-get').click(), settings: () => panel('set', true), sky: () => { L.setLayer('sky', true); panel('sky', true); if (L.site) L.home('sky'); }, iss: () => L.select(L.sats.find(s => s.k === 'stations')) }, route = () => PAGES[location.hash.slice(1).toLowerCase()]?.(); addEventListener('hashchange', route); L.on('ready', route);
for (const a of document.querySelectorAll('dialog a[href^="#"]')) a.onclick = e => { e.preventDefault(); PAGES[a.hash.slice(1)](); };

/* ---------- find ---------- */
let found = [], at = 0;
function find() { show('find'); $('find-in').value = ''; look(); $('find-in').focus(); }
function look() { const q = $('find-in').value.trim().toLowerCase(), order = { stations: 0, weather: 1, geo: 2, cubesat: 3, starlink: 4 }; found = L.sats.filter(s => !q || `${s.full} ${s.g.tag}`.toLowerCase().includes(q)).sort((a, b) => order[a.k] - order[b.k] || a.name.localeCompare(b.name, 'en', { numeric: true })); at = 0; list($('find-list'), found.map(s => ({ s })), ({ s }) => [s.name, L.site && s.el > 0 ? `${round(s.el / D)}\u00B0 ${side(s.az)}` : '', dist(s.alt)], 'No craft of that name is shown here', '', pickFound); hot(); }
const hot = () => [...$('find-list').children].forEach((li, i) => { li.classList.toggle('hot', i === at && found.length > 0); if (i === at) li.scrollIntoView({ block: 'nearest' }); }), pickFound = s => { $('find').close(); if (!L.layers[s.g.layer]) L.setLayer(s.g.layer, true); L.select(s); };
$('find-in').oninput = look; $('find-in').onkeydown = e => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) { e.preventDefault(); at = clamp(at + d, 0, found.length - 1); hot(); } else if (e.key === 'Enter') { e.preventDefault(); if (found[at]) pickFound(found[at]); } };

/* ---------- tooltip ---------- */
const tip = $('tip'); let tipFor = null, tipAt = 0, tipW = 0, tipBox = null;
/* which public stations decoded it, by the cells that they show, and in which window. The lines to it are the source, so nobody is named without one */
const credit = s => { const by = L.linksOf(s), at = by.map(l => l.close), who = by.map(l => l.cell.name); return by.length ? { who: who.length > 2 ? `${who[0]} and ${who.length - 1} more` : who.join(' and '), when: `${hhmm(min(...at) - 6e5)}\u2013${hhmm(max(...at))} UTC` } : null; };
/* the bar names the station in focus. Here only the other cells that decoded the same craft */
const also = s => { const by = L.linksOf(s).map(l => l.cell.name).filter(n => n !== focus.grid); return by.length ? `also ${by.length > 2 ? `${by.length} more` : by.join(', ')}` : ''; };
function facts(s) {
  if (s.k === 'cell') { const now = Date.now(), all = s.stations, [q] = all, n = new Set(all.flatMap(q => q.craft.filter(c => c.until > now).map(c => c.id))).size; return [`${s.name} reporting cell`, ...(all.length > 1 ? [`${all.length} public stations`] : [`Station ${q.id.slice(0, 8)}`, `\u2248${q.dwells} scans`, `\u2248${q.detections} detections`]), `!${n ? `${n} Starlink${n > 1 ? 's' : ''} decoded` : 'No satellite named'}`]; }
  const by = credit(s);
  if (s.k === 'receipt') return [s.name, `Founding Receiver, ${heardAgo(s).slice(7)}`, ...(by ? [`and ${by.who}`] : []), ...(L.site ? [`!${s.el >= L.MASK ? `Predicted ${round(s.el / D)}\u00B0 ${side(s.az)}` : fromHere(s)}`] : [])];
  if (s.k === 'ground') { const n = L.sats.filter(q => q.ok && L.layers[q.g.layer] && q.pos[0] * s.pos[0] + q.pos[1] * s.pos[1] + q.pos[2] * s.pos[2] > cos(L.reach(q.alt)) * q.r).length; return [s.name, `Median ${s.value} per look`, `${n} in view`]; }
  if (by) return [s.name, `!Decoded by ${by.who}, ${by.when}`, `${orbit(s.alt)} ${dist(s.alt)}`, ...(!L.site ? [] : [s.el >= L.MASK ? `Predicted sightline, ${round(s.el / D)}\u00B0 ${side(s.az)}` : fromHere(s)])];
  const p = L.nextPass(s), out = [s.name, `${orbit(s.alt)} ${dist(s.alt)}`, rate(s.speed), `${s.mhz} MHz`]; let hot = '';
  if (L.site) { if (s.el >= L.MASK) hot = `Predicted sightline, ${round(s.el / D)}\u00B0 ${side(s.az)}`; else if (p?.rise) hot = `Overhead in ${short(p.rise - L.clock.now)}`; else if (p?.never) out.push(s.k === 'geo' ? 'Below your horizon' : 'No pass in 12h'); } else out.push(`over ${geoText(L.latOf(s.pos), L.lonOf(s.pos))}`); if (hot) out.push('!' + hot); return out;
}
function fillTip(s) { const q = facts(s); if (tip.children.length !== q.length) tip.replaceChildren(...q.map((_, i) => el(i ? 'i' : 'b'))); q.forEach((v, i) => { const c = tip.children[i], h = v[0] === '!'; set(c, h ? v.slice(1) : v); if (i) c.className = h ? 'hi' : ''; }); tip.style.setProperty('--c', s.g?.c || L.paints.ground); tipW = tip.offsetWidth; }
L.on('hover', s => { if (s && s === L.follow) s = null;   /* the card says it already */ tipFor = s; if (s) { fillTip(s); tipAt = 0; } tip.classList.toggle('on', !!s); });

/* ---------- names over the picture ---------- */
/* a fixed set of text nodes, made once and used again: new names come in a few per frame, so none of them costs a frame */
const marks = new Map(), spare = [], box = $('marks'), ruler = document.createElement('canvas').getContext('2d'), widths = new Map(), FONT = { big: '700 14px D-DIN', pt: '700 13px D-DIN', badge: '700 12px D-DIN', me: '500 13px "Geist Mono"', deg: '500 11px "Geist Mono"', named: '700 12px D-DIN', spot: '500 12.5px "Geist Mono"' }, BOXED = { badge: 26, named: 26, spot: 42 }; let used = [], cities = [], cityAt = 0, fresh = 0, stars = [], starAt = -9e9;
const wide = (cls, text, sub) => { const k = `${cls}|${text}|${sub.length}`; let w = widths.get(k); if (w === undefined) { ruler.font = FONT[cls] || '400 12px D-DIN'; w = ruler.measureText(text).width + (BOXED[cls] || 6); if (sub) { ruler.font = '500 11px "Geist Mono"'; w += 7 + ruler.measureText(sub).width; } widths.set(k, w); } return w; }; document.fonts.ready.then(() => widths.clear());
const node = () => { const e = el('div'), t = document.createTextNode(''), s = el('em'); e.append(t, s); e.style.opacity = 0; box.append(e); return { e, t, s, text: '', sub: '', cls: '', o: 0, gone: 0 }; }; for (let i = 0; i < 48; i++) spare.push(node());
function mark(key, cls, text, sub = '', x, y, a = 1) {
  let m = marks.get(key); if (!m) { if (a <= 0 || fresh <= 0) return; fresh--; m = spare.pop() || node(); marks.set(key, m); if (m.cls !== cls) m.e.className = m.cls = cls; } if (m.text !== text) m.t.nodeValue = m.text = text; if (m.sub !== sub) m.s.textContent = m.sub = sub;
  const w = wide(cls, text, sub); if (cls === 'big' && x < innerWidth) x = min(x, innerWidth - w - 6); const r = [x - 3, y - 2, w, BOXED[cls] ? 27 : 18]; if (used.some(q => r[0] < q[0] + q[2] && q[0] < r[0] + r[2] && r[1] < q[1] + q[3] && q[1] < r[1] + r[3])) a = 0; else if (a > 0) used.push(r);
  m.e.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`; const o = round(a * 100) / 100; if (o !== m.o) m.e.style.opacity = m.o = o; m.seen = true; return a > 0 ? r : null;
}
const ringAt = (az, lam, r = 1) => { const s = L.site, c = cos(lam), q = sin(lam); return [0, 1, 2].map(i => (s.u[i] * c + (s.n[i] * cos(az) + s.e[i] * sin(az)) * q) * r); };
/* one craft of every kind wears its name: the one nearest to the middle, kept as long as it stays in sight */
function featured(t) {
  if (t - starAt < 700) return; starAt = t; const W = innerWidth, H = innerHeight, inside = s => s.vis && s.sx > W * .08 && s.sx < W * .86 && s.sy > 96 && s.sy < H - 150; stars = stars.filter(s => inside(s) && L.sats.includes(s) && L.layers[s.g.layer]);
  if (W < 700) return void (stars = []); for (const k of ['starlink', 'weather', 'cubesat', 'geo']) if (!stars.some(s => s.k === k) && stars.length < 4) { const c = L.sats.filter(s => s.k === k && !s.named && inside(s)).sort((a, b) => hypot(a.sx - W * .56, a.sy - H * .42) - hypot(b.sx - W * .56, b.sy - H * .42))[0]; if (c) stars.push(c); }
}
function names(t) {
  used = [...rxUi, ...decoded.filter(q => q.orbit.vis && q.orbit.box).map(q => q.orbit.box)]; if (tipFor && tipBox) used.push(tipBox); fresh = 3; for (const m of marks.values()) m.seen = false; const W = innerWidth, H = innerHeight, sky = L.site && L.layers.sky, mode = S.labels;
  const sel = L.selected; if (sel && sel.vis && !(sel === L.follow && L.cam.mix > .5)) mark('sel', 'big', sel.name, sel.k === 'ground' ? '' : dist(sel.alt), sel.sx + 23 + min(74, (sel.size || 0) * .27), sel.sy - 24 - min(64, (sel.size || 0) * .22));
  /* public stations: the tag of each cell, and the names of craft decoded there. The tag answers the pointer, so the engine has to know where it is */
  for (const c of L.publicCells) c.box = c.vis && mode !== 'hover' && (!focus || c.name === focus.grid) && mark('g' + c.name, 'spot', c.name, 'reporting cell', c.sx + 16, c.sy + 10) || null;
  if (mode !== 'hover') {
    const all = focus ? L.publicCraft.filter(q => q.spot) : L.publicCraft, small = W < 700; let left = focus ? all.length : small ? 4 : 12;
    for (const q of all) {
      const s = q.at; if (s.k === 'receipt' || !s.vis || s === sel || s === L.hover || s === L.follow || left-- <= 0) continue;
      const sub = small ? '' : focus ? also(s) : `decoded by ${credit(s)?.who}`, w = wide('named', q.name, sub), g = focus ? 27 : 20, spots = small ? [[-w / 2, g - 5], [-w / 2, -g - 18], [g, -11], [-g - w, -11]] : [[g, -35], [g, 12], [-g - w, -35], [-g - w, 12]];
      /* a craft in focus gets its name on another side where the usual place is taken, and keeps that side */
      const side = (focus ? [q.side || 0, 0, 1, 2, 3] : [0]).find(i => { const x = s.sx + spots[i][0]; return mark('n' + q.id, 'named', q.name, sub, small || focus ? clamp(x, 9, W - w - 5) : x, s.sy + spots[i][1]); }); if (side) q.side = side;
    }
  }
  if (sky) { const p = L.project(L.site.pos); if (p && !L.hidden(L.site.pos)) mark('site', 'me', L.site.grid, undefined, p[0] + 13, p[1] + 5, 1); const lam = L.reach(355) * 1.085; if (mode !== 'hover') { const up = L.sats.filter(s => s.up && s.vis && !s.heard && !s.named && s !== sel).sort((a, b) => (b === L.hover) - (a === L.hover) || b.el - a.el).slice(0, W < 700 ? 4 : 9); for (const s of up) mark('u' + s.i, 'badge', s.name, `${round(s.el / D)}\u00B0`, s.sx + 21, s.sy - 34, s === L.hover ? 0 : 1); } ['N', 'E', 'S', 'W'].forEach((k, i) => { const w = ringAt(i * PI / 2, lam), q = L.project(w); mark('c' + k, 'pt', k, undefined, q ? q[0] - 5 : 0, q ? q[1] - 7 : 0, q && !L.hidden(w) && L.view.alt < 3.4 ? .95 : 0); }); for (const e of [S.mask, 30, 60]) { const r = e * D, h = 355 / 6371, l = L.reach(355), R = sqrt(1 + (1 + h) ** 2 - 2 * (1 + h) * cos(l)), w = [0, 1, 2].map(i => L.site.u[i] * (1 + R * sin(r)) + L.site.e[i] * R * cos(r)), q = L.project(w); mark('e' + e, 'deg', `${e}\u00B0`, undefined, q ? q[0] + 7 : 0, q ? q[1] - 8 : 0, q && L.view.alt < 2.2 && !L.map ? .9 : 0); } }
  else if (mode !== 'hover') { const iss = L.sats.find(s => s.k === 'stations'), badge = (s, dx = 20) => { if (!s.heard && !s.named && s !== sel && s !== L.hover && s !== L.follow && s.vis && L.layers[s.g.layer]) mark('b' + s.i, 'badge', s.name, dist(s.alt), s.sx + dx * lerp(1, S.size, .5) + (s.size || 0) * .24, s.sy - 36 * lerp(1, S.size, .4) - (s.size || 0) * .18, 1); }; if (iss && (L.view.alt < 14 || L.map)) badge(iss, 25); if (!focus && !L.follow && !L.map || mode === 'all') { featured(t); for (const s of mode === 'all' ? L.sats : stars) if (s !== iss && (mode === 'all' || s.k === 'geo' || L.view.alt < 9)) badge(s); } }
  if (L.layers.geo && !focus && !L.map && L.view.alt > 7 && mode !== 'hover') for (const s of L.sats) if (s.k === 'geo' && s.vis && s !== sel && s !== L.hover) mark('b' + s.i, 'badge', s.name, dist(s.alt), s.sx + 20, s.sy - 36, clamp((L.view.alt - 7) / 4, 0, 1));
  /* places on the ground, chosen a few times a second, moved every frame */
  const a = clamp((1.30 - L.view.alt) / .2, 0, 1); if (a > 0 && !L.map) { if (t - cityAt > 260) { cityAt = t; const most = sky ? W < 700 ? 5 : 9 : L.follow ? 7 : W < 700 ? 9 : 18, out = [], e = L.view.eye; for (const c of SEED.places) { const p = c.p ||= [cos(c[1] * D) * cos(c[2] * D), sin(c[1] * D), -cos(c[1] * D) * sin(c[2] * D)], d = hypot(p[0] - e[0], p[1] - e[1], p[2] - e[2]); if (d > L.view.alt * 2.6 + .25 || c[3] > (L.view.alt < .45 ? L.follow ? 2 : 4 : L.view.alt < .8 ? 3 : 2)) continue; const q = L.project(p); if (!q || q[0] < 10 || q[0] > W - 60 || q[1] < 70 || q[1] > H - 70 || L.hidden(p)) continue; if (out.some(o => abs(o.x - q[0]) < 78 && abs(o.y - q[1]) < 20)) continue; out.push({ c, x: q[0], y: q[1] }); if (out.length >= most) break; } cities = out.map(o => o.c); } for (const c of cities) { const q = L.project(c.p); if (q && !L.hidden(c.p)) mark('t' + c[0], 'city', c[0], undefined, q[0] + 9, q[1] - 8, a * (sky || L.follow ? .66 : .85)); } }
  for (const [k, m] of marks) if (!m.seen) { if (m.o !== 0) { m.e.style.opacity = m.o = 0; m.gone = t; } else if (t - m.gone > 340) { marks.delete(k); spare.push(m); } }
  if (tipFor) { if (t - tipAt > 220) { tipAt = t; fillTip(tipFor); } const side = W < 700 ? 0 : !$('card').hidden ? 306 : !$('set').hidden ? 360 : 0, x = clamp(tipFor.sx + 24, 8, W - tipW - 8 - side), tag = tipFor.box, y = tag ? tag[1] > 150 ? tag[1] - 42 : tag[1] + tag[3] + 8 : tipFor.sy < 120 ? tipFor.sy + 26 : tipFor.sy - 58; tip.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`; tipBox = [x - 5, y - 5, tipW + 10, 44]; }
}

/* ---------- my sky ---------- */
for (const [g, name] of [['FM18', 'Virginia'], ['JO62', 'Berlin'], ['PM95', 'Tokyo'], ['QF56', 'Sydney']]) { const b = el('button', name); b.onclick = () => { const c = L.cellOf(g); L.place(c.lat, c.lon, 'example', name); }; $('samples').append(b); }
const note = v => { $('sky-note').hidden = !v; set($('sky-note'), v || ''); };
const viewKey = 'listentospace.sky-tab';
let asked = 0;   /* counts the questions for a place. An answer that comes after the place was cleared, or after another question, is dropped */
const requestLocation = automatic => { if (!navigator.geolocation) return note('This browser has no location service. Type your grid or click the map.'); note(''); const b = $('locate'), mine = ++asked; b.disabled = true; navigator.geolocation.getCurrentPosition(p => { b.disabled = false; if (mine === asked && (!automatic || !L.site)) L.place(p.coords.latitude, p.coords.longitude, 'browser', 'Your location'); }, e => { b.disabled = false; if (mine === asked) note(e.code === 1 ? 'Location is blocked for this page. Type your grid or click the map instead.' : 'No position from the browser. Type your grid or click the map instead.'); }, { maximumAge: 6e5, timeout: 12e3 }); };
$('locate').onclick = () => requestLocation(false);
function restorePlace() {
  if (file || companion || L.site) return;
  try {
    const v = JSON.parse(sessionStorage.getItem(viewKey) || 'null');
    if (v?.how === 'browser') {
      // A previously requested location can resume only with permission already granted.
      navigator.permissions?.query({ name: 'geolocation' }).then(p => { if (p.state === 'granted' && !L.site && !$('locate').disabled) requestLocation(true); }).catch(() => {});
      return;
    }
    const c = L.cellOf(v?.grid || '');
    if (c && (v.how === 'grid' || v.how === 'example')) L.place(c.lat, c.lon, v.how, v.how === 'example' && ['Virginia','Berlin','Tokyo','Sydney'].includes(v.name) ? v.name : '');
  } catch { /* unavailable tab storage is not a location grant */ }
}
$('grid-form').onsubmit = e => { e.preventDefault(); const g = $('grid-in').value.trim().toUpperCase(), c = L.cellOf(g); if (!c) return note('A grid has two letters A to R and two digits, for example FM18.'); L.place(c.lat, c.lon, 'grid', geoText(c.lat * D, c.lon * D)); };
$('pick').onclick = () => L.setPick(!L.picking); L.on('pick', v => { $('pick').classList.toggle('on', v); set($('pick').lastElementChild, v ? 'Now click your place' : 'Click any spot on Earth'); });
const asking = v => { $('sky-now').hidden = v; $('sky-ask').hidden = !v; $('s-move').setAttribute('aria-pressed', v); }; $('s-move').onclick = () => asking($('sky-ask').hidden);
/* no circle, no panel, and nothing left in this tab that a reload could bring back */
function clearPlace(e) { asked++; L.forget(); (e.currentTarget.closest('#set') ? document.querySelector('[data-close=set]') : pills.sky).focus({ preventScroll: true }); } $('s-clear').onclick = clearPlace;
function list(box, items, build, none, more, act = s => L.select(s)) { const rows = items.length ? more ? [...items, null] : items : [null]; while (box.children.length > rows.length) box.lastChild.remove(); rows.forEach((q, i) => { let li = box.children[i]; if (!li) { li = el('li'); li.append(el('i'), el('span'), el('em'), el('u')); box.append(li); } li.className = q ? q.s === L.hover || q.s === L.selected ? 'hot' : '' : 'none'; if (!q) { set(li.children[1], more || none); set(li.children[2], ''); set(li.children[3], ''); li.children[0].style.display = 'none'; li.onclick = li.onpointerenter = li.onpointerleave = null; return; } li.children[0].style.display = ''; const [a, b, c] = build(q); li.style.setProperty('--c', q.s.g.c); set(li.children[1], a); set(li.children[2], b); set(li.children[3], c); li.onclick = () => act(q.s); li.onpointerenter = () => L.point(q.s); li.onpointerleave = () => L.point(null); }); }
function skyPanel() {
  if ($('sky').hidden || !L.site || $('sky-now').hidden) return; const now = L.clock.now, up = L.sats.filter(s => s.up).sort((a, b) => (a.k === 'geo') - (b.k === 'geo') || b.el - a.el), live = L.clock.warp === 1 && !L.clock.back; set($('up-n'), String(up.length)); set($('up-t'), live ? 'overhead right now' : 'overhead at that time'); set($('s-mask'), String(S.mask));
  const next = L.plan.list.filter(p => p.rise > now && L.layers[p.s.g.layer]); set($('up-hint'), next[0] ? `Next rises in ${short(next[0].rise - now)}` : L.plan.done ? 'No more in 12 h' : 'Working out passes\u2026');
  /* no Direct to Cell craft up: say so, with the lowest elevation in use and the next pass once it is known */
  const d2c = L.sats.filter(s => s.k === 'starlink'), soon = next.find(p => p.s.k === 'starlink'), none = $('d2c-now'); none.hidden = !d2c.length || !L.layers.starlink || d2c.some(s => s.up); if (!none.hidden) set(none, `None of the ${d2c.length} tracked Direct to Cell Starlinks is above ${S.mask}\u00B0 here ${live ? 'now' : 'at that time'}. ${soon ? `Next: ${soon.s.name} in ${short(soon.rise - now)}, up to ${round(soon.top / D)}\u00B0.` : L.plan.done ? 'No tracked pass in the next 12 hours.' : 'Working out the next pass\u2026'}`);
  const cap = innerHeight < 940 ? 5 : 7, coming = innerHeight < 860 ? 3 : innerHeight < 940 ? 4 : 6; list($('up-list'), up.slice(0, up.length > cap ? cap - 1 : cap).map(s => ({ s })), ({ s }) => { const p = s.k !== 'geo' && L.plan.list.find(q => q.s === s && q.rise <= now && q.set > now); return [s.name, `${round(s.el / D)}\u00B0 ${side(s.az)}`, s.k === 'geo' ? 'always' : p ? mmss(p.set - now) : '']; }, `Nothing above ${S.mask}\u00B0 at this moment`, up.length > cap ? `and ${up.length - cap + 1} more` : '');
  list($('pass-list'), next.slice(0, coming), p => [p.s.name, `max ${round(p.top / D)}\u00B0`, short(p.rise - now)], L.plan.done ? 'None in the next 12 hours' : 'Working out passes\u2026');
}
const plot = $('plot'), pen = plot.getContext('2d'); let trails = [], trailAt = 0;
function radar(t) {
  if ($('sky').hidden || $('sky-now').hidden || !L.site) return; const R = 122, C = 150, low = S.mask, xy = (el, az) => { const r = R * (1 - (el / D - low) / (90 - low)); return [C + r * sin(az), C - r * cos(az)]; };
  if (t - trailAt > 1500) { trailAt = t; trails = L.sats.filter(s => s.up && s.k !== 'geo').map(s => { const p = []; for (let k = -180; k <= 300; k += 15) { const q = L.probe(s, L.site, L.clock.now + k * 1000); if (q && q.el >= L.MASK) p.push([k, ...xy(q.el, q.az)]); } return { s, p, at: L.clock.now }; }); }
  pen.clearRect(0, 0, 300, 300); const g = pen.createRadialGradient(C, C, 0, C, C, R); g.addColorStop(0, 'rgba(255,255,255,.02)'); g.addColorStop(1, 'rgba(226,240,248,.10)'); pen.fillStyle = g; pen.beginPath(); pen.arc(C, C, R, 0, 7); pen.fill(); pen.lineWidth = 1.5; for (const [e, a] of [[low, .75], [30, .20], [60, .20]]) { pen.strokeStyle = `rgba(232,241,246,${a})`; pen.beginPath(); pen.arc(C, C, R * (1 - (e - low) / (90 - low)), 0, 7); pen.stroke(); } pen.strokeStyle = 'rgba(232,241,246,.12)'; pen.beginPath(); pen.moveTo(C - R, C); pen.lineTo(C + R, C); pen.moveTo(C, C - R); pen.lineTo(C, C + R); pen.stroke();
  pen.fillStyle = '#A9AFB8'; pen.font = '700 21px D-DIN, sans-serif'; pen.textAlign = 'center'; pen.textBaseline = 'middle'; for (const [k, x, y] of [['N', C, 13], ['E', 289, C], ['S', C, 288], ['W', 11, C]]) pen.fillText(k, x, y);
  for (const { s, p, at } of trails) { const now = (L.clock.now - at) / 1000; for (let i = 1; i < p.length; i++) { const past = p[i][0] <= now; pen.strokeStyle = s.g.c; pen.globalAlpha = past ? .8 * exp((p[i][0] - now) / 90) + .1 : .32; pen.lineWidth = past ? 2.6 : 1.5; pen.beginPath(); pen.moveTo(p[i - 1][1], p[i - 1][2]); pen.lineTo(p[i][1], p[i][2]); pen.stroke(); } } pen.globalAlpha = 1;
  for (const s of L.sats) if (s.up) { const [x, y] = xy(s.el, s.az), hot = s === L.hover || s === L.selected; pen.fillStyle = s.g.c; pen.globalAlpha = .22; pen.beginPath(); pen.arc(x, y, hot ? 14 : 9, 0, 7); pen.fill(); pen.globalAlpha = 1; pen.fillStyle = '#fff'; pen.beginPath(); pen.arc(x, y, hot ? 5.5 : 4, 0, 7); pen.fill(); }
}
L.on('site', () => { const s = L.site; for (const e of document.querySelectorAll('[data-placed]')) e.hidden = !s; if (!s) { try { sessionStorage.removeItem(viewKey); } catch { /* nothing was kept */ } asking(true); note(''); $('grid-in').value = ''; return; } if (!file && !companion) try {
  if (s.how === 'browser') sessionStorage.setItem(viewKey, JSON.stringify({ how: 'browser' }));
  else if (s.how === 'grid' || s.how === 'example') sessionStorage.setItem(viewKey, JSON.stringify({ how: s.how, grid: s.grid, name: s.how === 'example' ? s.name : '' }));
  else sessionStorage.removeItem(viewKey); // don't store a clicked point
} catch { /* private storage can be disabled */ }
L.setPick(false); asking(false); set($('s-how'), s.how === 'browser' ? 'Your browser location. It stays in this tab.' : 'Virtual view from a place you picked.'); set($('s-grid'), s.grid); set($('set-place'), s.grid); set($('s-name'), s.name || (s.how === 'map' ? geoText(s.lat, s.lon) : '')); note(''); trailAt = 0; panel('sky', true); if (innerWidth < 700) $('card').hidden = true; });
L.on('layers', showLayers);

/* ---------- the chosen one ---------- */
const data = (rows) => { const d = $('c-data'); if (d.children.length !== rows.length * 2) d.replaceChildren(...rows.flatMap(() => [el('dt'), el('dd')])); rows.forEach(([k, v, hi], i) => { set(d.children[i * 2], k); set(d.children[i * 2 + 1], v); d.children[i * 2 + 1].className = hi ? 'hi' : ''; }); };
const doppler = (s, ms) => { const a = L.probe(s, L.site, ms - 500), b = L.probe(s, L.site, ms + 500); return a && b ? (a.km - b.km) * s.mhz / .299792458 : 0; };
function card(redraw) {
  if (rxOpen) return receiptCard();
  const s = L.selected; if (!s || $('card').hidden) return; set($('c-name'), s.name);
  if (s.k === 'ground') { set($('c-kind'), 'Published aggregate of at least five contributors'); const inView = L.sats.filter(q => q.ok && L.layers[q.g.layer]).map(q => [q, L.probe(q, s.at ||= L.kmOf(s.pos), L.clock.now)]).filter(q => q[1] && q[1].el >= L.MASK).sort((a, b) => b[1].el - a[1].el); data([['Centre', geoText(s.lat, s.lon)], ['Cell size', '2\u00B0 \u00D7 1\u00B0'], ['Detections per look', String(s.value), 1], [`Satellites above ${S.mask}\u00B0`, String(inView.length), 1], ...inView.slice(0, 5).map(([q, p]) => [q.name, `${round(p.el / D)}\u00B0 ${side(p.az)}`])]); $('c-sky').hidden = $('c-follow').parentNode.hidden = true; set($('c-note'), 'Only aggregated cells with at least five contributors in a closed hour are shown.'); return; }
  $('c-sky').hidden = !L.site; $('c-follow').parentNode.hidden = false; $('c-tune').hidden = s.k === 'stations' || s.name.startsWith('NOAA') || !VIEWS[TUNE[s.k]]; set($('c-kind'), s.g.tag); const now = L.clock.now, age = (Date.now() - s.epoch) / 36e5, p = L.nextPass(s), rows = [['Height', `${dist(s.alt)} ${orbit(s.alt)}`, 1], ['Speed', rate(s.speed), 1], ['Over', geoText(L.latOf(s.pos), L.lonOf(s.pos))], ['Period', `${num(s.period / 6e4, 1)} min`], ['Inclination', `${s.incl.toFixed(1)}\u00B0`], ['Reference downlink', `${s.mhz} MHz`], ['Elements', `${age < 48 ? round(age) + ' h' : round(age / 24) + ' days'} old${age > 168 ? ', stale' : ''}`]];
  const by = credit(s); if (by) rows.unshift(['Decoded by', by.who, 1], ['In the window', by.when, 1]);
  if (L.site) { rows.push([`From ${L.site.grid}`, s.el > 0 ? `${round(s.el / D)}\u00B0 up, ${side(s.az)}` : 'below horizon', 1], ['Distance', dist(s.km)], ['Doppler', `${num(doppler(s, now) / 1000, 1)} kHz`], ['Next pass', p?.always ? 'always up' : p?.never ? 'none in 12 h' : !p ? '\u2026' : p.rise <= now ? `now, ${mmss(p.set - now)} left` : `in ${short(p.rise - now)}, max ${round(p.top / D)}\u00B0`, 1]); if (redraw) curve(s, p, now); }
  data(rows); set($('c-follow'), L.follow === s ? 'Release camera' : 'Follow'); set($('c-note'), s.name.startsWith('NOAA') ? 'Transmits at 7812 MHz, far above what an ESP32 can tune to.' : by ? 'A public station decoded it in that window. Where it is now is predicted from public orbits.' : 'Predicted from orbital elements. A position is not a reception.');
}
function curve(s, p, now) { const c = $('c-dop'), g = c.getContext('2d'), a = p?.rise ? p.rise : now - 3e5, b = p?.rise ? p.set : now + 3e5, v = [], N = 72; for (let i = 0; i <= N; i++) v.push(doppler(s, a + (b - a) * i / N) / 1000); const m = max(...v.map(abs), .1), X = i => 4 + 552 * i / N, Y = q => 75 - q / m * 62; set($('c-dop-t'), p?.rise ? `Doppler, ${p.rise <= now ? 'this' : 'next'} pass, \u00B1${m.toFixed(0)} kHz` : 'Doppler, five minutes around now'); g.clearRect(0, 0, 560, 150); g.strokeStyle = 'rgba(255,255,255,.16)'; g.lineWidth = 1.5; g.beginPath(); g.moveTo(0, 75); g.lineTo(560, 75); g.stroke(); const q = g.createLinearGradient(0, 0, 560, 0); q.addColorStop(0, '#FFFFFF'); q.addColorStop(1, L.paints.dome); g.strokeStyle = q; g.lineWidth = 3.4; g.lineJoin = 'round'; g.beginPath(); v.forEach((k, i) => i ? g.lineTo(X(i), Y(k)) : g.moveTo(X(i), Y(k))); g.stroke(); const f = (now - a) / (b - a); if (f >= 0 && f <= 1) { const y = Y(doppler(s, now) / 1000); g.fillStyle = '#000'; g.beginPath(); g.arc(X(f * N), y, 11, 0, 7); g.fill(); g.fillStyle = '#fff'; g.beginPath(); g.arc(X(f * N), y, 7, 0, 7); g.fill(); } }
const TUNE = { starlink: 'd2c', geo: 'sxm', weather: 'wx', cubesat: 'uhf', stations: 'uhf' };
L.on('select', s => { rxOpen = 0; panel('card', !!s); if (s) card(true); if (s && s === tipFor) { tipFor = null; tip.classList.remove('on'); } }); $('c-follow').onclick = () => { const s = L.selected; if (!s) return; if (L.follow === s) { L.home(L.site && L.layers.sky ? 'sky' : undefined); } else L.chase(s); }; $('c-tune').onclick = () => { const s = L.selected; if (s && s.g) { dock(true); tune(TUNE[s.k]); } };

/* ---------- time and camera ---------- */
$('warp').onclick = e => { const v = +e.target.dataset?.v; if (v) L.setWarp(v); }; $('live').onclick = () => L.setWarp(L.clock.warp === 1 ? 15 : 1);
const local = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false }), two = v => String(v).padStart(2, '0'), zone = d => (new Intl.DateTimeFormat('en-US', { timeZoneName: 'short' }).formatToParts(d).find(p => p.type === 'timeZoneName') || {}).value || 'local';
function time() { const c = L.clock, d = new Date(c.now), iso = d.toISOString(), live = c.warp === 1 && !c.back && abs(c.off) < 1500, ahead = c.off / 1000, own = S.zone === 'local'; set($('utc'), own ? local.format(d) : iso.slice(11, 19)); set($('day'), `${own ? `${zone(d)} ${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}` : `UTC ${iso.slice(0, 10)}`}${ahead > 60 ? `, ${short(c.off)} ahead` : ''}`); const b = $('live'); b.className = `live ${live ? 'on' : 'ahead'}`; $('go').hidden = live || !!c.back; set(b.children[1], live ? 'Live, real time' : c.back ? 'Back to now' : `${c.warp}\u00D7 ${c.warp === 15 ? 'preview' : 'time lapse'}`); b.title = live ? 'Show a gentle 15\u00D7 preview' : 'Back to real time'; for (const q of $('warp').children) q.setAttribute('aria-pressed', +q.dataset.v === c.warp); }
$('z-in').onclick = () => L.zoomBy(-.5); $('z-out').onclick = () => L.zoomBy(.5); $('z-home').onclick = () => L.home(); $('z-north').onclick = () => L.north();
const LAD = [log(700 / 6371), log(2.6e5 / 6371)], rungs = [[1000, 'LEO', 0], [2000, '', 1], [5000, '', 1], [1e4, '', 1], [20200, 'MEO', 0], [35786, 'GEO', 0], [1e5, '', 1]], ladder = $('ladder'), up01 = h => clamp((log(h / 6371) - LAD[0]) / (LAD[1] - LAD[0]), 0, 1), rungEls = [];
for (const [h, name, minor] of rungs) { const b = el('b', undefined, minor ? 'minor' : ''); b.style.bottom = `${up01(h) * 100}%`; if (name) { b.append(el('span', name)); rungEls.push([b.firstChild, up01(h)]); } ladder.append(b); }
const heightOf = z => { const r = exp(z), t = L.map ? 0 : lerp(0, 58, (f => f * f * (3 - 2 * f))(clamp((z - log(2.3)) / (log(.62) - log(2.3)), 0, 1))) * D; return L.map ? r : sqrt(1 + r * r + 2 * r * cos(t)) - 1; };
const climb = e => { const r = ladder.getBoundingClientRect(), f = clamp((r.bottom - e.clientY) / r.height, 0, 1), h = exp(lerp(LAD[0], LAD[1], f)); let [a, b] = L.limits(); for (let i = 0; i < 24; i++) { const m = (a + b) / 2; heightOf(m) < h ? a = m : b = m; } L.zoomTo(a); }; ladder.onpointerdown = e => { ladder.setPointerCapture(e.pointerId); climb(e); ladder.onpointermove = climb; }; ladder.onpointerup = ladder.onpointercancel = () => { ladder.onpointermove = null; }; ladder.onkeydown = e => { const k = { ArrowUp: .3, ArrowDown: -.3 }[e.key]; if (k) { e.preventDefault(); e.stopPropagation(); L.zoomBy(k); } };
let rungY = -1; function camera() { const h = L.view.alt * 6371, f = up01(h), H = ladder.clientHeight; if (abs(f - rungY) > .0008) { rungY = f; $('rung').style.transform = `translate3d(0,${((1 - f) * H).toFixed(1)}px,0)`; const v = S.units === 'mi' ? h * MI : h; set($('alt'), `${num(v < 1e4 ? round(v / 10) * 10 : round(v / 100) * 100)} ${S.units}`); for (const [e, g] of rungEls) e.style.opacity = abs(g - f) * H < 17 ? 0 : 1; ladder.setAttribute('aria-valuenow', round(f * 100)); } const n = $('z-north').firstElementChild; n.style.transform = `rotate(${(-L.cam.head / D).toFixed(1)}deg)`; }

/* ---------- spectrum: the whole dock is one shader ---------- */
/* what each region has on the air between 1.8 and 2.7 GHz: the same tables as decoders/bands.py. from, to, level, kind */
const ISM = [[2402, 2422, .48, 2], [2427, 2447, .40, 2], [2452, 2472, .44, 2]], B1 = [[2111, 2125, .40, 0], [2130, 2145, .47, 0], [2150, 2165, .34, 0]], B3 = [[1806, 1825, .46, 0], [1830, 1845, .36, 0], [1850, 1870, .43, 0], [1872, 1879, .25, 0]], VHF = [[137.04, 137.16, .46, 4], [137.84, 137.96, .32, 4], [436.44, 436.47, .5, 5], [435.60, 435.62, .34, 5], [437.35, 437.38, .42, 5], [437.80, 437.83, .3, 5]];
const WX = ['Weather', 136.4, 138.6, 137.1, 'Meteor-M, 137 MHz, needs an RTL-SDR'], UHF = ['CubeSats', 434.6, 438.4, 436.5, 'UHF CubeSats, 435 to 438 MHz, needs an RTL-SDR'];
const REGIONS = {
  US: { views: { wide: ['Wide', 1900, 2700, null, '1900 to 2700 MHz'], d2c: ['Starlink D2C', 1978, 2007, 1992.5, 'Starlink D2C, 1992.5 MHz'], sxm: ['SiriusXM', 2310, 2355, 2332.5, 'SiriusXM, 2320 to 2345 MHz'], lte: ['LTE / 5G', 2100, 2200, 2140, 'LTE and 5G towers, 2110 to 2180 MHz'], wx: WX, uhf: UHF },
    air: [[1930, 1945, .40, 0], [1950, 1965, .34, 0], [1970, 1985, .28, 0], [1990, 1995, .50, 1], [2000, 2010, .10, 0], [2110, 2120, .38, 0], [2125, 2145, .50, 0], [2150, 2155, .32, 0], [2160, 2180, .37, 0], [2320.1, 2324.4, .30, 0], [2324.6, 2328.4, .22, 0], [2328.6, 2332.4, .33, 0], [2332.6, 2336.4, .37, 0], [2336.8, 2340.8, .25, 0], [2341, 2344.9, .30, 0], ...ISM, [2496, 2516, .28, 3], [2535, 2555, .31, 3], [2560, 2620, .38, 3], [2640, 2690, .34, 3], ...VHF], note: 'Starlink Direct to Cell on 1992.5 MHz, satellite radio on 2.33 GHz, LTE and 5G towers.' },
  EU: { views: { wide: ['Wide', 1790, 2700, null, '1790 to 2700 MHz'], b3: ['LTE 1800', 1795, 1890, 1842, 'LTE Band 3, 1805 to 1880 MHz'], lte: ['LTE / 5G', 2100, 2180, 2140, 'LTE and 5G Band 1, 2110 to 2170 MHz'], b7: ['LTE 2600', 2610, 2700, 2655, 'LTE Band 7, 2620 to 2690 MHz'], wx: WX, uhf: UHF }, air: [...B3, ...B1, ...ISM, [2621, 2640, .42, 0], [2645, 2665, .36, 0], [2670, 2689, .30, 0], ...VHF], note: 'LTE and 5G towers in Bands 1, 3 and 7. A Direct to Cell frequency is not confirmed here: set SAT_FREQ_MHZ and report what you find.' },
  APAC: { views: { wide: ['Wide', 1790, 2700, null, '1790 to 2700 MHz'], b3: ['LTE 1800', 1795, 1890, 1842, 'LTE Band 3, 1805 to 1880 MHz'], lte: ['LTE / 5G', 2100, 2180, 2140, 'LTE and 5G Band 1, 2110 to 2170 MHz'], b40: ['TDD 2300', 2290, 2410, 2350, 'Band 40, 2300 to 2400 MHz'], b41: ['TDD 2500', 2485, 2700, 2590, 'Band 41, 2496 to 2690 MHz'], wx: WX, uhf: UHF }, air: [...B3, ...B1, [2300, 2320, .34, 3], [2330, 2370, .40, 3], [2380, 2400, .28, 3], ...ISM, [2496, 2556, .33, 3], [2575, 2635, .41, 3], [2655, 2690, .30, 3], ...VHF], note: 'LTE and 5G in Bands 1, 3, 40 and 41. A Direct to Cell signal was reported on 2112.55 MHz in Japan, not confirmed by us.' },
  /* ground towers only. What a satellite looks like on Band 7 nobody has verified with this project, so none is drawn */
  AU: { views: { wide: ['Wide', 1790, 2700, null, '1790 to 2700 MHz'], b3: ['LTE 1800', 1795, 1890, 1842, 'LTE Band 3, 1805 to 1880 MHz'], lte: ['LTE / 5G', 2100, 2180, 2140, 'LTE and 5G Band 1, 2110 to 2170 MHz'], b7: ['LTE 2600', 2610, 2700, 2655, 'LTE Band 7, 2620 to 2690 MHz'], wx: WX, uhf: UHF }, air: [...B3, ...B1, ...ISM, [2621, 2629, .22, 0], [2631, 2649, .42, 0], [2651, 2669, .36, 0], [2671, 2689, .30, 0], ...VHF], note: 'LTE and 5G towers in Bands 1, 3 and 7.', sat: 2622.5,
    trial: 'Starlink Direct to Cell on Band 7, 2622.5 MHz, then 2627.5 MHz. Nobody has reported a satellite there with this project yet. Ground towers in New South Wales, Victoria and Queensland share these channels. Needs v1.6.0 or newer.' }
};
/* what to expect in a region. What nobody has verified on the air says so first */
const regionNote = () => { const r = REGIONS[S.region]; return [`${r.note} `, ...(r.trial ? [el('b', 'Experimental, not verified on the air:', 'trial'), ` ${r.trial} `] : [])]; };
let VIEWS = REGIONS.US.views, AIR = REGIONS.US.air;
const N = 1024, cur = new Float32Array(N), aim = new Float32Array(N), top2 = new Float32Array(N), row = new Uint8Array(N), line = new Float32Array(N * 2), ROWS = 180, grit = Float32Array.from({ length: N }, Math.random); let band = 'wide', lo = 1900, hi = 2700, paused = false, open = false, head = 0, rowAt = 0, live = null, G = null, fillRows = 0;
const aboveMe = k => L.site && L.layers.sky ? L.sats.filter(q => q.up && q.k === k) : null, strength = k => { const s = aboveMe(k); return s ? s.length ? .20 + .62 * sin(max(...s.map(q => q.el))) : 0 : .42 + .2 * sin(performance.now() / 4300 + k.length); };
function sample(t) {
  if (live) { const b = live, n = b.avg_db.length; for (let i = 0; i < N; i++) { const x = i / (N - 1) * (n - 1), j = min(n - 2, floor(x)); aim[i] = clamp((lerp(b.avg_db[j], b.avg_db[j + 1], x - j) - b.floor_db) / 26 + .08, .02, .97); } return; }
  const w = hi - lo, soft = max(w / 900, .0006), k = [1, strength('starlink'), 1, 1, strength('weather'), strength('cubesat')]; for (let i = 0; i < N; i++) aim[i] = .075 + Math.random() * .055 + grit[i] * .02;
  for (const [a, b, h, kind] of AIR) { if (b < lo - w * .02 || a > hi + w * .02) continue; let g = h; if (kind === 1 || kind > 3) g *= k[kind] * 1.7; if (kind === 2) g *= sin(t / 170 + a) > .1 + .5 * sin(t / 900 + a) ? .55 + Math.random() * .5 : .06; if (kind === 3) g *= .74 + .26 * (sin(t / 130 + a) > -.2); if (g < .01) continue; const i0 = max(0, floor((a - lo - soft * 6) / w * N)), i1 = min(N - 1, ceil((b - lo + soft * 6) / w * N)); for (let i = i0; i <= i1; i++) { const f = lo + (i + .5) / N * w; aim[i] += g / (1 + exp(-(f - a) / soft)) / (1 + exp((f - b) / soft)) * (.86 + Math.random() * .16 + .05 * sin(i * .11 + a)); } } for (let i = 0; i < N; i++) aim[i] = min(.96, aim[i]);
}
/* waterfall from the noise to the strongest signal, one scale for each look */
const HEAT = { space: ['#030405', '#1B242B', '#5D7683', '#BFE2F0'], gold: ['#040302', '#33200F', '#A8672B', '#F6CF95'], cobalt: ['#010209', '#0A1C5C', '#2B66F2', '#A6CDFF'], mono: ['#030303', '#232426', '#77797D', '#DCDEE1'] }, rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);
const SCOPE_F = `#version 300 es
precision highp float; in vec2 vUv; out vec4 o; uniform sampler2D uLine, uFall; uniform vec2 uSize, uGrid; uniform float uPx, uHead, uOpen, uMark; uniform vec3 uHeat[4];
vec3 heat(float v) { vec3 c = mix(uHeat[0], uHeat[1], smoothstep(.07, .25, v)); c = mix(c, uHeat[2], smoothstep(.22, .50, v)); c = mix(c, uHeat[3], smoothstep(.45, .74, v)); return mix(c, vec3(1.), smoothstep(.72, .95, v)); }
float val(float x, float r) { return texture(uLine, vec2(x, r)).r; }
void main() { vec2 p = vec2(vUv.x, 1. - vUv.y) * uSize; float x = vUv.x, dx = .5 / uSize.x, y0 = mix(29., 64., uOpen), y1 = mix(uSize.y - 1., 158., uOpen), h = y1 - y0; vec3 c = vec3(0.); float gx = abs(fract(x * uGrid.y - uGrid.x + .5) - .5) / uGrid.y * uSize.x;
  if (p.y < y1 + 2.) { float A = y1 - val(x - dx, .25) * h, B = y1 - val(x + dx, .25) * h, t = min(A, B), b = max(A, B), d = p.y < t ? t - p.y : p.y > b ? p.y - b : 0., w = 1. / uPx; float ln = 1. - smoothstep(.5, .5 + w * 1.2, d), under = p.y > t ? exp(-(p.y - t) / h * 2.1) : 0.; float P = y1 - val(x, .75) * h, pk = 1. - smoothstep(.3, .3 + w * 1.4, abs(p.y - P));
    float k = mix(.62, 1., uOpen); c = uHeat[2] * under * .42 * k + uHeat[3] * exp(-d * d / 16.) * .13 * k + mix(uHeat[3], vec3(1.), .55) * ln * k + uHeat[2] * pk * .55 * uOpen; if (uOpen > .5 && p.y > y0 - 2.) c += vec3(.085) * ((1. - smoothstep(0., 1., gx)) * .8 + (1. - smoothstep(0., 1., abs(mod(p.y - y0, h / 4.)))) * .45); }
  else if (uOpen > .02 && p.y > y1 + 5. && p.y < uSize.y - 24.) { float r = (p.y - y1 - 5.) / 1.5; c = heat(texture(uFall, vec2(x, (uHead - r) / ${ROWS}.)).r) * (1. - .45 * smoothstep(uSize.y - 70., uSize.y - 24., p.y)); }
  if (uMark >= 0. && uOpen > .5 && p.y > y0 - 4. && p.y < uSize.y - 24.) { float d = abs(x - uMark) * uSize.x; c += vec3(1.) * (1. - smoothstep(.3, 1.1, d)) * .42; } float e = smoothstep(0., .012, x) * smoothstep(1., .988, x); o = vec4(c * e, clamp(max(c.r, max(c.g, c.b)) * 1.2, 0., 1.) * e); }`;
function scopeSetup() {
  const c = $('scope'), gl = c.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: 'high-performance' }); if (!gl) return; const id = gl.createProgram(); for (const [t, s] of [[gl.VERTEX_SHADER, '#version 300 es\nout vec2 vUv; void main() { vUv = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.); gl_Position = vec4(vUv * 2. - 1., 0., 1.); }'], [gl.FRAGMENT_SHADER, SCOPE_F]]) { const q = gl.createShader(t); gl.shaderSource(q, s); gl.compileShader(q); if (!gl.getShaderParameter(q, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(q)); gl.attachShader(id, q); } gl.linkProgram(id); gl.useProgram(id);
  const tex = (u, w, h, f, wrap) => { const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0 + u); gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 1, f, w, h); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap); }; tex(0, N, 2, gl.R16F, gl.CLAMP_TO_EDGE); tex(1, N, ROWS, gl.R8, gl.REPEAT); const u = k => gl.getUniformLocation(id, k); gl.uniform1i(u('uLine'), 0); gl.uniform1i(u('uFall'), 1); gl.bindVertexArray(gl.createVertexArray()); G = { gl, c, u: Object.fromEntries(['uSize', 'uGrid', 'uPx', 'uHead', 'uOpen', 'uMark', 'uHeat'].map(k => [k, u(k)])), f: 0 }; heat();
}
const heat = () => { if (G) G.gl.uniform3fv(G.u.uHeat, HEAT[S.paint].flatMap(rgb)); };
const pushRow = () => { const gl = G.gl; for (let i = 0; i < N; i++) row[i] = clamp(aim[i] * 255, 0, 255); head = (head + 1) % (ROWS * 1000); gl.activeTexture(gl.TEXTURE1); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, head % ROWS, N, 1, gl.RED, gl.UNSIGNED_BYTE, row); };
const HEARS = { d2c: 'starlink', wx: 'weather', uhf: 'cubesat' }; function remark() { const s = !live && HEARS[band] && L.layers[L.GROUPS[HEARS[band]].layer] ? aboveMe(HEARS[band]) : null; const top = s?.reduce((a, b) => !a || b.el > a.el ? b : a, null); set($('d-peak'), !s ? '' : top ? `${top.name} at ${round(top.el / D)}\u00B0` : `none tracked above ${S.mask}\u00B0 at ${L.site.grid} now`); }
function scope(t, dt) {
  if (!G) return; const gl = G.gl, v = VIEWS[band], tx = live ? live.f0_mhz : v[1], ty = live ? live.f0_mhz + live.step_mhz * (live.avg_db.length - 1) : v[2]; if (abs(lo - tx) + abs(hi - ty) > (ty - tx) * 1e-4) { const f = 1 - exp(-dt * 11); lo = lerp(lo, tx, f); hi = lerp(hi, ty, f); ticks(); } G.f = lerp(G.f, open ? 1 : 0, 1 - exp(-dt * 12));
  if (!paused) { if (fillRows > 0 && abs(hi - ty) < (ty - tx) * .02) for (let i = 0; i < 6 && fillRows > 0; i++, fillRows--) { sample(t + i * 50); pushRow(); } if (t - rowAt > 50) { rowAt = t; sample(t); pushRow(); } } const k = 1 - exp(-dt * 13); for (let i = 0; i < N; i++) { cur[i] += (aim[i] - cur[i]) * k; top2[i] = max(top2[i] - dt * .035, cur[i]); } line.set(cur); line.set(top2, N);
  const w = $('dock').clientWidth, h = $('dock').clientHeight, d = min(devicePixelRatio || 1, 3), cw = round(w * d), ch = round(h * d); if (G.c.width !== cw || G.c.height !== ch) { G.c.width = cw; G.c.height = ch; gl.viewport(0, 0, cw, ch); } gl.activeTexture(gl.TEXTURE0); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, N, 2, gl.RED, gl.FLOAT, line); const s = tickStep(); gl.uniform2f(G.u.uSize, w, h); gl.uniform2f(G.u.uGrid, lo / s % 1, (hi - lo) / s); gl.uniform1f(G.u.uPx, d); gl.uniform1f(G.u.uHead, (head % ROWS) + .5 + (paused ? 0 : clamp((t - rowAt) / 50, 0, 1)) - .5); gl.uniform1f(G.u.uOpen, G.f); gl.uniform1f(G.u.uMark, v[3] && !live ? (v[3] - lo) / (hi - lo) : -1); gl.drawArrays(gl.TRIANGLES, 0, 3);
}
const tickStep = () => { const w = hi - lo, n = innerWidth < 700 ? 4 : 9; return [.1, .2, .5, 1, 2, 5, 10, 20, 50, 100, 200].find(s => w / s <= n) || 500; };
function ticks() { const s = tickStep(), out = []; for (let f = ceil(lo / s) * s; f <= hi; f += s) { const x = (f - lo) / (hi - lo); if (x > .02 && x < .97) { const e = el('span', `${num(f, s < 1 ? 1 : 0).replace(',', '')}`); e.style.left = `${(x * 100).toFixed(2)}%`; out.push(e); } } if (out.length) out.at(-1).textContent += ' MHz'; $('axis').replaceChildren(...out); }
function region() { const r = REGIONS[S.region]; VIEWS = r.views; AIR = r.air; $('bands').replaceChildren(...Object.keys(VIEWS).map(k => { const b = el('button', VIEWS[k][0]); b.dataset.k = k; b.onclick = () => { dock(true); tune(k); }; return b; })); tune(VIEWS[band] ? band : 'wide'); }
function tune(k) { if (!VIEWS[k]) return; if (live) { live = null; source(); } band = k; fillRows = ROWS; for (const b of $('bands').children) b.setAttribute('aria-pressed', b.dataset.k === k && !live); set($('d-band'), VIEWS[k][4]); }
function source() { const t = $('d-src'); t.className = `tag${live ? ' live' : ''}`; set(t, !live ? 'Simulated' : state?.mode === 'live' ? 'Measured' : 'Station demo'); t.title = live ? 'From your own connected station' : 'Generated in this page, not received'; if (live) { set($('d-band'), `${live.name || ''} ${live.f0_mhz} MHz`); for (const b of $('bands').children) b.setAttribute('aria-pressed', false); } }
function dock(v) { open = v; if (v && tight()) $('sky').hidden = $('card').hidden = $('set').hidden = true; body.classList.toggle('open', v); $('d-open').setAttribute('aria-expanded', v); room(); } $('d-open').onclick = () => dock(!open); $('d-hold').onclick = () => { paused = !paused; set($('d-hold'), paused ? 'Resume' : 'Pause'); };
$('dock').ondblclick = e => { if (!e.target.closest('button')) dock(!open); };

/* ---------- my own station, on this computer ---------- */
let state = null, timer = 0; const HEX = a => Array.from(a, n => n.toString(16).padStart(2, '0')).join('');
$('pair-note').innerHTML = companion ? 'You opened this page through the companion, so it can read your station. Never expose the server to the internet.' : file ? 'A page opened from disk may not read your station. In this folder run <code>python3 -B local/connect.py</code>, then open <code>http://127.0.0.1:8081</code>.' : 'Start your station with <code>python3 observatory/server.py --allow-listentospace</code>. It then lets this page read it, the place of your antenna included, and never lets it give orders. Your browser may ask whether this page may reach devices on your network. Safari may refuse; use Chrome or Edge to view your local station here, or open http://127.0.0.1:8080/ directly.';
async function probe() {
  clearTimeout(timer); $('probe').disabled = true; const chip = $('pair-state');
  try { const r = await fetch(companion ? '/api/state' : 'http://127.0.0.1:8080/api/state', { credentials: 'omit', redirect: 'error', cache: 'no-store', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(state ? 3000 : 20000) }), v = await r.json(); if (!v.rx_only || !v.bands) throw Error(); state = v; const p = $('p-band'), was = p.value, keys = Object.keys(v.bands); p.replaceChildren(...keys.map(k => new Option(`${k} MHz`, k))); if (keys.includes(was)) p.value = was; set(chip, v.mode === 'demo' ? 'Connected, demo signals' : 'Connected, live'); chip.className = 'tag live'; $('pair-live').hidden = !keys.length; showBand(); timer = setTimeout(probe, 5000); }
  catch { state = null; if (live) { live = null; source(); tune(band); } set(chip, 'No readable station'); chip.className = 'tag'; $('pair-live').hidden = true; } finally { $('probe').disabled = false; }
}
function showBand() { const k = $('p-band').value, b = state?.bands[k]; if (!b) return; live = { ...b, name: k }; source(); set($('p-info'), `${state.mode}, from ${b.f0_mhz} MHz in steps of ${b.step_mhz} MHz, floor ${b.floor_db} dB. Now shown in the spectrum below.`); dock(true); } $('probe').onclick = probe; $('p-band').onchange = showBand;
/* ---------- get the software: flash a board, start the receiver ---------- */
const loads = {}, need = src => loads[src] ||= new Promise((ok, no) => { const s = document.createElement('script'); s.src = src; s.onload = ok; s.onerror = () => { delete loads[src]; no(Error('The flash tool did not load')); }; document.head.append(s); }), IMAGES = SEED.fw; let board = 0, os = /Win/.test(navigator.platform) ? 'Windows' : /Mac|iP/.test(navigator.platform) ? 'macOS' : 'Linux', how = 'demo';
const tabs = (box, all, now, pick) => { const had = box.contains(document.activeElement); box.replaceChildren(...all.map(([k, name]) => { const b = el('button', name); b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', k === now); b.onclick = () => pick(k); return b; })); if (had) box.querySelector('[aria-selected=true]').focus(); };
$('files').append(...IMAGES.map((f, i) => { const a = el('a'); a.href = a.download = f.name; a.title = `${f.name}, SHA-256 ${f.hash}`; a.append(svg('i-down'), el('span', `Download for ${['ESP32-C6', 'ESP32-S3'][i]}`), el('em', '324 KB, 0x0'));
  a.onclick = async e => { if (!file || e.isTrusted === false) return; e.preventDefault(); await need('serial.js'); const u = URL.createObjectURL(new Blob([Uint8Array.from(atob(window.FIRMWARE[f.name]), c => c.charCodeAt(0))], { type: 'application/octet-stream' })), q = el('a'); q.href = u; q.download = f.name; q.click(); setTimeout(() => URL.revokeObjectURL(u), 3e4); };   /* Safari saves nothing from a page on disk, except from memory */ return a; }));
function software() {
  const win = os === 'Windows', mac = os === 'macOS', bare = how === 'demo', py = win ? 'py' : 'python3', name = IMAGES[board].name, chip = name.split('-')[0], area = S.region === 'US' ? '' : ` --region ${S.region}`, venv = 'python3 -m venv .venv && . .venv/bin/activate', get = [`git clone ${REPO}.git`, 'cd esp32-space-observatory']; [...$('boards').children].forEach((b, k) => b.setAttribute('aria-checked', k === board)); tabs($('os'), ['Windows', 'macOS', 'Linux'].map(k => [k, k]), os, k => { os = k; software(); });
  code($('f-cli'), win ? [`${py} -m pip install esptool`, `${py} -m esptool --chip ${chip} write-flash 0x0 ${name}`] : [venv, 'python3 -m pip install esptool', `python3 -m esptool --chip ${chip} write-flash 0x0 ${name}`]); tabs($('how'), [['demo', 'Without a board'], ['board', 'With a board']], how, k => { how = k; software(); });
  /* with a board there is a file to edit between setup and start, so these are two commands to copy */
  code($('run-cli'), bare ? [...get, `${py} observatory/server.py --demo --allow-listentospace`] : [...get, `make -C decoders${mac ? ' CC=gcc-16 NATIVE=-mcpu=native' : ''}`, venv, 'python3 -m pip install -r requirements.txt', 'cp .env.example .env']);
  if ($('go-box')) { code($('go-cli'), [`${REGIONS[S.region].sat ? `SAT_FREQ_MHZ=${REGIONS[S.region].sat} ` : ''}python3 observatory/server.py --allow-listentospace${area}`]); $('go-box').hidden = $('area-row').hidden = bare; }
  const n = $('run-note'), a = el('a', 'Full guide'); a.href = `${REPO}#with-a-board`; a.target = '_blank'; a.rel = 'noopener'; n.replaceChildren(...(bare ? ['Python 3.11 or newer, nothing else. All signals are synthetic. '] : [win ? 'The live receiver runs on Linux, a Raspberry Pi or macOS; on Windows use WSL. ' : mac ? 'Needs gcc from Homebrew: brew install gcc. Its version goes into CC=gcc-16. ' : 'Needs gcc, make and python3-venv. ', ...regionNote()]), a);
  set($('f-state'), navigator.serial ? '' : 'This browser has no WebSerial. Use Chrome or Edge on a computer, or the command below.'); $('write').disabled = !navigator.serial;
}
$('boards').onclick = e => { const b = e.target.closest('button'); if (b) { board = +b.dataset.i; software(); } };
$('write').onclick = async () => {
  const say = v => set($('f-state'), v), bar = $('f-meter'); let link = null; try { $('write').disabled = true; const port = await navigator.serial.requestPort(); say('Loading the image'); await need('serial.js'); const f = IMAGES[board], image = atob(window.FIRMWARE[f.name]), sum = HEX(new Uint8Array(await crypto.subtle.digest('SHA-256', Uint8Array.from(image, c => c.charCodeAt(0))))); if (sum !== f.hash) throw Error('The image is damaged. Nothing was written.');
    link = new ESP.Transport(port); const l = new ESP.ESPLoader({ transport: link, baudrate: 460800, terminal: { clean() {}, write() {}, writeLine() {} } }); say('Talking to the board'); await l.main(); const want = ['ESP32-C6', 'ESP32-S3'][board]; if (l.chip.CHIP_NAME !== want) throw Error(`This is an ${l.chip.CHIP_NAME}, not an ${want}. Nothing was written.`);
    bar.hidden = false; await l.writeFlash({ fileArray: [{ data: image, address: 0 }], flashSize: 'keep', flashMode: 'keep', flashFreq: 'keep', eraseAll: false, compress: true, reportProgress: (i, n, all) => { bar.firstElementChild.style.width = `${100 * n / all}%`; say(`${round(100 * n / all)}%`); } }); say('Done. Unplug the board and plug it in again.'); } catch (e) { say(e.name === 'NotFoundError' ? 'No port chosen' : e.message); } finally { if (link) await link.disconnect().catch(() => {}); $('write').disabled = !navigator.serial; }
};

/* ---------- the settings panel ---------- */
const refresh = []; {
  const box = $('set-body'), head = t => box.append(el('h3', t)), opt = (name, ...c) => { const d = el('div', undefined, 'opt'); d.append(el('span', name), ...c); box.append(d); return d; };
  const keys = (s, k, all) => { for (const [v, t] of all) { const b = el('button', t); b.onclick = () => choose(k, v); s.append(b); refresh.push(() => b.setAttribute('aria-pressed', S[k] === v)); } return s; };
  const seg = (name, k, all) => { const s = el('div', undefined, 'seg'); s.setAttribute('role', 'group'); s.setAttribute('aria-label', name); opt(name, keys(s, k, all)); };
  const slide = (name, k, lo, hi) => { const i = el('input'), o = el('output'), w = el('div', undefined, 'slide'); Object.assign(i, { type: 'range', min: lo, max: hi, step: .05 }); i.setAttribute('aria-label', name); i.oninput = () => choose(k, +i.value); w.append(i, o); refresh.push(() => { i.value = S[k]; i.style.setProperty('--at', `${(S[k] - lo) / (hi - lo) * 100}%`); set(o, `${round(S[k] * 100)}%`); }); opt(name, w); };
  const flip = (name, k) => { const b = el('button', undefined, 'switch'); b.setAttribute('role', 'switch'); b.setAttribute('aria-label', name); b.onclick = () => choose(k, !S[k]); refresh.push(() => b.setAttribute('aria-checked', S[k])); opt(name, b); };
  head('Accent'); const p = el('div', undefined, 'paints'); for (const [k, t, c] of [['space', 'True-Space Neutral', '#DCE6EC'], ['gold', 'Warm Orbital Gold', '#F1B978'], ['cobalt', 'Aerospace Cobalt', '#4C86FF'], ['mono', 'Monochrome Studio', 'linear-gradient(135deg,#fff 48%,#3A3C40 52%)']]) { const b = el('button'), i = el('i'); i.style.background = c; b.append(i, el('span', t)); b.onclick = () => choose('paint', k); p.append(b); refresh.push(() => b.setAttribute('aria-pressed', S.paint === k)); } box.append(p);
  head('Satellites'); seg('Size', 'size', [[.72, 'Compact'], [1, 'Standard'], [1.42, 'Large']]); seg('Labels', 'labels', [['smart', 'Smart'], ['all', 'All'], ['hover', 'Hover only']]); slide('Orbit trails', 'trail', 0, 2); slide('Trail length', 'reach', .4, 2.4);
  head('Earth'); slide('Clouds', 'clouds', 0, 1); slide('City lights', 'lamps', 0, 2); slide('Atmosphere', 'air', 0, 2); flip('Turn slowly', 'spin');
  head('Units and place'); const where = el('b'), clear = el('button', undefined, 'ghost'), placed = opt('Your place', where, clear); where.id = 'set-place'; clear.id = 'set-clear'; clear.append(svg('i-unpin'), 'Clear location'); clear.onclick = clearPlace; placed.dataset.placed = ''; placed.hidden = true; seg('Distance', 'units', [['km', 'km'], ['mi', 'mi']]); seg('Time', 'zone', [['utc', 'UTC'], ['local', 'Local']]); seg('Lowest elevation', 'mask', [[5, '5\u00B0'], [10, '10\u00B0'], [15, '15\u00B0'], [20, '20\u00B0']]); seg('Radio region', 'region', AREAS.map(k => [k, k])); if ($('area')) keys($('area'), 'region', AREAS.map(k => [k, k])); const n = el('p', '', 'fine'); refresh.push(() => n.replaceChildren(...regionNote())); box.append(n);
}
const redo = k => { refresh.forEach(f => f()); if (!k || k === 'region') { region(); software(); } if (!k || k === 'paint') heat(); if (!k || k === 'units') { rungY = -1; widths.clear(); } if (!k || k === 'mask') trailAt = 0; slowAt = 0; }; heard.push(redo);
$('set-reset').onclick = () => { for (const k in DEFAULTS) choose(k, DEFAULTS[k], true); try { localStorage.removeItem(KEY); } catch { /* nothing kept */ } redo(); };

/* ---------- public feeds: static files of this site, read only when it is served from the web ---------- */
const founding = $('founding'), foundingButton = $('b-founding');
let foundingNext = 0;
const foundingState = (state, detail) => { foundingButton.dataset.state = state; foundingButton.setAttribute('aria-label', `Founding Receiver: ${detail}`); foundingButton.title = `Founding Receiver · ${detail}`; };
async function measuredFounding() {
  if (!founding || !foundingButton || file || companion || Date.now() < foundingNext) return;
  foundingNext = Date.now() + (founding.open ? 30000 : 60000);
  const note = $('founding-status'), rows = $('founding-bands');
  try {
    const r = await fetch('/api/v1/founding-receiver.json', { credentials: 'omit', cache: 'no-store' });
    if (!r.ok) throw Error();
    const v = await r.json(), now = Date.now(), age = now - Date.parse(v.observed_at);
    if (v.v !== 1 || v.state !== 'measured' || !Number.isFinite(age) || age < -60000 || age >= 600000 || !Array.isArray(v.bands)) throw Error();
    const allowed = new Set(['1930-1990','2110-2180','2200-2290','2320-2345','2400-2484','2496-2690','5745-5825']);
    const b = v.bands.filter(q => allowed.has(q.band_mhz) && Number.isInteger(q.floor_db) && Math.abs(q.floor_db) <= 160 && Number.isFinite(Date.parse(q.observed_at)));
    if (!b.length) throw Error();
    const fresh = age <= 180000, utc = `${v.observed_at.slice(11, 16)} UTC`;
    foundingState(fresh ? 'recent' : 'stale', `${fresh ? 'recent' : 'stale'} measurements at ${utc}`);
    note.textContent = `${fresh ? 'Recent measurement' : 'Stale measurement'} · ${v.observed_at.slice(0, 16).replace('T', ' ')} UTC`;
    rows.replaceChildren(...b.flatMap(q => [el('dt', `${q.band_mhz} MHz`), el('dd', `${q.floor_db} dB · ${q.observed_at.slice(11, 16)} UTC`)]));
  } catch { foundingState('offline', 'no recent measurements'); note.textContent = 'Receiver feed unavailable or offline · no recent measurements.'; rows.replaceChildren(); }
}
const keyPublic = $('k-public'), keyReceived = $('k-rx'), decodedStage = $('decoded-marks'), decodedList = $('decoded-list'), decodedStatus = $('decoded-status');
let decoded = [], decodedNext = 0, decodedSig = '', rxOpen = 0, rxRing = 0, rxUi = [], rxUiAt = 0;
const receiptLive = L.receiptLive;
/* the feed gives only a two-minute expiry bucket, ten minutes after the decode at most: say no more than that */
const heardAgo = s => `in the last ${clamp(ceil((Date.now() - s.expiry + 6e5) / 12e4) * 2, 2, 10)} min`;
const fromHere = s => !L.site ? 'Choose a place to see if it is above you' : s.el >= L.MASK ? `Predicted ${round(s.el / D)}\u00B0 up, ${side(s.az)} of your place` : s.el > 0 ? `Below your ${S.mask}\u00B0 cutoff` : 'Below your horizon';
/* the one way in, for the map, the keyboard and the list alike */
function openReceipt(id, keys) {
  const q = receiptLive() && decoded.find(e => e.id === id && e.expiry > Date.now()); if (!q) return;
  if (founding.open) founding.close(); if (!L.layers.starlink) L.setLayer('starlink', true);
  /* a craft in clear view stays where it is, and so does the camera; only one out of sight, or under the card, is flown to */
  const s = q.orbit, W = innerWidth, small = tight(); if (!s.vis || s.sx < (small || $('sky').hidden ? 20 : 350) || s.sx > W - (small ? 20 : 350) || s.sy < 134 || s.sy > innerHeight - (small ? 64 + min(innerHeight * .44, 390) : 80)) L.focusReceipt(s); else L.select(null);
  rxOpen = id; tipFor = null; tip.classList.remove('on'); panel('card', true); card(true);
  if (keys) document.querySelector('[data-close=card]').focus();
}
function closeReceipt() { if (!rxOpen) return; rxOpen = 0; if (!L.selected) panel('card', false); }
function receiptCard() {
  const s = decoded.find(q => q.id === rxOpen)?.orbit; if (!s || $('card').hidden) return;
  set($('c-kind'), 'Received \u00B7 SIB1 decoded by Founding Receiver'); set($('c-name'), s.name); $('c-sky').hidden = $('c-follow').parentNode.hidden = true;
  const age = (Date.now() - s.epoch) / 36e5; const by = credit(s); data([['Decoded', heardAgo(s), 1], ...(by ? [['Also decoded by', by.who, 1]] : []), ['Shown until', `${new Date(s.expiry).toISOString().slice(11, 16)} UTC`], [L.site ? `From ${L.site.grid}` : 'From your place', !L.site ? 'choose a place' : s.el > 0 ? `${round(s.el / D)}\u00B0 up, ${side(s.az)}` : 'below horizon', 1], ...(L.site ? [['Distance', dist(s.km)]] : []), ['Now over', geoText(L.latOf(s.pos), L.lonOf(s.pos))], ['System', 'Starlink Direct to Cell'], ['NORAD / COSPAR', `${s.id} / 20${s.cospar.slice(0, 2)}-${s.cospar.slice(2)}`], ['Orbit', `${dist(s.alt)}, ${s.incl.toFixed(1)}\u00B0`], ['Speed', rate(s.speed)], ['Elements', `${age < 48 ? round(age) + ' h' : round(age / 24) + ' days'} old`]]);
  set($('c-note'), 'The Founding Receiver decoded this craft; its coordinates are not published. Position, elevation and any line from your place are predicted from public orbits, and do not mean you received it.');
}
L.on('receipt', s => s ? openReceipt(s.id) : closeReceipt());
const validTle = (l, line, id) => {
  if (typeof l !== 'string' || l.length !== 69 || l.slice(0, 2) !== `${line} ` || l.slice(2, 7) !== String(id) || !/^[ -~]+$/.test(l) || !/\d$/.test(l)) return false;
  let check = 0; for (const c of l.slice(0, 68)) check += c === '-' ? 1 : c >= '0' && c <= '9' ? +c : 0;
  return check % 10 === +l[68];
};
function receiptUi(now) {
  const live = receiptLive(), active = decoded.filter(q => q.expiry > now), key = `${live}:` + active.map(q => `${q.id}:${q.expiry}:${q.orbit.name}`).join(',');
  if (rxOpen && !(live && L.layers.starlink && active.some(q => q.id === rxOpen))) closeReceipt();
  if (decodedSig !== key) {
    decodedSig = key;
    set(decodedStatus, live ? active.length ? 'Received recently by the Founding Receiver. View a craft on the live globe.' : 'No recent catalog-matched decodes to show.' : 'Received badges are hidden during time preview. Return to 1× real time to see recent evidence.');
    decodedList.replaceChildren(...(live ? active.map(q => { const b = el('button', `${q.orbit.name} · Received`); b.type = 'button'; b.onclick = e => openReceipt(q.id, !e.detail); return b; }) : []));
  }
}
async function refreshDecoded() {
  if (!decodedStage || file || companion || !L.decodedOrbit || Date.now() < decodedNext) return;
  decodedNext = Date.now() + 18000;
  let next = [];
  try {
    const r = await fetch('/api/v1/founding-decoded.json', { credentials: 'omit', cache: 'no-store' });
    if (!r.ok) throw Error(); const v = await r.json(), now = Date.now();
    if (v.v !== 1 || !Array.isArray(v.events) || !Array.isArray(v.orbits) || v.events.length > 8 || v.orbits.length > 8) throw Error();
    for (const q of v.events) {
      const id = q.catalog_id, expiry = Date.parse(q.expires_at);
      if (q.status !== 'decoded' || !Number.isInteger(id) || id < 10000 || id > 99999 || !(expiry > now && expiry <= now + 600000) || expiry % 120000 || v.events.filter(e => e.catalog_id === id).length !== 1) continue;
      const rows = v.orbits.filter(z => Array.isArray(z) && z.length === 4 && z[0] === 'starlink' && typeof z[1] === 'string' && /^STARLINK-[1-9]\d*$/.test(z[1]) && validTle(z[2], 1, id) && validTle(z[3], 2, id));
      if (rows.length !== 1) continue;
      const orbit = L.decodedOrbit(id, rows[0]); if (!orbit) continue;
      const was = decoded.find(e => e.id === id); orbit.expiry = expiry; orbit.box = was?.orbit.box || null;   /* a refresh must not drop the tag under the pointer */
      next.push({ id, expiry, orbit, mark: was?.mark || rxMark(id, orbit.name) });
    }
  } catch { /* incomplete or unavailable event+orbit is not a receipt */ }
  for (const q of decoded) if (!next.some(e => e.mark === q.mark)) q.mark.e.remove();
  decoded = next; L.setReceipts(next.map(q => q.orbit)); receiptUi(Date.now());
}
/* a halo on the craft and a name tag beside it. The canvas under it does the pointing; the button is there for the keyboard and for screen readers */
function rxMark(id, name) {
  const e = el('button', undefined, 'rx-mark'), tag = el('span'), sub = el('small'); e.type = 'button'; e.hidden = true; e.dataset.catalog = String(id); e.onclick = v => openReceipt(id, !v.detail);
  tag.append(el('b', name), el('em', 'Received'), sub); e.append(tag); decodedStage.append(e); return { e, tag, sub, key: '', say: '', side: 0, w: 0, h: 0 };
}
document.fonts.ready.then(() => { for (const q of decoded) q.mark.key = ''; });
function decodedFrame() {
  if (!decodedStage || !decodedList) return;
  const now = Date.now(), live = receiptLive(); receiptUi(now);
  const W = innerWidth, H = innerHeight, small = tight(), top = W < 700 ? 116 : W <= 1860 ? 124 : 98, left = !small && !$('sky').hidden ? 338 : 8, right = W - (small ? 8 : !$('card').hidden ? 326 : !$('set').hidden ? 380 : 8), rank = q => (document.activeElement === q.mark.e) * 8 + (q.id === rxOpen) * 4 + (q.orbit === L.hover) * 16 + q.orbit.cue;
  if (now - rxUiAt > 500) { rxUiAt = now; rxUi = ['zoom', 'time', 'credit', 'focus', 'sky', 'card', 'set'].map(k => $(k).getBoundingClientRect()).filter(q => q.width).map(q => [q.x, q.y, q.width, q.height]); }
  const boxes = body.classList.contains('has-panel') && small ? [] : [...rxUi], halos = [], ordered = [...decoded].sort((a, b) => rank(b) - rank(a) || (b.orbit.el || 0) - (a.orbit.el || 0)); let tags = W < 700 ? 3 : 5; const R = round(lerp(W < 700 ? 19 : 24, 12, clamp((L.view.alt - 1.4) / 2.4, 0, 1))), g = R + 9; if (R !== rxRing) { rxRing = R; decodedStage.style.setProperty('--r', `${R}px`); }
  const seen = ordered.filter(q => { const s = q.orbit, v = live && s.vis && now < q.expiry && s.sx > left && s.sx < right && s.sy > top && s.sy < H - 64; s.box = null; if (q.mark.e.hidden === v) q.mark.e.hidden = !v; if (v) halos.push([s.sx - R, s.sy - R, 2 * R, 2 * R]); return v; });
  const lead = seen.filter(q => q.orbit.cue).sort((a, b) => b.orbit.el - a.orbit.el)[0];   /* by elevation alone: pointing at a tag must never reword or move it */
  for (const q of seen) {
    const s = q.orbit, m = q.mark, x = s.sx, y = s.sy;
    /* the tag of the highest craft with a line says in words what the line is, the others give the elevation only */
    const wordy = q === lead, text = !s.cue ? '' : wordy ? `Line: predicted from your place, ${round(s.el / D)}\u00B0 ${side(s.az)}` : `Predicted ${round(s.el / D)}\u00B0 ${side(s.az)} \u00B7 ${dist(s.km)}`;
    const key = `${text}|${wordy}`; if (m.key !== key) { m.key = key; set(m.sub, text); set(m.tag.children[1], wordy && !small ? 'Received by Founding Receiver' : 'Received'); m.w = m.tag.offsetWidth; m.h = m.tag.offsetHeight; }
    const say = `${s.name}, received: decoded by the Founding Receiver ${heardAgo(s)}. ${fromHere(s)}. Show details`; if (m.say !== say) m.e.setAttribute('aria-label', m.say = say);
    m.e.classList.toggle('cue', s.cue); m.e.classList.toggle('back', !!focus && !s.named?.spot && s !== L.hover && q.id !== rxOpen); m.e.classList.toggle('hot', s === L.hover || q.id === rxOpen); m.e.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`;
    const over = clamp(-m.w / 2, left - x, max(left, right - m.w) - x), spots = [[g, -m.h / 2], [-g - m.w, -m.h / 2], [over, -m.h - g], [over, g], [g - 6, -m.h - 14], [g - 6, 14], [6 - g - m.w, -m.h - 14], [6 - g - m.w, 14]], fits = (i, taken) => { const X = x + spots[i][0], Y = y + spots[i][1]; return X >= left - 1 && X + m.w <= right + 1 && Y >= top && Y + m.h <= H - 58 && !taken.some(b => X < b[0] + b[2] + 4 && b[0] < X + m.w + 4 && Y < b[1] + b[3] + 4 && b[1] < Y + m.h + 4); };
    /* the most important tag may cover another halo rather than stay away */
    const order = [m.side, 0, 1, 2, 3, 4, 5, 6, 7], free = tags > 0 ? order.find(i => fits(i, s === L.hover ? boxes : [...boxes, ...halos])) : undefined, at = free ?? (m === seen[0].mark ? order.find(i => fits(i, boxes)) : undefined);
    m.tag.style.visibility = at === undefined ? 'hidden' : ''; if (at === undefined) continue;
    tags--; m.side = at; m.tag.style.transform = `translate(${spots[at][0].toFixed(1)}px,${spots[at][1].toFixed(1)}px)`; boxes.push(s.box = [x + spots[at][0], y + spots[at][1], m.w, m.h]);
  }
  const n = decoded.filter(q => q.orbit.up).length, any = live && L.layers.starlink && decoded.some(q => q.expiry > now), named = L.publicCraft.length > 0;
  if (keyPublic.hidden === named) keyPublic.hidden = !named; if (keyReceived.hidden === any) keyReceived.hidden = !any;
  if (any) set(keyReceived.lastElementChild, `decoded by the Founding Receiver, not by you. ${n ? `${n} above ${S.mask}\u00B0 here now, with a predicted green line.` : `None is above ${S.mask}\u00B0 here now.`}`);
}
if ($('b-founding')) $('b-founding').onclick = () => { show('founding'); measuredFounding(); refreshDecoded(); };
if ($('b-join')) $('b-join').onclick = () => show('join');
/* ---------- public stations: what single operators chose to show ---------- */
const individuals = $('individual'), individualMore = $('individual-more'), individualNewest = $('individual-newest');
let individualEpoch = 0, individualCursor = null, individualPage = null, individualRows = [], individualAsk = 0, individualNext = 0, individualBusy = false, individualFault = false, individualKey = '', individualCards = [], individualAt = null, reception = { rows: new Map(), whole: false }, individualView = 'cards', order = { by: '', up: false };
/* The page flies a sample of the fleet. A craft that a station reports joins it with the orbit from the same answer, once somebody asks to see it */
let fleet = SEED.tle.rows; const joined = new Map(), satnum = r => +r[2].slice(2, 7), crew = () => { const have = new Set(fleet.map(satnum)); return [...fleet, ...[...joined.values()].filter(r => !have.has(satnum(r)))]; };
function showCraft(c, keyboard) {
  if (!L.sats.some(s => s.id === c.id)) { joined.set(c.id, c.orbit); if (joined.size > 8) joined.delete(joined.keys().next().value); L.load(crew()); }
  individuals.close(); requestAnimationFrame(() => { const s = L.sats.find(q => q.id === c.id); if (!s) return; pickFound(s); if (keyboard) document.querySelector('[data-close=card]').focus(); });   /* one frame later, when the engine knows where it is */
}
function craftChip(c, from) {
  const sure = L.sats.some(s => s.id === c.id) || c.orbit, b = el(sure ? 'button' : 'span', undefined, 'craft'); b.append(svg('g-starlink'), el('b', c.name));
  if (sure) { b.type = 'button'; b.dataset.key = `${from}|${c.id}`; b.title = `Show ${c.name} on the globe`; b.append(el('span', ', show on the globe', 'sr')); b.onclick = e => showCraft(c, !e.detail); } return b;
}
const cell = (q, from) => { const e = el(q.grid ? 'button' : 'span', q.grid || q.id.slice(0, 8), q.grid ? 'cell' : 'cell none'); e.title = q.grid ? `Show ${q.grid} on the globe. A coarse reporting cell, 2\u00B0 \u00D7 1\u00B0, not a receiver position` : 'A station that shows no cell'; e.append(el('span', q.grid ? ' reporting cell, show on the globe' : ', a station without a cell', 'sr')); if (q.grid) { e.type = 'button'; e.dataset.key = `${from}|${q.id}`; e.onclick = v => focusStation(q.grid, q, !v.detail); } return e; };
/* ---------- a station in focus: the camera takes in its cell and every craft that it decoded, those stand out, and a bar says whose they are ---------- */
let focus = null; const plural = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`, about10 = n => `${n ? '\u2248' : ''}${n}`;
/* q: one station. Without it the cell has several, and all of them are meant */
function focusStation(grid, q, keyboard) {
  individuals.close(); closeReceipt(); if (!receiptLive()) L.setWarp(1); for (const k of ['ground', 'starlink']) if (!L.layers[k]) L.setLayer(k, true);
  for (const k of tight() || innerWidth < 1240 ? ['sky', 'card', 'set'] : ['set']) $(k).hidden = true; if (tight() && open) dock(false);   /* they would lie over it */
  focus = { grid, q, later: !!q && !newest.rows.some(r => r.id === q.id) }; L.setPublicStations(onGlobe()); showFocus(); room(); beside() ? L.focusCell(grid, -24, 134) : upright() ? L.focusCell(grid, inBar() + $('time').offsetHeight + 9, 14) : L.focusCell(grid, inBar(), $('sky').hidden ? 0 : 330); if (keyboard) $('f-card').focus();
}
/* the globe shows the first page of the list. A station from a later page joins it while it is in focus. One that was on the first page and is no longer there has left, or was taken back */
const onGlobe = () => { if (focus?.later && newest.rows.some(r => r.id === focus.q.id)) focus.later = false; return focus?.later ? [...newest.rows, focus.q] : newest.rows; };
function showFocus() {
  const now = Date.now(), all = focus ? onGlobe().filter(q => q.grid === focus.grid && now < q.until && (!focus.q || q.id === focus.q.id)) : []; if (!all.length) focus = null;   /* its fifteen minutes are over, or it was taken back */
  const craft = new Set(all.flatMap(q => q.craft.filter(c => c.until > now).map(c => c.id))), sum = k => all.reduce((n, q) => n + q[k], 0), off = !focus || L.clock.warp !== 1, bar = $('focus'); L.spotlight(focus?.grid, craft); box.classList.toggle('focused', !!focus);
  if (focus) {
    set($('f-cell'), focus.grid); set($('f-name'), all.length > 1 ? `${all.length} stations` : `Station ${all[0].id.slice(0, 8)}\u2026`); const tags = [...new Set(all.flatMap(q => q.hardware))]; if ($('f-hw').textContent !== tags.join('')) $('f-hw').replaceChildren(...badges(tags));
    set($('f-sum'), `${about10(sum('dwells'))} scans \u00B7 ${about10(sum('detections'))} detections \u00B7 ${craft.size ? `${plural(craft.size, 'satellite')} decoded` : 'no satellite named'}`); set($('f-when'), span(max(...all.map(q => q.close))));
  }
  if (bar.hidden !== off) { bar.hidden = off; room(); }
}
const unfocus = () => { focus = null; L.setPublicStations(newest.rows); showFocus(); };
$('f-clear').onclick = () => { unfocus(); $('space').focus({ preventScroll: true }); }; $('f-card').onclick = () => openIndividuals(focus, 'cards'); $('f-compare').onclick = () => openIndividuals(focus, 'compare');
L.on('leave', () => { if (focus && !rxOpen && $('set').hidden && !body.classList.contains('cinema')) unfocus(); });   /* Escape, with no craft chosen and nothing else to close */
L.on('public', s => s.k === 'cell' ? focusStation(s.name, s.stations.length === 1 ? s.stations[0] : null) : showCraft({ id: s.id, orbit: s.row }));
/* what a station is made of. Only an ESP32-C6 can share today: the observatory refuses every other board (member_sender.py). A report that names its own parts is taken at its word, and nothing is guessed */
const PARTS = new Map([['esp32-c6', 'ESP32-C6'], ['esp32-s3', 'ESP32-S3'], ['esp32', 'ESP32'], ['antenna-external', 'External antenna'], ['antenna-ceramic', 'Ceramic antenna'], ['reflector', 'Reflector'], ['lna', 'LNA'], ['rtlsdr', 'RTL-SDR'], ['flipper', 'Flipper Zero']]);   /* the words of collector/schema.py */
const hardwareOf = v => { const own = Array.isArray(v) ? v.filter(t => typeof t === 'string' && /^[A-Za-z0-9][A-Za-z0-9 .+_-]{0,23}$/.test(t)).map(t => PARTS.get(t.toLowerCase()) || t) : []; return own.length ? [...new Set(own)].slice(0, 6) : ['ESP32-C6']; };
const badges = all => all.map(t => el('i', t, 'hw'));
/* the same spacecraft, named by two or more of the stations in view for the same ten-minute window. Cards of two windows can be there at once, and those are two passes of it, or two ends of one */
function together(rows) {
  const by = new Map(); for (const q of rows) for (const c of q.now) { const key = `${q.close} ${c.id}`, k = by.get(key) || { c, all: [] }; k.all.push({ q }); by.set(key, k); }
  return [...by.values()].filter(k => k.all.length > 1).sort((a, b) => b.all.length - a.all.length || a.c.name.localeCompare(b.c.name, 'en', { numeric: true }));
}
/* one craft over its stations. A symbol, not their geometry */
function fan(n) {
  const k = min(n, 6), gap = min(20, 46 / max(1, k - 1)); let rays = 'M4 35Q30 27 56 35', dots = 'M26.6 8a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0M18.5 6.3h6v3.4h-6zM35.5 6.3h6v3.4h-6z';
  for (let i = 0; i < k; i++) { const x = 30 + (i - (k - 1) / 2) * gap, y = (31 + ((x - 30) / 26) ** 2 * 4).toFixed(1); rays += `M30 8L${x.toFixed(1)} ${y}`; dots += `M${(x - 1.9).toFixed(1)} ${y}a1.9 1.9 0 1 0 3.8 0a1.9 1.9 0 1 0-3.8 0`; }
  const s = shape('svg', { viewBox: '0 0 60 40', class: 'fan', 'aria-hidden': 'true' }); s.append(shape('path', { d: rays }), shape('path', { d: dots, class: 'f' })); return s;
}
const hhmm = t => new Date(t).toISOString().slice(11, 16), range = t => `${hhmm(t - 6e5)}\u2013\u2060${hhmm(t)}`, span = t => `${range(t)}\u00A0UTC`;
/* how well a station receives, by its own medians over the last six whole 4-hour blocks, which begin and end at the same time of day. The label of the highest band carries one mark a block, one pixel a decibel from that median; a block without a value keeps its place */
const ANTENNA = 'Antenna signal-strength indicator (whole dB excess in nearby cellular bands), not a calibrated antenna gain or binary connection check';
function receptionStrip(r) {
  const box = el('div', undefined, 'reception'), head = el('p'), sky = el('dl'), rest = el('p'), from = hhmm(Date.parse(r.blocks_from)), dB = v => v === null ? '\u2014' : `${num(v)} dB`;
  const say = (text, title, cls) => { const e = el('span', text, cls); e.title = title; rest.append(e); };
  head.append(el('b', 'Reception'), el('span', `24 h to ${from} UTC`)); box.append(head);
  if (r.bands_db.some(v => v !== null)) {
    sky.title = 'Median signal to noise of decoded satellites, distance taken out, by elevation seen from the middle of the reporting cell. \u2014 stands for fewer than 12 decodes'; box.append(sky);
    sky.append(...r.bands_db.map((v, i) => { const e = el('div'); e.append(el('dt', ['5\u201320\u00B0', '20\u201345\u00B0', '\u226545\u00B0'][i]), el('dd', dB(v), v === null ? 'nil' : '')); return e; }));
    if (r.high_db.some(v => v !== null)) {
      const s = shape('svg', { viewBox: '0 0 40 16', class: 'blocks', role: 'img' }), title = shape('title'); title.textContent = `The same above 45\u00B0 in each 4-hour block from ${from} UTC: ${r.high_db.map(dB).join(', ')}`;
      s.append(title, shape('path', { d: r.high_db.map((_, i) => `M${7 * i} 15.5h5`).join('') }), shape('path', { class: 'v', d: r.high_db.map((v, i) => v === null ? '' : `M${7 * i} ${clamp(6 + r.bands_db[2] - v, 1, 12)}h5`).join('') })); sky.lastChild.firstChild.append(s);
    }
  }
  if (r.sib1_per_dwell !== null) say(`${num(r.sib1_per_dwell, 1)} SIB1/dwell`, 'Decoded satellite broadcasts (SIB1) per scan');
  if (r.ant_db !== null) say(`${num(r.ant_db)} dB ant`, ANTENNA);
  say(r.clock_ok ? 'Clock cal' : 'Clock uncal', r.clock_ok ? 'Crystal error measured on a cell tower or set by the operator' : 'Crystal error not measured yet', r.clock_ok ? '' : 'off');
  if (r.floor_deg !== null) say(`Floor ${r.floor_deg}\u00B0`, 'Horizon floor: the lowest band with enough decodes begins here');
  box.append(rest); return box;
}
function stationCard(q) {
  const card = el('article', undefined, 'station'), top = el('header'), name = el('h3', 'Station '), when = el('p', undefined, 'when'), time = el('time', span(q.close)), left = el('span'), counts = el('p', undefined, 'counts'), heard = el('div', undefined, 'heard');
  name.append(el('b', q.id.slice(0, 8)), el('i', q.id.slice(8))); name.title = q.label; top.append(el('i', undefined, 'dot'), name); if (q.grid) top.append(cell(q, 'card')); card.classList.toggle('at', isAt(q));
  time.dateTime = new Date(q.close).toISOString(); time.title = `Ten-minute window that ended ${time.dateTime.slice(0, 16).replace('T', ' ')} UTC`; when.append(time, left);
  for (const [v, unit] of [[q.dwells, 'scans'], [q.detections, 'detections']]) { const e = el('span', undefined, v ? '' : 'nil'); e.append(el('b', about10(v)), ` ${unit}`); counts.append(e); } counts.append(...badges(q.hardware));
  heard.append(...(q.now.length ? q.now.map(c => craftChip(c, q.id)) : [el('span', 'No satellite named right now', 'quiet')])); card.append(top, when, counts, ...(q.rx ? [receptionStrip(q.rx)] : q.wait ? [el('p', q.wait, 'quiet')] : []), heard); individualCards.push({ q, card, left }); return card;
}
/* only words and bars move between two answers, so a chip keeps the focus and the pointer */
function ageIndividuals(now) { for (const { q, card, left } of individualCards) { const late = now - q.close > 66e4; set(left, `${late ? 'next one overdue, ' : ''}expires in ${short(q.until - now)}`); card.classList.toggle('late', late); card.style.setProperty('--left', clamp((q.until - now) / 9e5, 0, 1).toFixed(3)); } }
/* the station or cell that somebody came from */
const isAt = q => !!individualAt && q.grid === individualAt.grid && (!individualAt.q || q.id === individualAt.q.id);
/* ---------- side by side ---------- */
/* head, what it sorts by, what it is. up: the first press puts the lowest on top. best: the highest value of a column is marked, where higher really is better */
const dB = (q, i) => q.rx?.bands_db[i], BANDS = ['5\u201320\u00B0', '20\u201345\u00B0', '\u226545\u00B0'], COLUMNS = [
  { head: 'Station', of: q => q.id, up: true, say: 'The random label of a station' }, { head: 'Cell', of: q => q.grid, up: true, say: 'The coarse reporting cell, 2\u00B0 \u00D7 1\u00B0' }, { head: 'HW', of: q => q.hardware.join(' '), up: true, say: 'Hardware' },
  { head: 'Scans', of: q => q.dwells, say: 'Scans in the ten-minute window, rounded' }, { head: 'Det.', of: q => q.detections, say: 'Detections in the ten-minute window, rounded' },
  { head: 'SIB1/dwell', of: q => q.rx?.sib1_per_dwell, best: true, say: 'Decoded satellite broadcasts (SIB1) per scan' }, ...BANDS.map((b, i) => ({ head: `${b} dB`, of: q => dB(q, i), best: true, say: `Median signal to noise of decoded satellites at ${b} elevation, distance taken out` })),
  { head: 'Ant dB', of: q => q.rx?.ant_db, say: ANTENNA }, { head: 'Floor\u00B0', of: q => q.rx?.floor_deg, up: true, say: 'Horizon floor: the lowest band with enough decodes begins here' },
  { head: 'Clock', of: q => q.mine ? +q.mine.clock_ok : null, say: 'Whether the crystal error is known, measured on a cell tower or set by the operator' }, { head: 'Decoded', of: q => q.now.length, say: 'Satellites named in the ten-minute window' }];
/* what nobody has measured yet goes to the end, whichever way a column is sorted */
function sorted(rows) {
  const c = COLUMNS.find(c => c.head === order.by), k = order.up ? 1 : -1; return [...rows].sort((a, b) => { if (c) { const x = c.of(a) ?? null, y = c.of(b) ?? null; if (x !== y) return x === null ? 1 : y === null ? -1 : x < y ? -k : k; } return b.close - a.close || (dB(b, 2) ?? -99) - (dB(a, 2) ?? -99) || (a.id < b.id ? -1 : 1); });
}
function comparison(rows) {
  const box = el('div', undefined, 'table'), table = el('table'), top = el('tr'), body = el('tbody'), head = el('thead'), all = rows.flatMap(q => [0, 1, 2].map(i => dB(q, i))).filter(Number.isFinite), wide = max(10, max(...all) - min(...all)), from = (max(...all) + min(...all) - wide) / 2;
  const best = COLUMNS.map(c => { const v = c.best ? rows.map(c.of).filter(Number.isFinite) : []; return v.length > 1 && max(...v) > min(...v) ? max(...v) : null; });
  for (const c of COLUMNS) { const th = el('th'), b = el('button', c.head), on = order.by === c.head; th.scope = 'col'; th.setAttribute('aria-sort', on ? order.up ? 'ascending' : 'descending' : 'none'); b.type = 'button'; b.title = c.say; b.dataset.key = `by|${c.head}`; b.onclick = () => { order = { by: c.head, up: on ? !order.up : !!c.up }; drawIndividuals(); }; th.append(b); top.append(th); }
  for (const q of sorted(rows)) {
    const tr = el('tr'), name = el('th'), put = (v, cls) => { const d = el('td', undefined, cls); d.append(v ?? '\u2014'); if (v === null || v === undefined) d.className = 'nil'; tr.append(d); return d; }; name.scope = 'row'; name.title = q.label; const when = el('small', range(q.close)); when.append(el('i', ' UTC')); name.append(el('b', `${q.id.slice(0, 8)}\u2026`), when); tr.append(name); tr.classList.toggle('at', isAt(q)); tr.dataset.id = q.id;
    q.grid ? put(cell(q, 'row')) : put('not shared', 'word'); const hw = el('span', undefined, 'tags'); hw.append(...badges(q.hardware)); put(hw); put(about10(q.dwells)); put(about10(q.detections));
    if (q.rx) COLUMNS.slice(5, 11).forEach((c, i) => { const v = c.of(q), d = put(v === null ? null : i ? `${num(v)}${i === 5 ? '\u00B0' : ''}` : num(v, 1), v === best[i + 5] && v !== null ? 'best' : ''); if (v === null) d.title = i && i < 4 ? 'Fewer than 12 decodes' : 'Not measured'; else if (i && i < 4) { const at = el('i', undefined, 'scale'); at.style.setProperty('--at', `${((v - from) / wide * 100).toFixed(0)}%`); d.append(at); } });
    else { const d = put(!q.grid ? 'Needs a shared cell' : q.mine ? '1st 4h block pending' : reception.whole ? 'Needs v1.6.0 or newer' : reception.asked ? 'Not loaded' : 'Loading\u2026', 'word wait'); d.colSpan = 6; if (q.wait) d.title = q.wait; }
    put(q.mine ? q.mine.clock_ok ? 'cal.' : 'uncal.' : null, q.mine?.clock_ok ? 'word' : 'word off'); put(String(q.now.length)).title = q.now.map(c => c.name).join(', '); body.append(tr);
  }
  const said = el('caption', 'Public stations side by side. A press on a column head sorts by it', 'sr'); head.append(top); table.append(said, head, body); box.append(table); box.tabIndex = 0; box.setAttribute('role', 'region'); box.setAttribute('aria-label', 'Comparison of stations, scrolls sideways'); return box;
}
function noStations() {
  const box = el('div', undefined, 'empty'), row = el('div', undefined, 'row'), join = el('button', 'Share your station', 'solid'), own = el('button', 'Founding Receiver', 'ghost'); join.onclick = () => show('join'); own.onclick = () => $('b-founding').click(); row.append(join, own);
  box.append(svg('i-ear'), el('b', individualFault ? 'The station list did not load' : 'No public station is reporting right now'), el('p', individualFault ? 'This page asks again every 30 seconds.' : 'A station appears after its first complete ten-minute window, and leaves 15 minutes after its last one.'), row); return box;
}
function drawIndividuals() {
  const now = Date.now(), rows = individualRows.filter(q => now < q.until), list = $('individual-list'); for (const q of rows) {
    const r = reception.rows.get(q.label), mine = r?.grid === q.grid ? r : null; q.mine = mine; q.now = q.craft.filter(c => c.until > now); q.rx = mine && [mine.sib1_per_dwell, mine.ant_db, ...mine.bands_db].some(v => v !== null) ? mine : null;   /* a card that stops showing its cell loses the numbers with it */
    /* no numbers yet: before its first whole block, or from software that sends none. If the file did not load, nothing is known and nothing is said */
    q.wait = q.grid && !q.rx && (mine || !r && reception.whole) ? `Reception metrics appear after the first complete 4-hour UTC block${mine ? '' : ' (v1.6.0 or newer)'}` : '';
  }
  const side = individualView === 'compare' && rows.length > 0, key = JSON.stringify([individualFault, side, order, rows.map(q => [q.id, q.close, q.dwells, q.detections, q.grid, q.hardware, q.mine, q.wait, q.now.map(c => [c.id, c.name])]), side && !!reception.asked]);
  if (key !== individualKey) {
    const on = document.activeElement, inside = on?.closest?.('#individual-list, #individual-copass'), held = on?.dataset?.key, both = together(rows), x = list.querySelector('.table')?.scrollLeft; individualKey = key; individualCards = [];
    list.replaceChildren(...(side ? [comparison(rows)] : rows.length ? rows.map(stationCard) : [noStations()])); if (side && x) list.firstChild.scrollLeft = x;
    individuals.classList.toggle('broad', side); (side ? $('compare-key') : list.parentNode.querySelector('.views')).after($('individual-copass')); $('compare-key').hidden = !side; $('individual-view').hidden = !rows.length; for (const b of $('individual-view').children) b.setAttribute('aria-pressed', b.dataset.v === individualView);
    $('individual-copass').hidden = !both.length; $('copass-list').replaceChildren(...both.slice(0, 6).map(({ c, all }) => {
      const li = el('li'), text = el('div'), who = el('p', undefined, 'who');
      for (const { q } of all.slice(0, 8)) who.append(cell(q, 'both')); if (all.length > 8) who.append(el('span', `and ${all.length - 8} more`));
      text.append(craftChip(c, ''), el('strong', `${all.length} stations`), el('span', span(all[0].q.close)), who); li.append(fan(all.length), text); return li; }), ...(both.length > 6 ? [el('li', `and ${both.length - 6} more spacecraft`, 'fine')] : []));
    const state = $('individual-status'), words = rows.length ? `${rows.length} ${rows.length === 1 ? 'station' : 'stations'} ${individualCursor || individualPage ? 'on this page ' : ''}reported in the last 15 minutes.` : individualFault ? 'Public station readings are temporarily unavailable.' : 'No recent public station readings.', more = both.length ? ` ${both[0].c.name} was decoded by ${both[0].all.length} of them.` : '';
    if (state.textContent !== words + more) state.replaceChildren(words, el('span', more, 'sr')); state.classList.toggle('sr', !rows.length);   /* the banner and the empty box say the rest to the eye */
    if (inside) (held && individuals.querySelector(`[data-key="${held}"]`) || $('individual-title')).focus({ preventScroll: true });
  }
  ageIndividuals(now); individualMore.hidden = !individualPage; individualNewest.hidden = !individualCursor; $('individual-key').hidden = !rows.length;
}
/* one page of the list, checked row by row */
async function stationPage(cursor) {
  const response = await fetch(cursor ? `/api/v1/individual-stations/${cursor}.json` : '/api/v1/individual-stations.json', {credentials:'omit', cache:'no-store', redirect:'error', signal:AbortSignal.timeout(5000)});
  if (!response.ok) throw Error();
  const data = await response.json(), now = Date.now();
  if (data.v !== 1 || !Array.isArray(data.stations) || data.stations.length > 64 || !Array.isArray(data.orbits) || data.orbits.length > 64 * 32) throw Error();
  const orbits = new Map(data.orbits.filter(r => Array.isArray(r) && /^STARLINK-[1-9]\d*$/.test(r[1]) && typeof r[2] === 'string' && /^\d{5}$/.test(r[2].slice(2,7))).map(r => [satnum(r), r]));
  const safe = (q, i, all) => {
    const close = Date.parse(q?.sample_window), until = Date.parse(q?.expires_at);
    return /^Station [0-9a-f]{24}$/.test(q?.label) && all.findIndex(o => o?.label === q.label) === i && close <= now && until > now && until === close + 900000 && Number.isInteger(q.dwells) && q.dwells >= 5 && q.dwells <= 1000 && Number.isInteger(q.detections) && q.detections >= 0 && q.detections <= 1000 && Array.isArray(q.decoded) && q.decoded.length <= 32;
  };
  return { fault: false, page: typeof data.next === 'string' && /^[0-9]{10}-[0-9a-f]{24}$/.test(data.next) ? data.next : null, rows: data.stations.filter(safe).map(q => {
    const close = Date.parse(q.sample_window), until = Date.parse(q.expires_at);
    /* a craft may leave before its card, never after it */
    return {label:q.label, id:q.label.slice(8), close, until, dwells:q.dwells, detections:q.detections, hardware:hardwareOf(q.hardware), grid:/^[A-R]{2}\d{2}$/.test(q.grid) ? q.grid : null,
      craft:q.decoded.filter((c, i, all) => orbits.has(c?.catalog_id) && all.findIndex(o => o?.catalog_id === c.catalog_id) === i && Date.parse(c.expires_at) > close && Date.parse(c.expires_at) <= until).map(c => { const r = orbits.get(c.catalog_id); return {id:c.catalog_id, name:r[1], until:Date.parse(c.expires_at), orbit:r[0] === 'starlink' && validTle(r[2], 1, c.catalog_id) && validTle(r[3], 2, c.catalog_id) ? r : null}; })};
  }) };
}
/* The first page is one answer for two readers, the globe and the list. Whoever asks while it is on its way gets the same one, and the next request starts 30 s after the last one started. If it fails, what is there stays: every row carries its own end */
let newest = { rows: [], page: null, fault: false }, newestAt = -9e9, reading = null;
function readStations() {
  if (reading || Date.now() - newestAt < 30000) return reading || Promise.resolve();
  newestAt = Date.now(); return reading = stationPage(null).catch(() => ({ ...newest, fault: true })).then(p => { newest = p; reading = null; L.setPublicStations(onGlobe()); showFocus(); });
}
/* turned: a person asked for another page. That replaces a request on its way, the refresh waits for its end */
async function loadIndividuals(cursor, turned) {
  if (file || companion) return;
  const mine = ++individualAsk, epoch = individualEpoch, began = Date.now(); individualCursor = cursor; individualBusy = true;
  const p = cursor ? await stationPage(cursor).catch(() => ({ rows: [], page: null, fault: true })) : (await readStations(), newest);
  if (mine !== individualAsk || epoch !== individualEpoch) return;
  individualBusy = false; individualNext = (cursor ? began : newestAt) + 30000; individualRows = p.rows; individualPage = p.page; individualFault = p.fault; drawIndividuals();
  if (turned) { individuals.scrollTop = 0; $('individual-title').focus({ preventScroll: true }); }
}
/* the reception of the stations that show a cell. No number moves between two block ends, so one look each time the list opens is enough. Without an answer the cards do without */
async function loadReception() {
  if (file || companion) return;
  const epoch = individualEpoch, rows = new Map(); let done = false; const upTo = (v, top) => v === null || Number.isFinite(v) && v >= 0 && v <= top, whole = (v, n) => Array.isArray(v) && v.length === n && v.every(b => b === null || Number.isInteger(b) && abs(b) <= 40);
  const safe = q => /^Station [0-9a-f]{24}$/.test(q?.label) && /^[A-R]{2}\d{2}$/.test(q.grid) && whole(q.bands_db, 3) && whole(q.high_db, 6) && upTo(q.sib1_per_dwell, 64) && upTo(q.ant_db, 60) && [5, 20, 45, null].includes(q.floor_deg) && typeof q.clock_ok === 'boolean' && Date.parse(q.blocks_from) % 144e5 === 0;
  try {
    for (let page = '', n = 0; !done && n < 3 && epoch === individualEpoch; n++) {
      const response = await fetch(`/api/v1/sensitivity${page}.json`, {credentials:'omit', cache:'no-store', redirect:'error', signal:AbortSignal.timeout(5000)});
      if (!response.ok) break;
      const data = await response.json();
      if (data.v !== 1 || String(data.bands_deg) !== '5,20,20,45,45,90' || data.block_seconds !== 14400 || !Array.isArray(data.stations)) break;
      for (const q of data.stations) if (safe(q)) rows.set(q.label, q);
      page = `/${data.next}`; done = !/^\d{10}-[0-9a-f]{24}$/.test(data.next);
    }
  } catch { /* the pages before it still count */ }
  if (epoch === individualEpoch) { reception = { rows, whole: done, asked: true }; if (individualKey) drawIndividuals(); }
}
function clearIndividuals() { individualEpoch++; individualBusy = false; individualAt = null; order = { by: '', up: false }; reception = { rows: new Map(), whole: false }; individualRows = []; individualCards = []; individualKey = ''; individualFault = false; individualCursor = individualPage = null; $('individual-status').classList.remove('sr'); individualMore.hidden = individualNewest.hidden = $('individual-copass').hidden = $('individual-key').hidden = $('compare-key').hidden = $('individual-view').hidden = true; individuals.classList.remove('broad'); $('individual-list').replaceChildren(); $('copass-list').replaceChildren(); }
/* at: the station or cell that somebody came from, its card or row comes into view */
function openIndividuals(at, view) {
  if (view) individualView = view; if (individuals.open) { show('individual'); if (individualKey) drawIndividuals(); return; }
  clearIndividuals(); individualAt = at; if (newest.fault && !reading) newestAt = -9e9; set($('individual-status'), file || companion ? 'Public stations are shown on ListenToSpace.com.' : 'Checking for public stations…');
  show('individual'); loadIndividuals(null).then(() => $('individual-list').querySelector('.at')?.scrollIntoView({ block: 'nearest' })); loadReception();
}
$('b-individual').onclick = () => openIndividuals(null); $('individual-view').onclick = e => { const v = e.target.dataset?.v; if (v) { individualView = v; drawIndividuals(); } };
individualMore.onclick = () => { if (individualPage) loadIndividuals(individualPage, true); };
individualNewest.onclick = () => loadIndividuals(null, true);
individuals.addEventListener('close', () => { if (!individuals.open) clearIndividuals(); });   /* the event comes a frame late, the list may be open again by then */

let wx = SEED.wx; const space = stale => { set($('wx'), `Kp ${wx.kp}, F10.7 ${wx.flux} sfu`); set($('a-wx'), `NOAA SWPC: planetary Kp ${wx.kp} (${wx.kt.slice(0, 16).replace('T', ' ')} UTC), solar flux ${wx.flux} sfu${stale ? ', bundled values' : ''}.`); }, about = () => { const e = L.sats.map(s => s.epoch), age = (Date.now() - max(...e)) / 36e5; set($('a-tle'), `${L.sats.length} craft, ${L.source}, newest ${age < 48 ? round(age) + ' h' : round(age / 24) + ' days'} old`); set($('a-pick'), `${L.sats.filter(s => s.k === 'starlink').length} Direct to Cell Starlinks, ${L.sats.filter(s => s.k !== 'starlink').length} others`); set($('s-pick'), String(L.sats.length)); set($('s-d2c'), String(L.sats.filter(s => s.k === 'starlink').length)); const ground = L.posts.length ? 'Coarse areas with reports from at least five opt-in contributors in the latest closed UTC hour. These are reporting areas, not reception ranges.' : 'No anonymous network areas have been published. Founding Receiver measurements are separate and carry no coordinates.', n = L.publicCells.length, own = n ? ' A cyan beacon marks the coarse cell that a public station reports, not its place. Its lines lead to the Starlinks decoded there in the last ten-minute window.' : ''; set($('a-ground'), ground + own); set(pills.ground.lastElementChild, L.posts.length ? 'Network areas' : n ? `Network (${n} ${n > 1 ? 'cells' : 'cell'})` : 'Network (none)'); pills.ground.title = ground + own; }; space(true); L.on('fleet', about); L.on('cells', about); about();
if (!file && !companion) {
  /* orbits and space weather, every quarter of an hour while the page is in view, and as soon as it comes into view if it was opened in the background. hourly_analytics.py on the server counts open pages by their requests for tles.json */
  let orbitsNext = 0; const feed = async n => { const r = await fetch(`/api/v1/${n}.json`, { credentials: 'omit' }); if (!r.ok) throw Error(r.status); return r.json(); }, slowly = () => { if (document.hidden || Date.now() < orbitsNext) return; orbitsNext = Date.now() + 89e4; feed('tles').then(v => { fleet = v.rows; L.load(crew(), 'from CelesTrak'); }).catch(() => {}); feed('spaceweather').then(v => { wx = v; space(false); }).catch(() => {}); }; slowly(); measuredFounding(); refreshDecoded(); readStations(); setInterval(slowly, 9e5); document.addEventListener('visibilitychange', slowly);
  // Anonymous snapshots have their own cadence; do not fetch them on the Founding freshness cycle.
  let nextSnapshot = 0, shownHour = '';
  const utcHour = () => new Date(Date.now()).toISOString().slice(0, 13) + 'Z';
  async function snapshot() {
    let rows = [];
    try {
      const s = await feed('snapshot');
      if (s.v === 1 && !s.gap && s.as_of_hour === utcHour() && Array.isArray(s.cells)
          && s.cells.every(c => Array.isArray(c) && c.length === 2 && typeof c[0] === 'string' && /^[A-R]{2}\d{2}$/.test(c[0]) && Number.isFinite(c[1]) && c[1] >= 0)) {
        rows = s.cells; shownHour = s.as_of_hour;
      }
    } catch { /* An unavailable snapshot leaves no station markers. */ }
    if (rows.length !== L.posts.length || rows.some(([name, value], i) => L.posts[i].name !== name || L.posts[i].value !== value)) L.stations(rows);
  }
  const cells = () => {
    if (!document.hidden) {
      if (L.posts.length && shownHour !== utcHour()) L.stations([]);
      if (Date.now() >= nextSnapshot) { nextSnapshot = Date.now() + 60000 + Math.random() * 15000; snapshot(); }
      measuredFounding(); refreshDecoded();
      if (individuals.open) { if (individualKey) drawIndividuals(); if (!individualBusy && Date.now() >= individualNext) loadIndividuals(individualCursor); }
      else if (receiptLive()) readStations();   /* with the clock ahead of real time the globe shows no station, so it asks for none */
    }
    setTimeout(cells, 5000);
  }; setTimeout(cells, Math.random() * 5000);
  const m = document.createElement('link'); m.rel = 'manifest'; m.href = 'manifest.webmanifest'; document.head.append(m); if ('serviceWorker' in navigator) navigator.serviceWorker.register('sw.js').catch(() => {});
}

/* ---------- pace: words a few times a second, motion in every frame ---------- */
let slowAt = 0, cardAt = 0; scopeSetup(); for (const k in S) choose(k, S[k], true); redo(); tint(); ticks(); showLayers(); room(); L.on('size', () => { room(); ticks(); }); L.on('time', time);
L.on('frame', (t, dt) => { names(t); decodedFrame(); camera(); scope(t, dt); radar(t); if (t - slowAt > 240) { slowAt = t; if (focus) showFocus(); body.classList.toggle('lean', L.level > 0); remark(); skyPanel(); const redraw = t - cardAt > 900; if (redraw) cardAt = t; card(redraw); } time(); });
L.on('select', () => { slowAt = 0; }); L.on('passes', () => { slowAt = 0; }); restorePlace();
})();
