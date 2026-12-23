// The setup as text, as in `rows=9&cols=6&players=2`: the form in which the start screen keeps
// its last choices in the browser's storage (see `kept-setup.ts`). The URL carries no setup.
// The text is untrusted input: it is parsed once, field by field, and a field that is missing or
// not a whole number within the limits takes its default.

import type { Bounds, Setup, SetupLimits } from "./engine";

/** The fields of a setup, with their names in the query. */
const FIELDS = ["rows", "cols", "players"] as const satisfies readonly (keyof Setup &
  keyof SetupLimits)[];

/** A field of a setup. */
export type SetupField = (typeof FIELDS)[number];

/** `text` as a whole number within `allowed`, if it is one. */
function parseBounded(text: string | null, allowed: Bounds): number | undefined {
  if (text === null || !/^[0-9]{1,6}$/.test(text)) {
    return undefined;
  }
  const value = Number(text);
  return allowed.min <= value && value <= allowed.max ? value : undefined;
}

/** The setup that `text` writes (a query string, with or without a leading `?`). */
export function parseSetup(text: string, defaults: Setup, limits: SetupLimits): Setup {
  const params = new URLSearchParams(text);
  const field = (name: SetupField): number =>
    parseBounded(params.get(name), limits[name]) ?? defaults[name];
  return { rows: field("rows"), cols: field("cols"), players: field("players") };
}

/** The text that `parseSetup` reads back as `setup`. */
export function setupText(setup: Setup): string {
  return new URLSearchParams(FIELDS.map((name) => [name, String(setup[name])])).toString();
}

/** `setup` with `field` moved by `delta`, but no further than its limits. */
export function adjust(setup: Setup, field: SetupField, delta: number, limits: SetupLimits): Setup {
  const { min, max } = limits[field];
  return { ...setup, [field]: Math.min(max, Math.max(min, setup[field] + delta)) };
}
