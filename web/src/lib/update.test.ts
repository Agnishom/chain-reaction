import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import {
  APPLY_MS,
  type Update,
  type UpdateEffect,
  type UpdateEvent,
  createUpdater,
  offersUpdate,
  step,
} from "./update.svelte";

const STATES: readonly Update[] = [
  { kind: "current" },
  { kind: "waiting", asked: false },
  { kind: "waiting", asked: true },
  { kind: "superseded" },
  { kind: "applying" },
  { kind: "reloading" },
];
const EVENTS: readonly UpdateEvent[] = [
  { kind: "installed", controlled: false },
  { kind: "installed", controlled: true },
  { kind: "apply" },
  { kind: "controllerChanged", safe: true },
  { kind: "controllerChanged", safe: false },
  { kind: "timedOut" },
];

/** A state's row in the table: its kind, and `asked` for a waiting build the player asked for. */
type Row = "current" | "waiting" | "asked" | "superseded" | "applying" | "reloading";
const rowOf = (update: Update): Row =>
  update.kind === "waiting" && update.asked ? "asked" : update.kind;

/** The table of the design (docs/architecture.md): each state's row, in the order of EVENTS. */
const TABLE: Readonly<Record<Row, readonly (readonly [Row, UpdateEffect])[]>> = {
  current: [
    ["current", "none"],
    ["waiting", "none"],
    ["current", "none"],
    ["superseded", "none"],
    ["superseded", "none"],
    ["current", "none"],
  ],
  waiting: [
    ["waiting", "none"],
    ["waiting", "none"],
    ["applying", "skipWaiting"],
    ["superseded", "none"],
    ["superseded", "none"],
    ["waiting", "none"],
  ],
  asked: [
    ["waiting", "none"],
    ["waiting", "none"],
    ["applying", "skipWaiting"],
    ["reloading", "reload"],
    ["superseded", "none"],
    ["asked", "none"],
  ],
  superseded: [
    ["superseded", "none"],
    ["superseded", "none"],
    ["reloading", "reload"],
    ["superseded", "none"],
    ["superseded", "none"],
    ["superseded", "none"],
  ],
  applying: [
    ["applying", "none"],
    ["applying", "none"],
    ["applying", "none"],
    ["reloading", "reload"],
    ["superseded", "none"],
    ["asked", "none"],
  ],
  reloading: EVENTS.map(() => ["reloading", "none"] as const),
};

describe("step", () => {
  it("follows the table for every state and event", () => {
    for (const update of STATES) {
      EVENTS.forEach((event, column) => {
        const [next, effect] = step(update, event);
        expect([rowOf(next), effect]).toEqual(TABLE[rowOf(update)][column]);
      });
    }
  });

  it("reloads only after the player's press, at most once, never when unsafe", async () => {
    await fc.assert(
      fc.property(fc.array(fc.constantFrom(...EVENTS), { maxLength: 30 }), (events) => {
        let update: Update = { kind: "current" };
        let pressed = false;
        let reloads = 0;
        for (const event of events) {
          const [next, effect] = step(update, event);
          pressed ||= event.kind === "apply";
          if (effect === "reload") {
            reloads += 1;
            expect(pressed).toBe(true);
            expect(
              event.kind === "apply" || (event.kind === "controllerChanged" && event.safe),
            ).toBe(true);
          }
          update = next;
        }
        expect(reloads).toBeLessThanOrEqual(1);
      }),
    );
  });

  it("offers the update exactly while a newer build waits, took over or is taking over", () => {
    expect(STATES.filter(offersUpdate).map(rowOf)).toEqual([
      "waiting",
      "asked",
      "superseded",
      "applying",
    ]);
  });
});

describe("createUpdater", () => {
  function harness() {
    const log: string[] = [];
    const timers: (() => void)[] = [];
    const updater = createUpdater({
      skipWaiting: () => log.push("skipWaiting"),
      reload: () => log.push("reload"),
      schedule: (ms, run) => {
        log.push(`schedule ${String(ms)}`);
        timers.push(run);
      },
    });
    return { log, timers, updater };
  }

  it("asks the waiting build to take over, and reloads once it has", () => {
    const { log, updater } = harness();
    updater.send({ kind: "installed", controlled: true });
    updater.send({ kind: "apply" });
    expect(updater.current).toEqual({ kind: "applying" });
    updater.send({ kind: "controllerChanged", safe: true });
    expect(log).toEqual(["skipWaiting", `schedule ${String(APPLY_MS)}`, "reload"]);
    expect(updater.current).toEqual({ kind: "reloading" });
  });

  it("offers the update again when the build does not take over in time, and reloads if it does later", () => {
    const { log, timers, updater } = harness();
    updater.send({ kind: "installed", controlled: true });
    updater.send({ kind: "apply" });
    timers.forEach((run) => {
      run();
    });
    expect(updater.current).toEqual({ kind: "waiting", asked: true });
    expect(log).not.toContain("reload");
    // It takes over late (the old worker held it back): the press still counts.
    updater.send({ kind: "controllerChanged", safe: true });
    expect(log).toContain("reload");
  });

  it("does not reload a game started before the build took over", () => {
    const { log, updater } = harness();
    updater.send({ kind: "installed", controlled: true });
    updater.send({ kind: "apply" });
    updater.send({ kind: "controllerChanged", safe: false });
    expect(updater.current).toEqual({ kind: "superseded" });
    expect(log).not.toContain("reload");
  });

  it("offers nothing on a first visit", () => {
    const { log, updater } = harness();
    updater.send({ kind: "installed", controlled: false });
    expect(updater.current).toEqual({ kind: "current" });
    expect(log).toEqual([]);
  });
});
