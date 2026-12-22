#!/bin/sh
# BIMCraft setup: installs BIMCraft from its newest release on GitHub, or updates it when a
# newer one is out. The same command does both. macOS and Linux (64-bit Intel and AMD).
#
# Straight from the terminal, nothing to download first:
#   curl -fsSL https://raw.githubusercontent.com/mlbrainlab/BIMCraft/main/setup.sh | sh
# with a choice after `sh -s --`, e.g.:
#   curl -fsSL https://raw.githubusercontent.com/mlbrainlab/BIMCraft/main/setup.sh | sh -s -- --check
# or from a copy of this file:  sh setup.sh [choice]
#
# The choices are listed in usage() below (or: sh setup.sh --help).
set -eu

REPO="mlbrainlab/BIMCraft"
API="https://api.github.com/repos/$REPO"

# Everything below is one block: the shell reads all of it before running any of it, so a
# download through `curl | sh` that stops part way runs nothing.
{
say() { printf '%s\n' "$*"; }
usage() {
    cat <<'EOF'
BIMCraft setup (macOS and Linux)

  (no choice)          install, or update to the newest release
  --version 0.10.0     install that release (also to go back to it)
  --from FILE          install from a release file already downloaded
                       (BIMCraft-<version>-macOS.dmg or BIMCraft-<version>-Linux-x86_64.tar.gz)
  --check              only say which version is installed and which is newest
  --uninstall          take BIMCraft away (projects you saved stay where they are)

Where it goes:
  macOS  /Applications/BIMCraft.app (or ~/Applications when /Applications cannot be written)
  Linux  ~/.local/share/bimcraft, started with `bimcraft` (~/.local/bin) or from the
         applications menu

No sign-in is needed. When the GitHub command line tool is signed in, or an access token is
given in GITHUB_TOKEN, the script uses it, which lets GitHub answer more often in an hour.
EOF
}
fail() { printf 'BIMCraft setup: %s\n' "$*" >&2; exit 1; }

WANT=""
FROM=""
ACTION="install"
while [ $# -gt 0 ]; do
    case "$1" in
        --version) [ $# -ge 2 ] || fail "--version needs a number, e.g. --version 0.9.0"; WANT="${2#v}"; shift 2 ;;
        --from) [ $# -ge 2 ] || fail "--from needs a file"; FROM="$2"; shift 2 ;;
        --check) ACTION="check"; shift ;;
        --uninstall) ACTION="uninstall"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) fail "unknown choice: $1 (--help lists them)" ;;
    esac
done

# ---------- this computer ----------
case "$(uname -s)" in
    Darwin) OS=mac ;;
    Linux) OS=linux ;;
    *) fail "this script is for macOS and Linux; on Windows unpack the zip from the release page" ;;
esac
if [ "$OS" = linux ] && [ "$(uname -m)" != x86_64 ]; then
    fail "BIMCraft is built for 64-bit Intel and AMD Linux only, not $(uname -m)"
fi

if [ "$OS" = mac ]; then
    APPS="${BIMCRAFT_APPS:-/Applications}"
    if [ -z "${BIMCRAFT_APPS:-}" ] && [ ! -w "$APPS" ]; then
        APPS="$HOME/Applications"
    fi
    APP="$APPS/BIMCraft.app"
else
    HOME_DIR="${BIMCRAFT_HOME:-$HOME/.local/share/bimcraft}"
    BIN_DIR="${BIMCRAFT_BIN:-$HOME/.local/bin}"
    MENU_DIR="${BIMCRAFT_MENU:-$HOME/.local/share/applications}"
fi

installed() {
    if [ "$OS" = mac ]; then
        [ -d "$APP" ] && /usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$APP/Contents/Info.plist" 2>/dev/null || true
    else
        [ -f "$HOME_DIR/VERSION" ] && cat "$HOME_DIR/VERSION" || true
    fi
}

running() {
    if [ "$OS" = mac ]; then
        pgrep -f "$APP/Contents/MacOS/" >/dev/null 2>&1
    else
        pgrep -f "$HOME_DIR/bimcraft" >/dev/null 2>&1
    fi
}

# ---------- uninstall ----------
if [ "$ACTION" = uninstall ]; then
    running && fail "BIMCraft is open: close it first, then run this again"
    if [ "$OS" = mac ]; then
        [ -d "$APP" ] || fail "BIMCraft is not installed in $APPS"
        rm -rf "$APP"
    else
        [ -d "$HOME_DIR" ] || fail "BIMCraft is not installed in $HOME_DIR"
        rm -rf "$HOME_DIR"
        rm -f "$BIN_DIR/bimcraft" "$MENU_DIR/bimcraft.desktop"
    fi
    say "BIMCraft is taken away. Projects you saved are where you saved them."
    exit 0
fi

# ---------- the release ----------
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT INT TERM

TOKEN="${GITHUB_TOKEN:-${GH_TOKEN:-}}"
if [ -z "$TOKEN" ] && command -v gh >/dev/null 2>&1; then
    TOKEN="$(gh auth token 2>/dev/null || true)"
fi

# a GitHub address, read with the sign-in when there is one
get() {
    if [ -n "$TOKEN" ]; then
        # the sign-in goes to curl through a pipe, so it does not show in the list of running programs
        printf 'Authorization: Bearer %s\n' "$TOKEN" | curl -fsSL -H @- -H "Accept: ${2:-application/vnd.github+json}" "$1"
    else
        curl -fsSL -H "Accept: ${2:-application/vnd.github+json}" "$1"
    fi
}

if [ "$OS" = mac ]; then ENDS="macOS.dmg"; else ENDS="Linux-x86_64.tar.gz"; fi

NEWEST=""
ASSET_URL=""
ASSET_NAME=""
if [ -z "$FROM" ]; then
    if [ -n "$WANT" ]; then where="$API/releases/tags/v$WANT"; else where="$API/releases/latest"; fi
    if [ -n "$WANT" ]; then which="release v$WANT"; else which="the newest release"; fi
    get "$where" > "$TMP/release.json" 2>/dev/null || {
        if [ -z "$TOKEN" ]; then
            fail "could not read $which on GitHub (is the number right, and is the computer online? GitHub also limits how often it answers without a sign-in: try again in a while, or sign in with 'gh auth login')"
        fi
        fail "could not read $which on GitHub (is the number right, and may this sign-in read $REPO?)"
    }
    # (plain text tools, so nothing has to be installed first)
    NEWEST="$(sed -n 's/^  "tag_name": "v\{0,1\}\([^"]*\)".*/\1/p' "$TMP/release.json" | head -1)"
    # each file of the release: its API address comes a few lines before its name
    ASSET_URL="$(tr -d '\r' < "$TMP/release.json" | awk -v ends="$ENDS" '
        /"url": "https:\/\/api.github.com\/repos\/.*\/releases\/assets\// { u = $0; sub(/.*"url": "/, "", u); sub(/".*/, "", u) }
        /"name": "/ { n = $0; sub(/.*"name": "/, "", n); sub(/".*/, "", n); if (u != "" && substr(n, length(n) - length(ends) + 1) == ends) { print u; exit } }')"
    ASSET_NAME="$(tr -d '\r' < "$TMP/release.json" | sed -n 's/.*"name": "\(BIMCraft[^"]*'"$ENDS"'\)".*/\1/p' | head -1)"
    [ -n "$NEWEST" ] || fail "the release on GitHub could not be read"
fi

HAVE="$(installed)"
if [ "$ACTION" = check ]; then
    say "Installed: ${HAVE:-none}"
    say "Newest on GitHub: ${NEWEST:-unknown}"
    exit 0
fi

if [ -z "$FROM" ]; then
    if [ -n "$HAVE" ] && [ "$HAVE" = "$NEWEST" ]; then
        say "BIMCraft $HAVE is installed and is the ${WANT:+chosen}${WANT:-newest} version: nothing to do."
        exit 0
    fi
    [ -n "$ASSET_URL" ] || fail "release v$NEWEST has no file ending in $ENDS"
fi

running && fail "BIMCraft is open: close it first, then run this again"

# ---------- the file ----------
if [ -n "$FROM" ]; then
    [ -f "$FROM" ] || fail "no file at $FROM"
    FILE="$FROM"
else
    FILE="$TMP/${ASSET_NAME:-BIMCraft-$ENDS}"
    say "Downloading BIMCraft $NEWEST..."
    get "$ASSET_URL" "application/octet-stream" > "$FILE" || fail "the download stopped; nothing was changed"
fi

# ---------- in place ----------
if [ "$OS" = mac ]; then
    MNT="$TMP/image"
    mkdir -p "$MNT"
    hdiutil attach "$FILE" -nobrowse -readonly -quiet -mountpoint "$MNT" || fail "the disk image could not be opened"
    if [ ! -d "$MNT/BIMCraft.app" ]; then
        hdiutil detach "$MNT" -quiet || true
        fail "the disk image holds no BIMCraft.app"
    fi
    mkdir -p "$APPS"
    # (copied beside it first, so a stopped copy leaves the old one as it was)
    rm -rf "$APPS/.BIMCraft-new.app"
    ditto "$MNT/BIMCraft.app" "$APPS/.BIMCraft-new.app"
    hdiutil detach "$MNT" -quiet || true
    rm -rf "$APP"
    mv "$APPS/.BIMCraft-new.app" "$APP"
    # the signature must still hold after the copy
    codesign --verify --deep --strict "$APP" 2>/dev/null || say "Note: macOS could not confirm BIMCraft's signature."
    NOW="$(installed)"
    say "BIMCraft ${NOW} is installed in $APPS."
    say "Start it from Applications or Launchpad (or: open \"$APP\")."
else
    mkdir -p "$TMP/unpacked"
    tar -xzf "$FILE" -C "$TMP/unpacked" || fail "the file could not be unpacked"
    [ -x "$TMP/unpacked/BIMCraft/bimcraft" ] || fail "the file holds no BIMCraft/bimcraft"
    # the release's number, or for a file given, the number in its name (the program itself
    # is not started: versions before 0.10.0 would open their window)
    NOW="${NEWEST:-$(basename "$FILE" | sed -n 's/^BIMCraft-\([0-9][0-9.]*[0-9]\)-.*/\1/p')}"
    [ -n "$NOW" ] || NOW="unknown"
    mkdir -p "$(dirname "$HOME_DIR")" "$BIN_DIR" "$MENU_DIR"
    rm -rf "$HOME_DIR.new"
    cp -R "$TMP/unpacked/BIMCraft" "$HOME_DIR.new"
    printf '%s\n' "$NOW" > "$HOME_DIR.new/VERSION"
    rm -rf "$HOME_DIR"
    mv "$HOME_DIR.new" "$HOME_DIR"
    ln -sf "$HOME_DIR/bimcraft" "$BIN_DIR/bimcraft"
    cat > "$MENU_DIR/bimcraft.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=BIMCraft
Comment=Building design: walls, doors, floors, plans, sections, sheets and 3D
Exec=$HOME_DIR/bimcraft
Icon=$HOME_DIR/bimcraft.png
Terminal=false
Categories=Graphics;Engineering;
StartupWMClass=bimcraft
EOF
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$MENU_DIR" >/dev/null 2>&1 || true
    say "BIMCraft $NOW is installed in $HOME_DIR."
    say "Start it from the applications menu, or type: bimcraft"
    case ":$PATH:" in
        *":$BIN_DIR:"*) ;;
        *) say "(To start it by typing bimcraft, add $BIN_DIR to your PATH.)" ;;
    esac
fi
if [ -n "$HAVE" ] && [ "$HAVE" != "$NOW" ]; then
    say "(Before, $HAVE was installed.)"
fi
}
