# contrast: WCAG colour contrast

Incubator module for WCAG 2.x contrast between engine colours.

## Files

- `contrast.blood`: the module (`namespace cruor`).
- `contrast_tests.blood`: `test` blocks for the public API. **Not run**: this
  incubator directory has no `package.blood` and the task forbids compiling.
- `NOTES.md`: this file.

## Exported symbols

| symbol | result |
| --- | --- |
| `contrast_luminance(c: Color) -> u64` | relative luminance scaled by 1000 (0 black, 1000 white) |
| `contrast_ratio(a: Color, b: Color) -> u64` | WCAG contrast ratio scaled by 100 (100 same colour, 2100 black/white) |
| `contrast_pick(bg: Color, dark: Color, light: Color) -> Color` | the candidate with the higher ratio against `bg` |

Private helper: `contrast_srgb_lut` (the 256-entry linearization table).

## Algorithm

WCAG 2.x relative luminance:

    s   = c8 / 255
    lin = s / 12.92                    if s <= 0.04045
    lin = ((s + 0.055) / 1.055) ^ 2.4   otherwise
    L   = 0.2126 R + 0.7152 G + 0.0722 B

No floats are used. `contrast_srgb_lut[c] = round(lin(c) * 1_000_000)`, so a
weighted sum with the integer weights `2126`, `7152`, `722` is `L * 10^10`.
`contrast_luminance` rounds that to `L * 1000`:

    (2126*R + 7152*G + 722*B + 5_000_000) / 10_000_000

The ratio adds WCAG's 0.05 offset (50 at this scale) and rounds to hundredths:

    (max(L) + 50) * 100 / (min(L) + 50)

`contrast_pick` compares the two candidates and returns the better one; a tie
returns `dark` (the second argument).

## Assumption: where Color comes from

`Color { r, g, b, a }` is the engine type from `src/raster.blood`. The module
does not redefine it and has no imports: when integrated it must live in the
same `cruor` package as `raster.blood`. In this isolated incubator directory
there is no package file, so the module is intentionally not self-contained.

## Decisions and limitations

- **Alpha is ignored** by all three functions. WCAG contrast is defined between
  opaque colours; a translucent colour must be composited over its background
  first. `contrast_pick` still returns the chosen `Color` unchanged, alpha
  included.
- Luminance is rounded to 1/1000, as the API requires. Two different colours
  can therefore share a luminance and report a ratio of exactly 100; the
  precision is documented rather than hidden.
- The table uses the current WCAG threshold `0.04045`. The older `0.03928`
  variant differs only for byte 10 and is not used.
- Values verified by hand: pure red 213, green 715, blue 72; yellow 928;
  grey 128 -> 216; white/yellow 107; red/blue 216; black/white 2100.
