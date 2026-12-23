#!/usr/bin/env bash
# Prints the line count of every Blood source file and fails when one exceeds
# the 500-line hard cap. font_data.blood is generated font-atlas data and is
# exempt. Usage: tools/check_sizes.sh [src-dir]
set -u

here=$(cd "$(dirname "$0")" && pwd)
src=${1:-$(cd "$here/.." && pwd)}

status=0
while IFS= read -r file; do
    lines=$(wc -l < "$file")
    printf '%6d  %s\n' "$lines" "${file#"$src"/}"
    if [ "$lines" -gt 500 ] && [ "$(basename "$file")" != "font_data.blood" ]; then
        printf 'ERROR: %s has %d lines (hard cap 500)\n' "${file#"$src"/}" "$lines" >&2
        status=1
    fi
done < <(find "$src" -maxdepth 1 -type f -name '*.blood' | sort)

exit "$status"
