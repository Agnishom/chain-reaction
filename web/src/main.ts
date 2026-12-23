import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import initEngine from "./lib/wasm/chain_reaction_wasm.js";

await initEngine();

const target = document.getElementById("app");
if (target === null) {
  throw new Error("index.html has no #app element");
}
mount(App, { target });
