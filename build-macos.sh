#!/bin/sh
# Builds BIMCraft on a Mac and wraps it as BIMCraft.app (double-click to start).
# Run from this folder:  sh build-macos.sh
#   --universal   one program for both kinds of Mac (Apple silicon and Intel)
#   --dmg         also a disk image, dist/BIMCraft-<version>-macOS.dmg: open it, drag BIMCraft onto
#                 Applications
# To sign it as a registered developer, set SIGN_IDENTITY to the certificate's name
# ("Developer ID Application: ..."); with --dmg, also let Apple check it (notarize it): either
# set NOTARY_PROFILE to the name of a login saved on this Mac with
#   xcrun notarytool store-credentials <name> --apple-id <Apple ID> --team-id <team>
# or set NOTARY_APPLE_ID, NOTARY_TEAM_ID and NOTARY_PASSWORD (an app-specific password).
# Without them it is signed without a name, and macOS warns the first time it is opened.
# Needs Apple's command line tools (xcode-select --install) and Rust (https://rustup.rs).
set -e
cd "$(dirname "$0")"

UNIVERSAL=no
DMG=no
for option in "$@"; do
    case "$option" in
        --universal) UNIVERSAL=yes ;;
        --dmg) DMG=yes ;;
        *) echo "Unknown option: $option (there are --universal and --dmg)"; exit 1 ;;
    esac
done

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Install it from https://rustup.rs and run this again."
    exit 1
fi
if ! xcode-select -p >/dev/null 2>&1; then
    echo "Apple's command line tools are missing. Run: xcode-select --install   then run this again."
    exit 1
fi

# the program keeps the folders it was built from for its error messages: show the home
# folder (and so the account's name) as ~ there
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"

if [ "$UNIVERSAL" = yes ]; then
    # one program for both kinds of Mac (Apple silicon and Intel)
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    cargo build --release --locked --target aarch64-apple-darwin
    cargo build --release --locked --target x86_64-apple-darwin
    mkdir -p target/universal
    lipo -create -output target/universal/bimcraft target/aarch64-apple-darwin/release/bimcraft target/x86_64-apple-darwin/release/bimcraft
    PROGRAM="target/universal/bimcraft"
else
    cargo build --release --locked
    PROGRAM="target/release/bimcraft"
fi

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="dist/BIMCraft.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$PROGRAM" "$APP/Contents/MacOS/bimcraft"
mkdir -p "$APP/Contents/Resources"
cp assets/bimcraft.icns "$APP/Contents/Resources/bimcraft.icns"
# the license BIMCraft is shared under
cp LICENSE-MIT "$APP/Contents/Resources/LICENSE-MIT.txt"
cp LICENSE-APACHE "$APP/Contents/Resources/LICENSE-APACHE.txt"
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>BIMCraft</string>
    <key>CFBundleDisplayName</key><string>BIMCraft</string>
    <key>CFBundleIdentifier</key><string>app.bimcraft.desktop</string>
    <key>CFBundleExecutable</key><string>bimcraft</string>
    <key>CFBundleIconFile</key><string>bimcraft</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
if [ -n "$SIGN_IDENTITY" ]; then
    # signed with a registered developer's certificate ("Developer ID Application: ..."),
    # with the stricter rules Apple asks for before it checks a program
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$APP"
else
    # a signature without a name: Apple silicon does not start a program that has none at all
    codesign --force --sign - "$APP"
fi
echo "Done: $(pwd)/$APP"

if [ "$DMG" = yes ]; then
    # A disk image with the app and a way to the Applications folder beside it.
    IMAGE="dist/BIMCraft-$VERSION-macOS.dmg"
    STAGE="dist/dmg"
    rm -rf "$STAGE" dist/BIMCraft-*macOS.dmg
    mkdir -p "$STAGE"
    # (ditto keeps the app's signature and permissions)
    ditto "$APP" "$STAGE/BIMCraft.app"
    ln -s /Applications "$STAGE/Applications"
    cp LICENSE-MIT "$STAGE/License-MIT.txt"
    cp LICENSE-APACHE "$STAGE/License-Apache.txt"
    # the system's disk tool sometimes answers "resource busy" at first
    tries=0
    until hdiutil create -volname "BIMCraft" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$IMAGE"; do
        tries=$((tries + 1))
        if [ "$tries" -ge 5 ]; then
            echo "The disk image could not be made."
            exit 1
        fi
        sleep 5
    done
    rm -rf "$STAGE"
    if [ -n "$SIGN_IDENTITY" ]; then
        codesign --force --timestamp --sign "$SIGN_IDENTITY" "$IMAGE"
    fi
    # Apple checks the disk image and the app in it, then its answer is attached to the image,
    # so Macs open it without the "could not verify" warning
    if [ -n "$SIGN_IDENTITY" ] && [ -n "${NOTARY_PROFILE:-}" ]; then
        xcrun notarytool submit "$IMAGE" --wait --keychain-profile "$NOTARY_PROFILE"
        xcrun stapler staple "$IMAGE"
    elif [ -n "$SIGN_IDENTITY" ] && [ -n "${NOTARY_APPLE_ID:-}" ]; then
        xcrun notarytool submit "$IMAGE" --wait \
            --apple-id "$NOTARY_APPLE_ID" --team-id "$NOTARY_TEAM_ID" --password "$NOTARY_PASSWORD"
        xcrun stapler staple "$IMAGE"
    fi
    echo "Done: $(pwd)/$IMAGE"
fi
