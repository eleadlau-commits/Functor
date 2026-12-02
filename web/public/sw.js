const CACHE = 'functor-app';
const SHARE = 'functor-share';

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('message', (e) => {
  if (e.data?.type !== 'cache') return;
  const urls = e.data.urls.filter((u) => new URL(u).origin === location.origin);
  e.waitUntil(
    caches.open(CACHE).then(async (cache) => {
      for (const req of await cache.keys()) {
        if (req.url.includes('/assets/') && !urls.includes(req.url)) await cache.delete(req);
      }
      await Promise.all(urls.map((u) => cache.match(u).then((hit) => hit || cache.add(u).catch(() => {}))));
    }),
  );
});

async function share(request) {
  const form = await request.formData();
  const cache = await caches.open(SHARE);
  let n = 0;
  for (const f of form.getAll('file')) {
    if (typeof f === 'string') continue;
    await cache.put(`/shared/${Date.now()}-${n++}`, new Response(f, { headers: { 'x-name': encodeURIComponent(f.name || 'shared.fn') } }));
  }
  return Response.redirect(new URL('./?shared=1', self.registration.scope).href, 303);
}

async function cacheFirst(request) {
  const hit = await caches.match(request);
  if (hit) return hit;
  const res = await fetch(request);
  if (res.ok) (await caches.open(CACHE)).put(request, res.clone());
  return res;
}

async function networkFirst(request) {
  try {
    const res = await fetch(request);
    if (res.ok) (await caches.open(CACHE)).put(request, res.clone());
    return res;
  } catch (err) {
    const hit = await caches.match(request, { ignoreSearch: request.mode === 'navigate' });
    if (hit) return hit;
    if (request.mode === 'navigate') {
      const home = await caches.match(new URL('./', self.registration.scope).href);
      if (home) return home;
    }
    throw err;
  }
}

self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (url.origin !== location.origin) return;
  if (e.request.method === 'POST' && url.pathname.endsWith('/share')) return e.respondWith(share(e.request));
  if (e.request.method !== 'GET') return;
  e.respondWith(url.pathname.includes('/assets/') ? cacheFirst(e.request) : networkFirst(e.request));
});
