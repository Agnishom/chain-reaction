// Which files of a build the service worker precaches, and which it stores only once the page
// fetches them: read from Vite's bundle by the `offline` plugin (vite.config.ts). [tag:precache-rule]
// An asset imported only by chunks that are imported dynamically is on demand: today, the
// network's module, fetched only to play online (network.ts). Everything else is precached, the
// network's small chunk of bindings included, so that every file a page of this build may ask
// for is there, offline too.

/** A file of the bundle, as far as the rule reads it. */
export type BundleFile =
  | {
      readonly kind: "chunk";
      readonly fileName: string;
      /** An entry of the build: the page's script. */
      readonly isEntry: boolean;
      /** The chunks it imports statically. */
      readonly imports: readonly string[];
      /** The assets and stylesheets it imports. */
      readonly importedAssets: readonly string[];
    }
  | { readonly kind: "asset"; readonly fileName: string };

/** The two lists of the build record (offline.ts's `Build`). */
export interface Classified {
  readonly precache: readonly string[];
  readonly onDemand: readonly string[];
}

/**
 * Classifies every file of `bundle`, except those in `excluded` (the workers themselves). A chunk
 * is static if an entry imports it, through static imports only; an asset is on demand if only
 * chunks that are not static import it.
 */
export function classify(bundle: readonly BundleFile[], excluded: ReadonlySet<string>): Classified {
  const files = bundle.filter((file) => !excluded.has(file.fileName));
  const chunks = new Map(
    files.flatMap((file) => (file.kind === "chunk" ? [[file.fileName, file] as const] : [])),
  );
  const reached = new Set<string>();
  const pending = [...chunks.values()].filter((chunk) => chunk.isEntry).map((c) => c.fileName);
  for (let name = pending.pop(); name !== undefined; name = pending.pop()) {
    const chunk = chunks.get(name);
    if (chunk !== undefined && !reached.has(name)) {
      reached.add(name);
      pending.push(...chunk.imports);
    }
  }
  const assetsOf = (statics: boolean): Set<string> =>
    new Set(
      [...chunks.values()]
        .filter((chunk) => reached.has(chunk.fileName) === statics)
        .flatMap((chunk) => chunk.importedAssets),
    );
  const staticAssets = assetsOf(true);
  const onDemand = new Set([...assetsOf(false)].filter((asset) => !staticAssets.has(asset)));
  const names = files.map((file) => file.fileName);
  return {
    precache: names.filter((name) => !onDemand.has(name)),
    onDemand: names.filter((name) => onDemand.has(name)),
  };
}
