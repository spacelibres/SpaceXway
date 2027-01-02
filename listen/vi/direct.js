;(() => {
  'use strict';
  if (location.hostname !== '127.0.0.1' || location.port !== '8081') return;
  const byId = id => document.getElementById(id);
  const dialog = byId('pair'), panel = byId('sx-direct');
  const integers = new Intl.NumberFormat(document.documentElement.lang);
  if (!dialog || !panel) return;
  let timer, generation = 0, controller;
  function show(v) {
    const state = !v ? 'off' : v.complete ? 'done' : v.online ? 'up' : 'off';
    panel.dataset.state = state;
    const text = panel.dataset[state];
    if (byId('sx-health').textContent !== text) byId('sx-health').textContent = text;
    byId('sx-start').hidden = !!v;
    byId('sx-values').hidden = !v;
    if (!v) return;
    byId('sx-count').textContent = integers.format(v.samples);
    byId('sx-progress').value = v.samples;
    byId('sx-percent').textContent = (v.samples / 65536 * 100).toFixed(1) + '%';
    byId('sx-age').textContent = integers.format(v.age_ms) + ' ms';
    byId('sx-pending').textContent = integers.format(v.backlog);
    byId('sx-peak').textContent = integers.format(v.peak_backlog);
    byId('sx-links').textContent = integers.format(v.registrations);
  }
  async function refresh(epoch) {
    controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 1800);
    let value = null;
    try {
      const response = await fetch('/api/slos', {signal:controller.signal,cache:'no-store',credentials:'omit',redirect:'error'});
      if (response.ok) value = await response.json();
    } catch { /* A closed local receiver is a normal offline state. */ }
    finally { clearTimeout(timeout); }
    if (epoch !== generation) return;
    show(value);
    timer = setTimeout(() => refresh(epoch), 900);
  }
  function sync() {
    generation++;
    clearTimeout(timer);
    controller?.abort();
    show(null);
    if (dialog.open && !document.hidden) refresh(generation);
  }
  new MutationObserver(sync).observe(dialog,{attributes:true,attributeFilter:['open']});
  document.addEventListener('visibilitychange',sync);
  sync();
})();
