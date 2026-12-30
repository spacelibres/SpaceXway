// Language is device-local. Keep explicit links authoritative and keep the URL fragment.
(() => {
  const picker = document.getElementById('sx-language');
  const url = new URL(location.href);
  const key = 'spacexway.language';
  function switchTo(tag, replace) {
    url.searchParams.set('lang', tag);
    try { localStorage.setItem(key, tag); } catch { /* URL still works in private mode */ }
    if (replace) location.replace(url.href);
    else location.assign(url.href);
  }
  picker.addEventListener('change', () => switchTo(picker.value, false));
  window.addEventListener('pageshow', () => { picker.value = document.documentElement.lang; });
  try {
    const saved = localStorage.getItem(key);
    if (!url.searchParams.has('lang') && saved && saved !== picker.value &&
        Array.from(picker.options).some(option => option.value === saved)) switchTo(saved, true);
  } catch { /* Use the server default if browser storage is disabled. */ }
})();
