# Renaming this project

Every place that holds the project's name, so that a future rename can follow the same path.

## History

| Date | From | To |
|---|---|---|
| 2026-12-31 | Calinator (`calinator`) | Calendar (`calendar`) |

## Words that are also ordinary words

The current name is also the name of a subcommand (`calendar calendar list`), a setting, a struct and a table. Do not rename it with a plain search and replace. Work through this list, and read each match.

## Places to change

| Place | What holds the name |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Package, library and binary name, `repository` |
| `src/`, `tests/`, `examples/` | `use <name>::`, `CARGO_BIN_EXE_<name>`, the clap `name` and examples, messages, JSON `tool` and MCP `serverInfo` |
| `src/settings.rs`, `src/store.rs`, `src/cli.rs` | Config folder, data folder, database file, `<NAME>_CONFIG` |
| `src/oauth.rs` | `<NAME>_GOOGLE_CLIENT_ID`, `_SECRET`, `<NAME>_MICROSOFT_CLIENT_ID`, the sign-in result page |
| `src/accounts.rs` | Keyring service name |
| `src/daemon.rs` | Unit file name and description |
| `src/notify.rs`, `src/ical.rs` | Notification names, iCalendar `PRODID` |
| `src/update.rs`, `src/output.rs` | Repository URLs, release asset names, `User-Agent`, files inside the archive, `--version` line |
| `src/legacy.rs` | The **previous** name. Add the name you leave here, and keep older ones |
| `install.sh`, `.github/workflows/release.yml` | Repository, asset names, installed file names |
| `flake.nix`, `packaging/` | Package name, desktop file, install script, URLs |
| `doc/<name>.texi` | File name, `@setfilename`, `@dircategory` entry, text |
| `docs/logo/<name>.svg` | File name |
| `README.md`, `AGENTS.md`, `SKILL.md`, `PLAN.md`, `SECURITY.md`, `NOTICE.md`, `REUSE.toml` | Text and paths |

## Stored in user data: handle, do not just rename

| Item | Rule |
|---|---|
| Database, `config.toml` | Read the old location and copy. Never move or delete it |
| Keyring entries | Read the old service name and copy to the new one |
| Environment variables | Accept the old spelling |
| Reminder service unit | Tell the user how to stop the old one |
| Outlook property `CalinatorUID` | **Never rename.** It is already on events at the server, and a new name would duplicate them |

## Outside this repository

| Place | Action |
|---|---|
| GitHub repository | Rename it. Set each clone's `origin` to the new URL |
| Local folder | Rename it |
| `Spacecraft-Software/Projects`, `PROJECTS.md` | Row, `gh-*` link, "Renamed from" note |
| Standard §15.1 | Only if the project has a subdomain |
| Google and Microsoft sign-in | The app registrations belong to upstream and still show "Calinator". Own registrations are needed to change that |
| Coding-agent memory keyed by folder path | Copy it to the new path |

## Never renamed

References to upstream Calinator, the MIT notice, `CREDITS.md`, old `CHANGELOG.md` entries, and the upstream material under `docs/` (screenshots, demo, posts, verification notes).

## Check

```sh
git grep -niw OLDNAME -- . ':!docs' ':!CHANGELOG.md' ':!RENAMING.md'
```

Each remaining match must fall under "Stored in user data" or "Never renamed".
