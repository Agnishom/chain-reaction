{
  description = "Chain Reaction: a web game, a game-playing algorithm, and a Lean theory of the game";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      # The systems for which an official Lean release is pinned in nix/lean.nix.
      systems = [
        "aarch64-darwin"
        "x86_64-linux"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      # Each derivation sees only the files it needs, so that editing the devlog rebuilds nothing.
      sourceOf =
        paths:
        lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions paths;
        };
      rustSrc = sourceOf [
        ./Cargo.toml
        ./Cargo.lock
        ./.cargo
        ./clippy.toml
        ./crates
        ./tools
        ./scripts
      ];

      perSystem =
        pkgs:
        let
          # Must match the `wasm-bindgen` crate version in Cargo.toml exactly. [tag:wasm-bindgen-version]
          wasm-bindgen-cli = pkgs.wasm-bindgen-cli_0_2_130;

          lean = pkgs.callPackage ./nix/lean.nix { };

          # Compilers for the C code in Rust crates (ring, blake3), by cc-rs's per-target variables.
          # For the browser, an unwrapped clang, which can target wasm32 (the wrapped one adds
          # flags for the host), and llvm-ar. [tag:ring-wasm-cc]
          wasmCc = {
            CC_wasm32_unknown_unknown = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
            AR_wasm32_unknown_unknown = "${pkgs.llvmPackages.llvm}/bin/llvm-ar";
          };
          # Natively, the toolchain's compiler: the Lean release puts its own clang on the dev
          # shell's PATH ahead of it, and that one finds no C headers.
          nativeCc = {
            "CC_${lib.replaceStrings [ "-" ] [ "_" ] pkgs.stdenv.hostPlatform.rust.rustcTarget}" =
              "${pkgs.stdenv.cc}/bin/cc";
          };

          # Mathlib and its dependencies, at the revisions in theory/lake-manifest.json, with the
          # oleans from Mathlib's cache, so that Mathlib is never built here. A fixed-output
          # derivation may use the network; its hash pins the result. Update `outputHash` whenever
          # the manifest or the toolchain changes. [tag:lean-packages]
          lean-packages = pkgs.stdenv.mkDerivation {
            name = "chain-reaction-lean-packages";
            src = lib.fileset.toSource {
              root = ./theory;
              fileset = lib.fileset.unions [
                ./theory/lakefile.toml
                ./theory/lake-manifest.json
                ./theory/lean-toolchain
              ];
            };
            nativeBuildInputs = [
              lean
              pkgs.git
              pkgs.curl
            ];
            env = {
              GIT_SSL_CAINFO = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
              SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
            };
            buildPhase = ''
              export HOME=$TMPDIR
              # Clones the packages at the manifest's revisions, then fetches the oleans.
              lake exe cache get
            '';
            # Keep only what was fetched, which does not depend on the platform or the clone: no
            # git metadata and no native objects. Modules built here (for the `cache` tool) are
            # dropped too, since their traces record this build's paths; the theory check
            # rebuilds any of them it needs.
            installPhase = ''
              cd .lake/packages
              find . -maxdepth 2 -name .git -exec rm -rf {} +
              find . -name '*.c.o*' -delete
              rm -rf mathlib/.lake/build/bin
              grep -rl --include='*.trace' ${lean} . | while read -r trace; do
                dir=$(dirname "$trace")
                module=$(basename "$trace")
                module=''${module%%.*}
                for d in "$dir" "''${dir/\/lib\/lean\//\/ir\/}" "''${dir/\/ir\//\/lib\/lean\/}"; do
                  rm -f "$d/$module".*
                done
              done
              cp -r . $out
            '';
            dontFixup = true;
            outputHashMode = "recursive";
            outputHashAlgo = "sha256";
            outputHash = "sha256-Dchtmo5O5/c8H40Q7xQ4S8iL3shFeKvs6A6c8iKq2a8=";
          };

          # A derivation that runs cargo offline, against dependencies vendored from Cargo.lock.
          cargoDerivation =
            name: attrs:
            pkgs.stdenv.mkDerivation (
              {
                inherit name;
                src = rustSrc;
                cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./Cargo.lock; };
                nativeBuildInputs = [
                  pkgs.rustPlatform.cargoSetupHook
                  pkgs.cargo
                  pkgs.rustc
                ]
                ++ attrs.extraInputs or [ ];
                installPhase = "touch $out";
              }
              // removeAttrs attrs [ "extraInputs" ]
            );

          # The browser's two WebAssembly modules, the engine's and online play's, with their
          # generated TypeScript bindings.
          engine-wasm = cargoDerivation "chain-reaction-engine-wasm" {
            extraInputs = [
              pkgs.lld
              wasm-bindgen-cli
            ];
            env = wasmCc; # [ref:ring-wasm-cc]
            buildPhase = ''
              patchShebangs scripts
              scripts/build-wasm $out # [ref:build-wasm]
            '';
            dontInstall = true;
          };

          devlog-index = pkgs.rustPlatform.buildRustPackage {
            pname = "devlog-index";
            version = "0.1.0";
            src = rustSrc;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "devlog-index"
            ];
            doCheck = false; # The workspace's tests run in checks.rust-tests.
            meta.mainProgram = "devlog-index";
          };

          # The licences of the crates compiled into each WebAssembly module, by cargo-about, offline,
          # against tools/licenses/about.toml [ref:accepted-licenses]: one JSON file per module, a
          # list of licence texts, each with the crates under it (this project's own left out).
          # A crate's NOTICE file would have to be passed on too, which cargo-about does not do, so
          # a shipped crate with one fails the build. [tag:wasm-licenses]
          wasm-licenses = cargoDerivation "chain-reaction-wasm-licenses" {
            extraInputs = [
              pkgs.cargo-about
              pkgs.jq
            ];
            buildPhase = ''
              mkdir $out
              for crate in wasm wasm-net; do
                cargo about generate --offline --manifest-path crates/$crate/Cargo.toml \
                  -c tools/licenses/about.toml --format json -o raw.json
                jq -r '.crates[].package | select(.name | startswith("chain-reaction") | not)
                  | .manifest_path' raw.json >manifests
                while read -r manifest; do
                  if ls "$(dirname "$manifest")" | grep -qi '^notice'; then
                    echo "$manifest: a NOTICE file to pass on" >&2
                    exit 1
                  fi
                done <manifests
                jq '[.licenses[] | {id, name, text, crates: ([.used_by[].crate
                    | select(.name | startswith("chain-reaction") | not)
                    | {name, version}] | unique)} | select(.crates | length > 0)]' \
                  raw.json >$out/$crate.json
              done
            '';
            dontInstall = true;
          };

          # The icons of the web app's manifest, rendered from the committed SVGs (web/icons): the
          # icon at 192 and 512 pixels, its maskable variant at the same sizes, and the Apple touch
          # icon on the dark background (iOS fills transparent corners with black). Never
          # committed: the build copies them into public/icons. [tag:web-icons]
          web-icons =
            pkgs.runCommand "chain-reaction-icons"
              {
                nativeBuildInputs = [
                  pkgs.resvg
                  pkgs.oxipng
                ];
              }
              ''
                mkdir $out
                cp ${./web/icons/icon.svg} $out/icon.svg
                for size in 192 512; do
                  resvg -w $size -h $size ${./web/icons/icon.svg} $out/icon-$size.png
                  resvg -w $size -h $size ${./web/icons/icon-maskable.svg} $out/maskable-$size.png
                done
                resvg -w 180 -h 180 --background '#161618' ${./web/icons/icon.svg} $out/apple-touch-icon.png
                oxipng -o max --strip safe $out/*.png
              '';

          # An npm project in web/, with dependencies from its lockfile and the engine in place.
          webDerivation =
            name: attrs:
            pkgs.buildNpmPackage (
              {
                inherit name;
                src = ./web;
                npmDeps = pkgs.importNpmLock { npmRoot = ./web; };
                inherit (pkgs.importNpmLock) npmConfigHook;
                # The generated engine bindings [ref:wasm-output] and the manifest's icons
                # [ref:web-icons]. Shared by every web derivation: `// attrs` below is shallow.
                preBuild = ''
                  mkdir -p src/lib
                  cp -r ${engine-wasm} src/lib/wasm
                  chmod -R u+w src/lib/wasm
                  mkdir -p public/icons
                  cp ${web-icons}/* public/icons/
                  chmod -R u+w public/icons
                '';
              }
              // attrs
            );

          # The site, with its credits: licenses.md and licenses.html, written after the build from
          # Vite's report of the npm packages bundled, wasm-licenses and the LICENSE file
          # [ref:licenses-page]; Vite's report itself is not deployed.
          web = webDerivation "chain-reaction-web" {
            nativeBuildInputs = [
              pkgs.jq
              pkgs.cmark-gfm
            ];
            installPhase = ''
              bash ${./scripts/licenses-page} dist ${wasm-licenses} ${./LICENSE} licenses/page.html
              rm -r dist/.vite
              cp -r dist $out
            '';
          };

          # The kill switch: the site with sw-retire.js in place of sw.js, to deploy if the service
          # worker ever misbehaves. Browsers then drop the app's caches, and the page is served
          # from the network as if it had no worker (web/src/sw/retire.ts).
          web-retired = pkgs.runCommand "chain-reaction-web-retired" { } ''
            cp -r ${web} $out
            chmod -R u+w $out
            cp $out/sw-retire.js $out/sw.js
          '';

          # Runs a check over a copy of the repository; the check passes if `script` succeeds.
          checkRepo =
            name: inputs: script:
            pkgs.runCommand name { nativeBuildInputs = inputs; } ''
              cd ${self}
              ${script}
              touch $out
            '';
        in
        {
          packages = {
            inherit
              engine-wasm
              wasm-licenses
              devlog-index
              web
              web-retired
              lean-packages
              ;
            default = web;
          };

          apps = {
            default = {
              type = "app";
              # At the deployed path, so that the service worker registers as it does on the site.
              meta.description = "Serve the built web UI on http://localhost:8080/chain-reaction/";
              program = lib.getExe (
                pkgs.writeShellApplication {
                  name = "serve-chain-reaction";
                  text =
                    let
                      root = pkgs.linkFarm "chain-reaction-root" [
                        {
                          name = "chain-reaction";
                          path = web;
                        }
                      ];
                      # Every file of the store is dated 1970, so a plain server answers a browser's
                      # revalidation of a later build with 304, and the service worker would never
                      # see the new build. Nothing is stored, so nothing is revalidated.
                      serve = pkgs.writeText "serve.py" ''
                        import functools, http.server, sys
                        class Handler(http.server.SimpleHTTPRequestHandler):
                            def end_headers(self):
                                self.send_header("Cache-Control", "no-store")
                                super().end_headers()
                        server = http.server.ThreadingHTTPServer(("127.0.0.1", 8080), functools.partial(Handler, directory=sys.argv[1]))
                        server.serve_forever()
                      '';
                    in
                    ''
                      echo "Serving http://localhost:8080/chain-reaction/"
                      exec ${lib.getExe pkgs.python3} ${serve} ${root}
                    '';
                }
              );
            };
            # Run from the repository root.
            devlog-index = {
              type = "app";
              meta.description = "Regenerate devlog/index.md";
              program = lib.getExe (
                pkgs.writeShellApplication {
                  name = "devlog-index";
                  text = "exec ${lib.getExe devlog-index} devlog";
                }
              );
            };
          };

          checks = {
            inherit web;

            rust-tests = cargoDerivation "rust-tests" {
              buildPhase = "cargo test --workspace --locked --offline";
            };

            # Warnings are errors via [workspace.lints] in Cargo.toml.
            clippy = cargoDerivation "clippy" {
              extraInputs = [ pkgs.clippy ];
              buildPhase = "cargo clippy --workspace --all-targets --locked --offline";
            };

            rustfmt = cargoDerivation "rustfmt" {
              extraInputs = [ pkgs.rustfmt ];
              buildPhase = "cargo fmt --all --check";
            };

            # Type checking, linting and formatting of the web UI, warnings included.
            web-lint = webDerivation "web-lint" {
              buildPhase = ''
                runHook preBuild
                npm run check
                npm run lint
                npm run format:check
              '';
              installPhase = "touch $out";
            };

            # The web UI's unit and property tests (vitest, fast-check).
            web-test = webDerivation "web-test" {
              buildPhase = ''
                runHook preBuild
                npm test
              '';
              installPhase = "touch $out";
            };

            # Builds the Lean theory; `#guard`s, examples and theorems are checked as it compiles.
            theory = pkgs.stdenv.mkDerivation {
              name = "chain-reaction-theory";
              src = ./theory;
              nativeBuildInputs = [
                lean
                pkgs.jq
              ];
              buildPhase = ''
                export HOME=$TMPDIR
                # The prefetched packages become path dependencies: as git dependencies, Lake would
                # want to clone them. Lake writes a few files next to them, so their directories
                # are made writable; the files themselves stay links into the store.
                mkdir -p .lake
                cp -rs ${lean-packages} .lake/packages
                find .lake/packages -type d -exec chmod u+w {} +
                # A few hashes in Mathlib's cache lack their leading zero, and Lake rewrites them
                # when it replays those modules, so they must be writable copies.
                find -L .lake/packages -name '*.hash' -size -16c | while read -r hash; do
                  cp --remove-destination "$(readlink -f "$hash")" "$hash"
                  chmod u+w "$hash"
                done
                jq '.packages |= map({type: "path", scope, name, manifestFile, inherited, configFile,
                  dir: ("./.lake/packages/" + .name)})' lake-manifest.json > manifest.json
                mv manifest.json lake-manifest.json
                sed -i 's|^git = .*|path = ".lake/packages/mathlib"|; /^rev = /d' lakefile.toml
                lake build --wfail
              '';
              installPhase = "touch $out";
            };

            # Every [ref:…] points at an existing [tag:…]; see https://github.com/stepchowfun/tagref
            tagref = checkRepo "tagref" [ pkgs.tagref ] "tagref check";

            # Local links and anchors in Markdown files resolve. Offline: no network access. old/ is
            # the archived Python game, kept as it was. lychee builds its HTTP client even offline,
            # and the Linux build sandbox has no CA certificates, so it is given nixpkgs' bundle.
            markdown-links = checkRepo "markdown-links" [ pkgs.lychee ] ''
              export SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt
              lychee --offline --no-progress --include-fragments --root-dir "$PWD" --exclude-path old './**/*.md'
            '';

            devlog-index = checkRepo "devlog-index" [ devlog-index ] "devlog-index --check devlog";

            nixfmt = checkRepo "nixfmt" [ pkgs.nixfmt ] "nixfmt --check flake.nix";

            shellcheck = checkRepo "shellcheck" [ pkgs.shellcheck ] "shellcheck scripts/* .githooks/commit-msg";

            # The CI workflows are valid, their shell steps included.
            actionlint = checkRepo "actionlint" [
              pkgs.actionlint
              pkgs.shellcheck
            ] "actionlint .github/workflows/*.yml";

            # The commit-msg hook accepts a message that answers the whole checklist, and refuses
            # one that misses an item or answers it outside the last paragraph. [ref:commit-checklist]
            commit-checklist = checkRepo "commit-checklist" [ pkgs.git ] ''
              answers=$(sed -n 's/^\([a-z][a-z-]*\) .*/Checked-\1: checked/p' .githooks/checklist)
              printf 'Subject\n\nBody.\n\n%s\nCo-Authored-By: A <a@example.com>\n' "$answers" >"$TMPDIR/all"
              printf 'Subject\n\nBody.\n\n%s\n' "$(head -n -1 <<<"$answers")" >"$TMPDIR/some"
              printf 'Subject\n\n%s\n\nCo-Authored-By: A <a@example.com>\n' "$answers" >"$TMPDIR/early"
              bash .githooks/commit-msg "$TMPDIR/all"
              for refused in some early; do
                if bash .githooks/commit-msg "$TMPDIR/$refused" 2>/dev/null; then
                  echo "the hook accepted the message '$refused'" >&2
                  exit 1
                fi
              done
            '';

            # The engine's WebAssembly module, which every visit loads, stays within its budget, so
            # that the split from online play's module cannot quietly erode
            # (docs/design/wasm-split.md). It measured 508,030 bytes on 2026-12-24; raise the budget
            # only on purpose.
            wasm-budget = pkgs.runCommand "wasm-budget" { } ''
              budget=640000
              size=$(wc -c <${engine-wasm}/chain_reaction_wasm_bg.wasm)
              if [ "$size" -gt "$budget" ]; then
                echo "the engine's module is $size bytes, over its budget of $budget" >&2
                exit 1
              fi
              touch $out
            '';

            # The built site is installable and works offline: the manifest sits at the root, beside
            # index.html, which links it and the Apple touch icon by relative URLs [ref:public-links],
            # and every icon the manifest names exists; the two service workers sit at the root and
            # parse as classic scripts (no import, export or import.meta), and every file in sw.js's
            # build record exists [ref:sw-build-record].
            web-manifest =
              pkgs.runCommand "web-manifest"
                {
                  nativeBuildInputs = [
                    pkgs.jq
                    pkgs.nodejs
                  ];
                }
                ''
                  cd ${web}
                  fail() { echo "web-manifest: $*" >&2; exit 1; }
                  [ -f manifest.webmanifest ] || fail "no manifest.webmanifest at the root"
                  for worker in sw.js sw-retire.js; do
                    [ -f "$worker" ] || fail "no $worker at the root"
                    node -e 'new (require("vm").Script)(require("fs").readFileSync(process.argv[1], "utf8"))' \
                      "$worker" || fail "$worker is not a classic script"
                  done
                  grep -o '/\*build\*/.*/\*build\*/' sw.js | sed 's|/\*build\*/||g' >"$TMPDIR/build.json"
                  jq -e '.version and .page and (.precache | length > 0) and (.onDemand | type == "array")' \
                    "$TMPDIR/build.json" >/dev/null || fail "sw.js has no build record"
                  jq -r '.precache[], .onDemand[]' "$TMPDIR/build.json" >"$TMPDIR/files"
                  while read -r file; do
                    [ -f "$file" ] || fail "sw.js names $file, which the build lacks"
                  done <"$TMPDIR/files"
                  for link in 'rel="manifest" href="./manifest.webmanifest"' \
                    'rel="apple-touch-icon" href="./icons/apple-touch-icon.png"'; do
                    grep -qF "$link" index.html || fail "index.html lacks <link $link>"
                  done
                  [ -f icons/apple-touch-icon.png ] || fail "no icons/apple-touch-icon.png"
                  jq -r '.icons[].src' manifest.webmanifest >"$TMPDIR/icons"
                  while read -r icon; do
                    [ -f "$icon" ] || fail "the manifest's icon $icon is missing"
                  done <"$TMPDIR/icons"
                  touch $out
                '';

            # The site carries its credits [ref:licenses-page]: licenses.md and licenses.html at the
            # root, naming the game's licence, the icon's and the packages shipped, the page with no
            # script; the start screen links it; neither is precached, nor Vite's report deployed.
            web-credits = pkgs.runCommand "web-credits" { } ''
              cd ${web}
              fail() { echo "web-credits: $*" >&2; exit 1; }
              for file in licenses.md licenses.html; do
                [ -f "$file" ] || fail "no $file at the root"
              done
              for name in "MIT License" "Copyright (c) 2026" "by Lorc" "CC BY 3.0" "### svelte" \
                "iroh " "wasm-bindgen " "## The engine's WebAssembly module" \
                "## Online play's WebAssembly module"; do
                grep -qF "$name" licenses.md || fail "licenses.md does not name $name"
              done
              ! grep -qi "<script" licenses.html || fail "licenses.html has a script"
              grep -qF "<h1>Credits</h1>" licenses.html || fail "licenses.html was not rendered"
              grep -lqF "licenses.html" assets/index-*.js || fail "the start screen does not link the credits"
              ! grep -qF "licenses" sw.js || fail "sw.js precaches the credits"
              [ ! -e .vite ] || fail "Vite's report is deployed"
              touch $out
            '';

            # Generated files are build outputs, never committed. [ref:wasm-output] [ref:web-icons]
            no-generated-files = checkRepo "no-generated-files" [ ] ''
              for generated in web/src/lib/wasm web/public/icons web/dist target theory/.lake; do
                if [ -e "$generated" ]; then
                  echo "generated output is committed: $generated" >&2
                  exit 1
                fi
              done
            '';
          };

          devShells.default = pkgs.mkShell {
            env = wasmCc // nativeCc; # [ref:ring-wasm-cc]
            # Enables the commit checklist's hook in this clone. [ref:commit-checklist]
            shellHook = ''
              if git rev-parse --is-inside-work-tree >/dev/null 2>&1 \
                && [ "$(git config --get core.hooksPath)" != .githooks ]; then
                git config core.hooksPath .githooks
              fi
            '';
            packages = [
              # Rust, and the engine's WebAssembly build
              pkgs.cargo
              pkgs.rustc
              pkgs.clippy
              pkgs.rustfmt
              pkgs.rust-analyzer
              pkgs.lld
              wasm-bindgen-cli
              # Web UI
              pkgs.nodejs
              # Theory
              lean
              # Repository checks
              pkgs.tagref
              pkgs.lychee
              pkgs.nixfmt
              pkgs.shellcheck
            ];
          };

          formatter = pkgs.nixfmt;
        };

      bySystem = forAllSystems perSystem;
    in
    lib.genAttrs [ "packages" "apps" "checks" "devShells" "formatter" ] (
      output: lib.mapAttrs (_: outputs: outputs.${output}) bySystem
    );
}
