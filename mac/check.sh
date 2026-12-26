#!/bin/bash
# Check the built macOS screensaver, on a Mac:
#
#     bash mac/build.sh && bash mac/check.sh
#
# Loads the bundle the way the system does and watches what it draws. It
# keeps its settings in a file of its own and leaves yours alone. A window
# may show for a few seconds.
set -euo pipefail

mac=$(cd "$(dirname "$0")" && pwd)
saver="$mac/build/Johnny Castaway.saver"
[ -d "$saver" ] || { echo "check.sh: run mac/build.sh first" >&2; exit 1; }

codesign --verify --strict "$saver"
arch=$(lipo -archs "$saver/Contents/MacOS/Johnny Castaway")
# shellcheck disable=SC2086  # CFLAGS is a list
xcrun clang -arch "$arch" -fobjc-arc -O2 -Wall -Wextra ${CFLAGS:-} \
    -mmacosx-version-min=11.0 \
    -framework Cocoa -framework IOSurface -framework QuartzCore -framework ScreenSaver \
    -o "$mac/build/check" "$mac/check.m" "$mac/target/release/libjohnny_saver.a"

config=$(mktemp -d)
trap 'rm -rf "$config"' EXIT
JC_CONFIG="$config/johnny.ini" "$mac/build/check" "$saver"
