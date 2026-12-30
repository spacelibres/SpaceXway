/* Listen to Space: keeps the page usable without a connection. The large detail imagery and the flash tool are kept only once they were used. */
const shell = ["/", "/index.html", "/app.js", "/style.css", "/seed.js", "/station.js", "/satellite.min.js", "/192.png", "/512.png", "/manifest.webmanifest"], cache = "lts-20261228-v17r3-referrer-domains";
self.oninstall = (e) => e.waitUntil(caches.open(cache).then((c) => c.addAll(shell)).then(() => self.skipWaiting()));
self.onactivate = (e) => e.waitUntil(caches.keys().then((all) => Promise.all(all.filter((k) => k.startsWith("lts-") && k !== cache).map((k) => caches.delete(k)))).then(() => self.clients.claim()));
self.onfetch = (e) => {
  const u = new URL(e.request.url); if (e.request.method !== "GET" || u.origin !== location.origin || u.search) return;
  const fresh = () => fetch(e.request).then((r) => { if (r.ok) { const copy = r.clone(); e.waitUntil(caches.open(cache).then((c) => c.put(e.request, copy))); } return r; });
  if (u.pathname === "/marble.js") e.respondWith(caches.match(e.request).then((hit) => hit || fresh()));                         /* imagery does not change */
  else if (shell.includes(u.pathname) || u.pathname === "/serial.js") e.respondWith(fresh().catch(() => caches.match(e.request)));   /* newest first, firmware above all */
};
