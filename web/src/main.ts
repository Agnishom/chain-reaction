import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { loadEngine } from "./lib/engine";
import { createMatch } from "./lib/match.svelte";
import { localSeat } from "./lib/moves.svelte";

const target = document.getElementById("app");
if (target === null) {
  throw new Error("index.html has no #app element");
}

const { game, limits } = await loadEngine(window.location.search);
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
// Hot-seat play: every player sits at this computer.
const local = localSeat();
const match = createMatch({
  game,
  seat: () => local.source,
  motion: () => (reducedMotion.matches ? "reduced" : "full"),
});
mount(App, { target, props: { match, local, limits } });
match.start();
