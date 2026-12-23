{
  description = "Chain Reaction: a web game, a game-playing algorithm, and a Lean theory of the game";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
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

          # The engine for the browser: WebAssembly plus generated TypeScript bindings.
          engine-wasm = cargoDerivation "chain-reaction-engine-wasm" {
            extraInputs = [
              pkgs.lld
              wasm-bindgen-cli
            ];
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

          # An npm project in web/, with dependencies from its lockfile and the engine in place.
          webDerivation =
            name: attrs:
            pkgs.buildNpmPackage (
              {
                inherit name;
                src = ./web;
                npmDeps = pkgs.importNpmLock { npmRoot = ./web; };
                inherit (pkgs.importNpmLock) npmConfigHook;
                preBuild = ''
                  mkdir -p src/lib
                  cp -r ${engine-wasm} src/lib/wasm
                  chmod -R u+w src/lib/wasm
                '';
              }
              // attrs
            );

          web = webDerivation "chain-reaction-web" {
            installPhase = "cp -r dist $out";
          };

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
            inherit engine-wasm devlog-index web;
            default = web;
          };

          apps = {
            default = {
              type = "app";
              meta.description = "Serve the built web UI on http://localhost:8080";
              program = lib.getExe (
                pkgs.writeShellApplication {
                  name = "serve-chain-reaction";
                  text = "exec ${lib.getExe pkgs.python3} -m http.server --bind 127.0.0.1 --directory ${web} 8080";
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

            # Builds the Lean theory; `#guard`s, examples and theorems are checked as it compiles.
            theory = pkgs.stdenv.mkDerivation {
              name = "chain-reaction-theory";
              src = ./theory;
              nativeBuildInputs = [ pkgs.lean4 ];
              buildPhase = ''
                export HOME=$TMPDIR
                lake build
              '';
              installPhase = "touch $out";
            };

            # Every [ref:…] points at an existing [tag:…]; see https://github.com/stepchowfun/tagref
            tagref = checkRepo "tagref" [ pkgs.tagref ] "tagref check";

            # Local links and anchors in Markdown files resolve. Offline: no network access.
            markdown-links = checkRepo "markdown-links" [ pkgs.lychee ] ''
              lychee --offline --no-progress --include-fragments --root-dir "$PWD" './**/*.md'
            '';

            devlog-index = checkRepo "devlog-index" [ devlog-index ] "devlog-index --check devlog";

            nixfmt = checkRepo "nixfmt" [ pkgs.nixfmt ] "nixfmt --check flake.nix";

            shellcheck = checkRepo "shellcheck" [ pkgs.shellcheck ] "shellcheck scripts/*";
          };

          devShells.default = pkgs.mkShell {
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
              pkgs.lean4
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
