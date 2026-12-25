# keyframes - assumptions and decisions

CSS animations data model for the Cruor CSS lane: `@keyframes` parsing, the
`animation` shorthand and per-property value sampling. Integer arithmetic
only, no floats. Nothing was compiled or run here: no `blood`/`cargo`
invocation, per the task rules.

## Dependencies

- `Decl` comes from `src/css.blood` (the frozen declaration type).
- Package-level helpers are reused instead of duplicated, the same way
  `incubator/grad` reuses the raster surface:
  - `css_scan.blood`: `is_space`, `ascii_lower`, `eq_ignore_ascii_case`,
    `skip_ws`, `strip_comments`, `matching_brace`, `scan_to_brace`;
  - `css_decl.blood`: `parse_declarations`.
- Everything introduced here is `Kf`/`kf_`-prefixed, so the module can be
  merged into the main package without collisions.

## Data model

- `KfStop { offset, decls }`: one stop, offset 0..100, declarations in source
  order.
- `KfAnim { name, stops }`: one `@keyframes` rule, stops in source order
  (not sorted; sampling handles any order).
- `KfShorthand { name, duration, delay, iterations, easing }`: the first
  animation of an `animation` shorthand.

## Offsets

- `from` = 0, `to` = 100, `50%` = 50, bare `50` = 50 (tolerant).
- Values clamp to 0..100; decimals truncate (`50.9%` = 50); negative and
  unparseable selectors read 0.
- `kf_parse_keyframes` skips a stop whose selector does not look like
  from/to/number/percentage, and a stop with no declarations.
- A selector list (`0%, 100% { ... }`) produces one stop per selector,
  sharing the declarations.

## Times, counts, easing

- Durations and delay are milliseconds: `2s` = 2000, `250ms` = 250,
  `0.5s` = 500. Negative times clamp to 0 (CSS allows negative delay; the
  `u64` field cannot represent it).
- Shorthand defaults follow CSS: `0s` duration, `0s` delay, 1 iteration,
  `ease`. The first time token is the duration, the second the delay; a
  unitless number is the iteration count (last one wins).
- `infinite` is `Kf_INFINITE` = `u64::MAX` (18446744073709551615), which no
  real iteration count can reach. Fractional counts truncate (`2.5` -> 2).
- Easing codes: 0 linear, 1 ease, 2 ease-in, 3 ease-out, 4 ease-in-out.
  `cubic-bezier()`, `steps()` and other timing functions degrade to 0
  (linear).
- Direction, fill-mode and play-state words are recognised and ignored.
  Only the first animation of a comma-separated list is read. Known
  simplification: an animation literally named `ease`, `linear`, `none`, ...
  is ambiguous and loses to the keyword meaning.

## Value sampling

- `kf_value_at(anim, prop, progress)` clamps progress to 0..100, then finds
  the nearest declaring stop at or below and at or above. With no lower stop
  it returns the upper value, with no upper stop the lower value; at an exact
  offset the later stop wins.
- Property names match ASCII case-insensitively (custom properties are
  case-sensitive in CSS; out of scope).
- Values are parsed as a number in thousandths plus a unit (`1.5px` ->
  1500, `px`). When both ends are numeric with the same unit the result is
  linear interpolation, computed as `q*step + r*step/span` (`delta = q*span +
  r`) so it cannot overflow for realistic values. At most three fraction
  digits are kept; the output trims trailing zeros (`0.500` -> `0.5`).
- Anything else is a step: the lower stop's value holds until the next
  stop. CSS's 50% flip for discrete properties is not modelled.

## Parsing limits

- `@keyframes` and `@-webkit-keyframes` are accepted; a quoted animation name
  loses its quotes.
- Comments are stripped with `strip_comments` before scanning.
- Brace matching is a plain depth count (no string awareness); braces inside
  quoted values would confuse it - documented simplification.
- `!important` is stripped by `parse_declarations`.
- A malformed or unclosed block is skipped rather than an error: the parser
  is total and returns whatever stops were valid.

## Tests

`keyframes_tests.blood` covers: three stops, from/to, offset parsing,
shorthand parsing (s and ms, count, infinite, defaults), numeric
interpolation 0..100, unit-preserving length interpolation, step for
non-numeric values, unknown property -> `None`, clamping at the ends,
unsorted stops, selector lists, malformed block skipping, comment stripping
and several `@keyframes` rules. They are written but not executed.
