// The accessible name of a cell of the board: where it is and what it holds, and whether that is
// a move previewed, not made (docs/design/reaction-preview.md), which the board shows faded.

import type { CellView, Content } from "./engine";
import { playerName } from "./players";

/** Where a cell is: its row and column, and its threshold. */
export type Place = Pick<CellView, "row" | "col" | "threshold">;

/** The accessible name of the cell at `place`, holding `content`, in a preview if `previewed`. */
export function cellLabel(place: Place, content: Content, previewed: boolean): string {
  const at = `Row ${String(place.row + 1)}, column ${String(place.col + 1)}`;
  const held = ((): string => {
    switch (content.kind) {
      case "empty":
        return `empty, 0 of ${String(place.threshold)}`;
      case "owned":
        return `${String(content.chips)} of ${String(place.threshold)}, ${playerName(content.owner)}`;
    }
  })();
  return `${at}: ${held}${previewed ? ", in the preview" : ""}`;
}
