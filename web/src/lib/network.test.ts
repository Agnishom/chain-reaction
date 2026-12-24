import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { Lobby, Net } from "./net";
import { loadOnce, netNetwork } from "./network";
import { joinErrorText, openErrorText } from "./online-text";

describe("loadOnce", () => {
  it("loads until a load succeeds, then keeps its value; a failure is not kept", async () => {
    await fc.assert(
      fc.property(fc.array(fc.boolean(), { maxLength: 8 }), fc.nat(8), async (outcomes, extra) => {
        // The loads fail as `outcomes` says (true: it succeeds), then succeed.
        let loads = 0;
        const load = loadOnce(() => {
          const index = loads;
          loads += 1;
          return (outcomes[index] ?? true)
            ? Promise.resolve(index)
            : Promise.reject(new Error(`load ${String(index)} failed`));
        });
        const firstSuccess = outcomes.indexOf(true);
        const succeeded = firstSuccess === -1 ? outcomes.length : firstSuccess;
        for (let call = 0; call < succeeded + 1 + extra; call++) {
          if (call < succeeded) {
            await expect(load()).rejects.toThrow(`load ${String(call)} failed`);
          } else {
            await expect(load()).resolves.toBe(succeeded);
          }
          expect(loads).toBe(Math.min(call, succeeded) + 1);
        }
      }),
    );
  });

  it("shares a load in progress between callers", async () => {
    let loads = 0;
    const load = loadOnce(async () => {
      loads += 1;
      await Promise.resolve();
      return "net";
    });
    await expect(Promise.all([load(), load(), load()])).resolves.toEqual(["net", "net", "net"]);
    expect(loads).toBe(1);
  });
});

describe("netNetwork", () => {
  // What a page loaded before the site was deployed again gets: the module's file is gone.
  const gone = () =>
    Promise.reject<Net>(
      new TypeError("Failed to fetch dynamically imported module: http://x/assets/net-0.js"),
    );

  it("reports a module that could not be loaded as such, asking for a reload", async () => {
    const network = netNetwork(gone);
    const hosted = await network.host({} as Lobby);
    expect(hosted).toEqual({ kind: "failed", error: { kind: "notLoaded" } });
    const joined = await network.join("ticket");
    expect(joined).toEqual({ kind: "failed", error: { kind: "notLoaded" } });
    for (const text of [
      openErrorText({ kind: "notLoaded" }),
      joinErrorText({ kind: "notLoaded" }),
    ]) {
      expect(text).toMatch(/reload the page/);
      expect(text).not.toMatch(/Failed to fetch/);
    }
  });

  it("tries to load the module again at the next host or join", async () => {
    let loads = 0;
    const network = netNetwork(
      loadOnce(() => {
        loads += 1;
        return gone();
      }),
    );
    await network.host({} as Lobby);
    await network.join("ticket");
    await network.host({} as Lobby);
    expect(loads).toBe(3);
  });
});
