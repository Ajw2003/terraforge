#!/bin/sh
# Builds TerraForge and its Mac disk image on this Mac (Apple silicon).
#
# From the repository folder, in Terminal:
#
#   sh packaging/macos/build-dmg.sh
#
# Needs Rust (https://rustup.rs) and Apple's command line tools
# (xcode-select --install). The disk image lands in
# target/dmg/TerraForge-<version>-macos-arm64.dmg.
# The release workflow runs this same script.
#
# Signing (optional): with SIGN_IDENTITY set to a "Developer ID
# Application: ..." certificate in your keychain, the app and disk image are
# signed with it. With NOTARY_KEY_PATH, NOTARY_KEY_ID and NOTARY_ISSUER also
# set (an App Store Connect API key), the disk image is notarised too, so it
# opens without the Open Anyway step. Without them the app is signed ad hoc,
# which macOS on Apple silicon needs to run it at all.
set -eu
repo=$(cd "$(dirname "$0")/../.." && pwd)
cd "$repo"

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Install it from https://rustup.rs, open a new Terminal window and run this again." >&2
    exit 1
fi
if [ "$(uname -m)" != arm64 ]; then
    echo "This makes the Apple silicon disk image, so it has to run on a Mac with Apple silicon." >&2
    exit 1
fi

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "Could not read the version from Cargo.toml" >&2; exit 1; }

echo "Building TerraForge $version (the first build takes a while)..."
MACOSX_DEPLOYMENT_TARGET=12.0 cargo build --release --locked -p terraforge

out_dir=target/dmg
app="$out_dir/TerraForge.app"
rm -rf "$out_dir"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/terraforge "$app/Contents/MacOS/terraforge"
sed "s/VERSION/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null

# The icon, made from the PNG at every size macOS asks for.
iconset="$out_dir/TerraForge.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    sips -z $size $size packaging/icons/terraforge.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    if [ $double -le 512 ]; then
        sips -z $double $double packaging/icons/terraforge.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    fi
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/TerraForge.icns"
rm -rf "$iconset"

if [ -n "${SIGN_IDENTITY:-}" ]; then
    echo "Signing with $SIGN_IDENTITY ..."
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app"
else
    codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"

# The disk image: the app and a shortcut to Applications to drag it onto.
stage="$out_dir/stage"
mkdir -p "$stage"
ditto "$app" "$stage/TerraForge.app"
ln -s /Applications "$stage/Applications"
dmg="$out_dir/TerraForge-$version-macos-arm64.dmg"
# hdiutil sometimes fails with "Resource busy" on build machines; try again.
tries=0
until hdiutil create -volname "TerraForge $version" -srcfolder "$stage" -ov -format UDZO -fs HFS+ "$dmg" >/dev/null; do
    tries=$((tries + 1))
    if [ $tries -ge 4 ]; then
        echo "hdiutil could not make the disk image" >&2
        exit 1
    fi
    sleep 5
done
rm -rf "$stage"

if [ -n "${SIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --sign "$SIGN_IDENTITY" "$dmg"
    if [ -n "${NOTARY_KEY_PATH:-}" ] && [ -n "${NOTARY_KEY_ID:-}" ] && [ -n "${NOTARY_ISSUER:-}" ]; then
        echo "Notarising (this can take a few minutes)..."
        xcrun notarytool submit "$dmg" --key "$NOTARY_KEY_PATH" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" --wait
        xcrun stapler staple "$dmg"
    fi
fi

echo
echo "Done: $repo/$dmg"
