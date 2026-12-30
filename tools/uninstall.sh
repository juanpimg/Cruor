#!/usr/bin/env bash
# Remove what tools/install.sh installed. Profiles and caches are kept.
set -euo pipefail

prefix="$HOME/.local"
case $# in
    0) ;;
    2) [ "$1" = --prefix ] || { echo "usage: uninstall.sh [--prefix DIR]" >&2; exit 2; }; prefix=$2 ;;
    *) echo "usage: uninstall.sh [--prefix DIR]" >&2; exit 2 ;;
esac
id=com.github.juanpimg.Cruor

if [ "$(readlink -- "$prefix/bin/cruor" || true)" = ../lib/cruor/cruor ]; then
    rm -f -- "$prefix/bin/cruor"
fi
if grep -qs "installed by tools/install.sh" "$prefix/bin/cruor-gui"; then
    rm -f -- "$prefix/bin/cruor-gui"
fi
rm -f -- "$prefix/lib/cruor/cruor" "$prefix/lib/cruor/libwgpu_native.so" \
    "$prefix/share/cruor/start.html" \
    "$prefix/share/applications/$id.desktop" \
    "$prefix/share/icons/hicolor/512x512/apps/$id.png" \
    "$prefix/share/metainfo/$id.metainfo.xml" \
    "$prefix/share/licenses/cruor/LICENSE-MIT" \
    "$prefix/share/licenses/cruor/LICENSE-APACHE" \
    "$prefix/share/licenses/cruor/THIRD-PARTY.md"
rmdir -- "$prefix/lib/cruor" "$prefix/share/cruor" "$prefix/share/licenses/cruor" 2>/dev/null || true
if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$prefix/share/applications" ]; then
    update-desktop-database "$prefix/share/applications" || true
fi
echo "Cruor removed from $prefix (~/.cruor-data kept)"
