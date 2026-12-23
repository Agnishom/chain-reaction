import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type KeyCodec, keptKey } from "./kept-key";

const ITEM = "item";

/** Keys that are numbers, written in decimal; any other text is not a key. */
function numbers() {
  let next = 0;
  const codec: KeyCodec<number> = {
    generate: () => {
      next += 1;
      return 1000 + next;
    },
    fromText: (text) => (/^\d+$/.test(text) ? Number(text) : undefined),
    toText: (key) => String(key),
  };
  return codec;
}

/** A storage in memory, whose operations throw as asked. */
function memory(options: { readonly reads?: boolean; readonly writes?: boolean } = {}) {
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

describe("a kept key", () => {
  it("is made once and then read back", () => {
    const { storage, items } = memory();
    const codec = numbers();
    const first = keptKey(() => storage, ITEM, codec);
    expect(items.get(ITEM)).toBe(String(first));
    expect(keptKey(() => storage, ITEM, codec)).toBe(first);
  });

  it("is fresh, and kept, when the storage holds something else", async () => {
    await fc.assert(
      fc.property(fc.string(), (text) => {
        fc.pre(!/^\d+$/.test(text));
        const { storage, items } = memory();
        items.set(ITEM, text);
        const key = keptKey(() => storage, ITEM, numbers());
        expect(items.get(ITEM)).toBe(String(key));
      }),
    );
  });

  it("is still made when the storage cannot be reached, read or written", () => {
    const unreachable = (): Storage => {
      throw new Error("blocked");
    };
    expect(keptKey(unreachable, ITEM, numbers())).toBe(1001);
    expect(keptKey(() => memory({ reads: false }).storage, ITEM, numbers())).toBe(1001);
    const { storage, items } = memory({ writes: false });
    expect(keptKey(() => storage, ITEM, numbers())).toBe(1001);
    expect(items.size).toBe(0);
  });
});
