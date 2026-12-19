#!/bin/sh
# Finishes a TerraForge update on a Mac. TerraForge downloads the new disk
# image, starts this script and closes.
#
#   apply-update.sh PID DMG APP
#
# PID is the TerraForge that is closing, DMG the downloaded disk image and
# APP the TerraForge.app to replace. The script waits for TerraForge to
# close, copies the new TerraForge.app out of the disk image beside the old
# one, swaps the two and opens the new one. If anything fails, the old app
# stays where it was and is opened again.
# TERRAFORGE_UPDATE_NO_OPEN=1 skips opening it (the release checks use it).
set -u
pid=$1 dmg=$2 app=$3

# Wait up to 2 minutes for TerraForge to close.
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 600 ]; do
    i=$((i + 1))
    sleep 0.2
done

fail() {
    echo "TerraForge update: $1" >&2
}

new="$app.new"
old="$app.old"
rm -rf "$new" "$old"

# Copy the new app out of the disk image, mounted read-only and hidden.
copied=0
mnt=$(mktemp -d "${TMPDIR:-/tmp}/terraforge-update.XXXXXX")
if [ -n "$mnt" ] && hdiutil attach -nobrowse -readonly -noautoopen -quiet -mountpoint "$mnt" "$dmg"; then
    if [ -x "$mnt/TerraForge.app/Contents/MacOS/terraforge" ] && ditto "$mnt/TerraForge.app" "$new"; then
        copied=1
    else
        fail "the disk image has no TerraForge.app"
    fi
    hdiutil detach -quiet "$mnt" || hdiutil detach -quiet -force "$mnt"
else
    fail "could not open $dmg"
fi
[ -n "$mnt" ] && rmdir "$mnt" 2>/dev/null

# Swap the two apps; put the old one back if the second step fails.
if [ "$copied" = 1 ]; then
    if mv "$app" "$old"; then
        if mv "$new" "$app"; then
            rm -rf "$old"
        else
            fail "could not move the new app into place"
            mv "$old" "$app"
        fi
    else
        fail "could not move $app aside"
    fi
fi
rm -rf "$new"
rm -f "$dmg"

[ "${TERRAFORGE_UPDATE_NO_OPEN:-}" = 1 ] && exit 0
open "$app"
