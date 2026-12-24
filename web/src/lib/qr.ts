// A QR code as a picture: the module matrix from the network's module (`qrMatrix`, called by
// network.ts when a game is hosted), drawn as one SVG path.

import type { QrMatrix } from "./net";

/** The quiet zone, in modules, that the specification asks for around a code. */
export const QUIET_ZONE = 4;

/** A QR code to draw: the side of its picture in modules, and its dark modules as a path. */
export interface QrDrawing {
  readonly size: number;
  /** The dark modules, a rectangle per horizontal run, in the picture's coordinates. */
  readonly path: string;
}

/** The drawing of `matrix`, with its quiet zone. */
export function drawQr({ width, modules }: QrMatrix): QrDrawing {
  const parts: string[] = [];
  for (let row = 0; row < width; row++) {
    let col = 0;
    while (col < width) {
      if (!modules[row * width + col]) {
        col++;
        continue;
      }
      const start = col;
      while (col < width && modules[row * width + col]) col++;
      parts.push(
        `M${String(start + QUIET_ZONE)} ${String(row + QUIET_ZONE)}h${String(col - start)}v1h-${String(col - start)}z`,
      );
    }
  }
  return { size: width + 2 * QUIET_ZONE, path: parts.join("") };
}
