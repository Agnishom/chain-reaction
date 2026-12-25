// The kill switch: a worker that undoes sw.js, deployed in its place if sw.js ever misbehaves
// (`web-retired` in flake.nix copies it over sw.js). Removing sw.js from the site would not do:
// browsers keep running an installed worker whose script has gone. This one takes over at once,
// deletes this app's caches and answers nothing, so every request goes to the network. Built as
// a classic script like sw.js, and self-contained: a module shared with sw.ts would become a
// chunk of its own, which a classic script cannot import.

declare const self: ServiceWorkerGlobalScope;
// A module, so that `self` above is this file's own declaration; the build emits no export.
export {};

/** The prefix of this app's caches [ref:cache-prefix]. */
const PREFIX = "chain-reaction/";

self.addEventListener("install", (event) => {
  event.waitUntil(self.skipWaiting());
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(
        names.filter((name) => name.startsWith(PREFIX)).map((name) => caches.delete(name)),
      );
      await self.clients.claim();
    })(),
  );
});
