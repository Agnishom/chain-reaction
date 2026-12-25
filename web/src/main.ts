import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import type { FromAnalyst, ToAnalyst } from "./lib/analysis-protocol";
import { createAnalyst } from "./lib/analyst.svelte";
import { createRater } from "./lib/rater.svelte";
import { createComputer, drawGameSeed, workerConnect } from "./lib/computer.svelte";
import { type Setup, loadEngine, rehearse, replay } from "./lib/engine";
import {
  keepPreview,
  keepSetup,
  keepYouPlay,
  keptPreviewText,
  keptSetupText,
  keptYouPlayText,
} from "./lib/kept-setup";
import { joinLink, joinTicket } from "./lib/link";
import { createMatch } from "./lib/match.svelte";
import { localSeat } from "./lib/moves.svelte";
import { browserNetwork, netDownload, preloadNet } from "./lib/network";
import { createPlay, reloadSafe } from "./lib/play.svelte";
import { parsePreview } from "./lib/preview";
import { createPreviewer } from "./lib/previewer.svelte";
import type { Motion } from "./lib/timeline";
import { createUpdater } from "./lib/update.svelte";
import { type YouPlay, parseYouPlay } from "./lib/you-play";

const target = document.getElementById("app");
if (target === null) {
  throw new Error("index.html has no #app element");
}

// A page opened on a join link fetches the module of online play at once, alongside the engine's;
// any other page fetches it only if it hosts a game (docs/design/wasm-split.md).
const ticket = joinTicket(window.location.hash);
if (ticket !== undefined) {
  preloadNet();
}

// The start screen's last choices in this browser, if any; the URL carries no setup.
const storage = (): Storage => window.localStorage;
const { game, limits, boards } = await loadEngine(keptSetupText(storage));
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
// The players at this device: all of them in hot-seat play, one online.
const local = localSeat();
// The computer searches in a Web Worker with its own engine, started at the first move of each
// game against it and stopped when that game is left.
const computer = createComputer({
  connect: workerConnect(
    () => new Worker(new URL("./lib/computer.worker.ts", import.meta.url), { type: "module" }),
  ),
});
// The analysis mode ranks positions in a Web Worker of its own, beside the computer's, so that
// an analysis never delays the computer's move; started at the first position analysed, and
// stopped when the mode is left.
const analysisWorker = (): Worker =>
  new Worker(new URL("./lib/analysis.worker.ts", import.meta.url), { type: "module" });
const analyst = createAnalyst({
  connect: workerConnect<ToAnalyst, FromAnalyst>(analysisWorker),
});
// The review of a finished game has an analyst of its own, for its panel, and a rater, which
// rates every move in the background; each in its own worker, started when the review opens and
// stopped when it is left (docs/design/analysis-mode.md).
const reviewer = {
  analyst: createAnalyst({ connect: workerConnect<ToAnalyst, FromAnalyst>(analysisWorker) }),
  rater: createRater({ connect: workerConnect<ToAnalyst, FromAnalyst>(analysisWorker) }),
};
const play = createPlay({
  local,
  network: browserNetwork,
  restart: (setup, history) => {
    match.newGame(setup, history);
  },
  link: (ticket) => joinLink(window.location.href, ticket),
  computer,
  drawSeed: drawGameSeed,
});
const motion = (): Motion => (reducedMotion.matches ? "reduced" : "full");
const match = createMatch({
  game,
  seat: (player) => play.source(player),
  motion,
});
// The picks of the players here go through the previewer, which shows a move whose reaction
// spreads, computed by the engine on a copy of the game, before the seat is given it.
const previewer = createPreviewer({
  trial: (vertex) => game.preview(vertex),
  pick: (vertex) => {
    local.pick(vertex);
  },
  request: () => local.request,
  motion,
  enabled: parsePreview(keptPreviewText(storage)),
});

// A join link skips the start screen and joins its game, which starts the match once the host
// reports it. Otherwise the page opens on the start screen, and its choice starts the match. The
// join begins before the page is shown, which is then never the start screen, whose address
// has no join link.
if (ticket !== undefined) {
  void play.join(ticket);
}

// A newer build of the site is offered on the start screen, and only the player's press moves the
// page to it (update.svelte.ts). The service worker is registered below.
const serviceWorker = window.navigator.serviceWorker as ServiceWorkerContainer | undefined;
const updater = createUpdater({
  // The worker waiting now, never one kept from before: a newer one may have replaced it. The
  // message is the worker's [ref:sw-message].
  skipWaiting: () => {
    void serviceWorker?.getRegistration().then((registration) => {
      try {
        registration?.waiting?.postMessage({ kind: "skipWaiting" });
      } catch {
        // The worker went away: the update times out and is offered again.
      }
    });
  },
  reload: () => {
    window.location.reload();
  },
  schedule: (ms, run) => {
    setTimeout(run, ms);
  },
});

mount(App, {
  target,
  props: {
    match,
    local,
    limits,
    boards,
    play,
    computer,
    analyst,
    reviewer,
    previewer,
    youPlay: parseYouPlay(keptYouPlayText(storage)),
    keep: (setup: Setup, youPlay: YouPlay, previews: boolean) => {
      keepSetup(storage, setup);
      keepYouPlay(storage, youPlay);
      keepPreview(storage, previews);
    },
    rehearse,
    replay,
    motion,
    netDownload,
    preloadNet,
    updater,
  },
});

// A page that goes away (a reload, a closed tab) leaves its online game, so that its peers are
// told at once instead of waiting for the connection to time out. If it is shown again (from
// the back/forward cache), it comes back.
window.addEventListener("pagehide", () => {
  play.close();
});
window.addEventListener("pageshow", (event) => {
  if (event.persisted) {
    play.resume();
  }
});

// The service worker, which keeps the site's files for offline play (src/sw/sw.ts). Only in a
// build, and only at the deployed path [ref:sw-scope]: `vite preview` serves the build at the root
// of a port other projects share, where the worker's scope would be theirs too (`nix run` serves at
// /chain-reaction/). A failure to register leaves the page as it would be without one.
if (
  import.meta.env.PROD &&
  serviceWorker !== undefined &&
  window.location.pathname.startsWith("/chain-reaction/")
) {
  const controlled = (): boolean => serviceWorker.controller !== null;
  // A newer worker that finished installing waits; a page without a worker gets its first one,
  // which waits for nothing.
  const watch = (worker: ServiceWorker): void => {
    worker.addEventListener("statechange", () => {
      if (worker.state === "installed") {
        updater.send({ kind: "installed", controlled: controlled() });
      }
    });
  };
  serviceWorker.addEventListener("controllerchange", () => {
    updater.send({ kind: "controllerChanged", safe: reloadSafe(play.mode) });
  });
  serviceWorker
    .register("./sw.js")
    .then((registration) => {
      if (registration.waiting !== null) {
        updater.send({ kind: "installed", controlled: controlled() });
      }
      if (registration.installing !== null) {
        watch(registration.installing);
      }
      registration.addEventListener("updatefound", () => {
        if (registration.installing !== null) {
          watch(registration.installing);
        }
      });
      // An app left open for days looks for a newer build when it is shown again.
      const check = (): void => {
        registration.update().catch(() => undefined);
      };
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState === "visible") {
          check();
        }
      });
      window.addEventListener("pageshow", (event) => {
        if (event.persisted) {
          check();
        }
      });
    })
    .catch(() => undefined);
}
