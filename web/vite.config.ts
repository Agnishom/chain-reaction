import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  // Top-level await is used to initialise the engine's WebAssembly module.
  build: { target: "es2022" },
  // The theme's stylesheet is read by the tests of the player colours (players.test.ts).
  test: { css: { include: [/\/app\.css/] } },
});
