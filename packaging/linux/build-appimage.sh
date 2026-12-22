#!/bin/sh
# Builds TerraForge and its Linux AppImage on this computer.
#
# From the repository folder:
#
#   sh packaging/linux/build-appimage.sh
#
# Needs Rust (https://rustup.rs), curl, and the ALSA, udev and pkg-config
# development files (on Ubuntu or Debian: sudo apt install libasound2-dev
# libudev-dev pkg-config). The AppImage lands in
# target/appimage/TerraForge-<version>-linux-x64.AppImage.
# The release workflow runs this same script, on Ubuntu 22.04, so the
# AppImage runs on Linux with glibc 2.35 or newer.
set -eu
repo=$(cd "$(dirname "$0")/../.." && pwd)
cd "$repo"

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Install it from https://rustup.rs, open a new terminal and run this again." >&2
    exit 1
fi
if [ "$(uname -m)" != x86_64 ]; then
    echo "This makes the x64 AppImage, so it has to run on an x64 computer." >&2
    exit 1
fi

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "Could not read the version from Cargo.toml" >&2; exit 1; }

# appimagetool and the AppImage runtime, at fixed versions checked by their
# SHA-256, so a change upstream can't change what goes into the AppImage.
tool_url=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
tools=target/appimage-tools
mkdir -p "$tools"
fetch() {
    if ! echo "$3  $2" | sha256sum -c --status 2>/dev/null; then
        echo "Downloading $1 ..."
        curl -fsSL --retry 3 -o "$2" "$1"
        echo "$3  $2" | sha256sum -c --status || {
            echo "$2 does not match its expected SHA-256" >&2
            rm -f "$2"
            exit 1
        }
    fi
}
fetch "$tool_url" "$tools/appimagetool" "$tool_sha"
fetch "$runtime_url" "$tools/runtime" "$runtime_sha"
chmod +x "$tools/appimagetool"

echo "Building TerraForge $version (the first build takes a while)..."
cargo build --release --locked -p terraforge

appdir=target/appimage/TerraForge.AppDir
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin"
cp target/release/terraforge "$appdir/usr/bin/terraforge"
strip "$appdir/usr/bin/terraforge" 2>/dev/null || true
cp packaging/linux/AppRun "$appdir/AppRun"
chmod 755 "$appdir/AppRun"
cp packaging/linux/terraforge.desktop "$appdir/terraforge.desktop"
cp packaging/icons/terraforge.png "$appdir/terraforge.png"
ln -s terraforge.png "$appdir/.DirIcon"

out="target/appimage/TerraForge-$version-linux-x64.AppImage"
rm -f "$out"
# APPIMAGE_EXTRACT_AND_RUN lets appimagetool (itself an AppImage) run
# without FUSE, as on build machines.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$tools/appimagetool" \
    --no-appstream --runtime-file "$tools/runtime" "$appdir" "$out"
[ -f "$out" ] || { echo "The AppImage was not made at $out" >&2; exit 1; }
chmod 755 "$out"
echo
echo "Done: $repo/$out"
