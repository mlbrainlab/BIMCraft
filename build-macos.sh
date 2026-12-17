#!/bin/sh
# Builds BIMCraft on a Mac and wraps it as BIMCraft.app (double-click to start).
# Run from this folder:  sh build-macos.sh
# Needs Apple's command line tools (xcode-select --install) and Rust (https://rustup.rs).
set -e
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Install it from https://rustup.rs and run this again."
    exit 1
fi
if ! xcode-select -p >/dev/null 2>&1; then
    echo "Apple's command line tools are missing. Run: xcode-select --install   then run this again."
    exit 1
fi

if [ "$1" = "--universal" ]; then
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
# a signature without a name: Apple silicon does not start a program that has none at all
codesign --force --sign - "$APP"
echo "Done: $(pwd)/$APP"
