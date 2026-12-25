// The service worker, registered by main.ts as ./sw.js and built by the `offline` plugin
// (vite.config.ts) as a classic script: it imports nothing at run time and exports nothing. Its
// logic is offline.ts; this file only wires it to the worker's events.
import { type Build, createOffline, parseMessage } from "./offline";

declare const self: ServiceWorkerGlobalScope;

// Replaced by the build record when the plugin writes sw.js [ref:sw-build-record]; used once, so
// that the minifier keeps it as one string.
const offline = createOffline("__BUILD__" as unknown as Build, self.registration.scope, {
  caches,
  fetchUrl: (url, cache) => fetch(url, { cache }),
  fetchRequest: (request: Request) => fetch(request),
});

// No skipWaiting: a new build waits until the page asks for it (update.svelte.ts) or every tab
// of the app has closed. No clients.claim(): a page loaded without a worker stays without one.
self.addEventListener("install", (event) => {
  event.waitUntil(offline.install());
});

self.addEventListener("activate", (event) => {
  event.waitUntil(offline.activate());
});

self.addEventListener("fetch", (event) => {
  const answer = offline.respond(event.request, (work) => {
    event.waitUntil(work);
  });
  if (answer !== undefined) {
    event.respondWith(answer);
  }
});

self.addEventListener("message", (event) => {
  if (parseMessage(event.data)?.kind === "skipWaiting") {
    void self.skipWaiting();
  }
});
