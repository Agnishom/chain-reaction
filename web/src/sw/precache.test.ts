import * as fc from "fast-check";
import { describe, expect, it } from "vitest";
import { type BundleFile, classify } from "./precache";

/**
 * A random bundle: chunks c0…, one or more of them entries, each importing other chunks and some
 * assets a0…; and the workers, which are excluded.
 */
const bundleArb = fc
  .record({ chunks: fc.integer({ min: 1, max: 6 }), assets: fc.integer({ min: 0, max: 6 }) })
  .chain(({ chunks, assets }) =>
    fc.record({
      chunks: fc.array(
        fc.record({
          isEntry: fc.boolean(),
          imports: fc.uniqueArray(fc.nat({ max: chunks - 1 }), { maxLength: chunks }),
          importedAssets: fc.uniqueArray(fc.nat({ max: Math.max(assets - 1, 0) }), {
            maxLength: assets,
          }),
        }),
        { minLength: chunks, maxLength: chunks },
      ),
      assets: fc.constant(assets),
    }),
  )
  .map(({ chunks, assets }): BundleFile[] => [
    ...chunks.map((chunk, index): BundleFile => ({
      kind: "chunk",
      fileName: `c${String(index)}`,
      isEntry: chunk.isEntry,
      imports: chunk.imports.map((target) => `c${String(target)}`),
      importedAssets: assets === 0 ? [] : chunk.importedAssets.map((a) => `a${String(a)}`),
    })),
    ...Array.from({ length: assets }, (_, a): BundleFile => ({
      kind: "asset",
      fileName: `a${String(a)}`,
    })),
    { kind: "chunk", fileName: "sw.js", isEntry: true, imports: [], importedAssets: [] },
    { kind: "asset", fileName: "sw-retire.js" },
  ]);

const WORKERS = new Set(["sw.js", "sw-retire.js"]);

/** The chunks an entry reaches by static imports, by iterating to a fixed point. */
function staticChunks(bundle: readonly BundleFile[]): Set<string> {
  const chunks = bundle.flatMap((file) => (file.kind === "chunk" ? [file] : []));
  const reached = new Set(chunks.filter((chunk) => chunk.isEntry).map((chunk) => chunk.fileName));
  for (let size = -1; size !== reached.size;) {
    size = reached.size;
    chunks
      .filter((chunk) => reached.has(chunk.fileName))
      .forEach((chunk) => {
        chunk.imports.forEach((name) => reached.add(name));
      });
  }
  return reached;
}

describe("classify", () => {
  it("splits every file but the workers into the two lists", async () => {
    await fc.assert(
      fc.property(bundleArb, (bundle) => {
        const { precache, onDemand } = classify(bundle, WORKERS);
        const names = bundle.map((file) => file.fileName).filter((name) => !WORKERS.has(name));
        expect([...precache, ...onDemand].sort()).toEqual([...names].sort());
        expect(precache.filter((name) => onDemand.includes(name))).toEqual([]);
      }),
    );
  });

  it("precaches every chunk, and an asset unless only chunks no entry reaches import it", async () => {
    await fc.assert(
      fc.property(bundleArb, (bundle) => {
        const { onDemand } = classify(bundle, WORKERS);
        const reached = staticChunks(bundle);
        const importers = (asset: string) =>
          bundle.filter((file) => file.kind === "chunk" && file.importedAssets.includes(asset));
        bundle
          .filter((file) => !WORKERS.has(file.fileName))
          .forEach((file) => {
            const users = importers(file.fileName);
            const expected =
              file.kind === "asset" &&
              users.length > 0 &&
              users.every((chunk) => !reached.has(chunk.fileName));
            expect(onDemand.includes(file.fileName)).toBe(expected);
          });
      }),
    );
  });

  it("puts the network's module on demand, and its bindings in the precache", () => {
    const bundle: BundleFile[] = [
      {
        kind: "chunk",
        fileName: "assets/index.js",
        isEntry: true,
        imports: [],
        importedAssets: ["assets/engine.wasm", "assets/index.css"],
      },
      {
        kind: "chunk",
        fileName: "assets/net.js",
        isEntry: false,
        imports: [],
        importedAssets: ["assets/net.wasm"],
      },
      { kind: "asset", fileName: "assets/engine.wasm" },
      { kind: "asset", fileName: "assets/net.wasm" },
      { kind: "asset", fileName: "assets/index.css" },
      { kind: "asset", fileName: "assets/computer.worker.js" },
      { kind: "asset", fileName: "index.html" },
    ];
    expect(classify(bundle, WORKERS)).toEqual({
      precache: [
        "assets/index.js",
        "assets/net.js",
        "assets/engine.wasm",
        "assets/index.css",
        "assets/computer.worker.js",
        "index.html",
      ],
      onDemand: ["assets/net.wasm"],
    });
  });
});
