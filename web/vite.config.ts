import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  // Top-level await is used to initialise the engine's WebAssembly module.
  build: { target: "es2022" },
});
