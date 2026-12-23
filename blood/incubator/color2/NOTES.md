# color2: extended CSS colour parsing

Incubator module for parsing extended CSS colour syntax into the engine
`Color` type.

## Files

- `color2.blood`: the module (`namespace cruor`).
- `color2_tests.blood`: `test` blocks covering the required cases. **Not run**:
  this incubator directory has no `package.blood` and no Blood compilation was
  performed (the task forbids it).
- `NOTES.md`: this file.

## Exported symbols

- `pub fn col2_parse(v: str) -> Option<Color>`
- `pub fn col2_hsl(h: u64, s: u64, l: u64, a: u8) -> Color`
- `pub fn col2_named(name: str) -> Option<Color>`

Every other top-level symbol is private and prefixed `col2_` as required.

## Assumption: where Color comes from

The module returns the engine `Color` defined in `src/raster.blood`
(`Color { r, g, b, a }` with `Color.rgb`, `Color.rgba`, `Color.hex`,
`Color.hexa`). It does **not** redefine `Color`: when this module is integrated
it must live in the same `cruor` package as `raster.blood`. In the isolated
incubator directory there is no package file, so the module is intentionally
not self-contained.

## Supported syntax

- Hex: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`. Hex digits are validated, so
  `#gggggg` is `None` rather than black.
- `rgb()` / `rgba()`: comma form `rgb(r, g, b)` / `rgba(r, g, b, a)`, and space
  form `rgb(r g b)` / `rgb(r g b / a)`. Channels are integers or percentages;
  alpha is a number or a percentage.
- `hsl()` / `hsla()`: comma form and space form. Hue is unitless or `deg`
  (case-insensitive unit); saturation and lightness are percentages (a bare
  number is also accepted and read as a percentage).
- Named colours: the full CSS Color 4 named list (148 names, including the
  `gray`/`grey` and `aqua`/`cyan`, `fuchsia`/`magenta` aliases) plus
  `transparent`. Names are ASCII case-insensitive.

## Semantics and decisions

- HSL -> RGB is integer math only: chroma, the second component and the
  lightness offset are computed in 0..100 and scaled to bytes at the end
  (`(v * 255 + 50) / 100`, rounded). No floats are used.
- Hue is normalised with `h % 360`, so `hsl(360, ...)` equals `hsl(0, ...)`.
- Saturation, lightness and percentage channels are clamped to 0..100;
  integer channels are clamped to 0..255.
- Alpha `0..1` is converted to hundredths first (`0.5` -> 50%) and then to a
  byte, so `0.5` -> 128.
- A function with 3 components has opaque alpha; 4 components (or a `/`
  alpha) use the given alpha. `rgb`/`rgba` and `hsl`/`hsla` are treated the
  same apart from the component interpretation, matching the CSS aliases.
- An empty or malformed body returns `None`; unknown names return `None`.

## Limitations (documented, not hidden)

- No `calc()`, `color()`, `lab()`/`lch()`/`oklab()`/`oklch()`, `color-mix()`,
  `currentColor`, system colours or relative colour syntax.
- Hue units other than `deg` (`grad`, `rad`, `turn`) are not converted; a value
  with those suffixes fails to parse and becomes hue 0.
- Negative components are not supported (the number parser is unsigned).
- The slash in the space form must be a separate token surrounded by spaces.
- The named-colour lookup is one `if/else` chain of 148 branches; if the
  compiler's recursive-descent depth becomes a problem it should be split by
  first letter (see NOTES in the commit).

## Size

`color2.blood` is 427 lines, under the 500-line hard cap (400-line target is
close; the named-colour table accounts for most of the excess).
