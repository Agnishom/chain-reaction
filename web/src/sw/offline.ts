// The service worker's logic, over injected caches and fetch, so that it can be tested outside a
// browser: what to precache on install, which caches to keep on activate, and how to answer a
// request. sw.ts is the thin shell that wires it to the worker's events. Plan and decisions:
// docs/design/mobile-pwa.md.

/** What the build tells the worker: injected into sw.js by the `offline` plugin (vite.config.ts). */
export interface Build {
  /** Names this build: a digest of index.html and of the worker's code. */
  readonly version: string;
  /** The SHA-256 of index.html as built, in hex, to refuse a stale copy of the page. */
  readonly page: string;
  /** Paths, relative to the scope, fetched and stored on install. */
  readonly precache: readonly string[];
  /** Paths stored the first time the page fetches them: the network's module. */
  readonly onDemand: readonly string[];
}

/**
 * Every cache of this app starts with this prefix: the origin is shared with other sites, whose
 * caches are never read or deleted. [tag:cache-prefix]
 */
export const PREFIX = "chain-reaction/";

/** The cache of the precached files of one build. */
export function shellCache(version: string): string {
  return `${PREFIX}shell-${version}`;
}

/** The cache of files stored on first use. */
export const NET_CACHE = `${PREFIX}net`;

/**
 * The header that marks a response answered from the cache of files stored on first use, so that
 * the page shows no progress bar for it (download.svelte.ts). [tag:cache-hit-header]
 */
export const CACHE_HIT_HEADER = "x-chain-reaction-cache";

/** The caches, as far as the worker uses them. */
export interface Caches {
  open(name: string): Promise<Pick<Cache, "match" | "put" | "keys" | "delete">>;
  keys(): Promise<string[]>;
  delete(name: string): Promise<boolean>;
}

/** A request, as far as the worker reads it. */
export type Fetched = Pick<Request, "method" | "url" | "mode">;

/** The worker's effects. */
export interface Deps<R extends Fetched> {
  readonly caches: Caches;
  /** Fetches a path of the build, with the cache mode given. */
  readonly fetchUrl: (url: string, cache: RequestCache) => Promise<Response>;
  /** Fetches a request that the worker answers from the network. */
  readonly fetchRequest: (request: R) => Promise<Response>;
}

/** A message the page sends its waiting worker. */
export interface Message {
  readonly kind: "skipWaiting";
}

/** The message `data` carries, if it is one; anything else is ignored. [tag:sw-message] */
export function parseMessage(data: unknown): Message | undefined {
  return typeof data === "object" && data !== null && "kind" in data && data.kind === "skipWaiting"
    ? { kind: "skipWaiting" }
    : undefined;
}

/** The SHA-256 of `bytes`, in hex. */
export async function sha256(bytes: ArrayBuffer): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** The page of the build, relative to the scope. */
const PAGE = "index.html";

/** The worker of one build, at `scope` (an absolute URL ending in a slash). */
export interface Offline<R extends Fetched> {
  /** Fetches the precache and stores it, all or nothing. Rejects if any file fails. */
  install(): Promise<void>;
  /** Deletes the caches of other builds, and the files of other builds stored on first use. */
  activate(): Promise<void>;
  /**
   * The answer to `request`, or none to leave it to the network. `keep` extends the event's life
   * for a write that outlasts the answer.
   */
  respond(request: R, keep: (work: Promise<unknown>) => void): Promise<Response> | undefined;
}

export function createOffline<R extends Fetched>(
  build: Build,
  scope: string,
  deps: Deps<R>,
): Offline<R> {
  const urlOf = (path: string): string => new URL(path, scope).href;
  const shell = shellCache(build.version);
  const pageUrl = urlOf(PAGE);
  const onDemand = new Set(build.onDemand.map(urlOf));

  /** A path of the precache, fetched; a failure is retried once past the HTTP cache. */
  async function fetchPath(path: string): Promise<Response> {
    // The page is not named by its hash, so it is always revalidated.
    const first = await deps.fetchUrl(urlOf(path), path === PAGE ? "no-cache" : "default");
    const response = first.ok ? first : await deps.fetchUrl(urlOf(path), "reload");
    if (!response.ok) {
      throw new Error(`${path}: ${String(response.status)}`);
    }
    return response;
  }

  return {
    async install() {
      try {
        const responses = await Promise.all(
          build.precache.map(async (path) => [urlOf(path), await fetchPath(path)] as const),
        );
        const page = responses.find(([url]) => url === pageUrl)?.[1];
        // A page served from a stale cache would name files this build does not have.
        if (page !== undefined && (await sha256(await page.clone().arrayBuffer())) !== build.page) {
          throw new Error("index.html is not the page of this build");
        }
        const cache = await deps.caches.open(shell);
        await Promise.all(responses.map(([url, response]) => cache.put(url, response)));
      } catch (error: unknown) {
        await deps.caches.delete(shell);
        throw error;
      }
    },

    async activate() {
      const names = await deps.caches.keys();
      await Promise.all(
        names
          .filter((name) => name.startsWith(shellCache("")) && name !== shell)
          .map((name) => deps.caches.delete(name)),
      );
      const net = await deps.caches.open(NET_CACHE);
      const stored = await net.keys();
      await Promise.all(
        stored
          .filter((request) => !onDemand.has(request.url))
          .map((request) => net.delete(request)),
      );
    },

    respond(request, keep) {
      if (request.method !== "GET" || !request.url.startsWith(scope)) {
        return undefined;
      }
      const url = new URL(request.url);
      if (request.mode === "navigate") {
        const path = url.pathname.slice(new URL(scope).pathname.length);
        if (path !== "" && path !== PAGE) {
          return undefined;
        }
        return answer(request, async () => {
          const cached = await (await deps.caches.open(shell)).match(pageUrl);
          return cached ?? deps.fetchRequest(request);
        });
      }
      return answer(request, async () => {
        const cached =
          (await (await deps.caches.open(shell)).match(request.url)) ??
          (await (await deps.caches.open(NET_CACHE)).match(request.url));
        if (cached !== undefined) {
          return cached;
        }
        const response = await deps.fetchRequest(request);
        if (response.ok && onDemand.has(request.url)) {
          const stored = marked(response.clone());
          // A body cut off part-way makes `put` reject, and nothing is stored.
          keep(
            deps.caches
              .open(NET_CACHE)
              .then((net) => net.put(request.url, stored))
              .catch(() => undefined),
          );
        }
        return response;
      });
    },
  };

  /** `work`, falling back to the network if anything in it fails. */
  function answer(request: R, work: () => Promise<Response>): Promise<Response> {
    return work().catch(() => deps.fetchRequest(request));
  }
}

/** `response`, marked as answered from the cache [ref:cache-hit-header]. */
function marked(response: Response): Response {
  const headers = new Headers(response.headers);
  headers.set(CACHE_HIT_HEADER, "hit");
  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  });
}
