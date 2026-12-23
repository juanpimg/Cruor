#!/usr/bin/env python3
"""Generate the canonical CSS property metadata table.

`crates/css/src/properties.rs` holds one `(js_name, dashed_name)` metadata
table shared by the CSS engine and the JS `style` object (Servo Book:
style/properties). This script is its single source: edit the lists below and
rerun it instead of editing the generated block by hand.

`NATIVE_PROPERTIES` is the id-addressed accessor surface of the JS engine
(getter id `800 + index`, setter id `1000 + index`): its order is an ABI, so
never reorder or remove an entry. Append metadata that only the dynamic
`style` path needs to `ALIAS_PROPERTIES`, or extend `NATIVE_PROPERTIES` at the
end when a new native id is allocated.

Usage:
    python3 tools/gen_css_properties.py           # rewrite the table
    python3 tools/gen_css_properties.py --check   # exit 1 if the table is stale

Python standard library only; the output is deterministic.
"""

from __future__ import annotations

import sys
from pathlib import Path

# Native accessors, in id order: getter `800 + index`, setter `1000 + index`.
# This order is the ABI of the JS style object; do not reorder.
NATIVE_PROPERTIES = [
    ("marginTop", "margin-top"),
    ("marginRight", "margin-right"),
    ("marginBottom", "margin-bottom"),
    ("marginLeft", "margin-left"),
    ("paddingTop", "padding-top"),
    ("paddingRight", "padding-right"),
    ("paddingBottom", "padding-bottom"),
    ("paddingLeft", "padding-left"),
    ("fontSize", "font-size"),
    ("fontWeight", "font-weight"),
    ("fontStyle", "font-style"),
    ("fontFamily", "font-family"),
    ("lineHeight", "line-height"),
    ("letterSpacing", "letter-spacing"),
    ("textAlign", "text-align"),
    ("textDecoration", "text-decoration"),
    ("textTransform", "text-transform"),
    ("verticalAlign", "vertical-align"),
    ("position", "position"),
    ("top", "top"),
    ("right", "right"),
    ("bottom", "bottom"),
    ("left", "left"),
    ("visibility", "visibility"),
    ("zIndex", "z-index"),
    ("overflow", "overflow"),
    ("overflowX", "overflow-x"),
    ("overflowY", "overflow-y"),
    ("float", "float"),
    ("clear", "clear"),
    ("cursor", "cursor"),
    ("pointerEvents", "pointer-events"),
    ("userSelect", "user-select"),
    ("whiteSpace", "white-space"),
    ("wordBreak", "word-break"),
    ("boxSizing", "box-sizing"),
    ("maxWidth", "max-width"),
    ("maxHeight", "max-height"),
    ("minWidth", "min-width"),
    ("minHeight", "min-height"),
    ("background", "background"),
    ("backgroundImage", "background-image"),
    ("border", "border"),
    ("borderRadius", "border-radius"),
    ("borderWidth", "border-width"),
    ("borderColor", "border-color"),
    ("boxShadow", "box-shadow"),
    ("transform", "transform"),
    ("transition", "transition"),
    ("animation", "animation"),
    ("flex", "flex"),
    ("flexDirection", "flex-direction"),
    ("flexWrap", "flex-wrap"),
    ("justifyContent", "justify-content"),
    ("alignItems", "align-items"),
    ("alignContent", "align-content"),
    ("alignSelf", "align-self"),
    ("gap", "gap"),
    ("gridTemplateColumns", "grid-template-columns"),
    ("gridTemplateRows", "grid-template-rows"),
    ("objectFit", "object-fit"),
    ("outline", "outline"),
]

# Metadata for names resolved only by the dynamic style path (no native id).
# `cssFloat` is the CSSOM section 6.5 legacy exception; vendor prefixes keep
# their leading dash.
ALIAS_PROPERTIES = [
    ("cssFloat", "float"),
    ("webkitMaskImage", "-webkit-mask-image"),
    ("borderTopLeftRadius", "border-top-left-radius"),
]

# Getter ids 800..=861 and setter ids 1000..=1061 cap the native surface.
MAX_NATIVE_PROPERTIES = 62

BEGIN_MARKER = "// BEGIN GENERATED: CSS property metadata (tools/gen_css_properties.py)"
END_MARKER = "// END GENERATED: CSS property metadata (tools/gen_css_properties.py)"
TARGET = (
    Path(__file__).resolve().parent.parent / "crates" / "css" / "src" / "properties.rs"
)


def check_entry(js_name: str, dashed_name: str, js_names: set[str]) -> None:
    """Reject entries that would make lookups ambiguous or ids unstable."""
    if not js_name or not dashed_name:
        raise SystemExit("empty property name")
    if js_name in js_names:
        raise SystemExit(f"duplicate js_name: {js_name}")
    js_names.add(js_name)
    if dashed_name != dashed_name.lower() or " " in dashed_name:
        raise SystemExit(f"dashed name must be lowercase without spaces: {dashed_name}")


def validate() -> None:
    if len(NATIVE_PROPERTIES) > MAX_NATIVE_PROPERTIES:
        raise SystemExit(
            f"native property count {len(NATIVE_PROPERTIES)} exceeds the "
            f"{MAX_NATIVE_PROPERTIES} ids 800..=861 / 1000..=1061"
        )
    js_names: set[str] = set()
    native_dashed: set[str] = set()
    for js_name, dashed_name in NATIVE_PROPERTIES:
        check_entry(js_name, dashed_name, js_names)
        if dashed_name in native_dashed:
            raise SystemExit(f"duplicate native dashed name: {dashed_name}")
        native_dashed.add(dashed_name)
    for js_name, dashed_name in ALIAS_PROPERTIES:
        check_entry(js_name, dashed_name, js_names)


def render() -> str:
    """Render the generated block; keep it byte-identical to properties.rs."""
    lines = [
        BEGIN_MARKER,
        "/// Canonical CSS property metadata shared by the CSS engine and the JS",
        "/// `style` object.",
        "///",
        "/// The first [`NATIVE_STYLE_PROPERTY_COUNT`] entries back the id-addressed",
        "/// JS accessors: getter id `800 + index`, setter id `1000 + index`",
        "/// (`crates/js/src/vm/dom_web_apis.rs`). Later entries are aliases reachable",
        "/// through the dynamic `style` path only, so appending metadata never",
        "/// renumbers a native id.",
        "///",
        "/// Regenerate with `python3 tools/gen_css_properties.py`; never edit the",
        "/// table by hand.",
        "pub const STYLE_PROPERTIES: &[StyleProperty] = &[",
    ]
    for js_name, dashed_name in NATIVE_PROPERTIES + ALIAS_PROPERTIES:
        lines.extend(
            [
                "    StyleProperty {",
                f'        js_name: "{js_name}",',
                f'        dashed_name: "{dashed_name}",',
                "    },",
            ]
        )
    lines.extend(
        [
            "];",
            "",
            "/// Number of leading [`STYLE_PROPERTIES`] entries with native accessor ids.",
            f"pub const NATIVE_STYLE_PROPERTY_COUNT: usize = {len(NATIVE_PROPERTIES)};",
            END_MARKER,
        ]
    )
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    validate()
    check = "--check" in argv
    text = TARGET.read_text(encoding="utf-8")
    begin = text.find(BEGIN_MARKER)
    end = text.find(END_MARKER, begin) if begin >= 0 else -1
    if begin < 0 or end < 0:
        raise SystemExit(f"generated-block markers not found in {TARGET}")
    end += len(END_MARKER)
    generated = render()
    if text[begin:end] == generated:
        print(f"{TARGET} is up to date")
        return 0
    if check:
        print(f"{TARGET} is stale; run python3 tools/gen_css_properties.py")
        return 1
    TARGET.write_text(text[:begin] + generated + text[end:], encoding="utf-8")
    print(f"updated {TARGET}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
