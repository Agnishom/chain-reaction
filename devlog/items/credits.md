+++
title = "Credits in the app: the game's licence, the icon's, and the software it ships"
kind = "feature"
status = "done"
depends_on = []
+++

# Credits in the app: the game's licence, the icon's, and the software it ships

The app's icon is adapted from Lorc's "Bubbles" (game-icons.net, CC BY 3.0), which asks for a
credit reasonable to the medium, and the site ships other people's code (Svelte, and the crates
of both WebAssembly modules), whose licences ask for their notices to go with every copy.

Done (2026-12-25), as the owner chose it:

- **Scope:** the icon's credit and the licences of every third-party package shipped, generated
  at build time, so the list never goes stale.
- **The game's licence:** MIT, in a new [LICENSE](../../LICENSE) for the repository, with its
  exceptions: the icon (CC BY 3.0) and the archived game's font (GPL).
- **Form:** Markdown, `licenses.md`, rendered at build time into a styled page, `licenses.html`
  (cmark-gfm, safe mode, in a template with the app's theme). Both are at the site's root.
- **Not precached** by the service worker.
- **The start screen** has a *Credits* button at its foot, opening a popover with the three
  lines and links.

See [docs/architecture.md](../../docs/architecture.md) ("Credits") and the entry of 2026-12-25.
