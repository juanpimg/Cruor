#!/usr/bin/env bash
# BLOOD_CC wrapper for Linux builds: pkg/ui needs GNU inline asm and links the
# vendored libwgpu_native. Set CRUOR_RPATH='$ORIGIN' for redistributable binaries.
set -eu
lib="$(cd -- "$(dirname -- "$0")/../../blood/third_party/ui/lib" && pwd)"
args=()
for arg in "$@"; do
    case $arg in
        -fno-gnu-inline-asm|-fno-asm-blocks) ;;
        *) args+=("$arg") ;;
    esac
done
exec "${CRUOR_CLANG:-clang-19}" -fgnu-inline-asm -L"$lib" \
    -Wl,-rpath,"${CRUOR_RPATH:-$lib}" "${args[@]}"
