# Reaction preview: design

As decided with the owner on 2026-12-24 ([entry](../../devlog/entries/2026-12-24-reaction-preview.md)).
It is hard to calculate a move whose reaction sweeps the board, so the game shows it first.

## Decisions

- **The owner:**
  - When you click a cell whose reaction goes beyond its immediate neighbours, the reaction is
    first played with slightly faded colours. Then you click **Explode** to make the move, or
    **Cancel** to pick a different one.
  - The Explode and Cancel buttons are drawn on top of the board, over the cells, not as separate
    controls elsewhere on the page, so as not to break immersion.
  - It is a start-screen option, *Preview reactions*, under Advanced, **on by default** and
    remembered with the other choices.
- **The lead's calls:**
  - **When it applies:** a move previews when at least one cell other than the clicked one fires,
    as the engine reports it (its waves). A chip that only lands, or a single explosion that only
    feeds its neighbours, is played at once as today.
  - **Whose moves:** your own moves, in every mode. The computer's moves and remote players' moves
    are never previewed. Online, nothing is sent until Explode. The option is per device.
  - **The preview is computed by the engine** (the move played on a copy of the game) and drawn by
    the same animation as a real move, faded, with no sound or announcement of captures.
  - **The buttons** sit over the board, anchored to the clicked cell and kept inside the board's
    edges, as round icon buttons with tooltips. They appear when the preview starts, so you can
    cancel early. Enter or Space means Explode, Escape means Cancel, and focus moves to Explode.
    Clicking another cell cancels and picks that cell instead.
  - **An endless reaction** previews until its declared end and then holds; the real move after
    Explode then keeps going as [endless-animation](endless-animation.md) describes.
  - **Reduced motion:** the preview shows the final board at once, faded, with the buttons.
