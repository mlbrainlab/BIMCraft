#!/bin/sh
# Builds Atrium on a Mac and wraps it as Atrium.app (double-click to start).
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

cargo build --release

APP="dist/Atrium.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/atrium "$APP/Contents/MacOS/atrium"
cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Atrium</string>
    <key>CFBundleDisplayName</key><string>Atrium</string>
    <key>CFBundleIdentifier</key><string>app.atrium.desktop</string>
    <key>CFBundleExecutable</key><string>atrium</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
echo "Done: $(pwd)/$APP"
