# SPDX-FileCopyrightText: 2026 Stepan Manookian
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later AND MIT

{
  description = "Calendar, a terminal calendar with two-way sync";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      inherit (nixpkgs) lib;
      forLinuxSystems = lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
      ];
      packages = forLinuxSystems (
        system:
        let
          calendar = nixpkgs.legacyPackages.${system}.callPackage ./packaging/default.nix { };
        in
        {
          inherit calendar;
          default = calendar;
        }
      );
    in
    {
      inherit packages;
      checks = forLinuxSystems (system: {
        inherit (packages.${system}) calendar;
      });
      devShells = forLinuxSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              clippy
              rustc
              rustfmt
              xdg-utils
            ];
          };
        }
      );
    };
}
