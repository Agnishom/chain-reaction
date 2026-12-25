import * as fc from "fast-check";
import { describe, expect, it, vi } from "vitest";
import { controlledResponse, responseOf } from "../lib/streams.test-support";
import {
  type Build,
  CACHE_HIT_HEADER,
  type Caches,
  type Fetched,
  NET_CACHE,
  createOffline,
  parseMessage,
  sha256,
  shellCache,
} from "./offline";

const SCOPE = "https://example.test/chain-reaction/";
const PAGE_HTML = "<!doctype html><title>Chain Reaction</title>";
const FILES: Readonly<Record<string, string>> = {
  "index.html": PAGE_HTML,
  "assets/index.js": "console.log(1)",
  "assets/engine.wasm": "engine",
  "assets/net.wasm": "network",
};

async function buildOf(page = PAGE_HTML): Promise<Build> {
  return {
    version: "v2",
    page: await sha256(new TextEncoder().encode(page).buffer),
    precache: ["index.html", "assets/index.js", "assets/engine.wasm"],
    onDemand: ["assets/net.wasm"],
  };
}

/** Caches in memory, as the worker's `caches`, whose entries can be read back. */
function fakeCaches() {
  const store = new Map<string, Map<string, Response>>();
  const keyOf = (key: RequestInfo | URL): string =>
    typeof key === "string" ? key : key instanceof URL ? key.href : key.url;
  const cacheOf = (entries: Map<string, Response>) => ({
    match: (key: RequestInfo | URL) => Promise.resolve(entries.get(keyOf(key))?.clone()),
    // Like the real one, it reads the whole body first, and rejects if the body fails.
    put: async (key: RequestInfo | URL, response: Response) => {
      const body = await response.arrayBuffer();
      entries.set(
        keyOf(key),
        new Response(body, { status: response.status, headers: response.headers }),
      );
    },
    keys: () => Promise.resolve([...entries.keys()].map((url) => new Request(url))),
    delete: (key: RequestInfo | URL) => Promise.resolve(entries.delete(keyOf(key))),
  });
  const caches: Caches = {
    open: (name) => {
      const entries = store.get(name) ?? new Map<string, Response>();
      store.set(name, entries);
      return Promise.resolve(cacheOf(entries));
    },
    keys: () => Promise.resolve([...store.keys()]),
    delete: (name) => Promise.resolve(store.delete(name)),
  };
  return { store, caches };
}

/** A server of FILES at the scope, which records what was fetched with which cache mode. */
function fakeServer(files: Readonly<Record<string, string>> = FILES) {
  const fetched: [string, RequestCache][] = [];
  const serve = (url: string): Response => {
    // Like a static server: the directory is its index.html, and the query is ignored.
    const path = url.startsWith(SCOPE) ? url.slice(SCOPE.length).split("?")[0] : undefined;
    const body = path === undefined ? undefined : files[path === "" ? "index.html" : path];
    return body === undefined
      ? new Response("not found", { status: 404 })
      : new Response(body, { headers: { "content-type": "application/octet-stream" } });
  };
  return {
    fetched,
    fetchUrl: (url: string, cache: RequestCache) => {
      fetched.push([url, cache]);
      return Promise.resolve(serve(url));
    },
    fetchRequest: (request: Fetched) => Promise.resolve(serve(request.url)),
  };
}

const get = (path: string, mode: RequestMode = "cors"): Fetched => ({
  method: "GET",
  url: new URL(path, SCOPE).href,
  mode,
});

async function textOf(answer: Promise<Response> | undefined): Promise<string | undefined> {
  return answer === undefined ? undefined : (await answer).text();
}

const keepNothing = () => undefined;

describe("install", () => {
  it("stores exactly the precache, revalidating the page", async () => {
    const { store, caches } = fakeCaches();
    const server = fakeServer();
    await createOffline(await buildOf(), SCOPE, { caches, ...server }).install();
    const shell = store.get(shellCache("v2"));
    expect([...(shell?.keys() ?? [])].sort()).toEqual(
      ["index.html", "assets/index.js", "assets/engine.wasm"].map((p) => SCOPE + p).sort(),
    );
    expect(server.fetched).toContainEqual([`${SCOPE}index.html`, "no-cache"]);
    expect(server.fetched).toContainEqual([`${SCOPE}assets/index.js`, "default"]);
  });

  it("refuses a page that is not the build's, and keeps nothing", async () => {
    const { store, caches } = fakeCaches();
    const offline = createOffline(await buildOf("<!doctype html>older"), SCOPE, {
      caches,
      ...fakeServer(),
    });
    await expect(offline.install()).rejects.toThrow("not the page of this build");
    expect(store.has(shellCache("v2"))).toBe(false);
  });

  it("retries a missing file once past the HTTP cache, and fails if it is still missing", async () => {
    const { store, caches } = fakeCaches();
    const missing = Object.fromEntries(
      Object.entries(FILES).filter(([path]) => path !== "assets/engine.wasm"),
    );
    const server = fakeServer(missing);
    const offline = createOffline(await buildOf(), SCOPE, { caches, ...server });
    await expect(offline.install()).rejects.toThrow("assets/engine.wasm: 404");
    expect(server.fetched).toContainEqual([`${SCOPE}assets/engine.wasm`, "reload"]);
    expect(store.has(shellCache("v2"))).toBe(false);
  });

  it("succeeds when the retry finds the file", async () => {
    const { store, caches } = fakeCaches();
    const server = fakeServer();
    const fetchUrl = vi
      .fn(server.fetchUrl)
      .mockResolvedValueOnce(new Response("stale", { status: 404 }));
    await createOffline(await buildOf(), SCOPE, { caches, ...server, fetchUrl }).install();
    expect(store.get(shellCache("v2"))?.size).toBe(3);
  });
});

describe("activate", () => {
  const nameArb = fc.oneof(
    fc.string({ maxLength: 4 }).map((v) => shellCache(v)),
    fc.constantFrom(
      shellCache("v2"),
      NET_CACHE,
      "chain-reactionx",
      "chain-reaction-other/shell-v1",
      "other/shell-v1",
      "workbox-precache",
    ),
  );

  it("keeps its own shell and every cache of other sites, and deletes other shells", async () => {
    await fc.assert(
      fc.property(fc.uniqueArray(nameArb, { maxLength: 8 }), async (names) => {
        const { store, caches } = fakeCaches();
        names.forEach((name) => store.set(name, new Map()));
        await createOffline(await buildOf(), SCOPE, { caches, ...fakeServer() }).activate();
        names.forEach((name) => {
          const kept = !name.startsWith(shellCache("")) || name === shellCache("v2");
          expect(store.has(name)).toBe(kept);
        });
      }),
    );
  });

  it("keeps only the files of its own build stored on first use", async () => {
    const { store, caches } = fakeCaches();
    store.set(
      NET_CACHE,
      new Map([
        [`${SCOPE}assets/net.wasm`, new Response("network")],
        [`${SCOPE}assets/net-old.wasm`, new Response("older")],
      ]),
    );
    await createOffline(await buildOf(), SCOPE, { caches, ...fakeServer() }).activate();
    expect([...(store.get(NET_CACHE)?.keys() ?? [])]).toEqual([`${SCOPE}assets/net.wasm`]);
  });
});

describe("respond", () => {
  const requestArb = fc.record({
    method: fc.constantFrom("GET", "POST", "HEAD"),
    origin: fc.constantFrom("https://example.test", "https://other.test"),
    directory: fc.constantFrom("/chain-reaction/", "/chain-reaction-x/", "/", "/other/"),
    path: fc.constantFrom("", "index.html", "assets/index.js", "play", "sw.js"),
    query: fc.constantFrom("", "?a=1"),
    mode: fc.constantFrom<RequestMode>("navigate", "cors", "no-cors", "same-origin"),
  });

  it("leaves to the network exactly what is not its own", async () => {
    const { caches } = fakeCaches();
    const offline = createOffline(await buildOf(), SCOPE, { caches, ...fakeServer() });
    await fc.assert(
      fc.property(requestArb, (r) => {
        const request = {
          method: r.method,
          url: `${r.origin}${r.directory}${r.path}${r.query}`,
          mode: r.mode,
        };
        const own =
          r.method === "GET" &&
          r.origin === "https://example.test" &&
          r.directory === "/chain-reaction/" &&
          (r.mode !== "navigate" || r.path === "" || r.path === "index.html");
        expect(offline.respond(request, keepNothing) !== undefined).toBe(own);
      }),
    );
  });

  it("answers the app's navigations with the stored page, offline", async () => {
    const { caches } = fakeCaches();
    const server = fakeServer();
    await createOffline(await buildOf(), SCOPE, { caches, ...server }).install();
    const offline = createOffline(await buildOf(), SCOPE, {
      caches,
      ...server,
      fetchRequest: () => Promise.reject(new TypeError("offline")),
    });
    for (const path of ["", "index.html", "?join=x", "index.html?a=1"]) {
      expect(await textOf(offline.respond(get(path, "navigate"), keepNothing))).toBe(PAGE_HTML);
    }
    expect(await textOf(offline.respond(get("assets/engine.wasm"), keepNothing))).toBe("engine");
  });

  it("stores the network's module once fetched, and marks it when it answers from the store", async () => {
    const { store, caches } = fakeCaches();
    const offline = createOffline(await buildOf(), SCOPE, { caches, ...fakeServer() });
    const kept: Promise<unknown>[] = [];
    const first = await offline.respond(get("assets/net.wasm"), (work) => kept.push(work));
    expect(first?.headers.get(CACHE_HIT_HEADER)).toBeNull();
    expect(await first?.text()).toBe("network");
    await Promise.all(kept);
    expect(store.get(NET_CACHE)?.has(`${SCOPE}assets/net.wasm`)).toBe(true);
    const again = await offline.respond(get("assets/net.wasm"), keepNothing);
    expect(again?.headers.get(CACHE_HIT_HEADER)).toBe("hit");
    expect(again?.headers.get("content-type")).toBe("application/octet-stream");
    expect(await again?.text()).toBe("network");
  });

  it("does not store any other file it fetches, nor a failed answer", async () => {
    const { store, caches } = fakeCaches();
    const offline = createOffline(await buildOf(), SCOPE, {
      caches,
      ...fakeServer({ "assets/index.js": "script" }),
    });
    const kept: Promise<unknown>[] = [];
    await offline.respond(get("assets/index.js"), (work) => kept.push(work));
    await offline.respond(get("assets/net.wasm"), (work) => kept.push(work));
    expect(kept).toEqual([]);
    expect(store.get(NET_CACHE)?.size ?? 0).toBe(0);
  });

  it("streams the module to the page while it stores it, asking to be kept alive first", async () => {
    const { store, caches } = fakeCaches();
    const body = controlledResponse();
    const offline = createOffline(await buildOf(), SCOPE, {
      caches,
      ...fakeServer(),
      fetchRequest: () => Promise.resolve(body.response),
    });
    const kept: Promise<unknown>[] = [];
    const answer = offline.respond(get("assets/net.wasm"), (work) => kept.push(work));
    const response = await answer;
    expect(kept).toHaveLength(1);
    const reader = response?.body?.getReader();
    body.push(new Uint8Array([1, 2]));
    expect((await reader?.read())?.value).toEqual(new Uint8Array([1, 2]));
    expect(store.get(NET_CACHE)?.size ?? 0).toBe(0);
    body.push(new Uint8Array([3]));
    body.end();
    expect((await reader?.read())?.value).toEqual(new Uint8Array([3]));
    await Promise.all(kept);
    expect(store.get(NET_CACHE)?.size).toBe(1);
  });

  it("answers in full when the module cannot be stored, and stores nothing when cut off", async () => {
    const { store, caches } = fakeCaches();
    const failing: Caches = {
      ...caches,
      open: async (name) => ({
        ...(await caches.open(name)),
        put: () => Promise.reject(new DOMException("full", "QuotaExceededError")),
      }),
    };
    const offline = createOffline(await buildOf(), SCOPE, { caches: failing, ...fakeServer() });
    const kept: Promise<unknown>[] = [];
    const response = await offline.respond(get("assets/net.wasm"), (work) => kept.push(work));
    expect(await response?.text()).toBe("network");
    await Promise.all(kept);

    const cut = controlledResponse();
    const cutOff = createOffline(await buildOf(), SCOPE, {
      caches,
      ...fakeServer(),
      fetchRequest: () => Promise.resolve(cut.response),
    });
    const reading = await cutOff.respond(get("assets/net.wasm"), (work) => kept.push(work));
    cut.push(new Uint8Array([1]));
    cut.fail(new TypeError("connection lost"));
    await expect(reading?.arrayBuffer()).rejects.toThrow("connection lost");
    await Promise.all(kept);
    expect(store.get(NET_CACHE)?.size ?? 0).toBe(0);
  });

  it("falls back to the network when the caches fail", async () => {
    const broken: Caches = {
      open: () => Promise.reject(new Error("storage blocked")),
      keys: () => Promise.resolve([]),
      delete: () => Promise.resolve(false),
    };
    const offline = createOffline(await buildOf(), SCOPE, { caches: broken, ...fakeServer() });
    expect(await textOf(offline.respond(get("", "navigate"), keepNothing))).toBe(PAGE_HTML);
    expect(await textOf(offline.respond(get("assets/index.js"), keepNothing))).toBe(
      "console.log(1)",
    );
  });

  it("serves a stored body as it was streamed", async () => {
    const { caches } = fakeCaches();
    const chunks = [new Uint8Array([1, 2]), new Uint8Array([3])];
    const offline = createOffline(await buildOf(), SCOPE, {
      caches,
      ...fakeServer(),
      fetchRequest: () => Promise.resolve(responseOf(chunks)),
    });
    const kept: Promise<unknown>[] = [];
    await (await offline.respond(get("assets/net.wasm"), (work) => kept.push(work)))?.arrayBuffer();
    await Promise.all(kept);
    const again = await offline.respond(get("assets/net.wasm"), keepNothing);
    expect(new Uint8Array((await again?.arrayBuffer()) ?? new ArrayBuffer(0))).toEqual(
      new Uint8Array([1, 2, 3]),
    );
  });
});

describe("parseMessage", () => {
  it("reads only the page's request to take over", async () => {
    expect(parseMessage({ kind: "skipWaiting" })).toEqual({ kind: "skipWaiting" });
    await fc.assert(
      fc.property(fc.anything(), (data) => {
        fc.pre(!(typeof data === "object" && data !== null && "kind" in data));
        expect(parseMessage(data)).toBeUndefined();
      }),
    );
    expect(parseMessage({ kind: "reload" })).toBeUndefined();
  });
});
