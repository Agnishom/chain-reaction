import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  keepGameText,
  keepPreview,
  keepSetup,
  keepShownText,
  keepYouPlay,
  keptGameText,
  keptPreviewText,
  keptSetupText,
  keptShownText,
  keptYouPlayText,
} from "./kept-setup";
import { parsePreview } from "./preview";
import { parseShown, shownText } from "./saved-game";
import { parseSetup } from "./setup";
import { type YouPlay, parseYouPlay } from "./you-play";
import { BOARDS, DEFAULTS, LIMITS, arbitrarySetup } from "./setup.test-support";
import { memory, unreachable } from "./storage.test-support";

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

describe("the kept seat", () => {
  const arbitraryYouPlay: fc.Arbitrary<YouPlay> = fc.oneof(
    fc.constant<YouPlay>("random"),
    fc.nat({ max: 5 }),
  );

  it("reads back the last choice kept, and the first seat when none was kept", async () => {
    await fc.assert(
      fc.property(fc.array(arbitraryYouPlay, { minLength: 1 }), (choices) => {
        const { storage } = memory();
        expect(parseYouPlay(keptYouPlayText(() => storage))).toBe(0);
        choices.forEach((choice) => {
          keepYouPlay(() => storage, choice);
        });
        expect(parseYouPlay(keptYouPlayText(() => storage))).toBe(choices.at(-1));
      }),
    );
  });

  it("takes the first seat from whatever else storage holds", async () => {
    await fc.assert(
      fc.property(
        fc.string().filter((text) => text !== "random" && !/^\d{1,2}$/.test(text)),
        (text) => {
          expect(parseYouPlay(text)).toBe(0);
        },
      ),
    );
  });

  it("is harmless when storage cannot be read or written", () => {
    expect(parseYouPlay(keptYouPlayText(unreachable))).toBe(0);
    const { storage } = memory({ reads: false, writes: false });
    keepYouPlay(() => storage, 1);
    keepYouPlay(unreachable, 1);
    expect(parseYouPlay(keptYouPlayText(() => storage))).toBe(0);
  });
});

describe("the kept preview option", () => {
  it("reads back the last choice kept, and on when none was kept", async () => {
    await fc.assert(
      fc.property(fc.array(fc.boolean(), { minLength: 1 }), (choices) => {
        const { storage } = memory();
        expect(parsePreview(keptPreviewText(() => storage))).toBe(true);
        choices.forEach((choice) => {
          keepPreview(() => storage, choice);
        });
        expect(parsePreview(keptPreviewText(() => storage))).toBe(choices.at(-1));
      }),
    );
  });

  it("is on whatever else storage holds", async () => {
    await fc.assert(
      fc.property(
        fc.string().filter((text) => text !== "off"),
        (text) => {
          expect(parsePreview(text)).toBe(true);
        },
      ),
    );
  });

  it("is on when storage cannot be read or written", () => {
    expect(parsePreview(keptPreviewText(unreachable))).toBe(true);
    const { storage } = memory({ reads: false, writes: false });
    keepPreview(() => storage, false);
    keepPreview(unreachable, false);
    expect(parsePreview(keptPreviewText(() => storage))).toBe(true);
  });
});

describe("the kept game", () => {
  it("reads back the last text kept, which storage took", async () => {
    await fc.assert(
      fc.property(fc.array(fc.string(), { minLength: 1 }), (texts) => {
        const { storage } = memory();
        expect(keptGameText(() => storage)).toBe("");
        for (const text of texts) {
          expect(keepGameText(() => storage, text)).toBe(true);
        }
        expect(keptGameText(() => storage)).toBe(texts.at(-1));
      }),
    );
  });

  it("is nothing when storage cannot be read, and is not kept when it cannot be written", () => {
    const unreadable = memory({ reads: false });
    const unwritable = memory({ writes: false });
    expect(keepGameText(() => unreadable.storage, "{}")).toBe(true);
    expect(keptGameText(() => unreadable.storage)).toBe("");
    expect(keepGameText(() => unwritable.storage, "{}")).toBe(false);
    expect(keptGameText(() => unwritable.storage)).toBe("");
    expect(keepGameText(unreachable, "{}")).toBe(false);
    expect(keptGameText(unreachable)).toBe("");
  });
});

describe("the tab's record of the game it shows", () => {
  it("reads back the last game recorded, and nothing in a new session or blocked storage", async () => {
    await fc.assert(
      fc.property(
        fc.array(fc.option(fc.stringMatching(/^[0-9a-f]{16}$/), { nil: undefined }), {
          minLength: 1,
        }),
        (games) => {
          const { storage } = memory();
          expect(parseShown(keptShownText(() => storage))).toEqual({ kind: "unknown" });
          for (const game of games) {
            keepShownText(() => storage, shownText(game));
          }
          expect(parseShown(keptShownText(() => storage))).toEqual({
            kind: "known",
            game: games.at(-1),
          });
        },
      ),
    );
    keepShownText(unreachable, shownText(undefined));
    expect(parseShown(keptShownText(unreachable))).toEqual({ kind: "unknown" });
    expect(parseShown(keptShownText(() => memory({ reads: false }).storage))).toEqual({
      kind: "unknown",
    });
  });
});
