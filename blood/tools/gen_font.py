#!/usr/bin/env python3
"""Generate font_data.blood: 16 px antialiased bitmap atlases for ASCII,
Latin-1 and a set of common punctuation/symbol glyphs.

Six atlases are emitted, two per face, from the faces Chrome resolves for
the fixture families (measured with canvas measureText in headless Chrome):

    face    regular                      bold
    sans    LiberationSans-Regular.ttf    LiberationSans-Bold.ttf   (Arial)
    serif   LiberationSerif-Regular.ttf   LiberationSerif-Bold.ttf  (Georgia/serif)
    mono    NotoSansMono-Regular.ttf      NotoSansMono-Bold.ttf     (monospace)

plus one regular-weight italic atlas per face (Liberation Sans/Serif/Mono
Italic; Noto Sans Mono has no italic). Bold italic stays synthetic.

Chrome maps both `Georgia` and the generic `serif` to Liberation Serif
(Times New Roman metrics), not to fontconfig's `fc-match serif` (Noto Serif):
using Noto Serif made every serif run ~19 % wider than Chrome.

The sans pair uses Liberation Sans for both weights: bold text must keep the
same family as the regular text or a bold run is painted with another face's
advances. Liberation Sans Bold keeps Arial Bold's advances, so bold "M"/"W"
are no wider than regular; tests that need a strictly wider bold run use a
string where the bold face really is wider ("Hello").

The per-face normal line height is emitted from the fonts' own hhea metrics
(ascent - descent + lineGap over unitsPerEm), the same sum Chrome rounds to
an integer line box: 18 px for sans/serif at 16 px, 22 px for Noto Sans
Mono. Storing it in 1/64 px keeps the rounding exact at every font size
(Chrome gives 21 px for 18 px Times, 17 px for 15 px Times).

Codepoints a face does not cover fall back to the DejaVu face of the same
weight (DejaVu has the widest coverage of the installed families), so the
nested-list marker and the arrows keep real ink instead of .notdef boxes.

The sans pair is the historical default and keeps its names
(ADVANCES_HEX/BOLD_ADVANCES_HEX, ATLAS_SANS/ATLAS_SANS_BOLD). The other
faces use the face name as prefix (SERIF_ADVANCES_HEX, ATLAS_SERIF, ...).

All atlases share the same codepoint order and glyph_index(), so only the
per-face advances and glyph streams are stored: the metadata is not repeated.
Italic has its own atlas and advance table per face.

Each atlas is a single byte stream emitted as a static `[u8; N] = b"..."`
constant (printable ASCII verbatim, everything else escaped). Per glyph, in
codepoint order (32..126, 160..255, then EXTRA_CODEPOINTS):

    advance, left + LEFT_BIAS, top, width, height   (one byte each)
    width * height alpha bytes         (row-major, 0 = transparent)

`advance` in the atlas stream is the integer pixel advance used for the ink
box. The `*_ADVANCES_HEX` strings are the source of truth for text width and
pen positions: two bytes per glyph, big-endian, in 1/ADV_UNITS px
(FONT_ADV_UNITS in font_data.blood). At 16 px one byte was too coarse: Noto
Sans Mono's 9.6 px advance rounded to 10 (+4 % per glyph), so long runs drifted
far from Chrome. Fractional advances are summed first and rounded once per
run.

`left`/`top` place the glyph bitmap relative to the line's top-left corner
(top already includes the ascent from the baseline). The runtime borrows the
constant as a slice and walks it once per draw call to build a glyph table.

Usage: python3 gen_font.py [out.blood]
"""

import struct
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

PX = 16
# Advances are stored in 1/ADV_UNITS px (two bytes per glyph, big-endian).
# 1/64 keeps every face exact enough that rounding once per run matches
# Chrome's fractional layout to well under a pixel.
ADV_UNITS = 64
# `left` can be slightly negative (e.g. -1 for "j"); store it biased.
LEFT_BIAS = 8
DEFAULT_OUT = "font_data.blood"

# Last-resort glyph source for codepoints the selected face does not cover.
FALLBACK_REGULAR = "/usr/share/fonts/TTF/DejaVuSans.ttf"
FALLBACK_BOLD = "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"
FALLBACK_ITALIC = "/usr/share/fonts/TTF/DejaVuSans-Oblique.ttf"

# Face whose hhea metrics define the normal line height. The mono atlas is
# Noto Sans Mono, but the pages (and Chrome's code/pre) ask for "Courier New",
# which Chrome lays out with Liberation Mono; taking Noto's 22 px line box made
# `pre` 12 px taller than Chrome's. The atlas keeps its own face for ink and
# advances, only the line box follows the family Chrome actually uses.
LINE_HEIGHT_FONT = {
    "MONO_": "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
}

# name, regular font, bold font, italic font, advances const, bold advances
# const, italic advances const, atlas const, bold atlas const, italic atlas
# const. The empty name is the historical sans default.
FACES = [
    (
        "",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Italic.ttf",
        "ADVANCES_HEX",
        "BOLD_ADVANCES_HEX",
        "ITALIC_ADVANCES_HEX",
        "ATLAS_SANS",
        "ATLAS_SANS_BOLD",
        "ATLAS_SANS_ITALIC",
    ),
    (
        "SERIF_",
        "/usr/share/fonts/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSerif-Bold.ttf",
        "/usr/share/fonts/liberation/LiberationSerif-Italic.ttf",
        "SERIF_ADVANCES_HEX",
        "BOLD_SERIF_ADVANCES_HEX",
        "SERIF_ITALIC_ADVANCES_HEX",
        "ATLAS_SERIF",
        "ATLAS_SERIF_BOLD",
        "ATLAS_SERIF_ITALIC",
    ),
    (
        "MONO_",
        "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansMono-Bold.ttf",
        # Noto Sans Mono has no italic; Liberation Mono is Chrome's monospace.
        "/usr/share/fonts/liberation/LiberationMono-Italic.ttf",
        "MONO_ADVANCES_HEX",
        "BOLD_MONO_ADVANCES_HEX",
        "MONO_ITALIC_ADVANCES_HEX",
        "ATLAS_MONO",
        "ATLAS_MONO_BOLD",
        "ATLAS_MONO_ITALIC",
    ),
]

CODEPOINTS = list(range(32, 127)) + list(range(160, 256))

# Extra glyphs appended after ASCII + Latin-1, in this order. Kept sorted.
# U+0152/0153 OE ligatures, U+2013/2014 dashes, U+2018/2019 single quotes,
# U+201C/201D double quotes, U+2020 dagger, U+2022 bullet, U+2026 ellipsis,
# U+20AC euro, U+2122 trademark, U+2190..2193 arrows, U+25AA black small
# square, U+25E6 white bullet (nested list markers), U+2713 check mark.
EXTRA_CODEPOINTS = [
    0x0152, 0x0153,
    0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D,
    0x2020, 0x2022, 0x2026, 0x20AC, 0x2122,
    0x2190, 0x2191, 0x2192, 0x2193, 0x25AA, 0x25E6, 0x2713,
]

ALL_CODEPOINTS = CODEPOINTS + EXTRA_CODEPOINTS
EXTRA_BASE = len(CODEPOINTS)

_COVERAGE_CACHE: dict = {}
_METRICS_CACHE: dict = {}


def font_metrics(path):
    """(unitsPerEm, ascent - descent + lineGap) from head/hhea.

    Chrome's `normal` line height is this sum scaled to the font size and
    rounded once; PIL's getmetrics() rounds ascent and descent separately and
    loses up to a pixel.
    """
    if path not in _METRICS_CACHE:
        with open(path, "rb") as f:
            data = f.read()
        num = struct.unpack(">H", data[4:6])[0]
        tables = {}
        for i in range(num):
            off = 12 + i * 16
            tag = data[off:off + 4].decode("latin1")
            toff, tlen = struct.unpack(">II", data[off + 8:off + 16])
            tables[tag] = (toff, tlen)
        upm = struct.unpack(">H", data[tables["head"][0] + 18:tables["head"][0] + 20])[0]
        hhea = tables["hhea"][0]
        ascent, descent, gap = struct.unpack(">hhh", data[hhea + 4:hhea + 10])
        _METRICS_CACHE[path] = (upm, ascent - descent + gap)
    return _METRICS_CACHE[path]


def coverage(path):
    """Set of codepoints a font file covers, per fontconfig's charset."""
    if path not in _COVERAGE_CACHE:
        charset = subprocess.run(
            ["fc-query", "-f", "%{charset}", path],
            capture_output=True, text=True, check=True,
        ).stdout
        covered = set()
        for token in charset.split():
            if "-" in token:
                first, last = token.split("-")
                covered.update(range(int(first, 16), int(last, 16) + 1))
            else:
                covered.add(int(token, 16))
        _COVERAGE_CACHE[path] = covered
    return _COVERAGE_CACHE[path]


def render_glyph(font, ascent, ch):
    # Draw on a roomy canvas with the origin at the baseline, then crop to ink.
    size = 4 * PX
    img = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(img)
    # "ls" = left-baseline anchor, so y coordinates come out line-relative.
    draw.text((PX, ascent), ch, fill=255, font=font, anchor="ls")
    bbox = img.getbbox()
    length = font.getlength(ch)
    advance = int(round(length))
    advance_fp = int(round(length * ADV_UNITS))
    if bbox is None:  # blank glyph (space)
        return advance, advance_fp, 0, 0, 0, 0, b""
    left, top, right, bottom = bbox
    alpha = img.crop(bbox).tobytes()
    # The glyph was drawn with its origin at (PX, ascent): undo the x shift so
    # `left` is relative to the pen position; `top` is already line-relative.
    return advance, advance_fp, left - PX, top, right - left, bottom - top, alpha


def build_atlas(font, ascent, fallback, covered):
    """Per-glyph metadata + ink for every codepoint, in codepoint order.

    A codepoint the primary face does not cover (`covered`) is drawn with
    `fallback` (same weight, wider coverage) instead of its .notdef box.
    """
    data = bytearray()
    advances = bytearray()
    for cp in ALL_CODEPOINTS:
        source = font if cp in covered else fallback
        advance, advance_fp, left, top, w, h, alpha = render_glyph(source, ascent, chr(cp))
        for v in (advance, left + LEFT_BIAS, top, w, h):
            if v > 255:
                raise SystemExit(f"glyph U+{cp:04X}: value {v} does not fit a byte")
            data.append(v)
        advances.append((advance_fp >> 8) & 0xFF)
        advances.append(advance_fp & 0xFF)
        data.extend(alpha)
    return data, advances


def escape_bytes(data):
    """Blood byte-string literal body: printable ASCII verbatim, rest escaped."""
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


def emit_atlas(lines, const_name, data):
    lines.append("// Raw atlas bytes, same glyph order as glyph_index(). Static data:")
    lines.append("// the runtime borrows it as a slice, so a draw call decodes nothing.")
    lines.append(f'pub const {const_name}: [u8; {len(data)}] = b"{escape_bytes(data)}"')
    lines.append("")


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_OUT
    built = []
    ascent = descent = 0
    line_heights = []
    ascents = []
    for name, regular_path, bold_path, italic_path, adv_name, bold_adv_name, italic_adv_name, atlas_fn, bold_atlas_fn, italic_atlas_fn in FACES:
        regular = ImageFont.truetype(regular_path, PX)
        # The bold face is rendered on the regular baseline so both atlases of
        # a family share the same line box even if the faces report different
        # metrics.
        face_ascent, face_descent = regular.getmetrics()
        bold = ImageFont.truetype(bold_path, PX)
        italic = ImageFont.truetype(italic_path, PX)
        fallback = ImageFont.truetype(FALLBACK_REGULAR, PX)
        fallback_bold = ImageFont.truetype(FALLBACK_BOLD, PX)
        fallback_italic = ImageFont.truetype(FALLBACK_ITALIC, PX)
        reg_data, reg_adv = build_atlas(regular, face_ascent, fallback, coverage(regular_path))
        bold_data, bold_adv = build_atlas(bold, face_ascent, fallback_bold, coverage(bold_path))
        it_data, it_adv = build_atlas(italic, face_ascent, fallback_italic, coverage(italic_path))
        if not built:
            # The legacy integer aliases describe the default (sans) face.
            ascent, descent = face_ascent, face_descent
        upm, lh_units = font_metrics(LINE_HEIGHT_FONT.get(name, regular_path))
        line_heights.append((lh_units * PX * ADV_UNITS + upm // 2) // upm)
        ascents.append(face_ascent)
        built.append((name, reg_data, reg_adv, bold_data, bold_adv, it_data, it_adv,
                      adv_name, bold_adv_name, italic_adv_name,
                      atlas_fn, bold_atlas_fn, italic_atlas_fn))

    lines = []
    lines.append("namespace cruor")
    lines.append("")
    lines.append("// Generated by gen_font.py at 16 px: sans Liberation Sans")
    lines.append("// (bold: Liberation Sans Bold), serif Liberation Serif, mono Noto")
    lines.append("// Sans Mono, regular and bold, plus a regular italic atlas per face;")
    lines.append("// uncovered glyphs come from DejaVu. Do not edit by hand: rerun the")
    lines.append("// script instead.")
    lines.append(f"pub const FONT_PX: u64 = {PX}")
    lines.append(f"pub const FONT_ADV_UNITS: u64 = {ADV_UNITS}")
    lines.append(f"pub const FONT_ASCENT: u64 = {ascent}")
    lines.append(f"pub const FONT_LINE_HEIGHT: u64 = {(line_heights[0] + ADV_UNITS // 2) // ADV_UNITS}")
    lines.append(f"pub const LINE_HEIGHTS_FP: [u64; {len(line_heights)}] = {line_heights}")
    lines.append(f"pub const FACE_ASCENTS: [u64; {len(ascents)}] = {ascents}")
    lines.append(f"pub const GLYPH_COUNT: u64 = {len(ALL_CODEPOINTS)}")
    lines.append("pub const FIRST_ASCII: u64 = 32")
    lines.append("pub const LAST_ASCII: u64 = 126")
    lines.append("pub const FIRST_LATIN1: u64 = 160")
    lines.append("pub const LAST_LATIN1: u64 = 255")
    lines.append("pub const ASCII_COUNT: u64 = 95")
    lines.append(f"pub const EXTRA_BASE: u64 = {EXTRA_BASE}")
    lines.append(f"pub const EXTRA_COUNT: u64 = {len(EXTRA_CODEPOINTS)}")
    lines.append("")
    lines.append("pub fn glyph_index(cp: u64) -> Option<u64> {")
    lines.append("    if cp >= FIRST_ASCII && cp <= LAST_ASCII { return .Some(cp - FIRST_ASCII) }")
    lines.append("    if cp >= FIRST_LATIN1 && cp <= LAST_LATIN1 {")
    lines.append("        return .Some(ASCII_COUNT + cp - FIRST_LATIN1)")
    lines.append("    }")
    lines.append("    // Extra glyphs, appended after ASCII + Latin-1.")
    for i, cp in enumerate(EXTRA_CODEPOINTS):
        lines.append(f"    if cp == {cp} {{ return .Some(EXTRA_BASE + {i}) }}")
    lines.append("    .None")
    lines.append("}")
    lines.append("")
    lines.append("// Advance width per glyph (two bytes, big-endian, 1/FONT_ADV_UNITS px),")
    lines.append("// in glyph order.")
    for name, reg_data, reg_adv, bold_data, bold_adv, it_data, it_adv, adv_name, bold_adv_name, italic_adv_name, atlas_fn, bold_atlas_fn, italic_atlas_fn in built:
        if name:
            lines.append(f"// {name[:-1].lower()} advances, same glyph order as ADVANCES_HEX.")
        lines.append(f'pub const {adv_name}: str = "{reg_adv.hex()}"')
        lines.append(f'pub const {bold_adv_name}: str = "{bold_adv.hex()}"')
        lines.append(f'pub const {italic_adv_name}: str = "{it_adv.hex()}"')
    lines.append("")
    for name, reg_data, reg_adv, bold_data, bold_adv, it_data, it_adv, adv_name, bold_adv_name, italic_adv_name, atlas_name, bold_atlas_name, italic_atlas_name in built:
        label = f"{name[:-1].lower()} " if name else ""
        emit_atlas(lines, atlas_name, reg_data)
        emit_atlas(lines, bold_atlas_name, bold_data)
        emit_atlas(lines, italic_atlas_name, it_data)
        print(f"{label or 'sans '}regular {len(reg_data)} bytes, bold {len(bold_data)} bytes, italic {len(it_data)} bytes")

    with open(out_path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))
    print(f"wrote {out_path}: {len(ALL_CODEPOINTS)} glyphs, "
          f"line heights {[round(v / ADV_UNITS, 2) for v in line_heights]}")


if __name__ == "__main__":
    main()
