#!/usr/bin/env python3
"""Generate font_data.blood: 16 px antialiased bitmap atlases for ASCII,
Latin-1 and a set of common punctuation/symbol glyphs.

Six atlases are emitted, two per face, from the DejaVu family:

    face    regular                    bold
    sans    DejaVuSans.ttf             DejaVuSans-Bold.ttf
    serif   DejaVuSerif.ttf            DejaVuSerif-Bold.ttf
    mono    DejaVuSansMono.ttf         DejaVuSansMono-Bold.ttf

The sans pair is the historical default and keeps its names
(ADVANCES_HEX/BOLD_ADVANCES_HEX, atlas_parts()/bold_atlas_parts()). The other
faces use the face name as prefix (SERIF_ADVANCES_HEX, serif_atlas_parts(), ...).

All atlases share the same codepoint order and glyph_index(), so only the
per-face advances and glyph streams are stored: the metadata is not repeated.
Italic is not a separate atlas: the runtime shears the selected face.

Each atlas is a single hex-encoded byte stream. Per glyph, in codepoint order
(32..126, 160..255, then EXTRA_CODEPOINTS):

    advance, left + LEFT_BIAS, top, width, height   (one byte each)
    width * height alpha bytes         (row-major, 0 = transparent)

`left`/`top` place the glyph bitmap relative to the line's top-left corner
(top already includes the ascent from the baseline). The runtime walks the
stream once per draw call and builds a glyph table.

Usage: python3 gen_font.py [out.blood]
"""

import sys

from PIL import Image, ImageDraw, ImageFont

PX = 16
# `left` can be slightly negative (e.g. -1 for "j"); store it biased.
LEFT_BIAS = 8
DEFAULT_OUT = "font_data.blood"
CHUNK_HEX = 4096

# name, regular font, bold font, advances const, bold advances const,
# atlas fn, bold atlas fn. The empty name is the historical sans default.
FACES = [
    (
        "",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "ADVANCES_HEX",
        "BOLD_ADVANCES_HEX",
        "atlas_parts",
        "bold_atlas_parts",
    ),
    (
        "SERIF_",
        "/usr/share/fonts/TTF/DejaVuSerif.ttf",
        "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf",
        "SERIF_ADVANCES_HEX",
        "BOLD_SERIF_ADVANCES_HEX",
        "serif_atlas_parts",
        "serif_bold_atlas_parts",
    ),
    (
        "MONO_",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
        "MONO_ADVANCES_HEX",
        "BOLD_MONO_ADVANCES_HEX",
        "mono_atlas_parts",
        "mono_bold_atlas_parts",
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


def render_glyph(font, ascent, ch):
    # Draw on a roomy canvas with the origin at the baseline, then crop to ink.
    size = 4 * PX
    img = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(img)
    # "ls" = left-baseline anchor, so y coordinates come out line-relative.
    draw.text((PX, ascent), ch, fill=255, font=font, anchor="ls")
    bbox = img.getbbox()
    advance = int(round(font.getlength(ch)))
    if bbox is None:  # blank glyph (space)
        return advance, 0, 0, 0, 0, b""
    left, top, right, bottom = bbox
    alpha = img.crop(bbox).tobytes()
    # The glyph was drawn with its origin at (PX, ascent): undo the x shift so
    # `left` is relative to the pen position; `top` is already line-relative.
    return advance, left - PX, top, right - left, bottom - top, alpha


def build_atlas(font, ascent):
    """Per-glyph metadata + ink for every codepoint, in codepoint order."""
    data = bytearray()
    advances = bytearray()
    for cp in ALL_CODEPOINTS:
        advance, left, top, w, h, alpha = render_glyph(font, ascent, chr(cp))
        for v in (advance, left + LEFT_BIAS, top, w, h):
            if v > 255:
                raise SystemExit(f"glyph U+{cp:04X}: value {v} does not fit a byte")
            data.append(v)
        advances.append(advance)
        data.extend(alpha)
    return data, advances


def emit_parts(lines, fn_name, data):
    hexstr = data.hex()
    parts = [hexstr[i:i + CHUNK_HEX] for i in range(0, len(hexstr), CHUNK_HEX)]
    lines.append(f"pub fn {fn_name}() -> Vec<str> {{")
    lines.append("    let parts: Vec<str> = [")
    for p in parts:
        lines.append(f'        "{p}",')
    lines.append("    ]")
    lines.append("    parts")
    lines.append("}")
    lines.append("")
    return parts


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_OUT
    built = []
    ascent = descent = 0
    for name, regular_path, bold_path, adv_name, bold_adv_name, atlas_fn, bold_atlas_fn in FACES:
        regular = ImageFont.truetype(regular_path, PX)
        # The bold face is rendered on the regular baseline so both atlases of
        # a family share the same line box even if the faces report different
        # metrics.
        face_ascent, face_descent = regular.getmetrics()
        bold = ImageFont.truetype(bold_path, PX)
        reg_data, reg_adv = build_atlas(regular, face_ascent)
        bold_data, bold_adv = build_atlas(bold, face_ascent)
        if not built:
            # The shared line box comes from the default (sans) face.
            ascent, descent = face_ascent, face_descent
        built.append((name, reg_data, reg_adv, bold_data, bold_adv, adv_name, bold_adv_name, atlas_fn, bold_atlas_fn))

    lines = []
    lines.append("namespace cruor")
    lines.append("")
    lines.append("// Generated by gen_font.py from the DejaVu family at 16 px:")
    lines.append("// sans (DejaVuSans), serif (DejaVuSerif), mono (DejaVuSansMono),")
    lines.append("// regular and bold. Do not edit by hand: rerun the script instead.")
    lines.append(f"pub const FONT_PX: u64 = {PX}")
    lines.append(f"pub const FONT_ASCENT: u64 = {ascent}")
    lines.append(f"pub const FONT_LINE_HEIGHT: u64 = {ascent + descent}")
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
    lines.append("// Advance width per glyph (one byte each), in glyph order.")
    for name, reg_data, reg_adv, bold_data, bold_adv, adv_name, bold_adv_name, atlas_fn, bold_atlas_fn in built:
        if name:
            lines.append(f"// {name[:-1].lower()} advances, same glyph order as ADVANCES_HEX.")
        lines.append(f'pub const {adv_name}: str = "{reg_adv.hex()}"')
        lines.append(f'pub const {bold_adv_name}: str = "{bold_adv.hex()}"')
    lines.append("")
    for name, reg_data, reg_adv, bold_data, bold_adv, adv_name, bold_adv_name, atlas_fn, bold_atlas_fn in built:
        label = f"{name[:-1].lower()} " if name else ""
        lines.append(f"// Hex-encoded {label}regular atlas bytes, in order; decoded per draw call.")
        reg_parts = emit_parts(lines, atlas_fn, reg_data)
        lines.append(f"// Hex-encoded {label}bold atlas bytes, same glyph order as {atlas_fn}().")
        bold_parts = emit_parts(lines, bold_atlas_fn, bold_data)
        print(f"{label or 'sans '}regular {len(reg_data)} bytes / {len(reg_parts)} parts, "
              f"bold {len(bold_data)} bytes / {len(bold_parts)} parts")

    with open(out_path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines))
    print(f"wrote {out_path}: {len(ALL_CODEPOINTS)} glyphs, "
          f"line height {ascent + descent}")


if __name__ == "__main__":
    main()
