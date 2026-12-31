# Calendar

A modern calendar for the terminal, for Linux and macOS.

This is the Spacecraft Software edition, a hard fork of [Stepan Manookian's Calinator](https://github.com/smanookian/calinator) at v0.2.12. It is developed independently and does not merge from upstream. See [CREDITS.md](CREDITS.md).

![Calendar: quick add, views and live themes](docs/demo/calinator-demo.gif)
![Week view, Catppuccin Mocha](docs/screenshots/week-catppuccin.png)
![Month view, Match Omarchy](docs/screenshots/month-omarchy.png)

- **Day, week, month and agenda views.** Overlapping events sit side by side; a red line shows the time now.
- **Quick add in plain words:** `lunch with Sarah tomorrow 1pm`, `gym every mon and wed 7am for 45m`, `trip dec 24 all day`.
- **Repeating events done right:** change or delete *this event*, *this and following* or *all events*.
- **Time zones:** events keep their own zone and show in yours. A second zone column if you want one. Correct across DST.
- **Reminders** as desktop notifications, on Linux also when the app is closed.
- **Invites:** answer yes / maybe / no. Before guests get an email, Calendar asks you.
- **Themes:** the Steelbore palettes and many others. By default Calendar follows the system theme, or your Omarchy theme live. Every theme passes a contrast test.
- **Accessible mode:** `calendar --accessible` works line by line, for screen readers.
- **Keyboard first,** mouse works too. Move an event with `shift+arrows` and change its length with `+` / `_`. Every key can be changed. Every setting is in the app.
- **Your date order:** "Dec 8" or "8 Dec", and `6/7` read as June 7 or July 6 (Settings → Dates).
- **For scripts and status bars:** a CLI with JSON output and `calendar --bar` for Waybar.
- **.ics files and webcal links:** import a file, or subscribe to a link (refreshed every hour).

- **Two-way sync** with Google, Outlook / Microsoft 365, iCloud and any CalDAV server (Fastmail, Nextcloud, Radicale). Works offline; nothing is lost when both sides change.
- **Or a local folder kept by vdirsyncer** (the vdir format khal uses): Calendar reads and writes the `.ics` files, vdirsyncer syncs them.

## Install

No release is published yet, so build from source or use Nix for now.

**Coming from Calinator?** The command is now `calendar`. The first run copies your calendar and reads your old settings and sign-ins; the old files stay. If you use the reminder service, run `systemctl --user disable --now calinator`, then `calendar daemon --install`. Note that macOS and the BSDs ship another `calendar` command, so make sure `~/.local/bin` comes first in your `PATH`.

**Install script** for Linux (x86_64) and macOS (Apple silicon and Intel). No sudo; puts `calendar` in `~/.local/bin`, and on Linux adds a desktop entry:

```bash
curl -fsSL https://raw.githubusercontent.com/Spacecraft-Software/Calendar/main/install.sh | sh
```

**From source:**

```bash
git clone https://github.com/Spacecraft-Software/Calendar calendar && cd calendar && ./install.sh
```

**Nix with flakes** on x86_64 or aarch64 Linux. Run directly from GitHub:

```bash
nix run github:Spacecraft-Software/Calendar
```

To install Calendar into your Nix profile:

```bash
nix profile install github:Spacecraft-Software/Calendar
```

Then run `calendar`. Check your setup with `calendar doctor`.

**Reminders with the app closed** (Linux): `calendar daemon --install` (a systemd user service).

**Updates:** at the first start Calendar asks whether it may look for a new version once a day. When one is out, press `U`: it shows what's new, installs it (checksum-checked) and restarts. Or run `calendar update`. What changed in each version: [CHANGELOG.md](CHANGELOG.md).

## Keys

Press `?` in the app for all keys. Change any key in Settings (`S`) → Keys: `enter` replaces a key, `a` adds another one.

**Settings file:** all settings and keys are also in `~/.config/calendar/config.toml`, so you can keep them in your dotfiles. Calendar writes it when you change a setting in the app and reads it at start. The top of the file lists every action name with its default keys; under `[keys]`, list only the ones you change:

```toml
[keys]
right = ["l", "right", "f9"]
help = ["?", "f1"]
```

If the file has a mistake, Calendar keeps using the last good settings and tells you the line (also in `calendar doctor`).

**Leave calendars out of "next":** the next event in the status line and in `calendar --bar` comes from every shown calendar. To skip some (weather, a partner's calendar) while still seeing them in the views, list them by name: `next_skip_calendars = ["Weather", "Holidays"]`.

**Hide repeating chores:** to keep a calendar but not its routine entries (say, "Water plants" every week on a shared calendar), list repeating event titles per calendar. One-off events with the same title still show:

```toml
[hide_repeating]
"Family" = ["Water plants", "Take out recycling"]
```

**Day first dates:** Settings → Dates (or `day_first = true` in the file) shows dates as "8 Dec" and reads `6/7` in quick add and date fields as the 6th of July. Written months ("8 dec", "dec 8") work either way.

**Transparent background:** Settings → Transparent background (or `transparent = true` in the file) leaves the theme's background out, so your terminal's own background, transparency or blur shows through. Dialogs stay solid.

| Key | Action |
|-----|--------|
| `h` `l` | previous / next day |
| `j` `k` | later / earlier (week, day), next / previous week (month) |
| `}` `{` | next / previous event |
| `d` `w` `m` `g` | day / week / month / agenda view |
| `t` | today |
| `[` `]` | previous / next week or month |
| `G` | go to a date |
| `a` | quick add · `A` full form |
| `enter` | open event · `e` edit · `x` delete |
| `shift+←→↑↓` or `M` | move the selected event: a day, or one row of time (a week in month view); `enter` saves, `esc` cancels |
| `shift+=` / `shift+-` (`+` / `_`) | make the selected timed event 15 minutes longer or shorter (combine with move; one `enter` saves both) |
| `ctrl+o` | in the event form: edit the title and notes in your `$EDITOR` |
| `J` | join the video call |
| `i` | invites: `y` yes, `m` maybe, `n` no |
| `/` | search events |
| `tab` | next pane; in the left pane `space` shows / hides a calendar |
| `b` | show / hide the side panes |
| `=` `-` | zoom in / out: 4, 2 or 1 rows per hour (day, week) |
| `T` · `S` · `?` | themes · settings · help |
| `U` | update Calendar |
| `@` | accounts · `s` sync now · `!` sync conflicts |
| `q` | quit |

![Quick add](docs/screenshots/quickadd-catppuccin.png)
![Changing a repeating event](docs/screenshots/scope-omarchy.png)
![Agenda, Catppuccin Latte](docs/screenshots/agenda-latte.png)

## Command line

Commands write text for people. In a pipe, or when `AI_AGENT`, `AGENT` or `CI` is set, they write JSON in a `{"metadata": …, "data": …}` envelope, and errors are JSON with a `hint` to run.

```bash
calendar agenda --days 3
calendar event list --from today --to fri --json
calendar event create "dentist fri 3pm-4pm"
calendar event edit ID --title "Dentist" --location "Main St 4" --when "fri 3pm-4pm"
calendar event edit ID --start 2026-11-02T05:30:00Z --scope this --when "10am"      # one instance of a series
calendar event edit ID --calendar Work --scope all                                 # move (with its series)
calendar event delete ID --start 2026-11-02T05:30:00Z --scope following --yes
calendar search dentist
calendar calendar list
calendar import invite.ics --calendar Work
calendar import webcal://example.com/team.ics   # subscribe (read-only)
calendar account list                           # last sync, changes waiting to sync, conflicts
calendar doctor
calendar describe                               # every command; also: schema, mcp
```

A change to a repeating event needs `--scope this|following|all`. `--dry-run` shows what would happen. The older plural forms (`events list`, `accounts`) still work. The full reference is the manual, [doc/calendar.texi](doc/calendar.texi).

### Sync status for scripts and bars

`calendar account list --json` reads the calendar file only, so it is cheap to call from a status bar: no sync, no network. Per account: `last_sync` (last successful sync), `error`, `pending` (changes made here that have not reached the server yet) and `conflicts` (versions Calendar kept for you to look at; see `!` in the app). The two counts are separate on purpose: pending changes drain to 0 at the next good sync, conflicts stay until you deal with them.

An offline laptop after two edits, with one older conflict (`error` starts with `offline:` and says what failed; it is `null` after a good sync):

```json
[
  {
    "id": "01m95bk5hxmhvj69ajqeyvsty9",
    "kind": "Google",
    "name": "you@gmail.com",
    "url": "",
    "user": "you@gmail.com",
    "last_sync": "2026-12-06T08:15:02Z",
    "error": "offline: …",
    "pending": 2,
    "conflicts": 1
  }
]
```

This is the `data` part of the answer. For example, a bar module that shows `⟳ 2` while changes wait and `! 1` while a conflict waits:

```bash
calendar account list --json | jq -r '.data | map(.pending) | add as $p | (if $p > 0 then "⟳ \($p)" else "" end)'
calendar account list --json | jq -r '.data | map(.conflicts) | add as $c | (if $c > 0 then "! \($c)" else "" end)'
```

`calendar conflicts --json` lists the conflicts themselves: the event's `title`, `calendar`, when it happened (`at`) and why (`note`), `yours` (your version, which was replaced; empty if you had deleted the event) and `current` (what is in the calendar now; empty if it is gone).

`calendar sync --json` syncs now. It exits with 1 when an account did not sync, with the reason in that account's `errors`. If another Calendar is already syncing, it waits up to a minute for its turn. For a scheduled job:

```bash
calendar sync --json > /tmp/calendar-sync.json || echo "sync failed"
calendar conflicts --json | jq -r '.data[] | "\(.at) \(.title): \(.note)"'
```

## Accounts and sync

Press `@` to add an account. Changes sync both ways about every 30 seconds while the app is open, and right after you change something. With the reminder service on (`calendar daemon --install`) they also sync when the app is closed.

- **iCloud:** make an app-specific password at [account.apple.com](https://account.apple.com) (Sign-In and Security → App-Specific Passwords), then enter your Apple ID and that password.
- **CalDAV** (Fastmail, Nextcloud, mailbox.org, Radicale…): the server address, your user name and password.
- **Google:** sign in once in the browser.
- **Outlook / Microsoft 365** (work, school, or a personal outlook.com / hotmail account): sign in once in the browser. Calinator is a verified Microsoft publisher app (Manookian LLC). If your organization only allows apps an admin approved, the sign-in page says so and an admin has to allow Calendar once. Outlook keeps one reminder per event (the earliest), can't hold every kind of repeat (Calendar tells you when one won't fit), and emails a meeting's guests itself when its organizer changes it.

Passwords and sign-ins live in the system keyring (the Keychain on macOS), never in Calendar's files. Calendar data goes only between your computer and your calendar service. Privacy policy: [stevinator.com/privacy](https://stevinator.com/privacy#calinator).

**Offline?** Changes wait and go up later. **Changed in two places?** The server's version wins, and yours is kept: press `!` to see it and bring it back.

**Answered an invite, but the organizer still sees "awaiting"?** Your answer goes to the organizer as an email ("Accepted: …"), sent by your calendar service. Spam filters sometimes catch these, and a calendar ignores answers that landed in spam. This happens most between different services, e.g. an Outlook / hotmail answer to a Gmail invite. The organizer can mark the answer as "Not spam" (in Gmail, also add a filter "Never send it to Spam" for your address), and you can answer again with `i`. Calendar always sends the answer again when you do.

```bash
calendar accounts                                   # list accounts and their state
echo "$PASSWORD" | calendar accounts add caldav https://caldav.fastmail.com you@fastmail.com
calendar sync                                       # sync now
```

## vdirsyncer (khal users)

If vdirsyncer already syncs your calendars into a folder, Calendar can use that folder instead of signing in itself. Press `@` → `a` → **Local folder**, and enter the `path` from vdirsyncer's config (e.g. `~/.calendars`). Or:

```bash
calendar accounts add vdir ~/.calendars --email you@example.org
```

Pass `--email` (repeatable) so invites addressed to you are recognized and can be answered with `i` / `y` / `n` / `m`. For a folder you added before, run the same command again with `--email`. Each subfolder with `.ics` files (or vdirsyncer's `displayname` / `color` files) is a calendar; folders holding something else are skipped, and one level deeper is searched too (`~/.calendars/fastmail/work`). Calendar writes changes back as `.ics` files; run `vdirsyncer sync` (or its timer) to send them to the server. A file vdirsyncer changed meanwhile is never overwritten: Calendar keeps your version in the conflicts list (`!`).

## Themes

Press `T` to choose a theme. The default, `system`, takes the theme named by your `steelbore/theme.toml` or `SPACECRAFT_THEME`, and `steelbore` when nothing names one. `NO_COLOR` gives a theme that uses only your terminal's colors. `calendar doctor` says which theme is in use and why. If you already have a settings file, your saved theme stays.

## Status bar (Waybar)

Add a module to `~/.config/waybar/config.jsonc`:

```jsonc
"custom/calendar": {
  "exec": "calendar --bar",
  "return-type": "json",
  "interval": 60,
  "on-click": "xdg-terminal-exec calendar"
}
```

It shows the next event with a countdown; the tooltip lists today. Classes: `now`, `soon` (15 minutes or less), `later`, `none`. Turn it off in Settings → Show in Omarchy bar (on Omarchy).

## Files

- Calendar data: `~/.local/share/calendar/calendar.db` (use another with `--db FILE`).
- Settings and keys live in the same file, so the app, the CLI and the reminder service agree.

## Build and test

```bash
cargo test                       # repeating events, time zones and DST, quick add, keys, contrast for every theme
XDG_DATA_HOME=/tmp/cal-demo cargo run --example demo   # sample events for trying the app
XDG_DATA_HOME=/tmp/cal-demo cargo run
```

## Project Posture

A personal hobby project, with no warranty and no support promise. Assurance category B (Steelbore Standard §19), with credential handling and program installation raised to A. No conformance claim yet: the records that these categories require are not written. See [NOTICE.md](NOTICE.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

## License

GPL-3.0-or-later for this edition ([LICENSE](LICENSE)). The code from upstream Calinator stays under the MIT license ([LICENSES/MIT.txt](LICENSES/MIT.txt)). See [CREDITS.md](CREDITS.md).

Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org> · [SpacecraftSoftware.org](https://SpacecraftSoftware.org/)
