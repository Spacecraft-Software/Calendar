# Credits

## Calinator

This project is a hard fork of [Calinator](https://github.com/smanookian/calinator) by Stepan Manookian, taken at version 0.2.12 (commit `bceeb00`). The calendar, the sync engines, the terminal interface and most of the tests are their work. Their code is under the MIT license, and its notice is kept word for word in [LICENSES/MIT.txt](LICENSES/MIT.txt).

Changes made in this edition are under GPL-3.0-or-later. A file header names both licenses where a file holds both.

This edition also signs in to Google and Microsoft with the app registrations of the original project (Manookian LLC). The environment variables `CALINATOR_GOOGLE_CLIENT_ID`, `CALINATOR_GOOGLE_CLIENT_SECRET` and `CALINATOR_MICROSOFT_CLIENT_ID` replace them.

## Theme colors

- The Steelbore palettes come from the Spacecraft Software palette file, copied unchanged to `crates/themes/assets/steelbore.toml`.
- The other built-in themes use the published palettes of Catppuccin, Tokyo Night, Rosé Pine, Gruvbox, Nord, Dracula, One Dark, Solarized, Kanagawa, Everforest, Ayu and GitHub Primer.

## Libraries

`Cargo.lock` lists every library with its exact version. Each keeps its own license.
