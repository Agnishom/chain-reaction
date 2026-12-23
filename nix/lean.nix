# The official Lean release, rather than nixpkgs' build of it: Mathlib's olean cache is only valid
# for the exact toolchain that built it, which this is.
{
  lib,
  stdenv,
  fetchurl,
  zstd,
  autoPatchelfHook,
}:
let
  # Must match theory/lean-toolchain and Mathlib's tag in theory/lakefile.toml. [tag:lean-version]
  version = "4.37.1";
  releases = {
    aarch64-darwin = {
      platform = "darwin_aarch64";
      hash = "sha256-DfYSOvf8dWvZ9WiK/r9wDxv2QS2ZflgbJ+NBr7RcinU=";
    };
    x86_64-linux = {
      platform = "linux";
      hash = "sha256-3TVNjxJBTePKnFMpDHDDj0JyvW1sm2Wdok/TQ4hzvqE=";
    };
  };
  release =
    releases.${stdenv.hostPlatform.system}
      or (throw "no Lean release is pinned for ${stdenv.hostPlatform.system}");
in
stdenv.mkDerivation {
  pname = "lean";
  inherit version;
  src = fetchurl {
    url = "https://github.com/leanprover/lean4/releases/download/v${version}/lean-${version}-${release.platform}.tar.zst";
    inherit (release) hash;
  };
  nativeBuildInputs = [ zstd ] ++ lib.optionals stdenv.hostPlatform.isLinux [ autoPatchelfHook ];
  buildInputs = lib.optionals stdenv.hostPlatform.isLinux [ stdenv.cc.cc.lib ];
  dontConfigure = true;
  dontBuild = true;
  installPhase = ''
    mkdir -p $out
    cp -r ./* $out/
  '';
  # The release's binaries are used as built; on macOS, rewriting them would break their signatures.
  dontStrip = true;
  dontFixup = stdenv.hostPlatform.isDarwin;
  meta.mainProgram = "lean";
}
