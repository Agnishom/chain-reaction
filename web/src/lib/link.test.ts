import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { joinFragment, joinLink, joinTicket } from "./link";

describe("join links", () => {
  it("give back their ticket, whatever its characters", async () => {
    await fc.assert(
      fc.property(fc.string({ minLength: 1 }), (ticket) => {
        expect(joinTicket(joinFragment(ticket))).toBe(ticket);
        expect(
          joinTicket(new URL(joinLink("https://example.org/play/?rows=3#x", ticket)).hash),
        ).toBe(ticket);
      }),
    );
  });

  it("drop the page's query and fragment", () => {
    expect(joinLink("https://example.org/play/?rows=3&cols=4#join=old", "abc")).toBe(
      "https://example.org/play/#join=abc",
    );
  });

  it("are absent from fragments without a ticket", () => {
    for (const fragment of ["", "#", "#join=", "#rows=3", "join"]) {
      expect(joinTicket(fragment)).toBeUndefined();
    }
  });
});
