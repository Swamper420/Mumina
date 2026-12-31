// Mumina PWA Service Worker: caches static shell assets, bypasses API/WS/WT/CA routes.
const CACHE = 'mumina-pwa-v10-1';
const SHELL = [
  '/',
  '/index.html',
  '/styles.css',
  '/manifest.webmanifest',
  '/icon.svg',
  '/icon-maskable.png',
  '/js/app.js',
  '/js/admin.js',
  '/js/chat.js',
  '/js/panels.js',
  '/js/channels.js',
  '/js/delivery.js',
  '/js/storage.js',
  '/js/transport.js',
  '/js/voice.js',
  '/js/worklet.js',
  '/js/video.js',
  '/js/shares.js',
  '/js/sharesound.js',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) =>
      cache.addAll(SHELL.map((url) => new Request(url, { cache: 'reload' }))).catch(() => {}),
    ),
  );
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))),
    ),
  );
  self.clients.claim();
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  if (
    event.request.method !== 'GET' ||
    url.pathname.startsWith('/api/') ||
    url.pathname.startsWith('/ws') ||
    url.pathname.startsWith('/wt') ||
    url.pathname.startsWith('/ca.') ||
    url.pathname.startsWith('/setup')
  ) {
    return;
  }
  event.respondWith(
    fetch(event.request)
      .then((resp) => {
        if (resp.ok && url.origin === self.location.origin) {
          const clone = resp.clone();
          caches.open(CACHE).then((c) => c.put(event.request, clone));
        }
        return resp;
      })
      .catch(() => caches.match(event.request)),
  );
});
