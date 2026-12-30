#!/usr/bin/env bash
# Install a prebuilt Cruor binary (default: ~/.local, no sudo).
# Never touches profiles (~/.cruor-data) or the default browser.
set -euo pipefail

usage() {
    echo "usage: install.sh [--prefix DIR] [--destdir DIR] [--lib libwgpu_native.so] CRUOR_BINARY" >&2
    exit 2
}

prefix="$HOME/.local"
destdir=""
lib=""
binary=""
while [ $# -gt 0 ]; do
    case $1 in
        --prefix) [ $# -ge 2 ] || usage; prefix=$2; shift 2 ;;
        --destdir) [ $# -ge 2 ] || usage; destdir=$2; shift 2 ;;
        --lib) [ $# -ge 2 ] || usage; lib=$2; shift 2 ;;
        -*) usage ;;
        *) [ -z "$binary" ] || usage; binary=$1; shift ;;
    esac
done
[ -n "$binary" ] || usage
case $prefix in /*) ;; *) echo "install.sh: --prefix must be absolute" >&2; exit 2 ;; esac

root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
pkg="$root/packaging/linux"
id=com.github.juanpimg.Cruor
if [ -z "$lib" ]; then
    lib="$(dirname -- "$binary")/libwgpu_native.so"
    [ -f "$lib" ] || lib="$root/blood/third_party/ui/lib/libwgpu_native.so"
fi
[ -f "$binary" ] || { echo "install.sh: no such binary: $binary" >&2; exit 1; }
[ -f "$lib" ] || { echo "install.sh: libwgpu_native.so not found (use --lib)" >&2; exit 1; }

dest="$destdir$prefix"
libdir="$dest/lib/cruor"

# Refuse to overwrite commands that this script did not create.
cli="$dest/bin/cruor"
if [ -e "$cli" ] || [ -L "$cli" ]; then
    [ "$(readlink -- "$cli" || true)" = ../lib/cruor/cruor ] ||
        { echo "install.sh: $cli exists and is not ours" >&2; exit 1; }
fi
gui="$dest/bin/cruor-gui"
if [ -e "$gui" ] || [ -L "$gui" ]; then
    grep -q "installed by tools/install.sh" "$gui" ||
        { echo "install.sh: $gui exists and is not ours" >&2; exit 1; }
fi

install -Dm755 "$binary" "$libdir/cruor"
install -Dm755 "$lib" "$libdir/libwgpu_native.so"
install -Dm755 "$pkg/cruor-gui" "$gui"
ln -sfn ../lib/cruor/cruor "$cli"
install -Dm644 "$pkg/start.html" "$dest/share/cruor/start.html"
install -Dm644 "$root/docs/branding/logo/dragon-final-512.png" \
    "$dest/share/icons/hicolor/512x512/apps/$id.png"
install -Dm644 "$pkg/$id.metainfo.xml" "$dest/share/metainfo/$id.metainfo.xml"
for file in "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$pkg/THIRD-PARTY.md"; do
    install -Dm644 "$file" "$dest/share/licenses/cruor/${file##*/}"
done

# Absolute, quoted Exec: ~/.local/bin is not always in the desktop session PATH.
exec_line="Exec=\"$prefix/bin/cruor-gui\" %u"
mkdir -p "$dest/share/applications"
while IFS= read -r line; do
    case $line in Exec=*) line=$exec_line ;; esac
    printf '%s\n' "$line"
done < "$pkg/$id.desktop" > "$dest/share/applications/$id.desktop"

# The renderer child starts with an empty environment, so the library must be
# found without LD_LIBRARY_PATH (release binaries use RUNPATH=$ORIGIN).
if deps="$(env -i "$(command -v ldd)" "$libdir/cruor" 2>/dev/null)"; then
    if grep -q "not found" <<<"$deps"; then
        grep "not found" <<<"$deps" >&2
        echo "install.sh: missing libraries, Cruor will not start (see packaging/README.md)" >&2
        exit 1
    fi
    resolved="$(sed -n 's/^[[:space:]]*libwgpu_native\.so => \(.*\) (0x.*/\1/p' <<<"$deps")"
    if [ -n "$resolved" ] && [ "$(readlink -f -- "$resolved")" != "$(readlink -f -- "$libdir/libwgpu_native.so")" ]; then
        echo "install.sh: warning: this binary loads $resolved, not the installed copy" >&2
    fi
fi

if [ -z "$destdir" ] && command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$dest/share/applications" || true
fi
echo "Cruor installed in $dest"
