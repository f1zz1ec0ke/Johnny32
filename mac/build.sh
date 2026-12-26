#!/bin/bash
# Build the macOS screensaver, on a Mac:
#
#     bash mac/build.sh             -> mac/build/Johnny Castaway.saver
#     bash mac/build.sh --install   and put it in ~/Library/Screen Savers
#
# Needs a Rust toolchain, Apple's command line tools (`xcode-select
# --install`) and the original data: `original/` as tools/extract_original.py
# leaves it, or the folder `JC_DATA` names. The data goes inside the bundle,
# because a screensaver is sandboxed and can count on reading nothing else --
# so what this builds is for your own Macs and not for passing on.
set -euo pipefail

fail() { echo "build.sh: $1" >&2; exit 1; }

[ "$(uname)" = Darwin ] || fail "this needs a Mac"
command -v cargo >/dev/null || fail "no cargo on PATH; see https://rustup.rs"
xcrun --find clang >/dev/null 2>&1 || fail "no clang; run: xcode-select --install"
install=
case "${1:-}" in
    '') ;;
    --install) install=1 ;;
    *) fail "unknown argument $1" ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
mac=$root/mac
data=$(cd "${JC_DATA:-$root/original}" 2>/dev/null && pwd) ||
    fail "no ${JC_DATA:-original/}; run: python3 tools/extract_original.py"
[ -f "$data/RESOURCE.001" ] || fail "no RESOURCE.001 in $data"

export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --manifest-path "$mac/Cargo.toml" --target-dir "$mac/target"

saver="$mac/build/Johnny Castaway.saver"
rm -rf "$saver"
mkdir -p "$saver/Contents/MacOS" "$saver/Contents/Resources"
cp "$mac/Info.plist" "$saver/Contents/"

# Whichever the Rust toolchain builds for, so that the two halves agree.
case "$(rustc -vV | sed -n 's/^host: //p')" in
    aarch64-*) arch=arm64 ;;
    *) arch=x86_64 ;;
esac
# shellcheck disable=SC2086  # CFLAGS is a list
xcrun clang -arch "$arch" -bundle -fobjc-arc -O2 -Wall -Wextra ${CFLAGS:-} \
    -framework Cocoa -framework IOSurface -framework QuartzCore -framework ScreenSaver -Wl,-dead_strip \
    -o "$saver/Contents/MacOS/Johnny Castaway" \
    "$mac/JohnnyCastawayView.m" "$mac/target/release/libjohnny_saver.a"

resources=$saver/Contents/Resources
cp "$data/RESOURCE.001" "$resources/"
[ ! -f "$data/RESOURCE.MAP" ] || cp "$data/RESOURCE.MAP" "$resources/"
[ ! -d "$data/art" ] || cp -R "$data/art" "$resources/"
for exe in SCRANTIC.EXE scrantic.exe SCRANTIC.SCR scrantic.scr; do
    if [ -f "$data/$exe" ]; then
        cp "$data/$exe" "$resources/SCRANTIC.EXE"
        break
    fi
done
[ -f "$resources/SCRANTIC.EXE" ] || echo "no SCRANTIC.EXE in $data: the island will be silent"

# The picture System Settings lists it by, 90 by 58 points.
shot=$root/docs/screens/day.png
sips --resampleWidth 180 "$shot" --out "$resources/thumbnail@2x.png" >/dev/null
sips --cropToHeightWidth 116 180 "$resources/thumbnail@2x.png" >/dev/null
sips --resampleWidth 90 "$resources/thumbnail@2x.png" --out "$resources/thumbnail.png" >/dev/null

# Signed by nobody in particular, which is enough on the Mac that built it.
codesign --force --sign - "$saver"
echo "built $saver"

[ -n "$install" ] || exit 0
id() { /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist"; }
folder="$HOME/Library/Screen Savers"
installed="$folder/Johnny Castaway.saver"
if [ -e "$installed" ]; then
    [ "$(id "$installed" 2>/dev/null)" = "$(id "$saver")" ] ||
        fail "$installed is some other screensaver; move it away first"
    rm -rf "$installed"
fi
mkdir -p "$folder"
cp -R "$saver" "$folder/"
# The system keeps the last one loaded in a process that outlives it.
killall legacyScreenSaver 2>/dev/null || true
echo "installed $installed"
echo "Now pick Johnny Castaway under Screen Saver in System Settings."
