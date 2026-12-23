import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { keepSetup, keptSetupText } from "./kept-setup";
import { parseSetup } from "./setup";
import { BOARDS, DEFAULTS, LIMITS, arbitrarySetup } from "./setup.test-support";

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

const unreachable = (): Storage => {
  throw new Error("no storage");
};

describe("the kept setup", () => {
  it("reads back the last setup kept", async () => {
    await fc.assert(
      fc.property(fc.array(arbitrarySetup, { minLength: 1 }), (setups) => {
        const { storage } = memory();
        setups.forEach((setup) => {
          keepSetup(() => storage, setup);
        });
        expect(
          parseSetup(
            keptSetupText(() => storage),
            DEFAULTS,
            LIMITS,
            BOARDS,
          ),
        ).toEqual(setups.at(-1));
      }),
    );
  });

  it("is the defaults when nothing was kept, or storage cannot be used", async () => {
    await fc.assert(
      fc.property(arbitrarySetup, (setup) => {
        const empty = memory();
        const unreadable = memory({ reads: false });
        const unwritable = memory({ writes: false });
        for (const storage of [empty.storage, unreadable.storage, unwritable.storage]) {
          expect(() => {
            keepSetup(() => storage, setup);
          }).not.toThrow();
        }
        expect(() => {
          keepSetup(unreachable, setup);
        }).not.toThrow();
        for (const storage of [unreadable.storage, unwritable.storage]) {
          expect(
            parseSetup(
              keptSetupText(() => storage),
              DEFAULTS,
              LIMITS,
              BOARDS,
            ),
          ).toEqual(DEFAULTS);
        }
        expect(parseSetup(keptSetupText(unreachable), DEFAULTS, LIMITS, BOARDS)).toEqual(DEFAULTS);
      }),
    );
  });

  it("falls back to the defaults, field by field, on what it cannot read", () => {
    const { storage, items } = memory();
    items.set("chain-reaction.setup", "rows=7&cols=banana");
    expect(
      parseSetup(
        keptSetupText(() => storage),
        DEFAULTS,
        LIMITS,
        BOARDS,
      ),
    ).toEqual({
      ...DEFAULTS,
      rows: 7,
    });
  });
});
