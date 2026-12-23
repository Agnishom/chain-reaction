// The setup in the URL query, as in `?rows=9&cols=6&players=2`, so that a game is reproducible
// from its link. The query is untrusted input: it is parsed once, field by field, and a field
// that is missing or not a whole number within the limits takes its default.

import type { Bounds, Setup, SetupLimits } from "./engine";

/** The fields of a setup, with their names in the query. */
const FIELDS = ["rows", "cols", "players"] as const satisfies readonly (keyof Setup &
  keyof SetupLimits)[];

/** `text` as a whole number within `allowed`, if it is one. */
function parseBounded(text: string | null, allowed: Bounds): number | undefined {
  if (text === null || !/^[0-9]{1,6}$/.test(text)) {
    return undefined;
  }
  const value = Number(text);
  return allowed.min <= value && value <= allowed.max ? value : undefined;
}

/** The setup in a URL query string (with or without its leading `?`). */
export function parseSetup(query: string, defaults: Setup, limits: SetupLimits): Setup {
  const params = new URLSearchParams(query);
  const field = (name: (typeof FIELDS)[number]): number =>
    parseBounded(params.get(name), limits[name]) ?? defaults[name];
  return { rows: field("rows"), cols: field("cols"), players: field("players") };
}

/** The URL query string, with its leading `?`, that `parseSetup` reads back as `setup`. */
export function setupQuery(setup: Setup): string {
  return `?${new URLSearchParams(FIELDS.map((name) => [name, String(setup[name])])).toString()}`;
}
