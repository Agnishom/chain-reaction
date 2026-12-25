// Moving the page to a new build of the site: the service worker of a new build installs in the
// background and waits (src/sw/sw.ts); only the player's press of the update button, on the start
// screen, makes it take over and reloads the page. Nothing reloads by itself: otherwise a new
// build takes over once every tab of the app has closed (the browser's own rule). The owner's
// choice: docs/design/mobile-pwa.md.

/** Where the page stands with respect to a newer build. */
export type Update =
  /** No newer build is known. */
  | { readonly kind: "current" }
  /**
   * A newer build has installed and waits to take over; `asked` if the player pressed for it and it
   * did not take over in time (it may still: the old worker can hold it back while it finishes a
   * download it is storing).
   */
  | { readonly kind: "waiting"; readonly asked: boolean }
  /** Another build took over this page (another tab updated): its files may be gone. */
  | { readonly kind: "superseded" }
  /** The player asked for the update; the waiting build is taking over. */
  | { readonly kind: "applying" }
  /** The page is reloading into the new build. */
  | { readonly kind: "reloading" };

/** What the page learns, or the player does. */
export type UpdateEvent =
  /** A newer worker finished installing; `controlled` if this page has a worker (else it is the first). */
  | { readonly kind: "installed"; readonly controlled: boolean }
  /** The player pressed the update button. */
  | { readonly kind: "apply" }
  /** Another worker now controls the page; `safe` if a reload would lose nothing (`reloadSafe`). */
  | { readonly kind: "controllerChanged"; readonly safe: boolean }
  /** The waiting worker did not take over in time. */
  | { readonly kind: "timedOut" };

/** What the page then does. */
export type UpdateEffect = "none" | "skipWaiting" | "reload";

/** A next state and what to do. */
type Step = readonly [Update, UpdateEffect];

/**
 * The next state after `event`, and what to do. A reload happens only after the player's press:
 * from `superseded`, or once the build asked for has taken over (in time, or late), if a reload is
 * still safe.
 */
export function step(update: Update, event: UpdateEvent): Step {
  switch (update.kind) {
    case "current":
      return fromCurrent(update, event);
    case "waiting":
      return fromWaiting(update, event);
    case "superseded":
      return fromSuperseded(update, event);
    case "applying":
      return fromApplying(update, event);
    case "reloading":
      return [update, "none"];
  }
}

function fromCurrent(update: Update, event: UpdateEvent): Step {
  switch (event.kind) {
    case "installed":
      return event.controlled ? [{ kind: "waiting", asked: false }, "none"] : [update, "none"];
    case "controllerChanged":
      return [{ kind: "superseded" }, "none"];
    case "apply":
    case "timedOut":
      return [update, "none"];
  }
}

function fromWaiting(update: Update & { readonly kind: "waiting" }, event: UpdateEvent): Step {
  switch (event.kind) {
    case "apply":
      return [{ kind: "applying" }, "skipWaiting"];
    case "controllerChanged":
      // The build the player asked for took over late: the press still counts, if still safe.
      return update.asked && event.safe
        ? [{ kind: "reloading" }, "reload"]
        : [{ kind: "superseded" }, "none"];
    case "installed":
      // A newer build replaced the one asked for, which was not told to take over.
      return [{ kind: "waiting", asked: false }, "none"];
    case "timedOut":
      return [update, "none"];
  }
}

function fromSuperseded(update: Update, event: UpdateEvent): Step {
  switch (event.kind) {
    case "apply":
      return [{ kind: "reloading" }, "reload"];
    case "installed":
    case "controllerChanged":
    case "timedOut":
      return [update, "none"];
  }
}

function fromApplying(update: Update, event: UpdateEvent): Step {
  switch (event.kind) {
    case "controllerChanged":
      return event.safe ? [{ kind: "reloading" }, "reload"] : [{ kind: "superseded" }, "none"];
    case "timedOut":
      return [{ kind: "waiting", asked: true }, "none"];
    case "installed":
    case "apply":
      return [update, "none"];
  }
}

/** Whether the page offers the update in `update`. */
export function offersUpdate(update: Update): boolean {
  switch (update.kind) {
    case "waiting":
    case "superseded":
    case "applying":
      return true;
    case "current":
    case "reloading":
      return false;
  }
}

/** How long the waiting build has to take over, in milliseconds. */
export const APPLY_MS = 3000;

/** The page's effects, injected. */
export interface UpdateEffects {
  /** Asks the worker waiting now, if any, to take over. */
  readonly skipWaiting: () => void;
  readonly reload: () => void;
  readonly schedule: (ms: number, run: () => void) => void;
}

/** The page's update, as the start screen shows it. */
export interface Updater {
  readonly current: Update;
  send(event: UpdateEvent): void;
}

export function createUpdater(effects: UpdateEffects): Updater {
  let current = $state.raw<Update>({ kind: "current" });

  function send(event: UpdateEvent): void {
    const [next, effect] = step(current, event);
    current = next;
    switch (effect) {
      case "none":
        break;
      case "skipWaiting": {
        effects.skipWaiting();
        effects.schedule(APPLY_MS, () => {
          send({ kind: "timedOut" });
        });
        break;
      }
      case "reload":
        effects.reload();
        break;
    }
  }

  return {
    get current() {
      return current;
    },
    send,
  };
}
