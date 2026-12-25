# The web app on phones, as a progressive web app: findings and plan

Researched on 2026-12-24 at the owner's request ([entry](../../devlog/entries/2026-12-24-mobile-pwa.md)),
by reading the committed code, emulating phones in a headless Chrome, measuring the built
WebAssembly, and checking platform claims against sources (41 claims checked: 33 upheld, 2
corrected, 6 unconfirmed). Nothing here is decided until the owner says so; the open decisions are
listed at the end.

## Where the app stands

- No manifest, no icons, no service worker, no `theme-color`; `web/index.html` has only a charset,
  a viewport and a title. GitHub Pages serves every file with `Cache-Control: max-age=600`, gzip
  only, and no custom headers.
- In its favour: content-hashed assets under `assets/`, relative URLs (`base: "./"`), the setup in
  `localStorage` and no state in the URL but a guest's `#join=` fragment.
- The search and the analysis stop on wall-clock deadlines, so a slow phone still answers on time
  (analysis on 9×6 drops to 1 step). The search's linear memory stays under 2 MiB; each module
  instance costs about 30 MB on V8, with up to three instances (page and two workers). Nothing runs
  while idle.
- Every keyboard shortcut has a touch equivalent, the board and buttons have
  `touch-action: manipulation`, and the analysis tree pans and pinches by touch.

## Plan, in four items

1. **Installable and offline** (`pwa-shell`, M).
   - A manifest in `web/public/`: `start_url` and `scope` `"./"` (they resolve against the
     manifest's URL, so `/chain-reaction/`); `id` set explicitly to `/chain-reaction/`, since `id`
     resolves against the origin, which `isomorphism.xyz` shares with other projects; `display`
     `standalone`; icons 192 and 512 (`any` and `maskable`), an SVG, and an `apple-touch-icon`;
     `theme-color`.
   - Icons drawn from the game's own chips and colours, as an SVG, the PNGs generated in the flake.
   - A hand-written service worker, with a small Vite plugin that writes the precache list and a
     build hash. `vite-plugin-pwa` would add about 330 npm packages, and Workbox skips files over
     2 MiB by default (the WebAssembly). Precache the page, both worker chunks (they load lazily,
     so a cache filled at run time would fail offline) and the core module; cache the network
     module on first use. Cache names prefixed, since the origin is shared.
   - Updates never reload a game in progress: the waiting version takes over from the start
     screen, or when the player chooses.
   - It also fixes a deploy skew today: a page opened before a deploy that then starts a computer
     game requests a worker chunk that no longer exists.
2. **Phone essentials** (`phone-essentials`, M).
   - Keep a game in progress (setup and history) and offer it back on reopening: pull-to-refresh,
     the Android back gesture in a standalone window (the app only uses `replaceState`) and the OS
     killing a backgrounded app all lose it today.
   - `overscroll-behavior` against pull-to-refresh (partial in Safari, to check on a device).
   - Tap targets of at least 44 px (toolbar and steppers are 40, card buttons about 22).
   - What only tooltips say (exact scores and risk ranges on cards, icon names) shown another way;
     the ghost chip and the board-to-panel link work only on hover.
   - Safe areas (`viewport-fit=cover`, `env(safe-area-inset-*)`) once standalone; controls at
     16 px or more, so iOS does not zoom in on the seat menu or the link field.
   - A Share button for the join link (`navigator.share`), beside copy and the QR code.
3. **Layouts** (`phone-layouts`, M). Analysis mode in portrait shrinks cells to 28 px at 390×844
   and 17 px on an iPhone SE: the biggest problem found. Landscape is not designed for (9×6 cells
   are 30 px with half the width empty).
4. **Online play on phones** (`online-mobile`, L).
   - iOS closes a backgrounded page's WebSockets after about 10 s; a guest drops after about 30 s
     (QUIC idle timeout) and reclaims its seat on return, if the page lived. A backgrounded host
     stalls everyone; a killed host loses the game, and guests retry every 8 s without end or
     explanation.
   - The host ends the session on `pagehide`, which iOS may fire on a mere app switch
     (unconfirmed): it would end the game for everyone.
   - Seat recovery relies on `sessionStorage` and the `#join=` fragment, which do not survive an
     installed app being closed and reopened.
   - The Screen Wake Lock API (in Home Screen apps since iOS 18.4) keeps the screen on during an
     online game. WebKit bug 308073 (WebSockets hanging after resume) is a risk to watch.

## Platform facts (checked)

- **iOS:** no install prompt; Add to Home Screen from the Share menu, also in other browsers since
  iOS 16.4; since iOS 26 every site added opens as a web app. A Home Screen app's storage is
  separate from Safari's, so settings do not carry over; the 7-day deletion of script-writable
  storage is not expected to hit an installed app's own data. Links tapped elsewhere (Messages,
  Mail) open Safari, never the installed app. Web Push works only for installed apps (unused).
- **Android Chrome:** installing from the menu needs a manifest with a name, 192 and 512 px icons,
  `start_url` and a standalone-like `display`; no service worker since Chrome 108. Whether the
  automatic install prompt still needs a fetch handler is unclear (current Chromium code has no
  such check; the documentation still says so). An installed WebAPK can open in-scope join links.
- WebAssembly, module workers and WebSockets are supported in WebKit; that they behave the same in
  standalone mode is likely but not documented.

## For the owner to decide

- ~~The icon design.~~ Decided 2026-12-24: game-icons' "Bubbles" by Lorc (CC BY 3.0, drawn
  2016), with a warm radial gradient (yellow, orange, vermilion) on a dark rounded square;
  [web/icons](../../web/icons/README.md).
- ~~The splash colour.~~ Decided 2026-12-24: dark, `#161618` (the dark theme's background), as
  the icon's.
- ~~Keeping games in progress.~~ Decided 2026-12-24: yes, on every device, with a restore
  handshake for online games; [online-resume.md](online-resume.md).
- ~~Orientation.~~ Decided 2026-12-24: left unlocked (no `orientation` in the manifest), since
  boards have any aspect; `phone-layouts` handles portrait and landscape.
- Every item needs a final check on a real iPhone and Android phone; none of this can be tested
  in `nix flake check`.

## As built (2026-12-25)

`pwa-shell`, planned by a workflow of readers, competing designs, judges and a critic, with the
owner's eleven decisions taken one at a time. How it works: [architecture](../architecture.md),
*Installing* and *Offline*.

- **The manifest's description** is the owner's: "Abelian sandpiles with colours, as a game for
  two or more players."
- **Icons:** a committed maskable SVG (the drawing scaled by a further 0.78, within 39.7% of the
  size from the centre); the PNGs rendered by the flake. No legacy `apple-mobile-web-app-*` metas
  and no startup images until a phone shows they are needed.
- **What is precached:** the network's small chunk of bindings (24 KB) as well as the page, both
  workers' scripts and the engine's module, so a page always finds its build's chunks; the
  network's `.wasm` (4.5 MB) is stored on first use, as planned.
- **Only the current build is kept** (the owner's choice over keeping the previous one too).
  Pressing the update button in one tab while another tab of the app is open on the old build
  leaves that tab without its old files: a computer game or a review it then starts can fail
  until it reloads.
- **No `clients.claim()`:** a first visit works offline from its next load.
- **Updates only by the player's press** (the owner's choice over taking over before start or when
  an idle start screen is hidden): an update button beside the start screen's title, shown while
  a newer build waits and only on the idle start screen. Otherwise the browser moves to the new
  build once every tab of the app has closed. A page another tab moved to a new build is offered
  the update again, since its files may be gone.
- **Registration only at `/chain-reaction/`**, so that `vite preview`, at the root of a port other
  projects share, registers nothing; `nix run` serves at `/chain-reaction/` for local checks.
- **A kill switch** (`web-retired`), built and tested before it is needed.
- **Fail closed on a rewritten page:** install refuses an `index.html` that is not byte-identical
  to the build, so a server or CDN that rewrites HTML would keep the worker from ever installing,
  silently. To check on the live site.
- **After a deploy that changed the network's module**, a page whose build never fetched it cannot
  load online play until it moves to the new build: a reload alone keeps the old build while the
  new one waits.

## Phone essentials: decided (2026-12-25)

`phone-essentials` was planned by a workflow of four readers, three competing designs, two judges
and a critic; the owner took its decisions on 2026-12-25.

- **Hot-seat and computer games are saved** in `localStorage` after every move, with the mode,
  the seed, the seat and the display (game or analysis). The save is replaced at the first move
  of the next local game, so a mistaken Home, New game or Again loses nothing.
- **Reopening goes straight back into the game**, whatever closed it: a reload, pull-to-refresh,
  the back gesture, a killed app. It does so only for an unfinished game the player was in when
  the page went away: a player who went Home finds the start screen, so that the update button,
  which reloads from the start screen only, does not throw them back into the game. A join link
  still goes straight to joining.
- **The start screen offers the saved game:** "Resume game" for an unfinished one, "Last game"
  for a finished one, which opens its review. A bare primary button with the mode's icon.
- **A save that cannot be restored is reported** in one line, and so is storage that cannot be
  written.
- **Two tabs:** a tab that opens while another tab plays the saved game says so in one line, and
  still opens the game; the last tab to save wins.
- **The Android back gesture** is left as it is: it closes the app, and reopening restores the
  game.
- **Updates** still apply only from the idle start screen.
- **A change to the rules or the vertex numbering** is not guarded: an old save would replay
  under the new rules. The owner accepts the risk.
- **Analysis cards on touch:** a strip under the tree for the selected card, with its exact score
  and range, a run's cells, and Play and Focus buttons of 44 px.
- **Icon-only controls** keep their icons; three facts that only tooltips told become text: the
  word "Update" on the update button, the horizon range, and "for you" in the analysis header.
- **Toolbar buttons** keep their 40 px look, with a 44 px area that takes the tap.
- **Share** takes the existing `share` glyph and sends a title and the link; the toolbar's Invite
  gets an icon of its own.

## Phone essentials: as built (2026-12-25)

`phone-essentials` landed in five commits, each built by a workflow (an implementer; reviewers
from two or three lenses, each followed by an adversarial verifier; a fixer) and checked in
Chrome: [entry](../../devlog/entries/2026-12-25-phone-essentials.md). How it works:
[architecture](../architecture.md), *Saved games* and *On phones*.

- **Saved games** follow the decisions above. One rule was added to make two of them meet: the
  save records whether the player had left the game (`left`), and each tab records the game it
  shows in `sessionStorage`, so that a tab on the start screen, or a player who went Home and then
  pressed the update button, does not reload into the game.
- **The frame:** `viewport-fit=cover` and safe-area paddings; `overscroll-behavior-y: none` on
  the root; every field's text at 16px.
- **Tap targets:** 44px, stated once (`--tap`); the toolbar and the analysis panel's collapse
  button keep their look with a larger hit area.
- **Touch:** hover looks only under `(hover: hover)`; the strip under the analysis tree, which
  shows on every device (keyboard users cannot see tooltips either), with the cards' own small
  buttons hidden where the pointer is coarse; "Update", the horizon's range and "for you" as text. The update
  button's download arrow, which could read as a download, was then replaced by an arrow up in a
  circle, chosen by the owner from four drawn candidates (2026-12-25).
- **Share:** shown where `navigator.share` exists; a cancel is silent, any other failure copies
  the link.
- **Left for `phone-layouts`:** board cells, the tree's cards and the chart; the review's panel
  spills at 320px.
