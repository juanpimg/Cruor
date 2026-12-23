# media2: extended media query matching

Evaluates a richer subset of `@media` conditions than `css_media.blood`
without reusing any of its symbols. Blood 0.0.19, namespace `cruor`.

## Files

- `media2.blood`: the `Mq2` query type, `mq2_parse` and `mq2_matches`, plus
  private `mq2_`-prefixed helpers.
- `media2_tests.blood`: `test` blocks for the required cases. **Not run**:
  the task forbids compiling or running the Blood toolchain, so the tests are
  written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

All public symbols are in `media2.blood`:

```blood
pub struct Mq2 {
    min_width: u64, max_width: u64,
    min_height: u64, max_height: u64,
    orientation: u64, prefers_dark: u64, print: u64,
}
pub fn mq2_parse(s: str) -> Mq2
pub fn mq2_matches(q: Mq2, vp: Viewport) -> bool
```

Everything else is private (`mq2_lower`, `mq2_char_len`, `mq2_feature_value`,
`mq2_feature`, `mq2_px`, `mq2_has_word`, `mq2_ident_byte`), each prefixed with
`mq2_` as required. `Mq2` and `MediaQuery` (in `css_media.blood`) share no
field or function name.

## Field encoding

0 always means "unset", so a query with every field at 0 matches everything.

| field | 0 | value | meaning |
|---|---|---|---|
| `min_width` / `max_width` | unset | px | width lower / upper bound |
| `min_height` / `max_height` | unset | px | height lower / upper bound |
| `orientation` | unset | 1 / 2 | portrait / landscape |
| `prefers_dark` | not dark | 1 | a `prefers-color-scheme: dark` request |
| `print` | not print | 1 | the `print` media type was named |

## Matching rules

- Length bounds are inclusive: `(min-width: 800px)` matches width 800.
- Orientation uses the CSS definition: portrait when `height >= width`,
  landscape when `width > height`, so a square viewport is portrait.
- The environment is a light screen. `print` and `prefers_dark` are recorded
  but never match; a `prefers-color-scheme: light` request stays 0 and matches.
- `and` chains are implicit: every recognized feature found in the query must
  hold.

## Assumptions and simplifications

- Only the first query of a comma-separated list is read (the rest are OR
  branches), mirroring `parse_media_query` in `css_media.blood`.
- `not` is not negated. A missing or unknown media type matches like `all`.
- Unknown features (`hover`, `color`, `width`, ...) are ignored.
- `1em` is `16px` (the initial font size). `rem`, `vw` and other units are not
  scaled: an unknown unit is treated as px.
- Fractional values are truncated to whole pixels (`500.5px` -> 500).
- Because 0 means "unset", an explicit `(max-width: 0)` behaves like no bound.
- The Viewport struct (`width`, `height`) comes from `viewport.blood`.
