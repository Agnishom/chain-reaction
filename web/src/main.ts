import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { loadEngine } from "./lib/engine";
import { joinLink, joinTicket } from "./lib/link";
import { createMatch } from "./lib/match.svelte";
import { localSeat } from "./lib/moves.svelte";
import { browserNetwork } from "./lib/network";
import { createPlay } from "./lib/play.svelte";

const target = document.getElementById("app");
if (target === null) {
  throw new Error("index.html has no #app element");
}

const { game, limits } = await loadEngine(window.location.search);
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
// The players at this device. Hot-seat until a game is opened or joined online.
const local = localSeat();
const play = createPlay({
  local,
  network: browserNetwork,
  setup: () => match.setup,
  restart: (setup, history) => {
    match.newGame(setup, history);
  },
  link: (ticket) => joinLink(window.location.href, ticket),
});
const match = createMatch({
  game,
  seat: (player) => play.source(player),
  motion: () => (reducedMotion.matches ? "reduced" : "full"),
});
mount(App, { target, props: { match, local, limits, play } });

// A page that goes away (a reload, a closed tab) leaves its online game, so that its peers are
// told at once instead of waiting for the connection to time out.
window.addEventListener("pagehide", () => {
  play.close();
});

// A join link joins its game, which starts the match once the host reports it.
const ticket = joinTicket(window.location.hash);
if (ticket === undefined) {
  match.start();
} else {
  void play.join(ticket);
}
