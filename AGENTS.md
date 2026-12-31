# Calinator

Terminal calendar with two-way sync, in Rust. This is the Spacecraft Software hard fork of smanookian/calinator at v0.2.12. Do not merge from upstream. Do not open issues or pull requests upstream.

## Commands

| Task | Command |
|------|---------|
| Build | `cargo build --locked -p calinator` |
| Test | `cargo test --locked --workspace` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format | `cargo fmt --all` |
| Licenses | `reuse lint` |
| Dependencies | `cargo audit` |
| Restore check | `python3 tests/terminal_restore.py target/debug/calinator` |
| Manual | `makeinfo doc/calinator.texi -o /tmp/calinator.info` |

## Layout

| Path | Contents |
|------|----------|
| `src/cli.rs` | Commands (clap) |
| `src/output.rs`, `src/introspect.rs` | JSON envelope, errors, `schema`, `describe`, `mcp` |
| `src/linear.rs` | Accessible mode |
| `src/protocols.rs`, `src/app/term.rs` | Terminal protocols and restore |
| `src/app/` | Full-screen app |
| `src/sync/` | CalDAV, Google, Outlook and vdir sync |
| `crates/themes/` | Themes. `assets/steelbore.toml` is a copy of the canonical palette file |

## Versions

`X.Y.Z+spacecraft.N`. `X.Y.Z` is the upstream version this fork started from, and it does not change. For each release of this edition, raise `N` by one. Change it in `Cargo.toml`, `packaging/guix.scm`, `packaging/PKGBUILD`, `doc/calinator.texi` and `CHANGELOG.md`. The tag is `vX.Y.Z+spacecraft.N`.

## Invariants

- Do not write a color value by hand. Read Steelbore colors from `crates/themes/assets/steelbore.toml`. To update that file, copy the canonical one.
- Make every theme pass the contrast tests.
- Require `--scope` for a change to a repeating event.
- Keep `--dry-run` free of writes.
- Keep the output of `calinator bar` in the Waybar format.
- Remove control characters from calendar text before you print it (`output::plain`).
- Do not send escape sequences to a pipe or under an agent (`protocols::enabled`).
- Keep the upstream MIT notice in `LICENSES/MIT.txt` unchanged.
- Give each new file an SPDX header or an entry in `REUSE.toml`.

## Project posture

- Posture: Personal / Hobby.
- Assurance category (Standard §19): B (2026-12-31). Raised to A: credential handling (`src/accounts.rs`, `src/oauth.rs`) and program installation (`src/update.rs`, `install.sh`). Sync stays B, because it keeps the version that a conflict replaces.
- Local-time data: event times keep their own time zone (Standard §14.2.1). Machine output also gives UTC.
