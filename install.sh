#!/bin/sh
# Installs Frammarly on a Mac with Apple silicon:
#
#   curl -fsSL https://raw.githubusercontent.com/heynedim/Frammarly/master/install.sh | sh
#   wget -qO- https://raw.githubusercontent.com/heynedim/Frammarly/master/install.sh | sh
#
# It downloads the latest release (or FRAMMARLY_VERSION, e.g. 0.1.3), checks
# it against the release's SHA256SUMS, and puts Frammarly.app in /Applications
# (or ~/Applications when /Applications is not writable; FRAMMARLY_DIR picks
# another folder). Running it again updates the app.
#
# Everything is inside main, so a download cut off halfway runs nothing.

set -eu

REPO="heynedim/Frammarly"
ASSET="Frammarly_darwin_aarch64.app.tar.gz"

say() { printf '%s\n' "$*"; }
fail() { printf 'frammarly: %s\n' "$*" >&2; exit 1; }

fetch() { # url, file
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    fail "needs curl or wget"
  fi
}

main() {
  [ "$(uname -s)" = "Darwin" ] || fail "only macOS is supported by this script. Windows installers are on https://github.com/$REPO/releases"

  # uname -m says x86_64 under Rosetta, so ask the hardware.
  if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" != "1" ]; then
    fail "needs a Mac with Apple silicon (M1 or later). Intel Macs are not supported."
  fi

  if [ -n "${FRAMMARLY_VERSION:-}" ]; then
    base="https://github.com/$REPO/releases/download/v${FRAMMARLY_VERSION#v}"
  else
    base="https://github.com/$REPO/releases/latest/download"
  fi

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT

  say "Downloading Frammarly..."
  fetch "$base/$ASSET" "$tmp/$ASSET" || fail "download failed: $base/$ASSET"

  if fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" 2>/dev/null; then
    expected=$(awk -v f="$ASSET" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS")
    [ -n "$expected" ] || fail "SHA256SUMS has no line for $ASSET"
    actual=$(shasum -a 256 "$tmp/$ASSET" | awk '{ print $1 }')
    [ "$expected" = "$actual" ] || fail "checksum mismatch for $ASSET (expected $expected, got $actual)"
    say "Checksum OK."
  else
    say "This release has no SHA256SUMS; skipping the checksum check."
  fi

  mkdir "$tmp/app"
  tar -xzf "$tmp/$ASSET" -C "$tmp/app"
  [ -d "$tmp/app/Frammarly.app" ] || fail "the download does not contain Frammarly.app"

  if [ -n "${FRAMMARLY_DIR:-}" ]; then
    dest="$FRAMMARLY_DIR"
    mkdir -p "$dest"
  elif [ -w /Applications ]; then
    dest=/Applications
  else
    dest="$HOME/Applications"
    mkdir -p "$dest"
  fi

  if pgrep -xq frammarly; then
    say "Quitting the running Frammarly..."
    osascript -e 'quit app id "com.nedim.frammarly"' >/dev/null 2>&1 || pkill -x frammarly || true
    i=0
    while pgrep -xq frammarly && [ $i -lt 20 ]; do sleep 0.25; i=$((i + 1)); done
  fi

  rm -rf "$dest/Frammarly.app"
  mv "$tmp/app/Frammarly.app" "$dest/Frammarly.app"
  # curl and wget do not set it, but a copy made some other way might have it.
  xattr -dr com.apple.quarantine "$dest/Frammarly.app" 2>/dev/null || true

  version=$(defaults read "$dest/Frammarly.app/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo "")
  say "Installed Frammarly ${version:+$version }in $dest."
  say "The first time you press the shortcut, macOS asks for the Accessibility permission. Allow it and press it again."

  [ -n "${FRAMMARLY_NO_OPEN:-}" ] || open "$dest/Frammarly.app"
}

main "$@"
