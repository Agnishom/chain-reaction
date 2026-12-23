// Online play in the browser: the sessions of the bindings as `Session`s (see online.svelte.ts),
// and the keys of their endpoints. A guest keeps its tab's key in `sessionStorage`, so that after
// a reload it comes back as the same peer and takes back its seat. A host opens each game with a
// fresh key, so that each game has its own endpoint id and link: a guest still reconnecting to a
// game that is gone (its host reloaded, or left) cannot take a seat in the host's next game.
// Keys never leave the page, and are never shown or logged.

import { type Lobby, NetGuest, NetHost, PeerKey, type Vertex } from "./engine";
import { type KeyCodec, keptKey } from "./kept-key";
import { type Session, type SessionEvent, guestEvent, hostEvent } from "./online.svelte";
import type { JoinFailure, OpenFailure } from "./play.svelte";

/** Where a tab keeps its key as a guest. */
const KEY_ITEM = "chain-reaction/peer-key";

/** The bindings' keys. */
const PEER_KEYS: KeyCodec<PeerKey> = {
  generate: () => PeerKey.generate(),
  fromText: (text) => PeerKey.fromText(text),
  toText: (key) => key.toText(),
};

/** This tab's key as a guest: the one it keeps, or a fresh one, which it then keeps. */
function tabKey(): PeerKey {
  return keptKey(() => window.sessionStorage, KEY_ITEM, PEER_KEYS);
}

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

/** A hosted game, or why it could not be opened. */
export type Hosted =
  | { readonly kind: "opened"; readonly session: Session; readonly ticket: string }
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

/** Online play from this tab, over iroh's public relays, with the tab's key. */
export const browserNetwork: Network = {
  async host(lobby) {
    const opened = await NetHost.open(lobby, PeerKey.generate());
    return opened instanceof NetHost
      ? { kind: "opened", session: hostSession(opened), ticket: opened.ticket() }
      : { kind: "failed", error: opened };
  },
  async join(ticket) {
    const joined = await NetGuest.join(ticket, tabKey());
    return joined instanceof NetGuest
      ? { kind: "joined", session: guestSession(joined) }
      : { kind: "failed", error: joined };
  },
};
