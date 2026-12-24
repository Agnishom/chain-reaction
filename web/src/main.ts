import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { createComputer, drawGameSeed, workerConnect } from "./lib/computer.svelte";
import { type Setup, loadEngine } from "./lib/engine";
import { keepSetup, keepYouPlay, keptSetupText, keptYouPlayText } from "./lib/kept-setup";
import { joinLink, joinTicket } from "./lib/link";
import { createMatch } from "./lib/match.svelte";
import { localSeat } from "./lib/moves.svelte";
import { browserNetwork } from "./lib/network";
import { createPlay } from "./lib/play.svelte";
import { type YouPlay, parseYouPlay } from "./lib/you-play";

const target = document.getElementById("app");
if (target === null) {
  throw new Error("index.html has no #app element");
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
const match = createMatch({
  game,
  seat: (player) => play.source(player),
  motion: () => (reducedMotion.matches ? "reduced" : "full"),
});

// A join link skips the start screen and joins its game, which starts the match once the host
// reports it. Otherwise the page opens on the start screen, and its choice starts the match. The
// join begins before the page is shown, which is then never the start screen, whose address
// has no join link.
const ticket = joinTicket(window.location.hash);
if (ticket !== undefined) {
  void play.join(ticket);
}

mount(App, {
  target,
  props: {
    match,
    local,
    limits,
    boards,
    play,
    computer,
    youPlay: parseYouPlay(keptYouPlayText(storage)),
    keep: (setup: Setup, youPlay: YouPlay) => {
      keepSetup(storage, setup);
      keepYouPlay(storage, youPlay);
    },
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
