# svgshape: SVG shape attributes to geometry

Blood 0.0.19 module for the SVG side of the engine (`namespace cruor`).

## Files

- `svgshape.blood` - the module.
- `svgshape_tests.blood` - `test` blocks. **Not run**: this workspace has no
  Blood compiler and the task forbids compiling or running anything.
- `NOTES.md` - this file.

## Exported symbols

| Symbol | Signature | Meaning |
| --- | --- | --- |
| `SvgShapeAttr` | `{ name: str, value: str }` | One attribute pair. |
| `SvgRectShape` | `{ x: i64, y: i64, w: u64, h: u64, rx: u64, ry: u64 }` | Box plus corner radii; covers rect, circle and ellipse. |
| `svgshape_attr` | `(attrs: Vec<SvgShapeAttr>, name: str) -> Option<str>` | First value named `name`. |
| `svgshape_len` | `(attrs: Vec<SvgShapeAttr>, name: str, fallback: u64) -> u64` | Length in px, or `fallback` when absent/junk. |
| `svgshape_rect` | `(attrs: Vec<SvgShapeAttr>) -> Option<SvgRectShape>` | Rect geometry; `None` without width or height. |
| `svgshape_circle` | `(cx: u64, cy: u64, r: u64) -> SvgRectShape` | Circle bounding box, corner radii `r`. |
| `svgshape_ellipse` | `(cx: u64, cy: u64, rx: u64, ry: u64) -> SvgRectShape` | Ellipse bounding box, corner radii `rx`/`ry`. |
| `svgshape_points` | `(value: str) -> Vec<(u64, u64)>` | polygon/polyline points. |

Private helpers all carry the prefix: `SvgShape_MAX`, `svgshape_is_space`,
`svgshape_scan_number`, `svgshape_number`, `svgshape_clamp_u64`,
`svgshape_len_value`.

The two exported type names are the ones the task specifies: `SvgRectShape`
does not share the `SvgShape` prefix, but the contract wins. Everything else
follows the naming rule.

## Rules implemented

- **Lengths**: the numeric prefix of the trimmed value is read. `10`, `10px`
  and `10em` all give 10; other units are unsupported and fall back to the
  number. Fractions are truncated at the decimal point (`4.9` -> 4).
- **Signs**: `x`/`y` are `i64` and keep their sign. `u64` fields (`w`, `h`,
  `rx`, `ry`, point coordinates) clamp negatives to 0.
- **rect**: `width` and `height` must be present (else `None`). `x`/`y`
  default to 0. `rx`/`ry` default to each other (SVG 2 geometry properties)
  and then to 0; when both are present `rx` wins.
- **circle/ellipse**: bounding box `[cx-rx, cx+rx) x [cy-ry, cy+ry)` with
  corner radii equal to the radii. `x`/`y` may go negative for small centres.
- **points**: numbers are read in order and paired. Commas, whitespace and
  other junk between numbers are skipped; an odd trailing number is dropped.
- **Duplicates**: `svgshape_attr` and `svgshape_rect` keep the first
  occurrence of a repeated attribute name (HTML/SVG attributes are unique in
  valid input anyway).
- **Junk**: an attribute whose value has no digit is ignored by
  `svgshape_len` (fallback) and reads as 0 inside `svgshape_rect`.

## Assumptions and limitations

- `Vec` parameters are consumed by default, so `svgshape_attr`/`svgshape_len`
  can be called only once per list. `svgshape_rect` therefore scans the list
  once and keeps the first value of each name instead of calling
  `svgshape_attr` six times (which would need a `Vec` clone).
- Numbers saturate at `SvgShape_MAX` (1e12) so `v * 10 + digit` cannot
  overflow `i64`. Real viewports are many orders of magnitude smaller.
- `w = r * 2` in `svgshape_circle`/`svgshape_ellipse` assumes `r` well below
  `u64::MAX / 2`; a caller with absurd radii should clamp first.
- `rx`/`ry` are stored as parsed, not clamped to half the width/height; the
  consumer that paints the rounded rect is expected to clamp (as
  `incubator/round` does).
- Percentages are not resolved: `50%` reads as 50 px, which is wrong without a
  viewport. Documented as unsupported rather than silently guessed.
- Only integer geometry: no sub-pixel lengths, no viewBox/transform handling.

## Tests (`svgshape_tests.blood`)

1. rect with every attribute.
2. rx only -> ry mirrors rx; ry only -> rx mirrors ry.
3. missing width / height / everything -> `None`.
4. plain number and `px`; other units fall back to the number.
5. missing or junk length -> fallback; negative length -> 0.
6. circle and ellipse bounds, including a negative origin.
7. points `"0,0 10,10 20,0"`, extra separators, odd count, junk and
   negatives, empty value.
8. attr first match / missing name; rect ignores junk attributes.

Written in one batch; no compiler was available to check syntax, so the tests
are the specification and were not executed (per the task).
