# justify: pure text-justification spacing

Spacing helpers for a justified line of text, over plain `u64` widths.
Blood 0.0.19, namespace `cruor`. No Canvas, no Dom, no imports.

## Files

- `justify.blood`: the three public entry points.
- `justify_tests.blood`: `test` blocks covering the required cases. **Not
  run**: the task forbids compiling or running the Blood toolchain, so the
  tests are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

```blood
pub fn just_extra(line_w: u64, target_w: u64) -> u64
pub fn just_gaps(extra: u64, gaps: u64) -> Vec<u64>
pub fn just_word_offsets(widths: Vec<u64>, extra: u64) -> Vec<u64>
```

Private helpers, prefixed `just_` per the lane naming rule:
`just_sat_add`, `just_sat_sub`.

## Semantics

### `just_extra(line_w, target_w)`

`target_w - line_w` saturating at 0. A target narrower than the line gives
`0`; it never goes negative.

### `just_gaps(extra, gaps)`

Splits `extra` over `gaps` gaps:

- `gaps == 0` -> `[]`.
- Otherwise `base = extra / gaps` for every gap, and the
  `extra % gaps` remainder gives one extra unit to each of the leftmost
  gaps.

The result has exactly `gaps` elements and sums to `extra`:
`(5, 2) -> [3, 2]`, `(7, 3) -> [3, 2, 2]`.

### `just_word_offsets(widths, extra)`

x offset of each word start. For `n = widths.len()`:

- `n == 0` -> `[]`.
- `offsets[0] == 0`; `offsets[i] = offsets[i-1] + widths[i-1] + gap[i-1]`,
  where `gap = just_gaps(extra, n - 1)`.

Spacing is only between words: `extra` is never added after the last word,
so a single word always yields `[0]`.

## Assumptions and decisions

- **`u64` widths.** Blood has no `usize`; widths, counts and offsets are
  `u64` throughout the port.
- **Remainder to the left.** The leftmost gaps receive the extra unit, the
  classic justification shape (`[3, 2]`, not `[2, 3]`).
- **Gaps = words - 1.** Justification stretches the spaces between words,
  not the line edges; a line with one word cannot be justified.
- **Saturating math.** Sums and differences go through `just_sat_add` /
  `just_sat_sub`, so `u64::MAX` widths cannot trap and a narrow target
  cannot underflow. Once an offset saturates it stays at `u64::MAX`.
- **Allocation is caller-controlled.** `just_gaps` allocates `gaps`
  elements; a huge gap count is the caller's responsibility.

## Constraints followed

- `let` without `mut`; no `as` casts, no imports, `//` comments only, one
  statement per line, no trailing `;`.
- `justify.blood` is well under the 400-line target; no file exceeds 500
  lines.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
