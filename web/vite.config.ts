import { svelte } from "@sveltejs/vite-plugin-svelte";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";
import { type BundleFile, classify } from "./src/sw/precache.ts";

/** Vite's report of the npm packages bundled, for the credits. */
const LICENSE_REPORT = ".vite/licenses.json";

/** The most the service worker may precache, in bytes. */
const PRECACHE_BUDGET = 1_500_000;

/**
 * The service worker: emits src/sw/sw.ts as sw.js and src/sw/retire.ts as sw-retire.js, unhashed
 * at the root, so that the worker's scope is the app's directory (GitHub Pages cannot send
 * `Service-Worker-Allowed`), and writes into sw.js the build record it needs (offline.ts's
 * `Build`) [tag:sw-build-record]: the digest of index.html and the files to precache
 * [ref:precache-rule]. Both are registered as classic scripts, so the build fails if either
 * imports or exports anything.
 */
function offline(): Plugin {
  const workers = { "sw.js": "src/sw/sw.ts", "sw-retire.js": "src/sw/retire.ts" } as const;
  return {
    name: "chain-reaction-offline",
    apply: "build",
    enforce: "post",
    buildStart() {
      for (const [fileName, id] of Object.entries(workers)) {
        this.emitFile({ type: "chunk", id, fileName });
      }
    },
    async generateBundle(_options, bundle) {
      for (const fileName of Object.keys(workers)) {
        const chunk = bundle[fileName];
        if (
          chunk?.type !== "chunk" ||
          chunk.imports.length + chunk.dynamicImports.length + chunk.exports.length > 0
        ) {
          this.error(`${fileName} must be a self-contained classic script`);
        }
      }
      const sw = bundle["sw.js"];
      const page = bundle["index.html"];
      if (sw?.type !== "chunk" || page?.type !== "asset") {
        return this.error("the bundle lacks sw.js or index.html");
      }
      // Vite's report is not served (the credits are written from it after the build).
      const served = Object.values(bundle).filter((file) => !file.fileName.startsWith(".vite/"));
      const files = served.map((file): BundleFile =>
        file.type === "chunk"
          ? {
              kind: "chunk",
              fileName: file.fileName,
              isEntry: file.isEntry,
              imports: file.imports,
              importedAssets: [
                ...(file.viteMetadata?.importedAssets ?? []),
                ...(file.viteMetadata?.importedCss ?? []),
              ],
            }
          : { kind: "asset", fileName: file.fileName },
      );
      const { precache, onDemand } = classify(files, new Set(Object.keys(workers)));
      const size = (fileName: string): number => {
        const file = bundle[fileName];
        return file === undefined
          ? 0
          : file.type === "chunk"
            ? new TextEncoder().encode(file.code).byteLength
            : typeof file.source === "string"
              ? new TextEncoder().encode(file.source).byteLength
              : file.source.byteLength;
      };
      const precached = precache.reduce((sum, fileName) => sum + size(fileName), 0);
      if (precached > PRECACHE_BUDGET) {
        this.error(`the precache is ${String(precached)} bytes, over ${String(PRECACHE_BUDGET)}`);
      }
      const pageText = typeof page.source === "string" ? page.source : decode(page.source);
      const record = {
        version: (await sha256(pageText + sw.code)).slice(0, 12),
        page: await sha256(pageText),
        precache,
        onDemand,
      };
      // The minifier may write the placeholder in any quotes. The parentheses keep the record
      // from being read as a block; the markers let the web-manifest check find it.
      const placeholder = /(["'`])__BUILD__\1/g;
      const found = sw.code.match(placeholder)?.length ?? 0;
      if (found !== 1) {
        this.error(`sw.js has ${String(found)} build placeholders, not 1`);
      }
      sw.code = sw.code.replace(placeholder, `(/*build*/${JSON.stringify(record)}/*build*/)`);
    },
  };
}

function decode(bytes: Uint8Array): string {
  return new TextDecoder().decode(bytes);
}

async function sha256(text: string): Promise<string> {
  const digest = new Uint8Array(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)),
  );
  return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export default defineConfig({
  plugins: [svelte(), offline()],
  // Relative asset URLs, so the built site works at a subpath (a GitHub Pages project site,
  // https://<user>.github.io/chain-reaction/) as well as at a domain root.
  base: "./",
  // The tests import the WebAssembly modules inline (`?inline`, layout.test.ts, qr.test.ts); the
  // build fetches them by URL, as assets either way. The module of online play, and its bindings,
  // are imported dynamically (network.ts), so they are a chunk of their own, fetched only to play
  // online (docs/design/wasm-split.md).
  assetsInclude: ["**/*.wasm"],
  // Top-level await is used to initialise the engine's WebAssembly module. The report of the npm
  // packages bundled, with their licences, feeds the credits (scripts/licenses-page
  // [ref:licenses-page]); it is not deployed, nor precached.
  build: { target: "es2022", license: { fileName: LICENSE_REPORT } },
  // The computer's worker (computer.worker.ts) is a module, like the page, so that it can import
  // the engine's bindings as they are.
  worker: { format: "es" },
  // The theme's stylesheet is read by the tests of the player colours (players.test.ts).
  test: { css: { include: [/\/app\.css/] } },
});
