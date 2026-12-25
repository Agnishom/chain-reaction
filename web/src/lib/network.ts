// Online play in the browser: the sessions of the bindings as `Session`s (see online.svelte.ts),
// and the keys of their endpoints. A guest keeps its tab's key in `sessionStorage`, so that after
// a reload it comes back as the same peer and takes back its seat. A host opens each game with a
// fresh key, so that each game has its own endpoint id and link: a guest still reconnecting to a
// game that is gone (its host reloaded, or left) cannot take a seat in the host's next game.
// Keys never leave the page, and are never shown or logged.
//
// The bindings are in the module of online play (net.ts), which is imported here, dynamically,
// the first time a game is hosted or joined, so that a page that never plays online never fetches
// it (docs/design/wasm-split.md). Meanwhile the page shows that it is opening or joining the game,
// and how far the download of the module has come (`netDownload`).

import { type DownloadTracker, createDownloadTracker, followUnlessCached } from "./download.svelte";
import type { Vertex } from "./engine";
import { type KeyCodec, keptKey } from "./kept-key";
import type { Lobby, Net, NetGuest, NetHost, PeerKey, QrMatrix } from "./net";
import { type Session, type SessionEvent, guestEvent, hostEvent } from "./online.svelte";
import type { JoinFailure, OpenFailure } from "./play.svelte";

/** Where a tab keeps its key as a guest. */
const KEY_ITEM = "chain-reaction/peer-key";

/** The bindings' keys. */
function peerKeys({ PeerKey }: Net): KeyCodec<PeerKey> {
  return {
    generate: () => PeerKey.generate(),
    fromText: (text) => PeerKey.fromText(text),
    toText: (key) => key.toText(),
  };
}

/** This tab's key as a guest: the one it keeps, or a fresh one, which it then keeps. */
function tabKey(net: Net): PeerKey {
  return keptKey(() => window.sessionStorage, KEY_ITEM, peerKeys(net));
}

/**
 * `load`, called the first time it is needed, and its value kept. A failure is not kept, so that
 * the next call tries again.
 */
export function loadOnce<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | undefined;
  return () => {
    loading ??= load().catch((error: unknown) => {
      loading = undefined;
      throw error;
    });
    return loading;
  };
}

const tracker = createDownloadTracker();

/** The download of the module of online play, for its progress bar. */
export const netDownload: Pick<DownloadTracker, "current"> = tracker;

/**
 * The module of online play, loaded the first time it is needed, its download followed by
 * `netDownload` unless the service worker has it stored (src/sw/offline.ts). A failure to load is
 * not kept: if the page was offline, the next game opened or joined tries again. Its files are
 * named by their hash. The service worker keeps the bindings' chunk of the page's build, but stores
 * the `.wasm` only once fetched [ref:precache-rule], so after the site is deployed again a page
 * that never fetched it may no longer find it (if it changed). A reload then helps only without a
 * service worker; with one, the page must move to the new build first (the update button, shown
 * on the start screen while it waits, or closing every tab of the app). The failure says so, in
 * part (`notLoaded`).
 */
const loadNetOnce = loadOnce(async () => {
  const { NET_MODULE, loadNet } = await import("./net");
  return loadNet(
    fetch(NET_MODULE.url).then((response) =>
      followUnlessCached(response, tracker, NET_MODULE.bytes),
    ),
  );
});

/** The session of a game hosted from this tab. */
function hostSession(host: NetHost): Session {
  let ended = false;
  return {
    async next(): Promise<SessionEvent> {
      if (ended) {
        return { kind: "closed" };
      }
      const update = await host.next();
      ended = update.kind === "ended";
      return hostEvent(update);
    },
    // The host plays a move here after the moves it has: `ply` is only reported back.
    async submit(vertex: Vertex, ply: number) {
      const result = await host.play(vertex);
      switch (result.kind) {
        case "played":
          return { kind: "accepted" };
        case "rejected":
          return {
            kind: "refused",
            problem: { kind: "rejected", ply, vertex, reason: result.reason },
          };
        case "ended":
          return { kind: "refused", problem: { kind: "notSent" } };
      }
    },
    close: () => host.close(),
  };
}

/** The session of this tab as a guest. */
function guestSession(guest: NetGuest): Session {
  return {
    async next() {
      return guestEvent(await guest.next());
    },
    async submit(vertex: Vertex) {
      const result = await guest.play(vertex);
      switch (result.kind) {
        case "sent":
          return { kind: "accepted" };
        case "refused":
          return { kind: "refused", problem: { kind: "refused", error: result.error } };
        case "notConnected":
        case "ended":
          return { kind: "refused", problem: { kind: "notSent" } };
      }
    },
    close: () => guest.close(),
  };
}

/**
 * A hosted game, with the QR code of a text (its join link, once made) if the text fits in one;
 * or why it could not be opened.
 */
export type Hosted =
  | {
      readonly kind: "opened";
      readonly session: Session;
      readonly ticket: string;
      readonly qr: (text: string) => QrMatrix | undefined;
    }
  | { readonly kind: "failed"; readonly error: OpenFailure };

/** A joined game, or why it could not be joined. */
export type Joined =
  | { readonly kind: "joined"; readonly session: Session }
  | { readonly kind: "failed"; readonly error: JoinFailure };

/** How this tab opens and joins games: the browser's, or a fake one. */
export interface Network {
  host(lobby: Lobby): Promise<Hosted>;
  join(ticket: string): Promise<Joined>;
}

/**
 * Starts loading the module of online play before it is needed: on a page opened on a join link,
 * alongside the engine's module. A failure is reported by the join, which tries again.
 */
export function preloadNet(): void {
  loadNetOnce().catch(() => undefined);
}

/** The QR code of `text`, if it fits in one. */
function qrOf({ qrMatrix }: Net, text: string): QrMatrix | undefined {
  try {
    return qrMatrix(text);
  } catch {
    return undefined; // a link too long for any code: the link itself remains
  }
}

/** What a host or join gives when the module of online play could not be loaded. */
const notLoaded = { kind: "failed", error: { kind: "notLoaded" } } as const;

/**
 * Online play with the module of online play from `load`, over iroh's public relays, with the
 * tab's key as a guest; a failure to load the module is reported as `notLoaded`.
 */
export function netNetwork(load: () => Promise<Net>): Network {
  return {
    async host(lobby) {
      const net = await load().catch(() => undefined);
      if (net === undefined) {
        return notLoaded;
      }
      const opened = await net.NetHost.open(lobby, net.PeerKey.generate());
      return opened instanceof net.NetHost
        ? {
            kind: "opened",
            session: hostSession(opened),
            ticket: opened.ticket(),
            qr: (text) => qrOf(net, text),
          }
        : { kind: "failed", error: opened };
    },
    async join(ticket) {
      const net = await load().catch(() => undefined);
      if (net === undefined) {
        return notLoaded;
      }
      const joined = await net.NetGuest.join(ticket, tabKey(net));
      return joined instanceof net.NetGuest
        ? { kind: "joined", session: guestSession(joined) }
        : { kind: "failed", error: joined };
    },
  };
}

/** Online play from this tab; the module of online play is loaded at the first call. */
export const browserNetwork: Network = netNetwork(loadNetOnce);
