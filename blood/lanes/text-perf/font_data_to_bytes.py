#!/usr/bin/env python3
"""Convert font_data.blood's hex atlas functions into raw byte constants.

The atlas streams are static data: storing them as `[u8; N] = b"..."` lets the
runtime use them as a slice with no per-draw-call hex decode and no allocation.

gen_font.py in this lane already emits that format directly; this script is the
one-shot conversion for an old hex-format font_data.blood (it verifies the
byte-for-byte round trip before writing).

Usage: python3 font_data_to_bytes.py [in.blood] [out.blood]
"""

import re
import sys

# Atlas function name -> byte constant name.
ATLASES = {
    "atlas_parts": "ATLAS_SANS",
    "bold_atlas_parts": "ATLAS_SANS_BOLD",
    "serif_atlas_parts": "ATLAS_SERIF",
    "serif_bold_atlas_parts": "ATLAS_SERIF_BOLD",
    "mono_atlas_parts": "ATLAS_MONO",
    "mono_bold_atlas_parts": "ATLAS_MONO_BOLD",
}


def escape(data):
    out = []
    for b in data:
        if b == 9:
            out.append("\\t")
        elif b == 10:
            out.append("\\n")
        elif b == 13:
            out.append("\\r")
        elif b == 34:
            out.append('\\"')
        elif b == 92:
            out.append("\\\\")
        elif 32 <= b <= 126:
            out.append(chr(b))
        else:
            out.append("\\x%02x" % b)
    return "".join(out)


def main():
    in_path = sys.argv[1] if len(sys.argv) > 1 else "font_data.blood"
    out_path = sys.argv[2] if len(sys.argv) > 2 else in_path
    src = open(in_path, encoding="utf-8").read()
    original = {}
    for fn, const in ATLASES.items():
        pat = re.compile(
            r"//[^\n]*\npub fn " + fn + r"\(\) -> Vec<str> \{\n(.*?)\n\}\n", re.S
        )
        m = pat.search(src)
        if m is None:
            raise SystemExit("atlas function not found: " + fn)
        hexs = "".join(re.findall(r'"([0-9a-f]*)"', m.group(1)))
        data = bytes.fromhex(hexs)
        original[const] = data
        literal = escape(data)
        replacement = (
            "// Raw atlas bytes, same glyph order as glyph_index(). Static data:\n"
            "// the runtime borrows it as a slice, so a draw call decodes nothing.\n"
            "pub const %s: [u8; %d] = b\"%s\"\n" % (const, len(data), literal)
        )
        src = src[: m.start()] + replacement + src[m.end():]

    # Verify every literal decodes back to the exact original bytes.
    for const, data in original.items():
        m = re.search(
            r'pub const ' + const + r': \[u8; (\d+)\] = b"([^\n]*)"\n', src
        )
        if m is None:
            raise SystemExit("generated literal not found: " + const)
        if int(m.group(1)) != len(data):
            raise SystemExit("length mismatch for " + const)
        decoded = bytes(unescape(m.group(2)))
        if decoded != data:
            raise SystemExit("round-trip mismatch for " + const)

    open(out_path, "w", encoding="utf-8").write(src)
    total = sum(len(d) for d in original.values())
    print("wrote %s: %d atlases, %d raw bytes" % (out_path, len(original), total))


def unescape(text):
    out = bytearray()
    i = 0
    while i < len(text):
        ch = text[i]
        if ch != "\\":
            out.extend(ch.encode("utf-8"))
            i += 1
            continue
        nxt = text[i + 1]
        if nxt == "x":
            out.append(int(text[i + 2:i + 4], 16))
            i += 4
        elif nxt == "t":
            out.append(9)
            i += 2
        elif nxt == "n":
            out.append(10)
            i += 2
        elif nxt == "r":
            out.append(13)
            i += 2
        elif nxt == '"':
            out.append(34)
            i += 2
        elif nxt == "\\":
            out.append(92)
            i += 2
        else:
            raise SystemExit("unknown escape: \\" + nxt)
    return out


if __name__ == "__main__":
    main()
