// How a share through the device's share sheet ended: only the player's cancel and a share already
// open pass silently; any other failure is one the caller must make up for.

import { describe, expect, it } from "vitest";
import { type ShareOutcome, shareOutcome } from "./share";

describe("shareOutcome", () => {
  it("is shared when the share resolves", async () => {
    expect(await shareOutcome(() => Promise.resolve())).toBe("shared");
  });

  const failures: readonly (readonly [string, unknown, ShareOutcome])[] = [
    ["the player closes the sheet", new DOMException("cancelled", "AbortError"), "cancelled"],
    ["a share is already open", new DOMException("busy", "InvalidStateError"), "busy"],
    ["no user activation, or a policy", new DOMException("denied", "NotAllowedError"), "failed"],
    ["data the browser refuses", new TypeError("bad data"), "failed"],
    ["anything else", "nope", "failed"],
  ];

  it.each(failures)("tells when %s", async (_, error, outcome) => {
    expect(
      await shareOutcome(async () => {
        await Promise.resolve();
        throw error;
      }),
    ).toBe(outcome);
    // A share that throws at once, rather than rejecting, ends the same way.
    expect(
      await shareOutcome(() => {
        throw error;
      }),
    ).toBe(outcome);
  });
});
