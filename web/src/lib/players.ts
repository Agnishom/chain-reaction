// How each player is shown: a colour and a glyph, so that players are distinguishable without
// colour too. One table for the whole UI; the colours themselves are the custom properties
// `--player-0` … `--player-5` in app.css, adjusted there for the light and dark themes.
// [tag:player-identity]

import type { Player } from "./engine";

/** The shape of a player's chips. */
export type GlyphKind = "circle" | "square" | "triangle" | "diamond" | "plus" | "star";

/** How a player is shown. */
export interface Identity {
  /** The colour's name, for the accessible name. */
  readonly colour: string;
  /** The CSS custom property holding the colour. */
  readonly colourVar: string;
  /** The shape of the player's chips. */
  readonly glyph: GlyphKind;
}

/** The Okabe–Ito colours, safe for colour-blind players, each paired with a shape. */
export const IDENTITIES = [
  { colour: "vermilion", colourVar: "--player-0", glyph: "circle" },
  { colour: "blue", colourVar: "--player-1", glyph: "square" },
  { colour: "bluish green", colourVar: "--player-2", glyph: "triangle" },
  { colour: "reddish purple", colourVar: "--player-3", glyph: "diamond" },
  { colour: "orange", colourVar: "--player-4", glyph: "plus" },
  { colour: "sky blue", colourVar: "--player-5", glyph: "star" },
] as const satisfies readonly [Identity, ...Identity[]];

/**
 * How `player` is shown. Total: the table is cycled, although the setup limits keep the players
 * within it (engine.ts checks this when it loads).
 */
export function identity(player: Player): Identity {
  // The fallback is unreachable: the index is reduced modulo the table's length.
  return IDENTITIES[player % IDENTITIES.length] ?? IDENTITIES[0];
}

/** The player's accessible name: colour and shape, as in "vermilion circle". */
export function playerName(player: Player): string {
  const { colour, glyph } = identity(player);
  return `${colour} ${glyph}`;
}

/** The player's name at the start of a sentence, as in "Vermilion circle". */
export function playerTitle(player: Player): string {
  const name = playerName(player);
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** The CSS value of the player's colour. */
export function playerColour(player: Player): string {
  return `var(${identity(player).colourVar})`;
}

/** A point of the plane. */
type Point = readonly [number, number];

/** A closed polygon through `points`, moved to `(x, y)` and scaled by `scale`, as an SVG path. */
function polygon(points: readonly Point[], x: number, y: number, scale: number): string {
  return `${points.map(([px, py], i) => `${i === 0 ? "M" : "L"}${(x + scale * px).toFixed(3)} ${(y + scale * py).toFixed(3)}`).join(" ")} Z`;
}

/** `count` points evenly spaced on a circle of radius `radius`, the first at angle `start`. */
function onCircle(count: number, radius: number, start: number): Point[] {
  return Array.from({ length: count }, (_, i) => {
    const angle = start + (2 * Math.PI * i) / count;
    return [radius * Math.cos(angle), radius * Math.sin(angle)] as const;
  });
}

/** The five points of a star, alternating with its five inner corners. */
const STAR = onCircle(5, 1.1, -Math.PI / 2).flatMap((outer, i) => {
  const inner = onCircle(5, 0.48, -Math.PI / 2 + Math.PI / 5)[i];
  return inner === undefined ? [outer] : [outer, inner];
});

/** The corners of each glyph but the circle, centred on the origin with radius about 1. */
const CORNERS: Record<Exclude<GlyphKind, "circle">, readonly Point[]> = {
  square: [
    [-0.82, -0.82],
    [0.82, -0.82],
    [0.82, 0.82],
    [-0.82, 0.82],
  ],
  triangle: [
    [0, -1.08],
    [1.05, 0.78],
    [-1.05, 0.78],
  ],
  diamond: [
    [0, -1.1],
    [1.1, 0],
    [0, 1.1],
    [-1.1, 0],
  ],
  plus: [
    [-0.36, -1],
    [0.36, -1],
    [0.36, -0.36],
    [1, -0.36],
    [1, 0.36],
    [0.36, 0.36],
    [0.36, 1],
    [-0.36, 1],
    [-0.36, 0.36],
    [-1, 0.36],
    [-1, -0.36],
    [-0.36, -0.36],
  ],
  star: STAR,
};

/**
 * The outline of a glyph as an SVG path, centred on `(x, y)` with radius about `scale`, so that
 * the shapes have about the same visual weight. Many glyphs drawn in one path (a mini board's
 * chips) are one element instead of one each.
 */
export function glyphPathAt(kind: GlyphKind, x: number, y: number, scale: number): string {
  switch (kind) {
    case "circle": {
      const r = (0.95 * scale).toFixed(3);
      const [left, right, at] = [
        (x - 0.95 * scale).toFixed(3),
        (x + 0.95 * scale).toFixed(3),
        y.toFixed(3),
      ];
      return `M${left} ${at} A${r} ${r} 0 1 0 ${right} ${at} A${r} ${r} 0 1 0 ${left} ${at} Z`;
    }
    case "square":
    case "triangle":
    case "diamond":
    case "plus":
    case "star":
      return polygon(CORNERS[kind], x, y, scale);
  }
}

/** The outline of a glyph as an SVG path, centred on the origin with radius about 1. */
export function glyphPath(kind: GlyphKind): string {
  return glyphPathAt(kind, 0, 0, 1);
}
