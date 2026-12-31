// Shared palette controls inside the original station settings closure.
const profiles = VI_PRESETS;
const menu = $('sx-menu');
const trigger = $('sx-theme');
const controls = [];
const mix = (a, b, weight) => '#' + [1, 3, 5].map(i => {
  const channel = hex => parseInt(hex.slice(i, i + 2), 16);
  return Math.round(channel(a) * (1 - weight) + channel(b) * weight).toString(16).padStart(2, '0');
}).join('');
if (!profiles.some(p => p.key === S.paint)) {
  S.paint = S.paint === 'gold' ? 'orange' : DEFAULTS.paint;
}
head('VI_LABEL');
const settings = el('div', undefined, 'paints');
box.append(settings);
for (const {key, label, colors:c} of profiles) {
  const lift = (color, weight) => mix(color, c.card, weight);
  L.PAINT[key] = {
    starlink: lift(c.primary, .40), geo: lift(c.accent, .28), stations: c.card,
    weather: lift(c.secondary, .54), cubesat: lift(c.secondary, .28),
    ground: lift(c.primary, .55), line: lift(c.primary, .38),
    dome: lift(c.primary, .60), skyPrimary: c.primaryOnDark, skyAux: c.planetOnDark
  };
  HEAT[key] = [c.deep, mix(c.ink, c.primary, .24), c.primary, lift(c.primary, .44)];
  for (const panel of [settings, menu.querySelector('.paints')]) {
    const b = el('button'), swatch = el('i');
    b.type = 'button';
    b.dataset.theme = key;
    swatch.style.background = 'linear-gradient(115deg,' + c.primary + ' 58%,' + c.secondary + ' 58%)';
    b.append(swatch, el('span', label));
    b.onclick = () => {
      choose('paint', key);
      if (menu.matches(':popover-open')) { menu.hidePopover(); trigger.focus(); }
    };
    panel.append(b);
    controls.push(b);
  }
}
function positionMenu() {
  const rect = trigger.getBoundingClientRect();
  menu.style.top = (rect.bottom + 10) + 'px';
  menu.style.right = Math.max(12, Math.min(innerWidth - rect.right, innerWidth - menu.offsetWidth - 12)) + 'px';
}
menu.addEventListener('toggle', positionMenu);
window.addEventListener('resize', () => { if (menu.matches(':popover-open')) positionMenu(); });
let applied;
refresh.push(() => {
  if (applied === S.paint) return;
  const {key, label, colors, icon} = profiles.find(p => p.key === S.paint);
  applied = key;
  for (const [role, value] of Object.entries(colors)) root.style.setProperty('--vi-' + role, value);
  for (const b of controls) b.setAttribute('aria-pressed', b.dataset.theme === key);
  const uri = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(icon);
  document.querySelectorAll('.sx-icon').forEach(img => { img.src = uri; });
  document.querySelectorAll('link[rel="icon"], link[rel="apple-touch-icon"]').forEach(link => { link.href = uri; });
  document.querySelector('meta[name="theme-color"]').content = colors.deep;
  trigger.title = 'VI_LABEL · ' + label;
  trigger.querySelector('span').textContent = label;
});
