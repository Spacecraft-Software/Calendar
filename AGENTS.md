# Calendar

Terminal calendar with two-way sync, in Rust. This is the Spacecraft Software hard fork of smanookian/calinator at v0.2.12. Do not merge from upstream. Do not open issues or pull requests upstream. The project was named Calinator until 2026-12-31; to rename it again, follow `RENAMING.md`.

## Commands

| Task | Command |
|------|---------|
| Build | `cargo build --locked -p calendar` |
| Test | `cargo test --locked --workspace` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Format | `cargo fmt --all` |
| Licenses | `reuse lint` |
| Dependencies | `cargo audit` |
| Restore check | `python3 tests/terminal_restore.py target/debug/calendar` |
| Manual | `makeinfo doc/calendar.texi -o /tmp/calendar.info` |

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

## Weekly upstream and security check

**Do this once a week.** At the start of a session, compare today with the date in the table below. If seven days or more have passed, tell the maintainer and run the check before other work.

1. Upstream changes: `git fetch --no-tags https://github.com/smanookian/calinator.git main`, then `git log --oneline <commit in the table>..FETCH_HEAD`.
2. Upstream releases and advisories: `gh release list -R smanookian/calinator` and `gh api repos/smanookian/calinator/security-advisories`.
3. Our dependencies: `cargo audit`, and the Audit workflow and Dependabot pull requests of this repository.
4. Report what you found. Port a security fix by hand, in a pull request. Do not merge upstream.
5. Update the table in the same pull request.

| Last check | Upstream commit seen | Result |
|---|---|---|
| 2026-12-31 | `bceeb00` (v0.2.12) | No new commits or advisories. `cargo audit`: no vulnerabilities, 5 unmaintained crates |

## Versions

`X.Y.Z+spacecraft.N`. `X.Y.Z` is the upstream version this fork started from, and it does not change. For each release of this edition, raise `N` by one. Change it in `Cargo.toml`, `packaging/guix.scm`, `packaging/PKGBUILD`, `doc/calendar.texi` and `CHANGELOG.md`. The tag is `vX.Y.Z+spacecraft.N`.

## Requirements

The requirements are in `doc/requirements.texi`, prefix `CLD`. When you change behavior, change the requirement. Put `// Verifies: CLD-SRS-NNN` above the test that shows it. Never reuse an identifier: mark a dropped requirement `withdrawn`.

## Invariants

- Do not write a color value by hand. Read Steelbore colors from `crates/themes/assets/steelbore.toml`. To update that file, copy the canonical one.
- Make every theme pass the contrast tests.
- Require `--scope` for a change to a repeating event.
- Keep `--dry-run` free of writes.
- Keep the output of `calendar bar` in the Waybar format.
- Remove control characters from calendar text before you print it (`output::plain`).
- Do not send escape sequences to a pipe or under an agent (`protocols::enabled`).
- Keep the upstream MIT notice in `LICENSES/MIT.txt` unchanged.
- Give each new file an SPDX header or an entry in `REUSE.toml`.

## Project posture

- Posture: Personal / Hobby.
- Assurance category (Standard §19): B (2026-12-31). Raised to A: credential handling (`src/accounts.rs`, `src/oauth.rs`) and program installation (`src/update.rs`, `install.sh`). Sync stays B, because it keeps the version that a conflict replaces.
- Local-time data: event times keep their own time zone (Standard §14.2.1). Machine output also gives UTC.
