+++
title = "Does the installed app work on a real iPhone and Android phone?"
kind = "question"
status = "open"
depends_on = ["pwa-shell"]
+++

# Does the installed app work on a real iPhone and Android phone?

For the owner, once `pwa-shell` is deployed: what only a device or the live site can show
([mobile-pwa](../../docs/design/mobile-pwa.md#as-built-2026-12-25)). Problems found become items.

**The live site** (from a desktop browser's DevTools, Application tab):

- The worker installs at all: install refuses an `index.html` that is not byte-identical to the
  build, so a server that rewrites HTML would keep it from ever installing, silently. Application
  → Service workers shows it activated, and Cache storage shows `chain-reaction/shell-…`.
- Which deploy is live (the `gh-pages` branch or the Actions deploy), whether
  `/chain-reaction` redirects to `/chain-reaction/`, and the types served for `.wasm` and
  `.webmanifest`.
- Application → Manifest shows the App ID `/chain-reaction/`, the icons, and no errors.

**iPhone** (Safari, Share → Add to Home Screen):

- A game against the computer works offline in the installed app (its worker's script comes
  through the service worker); the most important check.
- The icon's corners, the launch colour, and that it opens standalone without the legacy
  `apple-mobile-web-app-*` metas.
- After a deploy, the update button appears on the start screen of a resumed app, and pressing it
  reloads into the new build.

**Android** (Chrome, Install app):

- The maskable icon under the launcher's mask, the splash screen, and the name not truncated.
- Join links open the installed app.
- Offline play, and the update button, as on the iPhone.

**Saved games** (`phone-essentials`), on both phones, in the installed app:

- Kill the app from the switcher mid-game; reopening goes straight back into the game.
- Go Home, kill the app; reopening shows the start screen with Resume.
- The Android back gesture mid-game, then reopen: straight back in.
- Whether iOS fires `visibilitychange` before a kill often enough for the second case to hold
  when another tab of the app was on the start screen.

**The phone frame** (`phone-essentials`), in the installed app on both phones, in portrait and
landscape:

- Nothing under the notch, the status bar or the home indicator; Android edge-to-edge too.
- No pull-to-refresh in Chrome on Android; how Safari bounces at the top.
- No zoom when the seat menu, the horizon's moves or the join link is focused.

**Touch and Share** (`phone-essentials`):

- No hover look (ghost chip, accent border, lit card) stays after a tap; a tapped tree card keeps
  its cell hinted while it has the focus, and the strip under the tree shows that card.
- The breadcrumbs' row scrolls sideways under a finger without scrolling the page.
- Share opens the share sheet with the title and the link; cancelling it does nothing. On iOS,
  whether switching to an app from the sheet fires `pagehide`, which today ends a hosted game.
- The hit areas, with a finger.
