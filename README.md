# Chain Reaction

The game Chain Reaction: a web UI to play it (on one computer, over the network, or against an
algorithm), an algorithm that plays it, a Lean theory of the game, and interactive pages that
explain what we find. See [preamble.md](preamble.md) for the aims and principles, the
[devlog](devlog/index.md) for the state of the work, and the [glossary](docs/glossary.md) for the
terminology.

## Layout

| Path                    | What                                                              |
| ----------------------- | ----------------------------------------------------------------- |
| `crates/engine`         | The rules: a pure, deterministic Rust engine                      |
| `crates/ai`             | The algorithm: agents, search, and the arena                      |
| `crates/protocol`       | Games on a grid and the peer-to-peer protocol: pure, sans-IO      |
| `crates/net`            | The protocol over iroh: host and guest sessions                   |
| `crates/wasm`           | WebAssembly bindings of the engine, the computer and the analysis |
| `crates/wasm-net`       | WebAssembly bindings of online play, loaded only to play online   |
| `crates/wasm-interface` | The data types the two WebAssembly modules share                  |
| `web/`                  | The web UI (Svelte, TypeScript, Vite)                             |
| `web/icons`             | The app's icon and the drawing it is adapted from                 |
| `web/public`            | Files served unhashed at the site's root: the web app manifest    |
| `web/licenses`          | The page around the credits, which the build writes               |
| `web/src/sw`            | The service worker: offline play, built as `sw.js`                |
| `theory/`               | The Lean theory of the game                                       |
| `tools/devlog`          | Generates `devlog/index.md` from the entries                      |
| `tools/licenses`        | cargo-about's configuration, for the credits' crate licences      |
| `scripts/`              | Shared build scripts                                              |
| `devlog/`               | Decisions and progress, and the plan as a dependency graph        |

## Commands

Everything runs in the Nix dev shell (`nix develop`, or direnv with `.envrc`).

```sh
nix flake check              # every check: tests, lints, formatting, builds, theory, links
nix run                      # serve the built web UI on http://localhost:8080/chain-reaction/
nix run .#devlog-index       # regenerate devlog/index.md and plan.md after editing notes

cargo test --workspace       # Rust tests
cargo run --release -p chain-reaction-ai --bin arena -- --suite quick  # agents against each other
(cd web && npm run wasm)     # build the engine for the browser
(cd web && npm run dev)      # web UI with hot reload (builds the engine first)
(cd web && npm test)         # web UI unit and property tests (vitest, fast-check)
(cd theory && lake exe cache get)  # fetch Mathlib and its prebuilt oleans (once)
(cd theory && lake build)    # check the theory
```

## Licence and credits

Chain Reaction is under the MIT licence ([LICENSE](LICENSE)), except its icon and the archived
game's font, as the licence says. The site's *Credits*, on the start screen, list the licences of
everything it ships; the build writes them ([scripts/licenses-page](scripts/licenses-page)).

The app's icon is adapted from [Bubbles](https://game-icons.net/1x1/lorc/bubbles.html) by Lorc,
game-icons.net, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/); see
[web/icons](web/icons/README.md).
