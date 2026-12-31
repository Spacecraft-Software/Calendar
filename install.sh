#!/bin/sh
# SPDX-FileCopyrightText: 2026 Stepan Manookian
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later AND MIT
# Install Calendar for the current user (no sudo).
#
#   curl -fsSL https://raw.githubusercontent.com/Spacecraft-Software/Calendar/main/install.sh | sh
#
# Run from a source checkout to build and install that instead.
# INSTALL_DIR changes where the binary goes (default ~/.local/bin).
set -eu

REPO="Spacecraft-Software/Calendar"
ASSET="calendar-x86_64-linux.tar.gz"
BIN_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
SHARE="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$SHARE/applications"
ICON_DIR="$SHARE/icons/hicolor/scalable/apps"

say() { printf '%s\n' "$*"; }
fail() { say "calendar install: $*" >&2; exit 1; }

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Build from source only when run as a file from a checkout (./install.sh),
# not when piped into sh (then $0 is "sh" and the current folder is unrelated).
HERE=""
case "$0" in
  *install.sh) HERE=$(cd "$(dirname "$0")" 2>/dev/null && pwd) || HERE="" ;;
esac
if [ -n "$HERE" ] && [ -f "$HERE/Cargo.toml" ] && grep -q '^name = "calendar"' "$HERE/Cargo.toml"; then
  say "Building from source in $HERE"
  command -v cargo >/dev/null || fail "cargo is needed to build from source"
  (cd "$HERE" && cargo build --release --locked -p calendar)
  cp "$HERE/target/release/calendar" "$TMP/calendar"
  DESKTOP="$HERE/packaging/calendar.desktop"
  ICON="$HERE/docs/logo/calendar.svg"
else
  # Release builds: Linux x86_64 and macOS (one file for Apple silicon and Intel).
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) ;;
    Darwin-*) ASSET="calendar-universal-macos.tar.gz" ;;
    *) fail "release builds are Linux x86_64 and macOS only; build from a source checkout instead:
  git clone https://github.com/$REPO calendar && cd calendar && ./install.sh" ;;
  esac
  URL="https://github.com/$REPO/releases/latest/download/$ASSET"
  say "Downloading $URL"
  curl -fsSL "$URL" -o "$TMP/c.tar.gz" || fail "download failed: check that you are online"
  curl -fsSL "$URL.sha256" -o "$TMP/c.sha256" || fail "could not download the checksum"
  want=$(cut -d' ' -f1 "$TMP/c.sha256")
  if command -v sha256sum >/dev/null; then got=$(sha256sum "$TMP/c.tar.gz" | cut -d' ' -f1)
  else got=$(shasum -a 256 "$TMP/c.tar.gz" | cut -d' ' -f1); fi
  if [ -z "$want" ] || [ "$want" != "$got" ]; then fail "the download is damaged (checksum does not match); try again"; fi
  tar -xzf "$TMP/c.tar.gz" -C "$TMP"
  DESKTOP="$TMP/calendar.desktop"
  ICON="$TMP/calendar.svg"
fi

mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 755 "$TMP/calendar" "$BIN_DIR/calendar"
if [ -f "$ICON" ]; then mkdir -p "$ICON_DIR" && install -m 644 "$ICON" "$ICON_DIR/calendar.svg"; fi
if [ -f "$DESKTOP" ]; then
  # Point the launcher at this binary, so it works without ~/.local/bin in PATH.
  sed "s|^Exec=calendar|Exec=$BIN_DIR/calendar|" "$DESKTOP" > "$APP_DIR/calendar.desktop"
  # Open .ics files and webcal: links with Calendar.
  if command -v xdg-mime >/dev/null; then
    mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}"
    xdg-mime default calendar.desktop text/calendar x-scheme-handler/webcal x-scheme-handler/webcals || true
  fi
  if command -v update-desktop-database >/dev/null; then update-desktop-database "$APP_DIR" 2>/dev/null || true; fi
fi
# The reminder service runs the program too: start the new one.
if command -v systemctl >/dev/null; then systemctl --user try-restart calendar.service 2>/dev/null || true; fi

say "Installed $BIN_DIR/calendar"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say "Add $BIN_DIR to your PATH." ;;
esac
say "Run: calendar   (check your setup with: calendar doctor)"
say "Reminders with the app closed: calendar daemon --install"
say "Updates: press U in the app, or run: calendar update"
