// Storages for tests of what the page keeps in the browser's storage: one in memory, whose
// operations throw as asked, and one that cannot be reached at all (blocked site data).

/** A storage in memory, whose operations throw as asked; and its items. */
export function memory(options: { readonly reads?: boolean; readonly writes?: boolean } = {}) {
  const items = new Map<string, string>();
  const storage = {
    getItem(key: string): string | null {
      if (options.reads === false) {
        throw new Error("no reading");
      }
      return items.get(key) ?? null;
    },
    setItem(key: string, value: string): void {
      if (options.writes === false) {
        throw new Error("no writing");
      }
      items.set(key, value);
    },
  } as Storage;
  return { storage, items };
}

/** A storage that cannot be reached: merely asking for it throws, as `window.localStorage` may. */
export const unreachable = (): Storage => {
  throw new Error("no storage");
};
