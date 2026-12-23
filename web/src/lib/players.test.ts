import { describe, expect, it } from "vitest";
import css from "../app.css?raw";
import { IDENTITIES } from "./players";

// The players' colours, as app.css sets them in each theme [ref:player-identity]: each must be
// readable on a cell, and each pair must look different, even with the glyphs aside.

/** The colour custom properties of a block of CSS, by name. */
function colours(block: string): Map<string, string> {
  return new Map(
    [...block.matchAll(/(--[a-z0-9-]+):\s*(#[0-9a-f]{6})\s*;/gi)].map(
      ([, name = "", value = ""]) => [name, value],
    ),
  );
}

const [light = "", dark = ""] = css.split("@media (prefers-color-scheme: dark)");

/** The red, green and blue channels of `#rrggbb`, from 0 to 1, linearised. */
function linear(hex: string): [number, number, number] {
  const channel = (at: number): number => {
    const c = parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return [channel(1), channel(3), channel(5)];
}

/** The WCAG contrast ratio of two colours. */
function contrast(a: string, b: string): number {
  const luminance = (hex: string): number => {
    const [r, g, b] = linear(hex);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((high ?? 0) + 0.05) / ((low ?? 0) + 0.05);
}

/** A colour in OKLab, where Euclidean distance approximates perceived difference. */
function oklab(hex: string): [number, number, number] {
  const [r, g, b] = linear(hex);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function difference(a: string, b: string): number {
  const [x, y] = [oklab(a), oklab(b)];
  return Math.hypot(...x.map((value, i) => value - (y[i] ?? 0)));
}

const THEMES = [
  { name: "light", block: light, contrast: 4 },
  { name: "dark", block: dark, contrast: 5 },
] as const;

/** The least OKLab distance between two players' colours: the Okabe–Ito palette keeps about 0.16. */
const LEAST_DIFFERENCE = 0.12;

describe.each(THEMES)("the $name theme's player colours", ({ block, contrast: least }) => {
  const set = colours(block);
  const players = IDENTITIES.map(({ colourVar }) => set.get(colourVar) ?? "");
  const cell = set.get("--cell-bg") ?? "";

  it("are all set", () => {
    expect(players.every((colour) => colour !== "")).toBe(true);
    expect(cell).not.toBe("");
  });

  it("stand out on a cell", () => {
    for (const colour of players) {
      expect(contrast(colour, cell), colour).toBeGreaterThanOrEqual(least);
    }
  });

  it("differ pairwise", () => {
    for (const [i, a] of players.entries()) {
      for (const b of players.slice(i + 1)) {
        expect(difference(a, b), `${a} and ${b}`).toBeGreaterThanOrEqual(LEAST_DIFFERENCE);
      }
    }
  });
});
