/* app.js: the planet, the spacecraft on their orbits and your own sky, drawn on the GPU.
   Copyright (C) 2026 Keven Crick. SPDX-License-Identifier: GPL-3.0-only
   Plain WebGL2. The only library is satellite.js (SGP4). Nothing in this file talks to a server.
   One unit is one Earth radius. y is the north pole, x is 0 E, -z is 90 E. Orbits, heights and distances are to scale. */
(() => {
'use strict';
const { PI, sin, cos, tan, asin, acos, atan2, min, max, abs, exp, log, sqrt, floor, round, hypot, sign } = Math, TAU = 2 * PI, D = PI / 180, RE = 6371;
const SAT = window.satellite, SEED = window.SEED, $ = id => document.getElementById(id);
const clamp = (x, a, b) => min(b, max(a, x)), lerp = (a, b, f) => a + (b - a) * f, ease = (a, b, x) => { const f = clamp((x - a) / (b - a), 0, 1); return f * f * (3 - 2 * f); }, wrap = a => a - TAU * floor(a / TAU + .5);
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k], mul = (a, k) => [a[0] * k, a[1] * k, a[2] * k], len = a => hypot(a[0], a[1], a[2]), norm = a => mul(a, 1 / (len(a) || 1)), blend = (a, b, f) => [lerp(a[0], b[0], f), lerp(a[1], b[1], f), lerp(a[2], b[2], f)];
const dir = (lat, lon) => [cos(lat) * cos(lon), sin(lat), -cos(lat) * sin(lon)], eastOf = lon => [-sin(lon), 0, -cos(lon)], northOf = (lat, lon) => [-sin(lat) * cos(lon), cos(lat), sin(lat) * sin(lon)], latOf = p => asin(clamp(p[1] / len(p), -1, 1)), lonOf = p => atan2(-p[2], p[0]);
const ink = h => [1, 3, 5].map(i => (parseInt(h.slice(i, i + 2), 16) / 255) ** 2.2), calm = matchMedia('(prefers-reduced-motion: reduce)').matches, touchy = matchMedia('(pointer: coarse)').matches;

/* ---------- what flies, and how it is marked ---------- */
const GROUPS = {
  starlink: { layer: 'starlink', tag: 'Starlink Direct to Cell', mhz: 1992.5, model: 'd2c', glyph: 0 },
  geo: { layer: 'geo', tag: 'Satellite radio, geostationary', mhz: 2332.5, model: 'sxm', glyph: 1 },
  stations: { layer: 'wx', tag: 'Space station', mhz: 145.8, model: 'iss', glyph: 2 },
  weather: { layer: 'wx', tag: 'Weather satellite', mhz: 137.1, model: 'wx', glyph: 3 },
  cubesat: { layer: 'cubesat', tag: 'UHF CubeSat', mhz: 436, model: 'cube', glyph: 4 }
};
const PAINT = {
  space: { starlink: '#A8DCEE', geo: '#EFC6A4', stations: '#FFFFFF', weather: '#D2DAE3', cubesat: '#C9BCEE', ground: '#BDE3F1', line: '#C9D6DF', dome: '#CFE6F0' },
  gold: { starlink: '#FFDCA8', geo: '#F2A06E', stations: '#FFFFFF', weather: '#EFE4D4', cubesat: '#D9B7CF', ground: '#FFD79E', line: '#E2CDAE', dome: '#F6DFBC' },
  cobalt: { starlink: '#7DB4FF', geo: '#A9A6FF', stations: '#FFFFFF', weather: '#BCD8FF', cubesat: '#CDB2FF', ground: '#7FB2FF', line: '#8FB4F2', dome: '#8FBCFF' },
  mono: { starlink: '#F4F5F6', geo: '#B4B8BE', stations: '#FFFFFF', weather: '#D8DBDF', cubesat: '#9FA4AB', ground: '#E8EAEC', line: '#C9CCD1', dome: '#E4E7EA' }
};
const layers = { ground: true, starlink: true, geo: true, wx: true, cubesat: true, sky: false };
/* what a visitor may change; station.js keeps it */
const look = { size: 1, trail: 1, reach: 1, clouds: 1, lamps: 1, air: 1, spin: true, mask: 10, paint: 'space' }; let MASK = 10 * D, LINE = [.6, .7, .8], DOME = [.7, .85, .95], POST = [.6, .8, .9];
const hooks = {}, on = (n, f) => (hooks[n] ||= []).push(f), emit = (n, ...a) => (hooks[n] || []).forEach(f => f(...a));

/* ---------- WebGL ---------- */
const cv = $('space'), gl = cv.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'high-performance' });
if (!gl) { document.body.classList.add('nogl', 'ready'); window.LTS = null; return; }
const half = gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'), aniso = gl.getExtension('EXT_texture_filter_anisotropic'), MAXTEX = gl.getParameter(gl.MAX_TEXTURE_SIZE);
gl.getExtension('OES_texture_float_linear');
cv.addEventListener('webglcontextlost', e => e.preventDefault()); cv.addEventListener('webglcontextrestored', () => location.reload());

const HEAD = `#version 300 es
precision highp float; precision highp int; precision highp sampler2DArray; precision highp usampler2D; precision highp sampler2DShadow;
#define PI 3.141592653589793
uniform mat4 uVP; uniform vec3 uEye, uSun, uMapO; uniform mat3 uMapB; uniform vec2 uRes; uniform float uPx, uT, uMap;
`;
const PLACE = `vec3 flatq(vec3 p) { float r = length(p), l = atan(-p.z, p.x) - uMapO.x; l -= 2. * PI * floor(l / (2. * PI) + .5); return vec3(l * uMapO.y, asin(clamp(p.y / r, -1., 1.)) * uMapO.y, min((r - 1.) * .05, .008)); }
vec3 place(vec3 p) { return uMap < .0005 ? p : mix(p, uMapB * flatq(p), uMap); }
`;
/* a line with a real width in pixels, cut cleanly where it passes behind the camera or leaves the map */
const SEG = PLACE + `out float vU, vD, vZ, vX; flat out float vW;
void seg(vec3 a, vec3 b, float ua, float ub, float w) {
  float e = float(gl_VertexID & 1), s = float(gl_VertexID >> 1) * 2. - 1., xa = 0., xb = 0.;
  if (uMap > .0005) { vec3 qa = flatq(a), qb = flatq(b); float d = qb.x - qa.x; if (abs(d) > PI * uMapO.y) qb.x -= sign(d) * 2. * PI * uMapO.y; xa = qa.x; xb = qb.x; a = mix(a, uMapB * qa, uMap); b = mix(b, uMapB * qb, uMap); }
  vec4 A = uVP * vec4(a, 1.), B = uVP * vec4(b, 1.); const float n = .003; if (A.w < n && B.w < n) { gl_Position = vec4(2., 2., 2., 1.); return; }
  if (A.w < n) { float t = (n - A.w) / (B.w - A.w); A = mix(A, B, t); ua = mix(ua, ub, t); xa = mix(xa, xb, t); } else if (B.w < n) { float t = (n - B.w) / (A.w - B.w); B = mix(B, A, t); ub = mix(ub, ua, t); xb = mix(xb, xa, t); }
  vec2 d = (B.xy / B.w - A.xy / A.w) * uRes; float L = length(d); d = L > 1e-4 ? d / L : vec2(1., 0.);
  vec4 c = e < .5 ? A : B; float h = w * uPx * .5 + 1.; c.xy += vec2(-d.y, d.x) * s * h / uRes * c.w;
  vU = mix(ua, ub, e); vD = s * h; vW = w * uPx * .5; vZ = c.w; vX = mix(xa, xb, e); gl_Position = c; }
`;
const EDGE = `in float vU, vD, vZ, vX; flat in float vW; out vec4 o; uniform vec3 uFade;
float edge() { if (uMap > .5 && abs(vX) > PI * uMapO.y) discard; return (1. - smoothstep(vW - .5, vW + .5, abs(vD))) * mix(1., uFade.z, smoothstep(uFade.x, uFade.y, vZ)); }
`;
const SETTERS = { [gl.FLOAT]: (l, v) => gl.uniform1f(l, v), [gl.FLOAT_VEC2]: (l, v) => gl.uniform2fv(l, v), [gl.FLOAT_VEC3]: (l, v) => gl.uniform3fv(l, v), [gl.FLOAT_VEC4]: (l, v) => gl.uniform4fv(l, v), [gl.FLOAT_MAT3]: (l, v) => gl.uniformMatrix3fv(l, false, v), [gl.FLOAT_MAT4]: (l, v) => gl.uniformMatrix4fv(l, false, v) };
function program(vs, fs) {
  const id = gl.createProgram(), parts = [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]].map(([t, s]) => { const q = gl.createShader(t); gl.shaderSource(q, HEAD + s); gl.compileShader(q); gl.attachShader(id, q); return q; }); gl.linkProgram(id);
  let u = null;                                             /* read back only at first use, so the driver may compile in parallel */
  return { id, set(...all) {
    if (!u) {
      if (!gl.getProgramParameter(id, gl.LINK_STATUS)) throw Error([gl.getProgramInfoLog(id), ...parts.map(q => gl.getShaderInfoLog(q))].join('\n'));
      u = {}; for (let i = gl.getProgramParameter(id, gl.ACTIVE_UNIFORMS) - 1; i >= 0; i--) { const q = gl.getActiveUniform(id, i), l = gl.getUniformLocation(id, q.name), f = SETTERS[q.type] || ((l, v) => gl.uniform1i(l, v)); u[q.name.replace('[0]', '')] = v => f(l, v); }
    }
    gl.useProgram(id); for (const o of all) for (const k in o) if (u[k] && o[k] !== undefined) u[k](o[k]);
  } };
}
/* attributes: [location, size, offset, divisor], floats */
function mesh(data, stride, attrs, usage = gl.STATIC_DRAW) {
  const vao = gl.createVertexArray(), b = gl.createBuffer(); gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, usage);
  for (const [l, n, at, div] of attrs) { gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, n, gl.FLOAT, false, stride * 4, at * 4); if (div) gl.vertexAttribDivisor(l, div); } gl.bindVertexArray(null);
  return { vao, buffer: b, put(d, at = 0, n = d.length) { gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferSubData(gl.ARRAY_BUFFER, at * 4, d, 0, n); } };
}
const quads = (m, n) => { gl.bindVertexArray(m ? m.vao : bare); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n); }, bare = gl.createVertexArray();
const units = {}; let unitN = 0; const bind = (name, tex, target = gl.TEXTURE_2D) => { const u = units[name] ??= unitN++; gl.activeTexture(gl.TEXTURE0 + u); gl.bindTexture(target, tex); return u; };
gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);

/* ---------- the planet ---------- */
/* sunlight after its way through the air: white at noon, red at the edge of the night. And the light the air itself sends, for the last degrees before the limb and the thin line beside it */
const AIR = `vec3 sunlight(float mu) { return exp(-vec3(.012, .036, .088) * (1. / (max(mu, 0.) + .030) - .971)); }
vec3 airTone(float mu) { vec3 dusk = vec3(.95, .34, .10) * exp(-pow((mu + .035) * 12., 2.)) * .55; return mix(vec3(.010, .020, .055), vec3(.36, .60, 1.), smoothstep(-.12, .22, mu)) * smoothstep(-.20, .30, mu) + dusk; }
`;
const EARTH_V = `layout(location = 0) in vec2 q; out vec3 vN, vP; void main() { float lon = uMapO.x + q.x * PI, lat = q.y * PI * .5; vN = vec3(cos(lat) * cos(lon), sin(lat), -cos(lat) * sin(lon));
  vP = mix(vN, uMapB * vec3(q.x * PI * uMapO.y, lat * uMapO.y, 0.), uMap); gl_Position = uVP * vec4(vP, 1.); }`;
const EARTH_F = AIR + `in vec3 vN, vP; out vec4 o; uniform sampler2D uDay, uNight, uCloud, uL8, uN8, uC8; uniform sampler2DArray uTD, uTN; uniform usampler2D uPage;
uniform float uHD, uTile, uCloudy, uDim, uShow, uLamp, uFine, uLow, uAir; uniform vec2 uGrid; uniform vec3 uTint; uniform vec4 uCell;
const vec3 W = vec3(.2126, .7152, .0722);
float line(float x, float d, float w) { return (1. - smoothstep(d * (w - .5), d * (w + .9), abs(fract(x - .5) - .5))) * clamp(1.2 - d * 5., 0., 1.); }
float hash(vec3 p) { p = fract(p * .3183099 + .1) * 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float grain(vec3 x) { vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f); vec2 e = vec2(0., 1.); return mix(mix(mix(hash(i), hash(i + e.yxx), f.x), mix(hash(i + e.xyx), hash(i + e.yyx), f.x), f.y), mix(mix(hash(i + e.xxy), hash(i + e.yxy), f.x), mix(hash(i + e.xyy), hash(i + e.yyy), f.x), f.y), f.z); }
vec2 where(vec3 n) { return vec2(atan(-n.z, n.x) / (2. * PI) + .5, .5 - asin(clamp(n.y, -1., 1.)) / PI); }
/* cubic B-spline in four bilinear reads: no diamonds when the ground comes close */
vec4 soft(sampler2DArray t, vec2 st, float layer) { st = st * 1040. - .5; vec2 i = floor(st), f = st - i, f2 = f * f, f3 = f2 * f, w0 = (1. - f) * (1. - f) * (1. - f) / 6., w1 = (4. - 6. * f2 + 3. * f3) / 6., w3 = f3 / 6., w2 = 1. - w0 - w1 - w3, g0 = w0 + w1, g1 = w2 + w3, a = (i - .5 + w1 / g0) / 1040., b = (i + 1.5 + w3 / g1) / 1040.;
  return g0.y * (g0.x * textureLod(t, vec3(a, layer), 0.) + g1.x * textureLod(t, vec3(b.x, a.y, layer), 0.)) + g1.y * (g0.x * textureLod(t, vec3(a.x, b.y, layer), 0.) + g1.x * textureLod(t, vec3(b, layer), 0.)); }
vec2 gx, gy; float veil(vec3 n, float blur) { vec2 uv = where(n); float a = textureGrad(uCloud, uv, gx * blur, gy * blur).r; if (uHD > 0.) a = mix(a, textureGrad(uC8, uv, gx * blur, gy * blur).r, uHD); return a * a; }
void main() {
  vec3 n = normalize(vN), s = uSun, v = normalize(uEye - vP); vec2 uv = where(n); gx = dFdx(uv); gy = dFdy(uv); gx.x = fract(gx.x + .5) - .5; gy.x = fract(gy.x + .5) - .5;
  float lon = (uv.x - .5) * 2. * PI, lat = (.5 - uv.y) * PI, px = max(length(gx * vec2(20480., 10240.)), length(gy * vec2(20480., 10240.))), low = 1. - uMap;
  /* ground: a small picture at once, then brightness of 8K, then 20K in colour where the camera is close */
  vec3 c = textureGrad(uDay, uv, gx, gy).rgb; float glow = textureGrad(uNight, uv, gx, gy).r;
  if (uHD > 0.) { c *= mix(1., clamp(pow(textureGrad(uL8, uv, gx, gy).r, 2.2) / max(dot(c, W), .0006), .3, 3.5), uHD); glow = mix(glow, textureGrad(uN8, uv, gx, gy).r, uHD); }
  if (uTile > 0.) { vec2 g = uv * vec2(20., 10.); uvec4 pg = texelFetch(uPage, ivec2(min(g, vec2(19.99, 9.99))), 0); if (pg.r > 0u) { float k = float(pg.g) / 255. * (1. - smoothstep(1.4, 2.6, px)); if (k > 0.) { vec2 f = (fract(g) * 1024. + 8.) / 1040.; float a = float(pg.r) - 1.; c = mix(c, soft(uTD, f, a).rgb, k); glow = mix(glow, soft(uTN, f, a).r, k); } } }
  float wet = smoothstep(.20, .55, (c.b - c.r) / (c.b + c.r + .002));
  { float y = dot(c, W), k = 1. - wet; c.g -= max(c.g - max(c.r, c.b), 0.) * (.16 + .34 * uLow) * k; c = mix(vec3(y), c, 1. - .15 * uLow * k); }   /* the ground as an eye sees it through air: less of the satellite's colour */
  if (uFine > 0.) { float k = uFine * clamp(1.3 - px * .9, 0., 1.) * (1. - wet); if (k > 0.) c *= 1. + k * ((grain(n * 5200.) - .5) * .30 + (grain(n * 14000.) - .5) * .26); }
  float mu = dot(n, s), nv = uMap > .5 ? 1. : max(dot(n, v), 0.); vec3 sun = sunlight(mu) * max(mu, 0.), sky = vec3(.010, .014, .021) * smoothstep(-.14, .30, mu);
  /* clouds float above the ground: seen from the side they shift, and their shadow falls away from the Sun */
  vec3 cn = normalize(n + (v - n * nv) / max(nv, .22) * .0019 * low), st = s - n * mu; float cl = veil(cn, 1.), up = veil(normalize(cn + st * .0030), 1.4), upper = veil(normalize(cn + st * .0085), 2.6), shade = veil(normalize(n + st / max(mu, .16) * .0026), 1.5) * uCloudy;
  if (uFine > 0.) { float f = uFine * clamp(1.7 - px * .30, 0., 1.); if (f > 0.) { float q = grain(cn * 420.) * .42 + grain(cn * 1150.) * .33 + grain(cn * 3100.) * .25; cl = clamp(cl + (q - .48) * 1.25 * f * smoothstep(.02, .30, cl) * (1.12 - cl), 0., 1.); up = mix(up, clamp(up + (grain(cn * 420. + st * 1.2) - .5) * .5 * smoothstep(.02, .3, up), 0., 1.), f); } }
  float cover = (1. - pow(1. - cl, 1.35)) * uCloudy, relief = clamp(1. - (up * .55 + upper * .45) * .34 + (cl - up) * .85, .42, 1.35);
  vec3 h = normalize(s + v); float nh = max(dot(n, h), 0.), vh = max(dot(v, h), 0.), chop = mix(.19, .30, grain(n * 11.)), a2 = chop * chop, gd = nh * nh * (a2 - 1.) + 1., glint = a2 / (PI * gd * gd) * (.02 + .98 * pow(1. - vh, 5.)) * .25 / max(max(nv, .16) * .9, .12) * wet * low;
  vec3 lit = c * (sun * 2.75 * (1. - .78 * shade) + sky) + sunlight(mu) * smoothstep(-.02, .12, mu) * min(glint, 1.6) * (1. - shade) * .85;
  lit = mix(lit, vec3(.93, .95, .97) * (sun * 2.02 * relief + sky * 2.2), cover);
  /* lamps: gold in the streets, white in the centres, and a little of it in the clouds above them */
  float dusk = 1. - smoothstep(-.15, .03, mu), city = pow(glow, mix(1.55, 2.5, uLow)); if (uLow > 0. && city > .002) { float w = uLow * clamp(2.1 - px * 1.3, 0., 1.), core = textureLod(uNight, uv, 2.).r; city *= mix(1., .40 + 1.1 * core * core, uLow); if (w > 0.) { float q = grain(n * 3400.) * .55 + grain(n * 8600.) * .45; city *= mix(1., .10 + 4.6 * q * q * q, w); } }
  vec3 lamp = mix(vec3(1., .56, .20), vec3(1., .86, .64), smoothstep(.05, .70, city)) * (city * 2.1 + city * city * city * 2.4); float under = pow(textureLod(uNight, uv, 3.5).r, 1.8);
  vec3 dark = c * .034 * (1. - cover) + vec3(.0200, .0218, .0250) * cover * relief + (lamp * (1. - cover * .86) + vec3(1., .70, .38) * under * cover * .55) * uLamp;
  vec3 col = lit * mix(1., .80, uMap) * mix(1., uDim, smoothstep(-.1, .2, mu)) + dark * dusk;
  float thick = (exp(-nv * 13.) * .92 + exp(-nv * 5.) * .10) * low * uAir; col = col * (1. - .55 * thick * smoothstep(-.1, .2, mu)) + airTone(mu) * thick * .82;
  if (uGrid.x + uGrid.y > 0.) { vec2 q = vec2(lon, lat) / PI * 180. + vec2(180., 90.), d = max(vec2(length(vec2(gx.x, gy.x)), length(vec2(gx.y, gy.y))) * vec2(360., 180.), vec2(1e-5));
    float f = max(line(q.x / 20., d.x / 20., .7), line(q.y / 10., d.y / 10., .7)), e = max(line(q.x / 2., d.x / 2., .5), line(q.y, d.y, .5)); col += uTint * (f * uGrid.x + e * uGrid.y); }
  if (uCell.z > 0.) { vec2 q = (vec2(lon, lat) / PI * 180. - uCell.xy) / vec2(1., .5), a = 1. - abs(q), w = fwidth(q); if (min(a.x, a.y) > 0.) { float b = 1. - smoothstep(0., 1., min(a.x / w.x, a.y / w.y) - 1.); col += uTint * (b * .9 + .05) * uCell.z; } }
  o = vec4(col * uShow, 1.); }`;
const LIMB_V = `uniform mat3 uRay; uniform vec2 uShift; out vec3 vD; void main() { vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.); vD = uRay * vec3(p - uShift, 1.); gl_Position = vec4(p, 1., 1.); }`;
/* the limb, from how closely a line of sight passes the ground: a white-hot thread, sky blue above it, then black */
const LIMB_F = AIR + `in vec3 vD; out vec4 o; uniform float uShow, uAir; void main() { vec3 d = normalize(vD); float k = max(0., -dot(uEye, d)); vec3 p = uEye + d * k; float b = length(p), h = b - 1.; if (h > .12 || h < -.004) discard; h = max(h, 0.);
  float mu = dot(p / b, uSun), day = smoothstep(-.10, .20, mu), glare = pow(max(dot(d, uSun), 0.), 10.);
  vec3 c = airTone(mu) * (exp(-h * 430.) * 1.05 + exp(-h * 165.) * .17) + vec3(.72, .86, 1.) * exp(-h * 1100.) * .55 * day + vec3(.10, .22, .62) * exp(-h * 85.) * .035 * day; c *= 1. + 2.6 * glare; c += vec3(.034, .044, .043) * (exp(-pow((h - .0146) * 800., 2.)) + .42 * exp(-h * 260.)) * (1. - day); o = vec4(c * uShow * uAir * (1. - uMap), 0.); }`;

const N_LON = 360, N_LAT = 180, ground = (() => {
  const p = new Float32Array((N_LON + 1) * (N_LAT + 1) * 2), I = new Uint32Array(N_LON * N_LAT * 6); let k = 0; for (let j = 0; j <= N_LAT; j++) for (let i = 0; i <= N_LON; i++) { p[k++] = i / N_LON * 2 - 1; p[k++] = j / N_LAT * 2 - 1; }
  k = 0; for (let j = 0; j < N_LAT; j++) for (let i = 0; i < N_LON; i++) { const a = j * (N_LON + 1) + i, b = a + N_LON + 1; I.set([a, a + 1, b, a + 1, b + 1, b], k); k += 6; }
  const m = mesh(p, 2, [[0, 2, 0]]), b = gl.createBuffer(); gl.bindVertexArray(m.vao); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, I, gl.STATIC_DRAW); gl.bindVertexArray(null); m.n = I.length; return m;
})();

/* ---------- lines ---------- */
const ORBIT_V = SEG + `layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; uniform sampler2D uInk; uniform float uSpin, uN; flat out vec4 vC, vS;
vec3 spin(vec3 p) { float c = cos(uSpin), s = sin(uSpin); return vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s); }
void main() { int n = int(uN) + 1, r = gl_InstanceID / n; vC = texelFetch(uInk, ivec2(0, r), 0); vS = texelFetch(uInk, ivec2(1, r), 0); if (gl_InstanceID % n == n - 1 || vC.a <= 0.) { gl_Position = vec4(2., 2., 2., 1.); return; } seg(spin(aA.xyz), spin(aB.xyz), aA.w, aB.w, vS.z); }`;
/* flown path glows and fades with age, the coming path is drawn in short strokes */
const ORBIT_F = EDGE + `flat in vec4 vC, vS; uniform float uClose, uTail; void main() { float age = fract(vS.x - vU), next = 1. - age, a = vC.a + vS.y * (exp(-age * uTail) * .72 + exp(-age * 70.) * .50 * smoothstep(0., .004, age)) + vS.w * smoothstep(.17, .02, next) * smoothstep(.44, .56, abs(fract(vU * 150.) - .5) * 2.) * .8;
  a *= edge() * smoothstep(uClose * .2, uClose, vZ); o = vec4(vC.rgb * a, a * .5); }`;
const BEAM_V = SEG + `layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; layout(location = 2) in vec4 aC; layout(location = 3) in vec4 aS; flat out vec4 vC, vS; void main() { vC = aC; vS = aS; seg(aA.xyz, aB.xyz, aA.w, aB.w, aS.x); }`;
/* kind 0: steady predicted line of sight. 1: pillar of light. 2: plumb line */
const BEAM_F = EDGE + `flat in vec4 vC, vS; uniform float uNearby; void main() { float a = vC.a, k = vS.y; if (k < .5) { a *= (.57 + .18 * exp(-(1. - vU) * 7.) + .18 * exp(-vU * 9.)) * (vS.w > 6. ? mix(1., exp(-vU * 9.), uNearby) : 1.); } else if (k < 1.5) a *= pow(1. - vU, 1.6); else a *= smoothstep(.40, .55, abs(fract(vU * 14.) - .5) * 2.);
  a *= edge(); o = vec4(vC.rgb * a, a * .45); }`;
/* what a public station decoded, never a prediction: from the middle of its cell to where the craft is now, along the great circle and climbing on the way. Minutes after a window most of its craft are below the station's horizon, and a straight line would run through the Earth. Light runs down it, from the craft to the station */
const LINK_V = SEG + `layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; uniform float uN; flat out vec2 vL;
void main() { float ra = length(aA.xyz), rb = length(aB.xyz), i = float(gl_InstanceID % int(uN)); vec3 a = aA.xyz / ra, b = aB.xyz / rb, p[2]; float g = acos(clamp(dot(a, b), -1., 1.));
  for (int k = 0; k < 2; k++) { float f = (i + float(k)) / uN; p[k] = normalize(a * sin((1. - f) * g) + b * sin(f * g) + mix(a, b, f) * 1e-4) * mix(ra, rb, sin(f * PI * .5)); }
  vL = vec2(aA.w, g); seg(p[0], p[1], i / uN, (i + 1.) / uN, aB.w); }`;
const LINK_F = EDGE + `flat in vec2 vL; uniform vec3 uTone; uniform float uFlow; void main() { if (uMap > .5 && abs(vX) > PI * uMapO.y) discard; float d = abs(vD) / uPx, w = .55 / uPx, core = 1. - smoothstep(.72 - w, .72 + w, d), glow = exp(-d * d / 4.) * .44 + exp(-d * d / 30.) * .14;
  float run = fract(vU * max(vL.y, .12) * 5. + uT * .32) - .5, k = 1. + uFlow * (exp(-run * run * 60.) * 1.1 - .12); o = vec4((mix(uTone, vec3(1.), .45) * core * 1.35 + uTone * glow) * vL.x * k, clamp(core * .8 + glow * .7, 0., 1.) * min(vL.x, 1.)); }`;
const CIRCLE_V = SEG + `uniform mat3 uB; uniform vec4 uC; uniform float uW, uN; void main() { float a = float(gl_InstanceID) / uN * 2. * PI, b = float(gl_InstanceID + 1) / uN * 2. * PI; vec3 A = vec3(uC.y * sin(a), uC.y * cos(a), uC.x) * uC.z, B = vec3(uC.y * sin(b), uC.y * cos(b), uC.x) * uC.z; A.z += uC.w; B.z += uC.w; seg(uB * A, uB * B, a, b, uW); }`;
const TICK_V = SEG + `uniform mat3 uB; uniform vec4 uC; uniform float uW, uN; void main() { float i = float(gl_InstanceID), a = i / uN * 2. * PI, l = uC.x + (mod(i, 6.) < .5 ? 3. : mod(i, 2.) < .5 ? 1.7 : 1.) * uC.y; seg(uB * vec3(sin(uC.x) * sin(a), sin(uC.x) * cos(a), cos(uC.x)) * uC.z, uB * vec3(sin(l) * sin(a), sin(l) * cos(a), cos(l)) * uC.z, 0., 1., uW); }`;
const PLAIN_F = EDGE + `uniform vec4 uTone; uniform vec2 uDash; void main() { float a = uTone.a * edge(); if (uDash.x > 0.) a *= smoothstep(.45, .55, abs(fract(vU / (2. * PI) * uDash.x + uT * uDash.y) - .5) * 2.); o = vec4(uTone.rgb * a, a * .5); }`;
const CHART_V = SEG + `layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; uniform float uW; void main() { if (aA.w > .5) { gl_Position = vec4(2., 2., 2., 1.); return; } seg(aA.xyz, aB.xyz, 0., 1., uW); }`;

/* ---------- your sky ---------- */
/* for craft at one height, a certain elevation means one slant range: the border of your sky is a sphere around you, cut off at the lowest elevation. Drawn as a geodesic dome of hairlines */
const DOME_V = PLACE + `layout(location = 0) in vec3 q; layout(location = 1) in vec3 b; uniform mat3 uB; uniform float uR; out vec3 vP, vN, vB; out float vEl; void main() { vN = uB * q; vP = uB * vec3(0., 0., 1.) + vN * uR; vB = b; vEl = asin(clamp(q.z, -1., 1.)) / PI * 180.; gl_Position = uVP * vec4(place(vP), 1.); }`;
const DOME_F = `in vec3 vP, vN, vB; in float vEl; out vec4 o; uniform float uShow, uGrow, uLowest; uniform vec3 uTone;
float at(float v, float w) { float d = fwidth(vEl); return 1. - smoothstep(d * (w - .5), d * (w + .8), abs(vEl - v)); }
void main() { if (vEl < uLowest - .2) discard; vec3 n = normalize(vN), v = normalize(uEye - vP); float f = 1. - abs(dot(n, v)), k = 0.; vec3 w = fwidth(vB), e = smoothstep(w * .15, w * 1.05, vB); float net = 1. - min(e.x, min(e.y, e.z)), knot = smoothstep(.93, .97, max(vB.x, max(vB.y, vB.z)));
  float wave = exp(-pow((vEl - uLowest - fract(uT * .07) * 100.) * .16, 2.));
  k = .006 + .15 * pow(f, 5.) + .030 * f * f + net * (.050 + .13 * f * f + .12 * wave) + knot * .16 + .66 * at(uLowest, .7) + (at(30., .6) + at(60., .6)) * .56; k *= uShow * smoothstep(0., .14, uGrow * 1.2 - (vEl - uLowest) / 90.) * (1. - uMap); o = vec4(uTone * k, k * .30); }`;
const FLOOR_V = PLACE + `layout(location = 0) in vec2 q; uniform mat3 uB; uniform float uLam; out vec2 vQ; void main() { float a = q.x * 2. * PI, l = q.y * uLam; vQ = q; gl_Position = uVP * vec4(place(uB * (vec3(sin(a) * sin(l), cos(a) * sin(l), cos(l)) * 1.0009)), 1.); }`;
const FLOOR_F = `in vec2 vQ; out vec4 o; uniform float uShow; uniform vec3 uTone; float line(float x, float w) { float d = fwidth(x); return (1. - smoothstep(d * (w - .5), d * (w + .9), abs(fract(x - .5) - .5))) * clamp(1.3 - d * 4., 0., 1.); }
void main() { float s = vQ.y, k = .012 + .05 * pow(s, 8.) + .13 * line(vQ.x * 12., .5) * smoothstep(.06, .2, s) + .10 * line(s * 4., .5) * step(.1, s) * step(s, .95) ; k *= uShow * (1. - uMap); o = vec4(uTone * k, k * .3); }`;

/* ---------- marks: every kind of spacecraft has its own sign, turned into its flight direction ---------- */
const NODE_V = PLACE + `layout(location = 0) in vec4 aP; layout(location = 1) in vec4 aV; layout(location = 2) in vec4 aC; layout(location = 3) in vec4 aS; out vec2 vQ; flat out vec4 vC, vS; flat out vec2 vF; flat out float vNear; flat out int vK;
void main() { vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.; vec4 c = uVP * vec4(place(aP.xyz), 1.), d = uVP * vec4(place(aP.xyz + aV.xyz * .012), 1.); vC = aC; vS = aS; vNear = aP.w; vK = int(aV.w + .5); if (c.w < .003 || aC.a <= 0.) { gl_Position = vec4(2., 2., 2., 1.); return; }
  vec2 f = (d.xy / d.w - c.xy / c.w) * uRes; vF = length(f) > .3 ? normalize(f) : vec2(1., 0.); vQ = q * 34.; c.xy += q * 34. * aS.x * uPx / uRes * c.w; gl_Position = c; }`;
/* aS: scale, hot (1 pointed at, 2 selected), in my sky, seed */
const NODE_F = `in vec2 vQ; flat in vec4 vC, vS; flat in vec2 vF; flat in float vNear; flat in int vK; out vec4 o;
float box(vec2 p, vec2 b) { vec2 d = abs(p) - b; return length(max(d, 0.)) + min(max(d.x, d.y), 0.); }
float bar(vec2 p, vec2 a, vec2 b) { vec2 q = p - a, d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0., 1.)); }
/* p.x along the flight, p.y across */
float sign_(vec2 p) { float y = abs(p.y);
  if (vK == 0) return min(box(p, vec2(2.9, 2.0)) - .4, min(box(vec2(p.x, y - 8.2), vec2(1.5, 4.3)) - .3, box(vec2(p.x, y - 3.2), vec2(.45, 1.2))));
  if (vK == 1) return min(min(abs(length(p) - 3.7) - .75, length(p) - 1.35), min(box(vec2(p.x, y - 9.4), vec2(2.7, 3.5)) - .3, box(vec2(p.x, y - 5.2), vec2(.45, 1.))));
  if (vK == 2) return min(min(box(p, vec2(.75, 12.6)), box(p - vec2(.6, 0.), vec2(5.2, 1.6)) - .3), box(vec2(abs(p.x) - 4.9, abs(y - 9.7) - 1.9), vec2(3.5, 1.25)) - .1);
  if (vK == 3) { vec2 q = abs(p.yx); float hex = max(q.x * .866 + q.y * .5, q.y) - 3.5; return min(max(hex, 1.3 - length(p)), min(box(p - vec2(0., 9.4), vec2(2.1, 4.)) - .3, box(p - vec2(0., 4.6), vec2(.45, 1.2)))); }
  vec2 q = vec2(p.x + p.y, p.x - p.y) * .7071; float r = abs(box(q, vec2(3.6)) - .2) - .75; return min(r, min(box(q, vec2(1.2)), min(bar(abs(q), vec2(4.6), vec2(7.4)) - .42, 9.))); }
void main() { float r = length(vQ), px = 1. / (vS.x * uPx), far = 1. - vNear, hot = vS.y, mine = vS.z; if (r > 33.5) discard; vec2 f = vec2(dot(vQ, vF), dot(vQ, vec2(-vF.y, vF.x)));
  float d = sign_(f), body = (1. - smoothstep(-.5 * px, .6 * px, d)) * far, rim = (1. - smoothstep(0., 2.6, d)) * far, halo = (exp(-r * r / 60.) * .13 + exp(-r * r / 260.) * (.03 + .07 * mine + .10 * min(hot, 1.))) * mix(1., .5, vNear);
  float tick = vK == 1 ? 0. : (1. - smoothstep(.45, .45 + 1.3 * px, min(bar(f, vec2(17.5, 0.), vec2(15., 2.4)), bar(f, vec2(17.5, 0.), vec2(15., -2.4))))) * far;
  vec2 q = abs(vQ); float R = hot > 1.5 ? 20.5 + .7 * sin(uT * 3.5) : 20.5, frame = hot > .5 ? (1. - smoothstep(.5, .5 + 1.3 * px, abs(max(q.x, q.y) - R))) * step(R * .58, min(q.x, q.y)) * far * (hot > 1.5 ? 1. : .7) : 0.;
  float cue = mine * (1. - smoothstep(.4, .4 + 1.4 * px, abs(r - 18.))) * (.20 + .24 * min(hot, 1.)) * mix(1., .6, vNear);
  vec3 c = mix(vC.rgb, vec3(1.), .42) * body * 1.0 + vC.rgb * (halo * (1. - body) + tick * .95 + frame * 1.15 + cue); float k = clamp(max(body, rim * .62) + tick * .8 + frame * .8 + halo * .3 + cue * .40, 0., 1.); o = vec4(c * vC.a, k * vC.a); }`;
/* ground stations: light on the surface, lying flat */
const POST_V = PLACE + `layout(location = 0) in vec4 aP; layout(location = 1) in vec4 aC; uniform float uSize; out vec2 vQ; flat out vec4 vC; flat out float vSeed;
void main() { vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.; vec3 n = normalize(aP.xyz), e = normalize(vec3(n.z, 0., -n.x) + vec3(1e-6, 0., 0.)), t = cross(n, e); vec4 c = uVP * vec4(place(aP.xyz * 1.0012), 1.); float s = clamp(uSize * c.w * abs(aP.w), .004, .055); vQ = q; vC = aC; vSeed = fract(aP.x * 91.7 + aP.y * 37.3); vec3 w = normalize(n + (e * q.x + t * q.y) * s) * 1.0014;
  if (uMap > .0005) { vec3 m = flatq(w); float d = 2. * PI * uMapO.y; m.x -= d * floor((m.x - flatq(aP.xyz).x) / d + .5); w = mix(w, uMapB * m, uMap); } gl_Position = uVP * vec4(w, 1.); }`;
const POST_F = `in vec2 vQ; flat in vec4 vC; flat in float vSeed; out vec4 o; void main() { float r = length(vQ), w = fwidth(r); if (r > 1.) discard; float p = fract(uT * .26 + vSeed), a = (1. - smoothstep(w * .5, w * 1.8, abs(r - .26 - p * .7))) * (1. - p) * (1. - p) * .7;
  float core = 1. - smoothstep(.13, .13 + w * 1.4, r), ring = 1. - smoothstep(w * .45, w * 1.7, abs(r - .30)), dark = 1. - smoothstep(.30, .52, r); vec3 c = vC.rgb * (a + ring * .85) + vec3(1.) * core * 1.25; o = vec4(c * vC.a, clamp(core + ring * .7 + a * .3 + dark * .5, 0., 1.) * vC.a); }`;

/* ---------- sky behind it all ---------- */
const STAR_V = `layout(location = 0) in vec3 p; layout(location = 1) in vec4 s; uniform float uSpin; out vec3 vC; void main() { float c = cos(uSpin), k = sin(uSpin); vec3 d = vec3(p.x * c + p.z * k, p.y, p.z * c - p.x * k); gl_Position = uVP * vec4(uEye + d * 60., 1.); gl_Position.z = gl_Position.w * .99999; float b = s.w; gl_PointSize = (2.3 + 3.2 * smoothstep(.10, 1., b)) * max(uPx, 1.3); vC = s.rgb * (.07 + b * 1.05 + b * b * 2.2) * (.92 + .08 * sin(uT * (1. + 2. * fract(b * 91.)) + p.x * 90.)) * (1. - uMap); }`;
const STAR_F = `in vec3 vC; out vec4 o; void main() { float r = length(gl_PointCoord - .5) * 2.; o = vec4(vC * max(exp(-r * r * 4.6) - .010, 0.), 0.); }`;
/* the Sun as a lens sees it: a small disc, short rays of the aperture, hardly any veil. uVis: how much of it the Earth leaves */
const SUN_V = `out vec2 vQ; void main() { vQ = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.; vec4 c = uVP * vec4(uEye + uSun * 60., 1.); if (c.w < 0.) { gl_Position = vec4(2., 2., 2., 1.); return; } c.xy += vQ * vec2(uRes.y / uRes.x, 1.) * .62 * c.w; c.z = 0.; gl_Position = c; }`;
const SUN_F = `in vec2 vQ; out vec4 o; uniform float uVis; void main() { float r = length(vQ), a = atan(vQ.y, vQ.x), ray = pow(abs(cos(a * 3. + .4)), 220.) * exp(-r * 8.) * .55 + pow(abs(cos(a * 7. - .7)), 90.) * exp(-r * 15.) * .16; vec3 c = vec3(1., .975, .93) * (smoothstep(.0165, .0125, r) * 22. + exp(-r * 46.) * 1.5 + ray) + vec3(1., .93, .84) * exp(-r * 7.) * .055 * smoothstep(1., .5, r); o = vec4(c * uVis * (1. - uMap), 0.); }`;

/* ---------- spacecraft: NASA's own models where there are any. x: wings, -y: down to Earth, z: flight direction ---------- */
const CRAFT_V = `layout(location = 0) in vec3 p; layout(location = 1) in uvec2 k; layout(location = 2) in vec4 n; layout(location = 3) in vec4 c; layout(location = 4) in vec2 t; uniform mat3 uB, uLB; uniform vec4 uAt; out vec3 vN, vP, vO, vS, vC; out vec2 vT, vM; out float vSky; flat out uvec2 vK; flat out vec3 vB;
void main() { float rm = floor(c.a * 255. + .5); vM = vec2(floor(rm / 16.), mod(rm, 16.)) / 15.; vec3 q = p * 2. - 1.; vN = uB * n.xyz; vO = q; vP = uAt.xyz + uB * q * uAt.w; vS = (uLB * (q + n.xyz * .003)) / 1.45 * .5 + .5; vSky = n.w; vC = c.rgb; vT = t; vK = k; vB = uAt.xyz; gl_Position = uVP * vec4(vP, 1.); }`;
const CRAFT_F = AIR + `in vec3 vN, vP, vO, vS, vC; in vec2 vT, vM; in float vSky; flat in uvec2 vK; flat in vec3 vB; out vec4 o; uniform sampler2DArray uSkin; uniform sampler2DShadow uShade; uniform sampler2D uDay, uNight, uCloud; uniform vec3 uUp, uKey, uRim, uTone; uniform float uLit, uGain, uCast, uLamp, uFill;
float hash(vec3 p) { p = fract(p * .3183099 + .1) * 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
vec3 grain3(vec3 x) { vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f); vec3 a = vec3(0.); for (int k = 0; k < 8; k++) { vec3 e = vec3(k & 1, k >> 1 & 1, k >> 2), w = mix(1. - f, f, e), q = i + e; a += w.x * w.y * w.z * vec3(hash(q), hash(q + 37.), hash(q + 71.)); } return a - .5; }
/* what a ray that leaves the craft meets: the real ground and clouds below it, the bright rim of the air, or nothing */
vec3 around(vec3 d, float lod) { float b = dot(vB, d), q = dot(vB, vB), h = b * b - q + 1.; if (b > 0.) return vec3(0.); if (h < 0.) { float m = sqrt(max(q - b * b, 0.)); return airTone(dot(vB - d * b, uSun) / m) * exp(-(m - 1.) * 60.) * .8; }
  vec3 g = vB + d * (-b - sqrt(h)); float mu = dot(g, uSun), nv = -dot(g, d); vec2 uv = vec2(atan(-g.z, g.x) / (2. * PI) + .5, .5 - asin(clamp(g.y, -1., 1.)) / PI); float cl = textureLod(uCloud, uv, lod).r; cl *= cl; vec3 c = mix(textureLod(uDay, uv, lod).rgb, vec3(.90), cl);
  return c * sunlight(mu) * max(mu, 0.) * 2.2 + airTone(mu) * exp(-nv * 7.) * .7 + vec3(1., .72, .42) * pow(textureLod(uNight, uv, lod).r, 1.8) * (1. - smoothstep(-.15, .03, mu)) * uLamp * .5; }
float shadow() { if (uCast <= 0.) return 1.; vec3 q = vec3(vS.xy, vS.z - .0011); float a = 0.; float t = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) * 6.2832; vec2 u = vec2(cos(t), sin(t)); for (int i = 0; i < 8; i++) { float r = sqrt((float(i) + .5) / 8.) * .0013; a += texture(uShade, vec3(q.xy + u * r, q.z)); u = mat2(-.7374, .6755, -.6755, -.7374) * u; } return mix(1., a / 8., uCast); }
void main() {
  int kind = int(vK.y); if (kind == 4 && ((int(gl_FragCoord.x) + int(gl_FragCoord.y)) & 1) == 0) discard;
  vec3 n = normalize(vN), v = normalize(uEye - vP), base = pow(clamp(vC, 0., 1.), vec3(2.2)); vec2 mat = clamp(vM, 0., 1.); if (vK.x > 0u) { vec4 t = texture(uSkin, vec3(vT, float(vK.x))); if (t.a < .4) discard; base *= t.rgb; } if (dot(n, v) < 0.) n = -n;
  float ro = mat.x, me = mat.y, open = smoothstep(.0, .95, vSky), glass = 0.;
  if (kind == 1) { vec3 q = vO * 46.; n = normalize(n + (grain3(q) + grain3(q * 2.7) * .6) * .62); }
  if (kind == 2) { glass = 1.; if (vT.x + vT.y != 0. && vK.x == 0u) { vec2 w = fwidth(vT) + 1e-4, e = .5 - abs(fract(vT) - .5), id = floor(vT); float near = clamp(1.5 - max(w.x, w.y) * 2.4, 0., 1.), gap = 1. - min(smoothstep(.022, .022 + w.x, e.x), smoothstep(.030, .030 + w.y, e.y)), corner = 1. - smoothstep(.13, .13 + w.x + w.y, e.x + e.y), bus = 1. - smoothstep(.010, .010 + w.y * 1.2, abs(e.y - .25));
      base *= mix(1., .72 + .62 * hash(vec3(id, 3.)), near); base = mix(base, vec3(.15, .16, .18), max(max(gap * .7, corner), bus * .3) * near * .8 + (1. - near) * .07); n = normalize(n + (vec3(hash(vec3(id, 5.)), hash(vec3(id, 7.)), hash(vec3(id, 9.))) - .5) * .022 * near); } }
  vec3 r = reflect(-v, n), h = normalize(v + uSun); float nl = max(dot(n, uSun), 0.), nv = max(dot(n, v), .02), nh = max(dot(n, h), 0.), vh = max(dot(v, h), 0.), sh = nl > 0. && uLit > 0. ? shadow() * uLit : 0.;
  float a = max(ro * ro, .02), a2 = a * a, gd = nh * nh * (a2 - 1.) + 1., vis = .5 / mix(2. * nl * nv, nl + nv, a); vec3 f0 = mix(vec3(.045), base, me), F = f0 + (1. - f0) * pow(1. - vh, 5.), Fe = f0 + (max(vec3(1. - ro), f0) - f0) * pow(1. - nv, 5.), sun = vec3(1., .985, .955) * 4.6 * sh * nl;
  vec3 c = sun * (base * (1. - me) * .3183 * (1. - F) * 1.25 + F * min(a2 / (PI * gd * gd) * vis, kind == 1 ? 2.2 : 14.)); if (glass > 0.) { float g2 = .0009, gg = nh * nh * (g2 - 1.) + 1.; c += sun * min(g2 / (PI * gg * gg) * vis, 14.) * (.04 + .96 * pow(1. - vh, 5.)); }
  float down = .5 - .5 * dot(n, uUp); vec3 light = around(-uUp, 6.5) * down * down * open * 1.15 + (max(dot(n, uKey), 0.) * uFill + pow(1. - nv, 3.) * max(dot(n, uRim) * .5 + .5, 0.) * (.06 + uFill * .8) + uFill * .22) * vec3(.90, .95, 1.) * open; c += base * (1. - me * .8) * light + Fe * around(r, 1.5 + ro * 5.5) * mix(1., open, .8) * 1.1; if (glass > 0.) c += around(r, 1.) * (.03 + .8 * pow(1. - nv, 5.)) * open;
  if (kind == 3) c = base * 3.; o = vec4(c * uGain, 1.); }`;
const SHADE_V = `layout(location = 0) in vec3 p; uniform mat3 uLB; void main() { vec3 q = uLB * (p * 2. - 1.); gl_Position = vec4(q, 1.45); }`, SHADE_F = `void main() {}`;

/* ---------- picture: linear light, glow, tone curve ---------- */
const QUAD_V = `out vec2 vUv; void main() { vUv = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.); gl_Position = vec4(vUv * 2. - 1., 0., 1.); }`;
const DOWN_F = `in vec2 vUv; out vec4 o; uniform sampler2D uTex; uniform vec2 uPix; uniform float uCut; vec3 s(float x, float y) { return min(texture(uTex, vUv + vec2(x, y) * uPix).rgb, vec3(16.)); }
void main() { vec3 c = s(0., 0.) * .25 + (s(-1., -1.) + s(1., -1.) + s(-1., 1.) + s(1., 1.)) * .125 + (s(-2., 0.) + s(2., 0.) + s(0., -2.) + s(0., 2.)) * .0625; if (uCut > 0.) c *= smoothstep(uCut * .6, uCut * 1.8, max(c.r, max(c.g, c.b))); o = vec4(c, 1.); }`;
const UP_F = `in vec2 vUv; out vec4 o; uniform sampler2D uTex, uAdd; uniform vec2 uPix; vec3 s(float x, float y) { return texture(uTex, vUv + vec2(x, y) * uPix).rgb; } void main() { vec3 c = s(0., 0.) * .25 + (s(-1., 0.) + s(1., 0.) + s(0., -1.) + s(0., 1.)) * .125 + (s(-1., -1.) + s(1., -1.) + s(-1., 1.) + s(1., 1.)) * .0625; o = vec4(c * .88 + texture(uAdd, vUv).rgb, 1.); }`;
/* a neutral film curve: whites stay white, navy stays navy, black is black */
const LAST_F = `in vec2 vUv; out vec4 o; uniform sampler2D uTex, uBloom; uniform float uGlow; uniform vec4 uBox; float n(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))); }
void main() { vec3 c = texture(uTex, vUv).rgb + texture(uBloom, vUv).rgb * uGlow; vec2 p = vUv * uBox.xy; p.y -= uBox.z; vec2 a = vec2(p.x / 390., (p.y - 70.) / 165.), b = vec2((uBox.x - p.x) / 150., (p.y - 190.) / 270.); c *= 1. - uBox.w * max(exp(-dot(a, a)), exp(-dot(b, b))) * smoothstep(-90., 40., p.y) - .5 * step(.001, uBox.w) * smoothstep(uBox.y - uBox.z - 96., uBox.y - uBox.z, p.y);
  float m = max(c.r, max(c.g, c.b)), f = m * (2.51 * m + .055) / (m * (2.43 * m + .59) + .14); vec3 hue = mix(c * f / max(m, 1e-5), vec3(f), smoothstep(1.4, 9., m) * .8), film = c * (2.51 * c + .055) / (c * (2.43 * c + .59) + .14); c = clamp(mix(film, hue, .62), 0., 1.);
  c = mix(c * 12.92, 1.055 * pow(max(c, vec3(1e-5)), vec3(1. / 2.4)) - .055, step(.0031308, c)); float l = max(c.r, max(c.g, c.b)); c += (n(gl_FragCoord.xy) - .5) / 255. * step(.006, l); o = vec4(c, 1.); }`;

const P = { earth: program(EARTH_V, EARTH_F), limb: program(LIMB_V, LIMB_F), orbit: program(ORBIT_V, ORBIT_F), beam: program(BEAM_V, BEAM_F), link: program(LINK_V, LINK_F), circle: program(CIRCLE_V, PLAIN_F), tick: program(TICK_V, PLAIN_F), chart: program(CHART_V, PLAIN_F), dome: program(DOME_V, DOME_F), floor: program(FLOOR_V, FLOOR_F), node: program(NODE_V, NODE_F), post: program(POST_V, POST_F), star: program(STAR_V, STAR_F), sun: program(SUN_V, SUN_F), craft: program(CRAFT_V, CRAFT_F), shade: program(SHADE_V, SHADE_F), down: program(QUAD_V, DOWN_F), up: program(QUAD_V, UP_F), last: program(QUAD_V, LAST_F) };

/* ---------- pictures ---------- */
const bytes = b64 => { const s = atob(b64), a = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) a[i] = s.charCodeAt(i); return a; }, nextFrame = () => new Promise(r => requestAnimationFrame(r));
async function picture(b64) { const type = b64[0] === 'U' ? 'image/webp' : 'image/avif', blob = new Blob([bytes(b64)], { type }); try { return await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }); } catch { const i = new Image(); i.src = `data:${type};base64,` + b64; await i.decode(); return i; } }
/* grey pictures: a worker turns the decoded picture into plain bytes, which cost the page nothing to upload. Where there is no such worker, or a browser alters pixels to protect privacy, the picture itself is used */
const reader = (() => {
  const inside = `const test = () => { const g = new OffscreenCanvas(8, 8).getContext('2d', { willReadFrequently: true }); g.fillStyle = 'rgb(90,90,90)'; g.fillRect(0, 0, 8, 8); return g.getImageData(0, 0, 8, 8).data.every((v, i) => Math.abs(v - (i % 4 === 3 ? 255 : 90)) < 5); }; let good = null;
onmessage = e => { const { i, m } = e.data; try { if (!(good ??= test())) throw 0; const w = m.width, h = m.height, g = new OffscreenCanvas(w, h).getContext('2d', { willReadFrequently: true }); g.drawImage(m, 0, 0); const d = g.getImageData(0, 0, w, h).data, o = new Uint8Array(w * h); for (let k = 0, q = 0; q < o.length; k += 4, q++) o[q] = d[k]; m.close(); postMessage({ i, o }, [o.buffer]); } catch { postMessage({ i }); } };`;
  const wait = new Map(); let w = null, n = 0; const stop = () => { w?.terminate(); w = null; for (const q of wait.values()) q.no(); wait.clear(); };
  try { if (location.origin === 'http://127.0.0.1:8081') throw 0;   /* the companion's policy allows no such worker */ w = new Worker(URL.createObjectURL(new Blob([inside], { type: 'text/javascript' }))); w.onerror = e => { e.preventDefault(); stop(); }; w.onmessage = e => { const q = wait.get(e.data.i); wait.delete(e.data.i); if (e.data.o) q?.ok(e.data.o); else { q?.no(); stop(); } }; } catch { stop(); }
  return m => new Promise((ok, no) => { if (!w) return no(); wait.set(++n, { ok, no }); w.postMessage({ i: n, m }, [m]); });
})(), grey = async b64 => { const m = await picture(b64); return m instanceof ImageBitmap ? reader(m).catch(() => m.width ? m : picture(b64)) : m; };
function texture(w, h, format, mips, target = gl.TEXTURE_2D, layers = 0) {
  const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(target, t); const n = mips ? floor(Math.log2(max(w, h))) + 1 : 1; if (layers) gl.texStorage3D(target, n, format, w, h, layers); else gl.texStorage2D(target, n, format, w, h);
  gl.texParameteri(target, gl.TEXTURE_MIN_FILTER, mips ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR); gl.texParameteri(target, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(target, gl.TEXTURE_WRAP_S, layers && !mips ? gl.CLAMP_TO_EDGE : gl.REPEAT); gl.texParameteri(target, gl.TEXTURE_WRAP_T, layers && mips ? gl.REPEAT : gl.CLAMP_TO_EDGE); if (mips && aniso) gl.texParameterf(target, aniso.TEXTURE_MAX_ANISOTROPY_EXT, min(8, gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT))); return t;
}
const blank = (target, layers, format = gl.R8) => texture(1, 1, format, false, target, layers);
const T = { day: null, night: null, cloud: null, l8: blank(gl.TEXTURE_2D), n8: blank(gl.TEXTURE_2D), c8: blank(gl.TEXTURE_2D), td: blank(gl.TEXTURE_2D_ARRAY, 1), tn: blank(gl.TEXTURE_2D_ARRAY, 1), skin: blank(gl.TEXTURE_2D_ARRAY, 1, gl.SRGB8_ALPHA8), page: gl.createTexture() };
{ gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, T.page); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8UI, 20, 10); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v); }
let shown = 0, awake = false;                               /* the planet fades in when its pictures are there */
(async () => {
  const put = async (name, format, layout) => { const im = await picture(SEED.earth[name]), t = texture(im.width, im.height, format, true); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, layout, gl.UNSIGNED_BYTE, im); gl.generateMipmap(gl.TEXTURE_2D); im.close?.(); T[name] = t; };
  await Promise.all([put('day', gl.SRGB8_ALPHA8, gl.RGBA), put('night', gl.R8, gl.RED), put('cloud', gl.R8, gl.RED)]); awake = true; warm(); await nextFrame(); await nextFrame(); document.body.classList.add('ready'); emit('ready'); if (location.protocol === 'file:' && !touchy) setTimeout(detail, 1200);
  for (const k of ['iss', 'd2c', 'sxm', 'wx', 'cube']) await hangar(k, SEED.craft[k]).catch(() => {});
})();

/* ---------- the hangar: meshes as planes of byte differences, deflated ---------- */
const models = {};
async function hangar(name, m) {
  const b = new Uint8Array(await new Response(new Blob([bytes(m.d)]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer()), n = m.v * 20, v = new Uint8Array(n), ix = new Uint32Array(m.i); let o = 0;
  for (let p = 0; p < 20; p++) { for (let i = p, x = 0; i < n; i += 20) v[i] = x = x + b[o++] & 255; if (n > 1e6 && p % 3 === 2) await nextFrame(); }
  for (let i = 0, x = 0, k = m.i; i < k; i++, o++) { const z = b[o] | b[o + k] << 8 | b[o + 2 * k] << 16 | b[o + 3 * k] << 24; x += z & 1 ? -(z + 1 >>> 1) : z >>> 1; ix[i] = x; }
  let skin = T.skin; if (m.skin) { const { n: count, size, cols, d } = m.skin, sheet = await picture(d); skin = texture(size, size, gl.SRGB8_ALPHA8, true, gl.TEXTURE_2D_ARRAY, count); for (let i = 0; i < count; i++) { const im = await createImageBitmap(sheet, i % cols * size, floor(i / cols) * size, size, size, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D_ARRAY, skin); gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, i, size, size, 1, gl.RGBA, gl.UNSIGNED_BYTE, im); im.close(); if (i % 4 === 3) await nextFrame(); } gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D_ARRAY, skin); gl.generateMipmap(gl.TEXTURE_2D_ARRAY); sheet.close?.(); }
  const vao = gl.createVertexArray(), vb = gl.createBuffer(), ib = gl.createBuffer(); gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, vb); gl.bufferData(gl.ARRAY_BUFFER, v, gl.STATIC_DRAW); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, ix, gl.STATIC_DRAW);
  gl.vertexAttribPointer(0, 3, gl.UNSIGNED_SHORT, true, 20, 0); gl.vertexAttribIPointer(1, 2, gl.UNSIGNED_BYTE, 20, 6); gl.vertexAttribPointer(2, 4, gl.BYTE, true, 20, 8); gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, 20, 12); gl.vertexAttribPointer(4, 2, gl.HALF_FLOAT, false, 20, 16); for (let i = 0; i < 5; i++) gl.enableVertexAttribArray(i); gl.bindVertexArray(null);
  const old = models[name]; models[name] = { vao, n: m.i, skin }; if (old) { gl.deleteVertexArray(old.vao); gl.deleteBuffer(old.vb); gl.deleteBuffer(old.ib); } Object.assign(models[name], { vb, ib });
}

/* detail imagery: a sharp world first, then tiles of 20,480 pixels around the globe only where the camera is close, and the space station in full */
const hd = { asked: false, mix: 0, on: false, slots: touchy ? 9 : 22, layer: new Int16Array(200).fill(-1), fade: new Float32Array(200), born: new Float64Array(200), used: [], busy: new Set(), queue: [], page: new Uint8Array(800), want: [], last: 0 };
function detail() {
  if (hd.asked) return; hd.asked = true; const s = document.createElement('script'); s.src = 'marble.js'; s.async = true; s.onerror = () => { hd.asked = false; }; s.onload = () => unpack().catch(() => {}); document.head.append(s);
  async function unpack() {
    const M = window.MARBLE; if (!M) return;
    if (MAXTEX >= 8192 && !touchy) { const sheets = ['l8', 'n8', 'c8'].map(k => [k, texture(8192, 4096, gl.R8, true), M[k]]);
      for (let i = 0; i < 32; i++) for (const [, t, src] of sheets) { const im = await grey(src[i]); await nextFrame(); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, t); gl.texSubImage2D(gl.TEXTURE_2D, 0, i % 8 * 1024, (i >> 3) * 1024, 1024, 1024, gl.RED, gl.UNSIGNED_BYTE, im); im.close?.(); }
      for (const [k, t] of sheets) { await nextFrame(); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, t); gl.generateMipmap(gl.TEXTURE_2D); gl.deleteTexture(T[k]); T[k] = t; M[k] = null; } hd.world = true; }
    await nextFrame(); T.td = texture(1040, 1040, gl.SRGB8_ALPHA8, false, gl.TEXTURE_2D_ARRAY, hd.slots); T.tn = texture(1040, 1040, gl.R8, false, gl.TEXTURE_2D_ARRAY, hd.slots); hd.used = Array(hd.slots).fill(-1); hd.on = true; await hangar('iss', M.iss).catch(() => {}); M.iss = null; hd.ready = true; emit('detail');
  }
}
function stream(t, dt) {
  if (goal.z < log(touchy ? 2.2 : 3.3) || follow) detail(); if (!hd.on) return; if (hd.world) hd.mix = min(1, hd.mix + dt / 1.2);
  if (t - hd.last > 140) { hd.last = t; const score = new Map(); if (view.alt < 1.5) for (let j = 0; j < 9; j++) for (let i = 0; i < 13; i++) { const x = (i + .5) / 13 * view.w, y = (j + .5) / 9 * view.h, h = under(x, y); if (!h) continue; const d = view.map ? view.alt : len(add(view.eye, h, -1)); if (d > 2.2) continue; const id = floor(clamp(.5 - latOf(h) / PI, 0, .9999) * 10) * 20 + floor(((lonOf(h) / TAU + .5) % 1) * 20) % 20; score.set(id, (score.get(id) || 0) + 1 / (d * d) / (1 + 3 * hypot(x / view.w - .5, y / view.h - .55))); }
    hd.want = [...score].sort((a, b) => b[1] - a[1]).slice(0, hd.slots - 2).map(q => q[0]); }
  for (const id of hd.want) { if (hd.busy.size >= 2) break; if (hd.layer[id] >= 0 || hd.busy.has(id)) continue; hd.busy.add(id); const M = window.MARBLE; Promise.all([picture(M.d[id]), M.n[id] ? grey(M.n[id]) : null]).then(q => hd.queue.push([id, ...q]), () => hd.busy.delete(id)); }
  const job = hd.queue[0]; if (job) {                       /* first the ground, in the next frame the lamps */
    const [id, d, n] = job, up = (tex, k, layout, im) => { gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D_ARRAY, tex); gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, k, 1040, 1040, 1, layout, gl.UNSIGNED_BYTE, im); };
    if (job.k === undefined) { let k = hd.used.indexOf(-1); if (k < 0) k = hd.used.findIndex(q => !hd.want.includes(q)); job.k = k; if (k >= 0) { if (hd.used[k] >= 0) hd.layer[hd.used[k]] = -1; hd.used[k] = id; up(T.td, k, gl.RGBA, d); } }
    else { if (job.k >= 0) { up(T.tn, job.k, gl.RED, n || (nothing ||= new Uint8Array(1040 * 1040))); hd.layer[id] = job.k; hd.born[id] = t; } d.close?.(); n?.close?.(); hd.busy.delete(id); hd.queue.shift(); } }
  for (let id = 0; id < 200; id++) { const k = hd.layer[id]; hd.page[id * 4] = k + 1; hd.page[id * 4 + 1] = k < 0 ? 0 : clamp((t - hd.born[id]) / 420, 0, 1) * 255; } gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, T.page); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 20, 10, gl.RGBA_INTEGER, gl.UNSIGNED_BYTE, hd.page);
}
let nothing = null;

/* ---------- embedded charts: 64 characters, signed deltas, five bits each ---------- */
const CODE = Object.fromEntries([...'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-'].map((c, i) => [c, i]));
const decode = l => { const out = []; let v = 0, k = 0, x = 0, y = 0, odd = false; for (let i = 0; i < l.length; i++) { const q = CODE[l[i]]; v |= (q & 31) << k; if (q & 32) { k += 5; continue; } const d = v >> 1 ^ -(v & 1); v = k = 0; if (odd) { y += d; out.push([x / 200, y / 200]); } else x += d; odd = !odd; } return out; };
const lines = { coast: ['land', 'lakes'], borders: ['borders'], states: ['states'] }, drawnLines = {}, chartOf = (k, fine) => drawnLines[k + (fine && drawnLines[k + 1] ? 1 : 0)];
function* buildChart(key, texts) {
  const cells = new Map(); let total = 0, n = 0; const put = (id, run) => { if (run.length < 2) return; (cells.get(id) || cells.set(id, []).get(id)).push(run); total += run.length; };
  for (const text of texts) for (const part of text.split(' ')) { const l = decode(part); let run = [], id = -1; for (let i = 0; i < l.length; i++) { const k = floor(clamp(l[i][1] + 90, 0, 179.9) / 20) * 18 + floor(((l[i][0] + 540) % 360) / 20); if (k !== id && run.length) { run.push(l[i]); put(id, run); run = []; } id = k; run.push(l[i]); } put(id, run); if ((n += l.length) > 500) { n = 0; yield; } }
  const a = new Float32Array(total * 4 + 4), out = []; let k = 0; for (const [id, runs] of cells) { const from = k / 4; for (const r of runs) { for (let i = 0; i < r.length; i++) { const la = r[i][1] * D, lo = r[i][0] * D, c = cos(la) * 1.0007; a[k++] = c * cos(lo); a[k++] = sin(la) * 1.0007; a[k++] = -c * sin(lo); a[k++] = i === r.length - 1 ? 1 : 0; } if ((n += r.length) > 900) { n = 0; yield; } } out.push({ from, n: k / 4 - from, at: dir((floor(id / 18) * 20 - 80) * D, (id % 18 * 20 - 170) * D) }); }
  drawnLines[key] = Object.assign(mesh(a, 4, [[0, 4, 0, 1], [1, 4, 4, 1]]), { cells: out });
}
const works = (function* () { for (const fine of [0, 1]) for (const k in lines) { yield* buildChart(k + fine, lines[k].map(q => SEED.chart[fine ? q : q + 'Lo'])); yield; } })();
let drawing = true; const drawWork = () => { const t = performance.now(); while (drawing && performance.now() - t < 1.6) drawing = !works.next().done; };
function drawChart(c) {                                     /* a cell is a disc of 14.3 degrees around its centre */
  const o = view.eye, u = norm(o), lim = cos(min(PI, acos(min(1, 1 / len(o))) + 14.3 * D)), all = view.map || M.f > 0, r = .25, kx = hypot(1, view.tx) * r, ky = hypot(1, view.ty) * r; gl.bindVertexArray(c.vao); gl.bindBuffer(gl.ARRAY_BUFFER, c.buffer);
  for (const q of c.cells) { if (!all) { if (dot(q.at, u) < lim) continue; const d = add(q.at, o, -1), z = dot(d, view.fwd); if (z < -r || abs(dot(d, view.right) - view.sx * view.tx * z) > view.tx * z + kx || abs(dot(d, view.up) - view.sy * view.ty * z) > view.ty * z + ky) continue; } gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, q.from * 16); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 16, q.from * 16 + 16); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, q.n); } }
/* the 9,096 stars of the Bright Star Catalogue in the colour of their temperature, and fainter ones where the Milky Way has them */
const stars = (() => {
  const S = SEED.chart.stars, n = S.length / 6, faint = touchy ? 1500 : 5200, a = new Float32Array((n + faint) * 7), q = i => CODE[S[i]], hues = [[-.4, .58, .69, 1], [0, .77, .85, 1], [.4, .97, .97, 1], [.8, 1, .90, .76], [1.3, 1, .78, .55], [2.1, 1, .62, .36]], hue = b => { let i = 0; while (i < 4 && b > hues[i + 1][0]) i++; const [p, r] = [hues[i], hues[i + 1]], f = clamp((b - p[0]) / (r[0] - p[0]), 0, 1); return [1, 2, 3].map(k => lerp(p[k], r[k], f)); };
  for (let i = 0; i < n; i++) { const o = i * 6, ra = (q(o) * 64 + q(o + 1)) / 4096 * TAU, de = (q(o + 2) * 64 + q(o + 3)) / 4096 * PI - PI / 2, m = q(o + 4) / 7.4 - 1.6; a.set([...dir(de, ra), ...hue(q(o + 5) / 25 - .4), clamp(10 ** (-.20 * (m + .8)) * 1.05, .045, 1.15)], i * 7); }
  let r = 7; const rnd = () => (r = r * 16807 % 2147483647) / 2147483647, pole = dir(27.13 * D, 192.86 * D), e1 = norm(cross(pole, [0, 1, 0])), e2 = cross(pole, e1);
  for (let i = 0; i < faint; i++) { const band = rnd() < .72, l = rnd() * TAU, b = band ? (rnd() + rnd() + rnd() - 1.5) * .34 : asin(rnd() * 2 - 1), p = add(add(mul(e1, cos(b) * cos(l)), e2, cos(b) * sin(l)), pole, sin(b)); a.set([...p, ...hue(rnd() * 1.6 - .2), .040 + rnd() * rnd() * .075], (n + i) * 7); } return Object.assign(mesh(a, 7, [[0, 3, 0], [1, 4, 3]]), { n: n + faint });
})();
/* the dome: an icosahedron, each face in 16 x 16; and the disc under it */
const geodesic = (() => {
  const g = (1 + sqrt(5)) / 2, tilt = v => { const c = cos(.5535743589), s = sin(.5535743589), q = [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]; return norm(q); }, V = [[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g], [0, -1, -g], [0, 1, -g], [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]].map(tilt), N = 6, a = [], B = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
  for (const [i, j, k] of [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]]) { const at = (p, q) => norm(add(add(mul(V[i], N - p - q), V[j], p), V[k], q)); for (let p = 0; p < N; p++) for (let q = 0; q < N - p; q++) for (const t of q < N - p - 1 ? [[[p, q], [p + 1, q], [p, q + 1]], [[p + 1, q], [p + 1, q + 1], [p, q + 1]]] : [[[p, q], [p + 1, q], [p, q + 1]]]) { const f = t.map(s => at(...s)); if (max(...f.map(v => v[2])) > 0) fine(f, B, 2); } }
  function fine(f, b, k) { if (!k) { f.forEach((v, i) => a.push(...v, ...b[i])); return; } const m = [0, 1, 2].map(i => [norm(add(f[i], f[(i + 1) % 3])), mul(add(b[i], b[(i + 1) % 3]), .5)]); [[0, 2], [1, 0], [2, 1]].forEach(([i, j]) => fine([f[i], m[i][0], m[j][0]], [b[i], m[i][1], m[j][1]], k - 1)); fine(m.map(q => q[0]), m.map(q => q[1]), k - 1); }
  return Object.assign(mesh(new Float32Array(a), 6, [[0, 3, 0], [1, 3, 3]]), { n: a.length / 6 });
})();
const disc = (() => { const A = 144, R = 24, a = []; for (let j = 0; j < R; j++) for (let i = 0; i < A; i++) { const p = (x, y) => a.push(x / A, y / R); p(i, j); p(i + 1, j); p(i, j + 1); p(i + 1, j); p(i + 1, j + 1); p(i, j + 1); } return Object.assign(mesh(new Float32Array(a), 2, [[0, 2, 0]]), { n: a.length / 2 }); })();

/* ---------- time ---------- */
const clock = { warp: 1, off: 0, back: null, now: Date.now(), last: Date.now() };  /* off: how far the shown sky is ahead of the real one */
function tick() { const real = Date.now(), dt = clamp(real - clock.last, 0, 1000); clock.last = real; if (clock.back) { const f = clamp((performance.now() - clock.back.t) / clock.back.ms, 0, 1); clock.off = clock.back.from * (1 - ease(0, 1, f)); if (f >= 1) { clock.back = null; clock.off = 0; } } else clock.off += (clock.warp - 1) * dt; clock.now = real + clock.off; }
function setWarp(w) { clock.warp = w; if (w === 1 && clock.off) clock.back = { from: clock.off, t: performance.now(), ms: calm ? 1 : clamp(500 + clock.off / 900, 700, 1800) }; else clock.back = null; emit('time'); }
const jd = ms => ms / 864e5 + 2440587.5, gmst = ms => SAT.gstime(jd(ms));
function sunAt(ms) { const n = jd(ms) - 2451545, g = (357.528 + .9856003 * n) * D, l = (280.46 + .9856474 * n + 1.915 * sin(g) + .02 * sin(2 * g)) * D, e = 23.439 * D; return dir(asin(sin(e) * sin(l)), atan2(cos(e) * sin(l), cos(l)) - gmst(ms)); }

/* ---------- satellites ---------- */
const SEGS = 200; let sats = [], ringData = null, ringMesh = null, inkData = null, inkTex = null, nodeData = null, nodeMesh = null, source = 'bundled';
const plain = n => n.replace(/\s*\[DTC\]/, '').replace(/^ISS \(ZARYA\)$/, 'ISS');
function load(rows, from) {
  const old = selected?.k !== 'ground' && selected?.name; source = from || source;
  sats = rows.map(([k, name, a, b], i) => { const g = GROUPS[k], rec = SAT.twoline2satrec(a, b); return { k, g, full: name, name: plain(name), rec, i, id: +rec.satnum, heard: false, mhz: name.startsWith('NOAA') ? 7812 : g.mhz, period: TAU / rec.no * 6e4, epoch: (rec.jdsatepoch - 2440587.5) * 864e5, incl: rec.inclo / D, pos: [1, 0, 0], v: [0, 0, 1], alt: 0, speed: 0, ok: false, up: false, el: -90, az: 0, km: 0, near: 0, ring0: -1, seed: i * .37 % 1, sx: 0, sy: 0, vis: false }; }).filter(s => s.g);
  const n = sats.length; ringData = new Float32Array(n * (SEGS + 1) * 4 + 4); ringMesh = mesh(ringData, 4, [[0, 4, 0, 1], [1, 4, 4, 1]], gl.DYNAMIC_DRAW); inkData = new Float32Array(n * 8); inkTex = gl.createTexture(); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, inkTex); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, 2, n); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  nodeRoom(); if (old) { selected = sats.find(s => s.name === old) || null; if (follow && selected) follow = selected; else release(); if (!selected) emit('select', null); } plan.restart(); emit('fleet');
}
const scrap = m => { if (m) { gl.deleteBuffer(m.buffer); gl.deleteVertexArray(m.vao); } };
const nodeRoom = () => { const n = (sats.length + 8 + named.length) * 16; if (nodeData?.length >= n) return; scrap(nodeMesh); nodeData = new Float32Array(n); nodeMesh = mesh(nodeData, 16, [[0, 4, 0, 1], [1, 4, 4, 1], [2, 4, 8, 1], [3, 4, 12, 1]], gl.DYNAMIC_DRAW); };
const sgp4 = (s, ms) => { const r = SAT.sgp4(s.rec, (jd(ms) - s.rec.jdsatepoch) * 1440); return r && r.position ? r : null; };
function fly(s, ms, spin) {                                 /* where it is now, by SGP4, every frame */
  const r = sgp4(s, ms); if (!(s.ok = !!r)) return; const p = r.position, q = r.velocity, c = cos(-spin), k = sin(-spin), x = p.x / RE, y = p.z / RE, z = -p.y / RE, sp = hypot(q.x, q.y, q.z), u = q.x / sp, v = q.z / sp, w = -q.y / sp;
  s.pos[0] = x * c + z * k; s.pos[1] = y; s.pos[2] = z * c - x * k; s.v[0] = u * c + w * k; s.v[1] = v; s.v[2] = w * c - u * k; s.speed = sp; const R = hypot(p.x, p.y, p.z), sl = p.z / R; s.r = R / RE; s.alt = R - 6378.137 * (1 - .00335281 * sl * sl); s.phase = (ms - s.ring0) / s.period;
}
function decodedOrbit(id, row, k = 'receipt', g = HEARD) {
  const rec = SAT.twoline2satrec(row[2], row[3]);
  if (+rec.satnum !== id || rec.error || !Number.isFinite(rec.no) || rec.no <= 0) return null;
  const epoch = (rec.jdsatepoch - 2440587.5) * 864e5, age = Date.now() - epoch;
  if (!Number.isFinite(age) || age < -144e5 || age > 2592e5) return null;
  const q = { k, g, rec, name: row[1], id, pos: [1, 0, 0], v: [0, 0, 1], ok: false, period: TAU / rec.no * 6e4, incl: rec.inclo / D, epoch, cospar: row[2].slice(9, 17).trim(), size: 40, sx: 0, sy: 0, vis: false, up: false, cue: false, box: null };
  fly(q, Date.now(), gmst(Date.now()));
  return q.ok ? q : null;
}
/* recently decoded craft fly on their own exact orbits, beside the planning sample and never counted in it. Real time only, and only until each one expires */
const HEARD = { layer: 'starlink', c: '#A4FCD7', ink: ink('#3DF5A6') }; let receipts = [], heard = [];
const receiptLive = () => clock.warp === 1 && !clock.back && abs(clock.off) < 1000;
function hear(spin, sky) {
  for (const q of receipts) q.vis = q.up = q.cue = false;
  heard = receiptLive() && layers.starlink ? receipts.filter(q => Date.now() < q.expiry) : [];
  for (const q of heard) { fly(q, clock.now, spin); if (q.ok && site) { sight(q, site); q.up = !!sky && q.el >= MASK; } }
  for (const s of sats) s.heard = heard.some(q => q.ok && q.id === s.id);
}
function focusReceipt(q) {
  const now = Date.now(); fly(q, now, gmst(now)); if (!q.ok) return;
  select(null); if (wants2d) LTS.setMap(false); moved = true;
  go({ lat: latOf(q.pos), lon: lonOf(q.pos), head: 0, tilt: 0, z: log(1.22), lift: 0 }, 5);
}
function trace(s, i, ms) {                                  /* one turn around the Earth, kept in inertial space: the GPU only has to rotate it */
  s.ring0 = ms; let o = i * (SEGS + 1) * 4; const from = o; for (let j = 0; j <= SEGS; j++) { const u = j / SEGS - .5, r = sgp4(s, ms + u * s.period), p = r ? r.position : { x: 0, y: 0, z: 0 }; ringData[o++] = p.x / RE; ringData[o++] = p.z / RE; ringData[o++] = -p.y / RE; ringData[o++] = u; } for (let k = 0; k < 3; k++) { const gap = ringData[o - 4 + k] - ringData[from + k]; for (let j = 0; j <= SEGS; j++) { const u = j / SEGS - .5, w = ease(.30, .5, abs(u)) * .5; if (w) ringData[from + j * 4 + k] += (u < 0 ? gap : -gap) * w; } } ringMesh.put(ringData.subarray(from, o), from);
}

/* ---------- ground stations ---------- */
const cellOf = g => /^[A-R]{2}\d{2}$/.test(g) ? { lat: (g.charCodeAt(1) - 65) * 10 + +g[3] - 89.5, lon: (g.charCodeAt(0) - 65) * 20 + 2 * g[2] - 179 } : null;
const gridOf = (lat, lon) => { const x = clamp((((lon + 180) % 360 + 360) % 360), 0, 359.999), y = clamp(lat + 90, 0, 179.999); return String.fromCharCode(65 + floor(x / 20), 65 + floor(y / 10)) + floor(x % 20 / 2) + floor(y % 10); };
let posts = [], postMesh = null, areaMesh = null;
function outline(list) {
  if (!list.length) return null;
  // Each outline is exactly the published 2° × 1° cell, not a signal-range estimate.
  const a = [];
  for (const q of list) {
    const x = q.lon / D, y = q.lat / D;
    for (const [lon, lat, end] of [[x-1,y-.5,0],[x,y-.5,0],[x+1,y-.5,0],[x+1,y+.5,0],[x,y+.5,0],[x-1,y+.5,0],[x-1,y-.5,1]]) a.push(...mul(dir(lat * D, lon * D), 1.00135), end);
  }
  return Object.assign(mesh(new Float32Array(a), 4, [[0, 4, 0, 1], [1, 4, 4, 1]]), { n: a.length / 4 - 1 });
}
const beacons = (list, ink) => { const a = new Float32Array(max(1, list.length) * 8); list.forEach((p, i) => a.set([...p.pos, 1, ...ink, 1], i * 8)); return Object.assign(mesh(a, 8, [[0, 4, 0, 1], [1, 4, 4, 1]], gl.DYNAMIC_DRAW), { data: a }); };
function stations(cells) { posts = cells.map(([name, value]) => { const c = cellOf(name); return c && { k: 'ground', name, value, lat: c.lat * D, lon: c.lon * D, pos: dir(c.lat * D, c.lon * D), sx: 0, sy: 0, vis: false }; }).filter(Boolean); scrap(postMesh); scrap(areaMesh); postMesh = beacons(posts, POST); areaMesh = outline(posts); if (selected?.k === 'ground') select(posts.find(p => p.name === selected.name) || null, false); if (hover?.k === 'ground') hover = null; emit('fleet'); }

/* ---------- public stations ---------- */
/* What single operators chose to show, as station.js hands it over. A beacon stands in the middle of each cell that they report, which is nobody's place, and from it a line goes to every craft that was decoded there. Those craft fly on the elements of the same answer, unless the sample or a receipt flies them already. All of it in real time only, and each part no longer than its own expiry.
   spot: the station that somebody picked, as its cell and the craft that it decoded. Those stand out and everything else steps back */
const PUBLIC = { layer: 'starlink', c: '#5CE6FF', ink: ink('#1BD6FF') }, ARC = 48; let shared = [], named = [], links = [], fresh = [], lit = [], live = [], freshKey = '', cellArea = null, cellPosts = null, linkData = null, linkMesh = null, spot = null; const inSpot = l => !spot || l.cell.name === spot.name && spot.ids.has(l.q.id);
function setPublicStations(list) {
  const old = new Map(named.map(q => [q.id, q])), at = new Map(), craft = new Map(), line = new Map();
  for (const s of list) {
    const c = cellOf(s.grid); if (!c) continue;                /* it shows no cell, so it has no place on the globe */
    const cell = at.get(s.grid) || { k: 'cell', g: PUBLIC, name: s.grid, lat: c.lat * D, lon: c.lon * D, pos: mul(dir(c.lat * D, c.lon * D), 1.0015), stations: [], until: 0, box: null, sx: 0, sy: 0, vis: false }; at.set(s.grid, cell); cell.stations.push(s); cell.until = max(cell.until, s.until);
    for (const { id, until, orbit } of s.craft) {
      let q = craft.get(id); if (!q && orbit) { q = old.get(id); if (q?.row[2] !== orbit[2]) q = decodedOrbit(id, orbit, 'named', PUBLIC); if (q) craft.set(id, Object.assign(q, { row: orbit, at: null })); } if (!q) continue;
      const key = `${s.grid} ${id}`, l = line.get(key); if (!l || until > l.until) line.set(key, { cell, q, until, close: s.close });
    }
  }
  shared = [...at.values()]; named = [...craft.values()]; links = [...line.values()]; nodeRoom(); linkRoom(links.length);
}
const linkRoom = n => { if (linkData?.length >= n * 8) return; scrap(linkMesh); linkData = new Float32Array(max(16, n) * 8); linkMesh = mesh(linkData, 8, [[0, 4, 0, ARC], [1, 4, 4, ARC]], gl.DYNAMIC_DRAW); };
/* a cell and all that its lines lead to, with a station picked only the lines of that one: the camera looks at the middle of them, from where every one is in view. less, aside: the height and the width that something over the picture takes away. The flat map shows the whole world, with the cell in the middle */
function focusCell(name, less = 0, aside = 0) {
  const c = cellOf(name); if (!c) return; if (wants2d) { select(null); moved = true; return go({ lat: 0, lon: c.lon * D, head: 0, tilt: 0, z: fit2d(), lift: 0 }, 5); }
  const now = Date.now(), spin = gmst(now), all = [dir(c.lat * D, c.lon * D)]; for (const l of links) if (l.cell.name === name && now < l.until && inSpot(l)) { fly(l.q, now, spin); if (l.q.ok) all.push(l.q.pos); }
  let u = all[0]; for (let i = 2; i < 80; i++) { const p = all.reduce((a, b) => dot(b, u) / len(b) < dot(a, u) / len(a) ? b : a); u = norm(add(u, add(norm(p), u, -1), 1 / i)); }   /* the middle of the smallest circle around them */
  const la = latOf(u), lo = lonOf(u), e = eastOf(lo), n = northOf(la, lo), w = W - (W < 700 ? 90 : 320) - aside, h = max(H - 250 - less, H * .3), far = max(...all.map(p => max(abs(dot(p, e)) / w, abs(dot(p, n)) / h) * H / tan(17 * D) + dot(p, u) - 1));   /* w, h: the room between the header, the spectrum and the names */
  select(null); moved = true; go({ lat: la, lon: lo, head: 0, tilt: 0, z: log(clamp(far, 2.5, 9)), lift: 0 }, 5);
}
function share(spin, sky) {
  const now = Date.now(), on = receiptLive() && layers.ground; for (const s of [...sats, ...heard]) s.named = null; for (const q of named) { q.at = null; q.vis = q.up = q.spot = false; } for (const c of shared) c.vis = false;
  fresh = shared.filter(c => now < c.until); lit = on ? fresh : []; live = on && layers.starlink ? links.filter(l => now < l.until) : []; if (spot) for (const l of live) if (inSpot(l)) l.q.spot = true;
  for (const { q } of live) if (!q.at) { const twin = heard.find(h => h.ok && h.id === q.id) || sats.find(s => s.ok && s.id === q.id); q.at = twin || q; if (twin) twin.named = q; else { fly(q, clock.now, spin); if (q.ok && site) { sight(q, site); q.up = !!sky && q.el >= MASK; } } }
  live = live.filter(l => l.q.at.ok); const key = fresh.map(c => c.name).join(); if (key !== freshKey) { freshKey = key; scrap(cellArea); scrap(cellPosts); cellArea = outline(fresh); cellPosts = beacons(fresh, PUBLIC.ink); emit('cells'); }
}

/* ---------- your sky ---------- */
let site = null, grow = 0; const reach = (h, el = MASK) => acos(clamp(cos(el) / (1 + h / RE), -1, 1)) - el;   /* ground distance at which a craft at height h stands el above the horizon */
const basis = (lat, lon) => { const e = eastOf(lon), n = northOf(lat, lon), u = dir(lat, lon); return { e, n, u, m: new Float32Array([...e, ...n, ...u]) }; };
const siteAt = (lat, lon, how, name) => { const p = SAT.geodeticToEcf({ latitude: lat * D, longitude: lon * D, height: .1 }), b = basis(lat * D, lon * D); return { lat: lat * D, lon: lon * D, how, grid: gridOf(lat, lon), name: name || '', ...b, km: [p.x, p.z, -p.y], pos: mul(b.u, 1.0015) }; };
function place(lat, lon, how, name) { site = siteAt(lat, lon, how, name); layers.sky = true; grow = 0; plan.restart(); setWarp(1); emit('layers'); emit('site'); home('sky'); }
const sight = (s, at) => { const x = s.pos[0] * RE - at.km[0], y = s.pos[1] * RE - at.km[1], z = s.pos[2] * RE - at.km[2], d = hypot(x, y, z), u = at.u, e = at.e, n = at.n; s.km = d; s.el = asin((x * u[0] + y * u[1] + z * u[2]) / d); s.az = (atan2(x * e[0] + z * e[2], x * n[0] + y * n[1] + z * n[2]) + TAU) % TAU; };
/* elevation, bearing and distance of one craft at any time, without touching what is on screen */
const probe = (s, at, ms) => { const r = sgp4(s, ms); if (!r) return null; const g = -gmst(ms), c = cos(g), k = sin(g), p = r.position, q = { pos: [(p.x * c - p.y * k) / RE, p.z / RE, (-p.y * c - p.x * k) / RE] }; sight(q, at); return q; };
const kmOf = p => { const la = latOf(p), lo = lonOf(p), q = SAT.geodeticToEcf({ latitude: la, longitude: lo, height: 0 }); return { ...basis(la, lo), km: [q.x, q.z, -q.y] }; };
/* coming passes, worked out in slices of a millisecond so no frame waits for them */
const plan = { list: [], until: 0, run: null, done: false, restart() { plan.run = site ? plan.steps(clock.now) : null; plan.list = []; plan.done = false; }, *steps(t0) {
  const out = [], span = 12 * 36e5; let n = 0; for (const s of sats) { if (s.k === 'geo') continue; let was = -1, rise = 0, top = 0, topAt = 0, azIn = 0; for (let t = t0 - 9e5; t < t0 + span; ) { const q = probe(s, site, t); if (++n % 12 === 0) yield; if (!q) break;
      if (q.el >= MASK) { if (was < 0) { let a = t - 3e4, b = t; for (let i = 0; i < 6; i++) { const m = (a + b) / 2; (probe(s, site, m)?.el ?? -1) >= MASK ? b = m : a = m; } rise = b; azIn = probe(s, site, b).az; top = 0; } if (q.el > top) { top = q.el; topAt = t; } was = 1; t += 15e3; }
      else { if (was > 0) { let a = t - 15e3, b = t; for (let i = 0; i < 5; i++) { const m = (a + b) / 2; (probe(s, site, m)?.el ?? -1) >= MASK ? a = m : b = m; } for (let lo = max(rise, topAt - 16e3), hi = min(a, topAt + 16e3), i = 0; i < 14; i++) { const p = lo + (hi - lo) / 3, q = hi - (hi - lo) / 3, P = probe(s, site, p).el, Q = probe(s, site, q).el; if (P > Q) hi = q; else lo = p; if (max(P, Q) > top) { top = max(P, Q); topAt = P > Q ? p : q; } } out.push({ s, rise, set: a, top, topAt, azIn, azOut: probe(s, site, a).az }); } was = -1; t += q.el < -30 * D ? 18e4 : q.el < -5 * D ? 6e4 : q.el < MASK - 3 * D ? 3e4 : 4e3; } } }
  plan.list = out.sort((a, b) => a.rise - b.rise); plan.until = t0 + span; plan.done = true; emit('passes'); },
  work() { if (site && plan.done && clock.now > plan.until - 6 * 36e5) { plan.run = plan.steps(clock.now); plan.done = false; } if (!plan.run) return; const t = performance.now(); while (performance.now() - t < 1.1) if (plan.run.next().done) { plan.run = null; break; } } };
const nextPass = s => { const now = clock.now; if (!site) return null; if (s.k === 'geo') return s.el >= MASK ? { always: true } : { never: true }; const p = plan.list.find(q => q.s === s && q.set > now); return p || (plan.done ? { never: true } : null); };

/* ---------- camera ---------- */
const guess = -new Date().getTimezoneOffset() * 60 / 86400 * TAU;    /* longitude from the clock's time zone, a start without asking for anything */
const START = { z: log(4.3), lat: 22 * D }, cam = { lon: guess, lat: START.lat, z: log(9), tilt: 0, head: 0, mix: 0, map: 0, ox: 0, oy: 0, lift: 0 }, goal = { ...cam, z: START.z }, speed = Object.fromEntries(Object.keys(cam).map(k => [k, 0])), LAG = { lon: .085, lat: .085, z: .15, tilt: .14, head: .14, mix: .42, map: .46, ox: .32, oy: .32, lift: .4 };
const SOLO = new Set(['map', 'mix', 'ox', 'oy', 'lift']); let pace = 1, W = 0, H = 0, selected = null, hover = null, remote = null, follow = null, focus = { u: [1, 0, 0], r: 1, th: 0 }, origin = focus, anchor = null, moved = false, wants2d = false, flying = true, opticalRange = null, spinX = 0, spinY = 0, pushX = 0, pushY = 0;
const view = { eye: [0, 0, 5], right: [1, 0, 0], up: [0, 1, 0], fwd: [0, 0, -1], vp: new Float32Array(16), fov: .6, px: 1, alt: 4, w: 1, h: 1, map: false, tx: 1, ty: 1 };
const M = { lon0: 0, k: .62, B: new Float32Array(9), r: [1, 0, 0], n: [0, 0, 1] };
const autoTilt = z => lerp(0, 58, ease(log(2.3), log(.62), z)) * D + lerp(0, 9, ease(log(.6), log(.2), z)) * D, LIM = () => follow ? [log(.030), log(30)] : wants2d ? [log(.28), log(7.2)] : [log(.16), log(30)];
/* critically damped: every move starts and lands softly, whatever the frame rate */
function glide(k, dt) { const w = 2 / (LAG[k] * (SOLO.has(k) ? 1 : pace)), x = w * dt, e = 1 / (1 + x + .48 * x * x + .235 * x * x * x), d = cam[k] - goal[k], t = (speed[k] + w * d) * dt; speed[k] = (speed[k] - w * t) * e; cam[k] = goal[k] + (d + t) * e; }
function go(q, slow = 5) { flying = true; pace = calm ? .2 : slow; anchor = opticalRange = null; halt(); q = { ...q }; for (const k of ['lon', 'head']) if (q[k] !== undefined) q[k] = cam[k] + wrap(q[k] - cam[k]); Object.assign(goal, q); }
const halt = () => { spinX = spinY = pushX = pushY = 0; };
/* a drag or a zoom takes the camera over at once: a flight ends where it is, and only levels itself */
const takeOver = () => { if (!flying) return; flying = false; for (const k of ['lat', 'lon', 'z']) { goal[k] = cam[k]; speed[k] = 0; } };
/* turn the globe until the ground at h is where the ground at p is now. North stays up, except near the poles: there the globe rolls freely under the hand, straight across */
function bring(h, p) {
  const n = northOf(cam.lat, cam.lon), e = eastOf(cam.lon), u = dir(cam.lat, cam.lon), c = cos(cam.head), s = sin(cam.head), ahead = add(mul(n, c), e, s), right = add(mul(e, c), n, -s);
  const w = cross(h, p), k = 1 + dot(h, p); if (k < 1e-6 || dot(w, w) < 1e-18) return; const roll = v => add(add(v, cross(w, v)), cross(w, cross(w, v)), 1 / k), U = roll(u), A = roll(ahead), la = latOf(U), lo = lonOf(U);
  const turned = wrap(atan2(dot(A, eastOf(lo)), dot(A, northOf(la, lo))) - cam.head) * ease(66 * D, 82 * D, max(abs(cam.lat), abs(la))), H = cam.head + turned;
  const x = dot(h, ahead), y = dot(h, right), a = dot(h, u), b = x * cos(H) - y * sin(H), top = atan2(a, b), off = acos(clamp(p[1] / (hypot(a, b) || 1), -1, 1)), lat = clamp([top - off, top + off].sort((i, j) => abs(wrap(i - la)) - abs(wrap(j - la)))[0], -PI / 2, PI / 2);
  cam.lon = goal.lon = cam.lon + wrap(lonOf(p) - atan2(x * sin(H) + y * cos(H), a * cos(lat) - b * sin(lat)) - cam.lon); cam.lat = goal.lat = lat; cam.head = H; goal.head += turned;
}
function home(which) {
  if (which === 'sky' && site) { release(); go({ lat: site.lat - 3.2 * D, lon: site.lon, z: log(W < 700 ? 1.5 : .80), tilt: W < 700 ? 20 * D : 0, head: 0 }, 6.5); }
  else if (which === 'geo') { release(); go({ lat: 27 * D, lon: -96 * D, z: log(W < 700 ? 32 : 24), tilt: 0, head: 0 }, 6.5); }
  else { select(null); go({ lat: START.lat, lon: goal.lon, z: START.z + (W < 700 ? .28 : 0), tilt: 0, head: 0 }, 6); }
}
function release() { if (!follow) return; follow = null; cam.lat = goal.lat = latOf(focus.u); cam.lon = goal.lon = lonOf(focus.u); cam.lift = focus.r - 1; goal.lift = goal.mix = 0; cam.tilt = focus.th - autoTilt(opticalRange ?? cam.z); goal.tilt = 0; goal.head = round(cam.head / TAU) * TAU; if (exp(goal.z) < .5) goal.z = log(.9); }
/* a hand on the globe leaves the craft without diving to the ground under it. The craft stays chosen: Follow goes back to it */
const free = () => { if (!follow) return; const far = log(exp(goal.z) + focus.r - 1); release(); goal.z = max(goal.z, far); };
const course = s => { const b = basis(latOf(s.pos), lonOf(s.pos)); return atan2(dot(s.v, b.e), dot(s.v, b.n)); }; let steer = null;
function chase(s) { if (!s || s.k === 'ground') return; origin = { ...focus }; follow = s; steer = null; cam.mix = speed.mix = 0; goal.mix = 1; cam.tilt = goal.tilt = speed.tilt = 0; const h = course(s) + (s.k === 'geo' ? .5 : 47 * D); go({ z: log(s.k === 'geo' ? .42 : .24), head: h }, 6.5); }
function select(s, flyThere = true) { if (s === selected && s) { if (flyThere && s.k !== 'ground' && follow !== s) chase(s); return; } const was = selected; selected = s; if (!s) release(); else if (flyThere) { if (s.k === 'ground') { release(); go({ lat: s.lat, lon: s.lon, z: min(goal.z, log(1.25)) }, 6); } else chase(s); } if (was !== s) emit('select', s); }

function look3(eye, fwd, up, fov, near, far) {
  const right = norm(cross(fwd, up)), u = cross(right, fwd), f = 1 / tan(fov / 2), a = W / H, z = (far + near) / (near - far), w = 2 * far * near / (near - far), sx = cam.ox / W * 2, sy = cam.oy / H * 2, X = [right[0], right[1], right[2], -dot(right, eye)], Y = [u[0], u[1], u[2], -dot(u, eye)], Z = [-fwd[0], -fwd[1], -fwd[2], dot(fwd, eye)], m = view.vp;
  for (let i = 0; i < 4; i++) { m[i * 4] = f / a * X[i] - sx * Z[i]; m[i * 4 + 1] = f * Y[i] - sy * Z[i]; m[i * 4 + 2] = z * Z[i] + (i === 3 ? w : 0); m[i * 4 + 3] = -Z[i]; } Object.assign(view, { eye, right, up: u, fwd, fov, tx: a / f, ty: 1 / f, px: 2 * tan(fov / 2) / H, w: W, h: H, sx, sy });
}
function pose() {
  const rg = exp(cam.z), optics = opticalRange ?? cam.z; let u = dir(cam.lat, cam.lon), r = 1 + cam.lift, la = cam.lat, lo = cam.lon, th = clamp(autoTilt(optics) + cam.tilt, 0, 84 * D);
  if (follow && follow.ok) { const f = clamp(cam.mix, 0, 1), R = len(follow.pos); u = norm(blend(origin.u, mul(follow.pos, 1 / R), f)); la = latOf(u); lo = lonOf(u); r = lerp(origin.r, R, f); th = lerp(origin.th, clamp(77 * D - lerp(0, 55 * D, ease(log(.5), log(3), optics)) + cam.tilt, 0, 96 * D), f); }
  const F = mul(u, r); focus = { u, r, th };
  const n = northOf(la, lo), e = eastOf(lo), hd = add(mul(n, cos(cam.head)), e, sin(cam.head)); let eye = add(F, add(mul(u, cos(th)), hd, -sin(th)), rg), up = add(mul(hd, cos(th)), u, sin(th)), at = F; if (len(eye) < 1.012) eye = mul(norm(eye), 1.012);
  let fov = lerp(50, 34, ease(log(.55), log(3.6), optics)) * D; const f = ease(0, 1, cam.map); view.map = f > .5; M.f = f;
  M.lon0 = cam.lon; M.r = eastOf(M.lon0); M.n = dir(0, M.lon0); M.B.set([...M.r, 0, 1, 0, ...M.n]); if (f > 0) { const t = [0, cam.lat * M.k, 0]; eye = blend(eye, add(t, M.n, rg), f); at = blend(at, t, f); up = norm(blend(up, [0, 1, 0], f)); fov = lerp(fov, 34 * D, f); }
  view.alt = view.map ? rg : len(eye) - 1; const clear = max(.004, view.map ? rg * .5 : view.alt); look3(eye, norm(add(at, eye, -1)), up, fov, clamp(min(clear, follow ? rg * .3 : 9) * .3, .002, .6), 90);
}
/* a place on the ground under a point of the screen */
function ray(x, y) { const nx = (x / W * 2 - 1 - view.sx) * view.tx, ny = (1 - y / H * 2 - view.sy) * view.ty; return norm([0, 1, 2].map(i => view.fwd[i] + view.right[i] * nx + view.up[i] * ny)); }
function under(x, y) { const d = ray(x, y), o = view.eye; if (view.map) { const t = -dot(o, M.n) / dot(d, M.n), p = add(o, d, t), a = dot(p, M.r) / M.k, b = p[1] / M.k; return t > 0 && abs(a) <= PI && abs(b) <= PI / 2 ? dir(b, M.lon0 + a) : null; } const b = dot(o, d), c = dot(o, o) - 1, h = b * b - c; return h > 0 && b < 0 ? norm(add(o, d, -b - sqrt(h))) : null; }
const flat = p => { if (!M.f) return p; const r = len(p), l = wrap(lonOf(p) - M.lon0), q = [l * M.k, asin(clamp(p[1] / r, -1, 1)) * M.k, min((r - 1) * .05, .008)]; return blend(p, [M.r[0] * q[0] + M.n[0] * q[2], q[1], M.r[2] * q[0] + M.n[2] * q[2]], M.f); };
const scr = [0, 0, 0]; function project(p) { const q = flat(p), m = view.vp, w = m[3] * q[0] + m[7] * q[1] + m[11] * q[2] + m[15]; if (w < .002) return null; scr[0] = ((m[0] * q[0] + m[4] * q[1] + m[8] * q[2] + m[12]) / w + 1) / 2 * W; scr[1] = (1 - (m[1] * q[0] + m[5] * q[1] + m[9] * q[2] + m[13]) / w) / 2 * H; scr[2] = w; return scr; }
const hidden = p => { if (view.map) return false; const o = view.eye, d = add(p, o, -1), L = len(d), b = dot(o, d) / L, c = dot(o, o) - .9985, h = b * b - c; return h > 0 && -b - sqrt(h) > 0 && -b - sqrt(h) < L - .002; };

function drive(dt) {
  if (look.spin && !calm && !moved && !follow && !wants2d && !layers.sky) goal.lon += dt * .0105;
  if (abs(spinX) + abs(spinY) > 1e-5 && !fingers.size) { pushX += spinX * dt; pushY += spinY * dt; const k = exp(-dt * 3.4); spinX *= k; spinY *= k; }
  if (follow && follow.ok && follow.k !== 'geo') { const c = course(follow); if (steer !== null) { const d = wrap(c - steer); cam.head += d; goal.head += d; } steer = c; }   /* beside a craft the view turns with its flight */
  for (const k in goal) glide(k, dt);
  if (abs(pushX) + abs(pushY) > 1e-7 && !follow) { const k = 1 - exp(-dt / .04), x = pushX * k, y = pushY * k; pushX -= x; pushY -= y;
    if (wants2d) { cam.lon = goal.lon = cam.lon + x; cam.lat = goal.lat = clamp(cam.lat + y, -86 * D, 86 * D); }
    else { const u = dir(cam.lat, cam.lon), n = northOf(cam.lat, cam.lon), e = eastOf(cam.lon), c = cos(cam.head), s = sin(cam.head); bring(u, norm(add(add(u, e, x * c + y * s), n, y * c - x * s))); } }
  pace = max(1, pace * exp(-dt * .42)); pose();
  if (anchor && wants2d && !follow) { for (let i = 0; i < 2; i++) { const h = under(anchor.x, anchor.y); if (!h || dot(h, norm(add(view.eye, h, -1))) < .2 && !view.map) break; const dy = clamp(latOf(anchor.p) - latOf(h), -.12, .12), dx = clamp(wrap(lonOf(anchor.p) - lonOf(h)), -.2, .2); if (abs(dx) + abs(dy) < 1e-6) break; cam.lat = goal.lat = clamp(cam.lat + dy, -86 * D, 86 * D); cam.lon = goal.lon = cam.lon + dx; pose(); } if (abs(goal.z - cam.z) < 2e-4) anchor = null; }
}

/* ---------- hands ---------- */
const fingers = new Map(), ptr = { x: -1, y: -1, in: false, touch: false }; let pick = false, travel = 0, span = 0, twist = 0, stamp = 0, gesture = 1;
/* 3D zoom is a dolly on the current view axis, not a rotation or a release of Follow. */
const beginZoom = () => {
  takeOver(); if (wants2d) return;
  anchor = null; halt(); opticalRange ??= cam.z;
  for (const k of ['lat', 'lon', 'head', 'tilt', 'lift', 'mix']) { goal[k] = cam[k]; speed[k] = 0; }
};
const zoomBy = (k, x, y, pinching = false) => {
  if (!pinching || wants2d) beginZoom();
  const z = clamp(goal.z + k, ...LIM()); if (z === goal.z) return;
  goal.z = z; pace = 1; moved = true;
  if (wants2d && x !== undefined && !follow) { halt(); const p = under(x, y); anchor = p ? { x, y, p } : null; } else anchor = null;
};
const grab = (dx, dy, dt) => {
  takeOver();
  free();
  const h = under(ptr.x, ptr.y), d = view.map ? exp(cam.z) / M.k : h ? len(add(view.eye, h, -1)) : view.alt * 1.3, k = min(d * view.px, .0065), inc = view.map ? 1 : clamp(h ? dot(h, norm(add(view.eye, h, -1))) : .5, .42, 1), x = -dx * k, y = dy / inc * k;
  pushX += x; pushY += y; if (dt > 0) { spinX = lerp(spinX, x / dt, .45); spinY = lerp(spinY, y / dt, .45); }
};
const near = (list, x, y, r) => { let best = null; for (const s of list) if (s.vis) { const d = hypot(s.sx - x, s.sy - y) - (s.size || 0) * .28; if (d < r) { r = d; best = s; } } return best; };
/* a Received craft answers on its halo and on its whole name tag. So does the cell of a public station, except where a craft is under the pointer. The beacon of another cell under its tag does not count */
const inBox = (q, m) => q.vis && q.box && ptr.x > q.box[0] - m && ptr.x < q.box[0] + q.box[2] + m && ptr.y > q.box[1] - m && ptr.y < q.box[1] + q.box[3] + m, onTag = q => inBox(q, 8);
const atPoint = () => { const q = heard.find(onTag) || near([...heard, ...sats.filter(s => !s.heard), ...named, ...lit], ptr.x, ptr.y, (ptr.touch ? 30 : 19) * max(.9, look.size)); return q && q.k !== 'cell' ? q : lit.find(c => inBox(c, 0)) || q || lit.find(onTag) || (layers.ground ? near(posts, ptr.x, ptr.y, ptr.touch ? 26 : 13) : null); };
const slop = () => ptr.touch ? 12 : 4;                       /* a finger is never quite still: below this it is a tap, above it a drag */
const hands = {
  pointerdown(e) { if (e.button > 2) return; cv.setPointerCapture?.(e.pointerId); cv.focus({ preventScroll: true }); [ptr.x, ptr.y] = [e.clientX, e.clientY]; ptr.touch = e.pointerType === 'touch'; if (!fingers.size) travel = 0; fingers.set(e.pointerId, [e.clientX, e.clientY]); spinX = spinY = 0; stamp = performance.now(); if (fingers.size === 2) { const [a, b] = [...fingers.values()]; span = hypot(a[0] - b[0], a[1] - b[1]); twist = atan2(b[1] - a[1], b[0] - a[0]); if (!wants2d) beginZoom(); travel = 99; } },
  pointermove(e) {
    [ptr.x, ptr.y] = [e.clientX, e.clientY]; ptr.in = true; ptr.touch = e.pointerType === 'touch'; const f = fingers.get(e.pointerId); if (!f) return; const dx = e.clientX - f[0], dy = e.clientY - f[1], now = performance.now(), dt = clamp((now - stamp) / 1000, .004, .1); f[0] = e.clientX; f[1] = e.clientY; travel += abs(dx) + abs(dy); if (travel < slop()) return; stamp = now; moved = true; anchor = null; pace = 1; cv.style.cursor = 'grabbing';
    if (fingers.size === 2) { const [a, b] = [...fingers.values()], d = max(12, hypot(a[0] - b[0], a[1] - b[1])), t = atan2(b[1] - a[1], b[0] - a[0]); zoomBy(log(max(12, span) / d), undefined, undefined, true); span = d; const turn = wrap(t - twist); if (!wants2d && abs(turn) >= 5 * D) { goal.head -= turn; twist = t; } return; }
    if (e.shiftKey || e.ctrlKey || e.buttons & 6) { if (!wants2d) { goal.head += dx * .005; goal.tilt = clamp(goal.tilt - dy * .005, -70 * D, 60 * D); } return; } grab(dx, dy, dt);
  },
  pointerup(e) { if (!fingers.delete(e.pointerId)) return; cv.style.cursor = ''; if (performance.now() - stamp > 70) spinX = spinY = 0; if (travel >= slop() || e.button) return; [ptr.x, ptr.y] = [e.clientX, e.clientY]; if (pick) { const p = under(ptr.x, ptr.y); if (p) { setPick(false); place(latOf(p) / D, lonOf(p) / D, 'map'); } return; } const s = atPoint(), got = s?.k === 'receipt'; moved = true; emit('receipt', got ? s : null); if (got) return; if (s?.k === 'cell' || s?.k === 'named') emit('public', s); else if (s) select(s); else if (selected) select(null); },
  pointercancel(e) { fingers.delete(e.pointerId); }, lostpointercapture(e) { hands.pointercancel(e); }, pointerleave() { ptr.in = false; }, contextmenu(e) { e.preventDefault(); },
  wheel(e) { e.preventDefault(); const d = clamp(e.deltaY * [1, 16, 320][e.deltaMode || 0], -260, 260); zoomBy(d * (e.ctrlKey ? .0105 : .00185), e.clientX, e.clientY); },
  dblclick(e) { const p = under(e.clientX, e.clientY); if (p && !atPoint()) { moved = true; go({ lat: latOf(p), lon: lonOf(p), z: max(LIM()[0], goal.z - .9) }, 4.5); } },
  gesturestart(e) { e.preventDefault(); gesture = e.scale || 1; }, gesturechange(e) { e.preventDefault(); if (fingers.size) return; zoomBy(-log(e.scale / gesture) * 1.15, e.clientX, e.clientY); gesture = e.scale; }, gestureend(e) { e.preventDefault(); }
};
for (const k in hands) cv.addEventListener(k, hands[k], { passive: false });
addEventListener('keydown', e => { if (/^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName) || document.querySelector('dialog[open]') || e.metaKey || e.ctrlKey || e.altKey) return; const s = 26, k = { ArrowLeft: () => grab(s, 0, 0), ArrowRight: () => grab(-s, 0, 0), ArrowUp: () => grab(0, s, 0), ArrowDown: () => grab(0, -s, 0), '+': () => zoomBy(-.28), '=': () => zoomBy(-.28), '-': () => zoomBy(.28), _: () => zoomBy(.28), 0: () => home(), Escape: () => { if (pick) return setPick(false); if (!selected) emit('leave'); emit('receipt', null); select(null); } }[e.key]; if (!k) return; e.preventDefault(); moved = true; if (e.key.startsWith('Arrow')) { ptr.x = W / 2; ptr.y = H / 2; anchor = null; } k(); });
function setPick(v) { pick = v; document.body.classList.toggle('picking', v); emit('pick', v); }

/* ---------- drawing ---------- */
const GLOW = mul(blend(PUBLIC.ink, [1, 1, 1], .3), 1.7);        /* a craft that a public station decoded shines */
const F = {}, targets = { w: 0 }, NOFADE = [900, 999, 1]; let level = 0, late = 0, trial = null, settled = 0, fails = 0, hud = 1, beamData = new Float32Array(16 * 200), beamN = 0; const beamMesh = mesh(beamData, 16, [[0, 4, 0, 1], [1, 4, 4, 1], [2, 4, 8, 1], [3, 4, 12, 1]], gl.DYNAMIC_DRAW);
const beam = (a, b, ink, alpha, width, kind, seed = 0, rate = 3) => { if (beamN >= 200) return; beamData.set([a[0], a[1], a[2], 0, b[0], b[1], b[2], 1, ink[0], ink[1], ink[2], alpha, width, kind, seed, rate], beamN++ * 16); };
function target(w, h, depth) { const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, half ? gl.RGBA16F : gl.RGBA8, w, h, 0, gl.RGBA, half ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  const f = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); let r = null; if (depth) { r = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, r); gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, r); } return { t, f, r, w, h }; }
/* the picture itself is drawn with four samples per pixel where the machine can, and then flattened into a texture */
const SAMPLES = half ? min(4, max(0, ...(gl.getInternalformatParameter(gl.RENDERBUFFER, gl.RGBA16F, gl.SAMPLES) || [0]))) : 0;
function fine(w, h) { const f = gl.createFramebuffer(), c = gl.createRenderbuffer(), d = gl.createRenderbuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, f); for (const [r, k, a] of [[c, gl.RGBA16F, gl.COLOR_ATTACHMENT0], [d, gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT]]) { gl.bindRenderbuffer(gl.RENDERBUFFER, r); gl.renderbufferStorageMultisample(gl.RENDERBUFFER, SAMPLES, k, w, h); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, a, gl.RENDERBUFFER, r); } return { f, c, d }; }
const drop = t => { if (!t) return; if (t.c) { gl.deleteRenderbuffer(t.c); gl.deleteRenderbuffer(t.d); } gl.deleteTexture(t.t || null); gl.deleteFramebuffer(t.f); if (t.r) gl.deleteRenderbuffer(t.r); };
function size() {
  W = innerWidth; H = innerHeight; const k = min(clamp(devicePixelRatio || 1, touchy ? 1 : 1.6, touchy ? 2 : 3), sqrt(8.4e6 / (W * H))) * [1, .78, .62, .5][level], w = max(2, round(W * k)), h = max(2, round(H * k)); F.uPx = w / W; if (targets.w === w && targets.h === h) return; cv.width = w; cv.height = h; drop(targets.full); drop(targets.fine); (targets.a || []).forEach(drop); (targets.b || []).forEach(drop);
  Object.assign(targets, { w, h, full: target(w, h, true), fine: SAMPLES > 1 && level < 2 ? fine(w, h) : null, a: [1, 2, 3, 4, 5, 6].map(i => target(max(1, w >> i), max(1, h >> i))), b: [1, 2, 3, 4, 5].map(i => target(max(1, w >> i), max(1, h >> i))) });
}
addEventListener('resize', () => { size(); emit('size'); });
/* the shadow a spacecraft throws on itself, for the one beside the camera */
const cast = (() => { const n = touchy ? 1024 : 2048, t = texture(n, n, gl.DEPTH_COMPONENT24, false); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); const f = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, t, 0); gl.drawBuffers([gl.NONE]); gl.readBuffer(gl.NONE); gl.bindFramebuffer(gl.FRAMEBUFFER, null); return { t, f, n }; })();
const circle = (b, lam, r, ink, a, w, n = 256, dash, fade) => { P.circle.set(F, { uB: b.m, uC: [cos(lam), sin(lam), r, 0], uTone: [...ink, a], uW: w, uN: n, uDash: dash || [0, 0], uFade: fade || NOFADE }); quads(null, n); };
const POLE = { m: new Float32Array([0, 0, 1, 1, 0, 0, 0, 1, 0]) };        /* the equator, for the geostationary belt */
const rod = m => { gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0); };

function draw(t, dt) {
  const sun = sunAt(clock.now), spin = gmst(clock.now), alt = view.alt, m = M.f, region = 1 - ease(.55, 1.9, alt), dim = grow > 0 && layers.sky && site ? lerp(1, .62, grow) : 1; shown = min(1, shown + (awake ? dt / 1.1 : 0));
  Object.assign(F, { uVP: view.vp, uEye: view.eye, uSun: sun, uMapO: [M.lon0, M.k, 0], uMapB: M.B, uRes: [targets.w / 2, targets.h / 2], uT: t / 1000 % 3600, uMap: m });
  /* spacecraft near enough for their real shape */
  const craft = []; for (const s of sats) {
    if (!s.ok || !layers[s.g.layer] || m > .5) { s.near = s.size = 0; continue; } if (follow && s !== follow && len(add(s.pos, follow.pos, -1)) < .09) { s.near = 1; s.size = 0; continue; }   /* two at one place, such as XM-5 and SXM-8: only the followed one has a body */
    const d = add(s.pos, view.eye, -1), z = max(.003, dot(d, view.fwd)), mine = s === follow, rg = exp(cam.z), big = mine ? lerp(1, clamp((.24 / rg) ** .62, 1, 3.4), cam.mix) : 1, kin = { stations: 1.3, cubesat: .55, geo: 1.1, weather: .95 }[s.k] || 1;
    const want = (mine ? lerp(62, W < 700 ? 190 : 400, cam.mix) : s.hot || s.up && layers.sky ? 74 : 62) * kin * big * lerp(1, look.size, .6), cap = mine ? lerp(.040, .135, cam.mix) : s.k === 'geo' ? .11 : .042 * look.size, S = min(want * z * view.px, cap), px = S / z / view.px; s.near = models[s.g.model] && dot(d, view.fwd) > 0 ? ease(27, 41, px) : 0; s.size = px * s.near; if (s.near < .02 || hidden(s.pos)) continue; craft.push([s, S]);
  }
  const big = craft.reduce((a, q) => !a || q[0].size > a[0].size ? q : a, null), pose3 = s => { const u = mul(s.pos, 1 / s.r), f = norm(add(s.v, u, -dot(s.v, u))), x = cross(u, f), l = [dot(x, sun), dot(u, sun), dot(f, sun)], a = norm(cross(l, abs(l[1]) < .9 ? [0, 1, 0] : [1, 0, 0])), b = cross(l, a); return { u, B: new Float32Array([...x, ...u, ...f]), L: new Float32Array([a[0], b[0], -l[0], a[1], b[1], -l[1], a[2], b[2], -l[2]]) }; };
  if (big && big[0].size > 70) { const s = big[0]; gl.bindFramebuffer(gl.FRAMEBUFFER, cast.f); gl.viewport(0, 0, cast.n, cast.n); gl.depthMask(true); gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.disable(gl.BLEND); gl.clear(gl.DEPTH_BUFFER_BIT); gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1.5, 2); P.shade.set({ uLB: pose3(s).L }); rod(models[s.g.model]); gl.disable(gl.POLYGON_OFFSET_FILL); }

  gl.bindFramebuffer(gl.FRAMEBUFFER, (targets.fine || targets.full).f); gl.viewport(0, 0, targets.w, targets.h); gl.depthMask(true); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); if (!awake) return finish(); const show = ease(0, 1, shown);
  gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false); gl.disable(gl.DEPTH_TEST);
  P.star.set(F, { uSpin: -spin }); gl.bindVertexArray(stars.vao); gl.drawArrays(gl.POINTS, 0, stars.n);
  /* Earth */
  gl.disable(gl.BLEND); gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.depthMask(true); gl.disable(gl.CULL_FACE); const cell = site && layers.sky ? cellOf(site.grid) : null;
  P.earth.set(F, { uDay: bind('day', T.day), uNight: bind('night', T.night), uCloud: bind('cloud', T.cloud), uL8: bind('l8', T.l8), uN8: bind('n8', T.n8), uC8: bind('c8', T.c8), uTD: bind('td', T.td, gl.TEXTURE_2D_ARRAY), uTN: bind('tn', T.tn, gl.TEXTURE_2D_ARRAY), uPage: bind('page', T.page), uHD: hd.world ? ease(0, 1, hd.mix) : 0, uTile: hd.on ? 1 : 0, uFine: region * (1 - m), uCloudy: look.clouds * lerp(1, .45, m) * (layers.sky && site ? lerp(1, .72, grow) : 1), uDim: dim, uShow: show, uAir: look.air, uLow: ease(1.7, .30, alt), uLamp: lerp(1, .20, ease(1.9, .30, alt)) * look.lamps, uTint: LINE, uGrid: [.035 * ease(3., 1.2, alt), .022 * ease(.95, .45, alt)], uCell: cell ? [cell.lon, cell.lat, grow * ease(2.4, 1.1, alt), 0] : [0, 0, 0, 0] }); gl.bindVertexArray(ground.vao); gl.drawElements(gl.TRIANGLES, ground.n, gl.UNSIGNED_INT, 0);
  gl.enable(gl.BLEND); gl.depthMask(false); if (m < .999) { P.limb.set(F, { uRay: new Float32Array([...mul(view.right, view.tx), ...mul(view.up, view.ty), ...view.fwd]), uShift: [view.sx, view.sy], uShow: show, uAir: look.air }); gl.bindVertexArray(bare); gl.drawArrays(gl.TRIANGLES, 0, 3); }
  /* charts come up as the ground comes close */
  const close = max(region, m * .5), fadeFar = [alt * .8 + .2, alt * 1.6 + 1.1, .08]; const fine = alt < .40; for (const [k, w, a] of [['coast', .8, .13 * close + .05 * m], ['borders', .8, .15 * close + .05 * m], ['states', .7, .09 * ease(1.1, .5, alt)]]) { const q = chartOf(k, fine); if (a <= .004 || !q) continue; P.chart.set(F, { uW: w, uTone: [...LINE, a * show], uDash: [0, 0], uFade: fadeFar }); drawChart(q); }
  for (const [area, ink, w, a] of [[layers.ground && areaMesh, POST, 1.45, .82], [lit.length && cellArea, PUBLIC.ink, 1.6, 1]]) if (area) { P.chart.set(F, { uW: w, uTone: [...ink, a * show], uDash: [0, 0], uFade: NOFADE }); quads(area, area.n); }
  /* your sky */
  beamN = 0; if (site && layers.sky) { grow = min(1, grow + dt / 1.35); const g = 1 - (1 - grow) ** 3, lam = reach(355) * g, h = 355 / RE, slant = sqrt(1 + (1 + h) * (1 + h) - 2 * (1 + h) * cos(lam)), k = g * show, soft = lerp(1, .75, ease(2.5, 6, alt));
    gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(-1, -1); P.floor.set(F, { uB: site.m, uLam: lam, uShow: k * soft, uTone: DOME }); gl.bindVertexArray(disc.vao); gl.drawArrays(gl.TRIANGLES, 0, disc.n); gl.disable(gl.POLYGON_OFFSET_FILL);
    P.dome.set(F, { uB: site.m, uR: slant, uLowest: look.mask, uShow: k * soft, uGrow: grow, uTone: DOME }); gl.bindVertexArray(geodesic.vao); gl.drawArrays(gl.TRIANGLES, 0, geodesic.n);
    circle(site, lam, 1.0012, DOME, .85 * k, 1.3); circle(site, reach(820) * g, 1.0012, DOME, .26 * k, 1, 256, [90, .008]);
    P.tick.set(F, { uB: site.m, uC: [lam * 1.012, .0050, 1.0012, 0], uW: 1, uN: 72, uTone: [...DOME, .60 * k * (1 - m)], uDash: [0, 0], uFade: NOFADE }); quads(null, 72); beam(site.pos, mul(site.u, 1 + slant * .98), DOME, .62 * k * (1 - m), 1, 1); }
  /* orbits */
  const now = clock.now, eyed = follow || hover || remote; let tracedNow = 0; for (let i = 0; i < sats.length; i++) { const s = sats[i], o = i * 8, shownHere = layers[s.g.layer] && s.ok; if (shownHere && (s.ring0 < 0 || abs(s.phase) > .29) && tracedNow < (t < 4000 ? 99 : 3)) { trace(s, i, now); s.phase = 0; tracedNow++; }
    const hot = s === selected ? 2 : s === hover || s === remote ? 1 : 0, mine = s.up ? 1 : 0, geo = s.k === 'geo', iss = s.k === 'stations'; s.hot = hot; const quiet = eyed && !hot ? .5 : 1, dimmed = layers.sky && site && !mine && !hot ? .42 : 1;
    inkData.set([...s.g.ink, geo ? 0 : (hot ? .40 : (iss ? .16 : s.k === 'starlink' ? .040 : .060) * quiet * dimmed) * show * min(1, look.trail * 1.2), s.phase, (geo ? 0 : hot ? 1.45 : (iss ? 1.05 : .72) * quiet * (mine ? 1.3 : dimmed)) * show * look.trail, hot ? 1.7 : iss || mine ? 1.4 : 1.05, hot || mine ? .5 : 0], o); if (s === follow) { const k = lerp(1, .26, cam.mix); inkData[o + 3] *= k; inkData[o + 5] *= k; } }
  gl.activeTexture(gl.TEXTURE15); gl.bindTexture(gl.TEXTURE_2D, inkTex); if (sats.length) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 2, sats.length, gl.RGBA, gl.FLOAT, inkData);
  if (look.trail > 0) { P.orbit.set(F, { uInk: bind('ink', inkTex), uSpin: -spin, uN: SEGS, uTail: 14 / look.reach ** 1.6, uClose: clamp(alt, .02, 3) * .55, uFade: view.map ? NOFADE : [max(.2, len(view.eye) - .7), len(view.eye) + 1.1, .24] }); quads(ringMesh, sats.length * (SEGS + 1) - 1); }
  if (layers.geo) { const k = ease(5.4, 10, alt) * show * (1 - m) + .5 * m, g = GROUPS.geo.ink; if (k > .01) { circle(POLE, PI / 2, 6.6107, g, .30 * k, 1.05, 360, null, [len(view.eye) - 5, len(view.eye) + 7, .35]); P.tick.set(F, { uB: POLE.m, uC: [PI / 2, .004, 6.6107, 0], uW: 1, uN: 72, uTone: [...g, .30 * k * (1 - m)], uDash: [0, 0], uFade: NOFADE }); quads(null, 72); } }
  /* what the chosen craft sees, and where it stands over the ground */
  const eyeing = [selected, hover].find(s => s && GROUPS[s.k]); if (eyeing && eyeing.ok && layers[eyeing.g.layer]) { const p = eyeing.pos, b = basis(latOf(p), lonOf(p)), k = (eyeing === selected ? 1 : .7) * show, c = eyeing.g.ink; circle(b, reach(eyeing.alt), 1.0012, c, .42 * k, 1.1); if (eyeing.k !== 'geo') beam(p, mul(b.u, 1.0005), c, .42 * k * (1 - m), 1, 2); if (layers.ground && eyeing !== follow) for (const q of posts) if (dot(q.pos, b.u) > cos(reach(eyeing.alt))) beam(q.pos, p, c, .42 * k, 1, 0, q.lon, eyeing.k === 'geo' ? 9 : 3); }
  if (selected?.k === 'ground' || hover?.k === 'ground') { const q = selected?.k === 'ground' ? selected : hover; for (const s of sats) if (s.ok && layers[s.g.layer] && dot(q.pos, s.pos) / s.r > cos(reach(s.alt))) beam(q.pos, s.pos, s.g.ink, s.k === 'geo' ? .25 : .60, 1.05, 0, s.seed, s.k === 'geo' ? 9 : 3); }
  // These are sightlines from the viewer's chosen place, never reception.
  const inCone = site && layers.sky ? sats.filter(s => s.up && s.vis && !s.heard && layers[s.g.layer]) : [];
  const important = s => s === selected || s === hover || s === remote;
  const coneCues = [...inCone.filter(important), ...inCone.filter(s => !important(s)).sort((a, b) => b.el - a.el).slice(0, W < 700 ? 2 : 3)];
  for (const s of coneCues) { const hot = important(s); beam(site.pos, s.pos, blend(s.g.ink, [1, 1, 1], hot ? .42 : .18), grow * show * (hot ? .66 : .31), hot ? 1.45 : .95, 0, s.seed, s.k === 'geo' ? 9 : 3); }
  // Received craft above the viewer's cutoff: a brighter line, in the Received colour, from the viewer's own place and never from a receiver. Still a prediction.
  if (site && layers.sky) for (const q of heard.filter(q => q.up && q.vis).sort((a, b) => (b === hover) - (a === hover) || b.el - a.el).slice(0, W < 700 ? 3 : 5)) { const k = grow * show, hot = q === hover; q.cue = true; beam(site.pos, q.pos, HEARD.ink, (hot ? .34 : .24) * k, 17, 0); beam(site.pos, q.pos, HEARD.ink, (hot ? .9 : .7) * k, 6, 0); beam(site.pos, q.pos, blend(HEARD.ink, [1, 1, 1], .55), 1.7 * k, hot ? 3 : 2.3, 0); }
  if (layers.ground) for (const q of posts) beam(q.pos, mul(q.pos, 1 + clamp(alt * .011, .005, .040)), POST, .60 * show * (1 - m), 1.2, 1);
  for (const q of lit) beam(q.pos, mul(q.pos, 1 + clamp(alt * .017, .006, .060)), PUBLIC.ink, (spot && q.name !== spot.name ? .35 : 1.3) * show * (1 - m), 2.2, 1);
  if (beamN) { beamMesh.put(beamData, 0, beamN * 16); P.beam.set(F, { uFade: NOFADE, uNearby: 1 - ease(2, 7, alt) }); quads(beamMesh, beamN); }
  /* one line for every craft that a cell reports, however many there are. In a crowd each gets quieter. What is pointed at stands out, or else the station that was picked */
  if (live.length) { const eye = [hover, selected].find(s => s && live.some(l => l.cell === s || l.q.at === s)), k = show * lerp(1, .5, ease(40, 400, live.length)), loud = l => eye ? l.cell === eye || l.q.at === eye : inSpot(l); live.forEach((l, i) => linkData.set([...l.cell.pos, !eye && !spot ? k : loud(l) ? 1.3 * show : .1 * k, ...l.q.at.pos, 17], i * 8)); linkMesh.put(linkData, 0, live.length * 8); P.link.set(F, { uN: ARC, uTone: PUBLIC.ink, uFlow: calm ? 0 : 1 }); quads(linkMesh, live.length * ARC); }
  for (const [list, m2] of [[layers.ground ? posts : [], postMesh], [lit, cellPosts]]) if (list.length) { list.forEach((p, i) => { m2.data[i * 8 + 3] = p === hover || p === selected || p.k === 'cell' && p.name === spot?.name ? 1.5 : 1; m2.data[i * 8 + 7] = show; }); m2.put(m2.data); P.post.set(F, { uSize: (W < 700 ? 17 : 15) * lerp(1, look.size, .5) * view.px }); quads(m2, list.length); }
  /* spacecraft, lit by the true Sun, by the ground below them and by what they mirror */
  gl.disable(gl.BLEND); gl.depthMask(true); const key = norm(add(add(mul(view.right, .55), view.up, .75), view.fwd, -.45)), rim = norm(add(add(mul(view.right, -.8), view.up, .15), view.fwd, .5));
  for (const [s, S] of craft) { const g = models[s.g.model], { u, B, L } = pose3(s), mu = dot(u, sun), miss = sqrt(max(0, 1 - mu * mu)) * s.r, shade = mu < 0 ? ease(.996, 1.004, miss) : 1; s.lit = lerp(s.lit ?? shade, shade, 1 - exp(-dt * 2));
    P.craft.set(F, { uB: B, uLB: L, uAt: [...s.pos, S / 2], uUp: u, uTone: s.g.ink, uKey: key, uRim: rim, uLit: s.lit, uLamp: look.lamps, uCast: big && s === big[0] && s.size > 70 ? ease(70, 120, s.size) : 0, uGain: s.near * show, uFill: lerp(s === follow ? lerp(1.2, .42, cam.mix) : 1.2, s.k === 'geo' ? .20 : .080, s.lit), uSkin: bind('skin', g.skin, gl.TEXTURE_2D_ARRAY), uShade: bind('shade', cast.t), uDay: bind('day', T.day), uNight: bind('night', T.night), uCloud: bind('cloud', T.cloud) }); rod(g); }
  gl.enable(gl.BLEND); gl.depthMask(false); let nn = 0;
  for (const s of sats) { if (!s.ok || !layers[s.g.layer]) continue; const mine = s.up && layers.sky ? 1 : 0, geo = s.k === 'geo', k = look.size * ({ stations: 1.34, starlink: .92, geo: 1.06, cubesat: .90 }[s.k] || 1) * lerp(1, geo ? 1 : .46, ease(6, 21, alt)) * (W < 700 ? .84 : 1) * (s.hot ? 1.08 : s.named?.spot ? 1.15 : 1), back = spot && !s.named?.spot && !s.hot && s !== follow ? .42 : 1, a = (eyed && !s.hot && s !== follow ? .80 : 1) * (layers.sky && site && !mine && !s.hot ? .60 : 1) * show; nodeData.set([s.pos[0], s.pos[1], s.pos[2], s === follow ? lerp(s.near, 1, cam.mix) : s.near, s.v[0], s.v[1], s.v[2], s.g.glyph, ...(s.named ? GLOW : s.g.ink), (s.named ? show : a) * back, k, s.hot || (s.named?.spot ? 1 : 0), coneCues.includes(s) ? 1 : 0, s.seed], nn++ * 16); }
  for (const q of heard) if (q.vis && !sats.some(s => s.heard && s.id === q.id)) nodeData.set([...q.pos, 0, ...q.v, 0, ...blend(HEARD.ink, [1, 1, 1], .6), show * (spot && !q.named?.spot ? .42 : 1), look.size, q === hover || q.named?.spot ? 1 : 0, 0, 0], nn++ * 16);
  for (const q of named) if (q.at === q && q.ok) nodeData.set([...q.pos, 0, ...q.v, 0, ...GLOW, show * (spot && !q.spot ? .42 : 1), look.size * (W < 700 ? .84 : 1) * (q.spot ? 1.15 : 1), q === hover || q.spot ? 1 : 0, 0, 0], nn++ * 16);
  if (nn) { nodeMesh.put(nodeData, 0, nn * 16); P.node.set(F); quads(nodeMesh, nn); }
  /* the Sun, as far as the Earth leaves it */
  { const b = dot(view.eye, sun), vis = b > 0 ? 1 : ease(1.000, 1.016, sqrt(max(0, dot(view.eye, view.eye) - b * b))); if (vis > 0 && m < .999) { gl.disable(gl.DEPTH_TEST); gl.blendFunc(gl.ONE, gl.ONE); P.sun.set(F, { uVis: vis * show }); quads(null, 1); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); } }
  finish();
}
function finish() {                                         /* glow and tone curve */
  if (targets.fine) { gl.bindFramebuffer(gl.READ_FRAMEBUFFER, targets.fine.f); gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, targets.full.f); gl.blitFramebuffer(0, 0, targets.w, targets.h, 0, 0, targets.w, targets.h, gl.COLOR_BUFFER_BIT, gl.NEAREST); }
  gl.disable(gl.DEPTH_TEST); gl.disable(gl.BLEND); gl.bindVertexArray(bare); const pass = (to, p, u) => { gl.bindFramebuffer(gl.FRAMEBUFFER, to ? to.f : null); gl.viewport(0, 0, to ? to.w : targets.w, to ? to.h : targets.h); p.set(u); gl.drawArrays(gl.TRIANGLES, 0, 3); }; let src = targets.full;
  targets.a.forEach((to, i) => { pass(to, P.down, { uTex: bind('src', src.t), uPix: [1 / src.w, 1 / src.h], uCut: i ? 0 : 1.15 }); src = to; }); for (let i = 4; i >= 0; i--) { pass(targets.b[i], P.up, { uTex: bind('src', src.t), uAdd: bind('add', targets.a[i].t), uPix: [1 / src.w, 1 / src.h] }); src = targets.b[i]; }
  pass(null, P.last, { uTex: bind('src', targets.full.t), uBloom: bind('add', src.t), uGlow: .20, uBox: [W, H, view.floor || 54, (W < 700 ? .66 : .82) * hud] });
}
function warm() {                                           /* draw everything once before it is shown, so that no first use costs a frame */
  const keep = [site, grow, layers.sky, hover, cam.z, shown, lit, live, cellPosts]; linkRoom(1); lit = [{ pos: mul(dir(20 * D, cam.lon), 1.0015) }]; live = [{ cell: lit[0], q: { at: { pos: mul(dir(30 * D, cam.lon), 1.06) } } }]; cellPosts = beacons(lit, PUBLIC.ink); site = siteAt(20, cam.lon / D, 'warm'); layers.sky = true; grow = 1; hover = posts[0]; tick(); const spin = gmst(clock.now); for (const s of sats) fly(s, clock.now, spin); for (const k in lines) { const w = buildChart(k + 0, ['AAgBgBgBA']); while (!w.next().done); }
  for (const z of [log(.3), log(14)]) { cam.z = z; pose(); shown = 0; draw(0, 0); } for (const k in lines) delete drawnLines[k + 0]; scrap(cellPosts); [site, grow, layers.sky, hover, cam.z, shown, lit, live, cellPosts] = keep;
}

/* ---------- frame ---------- */
const stats = { frames: 0, fps: 60, worst: 0, cpu: 0, log: [] }; let prev = 0, raf = 0;
function frame(t) {
  raf = requestAnimationFrame(frame); const gap = t - prev; prev = t; const dt = clamp(gap / 1000, .001, .05), c0 = performance.now(); if (!W) size(); tick(); const spin = gmst(clock.now), sky = site && layers.sky; hud = lerp(hud, document.body.classList.contains('cinema') ? 0 : 1, 1 - exp(-dt * 5));
  for (const s of sats) { fly(s, clock.now, spin); if (s.ok && site) { sight(s, site); s.up = !!sky && s.el >= MASK && layers[s.g.layer]; } else s.up = false; } hear(spin, sky); share(spin, sky);
  drive(dt); for (const q of heard) { const p = q.ok && project(q.pos); q.vis = !!p && !hidden(q.pos); if (p) { q.sx = p[0]; q.sy = p[1]; } } for (const s of sats) { const p = s.ok && layers[s.g.layer] && project(s.pos); s.vis = !!p && !hidden(s.pos); if (p) { s.sx = p[0]; s.sy = p[1]; } } for (const s of posts) { const p = layers.ground && project(s.pos); s.vis = !!p && !hidden(mul(s.pos, 1.002)); if (p) { s.sx = p[0]; s.sy = p[1]; } } for (const s of [...named.filter(q => q.at === q && q.ok), ...lit]) { const p = project(s.pos); s.vis = !!p && !hidden(mul(s.pos, 1.002)); if (p) { s.sx = p[0]; s.sy = p[1]; } }
  const h = ptr.in && !fingers.size && !pick && !ptr.touch ? atPoint() : null; if (h !== hover) { hover = h; cv.style.cursor = h ? 'pointer' : ''; emit('hover', h); }
  stream(t, dt); draw(t, dt); if (drawing && t > 900) drawWork(); else plan.work(); emit('frame', t, dt); const cpu = performance.now() - c0; stats.frames++; stats.cpu = lerp(stats.cpu, cpu, .05); if (gap > 0 && gap < 500) { stats.fps = lerp(stats.fps, 1000 / gap, .05); stats.worst = max(stats.worst * .995, gap); stats.log.push(gap); if (stats.log.length > 1200) stats.log.shift(); late = lerp(late, gap > 21 ? 1 : 0, .02); if (trial && t > trial.t + 2500) { if (late > trial.was - .15) { level--; settled = t + 6e4 * 8 ** fails++; size(); } trial = null; } else if (!trial && t > settled && late > .55 && level < 3 && t > 6000) { trial = { t, was: late }; level++; size(); } }
}
const wake = () => { if (document.hidden) { cancelAnimationFrame(raf); raf = 0; } else if (!raf) { prev = performance.now(); clock.last = Date.now(); raf = requestAnimationFrame(frame); } }; document.addEventListener('visibilitychange', wake);

function paint(name) { const p = PAINT[look.paint = PAINT[name] ? name : 'space']; for (const k in GROUPS) { GROUPS[k].c = p[k]; GROUPS[k].ink = ink(p[k]); } LINE = ink(p.line); DOME = ink(p.dome); POST = ink(p.ground); if (postMesh) { posts.forEach((q, i) => postMesh.data.set([...POST, 1], i * 8 + 4)); } emit('paint', p); }
const fit2d = () => log(max(PI * 2 * M.k / (2 * tan(17 * D) * max(320, W - 2 * abs(goal.ox) - 40) / H), PI * M.k / (2 * tan(17 * D) * max(260, H - 2 * abs(goal.oy) - 110) / H)) * 1.02);
window.LTS = { GROUPS, PAINT, layers, look, clock, view, cam, goal, plan, stats, hd, models, on, D, project, hidden, under, probe, gridOf, cellOf, nextPass, select, chase, home, place, setWarp, setPick, stations, load, decodedOrbit, receiptLive, focusReceipt, setReceipts(v) { receipts = v; }, setPublicStations, focusCell, spotlight(name, ids) { spot = name ? { name, ids } : null; }, linksOf: s => live.filter(l => l.cell === s || l.q === (s.named || s)), kmOf, latOf, lonOf, reach, zoomBy, sunAt, paint, go,
  get MASK() { return MASK; }, get sats() { return sats; }, get posts() { return posts; }, get publicCells() { return fresh; }, get publicCraft() { return named.filter(q => q.at); }, get site() { return site; }, get selected() { return selected; }, get hover() { return hover; }, get follow() { return follow; }, get source() { return source; }, get map() { return wants2d; }, get picking() { return pick; }, get level() { return level; }, get range() { return exp(cam.z); }, get paints() { return PAINT[look.paint]; },
  /* one setting */
  set(k, v) { look[k] = v; if (k === 'mask') { MASK = v * D; plan.restart(); } if (k === 'paint') paint(v); if (k === 'spin' && v) moved = false; },
  zoomTo(z) { beginZoom(); goal.z = clamp(z, ...LIM()); pace = 1; anchor = null; moved = true; }, limits: LIM, point(s) { remote = s; }, shift(x, y, floor) { goal.ox = x; goal.oy = y; view.floor = floor; }, north() { goal.head = round(goal.head / TAU) * TAU; goal.tilt = 0; },
  setLayer(k, v) { layers[k] = v; if (selected && selected.k !== 'ground' && !layers[selected.g.layer] || selected?.k === 'ground' && !layers.ground) select(null); if (k === 'sky') { grow = 0; if (!v) setPick(false); } emit('layers'); },
  setMap(v) { if (v === wants2d) return; wants2d = v; if (v) release(); opticalRange = null; goal.map = v ? 1 : 0; pace = 2; anchor = null; moved = true; if (v) Object.assign(goal, { z: fit2d(), tilt: 0, head: round(goal.head / TAU) * TAU, lat: 0 }); emit('layers'); },
  forget() { setPick(false); site = null; grow = 0; plan.restart(); layers.sky = false; emit('layers'); emit('site'); }
};
paint('space'); load(SEED.tle.rows, 'bundled'); size(); if (W < 700) { START.z += .28; goal.z = START.z; }
/* start in daylight with the edge of the night in sight: at home if the Sun is up there, else over the nearest sunlit continent */
{ const sl = lonOf(sunAt(clock.now)), d = wrap(guess - sl), land = l => min(...[-92, 18, 98].map(c => abs(wrap(l - c * D)))), sides = [sl - 46 * D, sl + 46 * D]; goal.lon = abs(d) < 72 * D ? sl + (sign(d) || 1) * max(abs(d), 30 * D) : sides[+(land(sides[1]) < land(sides[0]))]; cam.lon = goal.lon - .55; cam.lat = goal.lat = START.lat; }
wake();
})();
