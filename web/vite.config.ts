import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  // Relative asset URLs, so the built site works at a subpath (a GitHub Pages project site,
  // https://<user>.github.io/chain-reaction/) as well as at a domain root.
  base: "./",
  // The tests import the WebAssembly modules inline (`?inline`, layout.test.ts, qr.test.ts); the
  // build fetches them by URL, as assets either way. The module of online play, and its bindings,
  // are imported dynamically (network.ts), so they are a chunk of their own, fetched only to play
  // online (docs/design/wasm-split.md).
  assetsInclude: ["**/*.wasm"],
  // Top-level await is used to initialise the engine's WebAssembly module.
  build: { target: "es2022" },
  // The computer's worker (computer.worker.ts) is a module, like the page, so that it can import
  // the engine's bindings as they are.
  worker: { format: "es" },
  // The theme's stylesheet is read by the tests of the player colours (players.test.ts).
  test: { css: { include: [/\/app\.css/] } },
});
