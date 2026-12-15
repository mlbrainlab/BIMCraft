#!/bin/sh
# Builds BIMCraft on Ubuntu (or another Debian-based Linux).
# Run from this folder:  sh build-ubuntu.sh
# Needs Rust (https://rustup.rs). Asks for your password once to install the system packages.
set -e
cd "$(dirname "$0")"

# compiler and linker, plus the window, keyboard and graphics libraries the program loads
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libgl1-mesa-dev libx11-6 libxcursor1 libxi6 libxrandr2

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Install it from https://rustup.rs and run this again."
    exit 1
fi

cargo build --release

mkdir -p dist
cp target/release/bimcraft dist/bimcraft
echo "Done: $(pwd)/dist/bimcraft   (start it with ./dist/bimcraft)"
