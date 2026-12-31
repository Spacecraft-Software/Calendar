# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the checked-out source. flake.nix calls this file. Before a release,
# replace `src` with fetchFromGitHub for the tag and its hash (Standard §5.5).
{
  lib,
  rustPlatform,
  makeWrapper,
  texinfo,
  xdg-utils,
}:
let
  manifest = (lib.importTOML ../Cargo.toml).package;
in
rustPlatform.buildRustPackage {
  pname = manifest.name;
  inherit (manifest) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../LICENSE
      ../LICENSES
      ../README.md
      ../crates
      ../doc
      ../docs/logo/calinator.svg
      ../examples
      ../packaging/calinator.desktop
      ../src
      ../tests
    ];
  };
  cargoLock.lockFile = ../Cargo.lock;
  cargoBuildFlags = [
    "-p"
    "calinator"
  ];
  cargoTestFlags = [ "--workspace" ];
  # Tests run in release here; keep the overflow checks on (Standard §3.2.2).
  env.CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS = "true";

  # Cargo.toml enables rusqlite's bundled SQLite.
  dontCargoUseSystemLibs = true;
  nativeBuildInputs = [
    makeWrapper
    texinfo
  ];

  postInstall = ''
    install -Dm644 packaging/calinator.desktop "$out/share/applications/calinator.desktop"
    install -Dm644 docs/logo/calinator.svg "$out/share/icons/hicolor/scalable/apps/calinator.svg"
    install -Dm644 LICENSE "$out/share/licenses/calinator/LICENSE"
    install -Dm644 LICENSES/MIT.txt "$out/share/licenses/calinator/LICENSE.MIT"
    install -Dm644 README.md "$out/share/doc/calinator/README.md"
    mkdir -p "$out/share/info"
    makeinfo doc/calinator.texi -o "$out/share/info/calinator.info"
    wrapProgram "$out/bin/calinator" --prefix PATH : ${lib.makeBinPath [ xdg-utils ]}
  '';

  meta = {
    inherit (manifest) description;
    homepage = "https://github.com/Spacecraft-Software/calinator";
    license = with lib.licenses; [
      gpl3Plus
      mit
    ];
    mainProgram = "calinator";
    platforms = lib.platforms.linux;
  };
}
