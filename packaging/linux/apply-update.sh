#!/bin/sh
# Finishes a TerraForge update on Linux. TerraForge downloads the new
# AppImage next to the one it runs from, starts this script and closes.
#
#   apply-update.sh PID NEW_APPIMAGE APPIMAGE
#
# PID is the TerraForge that is closing, NEW_APPIMAGE the downloaded file
# (in the same folder as APPIMAGE) and APPIMAGE the file to replace. The
# script waits for TerraForge to close, puts the new file in place of the
# old one, keeping its name so shortcuts still work, and opens it. If the
# swap fails, the old file stays and is opened again.
# TERRAFORGE_UPDATE_NO_OPEN=1 skips opening it (the release checks use it).
set -u
pid=$1 new=$2 app=$3

# Wait up to 2 minutes for TerraForge to close.
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 600 ]; do
    i=$((i + 1))
    sleep 0.2
done

# Renaming over a running file is safe on Linux, and in the same folder
# it is all or nothing.
if ! { chmod 755 "$new" && mv -f "$new" "$app"; }; then
    echo "TerraForge update: could not replace $app" >&2
    rm -f "$new"
fi

[ "${TERRAFORGE_UPDATE_NO_OPEN:-}" = 1 ] && exit 0
exec "$app"
