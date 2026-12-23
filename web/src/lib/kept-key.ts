// A key kept in a tab's storage, so that the tab comes back as the same peer after a reload.
// Storage may be missing or refuse to work (a private window, blocked site data, a full quota),
// and what it holds may not be a key: then the tab makes a fresh key, for this page only if it
// cannot be kept. The key never leaves the page, and is never shown or logged.

/** How keys of type `K` are made and written. */
export interface KeyCodec<K> {
  /** A fresh key. */
  generate(): K;
  /** The key that `text` writes, if it is one. */
  fromText(text: string): K | undefined;
  /** The key as text. */
  toText(key: K): string;
}

/**
 * The key kept under `item` in `storage` (read only inside this function, since merely reading
 * `window.sessionStorage` may throw), or a fresh one, which is then kept if it can be.
 */
export function keptKey<K>(storage: () => Storage, item: string, codec: KeyCodec<K>): K {
  try {
    const text = storage().getItem(item);
    const kept = text === null ? undefined : codec.fromText(text);
    if (kept !== undefined) {
      return kept;
    }
  } catch {
    // No storage: a fresh key, below.
  }
  const key = codec.generate();
  try {
    storage().setItem(item, codec.toText(key));
  } catch {
    // No storage: the key lasts as long as the page.
  }
  return key;
}
